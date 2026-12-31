use super::{Result, Rgb, Screen, Zone, STOP};
use std::sync::atomic::Ordering;
use windows::{
    core::{s, Interface, BOOL, PCSTR},
    Win32::{
        Foundation::HMODULE,
        Graphics::{
            Direct3D::{Fxc::*, *},
            Direct3D11::*,
            Dxgi::{Common::*, *},
        },
        Media::{timeBeginPeriod, timeEndPeriod},
        System::Console::*,
        UI::HiDpi::*,
    },
};

unsafe extern "system" fn stop(code: u32) -> BOOL {
    if code == CTRL_C_EVENT || code == CTRL_BREAK_EVENT {
        STOP.store(true, Ordering::Relaxed);
        true.into()
    } else {
        false.into()
    }
}
pub fn dpi() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}
pub fn init() -> Result<()> {
    unsafe {
        SetConsoleCtrlHandler(Some(stop), true)?;
    }
    Ok(())
}
pub struct Timer;
impl Timer {
    pub fn start() -> Self {
        unsafe { timeBeginPeriod(1) };
        Self
    }
}
impl Drop for Timer {
    fn drop(&mut self) {
        unsafe { timeEndPeriod(1) };
    }
}

pub fn screens() -> Result<Vec<Screen>> {
    let mut list = vec![];
    unsafe {
        let f: IDXGIFactory1 = CreateDXGIFactory1()?;
        for a in 0.. {
            let ad = match f.EnumAdapters1(a) {
                Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
                r => r?,
            };
            for b in 0.. {
                let out = match ad.EnumOutputs(b) {
                    Err(e) if e.code() == DXGI_ERROR_NOT_FOUND => break,
                    r => r?,
                };
                let d = out.GetDesc()?;
                if !d.AttachedToDesktop.as_bool() {
                    continue;
                }
                let r = d.DesktopCoordinates;
                let name = String::from_utf16_lossy(&d.DeviceName)
                    .trim_end_matches('\0')
                    .to_owned();
                list.push(Screen {
                    x: r.left,
                    y: r.top,
                    w: r.right - r.left,
                    h: r.bottom - r.top,
                    name,
                    id: a << 16 | b,
                });
            }
        }
    }
    Ok(list)
}

fn rects(zones: &[Zone], rot: DXGI_MODE_ROTATION, crop: crate::bars::Crop) -> Vec<[f32; 4]> {
    zones
        .iter()
        .map(|z| {
            let [x, y, r, b] = if z.side == 4 {
                z.rect
            } else {
                crop.map(z).rect
            };
            match rot {
                DXGI_MODE_ROTATION_ROTATE90 => [y, 1. - r, b, 1. - x],
                DXGI_MODE_ROTATION_ROTATE180 => [1. - r, 1. - b, 1. - x, 1. - y],
                DXGI_MODE_ROTATION_ROTATE270 => [1. - b, x, 1. - y, r],
                _ => [x, y, r, b],
            }
        })
        .collect()
}
pub struct Capture {
    zones: Vec<Zone>,
    rot: DXGI_MODE_ROTATION,
    buf: ID3D11Buffer,
    detector: crate::bars::Detector,
    dev: ID3D11Device,
    ctx: ID3D11DeviceContext,
    dup: Option<IDXGIOutputDuplication>,
    cs: ID3D11ComputeShader,
    boxes: ID3D11ShaderResourceView,
    dest: Option<ID3D11UnorderedAccessView>,
    result: ID3D11Buffer,
    staging: ID3D11Buffer,
    fallback: Option<(ID3D11Texture2D, ID3D11ShaderResourceView)>,
    count: usize,
}

impl Capture {
    pub fn new(screen: &Screen, zones: &[Zone], _fps: u32, auto: bool) -> Result<Self> {
        // All COM objects are local to the capture thread. Keep GPU resources across frames.
        unsafe {
            let f: IDXGIFactory1 = CreateDXGIFactory1()?;
            let ad = f.EnumAdapters1(screen.id >> 16)?;
            let out: IDXGIOutput1 = ad.EnumOutputs(screen.id & 65535)?.cast()?;
            let (mut dev, mut ctx) = (None, None);
            D3D11CreateDevice(
                &ad,
                D3D_DRIVER_TYPE_UNKNOWN,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut dev),
                None,
                Some(&mut ctx),
            )?;
            let (dev, ctx) = (dev.unwrap(), ctx.unwrap());
            let dup=out.DuplicateOutput(&dev).map_err(|e|format!("Desktopaufnahme nicht möglich ({e}). Bitte im interaktiven Desktop erneut versuchen."))?;
            let rot = dup.GetDesc().Rotation;
            Self::with_device(dev, ctx, Some(dup), rot, zones, auto)
        }
    }
    unsafe fn with_device(
        dev: ID3D11Device,
        ctx: ID3D11DeviceContext,
        dup: Option<IDXGIOutputDuplication>,
        rot: DXGI_MODE_ROTATION,
        zones: &[Zone],
        auto: bool,
    ) -> Result<Self> {
        let mut all = zones.to_vec();
        if auto {
            all.extend((0..crate::bars::PROBES).map(|i| Zone {
                rect: crate::bars::line(i),
                side: 4,
            }));
        }
        let bounds = rects(&all, rot, Default::default());
        let shader = include_bytes!("average.hlsl");
        let mut blob = None;
        D3DCompile(
            shader.as_ptr().cast(),
            shader.len(),
            PCSTR::null(),
            None,
            None,
            s!("main"),
            s!("cs_5_0"),
            D3DCOMPILE_OPTIMIZATION_LEVEL3,
            0,
            &mut blob,
            None,
        )?;
        let blob = blob.unwrap();
        let bytes =
            std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(), blob.GetBufferSize());
        let mut cs = None;
        dev.CreateComputeShader(bytes, None, Some(&mut cs))?;
        let n = all.len() as u32;
        let mut desc = D3D11_BUFFER_DESC {
            ByteWidth: 16 * n,
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as _,
            MiscFlags: D3D11_RESOURCE_MISC_BUFFER_STRUCTURED.0 as _,
            StructureByteStride: 16,
            ..Default::default()
        };
        let init = D3D11_SUBRESOURCE_DATA {
            pSysMem: bounds.as_ptr().cast(),
            ..Default::default()
        };
        let (mut buf, mut boxes) = (None, None);
        dev.CreateBuffer(&desc, Some(&init), Some(&mut buf))?;
        let buf = buf.unwrap();
        dev.CreateShaderResourceView(&buf, None, Some(&mut boxes))?;
        desc.ByteWidth = n * 4;
        desc.Usage = D3D11_USAGE_DEFAULT;
        desc.BindFlags = D3D11_BIND_UNORDERED_ACCESS.0 as _;
        desc.StructureByteStride = 4;
        let (mut result, mut dest, mut staging) = (None, None, None);
        dev.CreateBuffer(&desc, None, Some(&mut result))?;
        let result = result.unwrap();
        dev.CreateUnorderedAccessView(&result, None, Some(&mut dest))?;
        let stage = D3D11_BUFFER_DESC {
            ByteWidth: n * 4,
            Usage: D3D11_USAGE_STAGING,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as _,
            ..Default::default()
        };
        dev.CreateBuffer(&stage, None, Some(&mut staging))?;
        Ok(Self {
            dev,
            ctx,
            dup,
            cs: cs.unwrap(),
            boxes: boxes.unwrap(),
            dest,
            result,
            staging: staging.unwrap(),
            fallback: None,
            count: zones.len(),
            zones: all,
            rot,
            buf,
            detector: Default::default(),
        })
    }
    unsafe fn view(&mut self, tex: &ID3D11Texture2D) -> Result<ID3D11ShaderResourceView> {
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        tex.GetDesc(&mut desc);
        let mut view = None;
        if desc.BindFlags & D3D11_BIND_SHADER_RESOURCE.0 as u32 != 0
            && self
                .dev
                .CreateShaderResourceView(tex, None, Some(&mut view))
                .is_ok()
        {
            return Ok(view.unwrap());
        }
        // Some drivers expose the desktop without a shader resource binding.
        if self.fallback.is_none() {
            desc.Usage = D3D11_USAGE_DEFAULT;
            desc.BindFlags = D3D11_BIND_SHADER_RESOURCE.0 as _;
            desc.MiscFlags = 0;
            desc.CPUAccessFlags = 0;
            let mut copy = None;
            self.dev.CreateTexture2D(&desc, None, Some(&mut copy))?;
            let copy = copy.unwrap();
            self.dev
                .CreateShaderResourceView(&copy, None, Some(&mut view))?;
            self.fallback = Some((copy, view.unwrap()));
        }
        let (copy, view) = self.fallback.as_ref().unwrap();
        self.ctx.CopyResource(copy, tex);
        Ok(view.clone())
    }
    pub fn read(&mut self, frame: &mut [Rgb]) -> Result<bool> {
        assert_eq!(frame.len(), self.count);
        unsafe {
            let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut resource = None;
            let dup = self.dup.as_ref().unwrap();
            match dup.AcquireNextFrame(0, &mut info, &mut resource) {
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(false),
                r => r?,
            }
            struct Guard(IDXGIOutputDuplication);
            impl Drop for Guard {
                fn drop(&mut self) {
                    unsafe {
                        let _ = self.0.ReleaseFrame();
                    }
                }
            }
            let _guard = Guard(dup.clone());
            if info.LastPresentTime == 0 {
                return Ok(false);
            }
            let tex: ID3D11Texture2D = resource.unwrap().cast()?;
            self.render(&tex, frame)
        }
    }
    unsafe fn render(&mut self, tex: &ID3D11Texture2D, frame: &mut [Rgb]) -> Result<bool> {
        let view = self.view(tex)?;
        for pass in 0..2 {
            self.ctx.CSSetShader(&self.cs, None);
            self.ctx
                .CSSetShaderResources(0, Some(&[Some(view.clone()), Some(self.boxes.clone())]));
            self.ctx
                .CSSetUnorderedAccessViews(0, 1, Some(&self.dest), None);
            self.ctx.Dispatch(self.zones.len() as u32, 1, 1);
            self.ctx.CSSetShaderResources(0, Some(&[None]));
            self.ctx.CopyResource(&self.staging, &self.result);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx
                .Map(&self.staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            // Staging is count * 4 bytes, valid only between Map and Unmap.
            let data = std::slice::from_raw_parts(mapped.pData.cast::<[u8; 4]>(), self.zones.len());
            for (rgb, p) in frame.iter_mut().zip(data) {
                rgb.copy_from_slice(&p[..3]);
            }
            let update = pass == 0
                && self.zones.len() > self.count
                && self
                    .detector
                    .update(&std::array::from_fn(|i| data[self.count + i][0]));
            self.ctx.Unmap(&self.staging, 0);
            if !update {
                break;
            }
            let bounds = rects(&self.zones, self.rot, self.detector.crop());
            self.ctx.CSSetShaderResources(1, Some(&[None]));
            self.ctx
                .UpdateSubresource(&self.buf, 0, None, bounds.as_ptr().cast(), 0, 0);
        }
        Ok(true)
    }
}

pub fn already_open(auto: bool) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::*;
    // Reopen the existing control window instead of starting another DDP sender.
    use windows::core::w;
    unsafe {
        let Ok(hwnd) = FindWindowW(None, w!("Randlicht")) else {
            return false;
        };
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == std::process::id() {
            return false;
        }
        if !auto {
            let _ = PostMessageW(
                Some(hwnd),
                crate::tray::REOPEN,
                Default::default(),
                Default::default(),
            );
            let _ = SetForegroundWindow(hwnd);
        }
        true
    }
}

#[cfg(test)]
mod gpu_tests {
    use super::*;
    #[test]
    fn shader_on_synthetic_movie() -> Result<()> {
        unsafe {
            let (mut dev, mut ctx) = (None, None);
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_WARP,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&[D3D_FEATURE_LEVEL_11_0]),
                D3D11_SDK_VERSION,
                Some(&mut dev),
                None,
                Some(&mut ctx),
            )?;
            let dev = dev.unwrap();
            let ctx = ctx.unwrap();
            let mut pixels = vec![[0u8; 4]; 256 * 256];
            for y in 32..224 {
                for x in 0..256 {
                    pixels[256 * y + x] = [40, 123, 246, 255];
                }
            }
            let desc = D3D11_TEXTURE2D_DESC {
                Width: 256,
                Height: 256,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_IMMUTABLE,
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as _,
                ..Default::default()
            };
            let init = D3D11_SUBRESOURCE_DATA {
                pSysMem: pixels.as_ptr().cast(),
                SysMemPitch: 1024,
                ..Default::default()
            };
            let mut tex = None;
            dev.CreateTexture2D(&desc, Some(&init), Some(&mut tex))?;
            let tex = tex.unwrap();
            let zs = crate::Strip {
                edges: [1, 1, 1, 1],
                ..Default::default()
            }
            .zones(7);
            for detect in [false, true] {
                let mut cap = Capture::with_device(
                    dev.clone(),
                    ctx.clone(),
                    None,
                    DXGI_MODE_ROTATION_IDENTITY,
                    &zs,
                    detect,
                )?;
                let mut frame = [[0; 3]; 4];
                cap.render(&tex, &mut frame)?;
                if detect {
                    assert_eq!(frame, [[246, 123, 40]; 4]);
                } else {
                    assert_eq!(frame[0], [0; 3]);
                    assert_eq!(frame[2], [0; 3]);
                }
            }
        }
        Ok(())
    }
}

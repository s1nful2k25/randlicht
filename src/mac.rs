use super::{Result, Rgb, Screen, Zone, STOP};
use std::ffi::c_void;
use std::ptr::NonNull;
use std::sync::atomic::Ordering;

#[derive(Default, Clone, Copy)]
#[repr(C)]
struct Display {
    id: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}
type Reader = unsafe extern "C" fn(*mut c_void, *const u8, usize, usize, usize);
extern "C" {
    fn rl_signal(cb: extern "C" fn(i32));
    fn rl_screens(out: *mut Display, n: u32) -> i32;
    fn rl_start(id: u32, fps: i32) -> *mut c_void;
    fn rl_read(obj: *mut c_void, ctx: *mut c_void, reader: Reader) -> i32;
    fn rl_stop(obj: *mut c_void);
}
extern "C" fn stop(_: i32) {
    STOP.store(true, Ordering::Relaxed);
}
pub fn init() -> Result<()> {
    unsafe {
        rl_signal(stop);
    }
    Ok(())
}
pub struct Timer;
impl Timer {
    pub fn start() -> Self {
        Self
    }
}
pub fn screens() -> Result<Vec<Screen>> {
    let mut list = [Display::default(); 64];
    let len = unsafe { rl_screens(list.as_mut_ptr(), list.len() as u32) };
    if len < 0 {
        return Err("Monitore konnten nicht abgefragt werden.".into());
    }
    Ok(list[..len as usize]
        .iter()
        .map(|d| Screen {
            name: format!("Display {}", d.id),
            id: d.id,
            x: d.x,
            y: d.y,
            w: d.w,
            h: d.h,
        })
        .collect())
}
pub struct Capture {
    handle: NonNull<c_void>,
    zones: Vec<Zone>,
    mapped: Vec<Zone>,
    detector: Option<crate::bars::Detector>,
}
impl Capture {
    pub fn new(screen: &Screen, zones: &[Zone], fps: u32, auto: bool) -> Result<Self> {
        let handle=NonNull::new(unsafe{rl_start(screen.id,fps as i32)}).ok_or("ScreenCaptureKit konnte nicht starten. Bildschirmaufnahme für Randlicht bzw. das Terminal in den Systemeinstellungen erlauben und neu öffnen.")?;
        Ok(Self {
            handle,
            zones: zones.to_vec(),
            mapped: zones.to_vec(),
            detector: auto.then(crate::bars::Detector::default),
        })
    }
    pub fn read(&mut self, out: &mut [Rgb]) -> Result<bool> {
        let mut job = Job {
            zones: &self.zones,
            mapped: &mut self.mapped,
            detector: &mut self.detector,
            out,
        };
        // The native side calls sample synchronously, with a locked BGRA buffer.
        match unsafe { rl_read(self.handle.as_ptr(), (&mut job as *mut Job).cast(), sample) } {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err("Aufnahme unterbrochen. Den Livemodus neu starten.".into()),
        }
    }
}
impl Drop for Capture {
    fn drop(&mut self) {
        unsafe {
            rl_stop(self.handle.as_ptr());
        }
    }
}
struct Job<'a> {
    zones: &'a [Zone],
    mapped: &'a mut [Zone],
    detector: &'a mut Option<crate::bars::Detector>,
    out: &'a mut [Rgb],
}
unsafe extern "C" fn sample(ctx: *mut c_void, base: *const u8, pitch: usize, w: usize, h: usize) {
    let job = &mut *ctx.cast::<Job>();
    let bytes = std::slice::from_raw_parts(base, pitch * h);
    if let Some(d) = job.detector {
        if d.update(&crate::bars::scan(bytes, pitch, w, h)) {
            for (dst, src) in job.mapped.iter_mut().zip(job.zones) {
                *dst = d.crop().map(src);
            }
        }
    }
    super::light::sample_bgra(bytes, pitch, w, h, job.mapped, job.out);
}

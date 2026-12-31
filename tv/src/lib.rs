#[path = "../../src/bars.rs"]
mod bars;
#[allow(dead_code)]
#[path = "../../src/light.rs"]
mod light;
use light::{Ddp, Rgb, Strip, Zone};
use std::net::{Ipv4Addr, UdpSocket};

const W: usize = 640;
const H: usize = 480;
const SIZE: usize = W * H * 2;
struct Engine {
    socket: UdpSocket,
    ddp: Ddp,
    zones: Vec<Zone>,
    samples: Vec<[usize; 64]>,
    pixels: Vec<Rgb>,
    detector: bars::Detector,
    counter: u32,
    cfg: [i32; 13],
}

fn position(x: f32, y: f32) -> usize {
    ((y * H as f32) as usize).min(H - 1) * W * 2 + ((x * W as f32) as usize).min(W - 1) * 2
}
fn indices(zone: Zone) -> [usize; 64] {
    let [l, t, r, b] = zone.rect;
    std::array::from_fn(|i| {
        position(
            l + (r - l) * ((i % 8) as f32 + 0.5) / 8.,
            t + (b - t) * ((i / 8) as f32 + 0.5) / 8.,
        )
    })
}
fn sample(buf: &[u8], points: &[usize; 64]) -> Rgb {
    // YUY2 shares chroma between each horizontal pair. Convert only once per zone.
    let (mut y, mut u, mut v) = (0i32, 0i32, 0i32);
    for &p in points {
        y += buf[p] as i32;
        u += buf[(p & !3) + 1] as i32;
        v += buf[(p & !3) + 3] as i32;
    }
    let y = 298 * (y - 16 * 64);
    let u = u - 128 * 64;
    let v = v - 128 * 64;
    [y + 409 * v, y - 100 * u - 208 * v, y + 516 * u]
        .map(|x| ((x + 8192) >> 14).clamp(0, 255) as u8)
}
fn scan(buf: &[u8]) -> [u8; bars::PROBES] {
    std::array::from_fn(|i| {
        let [l, t, r, b] = bars::line(i);
        (0..64)
            .filter(|n| {
                let f = (*n as f32 + 0.5) / 64.;
                buf[position(l + (r - l) * f, t + (b - t) * f)] > 29
            })
            .count() as u8
    })
}
impl Engine {
    fn new(ip: Ipv4Addr, cfg: [i32; 13]) -> Option<Self> {
        let limits = [500, 500, 500, 500, 4, 1, 1999, 100, 30, 95, 50, 1, 1];
        if cfg.iter().zip(limits).any(|(&n, max)| n < 0 || n > max)
            || cfg[4] == 0
            || cfg[8] == 0
            || !(ip.is_private() || ip.is_link_local() || ip.is_loopback())
        {
            return None;
        }
        let strip = Strip {
            edges: std::array::from_fn(|i| cfg[i] as usize),
            corner: cfg[4] as usize,
            clockwise: cfg[5] != 0,
            shift: cfg[6] as usize,
            ..Strip::default()
        };
        if strip.shift >= strip.len() {
            return None;
        }
        let zones = strip.zones(cfg[8] as u8);
        let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
        socket.connect((ip, 4048)).ok()?;
        socket.set_nonblocking(true).ok()?;
        Some(Self {
            socket,
            ddp: Ddp::default(),
            samples: zones.iter().copied().map(indices).collect(),
            pixels: vec![[0; 3]; zones.len()],
            zones,
            detector: Default::default(),
            counter: 0,
            cfg,
        })
    }
    fn process(&mut self, buf: &[u8]) {
        if self.cfg[11] != 0 && self.counter % 6 == 0 && self.detector.update(&scan(buf)) {
            for (s, z) in self.samples.iter_mut().zip(&self.zones) {
                *s = indices(self.detector.crop().map(z));
            }
        }
        let smooth = if self.counter == 0 {
            0
        } else {
            self.cfg[9] as u8
        };
        for (dst, s) in self.pixels.iter_mut().zip(&self.samples) {
            *dst = light::adjust(
                sample(buf, s),
                *dst,
                self.cfg[7] as u8,
                self.cfg[10] as u8,
                smooth,
            );
        }
        self.counter = self.counter.wrapping_add(1);
    }
}
// The C bridge owns the engine until uvc_stop_streaming joins its only callback.
#[no_mangle]
unsafe extern "C" fn rl_create(addr: u32, params: *const [i32; 13]) -> *mut Engine {
    Engine::new(addr.into(), *params).map_or(std::ptr::null_mut(), |e| Box::into_raw(Box::new(e)))
}
#[no_mangle]
unsafe extern "C" fn rl_push(e: *mut Engine, data: *const u8, len: usize) -> i32 {
    let e = &mut *e;
    if data.is_null() {
        for (i, p) in e.pixels.iter_mut().enumerate() {
            let rgb = light::pattern(3. + (e.counter % 210) as f64 / 30., 0, i, &e.zones);
            *p = light::adjust(rgb, [0; 3], (e.cfg[7] as u8).min(30), 0, 0);
        }
        e.counter += 1;
    } else {
        if len != SIZE {
            return -1;
        }
        e.process(std::slice::from_raw_parts(data, len));
    }
    if e.ddp.send(&e.socket, &e.pixels).is_ok() {
        0
    } else {
        -2
    }
}
#[no_mangle]
unsafe extern "C" fn rl_free(e: *mut Engine) {
    drop(Box::from_raw(e))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn yuy2_pairs() {
        let buf = [16, 128, 235, 128, 81, 90, 81, 240];
        assert_eq!(sample(&buf, &[0; 64]), [0; 3]);
        assert_eq!(sample(&buf, &[2; 64]), [255; 3]);
        assert_eq!(sample(&buf, &[4; 64]), [255, 0, 0]);
    }
    #[test]
    fn film_bars_and_ddp() {
        let mut frame = [16, 128, 16, 128].repeat(W * H / 2);
        for pair in frame[60 * W * 2..420 * W * 2].chunks_exact_mut(4) {
            pair.copy_from_slice(&[235, 128, 235, 128])
        }
        let mut e = Engine::new(
            Ipv4Addr::LOCALHOST,
            [40, 20, 40, 20, 1, 1, 0, 100, 10, 40, 8, 1, 0],
        )
        .unwrap();
        let receiver = UdpSocket::bind("127.0.0.1:0").unwrap();
        receiver
            .set_read_timeout(Some(std::time::Duration::from_secs(2)))
            .unwrap();
        e.socket.connect(receiver.local_addr().unwrap()).unwrap();
        unsafe {
            assert_eq!(rl_push(&mut e, frame.as_ptr(), SIZE - 1), -1);
            assert_eq!(rl_push(&mut e, frame.as_ptr(), SIZE), 0);
        }
        let mut buf = [0; 512];
        assert_eq!(receiver.recv(&mut buf).unwrap(), 370);
        assert!(buf[10..370].iter().all(|&x| x == 255));
    }
}

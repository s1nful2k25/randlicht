use std::io;
use std::net::UdpSocket;
pub type Rgb = [u8; 3];

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Strip {
    pub screen: usize,
    pub edges: [usize; 4],
    pub corner: usize,
    pub clockwise: bool,
    pub shift: usize,
    pub level: u8,
}
impl Default for Strip {
    fn default() -> Self {
        Self {
            screen: 1,
            edges: [40, 22, 40, 22],
            corner: 1,
            clockwise: true,
            shift: 0,
            level: 65,
        }
    }
}
#[derive(Clone, Copy, Debug)]
pub struct Zone {
    pub rect: [f32; 4],
    pub side: usize,
}
impl Strip {
    pub fn len(&self) -> usize {
        self.edges.iter().sum()
    }
    // Coordinates are normalized and seen from the front. Rotate into wire order.
    pub fn zones(&self, depth: u8) -> Vec<Zone> {
        let d = depth as f32 / 100.;
        let mut zones = Vec::with_capacity(self.len());
        for (side, n) in self.edges.into_iter().enumerate() {
            for i in 0..n {
                let (a, b) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
                let rect = match side {
                    0 => [a, 0., b, d],
                    1 => [1. - d, a, 1., b],
                    2 => [1. - b, 1. - d, 1. - a, 1.],
                    _ => [0., 1. - b, d, 1. - a],
                };
                zones.push(Zone { rect, side });
            }
        }
        let start = self.edges[..self.corner - 1].iter().sum::<usize>();
        zones.rotate_left(start);
        if !self.clockwise {
            zones.reverse();
        }
        zones.rotate_left(self.shift);
        zones
    }
}
pub fn adjust(mut rgb: Rgb, old: Rgb, level: u8, cutoff: u8, smooth: u8) -> Rgb {
    if rgb.iter().all(|&x| x <= cutoff) {
        rgb = [0; 3];
    }
    std::array::from_fn(|i| {
        let target = (rgb[i] as i32 * level as i32 + 50) / 100;
        let delta = target - old[i] as i32;
        let step = (delta.abs() * (100 - smooth as i32) + 99) / 100;
        (old[i] as i32 + delta.signum() * step) as u8
    })
}
pub fn pattern(t: f64, strip: usize, idx: usize, zones: &[Zone]) -> Rgb {
    let colors = [[255, 0, 0], [0, 255, 0], [0, 0, 255], [255, 210, 0]];
    if t < 3. {
        colors[strip * 2]
    } else if idx == 0 || idx == ((t - 3.) * zones.len() as f64 / 7.) as usize {
        [255; 3]
    } else {
        colors[zones[idx].side]
    }
}

#[derive(Default)]
pub struct Ddp(u8);
impl Ddp {
    pub fn send(&mut self, socket: &UdpSocket, pixels: &[Rgb]) -> io::Result<()> {
        self.encode(pixels, |packet| socket.send(packet).map(|_| ()))
    }
    fn encode(
        &mut self,
        pixels: &[Rgb],
        mut write: impl FnMut(&[u8]) -> io::Result<()>,
    ) -> io::Result<()> {
        const CHUNK: usize = 1440;
        let bytes = pixels.as_flattened();
        let mut packet = [0u8; 10 + CHUNK];
        for (i, payload) in bytes.chunks(CHUNK).enumerate() {
            let pos = i * CHUNK;
            self.0 = self.0 % 15 + 1;
            let push = u8::from(pos + payload.len() == bytes.len());
            packet[..4].copy_from_slice(&[0x40 | push, self.0, 0x0b, 1]);
            packet[4..8].copy_from_slice(&(pos as u32).to_be_bytes());
            packet[8..10].copy_from_slice(&(payload.len() as u16).to_be_bytes());
            let n = 10 + payload.len();
            packet[10..n].copy_from_slice(payload);
            write(&packet[..n])?;
        }
        Ok(())
    }
}

#[cfg(any(test, target_os = "macos"))]
pub fn sample_bgra(
    bytes: &[u8],
    pitch: usize,
    w: usize,
    h: usize,
    zones: &[Zone],
    out: &mut [Rgb],
) {
    for (z, rgb) in zones.iter().zip(out) {
        let [x0, y0, x1, y1] = z.rect;
        let mut sum = [0u32; 3];
        for v in 0..8 {
            let y = (((y0 + (y1 - y0) * (v as f32 + 0.5) / 8.) * h as f32) as usize).min(h - 1);
            for u in 0..8 {
                let x = (((x0 + (x1 - x0) * (u as f32 + 0.5) / 8.) * w as f32) as usize).min(w - 1);
                let pos = y * pitch + 4 * x;
                for ch in 0..3 {
                    sum[ch] += bytes[pos + 2 - ch] as u32;
                }
            }
        }
        *rgb = sum.map(|v| ((v + 32) / 64) as u8);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mac_bgra_stride_and_order() {
        let strip = Strip {
            edges: [2, 0, 2, 0],
            ..Default::default()
        };
        let data = [
            0, 0, 255, 255, 0, 255, 0, 255, 0, 0, 0, 0, 255, 0, 0, 255, 9, 8, 7, 255, 0, 0, 0, 0,
        ];
        let mut rgb = [[0; 3]; 4];
        sample_bgra(&data, 12, 2, 2, &strip.zones(10), &mut rgb);
        assert_eq!(rgb, [[255, 0, 0], [0, 255, 0], [7, 8, 9], [0, 0, 255]]);
    }
    #[test]
    fn corners_and_shift() {
        let mut strip = Strip {
            edges: [2, 1, 2, 1],
            corner: 3,
            ..Default::default()
        };
        let sides = |s: &Strip| s.zones(10).iter().map(|z| z.side).collect::<Vec<_>>();
        assert_eq!(sides(&strip), [2, 2, 3, 0, 0, 1]);
        strip.clockwise = false;
        assert_eq!(sides(&strip), [1, 0, 0, 3, 2, 2]);
        strip.shift = 1;
        assert_eq!(strip.zones(10)[0].rect, [0.5, 0., 1., 0.1]);
        strip.edges = [2, 0, 0, 0];
        assert_eq!(sides(&strip), [0, 0]);
    }
    #[test]
    fn filters() {
        assert_eq!(adjust([5, 4, 0], [255; 3], 100, 5, 0), [0; 3]);
        assert_eq!(adjust([255, 0, 100], [0; 3], 50, 0, 0), [128, 0, 50]);
        assert_eq!(adjust([0; 3], [1; 3], 100, 0, 95), [0; 3]);
        assert_eq!(adjust([200; 3], [0; 3], 100, 0, 50), [100; 3]);
    }
    #[test]
    fn ddp_split_and_wrap() {
        let mut packets = vec![];
        let mut data = [[2, 3, 4]; 481];
        data[480] = [11, 22, 33];
        Ddp(14)
            .encode(&data, |p| {
                packets.push(p.to_vec());
                Ok(())
            })
            .unwrap();
        assert_eq!(packets.len(), 2);
        assert_eq!(&packets[0][..10], &[64, 15, 11, 1, 0, 0, 0, 0, 5, 160]);
        assert_eq!(packets[0].len(), 1450);
        assert_eq!(packets[1], [65, 1, 11, 1, 0, 0, 5, 160, 0, 3, 11, 22, 33]);
    }
}

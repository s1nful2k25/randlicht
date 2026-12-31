// Scan matched pairs of letterbox/pillarbox bands at 1/256 of each display.
use crate::light::Zone;
pub const ROWS: usize = 64;
pub const PROBES: usize = 4 * ROWS;
type Rect = [f32; 4];
pub fn line(i: usize) -> Rect {
    let v = ((i % ROWS) as f32 + 0.5) / 256.;
    match i / ROWS {
        0 => [0.14, v, 0.86, v],
        1 => [0.14, 1. - v, 0.86, 1. - v],
        2 => [v, 0.14, v, 0.86],
        _ => [1. - v, 0.14, 1. - v, 0.86],
    }
}
#[derive(Default, Clone, Copy, Debug, PartialEq)]
pub struct Crop {
    x: usize,
    y: usize,
}
impl Crop {
    pub fn map(&self, z: &Zone) -> Zone {
        let [l, t, r, b] = z.rect;
        let x = self.x as f32 / 256.;
        let y = self.y as f32 / 256.;
        Zone {
            rect: [
                x + l * (1. - 2. * x),
                y + t * (1. - 2. * y),
                x + r * (1. - 2. * x),
                y + b * (1. - 2. * y),
            ],
            side: z.side,
        }
    }
}
#[derive(Default)]
struct Axis {
    current: usize,
    candidate: usize,
    repeat: u8,
    initialized: bool,
}
impl Axis {
    fn observe(&mut self, a: &[u8], b: &[u8]) {
        // Ignore small bright details like a logo or a subtitle. A fade to
        // black provides no boundary evidence, so hold the last stable crop.
        let edge = |v: &[u8]| v.windows(3).position(|w| w.iter().all(|n| *n >= 11));
        let (Some(a), Some(b)) = (edge(a), edge(b)) else {
            return;
        };
        let next = if a.min(b) >= 4 && a.abs_diff(b) <= 3 {
            (a + b).div_ceil(2)
        } else {
            0
        };
        if self.initialized && self.current.abs_diff(next) <= 1 {
            self.repeat = 0;
            return;
        }
        if self.candidate.abs_diff(next) > 1 {
            self.repeat = 0;
        }
        self.candidate = next;
        self.repeat += 1;
        if !self.initialized || self.repeat >= 3 {
            self.initialized = true;
            self.current = next;
            self.repeat = 0;
        }
    }
}
#[derive(Default)]
pub struct Detector {
    x: Axis,
    y: Axis,
}
impl Detector {
    pub fn crop(&self) -> Crop {
        Crop {
            x: self.x.current,
            y: self.y.current,
        }
    }
    pub fn update(&mut self, s: &[u8; PROBES]) -> bool {
        let old = self.crop();
        self.y.observe(&s[..ROWS], &s[ROWS..2 * ROWS]);
        self.x.observe(&s[2 * ROWS..3 * ROWS], &s[3 * ROWS..]);
        old != self.crop()
    }
}
#[cfg(any(test, target_os = "macos"))]
pub fn scan(bytes: &[u8], pitch: usize, w: usize, h: usize) -> [u8; PROBES] {
    std::array::from_fn(|i| {
        let [l, t, r, b] = line(i);
        (0..64)
            .filter(|k| {
                let f = (*k as f32 + 0.5) / 64.;
                let x = (((l + (r - l) * f) * w as f32) as usize).min(w - 1);
                let y = (((t + (b - t) * f) * h as f32) as usize).min(h - 1);
                let p = y * pitch + 4 * x;
                bytes[p..p + 3].iter().any(|&v| v > 14)
            })
            .count() as u8
    })
}
#[cfg(test)]
mod tests {
    use super::*;
    fn frame(x: usize, y: usize) -> [u8; PROBES] {
        let mut img = vec![0; 256 * 256 * 4];
        for row in y..256 - y {
            for col in x..256 - x {
                img[4 * (row * 256 + col)] = 144;
            }
        }
        scan(&img, 256 * 4, 256, 256)
    }
    #[test]
    fn detect_pair_and_ignore_fades() {
        let mut d = Detector::default();
        assert!(d.update(&frame(0, 32)));
        assert_eq!(d.crop(), Crop { x: 0, y: 32 });
        assert!(!d.update(&[0; PROBES]));
        assert!(!d.update(&frame(0, 0)));
        assert!(!d.update(&frame(0, 0)));
        assert!(d.update(&frame(0, 0)));
        assert_eq!(d.crop(), Crop::default());
    }
    #[test]
    fn sides_combined_and_asymmetric() {
        for (x, y) in [(0, 33), (28, 0), (24, 17)] {
            let mut d = Detector::default();
            let mut s = frame(x, y);
            s[2] = 8;
            d.update(&s);
            assert_eq!(d.crop(), Crop { x, y });
            let z = d.crop().map(&Zone {
                rect: [0., 0., 1., 1.],
                side: 0,
            });
            assert_eq!(z.rect[0], x as f32 / 256.);
            assert_eq!(z.rect[3], 1. - y as f32 / 256.);
        }
        let mut s = frame(0, 38);
        s[..ROWS].fill(63);
        let mut d = Detector::default();
        assert!(!d.update(&s));
    }
}

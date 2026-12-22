//! Tone controls and parametric equaliser, from the RBJ cookbook.
use super::SR;

#[derive(Clone, Copy)]
pub enum Shape {
    LowCut,
    HighCut,
    Bell,
    LowShelf,
    HighShelf,
}

#[derive(Clone, Copy)]
struct Biquad {
    c: [f64; 5],
    z: [f64; 2],
    flat: bool,
}
impl Default for Biquad {
    fn default() -> Self {
        Self {
            c: [1.0, 0.0, 0.0, 0.0, 0.0],
            z: [0.0; 2],
            flat: true,
        }
    }
}
impl Biquad {
    /// Change the response and keep the memory. Zero gain or frequency is flat.
    fn set(&mut self, shape: Shape, hz: f32, db: f32, q: f32) {
        use Shape::*;
        let cut = matches!(shape, LowCut | HighCut);
        if hz == 0.0 || (!cut && db == 0.0) {
            // Left running with a flat response, so that it empties itself.
            self.c = [1.0, 0.0, 0.0, 0.0, 0.0];
            self.flat = self.z == [0.0; 2];
            return;
        }
        let w = std::f64::consts::TAU * hz as f64 / SR as f64;
        let (s, c) = w.sin_cos();
        let a = 10f64.powf(db as f64 / 40.0);
        let al = s / (2.0 * q as f64);
        let be = 2.0 * a.sqrt() * al;
        let (p, m) = (a + 1.0, a - 1.0);
        let (b0, b1, b2, a0, a1, a2) = match shape {
            LowCut => {
                let k = 1.0 + c;
                (k / 2.0, -k, k / 2.0, 1.0 + al, -2.0 * c, 1.0 - al)
            }
            HighCut => {
                let k = 1.0 - c;
                (k / 2.0, k, k / 2.0, 1.0 + al, -2.0 * c, 1.0 - al)
            }
            Bell => (
                1.0 + al * a,
                -2.0 * c,
                1.0 - al * a,
                1.0 + al / a,
                -2.0 * c,
                1.0 - al / a,
            ),
            LowShelf => (
                a * (p - m * c + be),
                2.0 * a * (m - p * c),
                a * (p - m * c - be),
                p + m * c + be,
                -2.0 * (m + p * c),
                p + m * c - be,
            ),
            HighShelf => (
                a * (p + m * c + be),
                -2.0 * a * (m + p * c),
                a * (p + m * c - be),
                p - m * c + be,
                2.0 * (m - p * c),
                p - m * c - be,
            ),
        };
        self.c = [b0 / a0, b1 / a0, b2 / a0, a1 / a0, a2 / a0];
        self.flat = false;
    }
    fn run(&mut self, x: &mut [f32]) {
        if self.flat {
            return;
        }
        let [b0, b1, b2, a1, a2] = self.c;
        let [mut z1, mut z2] = self.z;
        for v in x {
            let i = *v as f64;
            let y = b0 * i + z1;
            z1 = b1 * i - a1 * y + z2;
            z2 = b2 * i - a2 * y;
            *v = y as f32;
        }
        self.z = [z1, z2];
    }
}

/// Bass, middle and treble, with the bands of the NAM plugin.
#[derive(Default)]
pub struct Tone {
    bands: [Biquad; 3],
    db: [f32; 3],
}
impl Tone {
    pub fn new(db: [f32; 3]) -> Self {
        let mut t = Self::default();
        (0..3).for_each(|i| t.set(i, db[i]));
        t
    }
    fn set(&mut self, i: usize, db: f32) {
        self.db[i] = db;
        let (shape, hz, q) = match i {
            0 => (Shape::LowShelf, 150.0, std::f32::consts::FRAC_1_SQRT_2),
            1 => (Shape::Bell, 425.0, if db >= 0.0 { 0.7 } else { 1.5 }),
            _ => (Shape::HighShelf, 1800.0, std::f32::consts::FRAC_1_SQRT_2),
        };
        self.bands[i].set(shape, hz, db, q);
    }
    pub fn run(&mut self, target: [f32; 3], x: &mut [f32]) {
        let alpha = 1.0 - (-(x.len() as f32) / (SR * 0.02)).exp();
        for (i, &t) in target.iter().enumerate() {
            if self.db[i] != t {
                let v = self.db[i] + alpha * (t - self.db[i]);
                self.set(i, if (v - t).abs() < 1e-3 { t } else { v });
            }
            self.bands[i].run(x);
        }
    }
    pub fn clear(&mut self) {
        self.bands.iter_mut().for_each(|b| b.z = [0.0; 2]);
    }
}

/// On, low cut, high cut, then frequency, gain and Q of five bands.
pub const PARAMS: usize = 18;
pub type Settings = [f32; PARAMS];

#[derive(Clone, Copy, Default)]
struct Bank([Biquad; 7]);
impl Bank {
    fn new(s: &Settings) -> Self {
        let mut b = Self::default();
        if s[0] != 0.0 {
            const Q: f32 = std::f32::consts::FRAC_1_SQRT_2;
            b.0[0].set(Shape::LowCut, s[1], 0.0, Q);
            for i in 0..5 {
                let shape = match i {
                    0 => Shape::LowShelf,
                    4 => Shape::HighShelf,
                    _ => Shape::Bell,
                };
                let v = &s[3 + i * 3..];
                b.0[i + 1].set(shape, v[0], v[1], v[2]);
            }
            b.0[6].set(Shape::HighCut, s[2], 0.0, Q);
        }
        b
    }
    fn run(&mut self, x: &mut [f32]) {
        self.0.iter_mut().for_each(|b| b.run(x));
    }
}

/// Five bands and two cuts. Every change is a 10 ms crossfade of two banks.
pub struct Parametric {
    now: Bank,
    next: Bank,
    settings: Settings,
    fade: usize,
}
impl Parametric {
    const FADE: usize = 480;
    pub fn new(s: Settings) -> Self {
        Self {
            now: Bank::new(&s),
            next: Bank::default(),
            settings: s,
            fade: 0,
        }
    }
    pub fn run(&mut self, target: &Settings, x: &mut [f32]) {
        if self.fade == 0 && *target != self.settings {
            self.settings = *target;
            self.next = Bank::new(target);
            self.fade = Self::FADE;
        }
        if self.fade == 0 {
            return self.now.run(x);
        }
        let mut buf = [0.0; crate::MAX_BLOCK];
        let other = &mut buf[..x.len()];
        other.copy_from_slice(x);
        self.now.run(x);
        self.next.run(other);
        for (x, o) in x.iter_mut().zip(&*other) {
            let t = 1.0 - self.fade as f32 / Self::FADE as f32;
            *x += t * (o - *x);
            self.fade = self.fade.saturating_sub(1);
        }
        if self.fade == 0 {
            self.now = self.next;
        }
    }
    pub fn clear(&mut self) {
        for b in self.now.0.iter_mut().chain(&mut self.next.0) {
            b.z = [0.0; 2];
        }
    }
}

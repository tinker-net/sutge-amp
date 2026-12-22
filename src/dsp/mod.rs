//! Everything around the captures: tone, dynamics, effects, tuner and metronome.
pub mod delay;
pub mod dynamics;
pub mod eq;
#[rustfmt::skip]
pub mod faust;
pub mod metronome;
pub mod modulation;
pub mod reverb;
pub mod tuner;

pub const SR: f32 = crate::RATE as f32;

/// A value that follows its target with a 10 ms time constant, sample by sample.
#[derive(Clone, Copy, Default)]
pub struct Glide(pub f32);
impl Glide {
    pub fn to(&mut self, target: f32) -> f32 {
        if self.0 != target {
            self.0 += 0.002_081_16 * (target - self.0);
            if (self.0 - target).abs() < 1e-5 {
                self.0 = target;
            }
        }
        self.0
    }
}

/// How much of an effect is heard, and how long it must run after it is
/// switched off so that nothing old is left inside it.
#[derive(Default)]
pub struct Mix {
    pub wet: Glide,
    tail: usize,
}
impl Mix {
    /// False when the effect is off, silent and empty: it need not run.
    pub fn active(&mut self, target: f32, tail: usize) -> bool {
        if target > 0.0 {
            self.tail = tail;
        } else {
            self.tail = self.tail.saturating_sub(1);
        }
        target > 0.0 || self.wet.0 > 0.0 || self.tail > 0
    }
    pub fn ringing(&self) -> bool {
        self.wet.0 > 0.0
    }
}

/// Delay line. A delay of 1 is the last sample written.
pub struct Line {
    data: Box<[f32]>,
    at: usize,
}
impl Line {
    /// Holds at least `n` samples, rounded up to a power of two.
    pub fn new(n: usize) -> Self {
        Self {
            data: vec![0.0; (n + 4).next_power_of_two()].into(),
            at: 0,
        }
    }
    pub fn write(&mut self, x: f32) {
        self.data[self.at] = x;
        self.at = (self.at + 1) & (self.data.len() - 1);
    }
    fn tap(&self, n: usize) -> f32 {
        self.data[self.at.wrapping_sub(n) & (self.data.len() - 1)]
    }
    pub fn linear(&self, d: f32) -> f32 {
        let d = d.clamp(1.0, (self.data.len() - 2) as f32);
        let (n, t) = (d as usize, d.fract());
        self.tap(n) * (1.0 - t) + self.tap(n + 1) * t
    }
    pub fn cubic(&self, d: f32) -> f32 {
        let d = d.clamp(2.0, (self.data.len() - 3) as f32);
        let (n, t) = (d as usize, d.fract());
        let (p, q, r, s) = (
            self.tap(n - 1),
            self.tap(n),
            self.tap(n + 1),
            self.tap(n + 2),
        );
        q + 0.5 * t * (r - p + t * (2.0 * p - 5.0 * q + 4.0 * r - s + t * (3.0 * (q - r) + s - p)))
    }
    pub fn clear(&mut self) {
        self.data.fill(0.0);
    }
}

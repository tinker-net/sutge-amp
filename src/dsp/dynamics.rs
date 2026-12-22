//! Noise gate and compressor.
use super::{Glide, SR};

fn db(v: f32) -> f32 {
    20.0 * v.max(1e-12).log10()
}

/// Downward expander that listens to the raw guitar and acts after the amp.
/// 4:1 below a 6 dB soft knee, 30 ms peak decay, no look-ahead.
pub struct Gate {
    envelope: f32,
    pub gain: f32,
    target: f32,
    tick: u32,
}
impl Default for Gate {
    fn default() -> Self {
        Self {
            envelope: 0.0,
            gain: 1.0,
            target: 1.0,
            tick: 0,
        }
    }
}
/// Thresholds below this mean that the gate is off.
pub const GATE_OFF: f32 = -80.0;
impl Gate {
    fn attenuation(level: f32, threshold: f32) -> f32 {
        let d = level - threshold;
        if d >= 3.0 {
            0.0
        } else if d <= -3.0 {
            (3.0 * d).max(-90.0)
        } else {
            -0.25 * (3.0 - d) * (3.0 - d)
        }
    }
    /// Fills `gain` with the gain for each sample of `key`.
    pub fn run(&mut self, threshold: f32, key: &[f32], gain: &mut [f32]) {
        if threshold < GATE_OFF {
            // Opening smoothly matters: the gate may be shut when switched off.
            self.envelope = 0.0;
            self.target = 1.0;
        }
        for (x, g) in key.iter().zip(gain) {
            if threshold >= GATE_OFF {
                self.envelope = x.abs().min(1.0).max(self.envelope * 0.999_305_8);
                self.tick += 1;
                if self.tick >= 16 {
                    self.tick = 0;
                    self.target =
                        10f32.powf(Self::attenuation(db(self.envelope), threshold) / 20.0);
                }
            }
            let speed = if self.target > self.gain {
                0.020_617_8
            } else {
                0.000_059_522_04
            };
            self.gain += speed * (self.target - self.gain);
            if self.target == 1.0 && self.gain > 0.999_99 {
                self.gain = 1.0;
            }
            *g = self.gain;
        }
        if !self.envelope.is_finite() {
            self.envelope = 0.0;
        }
    }
}

/// One-knob compressor: up to -36 dB of threshold and a 6:1 ratio.
pub struct Compressor {
    level: f32,
    reduction: f32,
    mix: Glide,
}
impl Default for Compressor {
    fn default() -> Self {
        Self {
            level: 0.0,
            reduction: 0.0,
            mix: Glide(0.0),
        }
    }
}
impl Compressor {
    pub fn run(&mut self, amount: f32, x: &mut [f32]) {
        if amount == 0.0 && self.mix.0 == 0.0 {
            // Start the next time from rest.
            (self.level, self.reduction) = (0.0, 0.0);
            return;
        }
        let attack = (-1.0 / (0.005 * SR)).exp();
        let release = (-1.0 / (0.15 * SR)).exp();
        let smooth = (-2.0 / (0.005 * SR)).exp();
        let threshold = -12.0 - 24.0 * amount;
        let slope = (1.0 - smooth) * (1.0 / (1.0 + 5.0 * amount) - 1.0);
        for v in x {
            let a = v.abs();
            let k = if self.level > a { release } else { attack };
            self.level = self.level * k + (1.0 - k) * a;
            self.reduction =
                smooth * self.reduction + slope * (db(self.level) - threshold).max(0.0);
            let wet = *v * 10f32.powf(0.05 * self.reduction);
            *v += self.mix.to((amount > 0.0) as u8 as f32) * (wet - *v);
        }
        if !self.level.is_finite() {
            *self = Self::default();
        }
    }
}

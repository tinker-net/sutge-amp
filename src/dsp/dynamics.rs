//! Noise gate and compressor.
use super::{Glide, SR};

fn db(v: f32) -> f32 {
    20.0 * v.max(1e-12).log10()
}

/// Noise gate that listens to the raw guitar and acts after the amp.
///
/// It hears only where a guitar is strong, so neither mains hum nor the whine of
/// a charger hold it open. It opens at the threshold and starts to close 6 dB
/// below, or it would flutter. A note that fades is let go gently; one that is
/// muted is cut short.
pub struct Gate {
    high: [f32; 2],
    low: [f32; 2],
    /// Level heard, linear.
    pub envelope: f32,
    /// The same, slower and in dB, to tell a mute from a decay.
    slow: f32,
    pub open: bool,
    muted: bool,
    /// Gain in dB while closing.
    fall: f32,
    gain: f32,
    tick: u32,
}
impl Default for Gate {
    fn default() -> Self {
        Self {
            high: [0.0; 2],
            low: [0.0; 2],
            envelope: 0.0,
            slow: -120.0,
            open: true,
            muted: false,
            fall: 0.0,
            gain: 1.0,
            tick: 0,
        }
    }
}
/// Thresholds below this mean that the gate is off.
pub const GATE_OFF: f32 = -80.0;
impl Gate {
    const STEP: u32 = 16;
    fn listen(&mut self, x: f32) -> f32 {
        // One-pole filters at 90 Hz and 1500 Hz, twice each.
        let mut v = x.clamp(-1.0, 1.0);
        for z in &mut self.high {
            *z += 0.011_711 * (v - *z);
            v -= *z;
        }
        for z in &mut self.low {
            *z += 0.178_28 * (v - *z);
            v = *z;
        }
        v
    }
    fn decide(&mut self, threshold: f32) {
        let level = db(self.envelope);
        if level > threshold {
            (self.open, self.muted, self.fall) = (true, false, 0.0);
        } else if level < threshold - 6.0 {
            if self.open {
                self.open = false;
                self.muted = false;
            }
            self.muted |= self.slow - level > 9.0;
            // In dB for each second.
            let speed = if self.muted { 500.0 } else { 70.0 };
            self.fall = (self.fall - speed * Self::STEP as f32 / SR).max(-90.0);
        }
        self.slow += 0.002_2 * (level.max(-120.0) - self.slow);
    }
    /// Fills `gain` with the gain for each sample of `key`.
    pub fn run(&mut self, threshold: f32, key: &[f32], gain: &mut [f32]) {
        for (x, g) in key.iter().zip(gain) {
            self.envelope = self.listen(*x).abs().max(self.envelope * 0.999_305_8);
            self.tick += 1;
            if self.tick >= Self::STEP {
                self.tick = 0;
                if threshold < GATE_OFF {
                    (self.open, self.muted, self.fall) = (true, false, 0.0);
                } else {
                    self.decide(threshold);
                }
            }
            let target = if self.fall == 0.0 {
                1.0
            } else {
                10f32.powf(0.05 * self.fall)
            };
            // 1 ms: fast enough for the pick, slow enough not to click.
            self.gain += 0.020_617_8 * (target - self.gain);
            if target == 1.0 && self.gain > 0.999_99 {
                self.gain = 1.0;
            }
            *g = self.gain;
        }
        if !self.envelope.is_finite() {
            *self = Self::default();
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

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs the gate over a sound given by seconds, and returns gain in dB.
    fn gate(threshold: f32, seconds: f32, f: impl Fn(f32) -> f32) -> impl Fn(f32) -> f32 {
        let x: Vec<f32> = (0..(seconds * SR) as usize)
            .map(|i| f(i as f32 / SR))
            .collect();
        let mut g = vec![0.0; x.len()];
        let mut gate = Gate::default();
        for (x, g) in x.chunks(64).zip(g.chunks_mut(64)) {
            gate.run(threshold, x, g);
        }
        move |t| db(g[(t * SR) as usize])
    }
    fn tone(hz: f32, t: f32) -> f32 {
        (std::f32::consts::TAU * hz * t).sin()
    }

    #[test]
    fn the_gate_shuts_on_a_mute_and_lets_a_note_fade() {
        let noise = |t: f32| 0.001 * (tone(100.0, t) + tone(3000.0, t));
        // Muted at 1 s: quiet at once.
        let g = gate(-50.0, 2.0, |t| {
            noise(t) + if t < 1.0 { 0.2 * tone(196.0, t) } else { 0.0 }
        });
        assert!(g(0.99) > -0.1 && g(1.4) < -60.0, "{} {}", g(0.99), g(1.4));
        // Fading 20 dB/s: -20 dB at 0 s crosses -50 at 1.5 s and -56 at 1.8 s.
        let g = gate(-50.0, 4.0, |t| {
            noise(t) + 0.1 * 10f32.powf(-t) * tone(196.0, t)
        });
        let gains: Vec<f32> = (10..390).map(|i| g(i as f32 / 100.0)).collect();
        assert!(gains.windows(2).all(|w| w[1] <= w[0] + 0.01), "flutter");
        assert!(g(1.7) > -0.5 && g(2.1) > -30.0 && g(3.5) < -60.0);
        // A new note opens it within 5 ms.
        let g = gate(-50.0, 2.0, |t| {
            noise(t) + if t > 1.5 { 0.05 * tone(330.0, t) } else { 0.0 }
        });
        assert!(
            g(1.49) < -60.0 && g(1.505) > -2.0,
            "{} {}",
            g(1.49),
            g(1.505)
        );
    }
    #[test]
    fn hum_and_whine_do_not_open_the_gate() {
        let g = gate(-50.0, 2.0, |t| {
            0.006 * tone(50.0, t) + 0.02 * tone(14_000.0, t)
        });
        assert!(g(1.9) < -60.0, "{}", g(1.9));
        let g = gate(-81.0, 1.0, |_| 0.0);
        assert_eq!(g(0.9), 0.0);
    }
}

//! Noise reduction while a note sounds, which a gate cannot do.
//!
//! For each corner frequency the signal is split in two; the part above it is
//! turned down when it holds nothing louder than the noise measured there.
//! Fully open, the two parts add up to the input again. There is no latency.
use crate::RATE;

pub const BANDS: usize = 4;
pub const CORNERS: [f32; BANDS] = [500.0, 1000.0, 2000.0, 4000.0];
/// A band is fully open this much above the measured noise, 6 dB.
const MARGIN: f32 = 2.0;
/// The most a band is turned down. Deeper cleaning was tried with a real bass and
/// rejected by ear: the noise swelled with every note, like waves.
const DEPTH: f32 = 0.75;

#[derive(Clone, Copy, Default)]
struct Band {
    low: f32,
    /// Extra high-pass poles for the detector only. Without them the
    /// fundamental would leak in and hold every band open.
    detector: [f32; 3],
    envelope: f32,
    gain: f32,
}

pub struct Cleaner {
    bands: [Band; BANDS],
    corner: [f32; BANDS],
    decay: f32,
    attack: f32,
    release: f32,
    /// Loudest level heard in each band during the last block.
    pub heard: [f32; BANDS],
}

impl Default for Cleaner {
    fn default() -> Self {
        let pole = |seconds: f32| 1.0 - (-1.0 / (seconds * RATE as f32)).exp();
        Self {
            bands: [Band {
                gain: 1.0,
                ..Default::default()
            }; BANDS],
            corner: CORNERS.map(|f| pole(1.0 / (std::f32::consts::TAU * f))),
            decay: 1.0 - pole(0.25),
            attack: pole(0.0005),
            release: pole(0.4),
            heard: [0.0; BANDS],
        }
    }
}

impl Cleaner {
    /// `noise` is the level of [`Cleaner::heard`] with the strings muted. A band
    /// with zero noise is left alone.
    pub fn process(&mut self, on: bool, noise: &[f32; BANDS], x: &mut [f32]) {
        self.heard = [0.0; BANDS];
        for v in x.iter_mut() {
            for (i, b) in self.bands.iter_mut().enumerate() {
                let k = self.corner[i];
                b.low += k * (*v - b.low);
                let high = *v - b.low;
                let mut d = high;
                for s in &mut b.detector {
                    *s += k * (d - *s);
                    d -= *s;
                }
                b.envelope = d.abs().max(b.envelope * self.decay);
                self.heard[i] = self.heard[i].max(b.envelope);
                let open = noise[i] * MARGIN;
                let target = if on && b.envelope < open {
                    (b.envelope / open).powf(1.5).max(DEPTH)
                } else {
                    1.0
                };
                let speed = if target > b.gain {
                    self.attack
                } else {
                    self.release
                };
                b.gain += speed * (target - b.gain);
                if target == 1.0 && b.gain > 0.9999 {
                    b.gain = 1.0;
                }
                // Untouched, not merely close, when the band is open.
                if b.gain < 1.0 {
                    *v = b.low + b.gain * high;
                }
            }
        }
        if self
            .bands
            .iter()
            .any(|b| !b.low.is_finite() || !b.envelope.is_finite())
        {
            *self = Self::default();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tone(hz: f32, level: f32, n: usize) -> Vec<f32> {
        let w = std::f32::consts::TAU * hz / RATE as f32;
        (0..n).map(|i| level * (i as f32 * w).sin()).collect()
    }
    #[test]
    fn removes_noise_under_a_low_note_and_nothing_else() {
        let (note, hiss) = (tone(60.0, 0.2, 144_000), tone(3000.0, 0.001, 144_000));
        let mut c = Cleaner::default();
        c.process(false, &[0.0; BANDS], &mut hiss.clone());
        let noise = c.heard;
        let mut both: Vec<f32> = note.iter().zip(&hiss).map(|(a, b)| a + b).collect();
        c.process(true, &noise, &mut both);
        // Level of one frequency, over whole cycles of both tones.
        let level = |x: &[f32], hz: f32| {
            let w = std::f32::consts::TAU * hz / RATE as f32;
            let sum = |f: fn(f32) -> f32| {
                x.iter()
                    .enumerate()
                    .map(|(i, v)| (v * f((i % 48_000) as f32 * w)) as f64)
                    .sum::<f64>()
            };
            sum(f32::sin).hypot(sum(f32::cos)) / x.len() as f64 * 2.0
        };
        let settled = &both[96_000..];
        let cut = 20.0 * (level(settled, 3000.0) / 0.001).log10();
        assert!((-10.0..-5.0).contains(&cut), "noise {cut:.1} dB");
        let kept = 20.0 * (level(settled, 60.0) / 0.2).log10();
        assert!(kept.abs() < 0.2, "note {kept:.2} dB");
    }
    #[test]
    fn bright_playing_and_off_are_untouched() {
        let x = tone(5000.0, 0.1, 9600);
        let (mut on, mut off) = (x.clone(), x.clone());
        Cleaner::default().process(true, &[0.001; BANDS], &mut on);
        Cleaner::default().process(false, &[0.001; BANDS], &mut off);
        assert_eq!(off, x);
        assert_eq!(on[480..], x[480..]);
    }
}

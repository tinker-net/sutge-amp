//! Digital delay, analogue pedal and tape echo, mono or stereo.
//!
//! All three are one loop. In the last two each repeat passes again through the
//! same wear: it loses top and bass, is rounded when loud, and drifts in time.
use super::{Glide, Line, Mix, SR};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Digital,
    Analog,
    Tape,
}

/// Wear of one pass, for a character `c` from 0 to 1.
struct Wear {
    /// Low pass and high pass, as one-pole coefficients.
    top: f32,
    bass: f32,
    /// Slow drift and fast flutter, in samples.
    drift: f32,
    flutter: f32,
    drive: f32,
}
impl Kind {
    fn wear(self, c: f32) -> Wear {
        match self {
            // Dark from the start, steady, soft.
            Kind::Analog => Wear {
                top: 0.42 - 0.22 * c,
                bass: 0.013,
                drift: 2.0 + 5.0 * c,
                flutter: 0.0,
                drive: 0.7 + 1.1 * c,
            },
            // Open and fresh when clean; unsteady and saturated when worn.
            _ => Wear {
                top: 0.66 - 0.30 * c,
                bass: 0.0085,
                drift: 3.0 + 17.0 * c * c,
                flutter: 0.3 + 1.5 * c,
                drive: 0.9 + 1.9 * c,
            },
        }
    }
}

struct Side {
    line: Line,
    low: [f32; 2],
    bass: f32,
    last: f32,
}
impl Side {
    fn new() -> Self {
        Self {
            line: Line::new(49_000),
            low: [0.0; 2],
            bass: 0.0,
            last: 0.0,
        }
    }
}

#[derive(Clone, Copy)]
pub struct Params {
    pub amount: f32,
    pub ms: f32,
    pub feedback: f32,
    pub character: f32,
}

pub struct Delay {
    kind: Kind,
    /// Repeats jump from side to side. Only for stereo.
    ping: bool,
    sides: Vec<Side>,
    mix: Mix,
    samples: f32,
    feedback: Glide,
    character: Glide,
    /// Three slow movements that never line up again.
    phase: [f32; 3],
}

impl Delay {
    pub fn new(kind: Kind, stereo: bool, ping: bool, p: Params) -> Self {
        Self {
            kind,
            ping: ping && stereo,
            sides: (0..1 + stereo as usize).map(|_| Side::new()).collect(),
            mix: Mix::default(),
            samples: p.ms * 48.0,
            feedback: Glide(p.feedback),
            character: Glide(p.character),
            phase: [0.0; 3],
        }
    }
    /// Time for the repeats to fade by 100 dB.
    fn drain(&self, p: &Params) -> usize {
        let f = p.feedback.clamp(0.0, 0.85) as f64;
        let repeats = if f > 0.0 {
            (1e-5f64.ln() / f.ln()).ceil()
        } else {
            0.0
        };
        ((repeats + 2.0) * p.ms as f64 * 48.0).clamp(48e3, 2.88e6) as usize
    }
    /// Whether something is still to be heard.
    pub fn sounding(&self) -> bool {
        self.mix.ringing()
    }
    /// With `ring`, no more guitar goes in but the repeats go on.
    pub fn run(&mut self, p: Params, ring: bool, x: [&mut [f32]; 2]) {
        let drain = self.drain(&p);
        let [left, right] = x;
        for i in 0..left.len() {
            if !self.mix.active(p.amount, drain) {
                self.samples = p.ms * 48.0;
                return;
            }
            // The time glides like a tape motor instead of jumping.
            self.samples += 0.0002 * (p.ms * 48.0 - self.samples);
            let feedback = self.feedback.to(p.feedback);
            let c = self.character.to(p.character);
            let wet_gain = self.mix.wet.to(p.amount);
            let worn = self.kind != Kind::Digital;
            let w = self.kind.wear(c);
            if worn {
                for (p, hz) in self.phase.iter_mut().zip([0.43, 0.171, 6.3]) {
                    *p = (*p + hz / SR).fract();
                }
            }
            let mut dry = [left[i], right.get(i).copied().unwrap_or(0.0)];
            let input = if p.amount > 0.0 && !ring {
                dry
            } else {
                [0.0; 2]
            };
            let sum = 0.5 * (input[0] + input[1]);
            let before = [
                self.sides[0].last,
                self.sides.get(1).map_or(0.0, |s| s.last),
            ];
            for (n, s) in self.sides.iter_mut().enumerate() {
                let wet = if worn {
                    // Each side drifts on its own, which opens the repeats.
                    let at = |k: usize| (TAU * (self.phase[k] + 0.31 * n as f32)).sin();
                    let d = w.drift * (at(0) + 0.6 * at(1)) + w.flutter * at(2);
                    let z = s.line.cubic(self.samples + d);
                    s.low[0] += w.top * (z - s.low[0]);
                    s.low[1] += w.top * (s.low[0] - s.low[1]);
                    s.bass += w.bass * (s.low[1] - s.bass);
                    s.low[1] - s.bass
                } else {
                    s.line.linear(self.samples)
                };
                let mut v = match (self.ping, n) {
                    (true, 0) => sum + feedback * before[1],
                    (true, _) => feedback * before[0],
                    _ => input[n] + feedback * wet,
                };
                if worn {
                    // Quiet notes pass as they are; loud ones cannot run away.
                    let u = v * w.drive;
                    v /= (1.0 + u * u).sqrt();
                }
                s.line.write(v);
                s.last = wet;
                dry[n] += wet_gain * (wet - dry[n]);
            }
            left[i] = dry[0];
            if self.sides.len() == 2 {
                right[i] = dry[1];
            }
        }
    }
    pub fn clear(&mut self) {
        self.mix = Mix::default();
        self.phase = [0.0; 3];
        for s in &mut self.sides {
            s.line.clear();
            (s.low, s.bass, s.last) = ([0.0; 2], 0.0, 0.0);
        }
    }
}

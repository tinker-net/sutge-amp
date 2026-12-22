//! Digital delay, analogue bucket brigade and tape echo, mono or stereo.
use super::{faust::Tape, Glide, Line, Mix, SR};
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Digital,
    Analog,
    Tape,
}

struct Side {
    line: Line,
    low: [f32; 2],
    head: f32,
    record: [f32; 2],
    clock: f32,
    held: f32,
    last: f32,
    tape: Option<Box<Tape>>,
}
impl Side {
    fn new(kind: Kind) -> Self {
        Self {
            line: Line::new(49_000),
            low: [0.0; 2],
            head: 0.0,
            record: [0.0; 2],
            clock: 0.0,
            held: 0.0,
            last: 0.0,
            tape: (kind == Kind::Tape).then(Tape::boxed),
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
    wow: f32,
    flutter: f32,
    /// Clock rate and filter of the bucket brigade, and what they were made for.
    bucket: (f32, f32),
    made_for: (f32, f32),
}

impl Delay {
    pub fn new(kind: Kind, stereo: bool, ping: bool, p: Params) -> Self {
        Self {
            kind,
            ping: ping && stereo,
            sides: (0..1 + stereo as usize).map(|_| Side::new(kind)).collect(),
            mix: Mix::default(),
            samples: p.ms * 48.0,
            feedback: Glide(p.feedback),
            character: Glide(p.character),
            wow: 0.0,
            flutter: 0.0,
            bucket: (1.0, 0.4),
            made_for: (-1.0, -1.0),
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
            self.wow = (self.wow + 0.45 / SR).fract();
            self.flutter = (self.flutter + 7.7 / SR).fract();
            let mut d = self.samples;
            let (f1, f2) = match self.kind {
                Kind::Digital => (1.0, 1.0),
                Kind::Analog => {
                    if self.made_for != (self.samples, c) {
                        self.made_for = (self.samples, c);
                        let clock = SR.min(4096.0 * SR / self.samples.max(960.0));
                        let hz = 12_000f32.min(clock * (0.22 + 0.16 * (1.0 - c)));
                        self.bucket = (clock / SR, 1.0 - (-TAU * hz / SR).exp());
                    }
                    (self.bucket.1, self.bucket.1)
                }
                Kind::Tape => {
                    d += (0.25 + 1.5 * c)
                        * (7.0 * (TAU * self.wow).sin() + 1.2 * (TAU * self.flutter).sin());
                    (0.58 - 0.2 * c, 0.72 - 0.14 * c)
                }
            };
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
                let mut wet = if self.kind == Kind::Tape {
                    s.line.cubic(d)
                } else {
                    s.line.linear(d)
                };
                if self.kind != Kind::Digital {
                    s.low[0] += f1 * (wet - s.low[0]);
                    s.low[1] += f2 * (s.low[0] - s.low[1]);
                    s.head += 0.018 * (s.low[1] - s.head);
                    wet = s.low[1];
                    if self.kind == Kind::Tape {
                        wet += 0.18 * s.head;
                    }
                }
                let mut v = match (self.ping, n) {
                    (true, 0) => sum + feedback * before[1],
                    (true, _) => feedback * before[0],
                    _ => input[n] + feedback * wet,
                };
                if self.kind == Kind::Analog {
                    // 4096 stages moved by a clock that depends on the time, so
                    // long delays are darker. Two filters before the sampling.
                    s.record[0] += self.bucket.1 * (v - s.record[0]);
                    s.record[1] += self.bucket.1 * (s.record[0] - s.record[1]);
                    s.clock += self.bucket.0;
                    if s.clock >= 1.0 {
                        s.clock -= 1.0;
                        s.held = s.record[1];
                    }
                    v = s.held;
                }
                if let Some(tape) = &mut s.tape {
                    tape.character(c);
                    v = tape.one(v);
                    v = if v.is_finite() {
                        v.clamp(-2.0, 2.0)
                    } else {
                        0.0
                    };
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
        (self.wow, self.flutter) = (0.0, 0.0);
        for s in &mut self.sides {
            s.line.clear();
            (s.low, s.head, s.record) = ([0.0; 2], 0.0, [0.0; 2]);
            (s.clock, s.held, s.last) = (0.0, 0.0, 0.0);
            if let Some(t) = &mut s.tape {
                t.instance_clear();
            }
        }
    }
}

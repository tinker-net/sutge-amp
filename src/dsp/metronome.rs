//! Click counted in samples, so it never drifts and no sound change moves it.
use super::SR;

const LEN: usize = 960;

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Settings {
    pub on: bool,
    pub bpm: u32,
    pub beats: u32,
    pub volume: f32,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            on: false,
            bpm: 120,
            beats: 4,
            volume: 0.15,
        }
    }
}

pub struct Metronome {
    normal: [f32; LEN],
    accent: [f32; LEN],
    now: Settings,
    beat: u32,
    accented: bool,
    tick: usize,
    until: f64,
}
impl Default for Metronome {
    fn default() -> Self {
        let click = |hz: f64| {
            std::array::from_fn(|i| {
                let t = i as f64 / SR as f64;
                let edge = (i as f64 / 24.0).min(1.0).min((LEN - 1 - i) as f64 / 48.0);
                (edge * (-t * 250.0).exp() * (std::f64::consts::TAU * hz * t).sin()) as f32
            })
        };
        Self {
            normal: click(1000.0),
            accent: click(1600.0),
            now: Settings::default(),
            beat: 0,
            accented: false,
            tick: LEN,
            until: 0.0,
        }
    }
}
impl Metronome {
    /// Adds the click to both sides. Returns the beat that starts here, from 1.
    pub fn run(&mut self, s: Settings, out: [&mut [f32]; 2]) -> u32 {
        if s != self.now {
            if s.on && !self.now.on {
                (self.until, self.beat, self.tick) = (0.0, 0, LEN);
            } else {
                // Keep the place inside the beat when the tempo changes.
                self.until *= self.now.bpm as f64 / s.bpm.max(1) as f64;
            }
            self.beat %= s.beats.max(1);
            self.now = s;
        }
        let mut started = 0;
        let [left, right] = out;
        for (l, r) in left.iter_mut().zip(right) {
            if s.on {
                if self.until <= 0.0 {
                    started = self.beat + 1;
                    self.accented = self.beat == 0;
                    self.beat = (self.beat + 1) % s.beats.max(1);
                    self.tick = 0;
                    self.until += SR as f64 * 60.0 / s.bpm.max(1) as f64;
                }
                self.until -= 1.0;
            }
            // A click that has started always ends.
            if self.tick < LEN {
                let v = s.volume
                    * if self.accented {
                        self.accent[self.tick]
                    } else {
                        0.65 * self.normal[self.tick]
                    };
                *l += v;
                *r += v;
                self.tick += 1;
            }
        }
        started
    }
}

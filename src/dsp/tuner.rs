//! Chromatic tuner: YIN on the guitar decimated to 8 kHz. The work is spread
//! evenly, a few lags every 64 samples, so it never makes a slow block.
const N: usize = 1280;
const MAX_LAG: usize = 267;
const MIN_LAG: usize = 6;
const TAPS: usize = 48;
const HOP: usize = 320;
const LAGS_PER_STEP: usize = 16;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Reading {
    pub hz: f32,
    pub confidence: f32,
}

pub struct Tuner {
    filter: [f32; TAPS],
    history: [f32; TAPS],
    at: usize,
    decimate: usize,
    ring: [f32; N],
    head: usize,
    filled: usize,
    since: usize,
    x: [f32; N],
    raw: [f32; MAX_LAG + 1],
    d: [f32; MAX_LAG + 1],
    sum: f32,
    /// Next lag to compute; zero while waiting for audio.
    lag: usize,
    frames: usize,
}
impl Default for Tuner {
    fn default() -> Self {
        // Windowed-sinc low pass at 2.8 kHz with unity gain.
        let pi = std::f64::consts::PI;
        let h: [f64; TAPS] = std::array::from_fn(|i| {
            let (t, fc) = (i as f64 - (TAPS - 1) as f64 / 2.0, 2800.0 / 48000.0);
            let w = 2.0 * pi * i as f64 / (TAPS - 1) as f64;
            (2.0 * pi * fc * t).sin() / (pi * t) * (0.42 - 0.5 * w.cos() + 0.08 * (2.0 * w).cos())
        });
        let total: f64 = h.iter().sum();
        Self {
            filter: h.map(|v| (v / total) as f32),
            history: [0.0; TAPS],
            at: 0,
            decimate: 0,
            ring: [0.0; N],
            head: 0,
            filled: 0,
            since: 0,
            x: [0.0; N],
            raw: [0.0; MAX_LAG + 1],
            d: [1.0; MAX_LAG + 1],
            sum: 0.0,
            lag: 0,
            frames: 0,
        }
    }
}
impl Tuner {
    /// A new reading, about 25 times a second. Zero hertz means no clear note.
    pub fn run(&mut self, input: &[f32]) -> Option<Reading> {
        let mut out = None;
        for &x in input {
            self.history[self.at] = if x.is_finite() { x } else { 0.0 };
            self.at = (self.at + 1) % TAPS;
            self.decimate += 1;
            if self.decimate == 6 {
                self.decimate = 0;
                let (new, old) = self.history.split_at(self.at);
                let y = old
                    .iter()
                    .chain(new)
                    .zip(self.filter.iter().rev())
                    .map(|(x, h)| x * h)
                    .sum();
                self.ring[self.head] = y;
                self.head = (self.head + 1) % N;
                self.filled = (self.filled + 1).min(N);
                self.since += 1;
            }
            self.frames += 1;
            if self.frames == 64 {
                self.frames = 0;
                out = self.step().or(out);
            }
        }
        out
    }
    fn step(&mut self) -> Option<Reading> {
        if self.lag == 0 {
            if self.filled < N || self.since < HOP {
                return None;
            }
            self.since = 0;
            for i in 0..N {
                self.x[i] = self.ring[(self.head + i) % N];
            }
            let mean = self.x.iter().sum::<f32>() / N as f32;
            self.x.iter_mut().for_each(|v| *v -= mean);
            if self.x.iter().map(|v| v * v).sum::<f32>() / (N as f32) < 1e-8 {
                return Some(Reading::default());
            }
            (self.lag, self.sum) = (1, 0.0);
        }
        for k in self.lag..(self.lag + LAGS_PER_STEP).min(MAX_LAG + 1) {
            let v: f32 = self.x[..N - MAX_LAG]
                .iter()
                .zip(&self.x[k..])
                .map(|(a, b)| (a - b) * (a - b))
                .sum();
            self.raw[k] = v;
            self.sum += v;
            self.d[k] = if self.sum > 0.0 {
                v * k as f32 / self.sum
            } else {
                1.0
            };
        }
        self.lag += LAGS_PER_STEP;
        if self.lag <= MAX_LAG {
            return None;
        }
        self.lag = 0;
        let d = &self.d;
        let best = (MIN_LAG..MAX_LAG).find(|&k| d[k] < 0.2 && d[k] <= d[k - 1] && d[k] <= d[k + 1]);
        Some(best.map_or(Reading::default(), |k| {
            let (a, b, c) = (self.raw[k - 1], self.raw[k], self.raw[k + 1]);
            let curve = a - 2.0 * b + c;
            let shift = if curve > 1e-10 {
                (0.5 * (a - c) / curve).clamp(-0.5, 0.5)
            } else {
                0.0
            };
            let hz = 8000.0 / (k as f32 + shift);
            if (30.0..=1200.0).contains(&hz) {
                Reading {
                    hz,
                    confidence: 1.0 - d[k],
                }
            } else {
                Reading::default()
            }
        }))
    }
}

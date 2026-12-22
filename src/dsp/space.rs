//! The reverb: room, hall, plate and spring.
//!
//! The first three are a network of eight delays that feed each other through a
//! lossless matrix, so energy spreads evenly instead of ringing at a few notes.
//! Each delay loses exactly what the decay time asks for, more at the top, and
//! drifts a little to break up what resonance is left. Every delay is longer
//! than a chunk, so whole chunks are computed at once. The spring is a chain of
//! all-pass filters inside a delay loop: low notes run ahead of high ones, which
//! is the chirp of a real tank, and each bounce chirps more than the last.
use super::{Line, SR};
use crate::CHUNK;
use std::f32::consts::TAU;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Character {
    Room,
    Hall,
    Plate,
    Spring,
}

type Chunk = [f32; CHUNK];

/// One-pole low pass.
#[derive(Clone, Copy, Default)]
struct Low(f32);
impl Low {
    fn to(&mut self, k: f32, x: f32) -> f32 {
        self.0 += k * (x - self.0);
        self.0
    }
}
fn pole(hz: f32) -> f32 {
    1.0 - (-TAU * hz / SR).exp()
}

/// Delay line that moves in whole chunks.
struct Ring {
    data: Box<[f32]>,
    at: usize,
}
impl Ring {
    fn new(longest: usize) -> Self {
        let n = (longest + 2 * CHUNK).next_power_of_two();
        Self {
            data: vec![0.0; n].into(),
            at: 0,
        }
    }
    /// What entered `delay` samples before each of the next ones. The delay is
    /// at least the length of `out`.
    fn read(&self, delay: usize, out: &mut [f32]) {
        let n = self.data.len();
        let from = (self.at + n - delay) & (n - 1);
        let first = out.len().min(n - from);
        out[..first].copy_from_slice(&self.data[from..from + first]);
        let rest = out.len() - first;
        out[first..].copy_from_slice(&self.data[..rest]);
    }
    fn write(&mut self, x: &Chunk) {
        self.data[self.at..self.at + CHUNK].copy_from_slice(x);
        self.at = (self.at + CHUNK) & (self.data.len() - 1);
    }
    /// Cubic reading for a delay that moves by `step` each sample.
    fn drift(&self, delay: f32, step: f32) -> Chunk {
        let whole = delay as usize;
        let mut x = [0.0f32; CHUNK + 3];
        self.read(whole + 2, &mut x);
        let t = delay - whole as f32;
        std::array::from_fn(|i| {
            let (s, r, q, p) = (x[i], x[i + 1], x[i + 2], x[i + 3]);
            let t = t + step * i as f32;
            q + 0.5
                * t
                * (r - p + t * (2.0 * p - 5.0 * q + 4.0 * r - s + t * (3.0 * (q - r) + s - p)))
        })
    }
}

struct AllPass {
    ring: Ring,
    length: usize,
}
impl AllPass {
    fn new(length: usize) -> Self {
        Self {
            ring: Ring::new(length),
            length,
        }
    }
    fn run(&mut self, g: f32, x: &mut Chunk) {
        let mut z = [0.0; CHUNK];
        self.ring.read(self.length, &mut z);
        let mut v = [0.0; CHUNK];
        for i in 0..CHUNK {
            v[i] = x[i] - g * z[i];
            x[i] = z[i] + g * v[i];
        }
        self.ring.write(&v);
    }
}

struct Shape {
    /// Delays of the network, in samples: no common factors.
    lines: [usize; 8],
    /// All-pass filters inside each of them, and before them for each side.
    inner: [usize; 8],
    diffuse: [[usize; 4]; 2],
    spread: f32,
    /// First reflections: delay and gain, for each side.
    early: &'static [[(usize, f32); 2]],
    /// Wait before the network, in samples.
    wait: usize,
    /// Decay at the top compared with the rest.
    top: f32,
    cut: [f32; 2],
    drift: f32,
    /// Of the reflections, of the first wash and of the network.
    level: [f32; 3],
}
const ROOM: Shape = Shape {
    lines: [2111, 2389, 2677, 2917, 3203, 3491, 3761, 4057],
    inner: [457, 523, 587, 659, 727, 797, 863, 937],
    diffuse: [[113, 163, 241, 331], [127, 173, 229, 349]],
    spread: 0.62,
    early: &[
        [(211, 0.84), (263, 0.80)],
        [(397, -0.67), (353, 0.70)],
        [(569, 0.58), (631, -0.55)],
        [(743, 0.49), (811, 0.47)],
        [(983, -0.42), (919, -0.43)],
        [(1213, 0.35), (1277, 0.33)],
        [(1481, 0.29), (1423, -0.30)],
        [(1693, -0.24), (1777, 0.23)],
    ],
    wait: CHUNK,
    top: 0.42,
    cut: [110.0, 7000.0],
    drift: 7.0,
    level: [0.34, 0.25, 0.30],
};
const HALL: Shape = Shape {
    lines: [4327, 4801, 5279, 5801, 6317, 6833, 7411, 7993],
    inner: [883, 997, 1103, 1217, 1327, 1439, 1553, 1667],
    diffuse: [[181, 277, 431, 613], [193, 263, 449, 593]],
    spread: 0.66,
    early: &[
        [(911, 0.50), (1031, 0.48)],
        [(1429, -0.42), (1301, 0.43)],
        [(1973, 0.35), (2113, -0.33)],
    ],
    wait: 960,
    top: 0.38,
    cut: [90.0, 6000.0],
    drift: 13.0,
    level: [0.25, 0.16, 0.34],
};
const PLATE: Shape = Shape {
    lines: [2251, 2531, 2789, 3079, 3361, 3673, 3967, 4253],
    inner: [619, 709, 797, 887, 977, 1069, 1163, 1259],
    diffuse: [[67, 109, 179, 263], [73, 101, 191, 251]],
    spread: 0.7,
    early: &[],
    wait: CHUNK,
    top: 0.55,
    cut: [140.0, 12000.0],
    drift: 9.0,
    level: [0.0, 0.42, 0.30],
};

struct Network {
    shape: &'static Shape,
    before: [Ring; 2],
    diffuse: [[AllPass; 4]; 2],
    lines: [Ring; 8],
    inner: [AllPass; 8],
    filter: [[Low; 2]; 2],
    damp: [Low; 8],
    gain: [f32; 8],
    pole: [f32; 8],
    clock: f32,
    drift: [f32; 8],
}
impl Network {
    fn new(shape: &'static Shape) -> Self {
        Self {
            shape,
            before: std::array::from_fn(|_| Ring::new(2400)),
            diffuse: shape.diffuse.map(|d| d.map(AllPass::new)),
            lines: shape.lines.map(|n| Ring::new(n + 32)),
            inner: shape.inner.map(AllPass::new),
            filter: Default::default(),
            damp: Default::default(),
            gain: [0.0; 8],
            pole: [1.0; 8],
            clock: 0.0,
            drift: [0.0; 8],
        }
    }
    fn decay(&mut self, seconds: f32) {
        for i in 0..8 {
            let n = (self.shape.lines[i] + self.shape.inner[i]) as f32;
            let keep = |t: f32| 0.001f32.powf(n / (SR * t));
            // The filter gives the first gain at 0 Hz and the second at the top.
            let ratio = keep(seconds * self.shape.top) / keep(seconds);
            self.gain[i] = keep(seconds);
            self.pole[i] = 2.0 * ratio / (1.0 + ratio);
        }
    }
    fn run(&mut self, x: [&Chunk; 2]) -> [Chunk; 2] {
        let s = self.shape;
        let (high, low) = (pole(s.cut[0]), pole(s.cut[1]));
        let mut out = [[0.0f32; CHUNK]; 2];
        let mut wash = [[0.0f32; CHUNK]; 2];
        for c in 0..2 {
            let f = &mut self.filter[c];
            let v: Chunk = std::array::from_fn(|k| {
                let v = x[c][k] - f[0].to(high, x[c][k]);
                f[1].to(low, v)
            });
            self.before[c].write(&v);
            let mut z = [0.0; CHUNK];
            for tap in s.early {
                self.before[c].read(tap[c].0 + CHUNK, &mut z);
                let g = s.level[0] * tap[c].1;
                out[c].iter_mut().zip(&z).for_each(|(o, z)| *o += g * z);
            }
            let w = &mut wash[c];
            self.before[c].read(s.wait, w);
            for d in &mut self.diffuse[c] {
                d.run(s.spread, w);
            }
            let g = s.level[1];
            out[c].iter_mut().zip(&*w).for_each(|(o, w)| *o += g * w);
        }

        self.clock = (self.clock + CHUNK as f32 / SR) % 1000.0;
        let mut z = [[0.0f32; CHUNK]; 8];
        for (i, z) in z.iter_mut().enumerate() {
            let hz = 0.31 + 0.083 * i as f32;
            let to = s.drift * (TAU * (hz * self.clock + 0.137 * i as f32)).sin();
            let from = std::mem::replace(&mut self.drift[i], to);
            let delay = s.lines[i] as f32 + from;
            *z = self.lines[i].drift(delay, (to - from) / CHUNK as f32);
            // A second reading halfway fills the gaps of the first bounces.
            let mut half = [0.0; CHUNK];
            self.lines[i].read(s.lines[i] * 7 / 17, &mut half);
            let g = [s.level[2], -s.level[2]][(i >> 1) & 1] * 0.7;
            let side = &mut out[i & 1];
            side.iter_mut().zip(&half).for_each(|(o, h)| *o += g * h);
            let (d, k, g) = (&mut self.damp[i], self.pole[i], self.gain[i]);
            z.iter_mut().for_each(|z| *z = g * d.to(k, *z));
            self.inner[i].run(0.55, z);
        }
        const SIGNS: [[f32; 8]; 2] = [
            [1.0, 1.0, -1.0, 1.0, 1.0, -1.0, 1.0, -1.0],
            [1.0, -1.0, 1.0, 1.0, -1.0, -1.0, 1.0, 1.0],
        ];
        for (o, signs) in out.iter_mut().zip(SIGNS) {
            for (z, sign) in z.iter().zip(signs) {
                let g = s.level[2] * sign;
                o.iter_mut().zip(z).for_each(|(o, z)| *o += g * z);
            }
        }
        // Hadamard matrix: every delay feeds all the others alike.
        for span in [4, 2, 1] {
            for i in (0..8).filter(|i| i & span == 0) {
                for k in 0..CHUNK {
                    let (a, b) = (z[i][k], z[i + span][k]);
                    (z[i][k], z[i + span][k]) = (a + b, a - b);
                }
            }
        }
        for (i, z) in z.iter_mut().enumerate() {
            let w = &wash[i & 1];
            z.iter_mut()
                .zip(w)
                .for_each(|(z, w)| *z = *z * 0.353_553_4 + w);
            self.lines[i].write(z);
        }
        out
    }
    fn clear(&mut self) {
        let all = self.diffuse.iter_mut().flatten().chain(&mut self.inner);
        let rings = all.map(|a| &mut a.ring);
        rings
            .chain(&mut self.before)
            .chain(&mut self.lines)
            .for_each(|r| r.data.fill(0.0));
        self.filter = Default::default();
        self.damp = Default::default();
        (self.clock, self.drift) = (0.0, [0.0; 8]);
    }
}

/// Filters in the chain of a spring, and their stretch in samples.
const SECTIONS: usize = 84;
const STRETCH: usize = 6;
struct Coil {
    /// What enters each section, and what leaves the last: the past, then now.
    past: Box<[[f32; STRETCH]; SECTIONS + 1]>,
    a: f32,
    line: Line,
    length: usize,
    gain: f32,
    low: [Low; 4],
    dc: Low,
}
impl Coil {
    fn new(a: f32, length: usize) -> Self {
        Self {
            past: Box::new([[0.0; STRETCH]; SECTIONS + 1]),
            a,
            line: Line::new(length + CHUNK),
            length,
            gain: 0.0,
            low: Default::default(),
            dc: Low(0.0),
        }
    }
    fn decay(&mut self, seconds: f32) {
        // Time round the loop for low notes: the line and the whole chain.
        let chain = SECTIONS as f32 * STRETCH as f32 * (1.0 - self.a) / (1.0 + self.a);
        let keep = 0.001f32.powf((self.length as f32 + chain) / (SR * seconds));
        // The filters of the loop take a little on each pass, given back here.
        self.gain = (keep / 0.982).min(0.985);
    }
    /// What comes back from the far end of the spring.
    fn back(&self) -> Chunk {
        std::array::from_fn(|i| self.gain * self.line.tap(self.length - i))
    }
    fn run(&mut self, mut now: Chunk) -> Chunk {
        let (k, loss, high) = (pole(4200.0), pole(6500.0), pole(35.0));
        for s in 0..SECTIONS {
            let mut wide = [0.0f32; STRETCH + CHUNK];
            let mut y = [0.0f32; STRETCH + CHUNK];
            wide[..STRETCH].copy_from_slice(&self.past[s]);
            wide[STRETCH..].copy_from_slice(&now);
            y[..STRETCH].copy_from_slice(&self.past[s + 1]);
            // Four at a time: none needs another of the same group.
            for at in (STRETCH..STRETCH + CHUNK).step_by(4) {
                let mut g = [0.0f32; 4];
                for (j, g) in g.iter_mut().enumerate() {
                    *g = self.a * (wide[at + j] - y[at + j - STRETCH]) + wide[at + j - STRETCH];
                }
                y[at..at + 4].copy_from_slice(&g);
            }
            self.past[s].copy_from_slice(&wide[CHUNK..]);
            now.copy_from_slice(&y[STRETCH..]);
        }
        self.past[SECTIONS].copy_from_slice(&now[CHUNK - STRETCH..]);
        now.map(|mut y| {
            let [a, b, c, d] = &mut self.low;
            y = b.to(loss, a.to(loss, y));
            y -= self.dc.to(high, y);
            self.line.write(y);
            d.to(k, c.to(k, y))
        })
    }
    fn clear(&mut self) {
        self.past.iter_mut().for_each(|p| p.fill(0.0));
        self.line.clear();
        self.low = Default::default();
        self.dc = Low(0.0);
    }
}

enum Body {
    Network(Box<Network>),
    /// Three springs: one in the middle and one for each side.
    Spring(Box<[Coil; 3]>),
}
pub struct Space(Body);
impl Space {
    pub fn new(c: Character) -> Self {
        let network = |s| Body::Network(Box::new(Network::new(s)));
        Self(match c {
            Character::Room => network(&ROOM),
            Character::Hall => network(&HALL),
            Character::Plate => network(&PLATE),
            Character::Spring => Body::Spring(Box::new([
                Coil::new(0.62, 1583),
                Coil::new(0.58, 1801),
                Coil::new(0.60, 2003),
            ])),
        })
    }
    pub fn decay(&mut self, seconds: f32) {
        match &mut self.0 {
            Body::Network(n) => n.decay(seconds),
            Body::Spring(s) => s.iter_mut().for_each(|s| s.decay(seconds)),
        }
    }
    /// Only the reverb comes out. Blocks are multiples of `CHUNK`.
    pub fn run(&mut self, x: [&[f32]; 2], out: [&mut [f32]; 2]) {
        let [left, right] = out;
        let chunks = x[0].chunks_exact(CHUNK).zip(x[1].chunks_exact(CHUNK));
        let sides = left
            .chunks_exact_mut(CHUNK)
            .zip(right.chunks_exact_mut(CHUNK));
        for ((a, b), (l, r)) in chunks.zip(sides) {
            let (Ok(a), Ok(b)) = (a.try_into(), b.try_into()) else {
                unreachable!("chunks_exact gives exact chunks")
            };
            let (a, b): (&Chunk, &Chunk) = (a, b);
            let y = match &mut self.0 {
                Body::Network(n) => n.run([a, b]),
                Body::Spring(s) => {
                    let mono: Chunk = std::array::from_fn(|i| 0.5 * (a[i] + b[i]));
                    // The springs hang from the same plate: each one gets part
                    // of what the others return, and none rings on its own.
                    let back = [s[0].back(), s[1].back(), s[2].back()];
                    let mut y = [[0.0f32; CHUNK]; 3];
                    for (j, (s, y)) in s.iter_mut().zip(&mut y).enumerate() {
                        *y = s.run(std::array::from_fn(|i| {
                            let all = back[0][i] + back[1][i] + back[2][i];
                            mono[i] + 0.666_666_7 * all - back[j][i]
                        }));
                    }
                    [(1, 2), (2, 1)].map(|(near, far)| {
                        std::array::from_fn(|i| 0.3 * y[0][i] + 0.7 * y[near][i] - 0.2 * y[far][i])
                    })
                }
            };
            l.copy_from_slice(&y[0]);
            r.copy_from_slice(&y[1]);
        }
    }
    pub fn clear(&mut self) {
        match &mut self.0 {
            Body::Network(n) => n.clear(),
            Body::Spring(s) => s.iter_mut().for_each(Coil::clear),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every reverb lasts what its control says, is stable and empties.
    #[test]
    fn decay_is_what_it_says() {
        use Character::*;
        for c in [Room, Hall, Plate, Spring] {
            for seconds in [0.6f32, 1.5, 5.0] {
                let mut s = Space::new(c);
                s.decay(seconds);
                let mut energy = vec![];
                for i in 0..(6.0 * SR) as usize / CHUNK {
                    let mut x = [0.0; CHUNK];
                    if i < 8 {
                        // A burst at 500 Hz.
                        x = std::array::from_fn(|k| {
                            (TAU * 500.0 / SR * (i * CHUNK + k) as f32).sin()
                        });
                    }
                    let mut y = [[0.0; CHUNK]; 2];
                    let [l, r] = &mut y;
                    s.run([&x, &x], [l, r]);
                    energy.push(y.iter().flatten().map(|y| (y * y) as f64).sum::<f64>());
                }
                let mut left = energy.clone();
                for i in (1..left.len()).rev() {
                    left[i - 1] += left[i];
                }
                let below = |db: f64| {
                    let limit = left[0] * 10f64.powf(db / 10.0);
                    left.iter().position(|e| *e < limit).unwrap() as f32
                };
                let t = 3.0 * (below(-25.0) - below(-5.0)) * CHUNK as f32 / SR;
                println!("{c:?} {seconds} s: {t:.2}");
                assert!((t / seconds - 1.0).abs() < 0.35, "{c:?} {seconds} s: {t}");
                s.clear();
                let mut y = [[1.0; CHUNK]; 2];
                let [l, r] = &mut y;
                s.run([&[0.0; CHUNK], &[0.0; CHUNK]], [l, r]);
                assert_eq!(y, [[0.0; CHUNK]; 2], "{c:?} does not empty");
            }
        }
    }
}

//! Room, hall, plate and spring, or the recording of a real spring tank.
use super::{
    faust::{Hall, Plate, Room, Unit},
    Line, Mix, SR,
};
use crate::{ir::Cabinet, MAX_BLOCK};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Room,
    Hall,
    Plate,
    Spring,
}

/// A small dispersive network with the character of a spring.
struct Network {
    comb: [Line; 4],
    diffuser: [Line; 4],
    low: [f32; 4],
    gain: [f32; 4],
    side: usize,
}
impl Network {
    fn new(side: usize) -> Self {
        Self {
            comb: std::array::from_fn(|_| Line::new(4200)),
            diffuser: std::array::from_fn(|_| Line::new(512)),
            low: [0.0; 4],
            gain: [0.0; 4],
            side,
        }
    }
    fn length(&self, i: usize) -> f32 {
        ([1789, 2399, 3109, 4003][i] + self.side * (31 + 13 * i)) as f32
    }
    fn decay(&mut self, seconds: f32) {
        // Inverts the measured decay of this same network.
        let t = 1.16 * seconds + 0.08;
        for i in 0..4 {
            self.gain[i] = 0.001f32.powf(self.length(i) / (SR * t));
        }
    }
    fn one(&mut self, mut v: f32) -> f32 {
        for i in 0..4 {
            let z = self.diffuser[i].linear((47 + 37 * i * i + self.side * 9) as f32);
            let a = z - 0.72 * v;
            self.diffuser[i].write(v + 0.72 * a);
            v = a;
        }
        let mut wet = 0.0;
        for i in 0..4 {
            let z = self.comb[i].linear(self.length(i));
            self.low[i] += 0.4 * (z - self.low[i]);
            self.comb[i].write(v + self.gain[i] * self.low[i]);
            wet += 0.25 * z;
        }
        wet
    }
}

#[allow(clippy::large_enum_variant)] // One for each sound: nothing to save.
enum Engine {
    Faust(Kind, Box<dyn Unit>),
    Network(Vec<Network>),
    Tank(Cabinet),
}

pub struct Reverb {
    engine: Engine,
    stereo: bool,
    mix: Mix,
    decay: f32,
}
impl Reverb {
    /// `tank` is used by [`Kind::Spring`] instead of the network.
    pub fn new(kind: Kind, stereo: bool, tank: Option<&[f32]>) -> Result<Self, String> {
        let engine = match (kind, tank) {
            (Kind::Room, _) => Engine::Faust(kind, Room::boxed()),
            (Kind::Hall, _) => Engine::Faust(kind, Hall::boxed()),
            (Kind::Plate, _) => Engine::Faust(kind, Plate::boxed()),
            (Kind::Spring, Some(ir)) => Engine::Tank(Cabinet::new(ir, crate::CHUNK)?),
            (Kind::Spring, None) => {
                Engine::Network((0..1 + stereo as usize).map(Network::new).collect())
            }
        };
        Ok(Self {
            engine,
            stereo,
            mix: Mix::default(),
            decay: -1.0,
        })
    }
    pub fn sounding(&self) -> bool {
        self.mix.ringing()
    }
    /// With `ring`, no more guitar goes in but the reverb dies away naturally.
    pub fn run(&mut self, amount: f32, decay: f32, ring: bool, x: [&mut [f32]; 2]) {
        let n = x[0].len();
        // Counted in blocks: one is enough precision here.
        if !self.mix.active(amount, 12 * SR as usize / n) {
            return;
        }
        let decay = decay.clamp(0.3, 5.0);
        if decay != self.decay {
            self.decay = decay;
            match &mut self.engine {
                // From the measured decay of each algorithm to its own control.
                Engine::Faust(k, u) => u.control(match k {
                    Kind::Plate => 0.7f32.powf(1.85031 / decay).clamp(0.1, 0.97),
                    Kind::Room => (decay * 1.5 / 2.55661).clamp(0.1, 6.3),
                    _ => (decay * 1.5 / 1.20515).clamp(0.1, 6.3),
                }),
                Engine::Network(s) => s.iter_mut().for_each(|s| s.decay(decay)),
                Engine::Tank(_) => {}
            }
        }
        let [left, right] = x;
        let (mut a, mut b) = ([[0.0; MAX_BLOCK]; 2], [[0.0; MAX_BLOCK]; 2]);
        if amount > 0.0 && !ring {
            a[0][..n].copy_from_slice(left);
            a[1][..n].copy_from_slice(if self.stereo { right } else { left });
        }
        let [wl, wr] = &mut b;
        let (wl, wr) = (&mut wl[..n], &mut wr[..n]);
        match &mut self.engine {
            Engine::Faust(_, u) => {
                u.stereo([&a[0][..n], &a[1][..n]], [&mut *wl, &mut *wr]);
                if !self.stereo {
                    wl.iter_mut()
                        .zip(&*wr)
                        .for_each(|(l, r)| *l = 0.5 * (*l + r));
                }
            }
            Engine::Network(s) => {
                for (s, (w, a)) in s.iter_mut().zip([(&mut *wl, &a[0]), (&mut *wr, &a[1])]) {
                    w.iter_mut().zip(a).for_each(|(w, a)| *w = s.one(*a));
                }
            }
            Engine::Tank(c) => {
                #[allow(clippy::needless_range_loop)]
                for i in 0..n {
                    wl[i] = 0.5 * (a[0][i] + a[1][i]);
                }
                wl.chunks_exact_mut(crate::CHUNK).for_each(|w| c.process(w));
                wr.copy_from_slice(wl);
            }
        }
        for i in 0..n {
            let g = self.mix.wet.to(amount);
            left[i] += g * (wl[i] - left[i]);
            if self.stereo {
                right[i] += g * (wr[i] - right[i]);
            }
        }
    }
    pub fn clear(&mut self) {
        self.mix = Mix::default();
        match &mut self.engine {
            Engine::Faust(_, u) => u.clear(),
            Engine::Network(s) => {
                for s in s {
                    s.comb
                        .iter_mut()
                        .chain(&mut s.diffuser)
                        .for_each(Line::clear);
                    s.low = [0.0; 4];
                }
            }
            Engine::Tank(c) => c.clear(),
        }
    }
}

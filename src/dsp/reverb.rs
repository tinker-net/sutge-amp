//! Room, hall, plate and spring, or the recording of a real spring tank.
use super::{
    space::{Character, Space},
    Mix, SR,
};
use crate::{ir::Cabinet, MAX_BLOCK};

#[allow(clippy::large_enum_variant)] // One for each sound: nothing to save.
enum Engine {
    Space(Space),
    Tank(Cabinet),
}

pub struct Reverb {
    engine: Engine,
    stereo: bool,
    mix: Mix,
    decay: f32,
}
impl Reverb {
    /// `tank` is the recording to use instead of the spring.
    pub fn new(kind: Character, stereo: bool, tank: Option<&[f32]>) -> Result<Self, String> {
        let engine = match (kind, tank) {
            (Character::Spring, Some(ir)) => Engine::Tank(Cabinet::new(ir, crate::CHUNK)?),
            _ => Engine::Space(Space::new(kind)),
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
            if let Engine::Space(s) = &mut self.engine {
                s.decay(decay);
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
            Engine::Space(s) => {
                s.run([&a[0][..n], &a[1][..n]], [&mut *wl, &mut *wr]);
                if !self.stereo {
                    let both = wl.iter_mut().zip(&*wr);
                    both.for_each(|(l, r)| *l = 0.707 * (*l + r));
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
            Engine::Space(s) => s.clear(),
            Engine::Tank(c) => c.clear(),
        }
    }
}

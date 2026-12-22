//! A2 capture: one stack of 23 LeakyReLU layers and a 16-tap output head.
//! Full has 8 channels; Lite has 3, padded to one vector.
use super::kernel::{dot, Layer, Leaky, Weights};
use crate::MAX_BLOCK;

/// Samples of silence after which the state no longer remembers anything.
pub const RECEPTIVE: usize = 6_347;
pub const LAYERS: usize = 23;
const HEAD: usize = 16;
pub const DILATIONS: [usize; LAYERS] = [
    1, 3, 7, 17, 41, 101, 239, 1, 3, 7, 17, 41, 101, 239, 1, 13, 1, 3, 7, 17, 41, 101, 239,
];
pub const KERNELS: [usize; LAYERS] = [
    6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 6, 15, 15, 6, 6, 6, 6, 6, 6, 6,
];

pub type Full = A2<8, 8, 2, 4>;
pub type Lite = A2<4, 3, 1, 8>;

pub struct A2<const C: usize, const IN: usize, const Q: usize, const F: usize> {
    expand: [f32; C],
    layers: Vec<Layer<C, IN, Q, F>>,
    /// Head taps, oldest first, `C` values each.
    head: Vec<f32>,
    /// The last `HEAD - 1` head frames, then the current block.
    past: Vec<f32>,
    bias: f32,
    scale: f32,
}

impl<const C: usize, const IN: usize, const Q: usize, const F: usize> A2<C, IN, Q, F> {
    pub const WEIGHTS: usize = {
        let (mut n, mut l) = (IN + HEAD * IN + 2, 0);
        while l < LAYERS {
            n += (KERNELS[l] + 1) * IN * IN + 3 * IN;
            l += 1;
        }
        n
    };
    /// `w` must hold exactly [`Self::WEIGHTS`] values.
    pub fn new(w: &[f32]) -> Self {
        assert_eq!(w.len(), Self::WEIGHTS);
        let mut w = Weights(w);
        let mut expand = [0.0; C];
        w.fill(&mut expand[..IN]);
        let layers = (0..LAYERS)
            .map(|l| Layer::new(KERNELS[l], DILATIONS[l], &mut w))
            .collect();
        let mut head = vec![0.0; HEAD * C];
        for c in 0..IN {
            for k in 0..HEAD {
                head[k * C + c] = w.take();
            }
        }
        let (bias, scale) = (w.take(), w.take());
        debug_assert!(w.0.is_empty());
        let past = vec![0.0; (HEAD - 1 + MAX_BLOCK) * C];
        Self {
            expand,
            layers,
            head,
            past,
            bias,
            scale,
        }
    }
    pub fn clear(&mut self) {
        self.layers.iter_mut().for_each(Layer::clear);
        self.past.fill(0.0);
    }
    pub fn process(&mut self, input: &[f32], out: &mut [f32]) {
        let n = input.len();
        // One vector more than needed for C = 8, the widest A2.
        let mut x = [0.0f32; MAX_BLOCK * 8];
        let x = &mut x[..n * C];
        for (row, &v) in x.chunks_exact_mut(C).zip(input) {
            for (r, e) in row.iter_mut().zip(&self.expand) {
                *r = e * v;
            }
        }
        let keep = (HEAD - 1) * C;
        let h = &mut self.past[keep..keep + n * C];
        h.fill(0.0);
        for l in &mut self.layers {
            l.run::<Leaky>(x, input, h);
        }
        for (f, o) in out.iter_mut().enumerate() {
            *o = self.scale * (self.bias + dot(&self.head, &self.past[f * C..][..HEAD * C]));
        }
        self.past.copy_within(n * C..n * C + keep, 0);
    }
}

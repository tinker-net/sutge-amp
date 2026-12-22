//! A1 "standard" capture: two stacks of ten tanh layers, 16 and 8 channels.
use super::kernel::{dot, Layer, Tanh, Weights};
use crate::MAX_BLOCK;

pub const WEIGHTS: usize = 13_802;
/// Samples of silence after which the state no longer remembers anything.
pub const RECEPTIVE: usize = 4_093;
const LAYERS: usize = 10;

pub struct A1 {
    expand: [f32; 16],
    stack1: Vec<Layer<16, 16, 4, 2>>,
    head1: [[f32; 16]; 8],
    reduce: [[f32; 16]; 8],
    stack2: Vec<Layer<8, 8, 2, 4>>,
    head2: [f32; 8],
    bias: f32,
    scale: f32,
}

impl A1 {
    /// `w` must hold exactly [`WEIGHTS`] values.
    pub fn new(w: &[f32]) -> Self {
        assert_eq!(w.len(), WEIGHTS);
        let mut w = Weights(w);
        let mut expand = [0.0; 16];
        w.fill(&mut expand);
        let stack1 = (0..LAYERS).map(|i| Layer::new(3, 1 << i, &mut w)).collect();
        let mut head1 = [[0.0; 16]; 8];
        head1.iter_mut().for_each(|r| w.fill(r));
        let mut reduce = [[0.0; 16]; 8];
        reduce.iter_mut().for_each(|r| w.fill(r));
        let stack2 = (0..LAYERS).map(|i| Layer::new(3, 1 << i, &mut w)).collect();
        let mut head2 = [0.0; 8];
        w.fill(&mut head2);
        let (bias, scale) = (w.take(), w.take());
        debug_assert!(w.0.is_empty());
        Self {
            expand,
            stack1,
            head1,
            reduce,
            stack2,
            head2,
            bias,
            scale,
        }
    }
    pub fn clear(&mut self) {
        self.stack1.iter_mut().for_each(Layer::clear);
        self.stack2.iter_mut().for_each(Layer::clear);
    }
    pub fn process(&mut self, input: &[f32], out: &mut [f32]) {
        let n = input.len();
        let (mut x, mut h) = ([0.0f32; MAX_BLOCK * 16], [0.0f32; MAX_BLOCK * 16]);
        let (x, h) = (&mut x[..n * 16], &mut h[..n * 16]);
        for (row, &v) in x.chunks_exact_mut(16).zip(input) {
            for (r, e) in row.iter_mut().zip(&self.expand) {
                *r = e * v;
            }
        }
        for l in &mut self.stack1 {
            l.run::<Tanh>(x, input, h);
        }
        let (mut y, mut g) = ([0.0f32; MAX_BLOCK * 8], [0.0f32; MAX_BLOCK * 8]);
        let (y, g) = (&mut y[..n * 8], &mut g[..n * 8]);
        for f in 0..n {
            let (xf, hf) = (&x[f * 16..][..16], &h[f * 16..][..16]);
            for c in 0..8 {
                y[f * 8 + c] = dot(&self.reduce[c], xf);
                g[f * 8 + c] = dot(&self.head1[c], hf);
            }
        }
        for l in &mut self.stack2 {
            l.run::<Tanh>(y, input, g);
        }
        for (o, row) in out.iter_mut().zip(g.chunks_exact(8)) {
            *o = self.scale * (self.bias + dot(&self.head2, row));
        }
    }
}

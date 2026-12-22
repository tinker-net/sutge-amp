//! Dilated-convolution layer shared by every supported capture, in NEON.
//!
//! `C` is the number of channels rounded up to whole vectors, `IN` the real
//! number, `Q = C / 4`, and `F` the frames computed together. `Q * F == 8`
//! keeps eight accumulators in flight, which the Cortex-A76 (two FMLA pipes,
//! four cycles of latency) needs to avoid stalling.
use crate::MAX_BLOCK;
use core::arch::aarch64::*;

pub trait Activation {
    /// # Safety
    /// Needs NEON, which every aarch64 CPU has.
    unsafe fn apply(v: float32x4_t) -> float32x4_t;
}

pub struct Tanh;
impl Activation for Tanh {
    /// tanh(x) = em1 / (em1 + 2), em1 = exp(2x) - 1. Working on `expm1` keeps
    /// the relative accuracy of quiet signals.
    #[inline(always)]
    unsafe fn apply(x: float32x4_t) -> float32x4_t {
        let lim = vdupq_n_f32(9.2);
        let x = vmaxq_f32(vminq_f32(x, lim), vnegq_f32(lim));
        let t = vaddq_f32(x, x);
        let n = vrndnq_f32(vmulq_n_f32(t, std::f32::consts::LOG2_E));
        let r = vfmsq_n_f32(t, n, 0.693_359_4);
        let r = vfmaq_n_f32(r, n, 2.121_944_4e-4);
        let mut p = vdupq_n_f32(1.0 / 5040.0);
        for c in [1.0 / 720.0, 1.0 / 120.0, 1.0 / 24.0, 1.0 / 6.0, 0.5, 1.0] {
            p = vfmaq_f32(vdupq_n_f32(c), p, r);
        }
        p = vmulq_f32(p, r);
        let s = vreinterpretq_f32_s32(vshlq_n_s32::<23>(vaddq_s32(
            vcvtq_s32_f32(n),
            vdupq_n_s32(127),
        )));
        let e = vfmaq_f32(vsubq_f32(s, vdupq_n_f32(1.0)), p, s);
        vdivq_f32(e, vaddq_f32(e, vdupq_n_f32(2.0)))
    }
}

/// LeakyReLU with the 0.01 slope of A2.
pub struct Leaky;
impl Activation for Leaky {
    #[inline(always)]
    unsafe fn apply(v: float32x4_t) -> float32x4_t {
        vmaxq_f32(v, vmulq_n_f32(v, 0.01))
    }
}

/// Ring of past frames. The first `MAX_BLOCK` frames are mirrored after the
/// end, so any delayed block is contiguous and no call ever moves history.
pub struct History<const C: usize> {
    buf: Vec<f32>,
    mask: usize,
    pos: usize,
}

impl<const C: usize> History<C> {
    pub fn new(span: usize) -> Self {
        let frames = (span + MAX_BLOCK).next_power_of_two();
        Self {
            buf: vec![0.0; (frames + MAX_BLOCK) * C],
            mask: frames - 1,
            pos: 0,
        }
    }
    pub fn clear(&mut self) {
        self.buf.fill(0.0);
        self.pos = 0;
    }
    /// Append `x` and return the index of its first frame.
    #[inline(always)]
    fn push(&mut self, x: &[f32]) -> usize {
        let (n, frames, at) = (x.len() / C, self.mask + 1, self.pos);
        self.buf[at * C..(at + n) * C].copy_from_slice(x);
        if at + n > frames {
            self.buf.copy_within(frames * C..(at + n) * C, 0);
        }
        if at < MAX_BLOCK {
            let end = (at + n).min(MAX_BLOCK);
            self.buf.copy_within(at * C..end * C, (frames + at) * C);
        }
        self.pos = (at + n) & self.mask;
        at
    }
    #[inline(always)]
    fn delayed(&self, at: usize, delay: usize) -> *const f32 {
        let i = at.wrapping_sub(delay) & self.mask;
        debug_assert!((i + MAX_BLOCK) * C <= self.buf.len());
        // SAFETY: i <= mask and the buffer holds mask + 1 + MAX_BLOCK frames.
        unsafe { self.buf.as_ptr().add(i * C) }
    }
}

/// Sequential reader of a capture's weight stream.
pub struct Weights<'a>(pub &'a [f32]);
impl Weights<'_> {
    pub fn take(&mut self) -> f32 {
        let (v, rest) = self.0.split_first().expect("weight count checked on load");
        self.0 = rest;
        *v
    }
    pub fn fill(&mut self, out: &mut [f32]) {
        out.iter_mut().for_each(|v| *v = self.take());
    }
}

pub struct Layer<const C: usize, const IN: usize, const Q: usize, const F: usize> {
    /// Column-major matrices, one per tap, oldest tap first.
    conv: Vec<f32>,
    delays: Vec<usize>,
    bias: [f32; C],
    mixin: [f32; C],
    residual: Vec<f32>,
    residual_bias: [f32; C],
    history: History<C>,
}

impl<const C: usize, const IN: usize, const Q: usize, const F: usize> Layer<C, IN, Q, F> {
    pub fn new(kernel: usize, dilation: usize, w: &mut Weights) -> Self {
        assert!(C == Q * 4 && IN <= C && IN + 4 > C && crate::FRAME_STEP % F == 0);
        let mut conv = vec![0.0; kernel * C * C];
        for out in 0..IN {
            for inp in 0..IN {
                for k in 0..kernel {
                    conv[(k * C + inp) * C + out] = w.take();
                }
            }
        }
        let (mut bias, mut mixin, mut residual_bias) = ([0.0; C], [0.0; C], [0.0; C]);
        w.fill(&mut bias[..IN]);
        w.fill(&mut mixin[..IN]);
        let mut residual = vec![0.0; C * C];
        for out in 0..IN {
            for inp in 0..IN {
                residual[inp * C + out] = w.take();
            }
        }
        w.fill(&mut residual_bias[..IN]);
        Self {
            conv,
            delays: (0..kernel).map(|k| (kernel - 1 - k) * dilation).collect(),
            bias,
            mixin,
            residual,
            residual_bias,
            history: History::new((kernel - 1) * dilation),
        }
    }

    pub fn clear(&mut self) {
        self.history.clear();
    }

    /// `x` (frames x C) becomes the next layer's input; the activation is
    /// added to `head`. `input` is the model's mono input.
    #[allow(clippy::needless_range_loop)] // plain indices read better here
    #[inline(always)]
    pub fn run<A: Activation>(&mut self, x: &mut [f32], input: &[f32], head: &mut [f32]) {
        let n = input.len();
        assert!(n <= MAX_BLOCK && n % F == 0 && x.len() == n * C && head.len() == n * C);
        let at = self.history.push(x);
        // SAFETY: the lengths above bound every x/input/head access; `delayed`
        // returns MAX_BLOCK readable frames; the matrices hold C * C values.
        unsafe {
            for f in (0..n).step_by(F) {
                // Sums start from zero and meet the large terms (bias, input,
                // residual path) once, at the end: every addition to a large
                // value rounds, and these errors travel through all layers.
                let mut acc = [[vdupq_n_f32(0.0); Q]; F];
                for (k, &delay) in self.delays.iter().enumerate() {
                    let past = self.history.delayed(at, delay).add(f * C);
                    mac::<C, IN, Q, F>(&mut acc, self.conv.as_ptr().add(k * C * C), past);
                }
                let mut act = [[0.0f32; C]; F];
                for i in 0..F {
                    for q in 0..Q {
                        let b = vld1q_f32(self.bias.as_ptr().add(4 * q));
                        let m = vld1q_f32(self.mixin.as_ptr().add(4 * q));
                        let z = vfmaq_n_f32(b, m, *input.get_unchecked(f + i));
                        let v = A::apply(vaddq_f32(acc[i][q], z));
                        vst1q_f32(act[i].as_mut_ptr().add(4 * q), v);
                        let h = head.as_mut_ptr().add((f + i) * C + 4 * q);
                        vst1q_f32(h, vaddq_f32(vld1q_f32(h), v));
                        acc[i][q] = vld1q_f32(self.residual_bias.as_ptr().add(4 * q));
                    }
                }
                mac::<C, IN, Q, F>(&mut acc, self.residual.as_ptr(), act.as_ptr().cast());
                for i in 0..F {
                    for q in 0..Q {
                        let o = x.as_mut_ptr().add((f + i) * C + 4 * q);
                        vst1q_f32(o, vaddq_f32(vld1q_f32(o), acc[i][q]));
                    }
                }
            }
        }
    }
}

/// acc[f] += matrix * x[f] for `F` consecutive frames of `C` values.
///
/// # Safety
/// `m` must hold C * C values and `x` F * C.
#[inline(always)]
unsafe fn mac<const C: usize, const IN: usize, const Q: usize, const F: usize>(
    acc: &mut [[float32x4_t; Q]; F],
    m: *const f32,
    x: *const f32,
) {
    let mut j = 0;
    while j < IN {
        let mut v = [vdupq_n_f32(0.0); F];
        for (f, v) in v.iter_mut().enumerate() {
            *v = vld1q_f32(x.add(f * C + j));
        }
        macro_rules! lane {
            ($k:literal) => {
                if j + $k < IN {
                    for q in 0..Q {
                        let w = vld1q_f32(m.add((j + $k) * C + 4 * q));
                        for f in 0..F {
                            acc[f][q] = vfmaq_laneq_f32::<$k>(acc[f][q], w, v[f]);
                        }
                    }
                }
            };
        }
        lane!(0);
        lane!(1);
        lane!(2);
        lane!(3);
        j += 4;
    }
}

/// Dot product. Lengths must match and be a multiple of 4.
#[inline(always)]
pub fn dot(a: &[f32], b: &[f32]) -> f32 {
    assert!(a.len() == b.len() && a.len() % 4 == 0);
    // SAFETY: indices stay below the common length.
    unsafe {
        let mut s = [vdupq_n_f32(0.0); 4];
        for i in 0..a.len() / 4 {
            let (x, y) = (
                vld1q_f32(a.as_ptr().add(4 * i)),
                vld1q_f32(b.as_ptr().add(4 * i)),
            );
            s[i & 3] = vfmaq_f32(s[i & 3], x, y);
        }
        vaddvq_f32(vaddq_f32(vaddq_f32(s[0], s[1]), vaddq_f32(s[2], s[3])))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tanh_is_accurate() {
        let (mut worst, mut rel) = (0f64, 0f64);
        for i in -120_000..=120_000 {
            let x = i as f32 * 1e-4;
            let y = unsafe { vgetq_lane_f32::<0>(Tanh::apply(vdupq_n_f32(x))) } as f64;
            let e = (y - (x as f64).tanh()).abs();
            worst = worst.max(e);
            if x != 0.0 {
                rel = rel.max(e / (x as f64).tanh().abs());
            }
        }
        assert!(worst < 2.5e-7 && rel < 5e-7, "abs {worst:e} rel {rel:e}");
    }
    #[test]
    fn history_survives_mixed_block_sizes() {
        let mut h = History::<4>::new(100);
        let mut t = 0usize;
        for i in 0..4000 {
            let n = [8, 64, 24, 16, 40][i % 5];
            let x: Vec<f32> = (0..n * 4).map(|k| ((t + k / 4) % 100_003) as f32).collect();
            let at = h.push(&x);
            for d in [0usize, 1, 37, 100] {
                let p = h.delayed(at, d);
                for f in 0..n {
                    let want = (t + f).checked_sub(d).map_or(0, |v| v % 100_003) as f32;
                    assert_eq!(unsafe { *p.add(f * 4) }, want, "t={t} d={d} f={f}");
                }
            }
            t += n;
        }
    }
}

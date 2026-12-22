//! Zero-latency cabinet convolution with an even load.
//!
//! The first `2 * TAIL` taps run in partitions of one audio block. The rest
//! runs in partitions of `TAIL` samples whose work is spread over the whole
//! `TAIL` period, so no callback pays for a large FFT and a full sweep at once.
//! Every tap is used, at its original level.
use realfft::{num_complex::Complex32, ComplexToReal, RealFftPlanner, RealToComplex};
use std::sync::Arc;

const TAIL: usize = 512;
pub const MAX_TAPS: usize = 4 * crate::RATE as usize;

/// Overlap-save spectra for one partition size.
struct Bank {
    size: usize,
    fwd: Arc<dyn RealToComplex<f32>>,
    inv: Arc<dyn ComplexToReal<f32>>,
    filters: Vec<Vec<Complex32>>,
    history: Vec<Vec<Complex32>>,
    newest: usize,
    window: Vec<f32>,
    time: Vec<f32>,
    sum: Vec<Complex32>,
    scratch: Vec<Complex32>,
}

impl Bank {
    fn new(taps: &[f32], size: usize, planner: &mut RealFftPlanner<f32>) -> Self {
        let (fwd, inv) = (
            planner.plan_fft_forward(2 * size),
            planner.plan_fft_inverse(2 * size),
        );
        let len = fwd.get_scratch_len().max(inv.get_scratch_len());
        let mut scratch = vec![Complex32::default(); len];
        let norm = 1.0 / (2 * size) as f32;
        let filters: Vec<_> = taps
            .chunks(size)
            .map(|part| {
                let mut t = vec![0.0; 2 * size];
                t.iter_mut().zip(part).for_each(|(o, v)| *o = v * norm);
                let mut s = fwd.make_output_vec();
                fwd.process_with_scratch(&mut t, &mut s, &mut scratch)
                    .expect("sizes match");
                s
            })
            .collect();
        Self {
            size,
            history: vec![vec![Complex32::default(); size + 1]; filters.len()],
            newest: 0,
            window: vec![0.0; 2 * size],
            time: vec![0.0; 2 * size],
            sum: vec![Complex32::default(); size + 1],
            fwd,
            inv,
            filters,
            scratch,
        }
    }
    fn clear(&mut self) {
        self.history
            .iter_mut()
            .for_each(|h| h.fill(Complex32::default()));
        self.window.fill(0.0);
    }
    /// Take `size` new samples and transform them.
    fn begin(&mut self, input: &[f32]) {
        self.window.copy_within(self.size.., 0);
        self.window[self.size..].copy_from_slice(input);
        self.time.copy_from_slice(&self.window);
        self.newest = (self.newest + 1) % self.history.len();
        self.fwd
            .process_with_scratch(
                &mut self.time,
                &mut self.history[self.newest],
                &mut self.scratch,
            )
            .expect("sizes match");
        self.sum.fill(Complex32::default());
    }
    /// Accumulate partitions `from..to`.
    fn sweep(&mut self, from: usize, to: usize) {
        let count = self.filters.len();
        for p in from..to.min(count) {
            let x = &self.history[(self.newest + count - p) % count];
            for ((s, a), b) in self.sum.iter_mut().zip(x).zip(&self.filters[p]) {
                s.re += a.re * b.re - a.im * b.im;
                s.im += a.re * b.im + a.im * b.re;
            }
        }
    }
    fn finish(&mut self, out: &mut [f32]) {
        // Rounding may leave a residue where a real transform has none.
        self.sum[0].im = 0.0;
        self.sum[self.size].im = 0.0;
        self.inv
            .process_with_scratch(&mut self.sum, &mut self.time, &mut self.scratch)
            .expect("sizes match");
        out.copy_from_slice(&self.time[self.size..]);
    }
}

struct Tail {
    bank: Bank,
    slot: usize,
    slots: usize,
    input: Vec<f32>,
    /// Output being played, and the one being computed for the next period.
    playing: Vec<f32>,
    next: Vec<f32>,
}

pub struct Cabinet {
    block: usize,
    taps: usize,
    head: Bank,
    tail: Option<Tail>,
}

impl Cabinet {
    /// `block` is the audio period: a power of two from 8 to `MAX_BLOCK`.
    pub fn new(taps: &[f32], block: usize) -> Result<Self, String> {
        if !block.is_power_of_two() || !(crate::FRAME_STEP..=crate::MAX_BLOCK).contains(&block) {
            return Err("invalid block size".into());
        }
        if taps.is_empty() || taps.len() > MAX_TAPS || taps.iter().any(|v| !v.is_finite()) {
            return Err("an IR needs 1 sample to 4 seconds of finite audio".into());
        }
        let mut planner = RealFftPlanner::new();
        let (near, far) = taps.split_at(taps.len().min(2 * TAIL));
        Ok(Self {
            block,
            taps: taps.len(),
            head: Bank::new(near, block, &mut planner),
            tail: (!far.is_empty()).then(|| Tail {
                bank: Bank::new(far, TAIL, &mut planner),
                slot: 0,
                slots: TAIL / block,
                input: vec![0.0; TAIL],
                playing: vec![0.0; TAIL],
                next: vec![0.0; TAIL],
            }),
        })
    }
    pub fn taps(&self) -> usize {
        self.taps
    }
    pub fn clear(&mut self) {
        self.head.clear();
        if let Some(t) = &mut self.tail {
            t.bank.clear();
            t.slot = 0;
            for v in [&mut t.input, &mut t.playing, &mut t.next] {
                v.fill(0.0);
            }
        }
    }
    /// Process one block in place. Allocates nothing and never blocks.
    pub fn process(&mut self, io: &mut [f32]) {
        let b = self.block;
        assert_eq!(io.len(), b);
        let Some(t) = &mut self.tail else {
            self.head.begin(io);
            self.head.sweep(0, usize::MAX);
            self.head.finish(io);
            return;
        };
        let at = t.slot * b;
        if t.slot == 0 {
            // `input` holds the period that has just ended.
            std::mem::swap(&mut t.playing, &mut t.next);
            t.bank.begin(&t.input);
        }
        t.input[at..at + b].copy_from_slice(io);
        self.head.begin(io);
        self.head.sweep(0, usize::MAX);
        self.head.finish(io);
        io.iter_mut()
            .zip(&t.playing[at..])
            .for_each(|(o, v)| *o += v);
        // The first and last slots also carry an FFT, so they sweep nothing.
        let (count, middle) = (t.bank.filters.len(), t.slots - 2);
        if t.slot > 0 && t.slot <= middle {
            t.bank
                .sweep(count * (t.slot - 1) / middle, count * t.slot / middle);
        }
        t.slot += 1;
        if t.slot == t.slots {
            t.bank.finish(&mut t.next);
            t.slot = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn noise(n: usize, mut s: u32) -> Vec<f32> {
        (0..n)
            .map(|_| {
                s = s.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                s as i32 as f32 / i32::MAX as f32
            })
            .collect()
    }
    #[test]
    fn matches_direct_convolution() {
        for block in [8, 16, 32, 64] {
            for taps in [1, 63, 64, 1024, 1025, 1600, 5000] {
                let (h, x) = (noise(taps, 7), noise(8192, 3));
                let mut y = x.clone();
                let mut cab = Cabinet::new(&h, block).unwrap();
                y.chunks_exact_mut(block).for_each(|b| cab.process(b));
                let (mut err, mut sig) = (0f64, 0f64);
                for i in (0..x.len()).step_by(7) {
                    let want: f64 = (0..taps.min(i + 1))
                        .map(|k| h[k] as f64 * x[i - k] as f64)
                        .sum();
                    err += (want - y[i] as f64).powi(2);
                    sig += want * want;
                }
                let db = 10.0 * (err / sig).log10();
                assert!(db < -120.0, "block {block} taps {taps}: {db:.1} dB");
            }
        }
    }
}

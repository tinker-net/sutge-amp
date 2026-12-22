//! The amplifier: gate, pedal, amp and cabinet, with changes that never click.
//!
//! The control side talks to the audio thread only through atomics. Rigs are
//! built and freed by the control side, so audio never allocates or waits.
use crate::{ir::Cabinet, nam::Capture, MAX_BLOCK, RATE};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering::*};
use std::sync::Arc;

/// A new rig hears the player for this long before it is heard, so that it
/// enters with the same memory as if it had always been running.
pub const WARM: usize = 8192;
/// Length of the crossfade between rigs, 20 ms.
pub const FADE: usize = RATE as usize / 50;
/// Length of the pedal's on/off crossfade, 10 ms.
const STOMP: f32 = RATE as f32 / 100.0;
/// Output above this level is rounded off; below, it is left untouched.
pub const KNEE: f32 = 0.8;

#[derive(Default)]
pub struct Level(AtomicU32);
impl Level {
    pub fn new(v: f32) -> Self {
        Self(AtomicU32::new(v.to_bits()))
    }
    pub fn get(&self) -> f32 {
        f32::from_bits(self.0.load(Relaxed))
    }
    /// Values that are not finite are ignored.
    pub fn set(&self, v: f32) {
        if v.is_finite() {
            self.0.store(v.to_bits(), Relaxed);
        }
    }
}

/// Gate threshold for a noise level heard by [`Controls::gate_heard`]. The gate
/// closes 6 dB below its threshold, so 9 dB leaves 3 dB of certainty.
pub fn threshold_for(noise: f32) -> f32 {
    (20.0 * noise.max(1e-6).log10() + 9.0).clamp(-80.0, -30.0)
}

/// Settings that belong to one sound.
pub struct RigControls {
    pub input_db: Level,
    pub pedal_on: AtomicBool,
    pub pedal_db: Level,
    pub level_db: Level,
}
impl Default for RigControls {
    fn default() -> Self {
        Self {
            input_db: Level::new(0.0),
            pedal_on: AtomicBool::new(true),
            pedal_db: Level::new(0.0),
            level_db: Level::new(0.0),
        }
    }
}

/// Settings of the whole amplifier, and what it reports back.
pub struct Controls {
    pub volume_db: Level,
    pub mute: AtomicBool,
    /// Keeps the output silent whatever else changes, for tests.
    pub silence: AtomicBool,
    pub gate_on: AtomicBool,
    pub gate_db: Level,
    in_peak: AtomicU32,
    out_peak: AtomicU32,
    /// Samples rounded off by the output protection.
    pub rounded: AtomicU32,
    /// Times a rig produced invalid audio and was restarted.
    pub faults: AtomicU32,
    pub gate_open: AtomicBool,
    gate_heard: AtomicU32,
    incoming: AtomicPtr<Rig>,
    outgoing: AtomicPtr<Rig>,
}
impl Controls {
    /// Ask for a new sound. If one is still waiting, the latest wins.
    pub fn change(&self, rig: Box<Rig>) {
        self.collect();
        // SAFETY: a pointer found here was never taken by the audio thread.
        unsafe { free(self.incoming.swap(Box::into_raw(rig), AcqRel)) };
    }
    /// Free the sound that has been replaced. Call it now and then: the next
    /// change waits until this has been done.
    pub fn collect(&self) {
        // SAFETY: the audio thread gives up a rig before leaving it here.
        unsafe { free(self.outgoing.swap(null_mut(), AcqRel)) };
    }
    /// Highest input and output peaks since the last call, linear.
    pub fn peaks(&self) -> (f32, f32) {
        let take = |a: &AtomicU32| f32::from_bits(a.swap(0, Relaxed));
        (take(&self.in_peak), take(&self.out_peak))
    }
    /// Highest level the gate has heard since the last call, linear. It is what
    /// `gate_db` is compared with; it is neither the input peak nor its RMS.
    pub fn gate_heard(&self) -> f32 {
        f32::from_bits(self.gate_heard.swap(0, Relaxed))
    }
}
impl Drop for Controls {
    fn drop(&mut self) {
        // SAFETY: no other owner is left.
        unsafe {
            free(*self.incoming.get_mut());
            free(*self.outgoing.get_mut());
        }
    }
}
/// # Safety
/// `p` must be null or own a rig that nobody else can reach.
unsafe fn free(p: *mut Rig) {
    if !p.is_null() {
        drop(Box::from_raw(p));
    }
}

fn linear(db: f32) -> f32 {
    if db <= -90.0 {
        0.0
    } else {
        10f32.powf(db.min(40.0) / 20.0)
    }
}

/// A gain that follows its target in about 10 ms, without steps.
struct Gain(f32);
impl Gain {
    fn apply(&mut self, target: f32, x: &mut [f32]) {
        if self.0 != target {
            let n = x.len() as f32;
            let mut end = self.0 + (target - self.0) * (1.0 - (-n / (0.01 * RATE as f32)).exp());
            if (end - target).abs() < 1e-5 {
                end = target;
            }
            let step = (end - self.0) / n;
            for (i, v) in x.iter_mut().enumerate() {
                *v *= self.0 + step * (i + 1) as f32;
            }
            self.0 = end;
        } else if target != 1.0 {
            x.iter_mut().for_each(|v| *v *= target);
        }
    }
}

/// One complete sound.
pub struct Rig {
    pedal: Option<Capture>,
    /// What the pedal gives at rest. Real pedals block it with a capacitor;
    /// left in, it would thump into the amp at every press of the switch.
    pedal_rest: f32,
    amp: Option<Capture>,
    cab: Option<Cabinet>,
    pub controls: Arc<RigControls>,
    input: Gain,
    pedal_gain: Gain,
    level: Gain,
    stomp: f32,
    /// Samples left of the silence and fade that follow a fault.
    recovering: usize,
}

impl Rig {
    pub fn new(
        mut pedal: Option<Capture>,
        amp: Option<Capture>,
        cab: Option<Cabinet>,
        controls: Arc<RigControls>,
    ) -> Self {
        // Captures are loaded at rest, so one silent block shows it.
        let mut rest = [0.0; crate::FRAME_STEP];
        if let Some(p) = &mut pedal {
            p.process(&[0.0; crate::FRAME_STEP], &mut rest);
        }
        Self {
            input: Gain(linear(controls.input_db.get())),
            pedal_gain: Gain(linear(controls.pedal_db.get())),
            level: Gain(linear(controls.level_db.get())),
            stomp: controls.pedal_on.load(Relaxed) as u8 as f32,
            recovering: 0,
            pedal_rest: rest[0],
            pedal,
            amp,
            cab,
            controls,
        }
    }

    /// Returns false when the audio was invalid and the rig restarted itself.
    fn run(&mut self, input: &[f32], gate: &[f32], out: &mut [f32]) -> bool {
        let n = input.len();
        let mut buf = [0.0; MAX_BLOCK];
        let x = &mut buf[..n];
        x.copy_from_slice(input);
        self.input.apply(linear(self.controls.input_db.get()), x);
        if let Some(pedal) = &mut self.pedal {
            // It runs even when it is off: a stopped model would come back
            // with the memory of whatever was played before.
            pedal.process(x, out);
            out.iter_mut().for_each(|v| *v -= self.pedal_rest);
            self.pedal_gain
                .apply(linear(self.controls.pedal_db.get()), out);
            let target = self.controls.pedal_on.load(Relaxed) as u8 as f32;
            for (x, wet) in x.iter_mut().zip(&*out) {
                self.stomp += (target - self.stomp).clamp(-1.0 / STOMP, 1.0 / STOMP);
                *x += (wet - *x) * self.stomp;
            }
            if self.stomp == 1.0 && target == 1.0 {
                x.copy_from_slice(out);
            }
        }
        match &mut self.amp {
            Some(amp) => amp.process(x, out),
            None => out.copy_from_slice(x),
        }
        out.iter_mut().zip(gate).for_each(|(o, g)| *o *= g);
        if let Some(cab) = &mut self.cab {
            cab.process(out);
        }
        self.level.apply(linear(self.controls.level_db.get()), out);

        let valid = out.iter().all(|v| v.abs() < 1e4);
        if !valid {
            self.pedal
                .iter_mut()
                .chain(&mut self.amp)
                .for_each(Capture::clear);
            self.cab.iter_mut().for_each(Cabinet::clear);
            self.recovering = WARM + FADE;
        }
        if self.recovering > 0 {
            for o in out {
                self.recovering = self.recovering.saturating_sub(1);
                let gain = (1.0 - self.recovering as f32 / FADE as f32).max(0.0);
                *o = if gain > 0.0 { *o * gain } else { 0.0 };
            }
        }
        valid
    }
}

/// Noise gate. It listens to the clean input and acts after the amp, where it
/// also removes the noise that distortion has raised. Open, it changes nothing.
struct Gate {
    low: [f32; 2],
    envelope: f32,
    hold: usize,
    open: bool,
    gain: f32,
    heard: f32,
}
impl Gate {
    fn run(&mut self, on: bool, threshold: f32, input: &[f32], gain: &mut [f32]) {
        const HOLD: usize = RATE as usize / 20;
        let rate = RATE as f32;
        // Interference sits high; the notes that must open the gate do not.
        let smooth = 1.0 - (-std::f32::consts::TAU * 1500.0 / rate).exp();
        let decay = (-1.0 / (0.03 * rate)).exp();
        let rise = 1.0 - (-1.0 / (0.0005 * rate)).exp();
        // 60 dB in 1.5 s, slower than a note dies: faster sounds like a cut.
        let fall = 10f32.powf(-3.0 / (1.5 * rate));
        self.heard = 0.0;
        for (x, g) in input.iter().zip(gain) {
            self.low[0] += smooth * (x - self.low[0]);
            self.low[1] += smooth * (self.low[0] - self.low[1]);
            self.envelope = self.low[1].abs().max(self.envelope * decay);
            self.heard = self.heard.max(self.envelope);
            if self.envelope > threshold {
                self.open = true;
                self.hold = HOLD;
            } else if self.envelope < threshold * 0.5 {
                self.hold = self.hold.saturating_sub(1);
                self.open &= self.hold > 0;
            }
            if self.open || !on {
                self.gain += rise * (1.0 - self.gain);
                if self.gain > 0.9999 {
                    self.gain = 1.0;
                }
            } else {
                self.gain = if self.gain > 1e-5 {
                    self.gain * fall
                } else {
                    0.0
                };
            }
            *g = self.gain;
        }
        if !self.low[1].is_finite() {
            self.low = [0.0; 2];
            self.envelope = 0.0;
        }
    }
}

/// Keeps the output below full scale without the harshness of digital clipping.
fn protect(x: f32) -> f32 {
    let a = x.abs();
    if a <= KNEE {
        return x;
    }
    let room = 1.0 - KNEE;
    (KNEE + room * ((a - KNEE) / room).tanh()).copysign(x)
}

/// The audio side.
pub struct Engine {
    controls: Arc<Controls>,
    current: Box<Rig>,
    next: Option<Box<Rig>>,
    elapsed: usize,
    gate: Gate,
    volume: Gain,
}

impl Engine {
    pub fn new(rig: Box<Rig>, volume_db: f32) -> (Self, Arc<Controls>) {
        let controls = Arc::new(Controls {
            volume_db: Level::new(volume_db),
            mute: AtomicBool::new(false),
            silence: AtomicBool::new(false),
            gate_on: AtomicBool::new(false),
            gate_db: Level::new(-55.0),
            in_peak: AtomicU32::new(0),
            out_peak: AtomicU32::new(0),
            rounded: AtomicU32::new(0),
            faults: AtomicU32::new(0),
            gate_open: AtomicBool::new(false),
            gate_heard: AtomicU32::new(0),
            incoming: AtomicPtr::new(null_mut()),
            outgoing: AtomicPtr::new(null_mut()),
        });
        let engine = Self {
            controls: controls.clone(),
            current: rig,
            next: None,
            elapsed: 0,
            gate: Gate {
                low: [0.0; 2],
                envelope: 0.0,
                hold: 0,
                open: false,
                gain: 1.0,
                heard: 0.0,
            },
            volume: Gain(0.0),
        };
        (engine, controls)
    }

    /// Prepare to sound after a pause: adopt a waiting rig and forget the past.
    /// Not for the audio path, as it frees memory and takes milliseconds.
    pub fn restart(&mut self) {
        let p = self.controls.incoming.swap(null_mut(), AcqRel);
        if !p.is_null() {
            // SAFETY: the mailbox owned this rig and now we do.
            self.current = unsafe { Box::from_raw(p) };
        } else if let Some(next) = self.next.take() {
            self.current = next;
        }
        self.next = None;
        self.elapsed = 0;
        self.volume = Gain(0.0);
        let rig = &mut *self.current;
        rig.pedal
            .iter_mut()
            .chain(&mut rig.amp)
            .for_each(Capture::settle);
        rig.cab.iter_mut().for_each(Cabinet::clear);
        rig.recovering = 0;
    }

    /// Process one block in place. Allocates nothing and never waits.
    pub fn process(&mut self, io: &mut [f32]) {
        let n = io.len();
        assert!(n <= MAX_BLOCK);
        let c = &*self.controls;
        let (mut input, mut gate, mut other) =
            ([0.0; MAX_BLOCK], [0.0; MAX_BLOCK], [0.0; MAX_BLOCK]);
        let (input, gate, other) = (&mut input[..n], &mut gate[..n], &mut other[..n]);
        input.copy_from_slice(io);
        let peak = |x: &[f32]| x.iter().fold(0f32, |m, v| m.max(v.abs()));
        // Positive floats order like their bits.
        c.in_peak.fetch_max(peak(input).to_bits(), Relaxed);
        self.gate.run(
            c.gate_on.load(Relaxed),
            linear(c.gate_db.get()),
            input,
            gate,
        );
        c.gate_open.store(self.gate.open, Relaxed);
        c.gate_heard.fetch_max(self.gate.heard.to_bits(), Relaxed);

        // A change starts only when there is room to hand back the old rig.
        if self.next.is_none() && c.outgoing.load(Acquire).is_null() {
            let p = c.incoming.swap(null_mut(), AcqRel);
            if !p.is_null() {
                // SAFETY: the mailbox owned this rig and now we do.
                self.next = Some(unsafe { Box::from_raw(p) });
                self.elapsed = 0;
            }
        }
        let mut faults = !self.current.run(input, gate, io) as u32;
        if let Some(next) = &mut self.next {
            faults += !next.run(input, gate, other) as u32;
            for (i, (o, new)) in io.iter_mut().zip(&*other).enumerate() {
                let t = (self.elapsed + i).saturating_sub(WARM) as f32 / FADE as f32;
                let t = t.min(1.0);
                *o += (new - *o) * t * t * (3.0 - 2.0 * t);
            }
            self.elapsed += n;
        }
        if self.elapsed >= WARM + FADE {
            if let Some(next) = self.next.take() {
                let old = std::mem::replace(&mut self.current, next);
                // Empty since the change started: only this thread fills it.
                c.outgoing.store(Box::into_raw(old), Release);
            }
            self.elapsed = 0;
        }
        if faults > 0 {
            c.faults.fetch_add(faults, Relaxed);
        }

        let volume = if c.mute.load(Relaxed) || c.silence.load(Relaxed) {
            0.0
        } else {
            linear(c.volume_db.get())
        };
        self.volume.apply(volume, io);
        let mut rounded = 0;
        for v in io.iter_mut() {
            rounded += (v.abs() > KNEE) as u32;
            *v = protect(*v);
        }
        if rounded > 0 {
            c.rounded.fetch_add(rounded, Relaxed);
        }
        c.out_peak.fetch_max(peak(io).to_bits(), Relaxed);
    }
}

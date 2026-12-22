//! The audio side: runs a sound, changes it without a click, and adds the tuner
//! and the metronome. Everything is allocated and freed by the control side.
use crate::dial::Dial;
use crate::dsp::{
    metronome::{self, Metronome},
    tuner::Tuner,
    Glide,
};
use crate::rig::{Rig, FADE, WARM};
use crate::{MAX_BLOCK, RATE};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicU64, Ordering::*};
use std::sync::Arc;

/// Output above this level is rounded off; below, it is left untouched.
pub const KNEE: f32 = 0.9;
/// Two sounds run together during a change only if they fit in this much time.
/// The processor may be at 1.5 GHz then, and take 0.1 s to reach 2.4.
const ROOM: f32 = 0.45;
/// Most of a cabinet and of a capture is over in this time, 43 ms.
const SEAM: usize = 2048;
/// A new meter reading every 50 ms.
const METER: usize = RATE as usize / 20;
/// The longest that old repeats go on after a change of sound.
const LONGEST_TAIL: usize = 15 * RATE as usize;
/// Longer than any gap between two repeats.
const QUIET: usize = 3 * RATE as usize / 2;

fn put(a: &AtomicU32, v: f32) {
    a.store(v.to_bits(), Relaxed);
}
fn get(a: &AtomicU32) -> f32 {
    f32::from_bits(a.load(Relaxed))
}

#[derive(Default)]
pub struct Meters {
    input: AtomicU32,
    output: AtomicU32,
    gate: AtomicU32,
    gate_open: AtomicBool,
    /// Into the captures, out of them, after the cabinets, before the output
    /// protection. Highest since they were last read.
    inside: [AtomicU32; 4],
    pub input_clips: AtomicU32,
    /// Samples that the output protection had to round off.
    pub output_clips: AtomicU32,
    pub faults: AtomicU32,
    pitch: [AtomicU32; 2],
    pitch_at: AtomicU64,
    beat: AtomicU32,
    beat_at: AtomicU64,
    now: AtomicU64,
}
impl Meters {
    fn recent(&self, at: &AtomicU64, seconds: f32) -> bool {
        let (at, now) = (at.load(Relaxed), self.now.load(Relaxed));
        at > 0 && now.saturating_sub(at) < (seconds * RATE as f32) as u64
    }
    /// Input and output peaks of the last 50 ms.
    pub fn levels(&self) -> (f32, f32) {
        (get(&self.input), get(&self.output))
    }
    /// What the noise gate hears, and whether it is open.
    pub fn gate(&self) -> (f32, bool) {
        (get(&self.gate), self.gate_open.load(Relaxed))
    }
    pub fn inside(&self) -> [f32; 4] {
        std::array::from_fn(|i| f32::from_bits(self.inside[i].swap(0, Relaxed)))
    }
    /// Frequency and confidence of the note being played.
    pub fn pitch(&self) -> Option<(f32, f32)> {
        let (hz, sure) = (get(&self.pitch[0]), get(&self.pitch[1]));
        (hz > 0.0 && sure >= 0.8 && self.recent(&self.pitch_at, 0.35)).then_some((hz, sure))
    }
    /// The beat that has just started, or zero.
    pub fn beat(&self) -> u32 {
        if self.recent(&self.beat_at, 0.14) {
            self.beat.load(Relaxed)
        } else {
            0
        }
    }
}

/// What the control side holds of the engine.
pub struct Controls {
    /// Silences the sound and listens for the pitch.
    pub tuner: AtomicBool,
    /// Keeps the output silent whatever else happens, for tests.
    pub silence: AtomicBool,
    pub metronome: Dial<metronome::Settings>,
    pub meters: Meters,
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

/// Keeps the output below full scale without the harshness of digital clipping.
fn protect(x: f32) -> f32 {
    let a = x.abs();
    if a <= KNEE {
        return x;
    }
    let room = 1.0 - KNEE;
    (KNEE + room * ((a - KNEE) / room).tanh()).copysign(x)
}

struct Change {
    rig: Box<Rig>,
    elapsed: usize,
    /// Both sounds do not fit at once: one leaves, then the other enters.
    in_turn: bool,
    /// When the new sound starts to be heard.
    warm: usize,
    /// The new sound goes on with the old delay and reverb.
    shared: bool,
}

struct Tail {
    rig: Box<Rig>,
    age: usize,
    quiet: usize,
    gain: f32,
}

pub struct Engine {
    controls: Arc<Controls>,
    current: Box<Rig>,
    change: Option<Change>,
    tail: Option<Tail>,
    level: Glide,
    tuner: Tuner,
    metronome: Metronome,
    metro: metronome::Settings,
    meter: (usize, f32, f32),
    clock: u64,
}

impl Engine {
    pub fn new(rig: Box<Rig>) -> (Self, Arc<Controls>) {
        let metro = metronome::Settings::default();
        let controls = Arc::new(Controls {
            tuner: AtomicBool::new(false),
            silence: AtomicBool::new(false),
            metronome: Dial::new(metro),
            meters: Meters::default(),
            incoming: AtomicPtr::new(null_mut()),
            outgoing: AtomicPtr::new(null_mut()),
        });
        let engine = Self {
            controls: controls.clone(),
            current: rig,
            change: None,
            tail: None,
            level: Glide(0.0),
            tuner: Tuner::default(),
            metronome: Metronome::default(),
            metro,
            meter: (0, 0.0, 0.0),
            clock: 0,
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
        } else if let Some(c) = self.change.take() {
            self.current = c.rig;
        }
        self.change = None;
        self.tail = None;
        self.level = Glide(0.0);
        self.current.listen();
        self.current.rest();
    }

    /// Process one block. Allocates nothing and never waits.
    pub fn process(&mut self, guitar: &[f32], out: [&mut [f32]; 2]) {
        let n = guitar.len();
        assert!(n <= MAX_BLOCK && n % crate::CHUNK == 0);
        let [left, right] = out;
        let c = self.controls.clone();
        let m = &c.meters;
        self.clock += n as u64;
        m.now.store(self.clock, Relaxed);

        self.start_change(&c);
        self.current.listen();
        let faults = self.sound(guitar, [&mut *left, &mut *right], &c);
        if faults > 0 {
            m.faults.fetch_add(faults, Relaxed);
        }

        let tuning = c.tuner.load(Relaxed);
        if tuning {
            if let Some(r) = self.tuner.run(guitar) {
                put(&m.pitch[0], r.hz);
                put(&m.pitch[1], r.confidence);
                m.pitch_at.store(self.clock, Relaxed);
            }
        }
        let silence = c.silence.load(Relaxed);
        let target = !(tuning || silence) as u8 as f32;
        for (l, r) in left.iter_mut().zip(&mut *right) {
            let g = self.level.to(target);
            (*l, *r) = (*l * g, *r * g);
        }
        // SAFETY: the engine is the only reader.
        if let Some(s) = unsafe { c.metronome.take() } {
            self.metro = s;
        }
        let mut metro = self.metro;
        if tuning || silence {
            metro.volume = 0.0;
        }
        let beat = self.metronome.run(metro, [&mut *left, &mut *right]);
        if beat > 0 && !tuning {
            m.beat.store(beat, Relaxed);
            m.beat_at.store(self.clock, Relaxed);
        }

        let (mut before, mut rounded, mut after) = (0f32, 0, 0f32);
        for v in left.iter_mut().chain(right) {
            before = before.max(v.abs());
            rounded += (v.abs() > KNEE) as u32;
            *v = protect(*v);
            after = after.max(v.abs());
        }
        if rounded > 0 {
            m.output_clips.fetch_add(rounded, Relaxed);
        }
        let heard = guitar.iter().fold(0f32, |m, v| m.max(v.abs()));
        let clips = guitar.iter().filter(|v| v.abs() >= 0.999_99).count();
        if clips > 0 {
            m.input_clips.fetch_add(clips as u32, Relaxed);
        }
        let (key, open) = self.current.gate();
        let p = &mut self.current.peaks;
        p[3] = p[3].max(before);
        self.meter = (
            self.meter.0 + n,
            self.meter.1.max(heard),
            self.meter.2.max(after),
        );
        if self.meter.0 >= METER {
            put(&m.input, self.meter.1);
            put(&m.output, self.meter.2);
            put(&m.gate, key);
            m.gate_open.store(open, Relaxed);
            self.meter = (0, 0.0, 0.0);
            // Positive floats order like their bits.
            for (a, v) in m.inside.iter().zip(std::mem::take(p)) {
                a.fetch_max(v.to_bits(), Relaxed);
            }
        }
    }

    /// The last block took too long. If a new sound is getting ready beside the
    /// old one, unheard as yet, they take turns instead: an estimate made at
    /// rest falls short when other programs keep the memory busy.
    pub fn relieve(&mut self) {
        if let Some(c) = &mut self.change {
            if !c.in_turn && c.elapsed < WARM {
                (c.in_turn, c.elapsed) = (true, 0);
                // It will have missed a piece of guitar: that seam must fade
                // from its memory before it is heard.
                c.warm = FADE + SEAM;
            }
        }
    }

    fn start_change(&mut self, c: &Controls) {
        if self.change.is_some() || c.incoming.load(Relaxed).is_null() {
            return;
        }
        // One change at a time, and only with room to hand back the old rig.
        if self.tail.is_some() || !c.outgoing.load(Acquire).is_null() {
            return;
        }
        let p = c.incoming.swap(null_mut(), AcqRel);
        if !p.is_null() {
            // SAFETY: the mailbox owned this rig and now we do.
            let rig = unsafe { Box::from_raw(p) };
            let in_turn = self.current.load + rig.load > ROOM;
            self.change = Some(Change {
                in_turn,
                warm: if in_turn { FADE } else { WARM },
                rig,
                elapsed: 0,
                shared: false,
            });
        }
    }

    /// The guitar through the sound, or through the two of a change.
    fn sound(&mut self, guitar: &[f32], out: [&mut [f32]; 2], c: &Controls) -> u32 {
        let n = guitar.len();
        let [left, right] = out;
        let mut faults = 0;
        let (mut a, mut b) = ([0.0; MAX_BLOCK], [0.0; MAX_BLOCK]);
        let (l2, r2) = (&mut a[..n], &mut b[..n]);

        // A sound that leaves in this block has already played it.
        let ringing = self.tail.is_some();
        match &mut self.change {
            None => {
                faults += !self.current.voice(guitar, [&mut *left, &mut *right]) as u32;
                faults += !self.current.space(false, [&mut *left, &mut *right]) as u32;
            }
            Some(ch) => {
                ch.rig.listen();
                let warm = ch.warm;
                let old = !ch.in_turn || ch.elapsed < FADE;
                let new = !ch.in_turn || ch.elapsed >= FADE;
                left.fill(0.0);
                right.fill(0.0);
                if old {
                    faults += !self.current.voice(guitar, [&mut *left, &mut *right]) as u32;
                }
                if new {
                    faults += !ch.rig.voice(guitar, [&mut *l2, &mut *r2]) as u32;
                }
                let curve = |x: f32| x * x * (3.0 - 2.0 * x);
                let step = |i: usize, from: usize| {
                    let t = (ch.elapsed + i).saturating_sub(from) as f32 / FADE as f32;
                    curve(t.min(1.0))
                };
                for i in 0..n {
                    let new = step(i, warm);
                    let old = 1.0 - if ch.in_turn { step(i, 0) } else { new };
                    (left[i], right[i]) = (left[i] * old, right[i] * old);
                    (l2[i], r2[i]) = (l2[i] * new, r2[i] * new);
                }
                if ch.elapsed <= warm && ch.elapsed + n > warm {
                    ch.shared = ch.rig.inherit(&mut self.current);
                }
                if ch.shared {
                    for i in 0..n {
                        left[i] += l2[i];
                        right[i] += r2[i];
                    }
                    faults += !ch.rig.space(false, [&mut *left, &mut *right]) as u32;
                } else {
                    faults += !self.current.space(false, [&mut *left, &mut *right]) as u32;
                    if ch.elapsed + n > warm {
                        faults += !ch.rig.space(false, [&mut *l2, &mut *r2]) as u32;
                        for i in 0..n {
                            left[i] += l2[i];
                            right[i] += r2[i];
                        }
                    }
                }
                ch.elapsed += n;
                if ch.elapsed >= warm + FADE {
                    let ch = self.change.take().expect("in a change");
                    let old = std::mem::replace(&mut self.current, ch.rig);
                    self.tail = Some(Tail {
                        age: if ch.shared || !old.ringing() {
                            LONGEST_TAIL
                        } else {
                            0
                        },
                        rig: old,
                        quiet: 0,
                        gain: 1.0,
                    });
                }
            }
        }

        if let Some(t) = self.tail.as_mut().filter(|_| ringing) {
            if t.age < LONGEST_TAIL && t.quiet < QUIET && t.gain > 0.0 {
                l2.fill(0.0);
                r2.fill(0.0);
                t.rig.space(true, [&mut *l2, &mut *r2]);
                // Another change is waiting, or the time is almost over.
                let hurry = !c.incoming.load(Relaxed).is_null();
                let leaving = hurry || t.age + RATE as usize > LONGEST_TAIL;
                let step = if hurry {
                    1.0 / FADE as f32
                } else {
                    1.0 / RATE as f32
                };
                let mut loud = 0f32;
                for i in 0..n {
                    if leaving {
                        t.gain = (t.gain - step).max(0.0);
                    }
                    left[i] += t.gain * l2[i];
                    right[i] += t.gain * r2[i];
                    loud = loud.max(l2[i].abs()).max(r2[i].abs());
                }
                t.age += n;
                t.quiet = if loud < 1e-5 { t.quiet + n } else { 0 };
            } else if c.outgoing.load(Acquire).is_null() {
                let t = self.tail.take().expect("there is a tail");
                // Only this thread fills it.
                c.outgoing.store(Box::into_raw(t.rig), Release);
            }
        }
        faults
    }
}

//! One complete sound: guitar in, stereo out.
//!
//! The voice is everything up to the cabinets and their tone. The space is what
//! follows and keeps sounding: delay, reverb, volume and width. They are apart
//! so that a change of sound can let the old repeats die on their own.
use crate::dial::Dial;
use crate::dsp::{
    delay::Delay,
    dynamics::{Compressor, Gate},
    eq::{Parametric, Tone},
    modulation::Modulation,
    reverb::Reverb,
    Glide,
};
use crate::preset::{Knobs, Preset};
use crate::{ir::Cabinet, level, nam::Capture, nam::Size, rt, CHUNK, FRAME_STEP, MAX_BLOCK, RATE};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

/// What MASTER aims for when it is automatic: loudness of an easy chord, and the
/// most that a hard one may reach.
const EVEN: f32 = 0.12;
const HARDEST: f32 = 0.9;
/// How much louder a pedal may leave it, 3 dB.
const BOOST: f32 = 1.413;
/// How long a sound hears the guitar before it is heard: the memory of an A1.
pub const WARM: usize = 8192;
/// Crossfade between sounds, 20 ms.
pub const FADE: usize = RATE as usize / 50;
/// Crossfade of the foot switch, 10 ms.
const STOMP: f32 = RATE as f32 / 100.0;
/// Largest part of the available time that one sound may take.
const TOO_HEAVY: f32 = 0.75;

type Buffer = [f32; MAX_BLOCK];
const EMPTY: Buffer = [0.0; MAX_BLOCK];

fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0, |m, v| m.max(v.abs()))
}

struct Stage {
    capture: Capture,
    amp: bool,
    stomp: bool,
    cab: usize,
    /// What a pedal gives at rest. The real one blocks it with a capacitor; left
    /// in, it would thump into the amp at every press of the switch.
    rest: f32,
    gain: [Glide; 2],
    /// To give the capture its own level: see `level`.
    level: [f32; 2],
}
impl Stage {
    fn run(&mut self, trims: [f32; 2], x: &[f32], out: &mut [f32], peaks: &mut [f32; 4]) {
        let mut buf = EMPTY;
        let input = &mut buf[..x.len()];
        for (i, x) in input.iter_mut().zip(x) {
            *i = x * self.gain[0].to(trims[0]);
        }
        peaks[0] = peaks[0].max(peak(input));
        self.capture.process(input, out);
        for o in &mut *out {
            *o = (*o - self.rest) * self.gain[1].to(trims[1]);
        }
        peaks[1] = peaks[1].max(peak(out));
    }
}

/// Delay and reverb, wherever they are.
struct Echoes {
    delay: Delay,
    reverb: Reverb,
}
impl Echoes {
    fn clear(&mut self) {
        self.delay.clear();
        self.reverb.clear();
    }
}

struct Voice {
    stereo: bool,
    parallel: bool,
    own_cabinets: bool,
    mod_post: bool,
    delay_post: bool,
    reverb_post: bool,
    gate: Gate,
    input: Glide,
    /// Brings the guitar to the level that the captures were made with.
    matched: f32,
    comp_pre: Compressor,
    modulation: Vec<Modulation>,
    before: Echoes,
    stages: Vec<Stage>,
    amps: usize,
    pressed: f32,
    lift: Glide,
    balance: Glide,
    cabs: [Option<Cabinet>; 2],
    ir_mix: Glide,
    tone: Vec<(Tone, Parametric, Compressor)>,
}

impl Voice {
    fn run(&mut self, k: &Knobs, guitar: &[f32], out: [&mut [f32]; 2], peaks: &mut [f32; 4]) {
        let n = guitar.len();
        let [left, right] = out;
        let mut gate = EMPTY;
        let gate = &mut gate[..n];
        self.gate.run(k.gate, guitar, gate);

        // Before the captures.
        let mut signal = EMPTY;
        let x = &mut signal[..n];
        for (x, g) in x.iter_mut().zip(guitar) {
            // The converter gives no more than this; a stray value must not
            // leave the compressor shut for seconds.
            *x = g.clamp(-1.0, 1.0) * self.input.to(k.input);
        }
        let comp = |post: bool| if k.comp_post == post { k.comp } else { 0.0 };
        self.comp_pre.run(comp(false), x);
        if !self.mod_post {
            self.modulation[0].run(k.chorus, k.chorus_rate, k.chorus_depth, x);
        }
        if !self.delay_post {
            self.before.delay.run(k.delay, false, [&mut *x, &mut []]);
        }
        if !self.reverb_post {
            let r = &mut self.before.reverb;
            r.run(k.reverb, k.decay, false, [&mut *x, &mut []]);
        }

        x.iter_mut().for_each(|x| *x *= self.matched);

        // Captures. `split` tells that left and right already differ.
        let mut split = false;
        let mut cabinets = !self.own_cabinets;
        let (mut wet, mut sum) = (EMPTY, EMPTY);
        let (wet, sum) = (&mut wet[..n], &mut sum[..n]);
        let balance = self.balance.0;
        let ramp = |i: usize, to: f32| balance + (to - balance) * (i + 1) as f32 / n as f32;
        let to = balance + (k.balance - balance) * (n as f32 / 480.0).min(1.0);
        let mut amp = 0;
        let was = self.pressed;
        for (s, trims) in self.stages.iter_mut().zip(k.trims) {
            let trims = [trims[0] * s.level[0], trims[1] * s.level[1]];
            s.run(trims, x, wet, peaks);
            if s.stomp {
                // It runs even when it is off: a stopped capture would come
                // back with the memory of whatever was played before.
                let target = k.stomp as u8 as f32;
                for (x, w) in x.iter_mut().zip(&*wet) {
                    self.pressed += (target - self.pressed).clamp(-1.0 / STOMP, 1.0 / STOMP);
                    *x = if self.pressed == 1.0 {
                        *w
                    } else {
                        *x + (w - *x) * self.pressed
                    };
                }
            } else if !s.amp || !self.parallel || self.amps < 2 {
                if s.amp && self.own_cabinets {
                    if let Some(c) = &mut self.cabs[s.cab] {
                        wet.chunks_exact_mut(CHUNK).for_each(|w| c.process(w));
                    }
                }
                x.copy_from_slice(wet);
            } else {
                if self.own_cabinets {
                    if let Some(c) = &mut self.cabs[s.cab] {
                        wet.chunks_exact_mut(CHUNK).for_each(|w| c.process(w));
                    }
                }
                for (i, w) in wet.iter_mut().enumerate() {
                    let b = ramp(i, to);
                    *w *= if amp == 0 { 1.0 - b } else { b };
                    sum[i] += *w;
                }
                if self.own_cabinets && self.stereo {
                    let side = if s.cab == 0 { &mut *left } else { &mut *right };
                    side.iter_mut().zip(&*wet).for_each(|(o, w)| *o = 2.0 * w);
                    split = true;
                }
                amp += 1;
                if amp == 2 {
                    x.copy_from_slice(sum);
                }
            }
        }
        self.balance.0 = to;
        // With its own cabinets but no amplifier, the cabinets still apply.
        cabinets |= self.amps == 0;

        if cabinets {
            match &mut self.cabs {
                [Some(a), Some(b)] => {
                    wet.copy_from_slice(x);
                    x.chunks_exact_mut(CHUNK).for_each(|x| a.process(x));
                    wet.chunks_exact_mut(CHUNK).for_each(|x| b.process(x));
                    for i in 0..n {
                        let m = self.ir_mix.to(k.ir_mix);
                        let (a, b) = ((1.0 - m) * x[i], m * wet[i]);
                        if self.stereo {
                            (left[i], right[i]) = (2.0 * a, 2.0 * b);
                        }
                        x[i] = a + b;
                    }
                    split = self.stereo;
                }
                [Some(c), None] | [None, Some(c)] => {
                    x.chunks_exact_mut(CHUNK).for_each(|x| c.process(x))
                }
                _ => {}
            }
        }
        if !split {
            left.copy_from_slice(x);
            right.copy_from_slice(x);
        }
        if self.cabs.iter().any(Option::is_some) {
            peaks[2] = peaks[2].max(peak(left));
        }

        // Tone, for each side.
        for (i, side) in [&mut *left, &mut *right].into_iter().take(self.tone.len()).enumerate() {
            let (tone, peq, comp_post) = &mut self.tone[i];
            tone.run(k.tone, side);
            peq.run(&k.peq, side);
            side.iter_mut().zip(&*gate).for_each(|(s, g)| *s *= g);
            comp_post.run(comp(true), side);
            if self.mod_post {
                self.modulation[i].run(k.chorus, k.chorus_rate, k.chorus_depth, side);
            }
        }
        // The volume that goes with the pedal moves with it, and before the
        // echoes: those already sounding stay as they are.
        if self.lift.0 != 1.0 || k.lift != 1.0 {
            for i in 0..n {
                let off = 1.0 - (was + (self.pressed - was) * (i + 1) as f32 / n as f32);
                let g = 1.0 + (self.lift.to(k.lift) - 1.0) * off * off;
                left[i] *= g;
                right[i] *= g;
            }
        }
    }
    /// Go to these knobs at once. For a sound that is not being heard.
    fn jump(&mut self, k: &Knobs) {
        self.input = Glide(k.input);
        self.balance = Glide(k.balance);
        self.pressed = k.stomp as u8 as f32;
        self.lift = Glide(k.lift);
        for (s, trims) in self.stages.iter_mut().zip(k.trims) {
            s.gain = [0, 1].map(|i| Glide(trims[i] * s.level[i]));
        }
    }
    fn clear(&mut self) {
        self.gate = Gate::default();
        self.comp_pre = Compressor::default();
        self.modulation.iter_mut().for_each(Modulation::clear);
        self.before.clear();
        self.stages.iter_mut().for_each(|s| s.capture.clear());
        self.cabs.iter_mut().flatten().for_each(Cabinet::clear);
        for (t, p, c) in &mut self.tone {
            t.clear();
            p.clear();
            *c = Compressor::default();
        }
    }
}

struct Space {
    stereo: bool,
    delay_post: bool,
    reverb_post: bool,
    echoes: Echoes,
    output: Glide,
    width: Glide,
}
impl Space {
    fn run(&mut self, k: &Knobs, ring: bool, out: [&mut [f32]; 2]) {
        let [left, right] = out;
        if self.delay_post {
            self.echoes
                .delay
                .run(k.delay, ring, [&mut *left, &mut *right]);
        }
        if self.reverb_post {
            let r = &mut self.echoes.reverb;
            r.run(k.reverb, k.decay, ring, [&mut *left, &mut *right]);
        }
        if !self.stereo {
            right.copy_from_slice(left);
        }
        for (l, r) in left.iter_mut().zip(right) {
            let g = self.output.to(k.output);
            let w = self.width.to(k.width);
            (*l, *r) = (*l * g, *r * g);
            if self.stereo && w != 1.0 {
                let (mid, side) = (0.5 * (*l + *r), 0.5 * (*l - *r) * w);
                (*l, *r) = (mid + side, mid - side);
            }
        }
    }
    fn ringing(&self) -> bool {
        (self.delay_post && self.echoes.delay.sounding())
            || (self.reverb_post && self.echoes.reverb.sounding())
    }
}

pub struct Rig {
    dial: Arc<Dial<Knobs>>,
    knobs: Knobs,
    voice: Voice,
    space: Box<Space>,
    space_kind: String,
    /// Part of the available time that it takes, measured when it was built.
    pub load: f32,
    recovering: usize,
    /// Highest levels: into and out of the captures, and after the cabinets.
    pub peaks: [f32; 4],
}

impl Rig {
    /// Loads everything a preset needs. Slow: never on the audio thread.
    pub fn build(
        p: &Preset,
        find: &dyn Fn(&str) -> Result<PathBuf, String>,
    ) -> Result<(Box<Self>, Arc<Dial<Knobs>>), String> {
        let named = |path: &str, e: String| {
            let why = e.rsplit(": ").next().unwrap_or("").to_string();
            let file = path.rsplit('/').next().unwrap_or("");
            format!("{file}: {why}")
        };
        let ir = |path: &str| -> Result<Vec<f32>, String> {
            crate::wav::load_ir(&find(path)?).map_err(|e| named(path, e))
        };
        let knobs = p.knobs();
        let (delay_post, reverb_post) = (p.delay_post == 1.0, p.reverb_post == 1.0);
        let stereo = p.stereo == 1.0;
        let tank = match p.spring_ir.as_str() {
            path if p.reverb_type == 6.0 && !path.is_empty() => Some(ir(path)?),
            _ => None,
        };
        let echoes = |stereo: bool| -> Result<Echoes, String> {
            Ok(Echoes {
                delay: Delay::new(p.delay_kind(), stereo, p.pingpong == 1.0, knobs.delay),
                reverb: Reverb::new(p.reverb_kind(), stereo, tank.as_deref())?,
            })
        };
        let mut stages = vec![];
        let chain = p.stages();
        for (s, trims) in chain.iter().zip(knobs.trims) {
            let size = if s.lite { Size::Lite } else { Size::Full };
            let mut capture =
                Capture::load(&find(&s.path)?, size).map_err(|e| named(&s.path, e))?;
            // Captures are loaded at rest, so one silent block shows it.
            let mut rest = [0.0; FRAME_STEP];
            if !s.amp {
                capture.process(&[0.0; FRAME_STEP], &mut rest);
            }
            stages.push(Stage {
                capture,
                amp: s.amp,
                stomp: s.stomp,
                cab: s.cab,
                rest: rest[0],
                gain: trims.map(Glide),
                level: [1.0; 2],
            });
        }
        let declared = stages.iter().map(|s| &s.capture);
        let declared = declared.map(|c| [c.input_level_dbu, c.output_level_dbu]);
        let mut matched = 1.0;
        if let Some(plan) = level::plan(&chain.iter().zip(declared).collect::<Vec<_>>()) {
            matched = plan.guitar;
            for (s, level) in stages.iter_mut().zip(plan.stages) {
                s.level = level;
            }
        }
        let cabinet = |path: &str| -> Result<Option<Cabinet>, String> {
            if path.is_empty() {
                return Ok(None);
            }
            Cabinet::new(&ir(path)?, CHUNK)
                .map(Some)
                .map_err(|e| named(path, e))
        };
        let [a, b] = p.cabinets();
        let sides = 1 + stereo as usize;
        let dial = Arc::new(Dial::new(knobs));
        let mut rig = Box::new(Self {
            dial: dial.clone(),
            knobs,
            voice: Voice {
                stereo,
                parallel: p.parallel(),
                own_cabinets: p.parallel() && p.cabinet_mode == 1.0,
                mod_post: p.mod_post == 1.0,
                delay_post,
                reverb_post,
                gate: Gate::default(),
                input: Glide(knobs.input),
                matched,
                comp_pre: Compressor::default(),
                modulation: (0..sides)
                    .map(|i| Modulation::new(p.modulation_kind(), 0.25 * i as f32))
                    .collect(),
                before: echoes(false)?,
                amps: stages.iter().filter(|s| s.amp).count(),
                stages,
                pressed: knobs.stomp as u8 as f32,
                lift: Glide(knobs.lift),
                balance: Glide(knobs.balance),
                cabs: [cabinet(a)?, cabinet(b)?],
                ir_mix: Glide(knobs.ir_mix),
                tone: (0..sides)
                    .map(|_| {
                        (
                            Tone::new(knobs.tone),
                            Parametric::new(knobs.peq),
                            Compressor::default(),
                        )
                    })
                    .collect(),
            },
            space: Box::new(Space {
                stereo,
                delay_post,
                reverb_post,
                echoes: echoes(stereo)?,
                output: Glide(knobs.output),
                width: Glide(knobs.width),
            }),
            space_kind: p.space_structure(),
            load: 0.0,
            recovering: 0,
            peaks: [0.0; 4],
        });
        rig.load = rig.measure();
        // Never refuse a sound because of a bad moment.
        for _ in 0..3 {
            if rig.load > TOO_HEAVY {
                std::thread::sleep(Duration::from_millis(20));
                rig.load = rig.load.min(rig.measure());
            }
        }
        if rig.load > TOO_HEAVY {
            return Err(format!(
                "This chain needs {:.0} % of the available time. Remove a stage or use A2 captures",
                100.0 * rig.load
            ));
        }
        rig.voice.jump(&rig.knobs);
        Ok((rig, dial))
    }

    /// The MASTER that makes this sound as loud as any other: the loudness of a
    /// chord played at ease, unless a hard one would then reach the limit. One
    /// without the pedal under the foot, and one with it.
    /// Takes about 0.1 s. Only for a sound that is not being heard.
    pub fn even_master(&mut self) -> Option<[f32; 2]> {
        let [off, on] = self.test_chord();
        let reach = |[loud, peak]: [f32; 2], aim: f32| (aim / loud).min(HARDEST / peak);
        let a = reach(off, EVEN).clamp(0.001, 1.0);
        // A pedal that is louder stands out, but only a little.
        let more = (on[0] / off[0]).clamp(1.0, BOOST);
        let b = reach(on, a * off[0] * more).clamp(0.001, 1.0);
        let good = |v: f32, peak: f32| v.is_finite() && peak > 1e-6;
        (good(a, off[1]) && good(b, on[1])).then_some([a, b])
    }
    /// Loudness of the easy chord and peak of the hard one, before MASTER:
    /// without the pedal under the foot, and with it.
    pub fn test_chord(&mut self) -> [[f32; 2]; 2] {
        const NOTES: [f32; 5] = [82.4, 110.0, 146.8, 196.0, 246.9];
        const PART: usize = 256 * MAX_BLOCK;
        // Roughly how an ear weighs a sound: less bass, more treble.
        let mut ear = [0.0; crate::dsp::eq::PARAMS];
        (ear[0], ear[1], ear[15], ear[16], ear[17]) = (1.0, 80.0, 1500.0, 4.0, 0.7);
        let mut k = self.knobs;
        (k.gate, k.lift) = (-81.0, 1.0);
        let mut found = [[0f32; 2]; 2];
        let pedal = self.voice.stages.iter().any(|s| s.stomp);
        for stomp in [k.stomp, !k.stomp].into_iter().take(1 + pedal as usize) {
            k.stomp = stomp;
            let worst = &mut found[stomp as usize];
            for (hard, level) in [(false, 0.3), (true, 0.7)] {
                self.voice.jump(&k);
                let mut seed = 7u32;
                let mut strings = NOTES.map(|hz| {
                    let pick = (0..(RATE as f32 / hz) as usize).map(|_| {
                        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                        seed as i32 as f32 / i32::MAX as f32
                    });
                    pick.collect::<Vec<f32>>()
                });
                let mut x: Vec<f32> = (0..PART)
                    .map(|i| {
                        let play = strings.iter_mut().map(|s| {
                            let (a, b) = (i % s.len(), (i + 1) % s.len());
                            let v = s[a];
                            s[a] = 0.498 * (v + s[b]);
                            v
                        });
                        play.sum()
                    })
                    .collect();
                let top = level / peak(&x);
                x.iter_mut().for_each(|x| *x *= top);
                let mut ears = [0; 2].map(|_| Parametric::new(ear));
                let mut energy = 0.0;
                for x in x.chunks_exact(MAX_BLOCK) {
                    let (mut l, mut r) = (EMPTY, EMPTY);
                    self.voice.run(&k, x, [&mut l, &mut r], &mut [0.0; 4]);
                    if hard {
                        worst[1] = worst[1].max(peak(&l)).max(peak(&r));
                        continue;
                    }
                    for (e, y) in ears.iter_mut().zip([&mut l, &mut r]) {
                        e.run(&ear, y);
                        energy += y.iter().map(|v| v * v).sum::<f32>();
                    }
                }
                if !hard {
                    worst[0] = worst[0].max((energy / (2 * PART) as f32).sqrt());
                }
                self.rest();
            }
        }
        if !pedal {
            found = [found[k.stomp as usize]; 2];
        }
        self.voice.jump(&self.knobs);
        found
    }
    /// Set the knobs of a sound that is not being heard.
    pub fn set_knobs(&mut self, k: Knobs) {
        self.knobs = k;
        self.voice.jump(&k);
        self.space.output = Glide(k.output);
    }

    /// Time taken by a typical fast block, as a part of its duration.
    fn measure(&mut self) -> f32 {
        let mut seed = 1u32;
        let mut times: Vec<f32> = (0..64)
            .map(|_| {
                let x: Buffer = std::array::from_fn(|_| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    0.05 * (seed as i32 as f32 / i32::MAX as f32)
                });
                let (mut l, mut r) = (EMPTY, EMPTY);
                let t = rt::thread_time();
                self.voice(&x, [&mut l, &mut r]);
                self.space(false, [&mut l, &mut r]);
                (rt::thread_time() - t).as_secs_f32()
            })
            .collect();
        self.rest();
        times.sort_by(f32::total_cmp);
        times[times.len() / 4] * RATE as f32 / MAX_BLOCK as f32
    }

    /// Return to a long silence. Takes milliseconds: not for the audio thread.
    pub fn rest(&mut self) {
        self.voice.clear();
        self.space.echoes.clear();
        self.voice
            .stages
            .iter_mut()
            .for_each(|s| s.capture.settle());
        self.recovering = 0;
        self.peaks = [0.0; 4];
    }

    /// Read the knobs. Once for each block, on the audio thread.
    pub fn listen(&mut self) {
        // SAFETY: a rig is on one thread at a time and is its only reader.
        if let Some(k) = unsafe { self.dial.take() } {
            self.knobs = k;
        }
    }

    /// Returns false when the audio was invalid and the rig restarted itself.
    pub fn voice(&mut self, guitar: &[f32], out: [&mut [f32]; 2]) -> bool {
        let [left, right] = out;
        self.voice.run(
            &self.knobs,
            guitar,
            [&mut *left, &mut *right],
            &mut self.peaks,
        );
        let valid = left.iter().chain(&*right).all(|v| v.abs() < 1e4);
        if !valid {
            self.voice.clear();
            self.recovering = WARM + FADE;
        }
        if self.recovering > 0 {
            for (l, r) in left.iter_mut().zip(right) {
                self.recovering = self.recovering.saturating_sub(1);
                let gain = (1.0 - self.recovering as f32 / FADE as f32).max(0.0);
                (*l, *r) = if gain > 0.0 {
                    (*l * gain, *r * gain)
                } else {
                    (0.0, 0.0)
                };
            }
        }
        valid
    }
    /// With `ring` the guitar no longer goes in, and what was sounding goes on.
    pub fn space(&mut self, ring: bool, out: [&mut [f32]; 2]) -> bool {
        let [left, right] = out;
        self.space.run(&self.knobs, ring, [&mut *left, &mut *right]);
        let valid = left.iter().chain(&*right).all(|v| v.is_finite());
        if !valid {
            self.space.echoes.clear();
            left.fill(0.0);
            right.fill(0.0);
        }
        valid
    }
    /// What the gate hears, and whether it is open.
    pub fn gate(&self) -> (f32, bool) {
        (self.voice.gate.envelope, self.voice.gate.open)
    }
    pub fn ringing(&self) -> bool {
        self.space.ringing()
    }
    /// Take over the delay and reverb of another sound, if they are the same
    /// and set alike. If not, the old repeats must end as they were.
    pub fn inherit(&mut self, old: &mut Self) -> bool {
        let delay = |k: &Knobs| {
            let d = k.delay;
            (d.amount > 0.0).then_some((d.ms, d.feedback, d.character))
        };
        let reverb = |k: &Knobs| (k.reverb > 0.0).then_some(k.decay);
        let (a, b) = (&self.knobs, &old.knobs);
        let same =
            self.space_kind == old.space_kind && delay(a) == delay(b) && reverb(a) == reverb(b);
        if same {
            std::mem::swap(&mut self.space, &mut old.space);
        }
        same
    }
}

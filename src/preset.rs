//! A sound: the capture chain, its effects and every knob. The JSON is the one
//! that SUTGE 0.8 wrote, so its presets open here unchanged.
use crate::dsp::{delay, eq, modulation, space::Character};
use crate::level;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Peq {
    pub enabled: bool,
    pub low_cut: f64,
    pub high_cut: f64,
    /// Frequency, gain and Q.
    pub bands: [[f64; 3]; 5],
}
impl Default for Peq {
    fn default() -> Self {
        Self {
            enabled: false,
            low_cut: 0.0,
            high_cut: 0.0,
            bands: [
                [100.0, 0.0, 0.707],
                [250.0, 0.0, 1.0],
                [750.0, 0.0, 1.0],
                [2200.0, 0.0, 1.0],
                [6000.0, 0.0, 0.707],
            ],
        }
    }
}

/// An extra pedal, or the second amplifier.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Extra {
    #[serde(skip_serializing_if = "String::is_empty")]
    pub id: String,
    pub model: String,
    pub enabled: bool,
    pub slim: f64,
    pub input_trim_db: f64,
    pub output_trim_db: f64,
}
impl Default for Extra {
    fn default() -> Self {
        Self {
            id: String::new(),
            model: String::new(),
            enabled: true,
            slim: 1.0,
            input_trim_db: 0.0,
            output_trim_db: 0.0,
        }
    }
}

macro_rules! preset {
    ($($name:ident: $kind:ty = $value:expr),* $(,)?) => {
        #[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
        #[serde(default)]
        pub struct Preset { $(pub $name: $kind),* }
        impl Default for Preset {
            fn default() -> Self { Self { $($name: $value),* } }
        }
    };
}
preset! {
    // Captures. "nam1" is the first pedal and "nam2" the first amplifier.
    model: String = String::new(),
    nam1_enabled: bool = true,
    slim: f64 = 1.0,
    nam1_in_db: f64 = 0.0,
    nam1_out_db: f64 = 0.0,
    pedals: Vec<Extra> = vec![],
    pedal_order: Option<Vec<String>> = None,
    stomp_target: String = "nam1".into(),
    second: String = String::new(),
    bypass_nam2: bool = false,
    slim2: f64 = 1.0,
    nam2_in_db: f64 = 0.0,
    nam2_out_db: f64 = 0.0,
    amp_b: Option<Extra> = None,
    amp_reverse: bool = false,
    routing: String = "series".into(),
    amp_balance: f64 = 0.5,
    bypass_amps: bool = false,
    // Cabinets.
    ir: String = String::new(),
    ir2: String = String::new(),
    ir_mix: f64 = 0.5,
    cabinet_mode: f64 = 0.0,
    bypass_ir: bool = false,
    bypass_ir_a: bool = false,
    bypass_ir_b: bool = false,
    // Front panel. With `input` at 1 a capture gets the level it was made with.
    // It was once a choice: `level_match` tells the presets that did without.
    level_match: Option<bool> = None,
    input: f64 = 1.0,
    // SUTGE sets `output` whenever the sound changes.
    master_auto: Option<bool> = None,
    // What it found, without the pedal under the foot and with it.
    masters: Option<[f64; 2]> = None,
    output: f64 = 0.15,
    bass: f64 = 0.0,
    mid: f64 = 0.0,
    treble: f64 = 0.0,
    gate: f64 = -81.0,
    peq: Peq = Peq::default(),
    stereo: f64 = 0.0,
    stereo_width: f64 = 1.0,
    // Effects. Each "amount" remembers the setting while the effect is off.
    comp: f64 = 0.0,
    comp_amount: f64 = 0.35,
    comp_post: f64 = 0.0,
    chorus: f64 = 0.0,
    chorus_amount: f64 = 0.35,
    chorus_rate: f64 = 0.8,
    chorus_depth: f64 = 0.5,
    modulation_type: f64 = 4.0,
    mod_post: f64 = 0.0,
    delay: f64 = 0.0,
    delay_amount: f64 = 0.25,
    delay_ms: f64 = 350.0,
    delay_feedback: f64 = 0.35,
    delay_type: f64 = 0.0,
    delay_post: f64 = 1.0,
    pingpong: f64 = 0.0,
    tape_character: f64 = 0.5,
    reverb: f64 = 0.0,
    reverb_amount: f64 = 0.25,
    decay: f64 = 1.5,
    reverb_type: f64 = 4.0,
    reverb_post: f64 = 1.0,
    spring_ir: String = String::new(),
}

/// A capture in the chain, ready to be loaded.
#[derive(Clone, Debug, PartialEq)]
pub struct Stage {
    pub path: String,
    pub lite: bool,
    pub amp: bool,
    /// The one that the foot switch turns on and off without reloading.
    pub stomp: bool,
    /// Cabinet of this amplifier when each has its own.
    pub cab: usize,
    pub trims: [f32; 2],
}

fn within(name: &str, v: f64, low: f64, high: f64) -> Result<(), String> {
    if v.is_finite() && (low..=high).contains(&v) {
        Ok(())
    } else {
        Err(format!("Invalid {name}"))
    }
}

impl Preset {
    /// Reads and checks a preset. Missing fields take their default value.
    pub fn parse(v: &serde_json::Value) -> Result<Self, String> {
        if !v.is_object() {
            return Err("Expected preset object".into());
        }
        let mut p: Self =
            serde_json::from_value(v.clone()).map_err(|e| format!("Invalid preset: {e}"))?;
        p.settle()?;
        p.check()?;
        Ok(p)
    }

    /// Bring older presets up to date and fill in what is implied.
    fn settle(&mut self) -> Result<(), String> {
        if [0.0, 1.0, 2.0].contains(&self.reverb_type) {
            self.reverb_type = 4.0;
        }
        if self.modulation_type == 0.0 {
            self.modulation_type = 4.0;
        }
        if (0.2..0.3).contains(&self.decay) {
            self.decay = 0.3;
        }
        // An IR in the amplifier's place is a cabinet.
        if self.second.to_lowercase().ends_with(".wav") {
            let ir = std::mem::take(&mut self.second);
            if self.ir.is_empty() {
                self.ir = ir;
            }
        }
        for (value, amount) in [
            (self.comp, &mut self.comp_amount),
            (self.chorus, &mut self.chorus_amount),
            (self.delay, &mut self.delay_amount),
            (self.reverb, &mut self.reverb_amount),
        ] {
            if value > 0.0 {
                *amount = value;
            }
        }
        let mut ids: HashSet<String> = ["nam1".to_string()].into();
        for p in &self.pedals {
            let digits = p.id.strip_prefix('p').unwrap_or("");
            let good = (1..=16).contains(&digits.len())
                && digits.bytes().all(|b| b.is_ascii_digit())
                && ids.insert(p.id.clone());
            if !p.id.is_empty() && !good {
                return Err("Invalid or duplicate pedal ID".into());
            }
        }
        for p in &mut self.pedals {
            if p.id.is_empty() {
                let free = (1..).map(|n| format!("p{n}")).find(|i| !ids.contains(i));
                p.id = free.expect("endless");
                ids.insert(p.id.clone());
            }
        }
        let order = self.pedal_order.get_or_insert_with(|| {
            let rest = self.pedals.iter().map(|p| p.id.clone());
            ["nam1".to_string()].into_iter().chain(rest).collect()
        });
        if order.len() != ids.len() || order.iter().cloned().collect::<HashSet<_>>() != ids {
            return Err("Pedal order must include each pedal once".into());
        }
        if !ids.contains(&self.stomp_target) {
            return Err("Invalid Stomp target".into());
        }
        if let Some(b) = &mut self.amp_b {
            b.id.clear();
        }
        self.amp_reverse &= self.amp_b.is_some();
        // Presets from before these existed keep sounding as they did.
        let captures = self
            .files()
            .iter()
            .any(|f| f.to_lowercase().ends_with(".nam"));
        self.master_auto.get_or_insert(!captures);
        if self.master_auto != Some(true) {
            self.masters = None;
        }
        if self.level_match != Some(true) {
            self.unmatched();
        }
        Ok(())
    }

    /// A preset that sent the guitar as it came: the same sound, now counted
    /// from the level of the capture. Only where that level is certain.
    fn unmatched(&mut self) {
        let chain = self.stages();
        let known = |s: &Stage| s.path.to_lowercase().contains("amalgam");
        if !chain.is_empty() && chain.iter().all(known) {
            let more = level::gain(level::REFERENCE - level::CARD) as f64;
            self.input = (self.input * more).min(10.0);
        }
        self.level_match = Some(true);
    }

    fn check(&self) -> Result<(), String> {
        for (name, v, low, high) in [
            ("slim", self.slim, 0.0, 1.0),
            ("slim2", self.slim2, 0.0, 1.0),
            ("amp_balance", self.amp_balance, 0.0, 1.0),
            ("ir_mix", self.ir_mix, 0.0, 1.0),
            ("input", self.input, 0.0, 10.0),
            ("output", self.output, 0.0, 1.0),
            ("bass", self.bass, -20.0, 20.0),
            ("mid", self.mid, -15.0, 15.0),
            ("treble", self.treble, -10.0, 10.0),
            ("gate", self.gate, -81.0, -30.0),
            ("stereo_width", self.stereo_width, 0.0, 1.0),
            ("comp", self.comp, 0.0, 1.0),
            ("comp_amount", self.comp_amount, 0.0, 1.0),
            ("chorus", self.chorus, 0.0, 1.0),
            ("chorus_amount", self.chorus_amount, 0.0, 1.0),
            ("chorus_rate", self.chorus_rate, 0.1, 5.0),
            ("chorus_depth", self.chorus_depth, 0.0, 1.0),
            ("delay", self.delay, 0.0, 1.0),
            ("delay_amount", self.delay_amount, 0.0, 1.0),
            ("delay_ms", self.delay_ms, 20.0, 1000.0),
            ("delay_feedback", self.delay_feedback, 0.0, 0.85),
            ("tape_character", self.tape_character, 0.0, 1.0),
            ("reverb", self.reverb, 0.0, 1.0),
            ("reverb_amount", self.reverb_amount, 0.0, 1.0),
            ("decay", self.decay, 0.2, 5.0),
            ("nam1_in_db", self.nam1_in_db, -24.0, 24.0),
            ("nam1_out_db", self.nam1_out_db, -24.0, 24.0),
            ("nam2_in_db", self.nam2_in_db, -24.0, 24.0),
            ("nam2_out_db", self.nam2_out_db, -24.0, 24.0),
        ] {
            within(name, v, low, high)?;
        }
        for (name, v, low, high) in [
            ("cabinet_mode", self.cabinet_mode, 0.0, 1.0),
            ("stereo", self.stereo, 0.0, 1.0),
            ("comp_post", self.comp_post, 0.0, 1.0),
            ("modulation_type", self.modulation_type, 1.0, 4.0),
            ("mod_post", self.mod_post, 0.0, 1.0),
            ("delay_type", self.delay_type, 0.0, 2.0),
            ("delay_post", self.delay_post, 0.0, 1.0),
            ("pingpong", self.pingpong, 0.0, 1.0),
            ("reverb_type", self.reverb_type, 3.0, 6.0),
            ("reverb_post", self.reverb_post, 0.0, 1.0),
        ] {
            within(name, v, low, high)?;
            within(name, v.fract(), 0.0, 0.0)?;
        }
        for m in self.masters.iter().flatten() {
            within("masters", *m, 0.001, 1.0)?;
        }
        if !["series", "parallel"].contains(&self.routing.as_str()) {
            return Err("Invalid amplifier routing".into());
        }
        if self.pedals.len() > 15 {
            return Err("Too many pedals".into());
        }
        for e in self.pedals.iter().chain(&self.amp_b) {
            within("slim", e.slim, 0.0, 1.0)?;
            within("stage trim", e.input_trim_db, -24.0, 24.0)?;
            within("stage trim", e.output_trim_db, -24.0, 24.0)?;
        }
        let q = &self.peq;
        let cut = |v: f64, low: f64, high: f64| v == 0.0 || (low..=high).contains(&v);
        if !cut(q.low_cut, 20.0, 2000.0)
            || !cut(q.high_cut, 1000.0, 20000.0)
            || (q.low_cut > 0.0 && q.high_cut > 0.0 && q.low_cut >= q.high_cut)
        {
            return Err("Invalid EQ cuts".into());
        }
        for b in &q.bands {
            within("EQ bands", b[0], 20.0, 20000.0)?;
            within("EQ bands", b[1], -15.0, 15.0)?;
            within("EQ bands", b[2], 0.2, 8.0)?;
        }
        Ok(())
    }

    /// Every file the preset names, used or not.
    pub fn files_mut(&mut self) -> impl Iterator<Item = &mut String> {
        let extras = self.pedals.iter_mut().chain(&mut self.amp_b);
        [
            &mut self.model,
            &mut self.second,
            &mut self.ir,
            &mut self.ir2,
            &mut self.spring_ir,
        ]
        .into_iter()
        .chain(extras.map(|e| &mut e.model))
        .filter(|f| !f.is_empty())
    }
    pub fn files(&self) -> Vec<String> {
        self.clone().files_mut().map(|f| f.clone()).collect()
    }

    /// The assigned pedal's capture and whether it is on.
    pub fn stomp(&self) -> (&str, bool) {
        match self.pedals.iter().find(|p| p.id == self.stomp_target) {
            Some(p) => (&p.model, p.enabled),
            None => (&self.model, self.nam1_enabled),
        }
    }
    pub fn set_stomp(&mut self, on: bool) {
        match self.pedals.iter_mut().find(|p| p.id == self.stomp_target) {
            Some(p) => p.enabled = on,
            None => self.nam1_enabled = on,
        }
    }

    /// Captures in playing order, without those that are switched off. The
    /// pedal under the foot switch is always there.
    pub fn stages(&self) -> Vec<Stage> {
        let mut out = vec![];
        let first = Extra {
            id: "nam1".into(),
            model: self.model.clone(),
            enabled: self.nam1_enabled,
            slim: self.slim,
            input_trim_db: self.nam1_in_db,
            output_trim_db: self.nam1_out_db,
        };
        let mut add = |e: &Extra, amp: bool, cab: usize| {
            let stomp = !amp && e.id == self.stomp_target;
            if !e.model.is_empty() && (e.enabled || stomp) {
                out.push(Stage {
                    path: e.model.clone(),
                    lite: e.slim < 0.5,
                    amp,
                    stomp,
                    cab,
                    trims: [e.input_trim_db as f32, e.output_trim_db as f32],
                });
            }
        };
        for id in self.pedal_order.iter().flatten() {
            let pedal = self.pedals.iter().find(|p| p.id == *id).unwrap_or(&first);
            add(pedal, false, 0);
        }
        if !self.bypass_amps {
            let a = Extra {
                id: String::new(),
                model: self.second.clone(),
                enabled: !self.bypass_nam2,
                slim: self.slim2,
                input_trim_db: self.nam2_in_db,
                output_trim_db: self.nam2_out_db,
            };
            let mut amps = vec![(a, 0)];
            amps.extend(self.amp_b.clone().map(|b| (b, 1)));
            if self.routing == "series" && self.amp_reverse {
                amps.reverse();
            }
            amps.iter().for_each(|(e, cab)| add(e, true, *cab));
        }
        out
    }
    /// The two cabinets in use; empty when there is none.
    pub fn cabinets(&self) -> [&str; 2] {
        [
            if self.bypass_ir || self.bypass_ir_a {
                ""
            } else {
                &self.ir
            },
            if self.bypass_ir || self.bypass_ir_b {
                ""
            } else {
                &self.ir2
            },
        ]
    }
    pub fn parallel(&self) -> bool {
        self.routing == "parallel"
    }

    /// Whether there is a capture or a cabinet in use.
    pub fn sounds(&self) -> bool {
        !self.stages().is_empty() || self.cabinets().iter().any(|c| !c.is_empty())
    }
    /// Two presets with the same structure differ only in knobs, so one can
    /// become the other without loading anything.
    pub fn structure(&self) -> String {
        let stages: Vec<_> = self
            .stages()
            .into_iter()
            .map(|s| (s.path, s.lite, s.amp, s.stomp, s.cab))
            .collect();
        format!(
            "{stages:?}{:?}{:?}",
            self.cabinets(),
            [
                self.parallel() as u8 as f64,
                self.cabinet_mode,
                self.stereo,
                self.modulation_type,
                self.mod_post,
            ]
        ) + &self.space_structure()
    }
    /// The same for delay and reverb. When it does not change, neither do the
    /// repeats already sounding.
    pub fn space_structure(&self) -> String {
        let tank = if self.reverb_type == 6.0 {
            self.spring_ir.as_str()
        } else {
            ""
        };
        format!(
            "{:?}{tank}",
            [
                self.stereo,
                self.delay_type,
                self.delay_post,
                self.pingpong,
                self.reverb_type,
                self.reverb_post
            ]
        )
    }

    pub fn modulation_kind(&self) -> modulation::Kind {
        match self.modulation_type as u8 {
            1 => modulation::Kind::Tremolo,
            2 => modulation::Kind::Harmonic,
            3 => modulation::Kind::Phaser,
            _ => modulation::Kind::Chorus,
        }
    }
    pub fn delay_kind(&self) -> delay::Kind {
        match self.delay_type as u8 {
            1 => delay::Kind::Analog,
            2 => delay::Kind::Tape,
            _ => delay::Kind::Digital,
        }
    }
    pub fn reverb_kind(&self) -> Character {
        match self.reverb_type as u8 {
            3 => Character::Room,
            5 => Character::Plate,
            6 => Character::Spring,
            _ => Character::Hall,
        }
    }

    /// Take the MASTER that was found, for the pedal as it is now.
    pub fn set_masters(&mut self, m: [f64; 2]) {
        self.masters = Some(m);
        self.output = m[self.stomp().1 as usize];
    }
    /// All that changes how loud it is, except MASTER and the pedal under the
    /// foot. The gate and the echoes are left out: they do not count.
    pub fn loudness(&self) -> String {
        let trims: Vec<_> = self.stages().iter().map(|s| s.trims).collect();
        format!(
            "{}{trims:?}{:?}{:?}",
            self.structure(),
            self.peq,
            [
                self.input,
                self.bass,
                self.mid,
                self.treble,
                self.comp,
                self.comp_post,
                self.chorus,
                self.chorus_rate,
                self.chorus_depth,
                self.amp_balance,
                self.ir_mix,
            ]
        )
    }

    /// The knobs, as the audio side reads them.
    pub fn knobs(&self) -> Knobs {
        let q = &self.peq;
        let mut peq: eq::Settings = [0.0; eq::PARAMS];
        peq[0] = q.enabled as u8 as f32;
        peq[1] = q.low_cut as f32;
        peq[2] = q.high_cut as f32;
        for (to, from) in peq[3..].iter_mut().zip(q.bands.iter().flatten()) {
            *to = *from as f32;
        }
        let mut trims = [[1.0; 2]; MAX_STAGES];
        for (t, s) in trims.iter_mut().zip(self.stages()) {
            *t = s.trims.map(|db| 10f32.powf(db / 20.0));
        }
        let f = |v: f64| v as f32;
        let [off, on] = self.masters.unwrap_or([self.output; 2]);
        Knobs {
            input: f(self.input),
            output: f(on),
            lift: if off == on { 1.0 } else { f(off / on) },
            tone: [f(self.bass), f(self.mid), f(self.treble)],
            peq,
            gate: f(self.gate),
            comp: f(self.comp),
            comp_post: self.comp_post == 1.0,
            stomp: self.stomp().1,
            balance: f(self.amp_balance),
            ir_mix: f(self.ir_mix),
            width: f(self.stereo_width),
            chorus: f(self.chorus),
            chorus_rate: f(self.chorus_rate),
            chorus_depth: f(self.chorus_depth),
            delay: delay::Params {
                amount: f(self.delay),
                ms: f(self.delay_ms),
                feedback: f(self.delay_feedback),
                character: f(self.tape_character),
            },
            reverb: f(self.reverb),
            decay: f(self.decay),
            trims,
        }
    }
}

/// Fifteen extra pedals, the first one and two amplifiers.
pub const MAX_STAGES: usize = 18;

#[derive(Clone, Copy)]
pub struct Knobs {
    pub input: f32,
    pub output: f32,
    /// How much more it gives while the pedal under the foot is off.
    pub lift: f32,
    pub tone: [f32; 3],
    pub peq: eq::Settings,
    pub gate: f32,
    pub comp: f32,
    pub comp_post: bool,
    pub stomp: bool,
    pub balance: f32,
    pub ir_mix: f32,
    pub width: f32,
    pub chorus: f32,
    pub chorus_rate: f32,
    pub chorus_depth: f32,
    pub delay: delay::Params,
    pub reverb: f32,
    pub decay: f32,
    /// Input and output gain of each stage, linear.
    pub trims: [[f32; 2]; MAX_STAGES],
}

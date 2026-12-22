/* ------------------------------------------------------------
name: "hall"
Code generated with Faust 2.79.3 (https://faust.grame.fr)
Compilation options: -lang rust -ct 1 -cn Hall -es 1 -mcd 16 -mdd 1024 -mdy 33 -single -ftz 0
------------------------------------------------------------ */

pub type FaustFloat = F32;
fn Hall_faustpower2_f(value: F32) -> F32 {
	return value * value;
}
mod ffi {
	use std::os::raw::c_float;
	// Conditionally compile the link attribute only on non-Windows platforms
	#[cfg_attr(not(target_os = "windows"), link(name = "m"))]
	extern "C" {
		pub fn remainderf(from: c_float, to: c_float) -> c_float;
		pub fn rintf(val: c_float) -> c_float;
	}
}
fn remainder_f32(from: f32, to: f32) -> f32 {
	unsafe { ffi::remainderf(from, to) }
}
fn rint_f32(val: f32) -> f32 {
	unsafe { ffi::rintf(val) }
}

pub const FAUST_INPUTS: usize = 2;
pub const FAUST_OUTPUTS: usize = 2;
pub const FAUST_ACTIVES: usize = 1;
pub const FAUST_PASSIVES: usize = 0;

#[cfg_attr(feature = "default-boxed", derive(default_boxed::DefaultBoxed))]
#[repr(C)]
pub struct Hall {
	fSampleRate: i32,
	fConst0: F32,
	fConst1: F32,
	fConst2: F32,
	fHslider0: F32,
	fConst3: F32,
	fRec10: [F32;2],
	IOTA0: i32,
	fVec0: [F32;32768],
	fConst4: F32,
	iConst5: i32,
	fVec1: [F32;8192],
	iConst6: i32,
	fVec2: [F32;2048],
	iConst7: i32,
	fRec8: [F32;2],
	fConst8: F32,
	fConst9: F32,
	fRec13: [F32;2],
	fVec3: [F32;32768],
	fConst10: F32,
	iConst11: i32,
	fVec4: [F32;4096],
	iConst12: i32,
	fRec11: [F32;2],
	fConst13: F32,
	fConst14: F32,
	fRec16: [F32;2],
	fVec5: [F32;16384],
	fConst15: F32,
	iConst16: i32,
	fVec6: [F32;4096],
	iConst17: i32,
	fRec14: [F32;2],
	fConst18: F32,
	fConst19: F32,
	fRec19: [F32;2],
	fVec7: [F32;32768],
	fConst20: F32,
	iConst21: i32,
	fVec8: [F32;4096],
	iConst22: i32,
	fRec17: [F32;2],
	fConst23: F32,
	fConst24: F32,
	fRec22: [F32;2],
	fVec9: [F32;16384],
	fConst25: F32,
	iConst26: i32,
	fVec10: [F32;8192],
	fVec11: [F32;2048],
	iConst27: i32,
	fRec20: [F32;2],
	fConst28: F32,
	fConst29: F32,
	fRec25: [F32;2],
	fVec12: [F32;16384],
	fConst30: F32,
	iConst31: i32,
	fVec13: [F32;4096],
	iConst32: i32,
	fRec23: [F32;2],
	fConst33: F32,
	fConst34: F32,
	fRec28: [F32;2],
	fVec14: [F32;16384],
	fConst35: F32,
	iConst36: i32,
	fVec15: [F32;4096],
	iConst37: i32,
	fRec26: [F32;2],
	fConst38: F32,
	fConst39: F32,
	fRec31: [F32;2],
	fVec16: [F32;16384],
	fConst40: F32,
	iConst41: i32,
	fVec17: [F32;2048],
	iConst42: i32,
	fRec29: [F32;2],
	fRec0: [F32;2],
	fRec1: [F32;2],
	fRec2: [F32;2],
	fRec3: [F32;2],
	fRec4: [F32;2],
	fRec5: [F32;2],
	fRec6: [F32;2],
	fRec7: [F32;2],
}

impl Hall {
		
	pub fn new() -> Hall { 
		Hall {
			fSampleRate: 0,
			fConst0: 0.0,
			fConst1: 0.0,
			fConst2: 0.0,
			fHslider0: 0.0,
			fConst3: 0.0,
			fRec10: [0.0;2],
			IOTA0: 0,
			fVec0: [0.0;32768],
			fConst4: 0.0,
			iConst5: 0,
			fVec1: [0.0;8192],
			iConst6: 0,
			fVec2: [0.0;2048],
			iConst7: 0,
			fRec8: [0.0;2],
			fConst8: 0.0,
			fConst9: 0.0,
			fRec13: [0.0;2],
			fVec3: [0.0;32768],
			fConst10: 0.0,
			iConst11: 0,
			fVec4: [0.0;4096],
			iConst12: 0,
			fRec11: [0.0;2],
			fConst13: 0.0,
			fConst14: 0.0,
			fRec16: [0.0;2],
			fVec5: [0.0;16384],
			fConst15: 0.0,
			iConst16: 0,
			fVec6: [0.0;4096],
			iConst17: 0,
			fRec14: [0.0;2],
			fConst18: 0.0,
			fConst19: 0.0,
			fRec19: [0.0;2],
			fVec7: [0.0;32768],
			fConst20: 0.0,
			iConst21: 0,
			fVec8: [0.0;4096],
			iConst22: 0,
			fRec17: [0.0;2],
			fConst23: 0.0,
			fConst24: 0.0,
			fRec22: [0.0;2],
			fVec9: [0.0;16384],
			fConst25: 0.0,
			iConst26: 0,
			fVec10: [0.0;8192],
			fVec11: [0.0;2048],
			iConst27: 0,
			fRec20: [0.0;2],
			fConst28: 0.0,
			fConst29: 0.0,
			fRec25: [0.0;2],
			fVec12: [0.0;16384],
			fConst30: 0.0,
			iConst31: 0,
			fVec13: [0.0;4096],
			iConst32: 0,
			fRec23: [0.0;2],
			fConst33: 0.0,
			fConst34: 0.0,
			fRec28: [0.0;2],
			fVec14: [0.0;16384],
			fConst35: 0.0,
			iConst36: 0,
			fVec15: [0.0;4096],
			iConst37: 0,
			fRec26: [0.0;2],
			fConst38: 0.0,
			fConst39: 0.0,
			fRec31: [0.0;2],
			fVec16: [0.0;16384],
			fConst40: 0.0,
			iConst41: 0,
			fVec17: [0.0;2048],
			iConst42: 0,
			fRec29: [0.0;2],
			fRec0: [0.0;2],
			fRec1: [0.0;2],
			fRec2: [0.0;2],
			fRec3: [0.0;2],
			fRec4: [0.0;2],
			fRec5: [0.0;2],
			fRec6: [0.0;2],
			fRec7: [0.0;2],
		}
	}

	pub fn get_sample_rate(&self) -> i32 { self.fSampleRate as i32}
	
	pub fn class_init(sample_rate: i32) {
	}
	pub fn instance_reset_params(&mut self) {
		self.fHslider0 = 1.5;
	}
	pub fn instance_clear(&mut self) {
		for l0 in 0..2 {
			self.fRec10[l0 as usize] = 0.0;
		}
		self.IOTA0 = 0;
		for l1 in 0..32768 {
			self.fVec0[l1 as usize] = 0.0;
		}
		for l2 in 0..8192 {
			self.fVec1[l2 as usize] = 0.0;
		}
		for l3 in 0..2048 {
			self.fVec2[l3 as usize] = 0.0;
		}
		for l4 in 0..2 {
			self.fRec8[l4 as usize] = 0.0;
		}
		for l5 in 0..2 {
			self.fRec13[l5 as usize] = 0.0;
		}
		for l6 in 0..32768 {
			self.fVec3[l6 as usize] = 0.0;
		}
		for l7 in 0..4096 {
			self.fVec4[l7 as usize] = 0.0;
		}
		for l8 in 0..2 {
			self.fRec11[l8 as usize] = 0.0;
		}
		for l9 in 0..2 {
			self.fRec16[l9 as usize] = 0.0;
		}
		for l10 in 0..16384 {
			self.fVec5[l10 as usize] = 0.0;
		}
		for l11 in 0..4096 {
			self.fVec6[l11 as usize] = 0.0;
		}
		for l12 in 0..2 {
			self.fRec14[l12 as usize] = 0.0;
		}
		for l13 in 0..2 {
			self.fRec19[l13 as usize] = 0.0;
		}
		for l14 in 0..32768 {
			self.fVec7[l14 as usize] = 0.0;
		}
		for l15 in 0..4096 {
			self.fVec8[l15 as usize] = 0.0;
		}
		for l16 in 0..2 {
			self.fRec17[l16 as usize] = 0.0;
		}
		for l17 in 0..2 {
			self.fRec22[l17 as usize] = 0.0;
		}
		for l18 in 0..16384 {
			self.fVec9[l18 as usize] = 0.0;
		}
		for l19 in 0..8192 {
			self.fVec10[l19 as usize] = 0.0;
		}
		for l20 in 0..2048 {
			self.fVec11[l20 as usize] = 0.0;
		}
		for l21 in 0..2 {
			self.fRec20[l21 as usize] = 0.0;
		}
		for l22 in 0..2 {
			self.fRec25[l22 as usize] = 0.0;
		}
		for l23 in 0..16384 {
			self.fVec12[l23 as usize] = 0.0;
		}
		for l24 in 0..4096 {
			self.fVec13[l24 as usize] = 0.0;
		}
		for l25 in 0..2 {
			self.fRec23[l25 as usize] = 0.0;
		}
		for l26 in 0..2 {
			self.fRec28[l26 as usize] = 0.0;
		}
		for l27 in 0..16384 {
			self.fVec14[l27 as usize] = 0.0;
		}
		for l28 in 0..4096 {
			self.fVec15[l28 as usize] = 0.0;
		}
		for l29 in 0..2 {
			self.fRec26[l29 as usize] = 0.0;
		}
		for l30 in 0..2 {
			self.fRec31[l30 as usize] = 0.0;
		}
		for l31 in 0..16384 {
			self.fVec16[l31 as usize] = 0.0;
		}
		for l32 in 0..2048 {
			self.fVec17[l32 as usize] = 0.0;
		}
		for l33 in 0..2 {
			self.fRec29[l33 as usize] = 0.0;
		}
		for l34 in 0..2 {
			self.fRec0[l34 as usize] = 0.0;
		}
		for l35 in 0..2 {
			self.fRec1[l35 as usize] = 0.0;
		}
		for l36 in 0..2 {
			self.fRec2[l36 as usize] = 0.0;
		}
		for l37 in 0..2 {
			self.fRec3[l37 as usize] = 0.0;
		}
		for l38 in 0..2 {
			self.fRec4[l38 as usize] = 0.0;
		}
		for l39 in 0..2 {
			self.fRec5[l39 as usize] = 0.0;
		}
		for l40 in 0..2 {
			self.fRec6[l40 as usize] = 0.0;
		}
		for l41 in 0..2 {
			self.fRec7[l41 as usize] = 0.0;
		}
	}
	pub fn instance_constants(&mut self, sample_rate: i32) {
		self.fSampleRate = sample_rate;
		self.fConst0 = F32::min(1.92e+05, F32::max(1.0, (self.fSampleRate) as F32));
		self.fConst1 = F32::floor(0.219991 * self.fConst0 + 0.5);
		self.fConst2 = 6.9077554 * (self.fConst1 / self.fConst0);
		self.fConst3 = F32::cos(40840.703 / self.fConst0);
		self.fConst4 = F32::floor(0.019123 * self.fConst0 + 0.5);
		self.iConst5 = (F32::min(16384.0, F32::max(0.0, self.fConst1 - self.fConst4))) as i32;
		self.iConst6 = (F32::min(8192.0, F32::max(0.0, 0.025 * self.fConst0))) as i32;
		self.iConst7 = (F32::min(1024.0, F32::max(0.0, self.fConst4 + -1.0))) as i32;
		self.fConst8 = F32::floor(0.256891 * self.fConst0 + 0.5);
		self.fConst9 = 6.9077554 * (self.fConst8 / self.fConst0);
		self.fConst10 = F32::floor(0.027333 * self.fConst0 + 0.5);
		self.iConst11 = (F32::min(16384.0, F32::max(0.0, self.fConst8 - self.fConst10))) as i32;
		self.iConst12 = (F32::min(2048.0, F32::max(0.0, self.fConst10 + -1.0))) as i32;
		self.fConst13 = F32::floor(0.192303 * self.fConst0 + 0.5);
		self.fConst14 = 6.9077554 * (self.fConst13 / self.fConst0);
		self.fConst15 = F32::floor(0.029291 * self.fConst0 + 0.5);
		self.iConst16 = (F32::min(8192.0, F32::max(0.0, self.fConst13 - self.fConst15))) as i32;
		self.iConst17 = (F32::min(2048.0, F32::max(0.0, self.fConst15 + -1.0))) as i32;
		self.fConst18 = F32::floor(0.210389 * self.fConst0 + 0.5);
		self.fConst19 = 6.9077554 * (self.fConst18 / self.fConst0);
		self.fConst20 = F32::floor(0.024421 * self.fConst0 + 0.5);
		self.iConst21 = (F32::min(16384.0, F32::max(0.0, self.fConst18 - self.fConst20))) as i32;
		self.iConst22 = (F32::min(2048.0, F32::max(0.0, self.fConst20 + -1.0))) as i32;
		self.fConst23 = F32::floor(0.125 * self.fConst0 + 0.5);
		self.fConst24 = 6.9077554 * (self.fConst23 / self.fConst0);
		self.fConst25 = F32::floor(0.013458 * self.fConst0 + 0.5);
		self.iConst26 = (F32::min(8192.0, F32::max(0.0, self.fConst23 - self.fConst25))) as i32;
		self.iConst27 = (F32::min(1024.0, F32::max(0.0, self.fConst25 + -1.0))) as i32;
		self.fConst28 = F32::floor(0.127837 * self.fConst0 + 0.5);
		self.fConst29 = 6.9077554 * (self.fConst28 / self.fConst0);
		self.fConst30 = F32::floor(0.031604 * self.fConst0 + 0.5);
		self.iConst31 = (F32::min(8192.0, F32::max(0.0, self.fConst28 - self.fConst30))) as i32;
		self.iConst32 = (F32::min(2048.0, F32::max(0.0, self.fConst30 + -1.0))) as i32;
		self.fConst33 = F32::floor(0.174713 * self.fConst0 + 0.5);
		self.fConst34 = 6.9077554 * (self.fConst33 / self.fConst0);
		self.fConst35 = F32::floor(0.022904 * self.fConst0 + 0.5);
		self.iConst36 = (F32::min(8192.0, F32::max(0.0, self.fConst33 - self.fConst35))) as i32;
		self.iConst37 = (F32::min(2048.0, F32::max(0.0, self.fConst35 + -1.0))) as i32;
		self.fConst38 = F32::floor(0.153129 * self.fConst0 + 0.5);
		self.fConst39 = 6.9077554 * (self.fConst38 / self.fConst0);
		self.fConst40 = F32::floor(0.020346 * self.fConst0 + 0.5);
		self.iConst41 = (F32::min(8192.0, F32::max(0.0, self.fConst38 - self.fConst40))) as i32;
		self.iConst42 = (F32::min(1024.0, F32::max(0.0, self.fConst40 + -1.0))) as i32;
	}
	pub fn instance_init(&mut self, sample_rate: i32) {
		self.instance_constants(sample_rate);
		self.instance_reset_params();
		self.instance_clear();
	}
	pub fn init(&mut self, sample_rate: i32) {
		Hall::class_init(sample_rate);
		self.instance_init(sample_rate);
	}
	
	
	
	pub fn get_param(&self, param: ParamIndex) -> Option<FaustFloat> {
		match param.0 {
			0 => Some(self.fHslider0),
			_ => None,
		}
	}
	
	pub fn set_param(&mut self, param: ParamIndex, value: FaustFloat) {
		match param.0 {
			0 => { self.fHslider0 = value }
			_ => {}
		}
	}
	
	pub fn compute(
		&mut self,
		count: usize,
		inputs: &[impl AsRef<[FaustFloat]>],
		outputs: &mut[impl AsMut<[FaustFloat]>],
	) {
		
		let [inputs0, inputs1, .. ] = inputs.as_ref() else { panic!("wrong number of input buffers"); };
		let inputs0 = inputs0.as_ref()[..count].iter();
		let inputs1 = inputs1.as_ref()[..count].iter();
		let [outputs0, outputs1, .. ] = outputs.as_mut() else { panic!("wrong number of output buffers"); };
		let outputs0 = outputs0.as_mut()[..count].iter_mut();
		let outputs1 = outputs1.as_mut()[..count].iter_mut();
		let mut fSlow0: F32 = self.fHslider0;
		let mut fSlow1: F32 = F32::exp(-(self.fConst2 / fSlow0));
		let mut fSlow2: F32 = Hall_faustpower2_f(fSlow1);
		let mut fSlow3: F32 = 1.0 - self.fConst3 * fSlow2;
		let mut fSlow4: F32 = 1.0 - fSlow2;
		let mut fSlow5: F32 = F32::sqrt(F32::max(0.0, Hall_faustpower2_f(fSlow3) / Hall_faustpower2_f(fSlow4) + -1.0));
		let mut fSlow6: F32 = fSlow3 / fSlow4;
		let mut fSlow7: F32 = fSlow1 * (fSlow5 + (1.0 - fSlow6));
		let mut fSlow8: F32 = fSlow6 - fSlow5;
		let mut fSlow9: F32 = F32::exp(-(self.fConst9 / fSlow0));
		let mut fSlow10: F32 = Hall_faustpower2_f(fSlow9);
		let mut fSlow11: F32 = 1.0 - self.fConst3 * fSlow10;
		let mut fSlow12: F32 = 1.0 - fSlow10;
		let mut fSlow13: F32 = F32::sqrt(F32::max(0.0, Hall_faustpower2_f(fSlow11) / Hall_faustpower2_f(fSlow12) + -1.0));
		let mut fSlow14: F32 = fSlow11 / fSlow12;
		let mut fSlow15: F32 = fSlow9 * (fSlow13 + (1.0 - fSlow14));
		let mut fSlow16: F32 = fSlow14 - fSlow13;
		let mut fSlow17: F32 = F32::exp(-(self.fConst14 / fSlow0));
		let mut fSlow18: F32 = Hall_faustpower2_f(fSlow17);
		let mut fSlow19: F32 = 1.0 - self.fConst3 * fSlow18;
		let mut fSlow20: F32 = 1.0 - fSlow18;
		let mut fSlow21: F32 = F32::sqrt(F32::max(0.0, Hall_faustpower2_f(fSlow19) / Hall_faustpower2_f(fSlow20) + -1.0));
		let mut fSlow22: F32 = fSlow19 / fSlow20;
		let mut fSlow23: F32 = fSlow17 * (fSlow21 + (1.0 - fSlow22));
		let mut fSlow24: F32 = fSlow22 - fSlow21;
		let mut fSlow25: F32 = F32::exp(-(self.fConst19 / fSlow0));
		let mut fSlow26: F32 = Hall_faustpower2_f(fSlow25);
		let mut fSlow27: F32 = 1.0 - self.fConst3 * fSlow26;
		let mut fSlow28: F32 = 1.0 - fSlow26;
		let mut fSlow29: F32 = F32::sqrt(F32::max(0.0, Hall_faustpower2_f(fSlow27) / Hall_faustpower2_f(fSlow28) + -1.0));
		let mut fSlow30: F32 = fSlow27 / fSlow28;
		let mut fSlow31: F32 = fSlow25 * (fSlow29 + (1.0 - fSlow30));
		let mut fSlow32: F32 = fSlow30 - fSlow29;
		let mut fSlow33: F32 = F32::exp(-(self.fConst24 / fSlow0));
		let mut fSlow34: F32 = Hall_faustpower2_f(fSlow33);
		let mut fSlow35: F32 = 1.0 - self.fConst3 * fSlow34;
		let mut fSlow36: F32 = 1.0 - fSlow34;
		let mut fSlow37: F32 = F32::sqrt(F32::max(0.0, Hall_faustpower2_f(fSlow35) / Hall_faustpower2_f(fSlow36) + -1.0));
		let mut fSlow38: F32 = fSlow35 / fSlow36;
		let mut fSlow39: F32 = fSlow33 * (fSlow37 + (1.0 - fSlow38));
		let mut fSlow40: F32 = fSlow38 - fSlow37;
		let mut fSlow41: F32 = F32::exp(-(self.fConst29 / fSlow0));
		let mut fSlow42: F32 = Hall_faustpower2_f(fSlow41);
		let mut fSlow43: F32 = 1.0 - self.fConst3 * fSlow42;
		let mut fSlow44: F32 = 1.0 - fSlow42;
		let mut fSlow45: F32 = F32::sqrt(F32::max(0.0, Hall_faustpower2_f(fSlow43) / Hall_faustpower2_f(fSlow44) + -1.0));
		let mut fSlow46: F32 = fSlow43 / fSlow44;
		let mut fSlow47: F32 = fSlow41 * (fSlow45 + (1.0 - fSlow46));
		let mut fSlow48: F32 = fSlow46 - fSlow45;
		let mut fSlow49: F32 = F32::exp(-(self.fConst34 / fSlow0));
		let mut fSlow50: F32 = Hall_faustpower2_f(fSlow49);
		let mut fSlow51: F32 = 1.0 - self.fConst3 * fSlow50;
		let mut fSlow52: F32 = 1.0 - fSlow50;
		let mut fSlow53: F32 = F32::sqrt(F32::max(0.0, Hall_faustpower2_f(fSlow51) / Hall_faustpower2_f(fSlow52) + -1.0));
		let mut fSlow54: F32 = fSlow51 / fSlow52;
		let mut fSlow55: F32 = fSlow49 * (fSlow53 + (1.0 - fSlow54));
		let mut fSlow56: F32 = fSlow54 - fSlow53;
		let mut fSlow57: F32 = F32::exp(-(self.fConst39 / fSlow0));
		let mut fSlow58: F32 = Hall_faustpower2_f(fSlow57);
		let mut fSlow59: F32 = 1.0 - self.fConst3 * fSlow58;
		let mut fSlow60: F32 = 1.0 - fSlow58;
		let mut fSlow61: F32 = F32::sqrt(F32::max(0.0, Hall_faustpower2_f(fSlow59) / Hall_faustpower2_f(fSlow60) + -1.0));
		let mut fSlow62: F32 = fSlow59 / fSlow60;
		let mut fSlow63: F32 = fSlow57 * (fSlow61 + (1.0 - fSlow62));
		let mut fSlow64: F32 = fSlow62 - fSlow61;
		let zipped_iterators = inputs0.zip(inputs1).zip(outputs0).zip(outputs1);
		for (((input0, input1), output0), output1) in zipped_iterators {
			self.fRec10[0] = fSlow7 * self.fRec7[1] + fSlow8 * self.fRec10[1];
			self.fVec0[(self.IOTA0 & 32767) as usize] = 0.35355338 * self.fRec10[0] + 1e-20;
			let mut fTemp0: F32 = 0.6 * self.fRec8[1] + self.fVec0[((i32::wrapping_sub(self.IOTA0, self.iConst5)) & 32767) as usize];
			self.fVec1[(self.IOTA0 & 8191) as usize] = *input1;
			let mut fTemp1: F32 = 0.3 * self.fVec1[((i32::wrapping_sub(self.IOTA0, self.iConst6)) & 8191) as usize];
			self.fVec2[(self.IOTA0 & 2047) as usize] = fTemp0 - fTemp1;
			self.fRec8[0] = self.fVec2[((i32::wrapping_sub(self.IOTA0, self.iConst7)) & 2047) as usize];
			let mut fRec9: F32 = 0.6 * (fTemp1 - fTemp0);
			self.fRec13[0] = fSlow15 * self.fRec3[1] + fSlow16 * self.fRec13[1];
			self.fVec3[(self.IOTA0 & 32767) as usize] = 0.35355338 * self.fRec13[0] + 1e-20;
			let mut fTemp2: F32 = 0.6 * self.fRec11[1] + self.fVec3[((i32::wrapping_sub(self.IOTA0, self.iConst11)) & 32767) as usize];
			self.fVec4[(self.IOTA0 & 4095) as usize] = fTemp2 - fTemp1;
			self.fRec11[0] = self.fVec4[((i32::wrapping_sub(self.IOTA0, self.iConst12)) & 4095) as usize];
			let mut fRec12: F32 = 0.6 * (fTemp1 - fTemp2);
			self.fRec16[0] = fSlow23 * self.fRec5[1] + fSlow24 * self.fRec16[1];
			self.fVec5[(self.IOTA0 & 16383) as usize] = 0.35355338 * self.fRec16[0] + 1e-20;
			let mut fTemp3: F32 = self.fVec5[((i32::wrapping_sub(self.IOTA0, self.iConst16)) & 16383) as usize] + fTemp1 + 0.6 * self.fRec14[1];
			self.fVec6[(self.IOTA0 & 4095) as usize] = fTemp3;
			self.fRec14[0] = self.fVec6[((i32::wrapping_sub(self.IOTA0, self.iConst17)) & 4095) as usize];
			let mut fRec15: F32 = -(0.6 * fTemp3);
			self.fRec19[0] = fSlow31 * self.fRec1[1] + fSlow32 * self.fRec19[1];
			self.fVec7[(self.IOTA0 & 32767) as usize] = 0.35355338 * self.fRec19[0] + 1e-20;
			let mut fTemp4: F32 = fTemp1 + 0.6 * self.fRec17[1] + self.fVec7[((i32::wrapping_sub(self.IOTA0, self.iConst21)) & 32767) as usize];
			self.fVec8[(self.IOTA0 & 4095) as usize] = fTemp4;
			self.fRec17[0] = self.fVec8[((i32::wrapping_sub(self.IOTA0, self.iConst22)) & 4095) as usize];
			let mut fRec18: F32 = -(0.6 * fTemp4);
			self.fRec22[0] = fSlow39 * self.fRec6[1] + fSlow40 * self.fRec22[1];
			self.fVec9[(self.IOTA0 & 16383) as usize] = 0.35355338 * self.fRec22[0] + 1e-20;
			self.fVec10[(self.IOTA0 & 8191) as usize] = *input0;
			let mut fTemp5: F32 = 0.3 * self.fVec10[((i32::wrapping_sub(self.IOTA0, self.iConst6)) & 8191) as usize];
			let mut fTemp6: F32 = self.fVec9[((i32::wrapping_sub(self.IOTA0, self.iConst26)) & 16383) as usize] - (fTemp5 + 0.6 * self.fRec20[1]);
			self.fVec11[(self.IOTA0 & 2047) as usize] = fTemp6;
			self.fRec20[0] = self.fVec11[((i32::wrapping_sub(self.IOTA0, self.iConst27)) & 2047) as usize];
			let mut fRec21: F32 = 0.6 * fTemp6;
			self.fRec25[0] = fSlow47 * self.fRec2[1] + fSlow48 * self.fRec25[1];
			self.fVec12[(self.IOTA0 & 16383) as usize] = 0.35355338 * self.fRec25[0] + 1e-20;
			let mut fTemp7: F32 = self.fVec12[((i32::wrapping_sub(self.IOTA0, self.iConst31)) & 16383) as usize] - (fTemp5 + 0.6 * self.fRec23[1]);
			self.fVec13[(self.IOTA0 & 4095) as usize] = fTemp7;
			self.fRec23[0] = self.fVec13[((i32::wrapping_sub(self.IOTA0, self.iConst32)) & 4095) as usize];
			let mut fRec24: F32 = 0.6 * fTemp7;
			self.fRec28[0] = fSlow55 * self.fRec4[1] + fSlow56 * self.fRec28[1];
			self.fVec14[(self.IOTA0 & 16383) as usize] = 0.35355338 * self.fRec28[0] + 1e-20;
			let mut fTemp8: F32 = fTemp5 + self.fVec14[((i32::wrapping_sub(self.IOTA0, self.iConst36)) & 16383) as usize] - 0.6 * self.fRec26[1];
			self.fVec15[(self.IOTA0 & 4095) as usize] = fTemp8;
			self.fRec26[0] = self.fVec15[((i32::wrapping_sub(self.IOTA0, self.iConst37)) & 4095) as usize];
			let mut fRec27: F32 = 0.6 * fTemp8;
			self.fRec31[0] = fSlow63 * self.fRec0[1] + fSlow64 * self.fRec31[1];
			self.fVec16[(self.IOTA0 & 16383) as usize] = 0.35355338 * self.fRec31[0] + 1e-20;
			let mut fTemp9: F32 = self.fVec16[((i32::wrapping_sub(self.IOTA0, self.iConst41)) & 16383) as usize] + fTemp5 - 0.6 * self.fRec29[1];
			self.fVec17[(self.IOTA0 & 2047) as usize] = fTemp9;
			self.fRec29[0] = self.fVec17[((i32::wrapping_sub(self.IOTA0, self.iConst42)) & 2047) as usize];
			let mut fRec30: F32 = 0.6 * fTemp9;
			let mut fTemp10: F32 = fRec30 + fRec27;
			let mut fTemp11: F32 = fRec21 + fRec24 + fTemp10;
			self.fRec0[0] = self.fRec8[1] + self.fRec11[1] + self.fRec14[1] + self.fRec17[1] + self.fRec20[1] + self.fRec23[1] + self.fRec26[1] + self.fRec29[1] + fRec9 + fRec12 + fRec15 + fRec18 + fTemp11;
			self.fRec1[0] = self.fRec20[1] + self.fRec23[1] + self.fRec26[1] + self.fRec29[1] + fTemp11 - (self.fRec8[1] + self.fRec11[1] + self.fRec14[1] + self.fRec17[1] + fRec9 + fRec12 + fRec18 + fRec15);
			let mut fTemp12: F32 = fRec24 + fRec21;
			self.fRec2[0] = self.fRec14[1] + self.fRec17[1] + self.fRec26[1] + self.fRec29[1] + fRec15 + fRec18 + fTemp10 - (self.fRec8[1] + self.fRec11[1] + self.fRec20[1] + self.fRec23[1] + fRec9 + fRec12 + fTemp12);
			self.fRec3[0] = self.fRec8[1] + self.fRec11[1] + self.fRec26[1] + self.fRec29[1] + fRec9 + fRec12 + fTemp10 - (self.fRec14[1] + self.fRec17[1] + self.fRec20[1] + self.fRec23[1] + fRec15 + fRec18 + fTemp12);
			let mut fTemp13: F32 = fRec30 + fRec24;
			let mut fTemp14: F32 = fRec27 + fRec21;
			self.fRec4[0] = self.fRec11[1] + self.fRec17[1] + self.fRec23[1] + self.fRec29[1] + fRec12 + fRec18 + fTemp13 - (self.fRec8[1] + self.fRec14[1] + self.fRec20[1] + self.fRec26[1] + fRec9 + fRec15 + fTemp14);
			self.fRec5[0] = self.fRec8[1] + self.fRec14[1] + self.fRec23[1] + self.fRec29[1] + fRec9 + fRec15 + fTemp13 - (self.fRec11[1] + self.fRec17[1] + self.fRec20[1] + self.fRec26[1] + fRec12 + fRec18 + fTemp14);
			let mut fTemp15: F32 = fRec30 + fRec21;
			let mut fTemp16: F32 = fRec27 + fRec24;
			self.fRec6[0] = self.fRec8[1] + self.fRec17[1] + self.fRec20[1] + self.fRec29[1] + fRec9 + fRec18 + fTemp15 - (self.fRec11[1] + self.fRec14[1] + self.fRec23[1] + self.fRec26[1] + fRec12 + fRec15 + fTemp16);
			self.fRec7[0] = self.fRec11[1] + self.fRec14[1] + self.fRec20[1] + self.fRec29[1] + fRec12 + fRec15 + fTemp15 - (self.fRec8[1] + self.fRec17[1] + self.fRec23[1] + self.fRec26[1] + fRec9 + fRec18 + fTemp16);
			*output0 = 0.37 * (self.fRec1[0] + self.fRec2[0]);
			*output1 = 0.37 * (self.fRec1[0] - self.fRec2[0]);
			self.fRec10[1] = self.fRec10[0];
			self.IOTA0 = i32::wrapping_add(self.IOTA0, 1);
			self.fRec8[1] = self.fRec8[0];
			self.fRec13[1] = self.fRec13[0];
			self.fRec11[1] = self.fRec11[0];
			self.fRec16[1] = self.fRec16[0];
			self.fRec14[1] = self.fRec14[0];
			self.fRec19[1] = self.fRec19[0];
			self.fRec17[1] = self.fRec17[0];
			self.fRec22[1] = self.fRec22[0];
			self.fRec20[1] = self.fRec20[0];
			self.fRec25[1] = self.fRec25[0];
			self.fRec23[1] = self.fRec23[0];
			self.fRec28[1] = self.fRec28[0];
			self.fRec26[1] = self.fRec26[0];
			self.fRec31[1] = self.fRec31[0];
			self.fRec29[1] = self.fRec29[0];
			self.fRec0[1] = self.fRec0[0];
			self.fRec1[1] = self.fRec1[0];
			self.fRec2[1] = self.fRec2[0];
			self.fRec3[1] = self.fRec3[0];
			self.fRec4[1] = self.fRec4[0];
			self.fRec5[1] = self.fRec5[0];
			self.fRec6[1] = self.fRec6[0];
			self.fRec7[1] = self.fRec7[0];
		}
		
	}

}


/* ------------------------------------------------------------
name: "tape"
Code generated with Faust 2.79.3 (https://faust.grame.fr)
Compilation options: -lang rust -ct 1 -cn Tape -es 1 -mcd 16 -mdd 1024 -mdy 33 -single -ftz 0
------------------------------------------------------------ */

pub type FaustFloat = F32;
fn Tape_faustpower2_f(value: F32) -> F32 {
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

pub const FAUST_INPUTS: usize = 1;
pub const FAUST_OUTPUTS: usize = 1;
pub const FAUST_ACTIVES: usize = 1;
pub const FAUST_PASSIVES: usize = 0;

#[cfg_attr(feature = "default-boxed", derive(default_boxed::DefaultBoxed))]
#[repr(C)]
pub struct Tape {
	fSampleRate: i32,
	fConst0: F32,
	fConst1: F32,
	fConst2: F32,
	fConst3: F32,
	fConst4: F32,
	fConst5: F32,
	fHslider0: F32,
	fConst6: F32,
	fRec2: [F32;2],
	fVec0: [F32;3],
	fRec1: [F32;2],
	fVec1: [F32;2],
	fConst7: F32,
	fRec0: [F32;2],
}

impl Tape {
		
	pub fn new() -> Tape { 
		Tape {
			fSampleRate: 0,
			fConst0: 0.0,
			fConst1: 0.0,
			fConst2: 0.0,
			fConst3: 0.0,
			fConst4: 0.0,
			fConst5: 0.0,
			fHslider0: 0.0,
			fConst6: 0.0,
			fRec2: [0.0;2],
			fVec0: [0.0;3],
			fRec1: [0.0;2],
			fVec1: [0.0;2],
			fConst7: 0.0,
			fRec0: [0.0;2],
		}
	}

	pub fn get_sample_rate(&self) -> i32 { self.fSampleRate as i32}
	
	pub fn class_init(sample_rate: i32) {
	}
	pub fn instance_reset_params(&mut self) {
		self.fHslider0 = 0.5;
	}
	pub fn instance_clear(&mut self) {
		for l0 in 0..2 {
			self.fRec2[l0 as usize] = 0.0;
		}
		for l1 in 0..3 {
			self.fVec0[l1 as usize] = 0.0;
		}
		for l2 in 0..2 {
			self.fRec1[l2 as usize] = 0.0;
		}
		for l3 in 0..2 {
			self.fVec1[l3 as usize] = 0.0;
		}
		for l4 in 0..2 {
			self.fRec0[l4 as usize] = 0.0;
		}
	}
	pub fn instance_constants(&mut self, sample_rate: i32) {
		self.fSampleRate = sample_rate;
		self.fConst0 = F32::min(1.92e+05, F32::max(1.0, (self.fSampleRate) as F32));
		self.fConst1 = F32::tan(37.699112 / self.fConst0);
		self.fConst2 = 1.0 / self.fConst1;
		self.fConst3 = 1.0 / (self.fConst2 + 1.0);
		self.fConst4 = 2.2291021 / self.fConst1;
		self.fConst5 = 44.1 / self.fConst0;
		self.fConst6 = 1.0 - self.fConst5;
		self.fConst7 = 1.0 - self.fConst2;
	}
	pub fn instance_init(&mut self, sample_rate: i32) {
		self.instance_constants(sample_rate);
		self.instance_reset_params();
		self.instance_clear();
	}
	pub fn init(&mut self, sample_rate: i32) {
		Tape::class_init(sample_rate);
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
		
		let [inputs0, .. ] = inputs.as_ref() else { panic!("wrong number of input buffers"); };
		let inputs0 = inputs0.as_ref()[..count].iter();
		let [outputs0, .. ] = outputs.as_mut() else { panic!("wrong number of output buffers"); };
		let outputs0 = outputs0.as_mut()[..count].iter_mut();
		let mut fSlow0: F32 = self.fConst5 * self.fHslider0;
		let zipped_iterators = inputs0.zip(outputs0);
		for (input0, output0) in zipped_iterators {
			self.fRec2[0] = fSlow0 + self.fConst6 * self.fRec2[1];
			let mut fTemp0: F32 = 1.1 * self.fRec2[0] + 0.25;
			let mut fTemp1: F32 = *input0 * fTemp0;
			self.fVec0[0] = fTemp1;
			let mut fTemp2: F32 = self.fVec0[1] - self.fVec0[2];
			let mut fTemp3: F32 = 0.140625 * fTemp2;
			let mut fTemp4: F32 = fTemp1 - self.fVec0[1];
			let mut fTemp5: F32 = fTemp3 + 0.109375 * fTemp4;
			let mut fTemp6: F32 = 0.84375 * self.fVec0[1];
			let mut fTemp7: F32 = 0.15625 * fTemp1;
			let mut fTemp8: F32 = 0.046875 * fTemp4;
			let mut fTemp9: F32 = F32::tanh(0.5277778 * (fTemp3 + fTemp6 + fTemp7 + 0.015 * self.fRec1[1] - fTemp8));
			let mut fTemp10: F32 = 1.0 - Tape_faustpower2_f(fTemp9);
			let mut fTemp11: F32 = fTemp9 - self.fRec1[1];
			let mut fTemp12: F32 = 3.0 * F32::abs(fTemp11) + 1.0;
			let mut fTemp13: F32 = F32::max(-1.0, F32::min(1.0, self.fRec1[1] + fTemp5 * (0.4486111 * fTemp10 + fTemp11 / (fTemp12 * ((if (fTemp5 >= 0.0) as i32 != 0 {1.0} else {-1.0}) + (0.001 - 0.015 * (fTemp11 / fTemp12))))) / (1.0 - 0.0067291665 * fTemp10)));
			let mut fTemp14: F32 = 0.125 * (fTemp2 - fTemp4);
			let mut fTemp15: F32 = 0.5 * (fTemp1 + self.fVec0[1]);
			let mut fTemp16: F32 = fTemp14 + fTemp8 + fTemp15 - (fTemp3 + fTemp6 + fTemp7);
			let mut fTemp17: F32 = F32::tanh(0.5277778 * (fTemp14 + fTemp15 + 0.015 * fTemp13));
			let mut fTemp18: F32 = 1.0 - Tape_faustpower2_f(fTemp17);
			let mut fTemp19: F32 = fTemp17 - fTemp13;
			let mut fTemp20: F32 = 3.0 * F32::abs(fTemp19) + 1.0;
			let mut fTemp21: F32 = F32::max(-1.0, F32::min(1.0, fTemp13 + fTemp16 * (0.4486111 * fTemp18 + fTemp19 / (fTemp20 * ((if (fTemp16 >= 0.0) as i32 != 0 {1.0} else {-1.0}) + (0.001 - 0.015 * (fTemp19 / fTemp20))))) / (1.0 - 0.0067291665 * fTemp18)));
			let mut fTemp22: F32 = 0.046875 * fTemp2;
			let mut fTemp23: F32 = fTemp22 + 0.15625 * self.fVec0[1] + 0.84375 * fTemp1;
			let mut fTemp24: F32 = 0.140625 * fTemp4;
			let mut fTemp25: F32 = fTemp23 - (fTemp14 + fTemp15 + fTemp24);
			let mut fTemp26: F32 = F32::tanh(0.5277778 * (fTemp23 + 0.015 * fTemp21 - fTemp24));
			let mut fTemp27: F32 = 1.0 - Tape_faustpower2_f(fTemp26);
			let mut fTemp28: F32 = fTemp26 - fTemp21;
			let mut fTemp29: F32 = 3.0 * F32::abs(fTemp28) + 1.0;
			let mut fTemp30: F32 = F32::max(-1.0, F32::min(1.0, fTemp21 + fTemp25 * (0.4486111 * fTemp27 + fTemp28 / (fTemp29 * ((if (fTemp25 >= 0.0) as i32 != 0 {1.0} else {-1.0}) + (0.001 - 0.015 * (fTemp28 / fTemp29))))) / (1.0 - 0.0067291665 * fTemp27)));
			let mut fTemp31: F32 = 0.296875 * fTemp4 - fTemp22;
			let mut fTemp32: F32 = F32::tanh(0.5277778 * (fTemp1 + 0.015 * fTemp30));
			let mut fTemp33: F32 = 1.0 - Tape_faustpower2_f(fTemp32);
			let mut fTemp34: F32 = fTemp32 - fTemp30;
			let mut fTemp35: F32 = 3.0 * F32::abs(fTemp34) + 1.0;
			self.fRec1[0] = F32::max(-1.0, F32::min(1.0, fTemp30 + fTemp31 * (0.4486111 * fTemp33 + fTemp34 / (fTemp35 * ((if (fTemp31 >= 0.0) as i32 != 0 {1.0} else {-1.0}) + (0.001 - 0.015 * (fTemp34 / fTemp35))))) / (1.0 - 0.0067291665 * fTemp33)));
			let mut fTemp36: F32 = self.fRec1[0] / fTemp0;
			self.fVec1[0] = fTemp36;
			self.fRec0[0] = self.fConst3 * (self.fConst4 * (fTemp36 - self.fVec1[1]) - self.fConst7 * self.fRec0[1]);
			*output0 = self.fRec0[0];
			self.fRec2[1] = self.fRec2[0];
			self.fVec0[2] = self.fVec0[1];
			self.fVec0[1] = self.fVec0[0];
			self.fRec1[1] = self.fRec1[0];
			self.fVec1[1] = self.fVec1[0];
			self.fRec0[1] = self.fRec0[0];
		}
		
	}

}


/* ------------------------------------------------------------
name: "plate"
Code generated with Faust 2.79.3 (https://faust.grame.fr)
Compilation options: -lang rust -ct 1 -cn Plate -es 1 -mcd 16 -mdd 1024 -mdy 33 -single -ftz 0
------------------------------------------------------------ */

pub type FaustFloat = F32;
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
pub struct Plate {
	IOTA0: i32,
	fVec0: [F32;256],
	fRec10: [F32;3],
	fVec1: [F32;256],
	fRec8: [F32;2],
	fVec2: [F32;128],
	fRec6: [F32;2],
	fVec3: [F32;512],
	fRec4: [F32;2],
	fVec4: [F32;512],
	fRec2: [F32;2],
	fHslider0: F32,
	fVec5: [F32;1024],
	fRec14: [F32;2],
	fVec6: [F32;8192],
	fRec13: [F32;2],
	fVec7: [F32;4096],
	fRec11: [F32;2],
	fVec8: [F32;4096],
	fRec0: [F32;2],
	fVec9: [F32;1024],
	fRec19: [F32;2],
	fVec10: [F32;8192],
	fRec18: [F32;2],
	fVec11: [F32;2048],
	fRec16: [F32;2],
	fVec12: [F32;2048],
	fRec1: [F32;2],
	fSampleRate: i32,
}

impl Plate {
		
	pub fn new() -> Plate { 
		Plate {
			IOTA0: 0,
			fVec0: [0.0;256],
			fRec10: [0.0;3],
			fVec1: [0.0;256],
			fRec8: [0.0;2],
			fVec2: [0.0;128],
			fRec6: [0.0;2],
			fVec3: [0.0;512],
			fRec4: [0.0;2],
			fVec4: [0.0;512],
			fRec2: [0.0;2],
			fHslider0: 0.0,
			fVec5: [0.0;1024],
			fRec14: [0.0;2],
			fVec6: [0.0;8192],
			fRec13: [0.0;2],
			fVec7: [0.0;4096],
			fRec11: [0.0;2],
			fVec8: [0.0;4096],
			fRec0: [0.0;2],
			fVec9: [0.0;1024],
			fRec19: [0.0;2],
			fVec10: [0.0;8192],
			fRec18: [0.0;2],
			fVec11: [0.0;2048],
			fRec16: [0.0;2],
			fVec12: [0.0;2048],
			fRec1: [0.0;2],
			fSampleRate: 0,
		}
	}

	pub fn get_sample_rate(&self) -> i32 { self.fSampleRate as i32}
	
	pub fn class_init(sample_rate: i32) {
	}
	pub fn instance_reset_params(&mut self) {
		self.fHslider0 = 0.7;
	}
	pub fn instance_clear(&mut self) {
		self.IOTA0 = 0;
		for l0 in 0..256 {
			self.fVec0[l0 as usize] = 0.0;
		}
		for l1 in 0..3 {
			self.fRec10[l1 as usize] = 0.0;
		}
		for l2 in 0..256 {
			self.fVec1[l2 as usize] = 0.0;
		}
		for l3 in 0..2 {
			self.fRec8[l3 as usize] = 0.0;
		}
		for l4 in 0..128 {
			self.fVec2[l4 as usize] = 0.0;
		}
		for l5 in 0..2 {
			self.fRec6[l5 as usize] = 0.0;
		}
		for l6 in 0..512 {
			self.fVec3[l6 as usize] = 0.0;
		}
		for l7 in 0..2 {
			self.fRec4[l7 as usize] = 0.0;
		}
		for l8 in 0..512 {
			self.fVec4[l8 as usize] = 0.0;
		}
		for l9 in 0..2 {
			self.fRec2[l9 as usize] = 0.0;
		}
		for l10 in 0..1024 {
			self.fVec5[l10 as usize] = 0.0;
		}
		for l11 in 0..2 {
			self.fRec14[l11 as usize] = 0.0;
		}
		for l12 in 0..8192 {
			self.fVec6[l12 as usize] = 0.0;
		}
		for l13 in 0..2 {
			self.fRec13[l13 as usize] = 0.0;
		}
		for l14 in 0..4096 {
			self.fVec7[l14 as usize] = 0.0;
		}
		for l15 in 0..2 {
			self.fRec11[l15 as usize] = 0.0;
		}
		for l16 in 0..4096 {
			self.fVec8[l16 as usize] = 0.0;
		}
		for l17 in 0..2 {
			self.fRec0[l17 as usize] = 0.0;
		}
		for l18 in 0..1024 {
			self.fVec9[l18 as usize] = 0.0;
		}
		for l19 in 0..2 {
			self.fRec19[l19 as usize] = 0.0;
		}
		for l20 in 0..8192 {
			self.fVec10[l20 as usize] = 0.0;
		}
		for l21 in 0..2 {
			self.fRec18[l21 as usize] = 0.0;
		}
		for l22 in 0..2048 {
			self.fVec11[l22 as usize] = 0.0;
		}
		for l23 in 0..2 {
			self.fRec16[l23 as usize] = 0.0;
		}
		for l24 in 0..2048 {
			self.fVec12[l24 as usize] = 0.0;
		}
		for l25 in 0..2 {
			self.fRec1[l25 as usize] = 0.0;
		}
	}
	pub fn instance_constants(&mut self, sample_rate: i32) {
		self.fSampleRate = sample_rate;
	}
	pub fn instance_init(&mut self, sample_rate: i32) {
		self.instance_constants(sample_rate);
		self.instance_reset_params();
		self.instance_clear();
	}
	pub fn init(&mut self, sample_rate: i32) {
		Plate::class_init(sample_rate);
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
		let zipped_iterators = inputs0.zip(inputs1).zip(outputs0).zip(outputs1);
		for (((input0, input1), output0), output1) in zipped_iterators {
			self.fVec0[(self.IOTA0 & 255) as usize] = *input0 + *input1;
			self.fRec10[0] = 0.25 * self.fRec10[2] + 0.375 * self.fVec0[((i32::wrapping_sub(self.IOTA0, 200)) & 255) as usize];
			let mut fTemp0: F32 = self.fRec10[0] - 0.75 * self.fRec8[1];
			self.fVec1[(self.IOTA0 & 255) as usize] = fTemp0;
			self.fRec8[0] = self.fVec1[((i32::wrapping_sub(self.IOTA0, 142)) & 255) as usize];
			let mut fRec9: F32 = 0.75 * fTemp0;
			let mut fTemp1: F32 = fRec9 + self.fRec8[1] - 0.75 * self.fRec6[1];
			self.fVec2[(self.IOTA0 & 127) as usize] = fTemp1;
			self.fRec6[0] = self.fVec2[((i32::wrapping_sub(self.IOTA0, 107)) & 127) as usize];
			let mut fRec7: F32 = 0.75 * fTemp1;
			let mut fTemp2: F32 = fRec7 + self.fRec6[1] - 0.625 * self.fRec4[1];
			self.fVec3[(self.IOTA0 & 511) as usize] = fTemp2;
			self.fRec4[0] = self.fVec3[((i32::wrapping_sub(self.IOTA0, 379)) & 511) as usize];
			let mut fRec5: F32 = 0.625 * fTemp2;
			let mut fTemp3: F32 = fRec5 + self.fRec4[1] - 0.625 * self.fRec2[1];
			self.fVec4[(self.IOTA0 & 511) as usize] = fTemp3;
			self.fRec2[0] = self.fVec4[((i32::wrapping_sub(self.IOTA0, 277)) & 511) as usize];
			let mut fRec3: F32 = 0.625 * fTemp3;
			let mut fTemp4: F32 = 0.7 * self.fRec14[1] + self.fRec1[1];
			self.fVec5[(self.IOTA0 & 1023) as usize] = fTemp4;
			self.fRec14[0] = self.fVec5[((i32::wrapping_sub(self.IOTA0, 908)) & 1023) as usize];
			let mut fRec15: F32 = -(0.7 * fTemp4);
			self.fVec6[(self.IOTA0 & 8191) as usize] = fRec15 + self.fRec14[1];
			self.fRec13[0] = 0.25 * self.fRec13[1] + 0.75 * self.fVec6[((i32::wrapping_sub(self.IOTA0, 4217)) & 8191) as usize];
			let mut fTemp5: F32 = fSlow0 * self.fRec13[0] - 0.5 * self.fRec11[1];
			self.fVec7[(self.IOTA0 & 4095) as usize] = fTemp5;
			self.fRec11[0] = self.fVec7[((i32::wrapping_sub(self.IOTA0, 2656)) & 4095) as usize];
			let mut fRec12: F32 = 0.5 * fTemp5;
			self.fVec8[(self.IOTA0 & 4095) as usize] = fRec12 + self.fRec11[1];
			self.fRec0[0] = self.fRec2[1] + fRec3 + fSlow0 * self.fVec8[((i32::wrapping_sub(self.IOTA0, 2656)) & 4095) as usize];
			let mut fTemp6: F32 = 0.7 * self.fRec19[1] + self.fRec0[1];
			self.fVec9[(self.IOTA0 & 1023) as usize] = fTemp6;
			self.fRec19[0] = self.fVec9[((i32::wrapping_sub(self.IOTA0, 672)) & 1023) as usize];
			let mut fRec20: F32 = -(0.7 * fTemp6);
			self.fVec10[(self.IOTA0 & 8191) as usize] = fRec20 + self.fRec19[1];
			self.fRec18[0] = 0.25 * self.fRec18[1] + 0.75 * self.fVec10[((i32::wrapping_sub(self.IOTA0, 4453)) & 8191) as usize];
			let mut fTemp7: F32 = fSlow0 * self.fRec18[0] - 0.5 * self.fRec16[1];
			self.fVec11[(self.IOTA0 & 2047) as usize] = fTemp7;
			self.fRec16[0] = self.fVec11[((i32::wrapping_sub(self.IOTA0, 1800)) & 2047) as usize];
			let mut fRec17: F32 = 0.5 * fTemp7;
			self.fVec12[(self.IOTA0 & 2047) as usize] = fRec17 + self.fRec16[1];
			self.fRec1[0] = fRec3 + self.fRec2[1] + fSlow0 * self.fVec12[((i32::wrapping_sub(self.IOTA0, 1800)) & 2047) as usize];
			*output0 = self.fRec0[0];
			*output1 = self.fRec1[0];
			self.IOTA0 = i32::wrapping_add(self.IOTA0, 1);
			self.fRec10[2] = self.fRec10[1];
			self.fRec10[1] = self.fRec10[0];
			self.fRec8[1] = self.fRec8[0];
			self.fRec6[1] = self.fRec6[0];
			self.fRec4[1] = self.fRec4[0];
			self.fRec2[1] = self.fRec2[0];
			self.fRec14[1] = self.fRec14[0];
			self.fRec13[1] = self.fRec13[0];
			self.fRec11[1] = self.fRec11[0];
			self.fRec0[1] = self.fRec0[0];
			self.fRec19[1] = self.fRec19[0];
			self.fRec18[1] = self.fRec18[0];
			self.fRec16[1] = self.fRec16[0];
			self.fRec1[1] = self.fRec1[0];
		}
		
	}

}


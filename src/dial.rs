//! A value written by the controls and read by the audio thread, always whole:
//! three copies, so that neither side ever waits for the other.
use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicU8, Ordering::AcqRel};
use std::sync::Mutex;

const FRESH: u8 = 4;

pub struct Dial<T: Copy> {
    slots: [UnsafeCell<T>; 3],
    /// Slot that nobody is using, plus `FRESH` when it holds a new value.
    spare: AtomicU8,
    writing: Mutex<u8>,
    reading: UnsafeCell<u8>,
}
// SAFETY: a slot belongs to one side at a time, and `spare` passes it on.
unsafe impl<T: Copy + Send> Sync for Dial<T> {}

impl<T: Copy> Dial<T> {
    pub fn new(v: T) -> Self {
        Self {
            slots: std::array::from_fn(|_| UnsafeCell::new(v)),
            spare: AtomicU8::new(0),
            writing: Mutex::new(1),
            reading: UnsafeCell::new(2),
        }
    }
    pub fn set(&self, v: T) {
        let mut mine = self.writing.lock().unwrap_or_else(|e| e.into_inner());
        // SAFETY: the writer's slot, guarded by the lock.
        unsafe { *self.slots[*mine as usize].get() = v };
        *mine = self.spare.swap(*mine | FRESH, AcqRel) & 3;
    }
    /// The latest value, if it has changed since the last call.
    ///
    /// # Safety
    /// Only one thread may read.
    pub unsafe fn take(&self) -> Option<T> {
        if self.spare.load(std::sync::atomic::Ordering::Relaxed) & FRESH == 0 {
            return None;
        }
        let mine = &mut *self.reading.get();
        *mine = self.spare.swap(*mine, AcqRel) & 3;
        Some(*self.slots[*mine as usize].get())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn values_arrive_whole_and_the_last_one_wins() {
        let d = std::sync::Arc::new(Dial::new([0u64; 64]));
        let w = d.clone();
        let t = std::thread::spawn(move || (1..=200_000).for_each(|i| w.set([i; 64])));
        let mut last = 0;
        while last < 200_000 {
            // SAFETY: this is the only reader.
            if let Some(v) = unsafe { d.take() } {
                assert!(v.iter().all(|x| *x == v[0]) && v[0] > last);
                last = v[0];
            }
        }
        t.join().unwrap();
    }
}

use std::{
    ffi::c_void,
    ptr::NonNull,
    sync::atomic::{AtomicU32, Ordering},
};

use crate::{Obs, Source};

/// Measures how loud a source is, after its volume control (AUD-01).
#[derive(Debug)]
pub struct Meter {
    raw: NonNull<obs_sys::obs_volmeter_t>,
    /// The loudest peak since the last read, as `f32` bits.
    peak: Box<AtomicU32>,
    _core: Obs,
}

const SILENCE: f32 = f32::NEG_INFINITY;

impl Meter {
    pub fn new(core: &Obs, source: &Source) -> Option<Self> {
        let peak = Box::new(AtomicU32::new(SILENCE.to_bits()));
        // SAFETY: the core is running and the source is alive. `drop` removes
        // the callback before `peak` is freed.
        unsafe {
            let raw = NonNull::new(obs_sys::obs_volmeter_create(
                obs_sys::obs_fader_type::OBS_FADER_LOG,
            ))?;
            obs_sys::obs_volmeter_add_callback(
                raw.as_ptr(),
                Some(measured),
                (&raw const *peak).cast_mut().cast(),
            );
            obs_sys::obs_volmeter_attach_source(raw.as_ptr(), source.as_ptr());
            Some(Self {
                raw,
                peak,
                _core: core.clone(),
            })
        }
    }

    /// The loudest peak in dB since the last call; 0 is the limit.
    pub fn take_peak(&self) -> f32 {
        f32::from_bits(self.peak.swap(SILENCE.to_bits(), Ordering::Relaxed))
    }
}

impl Drop for Meter {
    fn drop(&mut self) {
        // SAFETY: the meter is alive, and this waits for a running callback.
        unsafe { obs_sys::obs_volmeter_destroy(self.raw.as_ptr()) }
    }
}

/// Runs on the audio thread.
extern "C" fn measured(
    peak: *mut c_void,
    _magnitude: *const f32,
    peaks: *const f32,
    _input_peaks: *const f32,
) {
    // SAFETY: `new` passes the atomic, and `libobs` passes one value per channel.
    let (peak, peaks) = unsafe {
        (
            &*peak.cast::<AtomicU32>(),
            std::slice::from_raw_parts(peaks, obs_sys::MAX_AUDIO_CHANNELS as usize),
        )
    };
    let loudest = peaks.iter().copied().fold(SILENCE, f32::max);
    // Only this thread raises the value, so a lost race loses one reading.
    if loudest > f32::from_bits(peak.load(Ordering::Relaxed)) {
        peak.store(loudest.to_bits(), Ordering::Relaxed);
    }
}

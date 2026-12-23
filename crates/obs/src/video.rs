use std::{
    ffi::{CStr, c_char, c_void},
    fmt, ptr,
};

use crate::{Obs, from_c};

const GRAPHICS_MODULE: &CStr = if cfg!(target_os = "windows") {
    c"libobs-d3d11"
} else if cfg!(target_os = "macos") {
    // Without an ending, `libobs` would add `.so`.
    c"libobs-opengl.dylib"
} else {
    c"libobs-opengl.so.30"
};

/// Size and frame rate of a canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoSettings {
    /// The size that scenes are laid out on.
    pub width: u32,
    pub height: u32,
    /// The size that is recorded and streamed. The width is rounded down to a
    /// multiple of four.
    pub output_width: u32,
    pub output_height: u32,
    pub fps: u32,
    /// Scales faster, with a slightly softer picture.
    pub fast_scaling: bool,
    /// The number of a [`Gpu`]. Only counts when video starts.
    pub gpu: u32,
}

/// A graphics card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gpu {
    pub number: u32,
    pub name: String,
}

impl VideoSettings {
    pub(crate) fn info(self) -> obs_sys::obs_video_info {
        obs_sys::obs_video_info {
            graphics_module: GRAPHICS_MODULE.as_ptr(),
            fps_num: self.fps,
            fps_den: 1,
            base_width: self.width,
            base_height: self.height,
            output_width: self.output_width,
            output_height: self.output_height,
            output_format: obs_sys::video_format::VIDEO_FORMAT_NV12,
            adapter: self.gpu,
            gpu_conversion: true,
            colorspace: obs_sys::video_colorspace::VIDEO_CS_709,
            range: obs_sys::video_range_type::VIDEO_RANGE_PARTIAL,
            scale_type: if self.fast_scaling {
                obs_sys::obs_scale_type::OBS_SCALE_BILINEAR
            } else {
                obs_sys::obs_scale_type::OBS_SCALE_BICUBIC
            },
        }
    }
}

impl Obs {
    /// Starts or restarts video on the main canvas. Other canvases stop and
    /// have to be made again.
    pub fn reset_video(&self, settings: VideoSettings) -> Result<(), VideoError> {
        let mut info = settings.info();
        // SAFETY: the core is running and `info` outlives the call.
        match unsafe { obs_sys::obs_reset_video(&mut info) } {
            0 => Ok(()),
            code => Err(VideoError(code)),
        }
    }

    /// The graphics cards that video can use. One with a general name where
    /// `libobs` cannot choose.
    pub fn gpus(&self) -> Vec<Gpu> {
        extern "C" fn add(gpus: *mut c_void, name: *const c_char, number: u32) -> bool {
            // SAFETY: `gpus` is the vector below, which nothing else uses now,
            // and `libobs` passes a valid name.
            unsafe {
                let name = from_c(name);
                (*gpus.cast::<Vec<Gpu>>()).push(Gpu { number, name });
            }
            true
        }
        let mut gpus = Vec::new();
        // SAFETY: the core is running, and leaving matches entering. `add` is
        // only called before `gs_enum_adapters` returns.
        unsafe {
            obs_sys::obs_enter_graphics();
            obs_sys::gs_enum_adapters(Some(add), ptr::from_mut(&mut gpus).cast());
            obs_sys::obs_leave_graphics();
        }
        gpus
    }

    /// Starts or restarts audio at 48 kHz stereo.
    pub fn reset_audio(&self) -> bool {
        let info = obs_sys::obs_audio_info {
            samples_per_sec: 48_000,
            speakers: obs_sys::speaker_layout::SPEAKERS_STEREO,
        };
        // SAFETY: the core is running and `info` outlives the call.
        unsafe { obs_sys::obs_reset_audio(&info) }
    }
}

pub(crate) fn empty_info() -> obs_sys::obs_video_info {
    obs_sys::obs_video_info {
        graphics_module: ptr::null(),
        fps_num: 0,
        fps_den: 0,
        base_width: 0,
        base_height: 0,
        output_width: 0,
        output_height: 0,
        output_format: 0,
        adapter: 0,
        gpu_conversion: false,
        colorspace: 0,
        range: 0,
        scale_type: 0,
    }
}

/// An `OBS_VIDEO_*` error code from `obs-defs.h`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoError(pub i32);

impl fmt::Display for VideoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.0 {
            obs_sys::OBS_VIDEO_NOT_SUPPORTED => "the graphics adapter is not supported",
            obs_sys::OBS_VIDEO_INVALID_PARAM => "a video setting is invalid",
            obs_sys::OBS_VIDEO_CURRENTLY_ACTIVE => "video is in use by an output",
            obs_sys::OBS_VIDEO_MODULE_NOT_FOUND => "the graphics module was not found",
            _ => "video could not start; see the log",
        })
    }
}

impl std::error::Error for VideoError {}

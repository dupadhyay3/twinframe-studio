use std::{ffi::CString, fmt, ptr};

use crate::Obs;

const GRAPHICS_MODULE: &str = if cfg!(target_os = "windows") {
    "libobs-d3d11"
} else if cfg!(target_os = "macos") {
    "libobs-opengl"
} else {
    "libobs-opengl.so.30"
};

/// Size and frame rate of the main canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoSettings {
    pub width: u32,
    pub height: u32,
    pub fps: u32,
}

impl Obs {
    /// Starts or restarts video on the main canvas.
    pub fn reset_video(&self, settings: VideoSettings) -> Result<(), VideoError> {
        let module = CString::new(GRAPHICS_MODULE).expect("constant has no null");
        let mut info = obs_sys::obs_video_info {
            graphics_module: module.as_ptr(),
            fps_num: settings.fps,
            fps_den: 1,
            base_width: settings.width,
            base_height: settings.height,
            output_width: settings.width,
            output_height: settings.height,
            output_format: obs_sys::video_format::VIDEO_FORMAT_NV12,
            adapter: 0,
            gpu_conversion: true,
            colorspace: obs_sys::video_colorspace::VIDEO_CS_709,
            range: obs_sys::video_range_type::VIDEO_RANGE_PARTIAL,
            scale_type: obs_sys::obs_scale_type::OBS_SCALE_BICUBIC,
        };
        // SAFETY: the core is running and `info` and `module` outlive the call.
        match unsafe { obs_sys::obs_reset_video(&mut info) } {
            0 => Ok(()),
            code => Err(VideoError(code)),
        }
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

    pub(crate) fn canvas_size(&self) -> Option<(u32, u32)> {
        canvas_size()
    }
}

pub(crate) fn canvas_size() -> Option<(u32, u32)> {
    let mut info = obs_sys::obs_video_info {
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
    };
    // SAFETY: `info` is valid for writing.
    unsafe { obs_sys::obs_get_video_info(&mut info) }.then_some((info.base_width, info.base_height))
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

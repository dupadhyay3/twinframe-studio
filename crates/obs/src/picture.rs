use std::{
    ffi::c_void,
    ptr::NonNull,
    sync::mpsc::{Receiver, Sender, channel},
    thread::sleep,
    time::Duration,
};

use crate::{Canvas, Source, video::empty_info};

/// A still picture, with 4 bytes for each pixel: red, green, blue and one unused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// A picture that the graphics thread draws after the current frame.
#[derive(Debug)]
pub struct PendingPicture(Receiver<Option<Surface>>);

impl Canvas {
    /// Takes a picture of what viewers see.
    pub fn picture(&self) -> PendingPicture {
        // SAFETY: the canvas is alive, and the job releases this reference.
        queue(Subject::Canvas(unsafe {
            obs_sys::obs_canvas_get_ref(self.as_ptr())
        }))
    }
}

impl Source {
    /// Takes a picture of this source alone, with its filters.
    pub fn picture(&self) -> PendingPicture {
        // SAFETY: the source is alive, and the job releases this reference.
        queue(Subject::Source(unsafe {
            obs_sys::obs_source_get_ref(self.as_ptr())
        }))
    }
}

impl PendingPicture {
    /// Waits for the picture, so call this on a thread of its own. `libobs` must
    /// run until it returns. `None` if there is nothing to see.
    pub fn wait(self) -> Option<Picture> {
        let surface = self.0.recv_timeout(Duration::from_secs(5)).ok()??;
        // Reading at once would make the graphics thread wait for the graphics
        // card.
        sleep(Duration::from_millis(100));
        surface.read()
    }
}

enum Subject {
    Canvas(*mut obs_sys::obs_canvas_t),
    Source(*mut obs_sys::obs_source_t),
}

impl Subject {
    fn size(&self) -> (u32, u32) {
        // SAFETY: the subject holds a reference, and `info` is writable.
        unsafe {
            match *self {
                Self::Canvas(canvas) => {
                    let mut info = empty_info();
                    let has_video = obs_sys::obs_canvas_get_video_info(canvas, &mut info);
                    if has_video {
                        (info.base_width, info.base_height)
                    } else {
                        (0, 0)
                    }
                }
                Self::Source(source) => (
                    obs_sys::obs_source_get_width(source),
                    obs_sys::obs_source_get_height(source),
                ),
            }
        }
    }

    /// # Safety
    ///
    /// The graphics context must be active.
    unsafe fn draw(&self) {
        // SAFETY: the subject holds a reference, and the caller guarantees the
        // context.
        unsafe {
            match *self {
                Self::Canvas(canvas) => obs_sys::obs_render_canvas_texture(canvas),
                Self::Source(source) => {
                    obs_sys::obs_source_inc_showing(source);
                    obs_sys::obs_source_video_render(source);
                    obs_sys::obs_source_dec_showing(source);
                }
            }
        }
    }
}

impl Drop for Subject {
    fn drop(&mut self) {
        // SAFETY: the subject owns this reference.
        unsafe {
            match *self {
                Self::Canvas(canvas) => obs_sys::obs_canvas_release(canvas),
                Self::Source(source) => obs_sys::obs_source_release(source),
            }
        }
    }
}

/// Memory of the graphics card that the processor can read.
#[derive(Debug)]
struct Surface {
    raw: NonNull<obs_sys::gs_stagesurf_t>,
    width: u32,
    height: u32,
}

// SAFETY: any thread can use it while it has the graphics context.
unsafe impl Send for Surface {}

impl Surface {
    fn read(&self) -> Option<Picture> {
        let row = self.width as usize * 4;
        let mut pixels = Vec::with_capacity(row * self.height as usize);
        let mut data = std::ptr::null_mut();
        let mut line = 0;
        // SAFETY: `libobs` runs. While the surface is mapped, `data` has `height`
        // lines of `line` bytes, and each begins with `row` bytes of pixels.
        let is_mapped = unsafe {
            obs_sys::obs_enter_graphics();
            let is_mapped = obs_sys::gs_stagesurface_map(self.raw.as_ptr(), &mut data, &mut line);
            if is_mapped {
                for y in 0..self.height as usize {
                    let start = data.add(y * line as usize);
                    pixels.extend_from_slice(std::slice::from_raw_parts(start, row));
                }
                obs_sys::gs_stagesurface_unmap(self.raw.as_ptr());
            }
            obs_sys::obs_leave_graphics();
            is_mapped
        };
        is_mapped.then_some(Picture {
            width: self.width,
            height: self.height,
            pixels,
        })
    }
}

impl Drop for Surface {
    fn drop(&mut self) {
        // SAFETY: `self` owns the surface, and `libobs` runs.
        unsafe {
            obs_sys::obs_enter_graphics();
            obs_sys::gs_stagesurface_destroy(self.raw.as_ptr());
            obs_sys::obs_leave_graphics();
        }
    }
}

struct Job {
    subject: Subject,
    result: Sender<Option<Surface>>,
}

fn queue(subject: Subject) -> PendingPicture {
    let (result, receiver) = channel();
    let job = Box::new(Job { subject, result });
    // SAFETY: `run` runs once on the graphics thread and frees the box.
    unsafe {
        obs_sys::obs_queue_task(
            obs_sys::obs_task_type::OBS_TASK_GRAPHICS,
            Some(run),
            Box::into_raw(job).cast(),
            false,
        );
    }
    PendingPicture(receiver)
}

/// A panic here aborts instead of unwinding into C, because the function is
/// `extern "C"` (TEC-05).
extern "C" fn run(job: *mut c_void) {
    // SAFETY: `queue` passes a box that nothing else uses.
    let job = unsafe { Box::from_raw(job.cast::<Job>()) };
    // SAFETY: this is the graphics thread, and leaving matches entering.
    let surface = unsafe {
        obs_sys::obs_enter_graphics();
        let surface = draw(&job.subject);
        obs_sys::obs_leave_graphics();
        surface
    };
    // Nobody waits any more if the app is closing.
    let _ = job.result.send(surface);
}

/// # Safety
///
/// The graphics context must be active.
unsafe fn draw(subject: &Subject) -> Option<Surface> {
    use obs_sys::{gs_blend_type, gs_color_format::GS_RGBA, gs_color_space, gs_zstencil_format};

    let (width, height) = subject.size();
    if width == 0 || height == 0 {
        return None;
    }
    // SAFETY: the caller guarantees the context. Every push has its pop, and what
    // is created is destroyed here or belongs to the result.
    unsafe {
        let target = obs_sys::gs_texrender_create(GS_RGBA, gs_zstencil_format::GS_ZS_NONE);
        let begun = obs_sys::gs_texrender_begin_with_color_space(
            target,
            width,
            height,
            gs_color_space::GS_CS_SRGB,
        );
        let mut surface = None;
        if begun {
            let nothing = std::mem::zeroed();
            obs_sys::gs_clear(obs_sys::GS_CLEAR_COLOR, &nothing, 0.0, 0);
            obs_sys::gs_ortho(0.0, width as f32, 0.0, height as f32, -100.0, 100.0);
            obs_sys::gs_blend_state_push();
            obs_sys::gs_blend_function(gs_blend_type::GS_BLEND_ONE, gs_blend_type::GS_BLEND_ZERO);
            subject.draw();
            obs_sys::gs_blend_state_pop();
            obs_sys::gs_texrender_end(target);

            let raw = obs_sys::gs_stagesurface_create(width, height, GS_RGBA);
            surface = NonNull::new(raw).map(|raw| Surface { raw, width, height });
            if surface.is_some() {
                obs_sys::gs_stage_texture(raw, obs_sys::gs_texrender_get_texture(target));
            }
        }
        obs_sys::gs_texrender_destroy(target);
        surface
    }
}

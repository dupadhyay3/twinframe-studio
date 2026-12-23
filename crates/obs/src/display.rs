use std::{ffi::c_void, ptr::NonNull};

use crate::{Canvas, video::empty_info};

/// A native window that `libobs` can draw in.
#[derive(Debug, Clone, Copy)]
pub struct NativeWindow {
    /// `HWND` on Windows, `NSView *` on macOS, X11 window ID on Linux.
    pub handle: *mut c_void,
    /// X11 `Display *` on Linux; unused elsewhere.
    pub display: *mut c_void,
}

/// Draws a canvas in a native window, scaled to fit (UI-12).
#[derive(Debug)]
pub struct Display {
    raw: NonNull<obs_sys::obs_display_t>,
    canvas: Canvas,
}

impl Display {
    /// Starts drawing. The size is in physical pixels.
    ///
    /// # Safety
    ///
    /// `window` must be valid and outlive the returned value.
    pub unsafe fn new(
        canvas: &Canvas,
        window: NativeWindow,
        width: u32,
        height: u32,
    ) -> Option<Self> {
        let init = obs_sys::gs_init_data {
            window: gs_window(window),
            cx: width,
            cy: height,
            num_backbuffers: 0,
            format: obs_sys::gs_color_format::GS_BGRA,
            zsformat: obs_sys::gs_zstencil_format::GS_ZS_NONE,
            adapter: 0,
        };
        // SAFETY: the core is running and the caller guarantees the window.
        let raw = NonNull::new(unsafe { obs_sys::obs_display_create(&init, 0xFF18_1818) })?;
        // SAFETY: `raw` is alive, and the display keeps the canvas that `draw` uses.
        unsafe {
            obs_sys::obs_display_add_draw_callback(
                raw.as_ptr(),
                Some(draw),
                canvas.as_ptr().cast(),
            );
        }
        Some(Self {
            raw,
            canvas: canvas.clone(),
        })
    }

    /// Follows a window size change, in physical pixels.
    pub fn resize(&self, width: u32, height: u32) {
        // SAFETY: the display is alive.
        unsafe { obs_sys::obs_display_resize(self.raw.as_ptr(), width, height) }
    }
}

impl Drop for Display {
    fn drop(&mut self) {
        // SAFETY: this matches the calls in `new`.
        unsafe {
            obs_sys::obs_display_remove_draw_callback(
                self.raw.as_ptr(),
                Some(draw),
                self.canvas.as_ptr().cast(),
            );
            obs_sys::obs_display_destroy(self.raw.as_ptr());
        }
    }
}

fn gs_window(window: NativeWindow) -> obs_sys::gs_window {
    #[cfg(target_os = "windows")]
    return obs_sys::gs_window {
        hwnd: window.handle,
    };
    #[cfg(target_os = "macos")]
    return obs_sys::gs_window {
        view: window.handle.cast(),
    };
    #[cfg(target_os = "linux")]
    return obs_sys::gs_window {
        id: window.handle as usize as u32,
        display: window.display,
    };
}

/// Runs on the graphics thread. A panic here aborts instead of unwinding into
/// C, because the function is `extern "C"` (TEC-05).
extern "C" fn draw(canvas: *mut c_void, width: u32, height: u32) {
    let canvas: *mut obs_sys::obs_canvas_t = canvas.cast();
    let mut info = empty_info();
    // SAFETY: the display holds a reference to the canvas; `info` is writable.
    if !unsafe { obs_sys::obs_canvas_get_video_info(canvas, &mut info) } {
        return;
    }
    let size = (info.base_width, info.base_height);
    let view = fit(size, (width, height));
    // SAFETY: `libobs` calls this with its graphics context active.
    unsafe {
        obs_sys::gs_viewport_push();
        obs_sys::gs_projection_push();
        obs_sys::gs_ortho(0.0, size.0 as f32, 0.0, size.1 as f32, -100.0, 100.0);
        obs_sys::gs_set_viewport(view.x, view.y, view.width, view.height);
        obs_sys::obs_render_canvas_texture(canvas);
        obs_sys::gs_projection_pop();
        obs_sys::gs_viewport_pop();
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Viewport {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
}

/// Centres `canvas` in `window` at the largest size that keeps its shape.
fn fit(canvas: (u32, u32), window: (u32, u32)) -> Viewport {
    let (canvas_w, canvas_h) = (u64::from(canvas.0.max(1)), u64::from(canvas.1.max(1)));
    let (window_w, window_h) = (u64::from(window.0), u64::from(window.1));
    let (width, height) = if window_w * canvas_h > window_h * canvas_w {
        (window_h * canvas_w / canvas_h, window_h)
    } else {
        (window_w, window_w * canvas_h / canvas_w)
    };
    Viewport {
        x: ((window_w - width) / 2) as i32,
        y: ((window_h - height) / 2) as i32,
        width: width as i32,
        height: height as i32,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_keeps_the_canvas_shape() {
        let view = |x, y, width, height| Viewport {
            x,
            y,
            width,
            height,
        };
        assert_eq!(fit((1920, 1080), (960, 540)), view(0, 0, 960, 540));
        assert_eq!(fit((1920, 1080), (1000, 540)), view(20, 0, 960, 540));
        assert_eq!(fit((1080, 1920), (960, 640)), view(300, 0, 360, 640));
        assert_eq!(fit((1920, 1080), (960, 600)), view(0, 30, 960, 540));
        assert_eq!(fit((1920, 1080), (0, 0)), view(0, 0, 0, 0));
    }
}

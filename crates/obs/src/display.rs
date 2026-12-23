use std::{
    ffi::c_void,
    ptr::{self, NonNull},
    sync::{Mutex, MutexGuard, PoisonError},
};

use crate::{Canvas, Scene, video::empty_info};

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
    drawing: Box<Drawing>,
}

/// A frame with corner handles around the selected item.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Outline {
    /// Left, top, width and height in canvas pixels.
    pub rect: [f32; 4],
    /// Degrees clockwise around the middle.
    pub rotation: f32,
    /// Line width in window pixels.
    pub line: f32,
}

/// What [`draw`] needs, shared with the graphics thread.
#[derive(Debug)]
struct Drawing {
    canvas: Canvas,
    /// Drawn instead of the picture of the canvas.
    scene: Mutex<Option<Shown>>,
    outline: Mutex<Option<Outline>>,
}

/// Keeps a scene and its sources running although no canvas shows it.
#[derive(Debug)]
struct Shown(NonNull<obs_sys::obs_source_t>);

// SAFETY: `libobs` counts references and uses sources on any thread.
unsafe impl Send for Shown {}

impl Shown {
    fn new(scene: &Scene) -> Option<Self> {
        // SAFETY: the scene is alive.
        unsafe {
            let raw = NonNull::new(obs_sys::obs_source_get_ref(scene.source()))?;
            obs_sys::obs_source_inc_showing(raw.as_ptr());
            Some(Self(raw))
        }
    }
}

impl Drop for Shown {
    fn drop(&mut self) {
        // SAFETY: this matches the calls in `new`.
        unsafe {
            obs_sys::obs_source_dec_showing(self.0.as_ptr());
            obs_sys::obs_source_release(self.0.as_ptr());
        }
    }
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
        let display = Self {
            raw,
            drawing: Box::new(Drawing {
                canvas: canvas.clone(),
                scene: Mutex::new(None),
                outline: Mutex::new(None),
            }),
        };
        // SAFETY: `raw` is alive, and `drop` removes the callback before the drawing
        // is freed.
        unsafe {
            obs_sys::obs_display_add_draw_callback(raw.as_ptr(), Some(draw), display.drawing());
        }
        Some(display)
    }

    /// Draws a scene that is not on air, or the picture of the canvas again. The
    /// scene must be one of the same canvas.
    pub fn set_scene(&self, scene: Option<&Scene>) {
        let shown = |shown: &Shown| shown.0.as_ptr();
        if lock(&self.drawing.scene).as_ref().map(shown) == scene.map(Scene::source) {
            return;
        }
        // Showing and hiding sources can wait for the graphics thread, which
        // waits for the lock. So neither happens while it is held.
        let new = scene.and_then(Shown::new);
        let old = std::mem::replace(&mut *lock(&self.drawing.scene), new);
        drop(old);
    }

    /// Shows or hides the frame around the selected item.
    pub fn set_outline(&self, outline: Option<Outline>) {
        *lock(&self.drawing.outline) = outline;
    }

    /// Stops drawing while the window is hidden, to save the work.
    pub fn set_enabled(&self, enabled: bool) {
        // SAFETY: the display is alive.
        unsafe { obs_sys::obs_display_set_enabled(self.raw.as_ptr(), enabled) }
    }

    fn drawing(&self) -> *mut c_void {
        (&raw const *self.drawing).cast_mut().cast()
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
                self.drawing(),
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
extern "C" fn draw(drawing: *mut c_void, width: u32, height: u32) {
    // SAFETY: the display keeps the drawing until this callback is removed.
    let drawing = unsafe { &*drawing.cast::<Drawing>() };
    let canvas = drawing.canvas.as_ptr();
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
        match &*lock(&drawing.scene) {
            Some(scene) => {
                solid(0xFF00_0000, || {
                    obs_sys::gs_draw_sprite(ptr::null_mut(), 0, size.0, size.1);
                });
                obs_sys::obs_source_video_render(scene.0.as_ptr());
            }
            None => obs_sys::obs_render_canvas_texture(canvas),
        }
        let outline = *lock(&drawing.outline);
        if let Some(outline) = outline {
            draw_outline(&outline, size.0 as f32 / view.width.max(1) as f32);
        }
        obs_sys::gs_projection_pop();
        obs_sys::gs_viewport_pop();
    }
}

/// `scale` is the size of a window pixel in canvas pixels.
///
/// # Safety
///
/// The graphics context must be active.
unsafe fn draw_outline(outline: &Outline, scale: f32) {
    const COLOUR: u32 = 0xFFFF_8A5C;
    let [x, y, width, height] = outline.rect;
    let line = outline.line * scale;
    let handle = line * 4.0;
    let (right, bottom) = (width / 2.0, height / 2.0);
    let edges = [
        (0.0, -bottom, width, line),
        (0.0, bottom, width, line),
        (-right, 0.0, line, height),
        (right, 0.0, line, height),
        (-right, -bottom, handle, handle),
        (right, -bottom, handle, handle),
        (-right, bottom, handle, handle),
        (right, bottom, handle, handle),
    ];
    // SAFETY: the caller guarantees the context, and every push has its pop.
    unsafe {
        obs_sys::gs_matrix_push();
        obs_sys::gs_matrix_translate3f(x + right, y + bottom, 0.0);
        obs_sys::gs_matrix_rotaa4f(0.0, 0.0, 1.0, outline.rotation.to_radians());
        solid(COLOUR, || {
            for (x, y, width, height) in edges {
                obs_sys::gs_matrix_push();
                obs_sys::gs_matrix_translate3f(x - width / 2.0, y - height / 2.0, 0.0);
                obs_sys::gs_matrix_scale3f(width, height, 1.0);
                obs_sys::gs_draw_sprite(ptr::null_mut(), 0, 1, 1);
                obs_sys::gs_matrix_pop();
            }
        });
        obs_sys::gs_matrix_pop();
    }
}

/// Runs `draw` with one colour, such as `0xFF000000` for black.
///
/// # Safety
///
/// The graphics context must be active.
unsafe fn solid(colour: u32, draw: impl Fn()) {
    // SAFETY: the caller guarantees the context.
    unsafe {
        let effect = obs_sys::obs_get_base_effect(obs_sys::obs_base_effect::OBS_EFFECT_SOLID);
        let parameter = obs_sys::gs_effect_get_param_by_name(effect, c"color".as_ptr());
        obs_sys::gs_effect_set_color(parameter, colour);
        while obs_sys::gs_effect_loop(effect, c"Solid".as_ptr()) {
            draw();
        }
    }
}

fn lock<T>(value: &Mutex<T>) -> MutexGuard<'_, T> {
    value.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Where a canvas is shown in a window, in window pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Viewport {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// Centres `canvas` in `window` at the largest size that keeps its shape.
pub fn fit(canvas: (u32, u32), window: (u32, u32)) -> Viewport {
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

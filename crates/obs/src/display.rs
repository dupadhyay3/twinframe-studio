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
    canvas: Mutex<Canvas>,
    /// Drawn instead of the picture of the canvas.
    scene: Mutex<Option<Shown>>,
    outline: Mutex<Option<Outline>>,
    zoom: Mutex<Zoom>,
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
                canvas: Mutex::new(canvas.clone()),
                scene: Mutex::new(None),
                outline: Mutex::new(None),
                zoom: Mutex::new(Zoom::default()),
            }),
        };
        // SAFETY: `raw` is alive, and `drop` removes the callback before the drawing
        // is freed.
        unsafe {
            obs_sys::obs_display_add_draw_callback(raw.as_ptr(), Some(draw), display.drawing());
        }
        Some(display)
    }

    /// Draws another canvas, and no longer the scene of the old one.
    pub fn set_canvas(&self, canvas: &Canvas) {
        if lock(&self.drawing.canvas).as_ptr() == canvas.as_ptr() {
            return;
        }
        self.set_scene(None);
        let old = std::mem::replace(&mut *lock(&self.drawing.canvas), canvas.clone());
        drop(old);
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

    pub fn set_zoom(&self, zoom: Zoom) {
        *lock(&self.drawing.zoom) = zoom;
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
    // Until the end, so that nobody releases it meanwhile.
    let canvas = lock(&drawing.canvas);
    let canvas = canvas.as_ptr();
    let mut info = empty_info();
    // SAFETY: the display holds a reference to the canvas; `info` is writable.
    if !unsafe { obs_sys::obs_canvas_get_video_info(canvas, &mut info) } {
        return;
    }
    let size = (info.base_width, info.base_height);
    let view = lock(&drawing.zoom).view(size, (width, height));
    // Only the part in the window, because graphics cards limit the size.
    let scale = size.0 as f32 / view.width.max(1) as f32;
    let (left, top) = (view.x.max(0), view.y.max(0));
    let right = (view.x + view.width).min(width as i32);
    let bottom = (view.y + view.height).min(height as i32);
    let on_canvas = |x: i32, y: i32| ((x - view.x) as f32 * scale, (y - view.y) as f32 * scale);
    let (from, to) = (on_canvas(left, top), on_canvas(right, bottom));
    // SAFETY: `libobs` calls this with its graphics context active.
    unsafe {
        obs_sys::gs_viewport_push();
        obs_sys::gs_projection_push();
        obs_sys::gs_ortho(from.0, to.0, from.1, to.1, -100.0, 100.0);
        obs_sys::gs_set_viewport(left, top, right - left, bottom - top);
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
            draw_outline(&outline, scale);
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

/// How close a preview looks at its canvas, and at which part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Zoom {
    /// 1 shows the whole canvas.
    pub factor: f32,
    /// What is in the middle, from 0 to 1 of the width and height.
    middle: (f32, f32),
}

impl Default for Zoom {
    fn default() -> Self {
        Self {
            factor: 1.0,
            middle: (0.5, 0.5),
        }
    }
}

impl Zoom {
    pub const MAX: f32 = 8.0;

    /// Where the whole canvas is. Parts can be outside of the window.
    pub fn view(&self, canvas: (u32, u32), window: (u32, u32)) -> Viewport {
        let all = fit(canvas, window);
        if self.factor <= 1.0 {
            return all;
        }
        let place = |size: i32, window: u32, middle: f32| {
            let size = (size as f32 * self.factor) as i32;
            let room = window as i32 - size;
            let start = (window as f32 / 2.0 - middle * size as f32) as i32;
            // Without an empty edge if there is enough to fill the window.
            let start = if room < 0 {
                start.clamp(room, 0)
            } else {
                room / 2
            };
            (start, size)
        };
        let (x, width) = place(all.width, window.0, self.middle.0);
        let (y, height) = place(all.height, window.1, self.middle.1);
        Viewport {
            x,
            y,
            width,
            height,
        }
    }

    /// Goes closer, or further away if `by` is below 1. What is `at` this place
    /// of the window stays there.
    pub fn zoomed(self, by: f32, at: (f32, f32), canvas: (u32, u32), window: (u32, u32)) -> Self {
        let factor = (self.factor * by).clamp(1.0, Self::MAX);
        if !factor.is_finite() {
            return self;
        }
        let by = factor / self.factor;
        let view = self.view(canvas, window);
        let start = |at: f32, start: i32| at - (at - start as f32) * by;
        let start = (start(at.0, view.x), start(at.1, view.y));
        let size = (view.width as f32 * by, view.height as f32 * by);
        Self { factor, ..self }.moved_to(start, size, canvas, window)
    }

    /// Moves the picture by this many window pixels.
    pub fn moved(self, by: (f32, f32), canvas: (u32, u32), window: (u32, u32)) -> Self {
        let view = self.view(canvas, window);
        let start = (view.x as f32 + by.0, view.y as f32 + by.1);
        self.moved_to(
            start,
            (view.width as f32, view.height as f32),
            canvas,
            window,
        )
    }

    fn moved_to(
        self,
        start: (f32, f32),
        size: (f32, f32),
        canvas: (u32, u32),
        window: (u32, u32),
    ) -> Self {
        let middle = |start: f32, size: f32, window: u32| {
            ((window as f32 / 2.0 - start) / size.max(1.0)).clamp(0.0, 1.0)
        };
        let moved = Self {
            middle: (
                middle(start.0, size.0, window.0),
                middle(start.1, size.1, window.1),
            ),
            ..self
        };
        // The edges may have stopped it.
        let view = moved.view(canvas, window);
        Self {
            middle: (
                middle(view.x as f32, view.width as f32, window.0),
                middle(view.y as f32, view.height as f32, window.1),
            ),
            ..self
        }
    }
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
    fn zoom_keeps_the_place_under_the_mouse() {
        const CANVAS: (u32, u32) = (1920, 1080);
        const WINDOW: (u32, u32) = (960, 540);
        let near = |a: i32, b: i32| assert!((a - b).abs() <= 1, "{a} is not {b}");
        let zoom = Zoom::default().zoomed(2.0, (240.0, 135.0), CANVAS, WINDOW);
        let view = zoom.view(CANVAS, WINDOW);
        assert_eq!((view.width, view.height), (1920, 1080));
        near(view.x, -240);
        near(view.y, -135);
        // It stops at the edges, and comes back at once.
        let edge = zoom.moved((5000.0, 5000.0), CANVAS, WINDOW);
        let view = edge.view(CANVAS, WINDOW);
        assert_eq!((view.x, view.y), (0, 0));
        let back = edge.moved((-10.0, 0.0), CANVAS, WINDOW);
        near(back.view(CANVAS, WINDOW).x, -10);
        // Never further away than the whole canvas.
        let all = zoom.zoomed(0.1, (0.0, 0.0), CANVAS, WINDOW);
        assert_eq!(all.view(CANVAS, WINDOW), fit(CANVAS, WINDOW));
        let close = zoom.zoomed(100.0, (0.0, 0.0), CANVAS, WINDOW);
        assert_eq!(close.factor, Zoom::MAX);
        assert_eq!(zoom.zoomed(f32::NAN, (0.0, 0.0), CANVAS, WINDOW), zoom);
    }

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

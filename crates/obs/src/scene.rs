use std::ptr::NonNull;

use crate::{Obs, Source, c_text};

/// A scene on one canvas. Dropping it removes it from the canvas.
#[derive(Debug)]
pub struct Scene {
    raw: NonNull<obs_sys::obs_scene_t>,
    _core: Obs,
}

impl Scene {
    /// # Safety
    ///
    /// `raw` must carry a reference that nobody else releases.
    pub(crate) unsafe fn from_raw(raw: NonNull<obs_sys::obs_scene_t>, core: Obs) -> Self {
        Self { raw, _core: core }
    }

    /// Adds a source in front of the others.
    pub fn add(&self, source: &Source) -> Option<Item> {
        // SAFETY: the source is alive.
        unsafe { self.add_raw(source.as_ptr()) }
    }

    /// Shows another scene in front of the others. That scene must not show this
    /// one.
    pub fn add_scene(&self, scene: &Self) -> Option<Item> {
        // SAFETY: the other scene is alive.
        unsafe { self.add_raw(scene.source()) }
    }

    /// # Safety
    ///
    /// `source` must be alive.
    unsafe fn add_raw(&self, source: *mut obs_sys::obs_source_t) -> Option<Item> {
        // SAFETY: the scene is alive, and so is the source. The scene owns the
        // item, so `Item` takes its own reference.
        unsafe {
            let raw = NonNull::new(obs_sys::obs_scene_add(self.raw.as_ptr(), source))?;
            obs_sys::obs_sceneitem_addref(raw.as_ptr());
            Some(Item { raw })
        }
    }

    pub fn set_name(&self, name: &str) {
        let name = c_text(name);
        // SAFETY: the scene is alive and `libobs` copies the name.
        unsafe { obs_sys::obs_source_set_name(self.source(), name.as_ptr()) }
    }

    /// The scene as a source, borrowed for as long as the scene lives.
    pub fn source(&self) -> *mut obs_sys::obs_source_t {
        // SAFETY: the scene is alive. This does not add a reference.
        unsafe { obs_sys::obs_scene_get_source(self.raw.as_ptr()) }
    }
}

impl Drop for Scene {
    fn drop(&mut self) {
        // SAFETY: the scene is alive. The canvas holds its own reference, which
        // only `obs_source_remove` gives up; the release matches `from_raw`.
        unsafe {
            obs_sys::obs_source_remove(self.source());
            obs_sys::obs_scene_release(self.raw.as_ptr());
        }
    }
}

/// Where an item is drawn. The picture keeps its shape inside the box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// Left, top, width and height of the box in canvas pixels.
    pub rect: [f32; 4],
    /// Degrees clockwise around the middle of the box.
    pub rotation: f32,
    /// Source pixels to cut from the left, top, right and bottom.
    pub crop: [u32; 4],
    /// Mirrors left and right, and top and bottom, inside the box.
    pub flip: [bool; 2],
}

/// One use of a source in a scene. Dropping it removes it from the scene.
#[derive(Debug)]
pub struct Item {
    raw: NonNull<obs_sys::obs_sceneitem_t>,
}

impl Item {
    pub fn place(&self, placement: &Placement) {
        let [x, y, width, height] = placement.rect;
        let [left, top, right, bottom] = placement.crop.map(|side| side as i32);
        let [x_scale, y_scale] = placement.flip.map(|flip| if flip { -1.0 } else { 1.0 });
        let info = obs_sys::obs_transform_info {
            pos: vec2(x + width / 2.0, y + height / 2.0),
            rot: placement.rotation,
            scale: vec2(x_scale, y_scale),
            alignment: obs_sys::OBS_ALIGN_CENTER,
            bounds_type: obs_sys::obs_bounds_type::OBS_BOUNDS_SCALE_INNER,
            bounds_alignment: obs_sys::OBS_ALIGN_CENTER,
            bounds: vec2(width, height),
            crop_to_bounds: false,
        };
        let crop = obs_sys::obs_sceneitem_crop {
            left,
            top,
            right,
            bottom,
        };
        // SAFETY: the item is alive and `libobs` copies both values.
        unsafe {
            obs_sys::obs_sceneitem_set_info2(self.raw.as_ptr(), &info);
            obs_sys::obs_sceneitem_set_crop(self.raw.as_ptr(), &crop);
        }
    }

    pub fn set_visible(&self, visible: bool) {
        // SAFETY: the item is alive.
        unsafe { obs_sys::obs_sceneitem_set_visible(self.raw.as_ptr(), visible) };
    }

    pub fn is_visible(&self) -> bool {
        // SAFETY: the item is alive.
        unsafe { obs_sys::obs_sceneitem_visible(self.raw.as_ptr()) }
    }

    /// Moves the item in the drawing order, where 0 is at the back.
    pub fn set_position(&self, index: usize) {
        let index = i32::try_from(index).unwrap_or(i32::MAX);
        // SAFETY: the item is alive.
        unsafe { obs_sys::obs_sceneitem_set_order_position(self.raw.as_ptr(), index) }
    }
}

impl Drop for Item {
    fn drop(&mut self) {
        // SAFETY: the item is alive until this reference is released.
        unsafe {
            obs_sys::obs_sceneitem_remove(self.raw.as_ptr());
            obs_sys::obs_sceneitem_release(self.raw.as_ptr());
        }
    }
}

fn vec2(x: f32, y: f32) -> obs_sys::vec2 {
    // SAFETY: a `vec2` is two floats, so all zeros is valid.
    let mut value: obs_sys::vec2 = unsafe { std::mem::zeroed() };
    value.__bindgen_anon_1.__bindgen_anon_1.x = x;
    value.__bindgen_anon_1.__bindgen_anon_1.y = y;
    value
}

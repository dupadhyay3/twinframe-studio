use std::{
    ffi::c_void,
    ptr::{self, NonNull},
};

use crate::{Obs, Source, c_text, from_c};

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

    /// All items from back to front, also those that a plugin added.
    pub fn items(&self) -> Vec<FoundItem> {
        extern "C" fn found(
            _scene: *mut obs_sys::obs_scene_t,
            item: *mut obs_sys::obs_sceneitem_t,
            items: *mut c_void,
        ) -> bool {
            // SAFETY: `items` is the list below, and the item is alive during
            // this call. It gets a reference of its own.
            unsafe {
                obs_sys::obs_sceneitem_addref(item);
                if let Some(raw) = NonNull::new(item) {
                    (*items.cast::<Vec<FoundItem>>()).push(FoundItem { raw });
                }
            }
            true
        }
        let mut items = Vec::new();
        // SAFETY: the scene is alive, and the list outlives the call.
        unsafe {
            obs_sys::obs_scene_enum_items(
                self.raw.as_ptr(),
                Some(found),
                ptr::from_mut(&mut items).cast(),
            );
        }
        items
    }

    /// Deletes the scene. Only this makes its canvas let go.
    pub fn remove(&self) {
        // SAFETY: the scene is alive.
        unsafe { obs_sys::obs_source_remove(self.source()) }
    }

    /// Whether it was deleted.
    pub fn is_removed(&self) -> bool {
        // SAFETY: the scene is alive.
        unsafe { obs_sys::obs_source_removed(self.source()) }
    }

    pub fn name(&self) -> String {
        // SAFETY: the scene is alive and the text is copied.
        unsafe { from_c(obs_sys::obs_source_get_name(self.source())) }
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
        self.remove();
        // SAFETY: the scene is alive, and this matches `from_raw`.
        unsafe { obs_sys::obs_scene_release(self.raw.as_ptr()) }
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

/// The place of an item as `libobs` has it. Plugins can use all of its options.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Transform {
    pub position: (f32, f32),
    pub rotation: f32,
    /// Negative if mirrored.
    pub scale: (f32, f32),
    /// The point of the item at `position`, as in `obs-defs.h`.
    pub align: u32,
    /// The size of the box around the picture, if it has one.
    pub bounds: Option<(f32, f32)>,
    pub crop: [u32; 4],
}

/// One use of a source in a scene. Dropping it removes it from the scene.
#[derive(Debug)]
pub struct Item {
    raw: NonNull<obs_sys::obs_sceneitem_t>,
}

/// An item that may belong to a plugin. Dropping it changes nothing.
#[derive(Debug)]
pub struct FoundItem {
    raw: NonNull<obs_sys::obs_sceneitem_t>,
}

impl FoundItem {
    pub fn is(&self, item: &Item) -> bool {
        self.raw == item.raw
    }

    /// The source that it shows, borrowed for as long as the item lives.
    pub fn source(&self) -> *mut obs_sys::obs_source_t {
        // SAFETY: the item is alive and holds its source.
        unsafe { obs_sys::obs_sceneitem_get_source(self.raw.as_ptr()) }
    }

    /// The source as an input, or `None` for a scene or a group.
    pub fn input(&self, core: &Obs) -> Option<Source> {
        // SAFETY: the item holds its source, and `get_ref` adds a reference.
        unsafe {
            let source = self.source();
            let is_input = obs_sys::obs_source_get_type(source)
                == obs_sys::obs_source_type::OBS_SOURCE_TYPE_INPUT;
            if !is_input {
                return None;
            }
            Source::from_raw(obs_sys::obs_source_get_ref(source), core)
        }
    }

    /// Takes it over: from now on, dropping it removes it from the scene.
    pub fn take(self) -> Item {
        let raw = self.raw;
        // The reference moves along.
        std::mem::forget(self);
        Item { raw }
    }
}

impl Drop for FoundItem {
    fn drop(&mut self) {
        // SAFETY: `self` owns this reference.
        unsafe { obs_sys::obs_sceneitem_release(self.raw.as_ptr()) }
    }
}

impl Item {
    /// Whether nobody removed it from its scene.
    pub fn is_in_scene(&self) -> bool {
        // SAFETY: the item is alive.
        !unsafe { obs_sys::obs_sceneitem_get_scene(self.raw.as_ptr()) }.is_null()
    }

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

    pub fn transform(&self) -> Transform {
        // SAFETY: the item is alive, and both structs are plain numbers, for
        // which all zeros is valid.
        let (info, crop) = unsafe {
            let mut info: obs_sys::obs_transform_info = std::mem::zeroed();
            let mut crop: obs_sys::obs_sceneitem_crop = std::mem::zeroed();
            obs_sys::obs_sceneitem_get_info2(self.raw.as_ptr(), &mut info);
            obs_sys::obs_sceneitem_get_crop(self.raw.as_ptr(), &mut crop);
            (info, crop)
        };
        let has_bounds = info.bounds_type != obs_sys::obs_bounds_type::OBS_BOUNDS_NONE;
        Transform {
            position: xy(&info.pos),
            rotation: info.rot,
            scale: xy(&info.scale),
            align: info.alignment,
            bounds: has_bounds.then(|| xy(&info.bounds)),
            crop: [crop.left, crop.top, crop.right, crop.bottom]
                .map(|side| u32::try_from(side).unwrap_or(0)),
        }
    }

    /// Zero for a source without a picture.
    pub fn source_size(&self) -> (u32, u32) {
        // SAFETY: the item is alive and holds its source.
        unsafe {
            let source = obs_sys::obs_sceneitem_get_source(self.raw.as_ptr());
            (
                obs_sys::obs_source_get_width(source),
                obs_sys::obs_source_get_height(source),
            )
        }
    }

    /// Sets how the item appears, or how it vanishes if `show` is false. Each
    /// item needs its own transitions.
    pub fn set_transition(&self, show: bool, transition: Option<(&Source, u32)>) {
        let (source, duration) =
            transition.map_or((ptr::null_mut(), 0), |(source, ms)| (source.as_ptr(), ms));
        // SAFETY: both are alive, and the item takes its own reference.
        unsafe {
            obs_sys::obs_sceneitem_set_transition(self.raw.as_ptr(), show, source);
            obs_sys::obs_sceneitem_set_transition_duration(self.raw.as_ptr(), show, duration);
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

fn xy(value: &obs_sys::vec2) -> (f32, f32) {
    // SAFETY: both forms of the union are two floats.
    let value = unsafe { value.__bindgen_anon_1.__bindgen_anon_1 };
    (value.x, value.y)
}

fn vec2(x: f32, y: f32) -> obs_sys::vec2 {
    // SAFETY: a `vec2` is two floats, so all zeros is valid.
    let mut value: obs_sys::vec2 = unsafe { std::mem::zeroed() };
    value.__bindgen_anon_1.__bindgen_anon_1.x = x;
    value.__bindgen_anon_1.__bindgen_anon_1.y = y;
    value
}

use std::{
    ffi::{c_char, c_void},
    mem::ManuallyDrop,
    ptr::{self, NonNull},
};

use crate::{Data, Obs, c_text, from_c};

/// A camera, image or other input.
#[derive(Debug)]
pub struct Source {
    raw: NonNull<obs_sys::obs_source_t>,
    core: Obs,
}

/// A type of source, filter or transition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kind {
    pub id: String,
    /// In the interface language.
    pub name: String,
    flags: u32,
}

impl Kind {
    /// Whether it has sound and no picture.
    pub fn is_sound(&self) -> bool {
        self.flags & (obs_sys::OBS_SOURCE_AUDIO | obs_sys::OBS_SOURCE_VIDEO)
            == obs_sys::OBS_SOURCE_AUDIO
    }
}

impl Source {
    /// Creates a source of a `libobs` type such as `image_source`. Returns
    /// `None` if no loaded module has that type.
    pub fn new(core: &Obs, kind: &str, name: &str, settings: &Data) -> Option<Self> {
        if !core.has_source_kind(kind) {
            return None;
        }
        let (kind, name) = (c_text(kind), c_text(name));
        // SAFETY: the core is running and `libobs` copies the strings and settings.
        let raw = unsafe {
            obs_sys::obs_source_create(
                kind.as_ptr(),
                name.as_ptr(),
                settings.as_ptr(),
                ptr::null_mut(),
            )
        };
        Some(Self {
            raw: NonNull::new(raw)?,
            core: core.clone(),
        })
    }

    /// # Safety
    ///
    /// `raw` must be null or carry a reference that nobody else releases.
    pub(crate) unsafe fn from_raw(raw: *mut obs_sys::obs_source_t, core: &Obs) -> Option<Self> {
        Some(Self {
            raw: NonNull::new(raw)?,
            core: core.clone(),
        })
    }

    /// Creates a filter or transition, which plugins do not see in their lists.
    pub fn new_private(core: &Obs, kind: &str, name: &str, settings: &Data) -> Option<Self> {
        if !core.has_source_kind(kind) {
            return None;
        }
        let (kind, name) = (c_text(kind), c_text(name));
        // SAFETY: the core is running and `libobs` copies the strings and settings.
        let raw = unsafe {
            obs_sys::obs_source_create_private(kind.as_ptr(), name.as_ptr(), settings.as_ptr())
        };
        Some(Self {
            raw: NonNull::new(raw)?,
            core: core.clone(),
        })
    }

    /// Adds a filter that is applied after the others.
    pub fn add_filter(&self, filter: &Self) {
        // SAFETY: both are alive, and `libobs` takes its own reference.
        unsafe { obs_sys::obs_source_filter_add(self.as_ptr(), filter.as_ptr()) }
    }

    pub fn remove_filter(&self, filter: &Self) {
        // SAFETY: both are alive.
        unsafe { obs_sys::obs_source_filter_remove(self.as_ptr(), filter.as_ptr()) }
    }

    /// Turns a filter on or off.
    pub fn set_enabled(&self, enabled: bool) {
        // SAFETY: the source is alive.
        unsafe { obs_sys::obs_source_set_enabled(self.as_ptr(), enabled) }
    }

    pub fn is_enabled(&self) -> bool {
        // SAFETY: the source is alive.
        unsafe { obs_sys::obs_source_enabled(self.as_ptr()) }
    }

    /// Plays the sound later, or earlier if negative.
    pub fn set_sync_offset(&self, ms: i32) {
        // SAFETY: the source is alive.
        unsafe { obs_sys::obs_source_set_sync_offset(self.as_ptr(), i64::from(ms) * 1_000_000) }
    }

    /// In milliseconds.
    pub fn sync_offset(&self) -> i32 {
        // SAFETY: the source is alive.
        let nanoseconds = unsafe { obs_sys::obs_source_get_sync_offset(self.as_ptr()) };
        i32::try_from(nanoseconds / 1_000_000).unwrap_or(0)
    }

    /// Also plays the sound on this computer.
    pub fn set_monitored(&self, on: bool) {
        // SAFETY: the source is alive.
        unsafe { obs_sys::obs_source_set_monitoring_enabled(self.as_ptr(), on) }
    }

    /// The audio tracks that get the sound, one bit each.
    pub fn set_tracks(&self, tracks: u8) {
        // SAFETY: the source is alive.
        unsafe { obs_sys::obs_source_set_audio_mixers(self.as_ptr(), tracks.into()) }
    }

    /// Whether `libobs` lets this type of filter work on the source.
    pub fn accepts(&self, filter: &Kind) -> bool {
        // SAFETY: the source is alive.
        let flags = unsafe { obs_sys::obs_source_get_output_flags(self.as_ptr()) };
        accepts(flags, filter.flags)
    }

    /// Changes the given settings and keeps the others.
    pub fn update(&self, settings: &Data) {
        // SAFETY: the source is alive.
        unsafe { obs_sys::obs_source_update(self.as_ptr(), settings.as_ptr()) }
    }

    /// Replaces every setting.
    pub fn reset(&self, settings: &Data) {
        // SAFETY: the source is alive.
        unsafe { obs_sys::obs_source_reset_settings(self.as_ptr(), settings.as_ptr()) }
    }

    /// Lets the source put into its settings what it knows only itself, such as
    /// the screen that the user chose in a window of the desktop.
    pub fn save(&self) {
        // SAFETY: the source is alive.
        unsafe { obs_sys::obs_source_save(self.as_ptr()) }
    }

    pub fn settings(&self) -> Data {
        // SAFETY: the source is alive and the call returns a new reference.
        unsafe { Data::from_raw(obs_sys::obs_source_get_settings(self.as_ptr())) }
    }

    /// All filters in the order in which they are applied, also those that a
    /// plugin added. The caller takes them over: use [`Self::release`] for those
    /// that must stay.
    pub fn filters(&self) -> Vec<Self> {
        extern "C" fn found(
            _source: *mut obs_sys::obs_source_t,
            filter: *mut obs_sys::obs_source_t,
            filters: *mut c_void,
        ) {
            // SAFETY: `filters` is the list below, and the filter is alive during
            // this call. It gets a reference of its own.
            unsafe {
                let filter = obs_sys::obs_source_get_ref(filter);
                (*filters.cast::<Vec<_>>()).push(filter);
            }
        }
        let mut filters: Vec<*mut obs_sys::obs_source_t> = Vec::new();
        // SAFETY: the source is alive, and the list outlives the call.
        unsafe {
            obs_sys::obs_source_enum_filters(
                self.as_ptr(),
                Some(found),
                ptr::from_mut(&mut filters).cast(),
            );
        }
        let filters = filters.into_iter();
        // SAFETY: `found` took these references.
        filters
            .filter_map(|raw| unsafe { Self::from_raw(raw, &self.core) })
            .collect()
    }

    /// Deletes the source: scenes and all other holders let go.
    pub fn remove(&self) {
        // SAFETY: the source is alive.
        unsafe { obs_sys::obs_source_remove(self.as_ptr()) }
    }

    /// Whether it was deleted.
    pub fn is_removed(&self) -> bool {
        // SAFETY: the source is alive.
        unsafe { obs_sys::obs_source_removed(self.as_ptr()) }
    }

    /// The type, such as `image_source`.
    pub fn kind(&self) -> String {
        // SAFETY: the source is alive and the text is copied.
        unsafe { from_c(obs_sys::obs_source_get_id(self.as_ptr())) }
    }

    pub fn name(&self) -> String {
        // SAFETY: the source is alive and the text is copied.
        unsafe { from_c(obs_sys::obs_source_get_name(self.as_ptr())) }
    }

    pub fn is_monitored(&self) -> bool {
        // SAFETY: the source is alive.
        unsafe { obs_sys::obs_source_get_monitoring_enabled(self.as_ptr()) }
    }

    /// The audio tracks that get the sound, one bit each.
    pub fn tracks(&self) -> u8 {
        // SAFETY: the source is alive.
        let tracks = unsafe { obs_sys::obs_source_get_audio_mixers(self.as_ptr()) };
        (tracks & 0x3f) as u8
    }

    pub fn set_name(&self, name: &str) {
        let name = c_text(name);
        // SAFETY: the source is alive and `libobs` copies the name.
        unsafe { obs_sys::obs_source_set_name(self.as_ptr(), name.as_ptr()) }
    }

    /// Sets the linear volume, where 1.0 is unchanged.
    pub fn set_volume(&self, volume: f32) {
        // SAFETY: the source is alive.
        unsafe { obs_sys::obs_source_set_volume(self.as_ptr(), volume) }
    }

    pub fn set_muted(&self, muted: bool) {
        // SAFETY: the source is alive.
        unsafe { obs_sys::obs_source_set_muted(self.as_ptr(), muted) }
    }

    pub fn volume(&self) -> f32 {
        // SAFETY: the source is alive.
        unsafe { obs_sys::obs_source_get_volume(self.as_ptr()) }
    }

    pub fn is_muted(&self) -> bool {
        // SAFETY: the source is alive.
        unsafe { obs_sys::obs_source_muted(self.as_ptr()) }
    }

    pub fn has_audio(&self) -> bool {
        // SAFETY: the source is alive.
        let flags = unsafe { obs_sys::obs_source_get_output_flags(self.as_ptr()) };
        flags & obs_sys::OBS_SOURCE_AUDIO != 0
    }

    /// Whether a file that it shows or plays is gone. Looks on the disk.
    pub fn lacks_file(&self) -> bool {
        // SAFETY: the source is alive. The call returns a new list, which is freed
        // once.
        unsafe {
            let files = obs_sys::obs_source_get_missing_files(self.as_ptr());
            let count = obs_sys::obs_missing_files_count(files);
            obs_sys::obs_missing_files_destroy(files);
            count > 0
        }
    }

    /// Whether the user can click in it, as in a web page.
    pub fn can_interact(&self) -> bool {
        // SAFETY: the source is alive.
        let flags = unsafe { obs_sys::obs_source_get_output_flags(self.as_ptr()) };
        flags & obs_sys::OBS_SOURCE_INTERACTION != 0
    }

    /// The current picture size; zero while there is no picture.
    pub fn size(&self) -> (u32, u32) {
        // SAFETY: the source is alive.
        unsafe {
            (
                obs_sys::obs_source_get_width(self.as_ptr()),
                obs_sys::obs_source_get_height(self.as_ptr()),
            )
        }
    }

    pub(crate) fn core(&self) -> &Obs {
        &self.core
    }

    pub fn as_ptr(&self) -> *mut obs_sys::obs_source_t {
        self.raw.as_ptr()
    }
}

impl Source {
    /// Lets go of the source, but not everyone else who holds it. A canvas keeps
    /// showing it until it gets something else.
    pub fn release(self) {
        let this = ManuallyDrop::new(self);
        // SAFETY: the source is alive, and this matches `new`. Nothing uses
        // `this` again, so `core` is moved out only once.
        unsafe {
            obs_sys::obs_source_release(this.as_ptr());
            drop(ptr::read(&this.core));
        }
    }
}

impl Drop for Source {
    fn drop(&mut self) {
        self.remove();
        // SAFETY: the source is alive, and this matches `new`.
        unsafe { obs_sys::obs_source_release(self.as_ptr()) }
    }
}

impl Obs {
    /// Whether a loaded module provides this source type.
    pub fn has_source_kind(&self, kind: &str) -> bool {
        let kind = c_text(kind);
        // SAFETY: the core is running.
        !unsafe { obs_sys::obs_source_get_display_name(kind.as_ptr()) }.is_null()
    }

    /// The newest version of a source type, such as `color_source_v3` for
    /// `color_source`, or `None` if no loaded module provides it.
    pub fn latest_source_kind(&self, kind: &str) -> Option<String> {
        let kind = c_text(kind);
        // SAFETY: the core is running and the returned text is copied.
        let latest = unsafe { from_c(obs_sys::obs_get_latest_input_type_id(kind.as_ptr())) };
        (!latest.is_empty()).then_some(latest)
    }

    /// The name of a source type in the interface language.
    pub fn source_kind_name(&self, kind: &str) -> String {
        let kind = c_text(kind);
        // SAFETY: the core is running and the returned text is copied.
        unsafe { from_c(obs_sys::obs_source_get_display_name(kind.as_ptr())) }
    }

    /// The source types that loaded modules offer.
    pub fn input_kinds(&self) -> Vec<Kind> {
        // SAFETY: the function only writes a pointer to a constant string.
        self.kinds(|index, id| unsafe { obs_sys::obs_enum_input_types(index, id) })
    }

    /// The filter types that loaded modules offer.
    pub fn filter_kinds(&self) -> Vec<Kind> {
        // SAFETY: the function only writes a pointer to a constant string.
        self.kinds(|index, id| unsafe { obs_sys::obs_enum_filter_types(index, id) })
    }

    /// The transition types that loaded modules offer.
    pub fn transition_kinds(&self) -> Vec<Kind> {
        // SAFETY: the function only writes a pointer to a constant string.
        self.kinds(|index, id| unsafe { obs_sys::obs_enum_transition_types(index, id) })
    }

    fn kinds(&self, list: impl Fn(usize, *mut *const c_char) -> bool) -> Vec<Kind> {
        const HIDDEN: u32 = obs_sys::OBS_SOURCE_CAP_DISABLED
            | obs_sys::OBS_SOURCE_CAP_OBSOLETE
            | obs_sys::OBS_SOURCE_DEPRECATED;
        let mut kinds = Vec::new();
        let mut id = ptr::null();
        while list(kinds.len(), &mut id) {
            // SAFETY: the core is running and `id` was just set. The text is copied.
            let (flags, id) = unsafe { (obs_sys::obs_get_source_output_flags(id), from_c(id)) };
            kinds.push((flags & HIDDEN == 0).then(|| Kind {
                name: self.source_kind_name(&id),
                flags,
                id,
            }));
        }
        kinds.into_iter().flatten().collect()
    }

    /// Plays a source in every scene, on a main canvas channel from 1 to 6.
    /// `None` empties the channel.
    pub fn set_global_audio(&self, channel: u32, source: Option<&Source>) {
        assert!((1..=6).contains(&channel), "channel 0 is for scenes");
        let source = source.map_or(ptr::null_mut(), Source::as_ptr);
        // SAFETY: the core is running; the channel takes its own reference.
        unsafe { obs_sys::obs_set_output_source(channel, source) }
    }
}

/// The same rule as `filter_compatible` in `libobs`.
fn accepts(source: u32, filter: u32) -> bool {
    const ASYNC: u32 = obs_sys::OBS_SOURCE_ASYNC;
    const VIDEO: u32 = obs_sys::OBS_SOURCE_VIDEO;
    const AUDIO: u32 = obs_sys::OBS_SOURCE_AUDIO;
    let mut needs = filter & (ASYNC | VIDEO | AUDIO);
    if needs & (AUDIO | VIDEO) == AUDIO {
        needs &= !ASYNC;
    }
    source & needs == needs
}

#[cfg(test)]
mod tests {
    use super::accepts;
    use obs_sys::{
        OBS_SOURCE_ASYNC as ASYNC, OBS_SOURCE_AUDIO as AUDIO, OBS_SOURCE_VIDEO as VIDEO,
    };

    #[test]
    fn filters_need_a_fitting_source() {
        assert!(accepts(VIDEO, VIDEO));
        assert!(accepts(VIDEO | AUDIO, AUDIO | ASYNC));
        assert!(!accepts(AUDIO, VIDEO));
        assert!(!accepts(VIDEO, VIDEO | ASYNC));
        assert!(accepts(VIDEO | ASYNC, VIDEO | ASYNC));
    }
}

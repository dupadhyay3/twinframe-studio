use std::ptr::{self, NonNull};

use crate::{Data, Obs, Source, c_text, from_c};

/// The settings form of a source, as its plugin describes it.
#[derive(Debug)]
pub struct Properties {
    raw: NonNull<obs_sys::obs_properties_t>,
    _core: Obs,
}

/// One row of a settings form.
#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    /// The name of the setting.
    pub name: String,
    pub label: String,
    pub help: String,
    pub enabled: bool,
    pub kind: FieldKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum FieldKind {
    Bool,
    Int {
        min: i32,
        max: i32,
        step: i32,
        suffix: String,
    },
    Float {
        min: f64,
        max: f64,
        step: f64,
        suffix: String,
    },
    Text(TextKind),
    Path {
        kind: PathKind,
        filter: String,
    },
    List {
        /// Whether the user can also type a value.
        editable: bool,
        options: Vec<(String, ListValue)>,
    },
    Colour {
        alpha: bool,
    },
    Font,
    EditableList {
        files: bool,
    },
    Button,
    Group {
        /// Whether the group is itself a setting that is on or off.
        checkable: bool,
        fields: Vec<Field>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextKind {
    Line,
    Password,
    Multiline,
    /// Only shows the label.
    Info,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathKind {
    Open,
    Save,
    Folder,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ListValue {
    Int(i64),
    Float(f64),
    Text(String),
    Bool(bool),
}

impl Source {
    /// The settings form, for the current settings.
    pub fn properties(&self) -> Option<Properties> {
        // SAFETY: the source is alive and the caller owns the result.
        let raw = unsafe { obs_sys::obs_source_properties(self.as_ptr()) };
        Some(Properties {
            raw: NonNull::new(raw)?,
            _core: self.core().clone(),
        })
    }
}

impl Properties {
    /// The rows that are visible now.
    pub fn fields(&self) -> Vec<Field> {
        // SAFETY: the form is alive.
        unsafe { fields(self.raw.as_ptr()) }
    }

    /// Tells the plugin that a setting changed. Returns whether the form is now
    /// different.
    pub fn changed(&self, name: &str, settings: &Data) -> bool {
        // SAFETY: the form and settings are alive; a missing row is allowed.
        unsafe { obs_sys::obs_property_modified(self.find(name), settings.as_ptr()) }
    }

    /// Presses a button of the form. Returns whether the form is now different.
    pub fn press(&self, name: &str, source: &Source) -> bool {
        // SAFETY: all are alive; a missing row is allowed.
        unsafe { obs_sys::obs_property_button_clicked(self.find(name), source.as_ptr().cast()) }
    }

    fn find(&self, name: &str) -> *mut obs_sys::obs_property_t {
        let name = c_text(name);
        // SAFETY: the form is alive.
        unsafe { obs_sys::obs_properties_get(self.raw.as_ptr(), name.as_ptr()) }
    }
}

impl Drop for Properties {
    fn drop(&mut self) {
        // SAFETY: `self` owns the form.
        unsafe { obs_sys::obs_properties_destroy(self.raw.as_ptr()) }
    }
}

/// # Safety
///
/// `form` must be alive.
unsafe fn fields(form: *mut obs_sys::obs_properties_t) -> Vec<Field> {
    let mut fields = Vec::new();
    // SAFETY: the form is alive, and so are the rows that it lists. Texts are
    // copied.
    unsafe {
        let mut row = obs_sys::obs_properties_first(form);
        while !row.is_null() {
            if obs_sys::obs_property_visible(row)
                && let Some(kind) = kind(row)
            {
                fields.push(Field {
                    name: from_c(obs_sys::obs_property_name(row)),
                    label: from_c(obs_sys::obs_property_description(row)),
                    help: from_c(obs_sys::obs_property_long_description(row)),
                    enabled: obs_sys::obs_property_enabled(row),
                    kind,
                });
            }
            if !obs_sys::obs_property_next(&mut row) {
                row = ptr::null_mut();
            }
        }
    }
    fields
}

/// Returns `None` for rows that the form cannot show, such as frame rates.
///
/// # Safety
///
/// `row` must be alive.
unsafe fn kind(row: *mut obs_sys::obs_property_t) -> Option<FieldKind> {
    use obs_sys::{
        obs_combo_type, obs_editable_list_type, obs_group_type, obs_path_type, obs_property_type,
        obs_text_type,
    };

    // SAFETY: the row is alive, each function fits its type, and texts are copied.
    unsafe {
        Some(match obs_sys::obs_property_get_type(row) {
            obs_property_type::OBS_PROPERTY_BOOL => FieldKind::Bool,
            obs_property_type::OBS_PROPERTY_INT => FieldKind::Int {
                min: obs_sys::obs_property_int_min(row),
                max: obs_sys::obs_property_int_max(row),
                step: obs_sys::obs_property_int_step(row),
                suffix: from_c(obs_sys::obs_property_int_suffix(row)),
            },
            obs_property_type::OBS_PROPERTY_FLOAT => FieldKind::Float {
                min: obs_sys::obs_property_float_min(row),
                max: obs_sys::obs_property_float_max(row),
                step: obs_sys::obs_property_float_step(row),
                suffix: from_c(obs_sys::obs_property_float_suffix(row)),
            },
            obs_property_type::OBS_PROPERTY_TEXT => {
                FieldKind::Text(match obs_sys::obs_property_text_type(row) {
                    obs_text_type::OBS_TEXT_PASSWORD => TextKind::Password,
                    obs_text_type::OBS_TEXT_MULTILINE => TextKind::Multiline,
                    obs_text_type::OBS_TEXT_INFO => TextKind::Info,
                    _ => TextKind::Line,
                })
            }
            obs_property_type::OBS_PROPERTY_PATH => FieldKind::Path {
                kind: match obs_sys::obs_property_path_type(row) {
                    obs_path_type::OBS_PATH_FILE_SAVE => PathKind::Save,
                    obs_path_type::OBS_PATH_DIRECTORY => PathKind::Folder,
                    _ => PathKind::Open,
                },
                filter: from_c(obs_sys::obs_property_path_filter(row)),
            },
            obs_property_type::OBS_PROPERTY_LIST => FieldKind::List {
                editable: obs_sys::obs_property_list_type(row)
                    == obs_combo_type::OBS_COMBO_TYPE_EDITABLE,
                options: options(row),
            },
            obs_property_type::OBS_PROPERTY_COLOR => FieldKind::Colour { alpha: false },
            obs_property_type::OBS_PROPERTY_COLOR_ALPHA => FieldKind::Colour { alpha: true },
            obs_property_type::OBS_PROPERTY_FONT => FieldKind::Font,
            obs_property_type::OBS_PROPERTY_EDITABLE_LIST => FieldKind::EditableList {
                files: obs_sys::obs_property_editable_list_type(row)
                    != obs_editable_list_type::OBS_EDITABLE_LIST_TYPE_STRINGS,
            },
            obs_property_type::OBS_PROPERTY_BUTTON => FieldKind::Button,
            obs_property_type::OBS_PROPERTY_GROUP => FieldKind::Group {
                checkable: obs_sys::obs_property_group_type(row)
                    == obs_group_type::OBS_GROUP_CHECKABLE,
                fields: fields(obs_sys::obs_property_group_content(row)),
            },
            _ => return None,
        })
    }
}

/// # Safety
///
/// `row` must be a list that is alive.
unsafe fn options(row: *mut obs_sys::obs_property_t) -> Vec<(String, ListValue)> {
    use obs_sys::obs_combo_format;

    // SAFETY: the list is alive, indexes are in range, and texts are copied.
    unsafe {
        let format = obs_sys::obs_property_list_format(row);
        (0..obs_sys::obs_property_list_item_count(row))
            .filter(|&index| !obs_sys::obs_property_list_item_disabled(row, index))
            .map(|index| {
                let value = match format {
                    obs_combo_format::OBS_COMBO_FORMAT_INT => {
                        ListValue::Int(obs_sys::obs_property_list_item_int(row, index))
                    }
                    obs_combo_format::OBS_COMBO_FORMAT_FLOAT => {
                        ListValue::Float(obs_sys::obs_property_list_item_float(row, index))
                    }
                    obs_combo_format::OBS_COMBO_FORMAT_BOOL => {
                        ListValue::Bool(obs_sys::obs_property_list_item_bool(row, index))
                    }
                    _ => {
                        ListValue::Text(from_c(obs_sys::obs_property_list_item_string(row, index)))
                    }
                };
                let name = from_c(obs_sys::obs_property_list_item_name(row, index));
                (name, value)
            })
            .collect()
    }
}

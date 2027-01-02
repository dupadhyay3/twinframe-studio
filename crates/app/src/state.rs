//! What the interface shows, as JSON for `ui/Backend.qml`.

use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
    sync::mpsc::{Receiver, channel},
    thread,
    time::{Duration, Instant},
};

use obs::{Field, FieldKind, Gpu, ListValue, PathKind, TextKind};
use serde_json::{Map, Value, json};
use twinframe_core::{
    AppAction, Collection, Layout, Shortcut, SoundAction, Source, SourceId, Transition,
};
use twinframe_engine::{Category, OutputId, OutputState, OutputStatus};

use crate::{
    app::{App, COLLECTIONS, PROFILES, Target, VERSION, form_values, obs_folder},
    benchmark::Benchmark,
    hardware_test::HardwareTest,
    hotkeys::Action,
    keys, plugins,
};

/// What the interface already knows, so that only changes are sent.
#[derive(Default)]
pub struct State {
    sent: BTreeMap<&'static str, Value>,
    /// The destinations with a saved stream key.
    keys: BTreeSet<u64>,
    knows_keys: bool,
    /// A thread that reads them. A locked credential store asks for its password,
    /// and the window must not wait for that.
    reading: Option<Receiver<BTreeSet<u64>>>,
    traffic: BTreeMap<OutputId, Traffic>,
}

struct Traffic {
    /// Moves on during a pause, so that only recorded time counts.
    started: Instant,
    seen: Instant,
    measured: Instant,
    bytes: u64,
    kbps: u64,
}

impl State {
    pub fn forget_keys(&mut self) {
        self.knows_keys = false;
        self.reading = None;
    }

    fn read_keys(&mut self, destinations: Vec<u64>) {
        if self.knows_keys {
            return;
        }
        self.knows_keys = true;
        let (sender, answer) = channel();
        self.reading = Some(answer);
        thread::spawn(move || sender.send(keys::saved(&destinations)));
    }

    /// Whether the thread has read them now.
    pub fn keep_keys(&mut self) -> bool {
        let Some(Ok(keys)) = self.reading.as_ref().map(Receiver::try_recv) else {
            return false;
        };
        self.keys = keys;
        self.reading = None;
        true
    }

    fn changes(&mut self, values: Vec<(&'static str, Value)>) -> Option<String> {
        let mut changes = Map::new();
        for (key, value) in values {
            if self.sent.get(key) != Some(&value) {
                changes.insert(key.into(), value.clone());
                self.sent.insert(key, value);
            }
        }
        (!changes.is_empty()).then(|| Value::Object(changes).to_string())
    }
}

/// How an item appears or vanishes.
fn change(transition: &Transition) -> Value {
    json!({"kind": transition.kind, "durationMs": transition.duration_ms})
}

impl App {
    /// What changed for the interface since the last call.
    pub fn changes(&mut self) -> Option<String> {
        let mut values = self.scene_values();
        values.extend(self.form_state());
        values.extend(self.account_values());
        values.extend(self.settings_values());
        values.push(("outputs", self.outputs()));
        let benchmark = self.benchmark.as_ref().map(Benchmark::state);
        values.push(("benchmark", json!(benchmark)));
        self.state.changes(values)
    }

    /// The numbers that change all the time. Call it once a second.
    pub fn statistics(&mut self) -> Option<String> {
        let (lagged, drawn) = self.core().lagged_frames();
        let (skipped, encoded) = Layout::ALL
            .iter()
            .map(|&layout| self.engine.canvas(layout).skipped_frames())
            .fold((0, 0), |sum, frames| (sum.0 + frames.0, sum.1 + frames.1));
        let cpu = self.cpu.as_mut().map(obs::CpuMeter::percent);
        let statistics = json!({
            "cpu": cpu.map(|cpu| (cpu * 10.0).round() / 10.0),
            "memoryMb": obs::memory_use() / 1_048_576,
            "lagged": lagged,
            "drawn": drawn,
            "skipped": skipped,
            "encoded": encoded,
            "diskFreeGb": self.disk.free.map(|bytes| bytes >> 30),
        });
        let outputs = self.outputs();
        let costs = if self.measures_costs {
            self.costs()
        } else {
            Value::Null
        };
        self.state.changes(vec![
            ("statistics", statistics),
            ("outputs", outputs),
            ("costs", costs),
            (
                "benchmark",
                json!(self.benchmark.as_ref().map(Benchmark::state)),
            ),
        ])
    }

    /// What each source costs, in milliseconds per frame (UX-07).
    fn costs(&self) -> Value {
        let ms = |time: Duration| (time.as_secs_f64() * 100_000.0).round() / 100.0;
        let mut rows: Vec<_> = self
            .model
            .sources()
            .iter()
            .filter(|(_, source)| source.scene.is_none())
            .filter_map(|(id, source)| {
                let live = self.engine.source(*id)?;
                let cost = live.cost()?;
                Some((cost.processor + cost.graphics, source, cost, live.plugin()))
            })
            .collect();
        rows.sort_by_key(|(total, ..)| Reverse(*total));
        let sources: Vec<_> = rows
            .iter()
            .map(|(_, source, cost, plugin)| {
                json!({
                    "name": source.name,
                    "plugin": plugin,
                    "filters": source.filters.len(),
                    "processorMs": ms(cost.processor),
                    "graphicsMs": ms(cost.graphics),
                    "fps": cost.fps.map(f64::round),
                })
            })
            .collect();
        let (used, available) = self.core().frame_time();
        json!({"usedMs": ms(used), "availableMs": ms(available), "sources": sources})
    }

    /// The loudest peak of each source since the last call, in dB.
    pub fn levels(&mut self) -> String {
        let shown = self.levels.show(self.engine.take_levels()).iter();
        let levels: Map<String, Value> = shown
            .map(|(id, level)| (id.0.to_string(), json!(level)))
            .collect();
        Value::Object(levels).to_string()
    }

    /// Null outside Studio Mode.
    fn studio(&self) -> Value {
        self.studio.as_ref().map_or(Value::Null, |studio| {
            let scene = self.model.scene(studio.on_air.id).ok();
            json!({
                "onAir": studio.on_air.id,
                "name": scene.unwrap_or(&studio.on_air).name,
                "viewed": studio.is_viewed,
                "changed": studio.on_air != *self.model.current(),
            })
        })
    }

    fn scene_values(&self) -> Vec<(&'static str, Value)> {
        let model = &self.model;
        let current = model.current();
        let scenes: Vec<_> = model
            .scenes()
            .iter()
            .map(|scene| json!({"id": scene.id, "name": scene.name}))
            .collect();
        let layout = current.group(self.editing);
        // The front is at the top of the list, as in other editors. A group is
        // above its items.
        let mut items = Vec::new();
        let mut last = None;
        for item in layout.items.iter().rev() {
            if item.bundle != last {
                last = item.bundle;
                items.extend(last.and_then(|id| layout.bundle(id)).map(|bundle| {
                    json!({
                        "id": bundle.id,
                        "isGroup": true,
                        "name": bundle.name,
                        "visible": bundle.visible,
                        "locked": bundle.locked,
                        "shown": bundle.visible,
                        "linked": false,
                        "available": true,
                    })
                }));
            }
            let source = &model.sources()[&item.source];
            items.push(json!({
                    "id": item.id,
                    "group": item.bundle,
                    "shown": layout.is_shown(item),
                    "source": item.source,
                    "kind": source.kind,
                    "name": source.name,
                    "visible": item.visible,
                    "locked": item.locked,
                    "linked": current.is_linked(item.source),
                    "lacksFile": self.lacking_files.contains(&item.source),
                    "available": source.scene.is_some() || self.engine.source(item.source).is_some(),
            }));
        }
        let groups: Vec<_> = layout
            .bundles
            .iter()
            .map(|bundle| json!({"id": bundle.id, "name": bundle.name}))
            .collect();
        let selected = self.selected.and_then(|id| {
            if let Ok((_, bundle)) = model.bundle(current.id, id) {
                return Some(json!({
                    "id": id,
                    "isGroup": true,
                    "name": bundle.name,
                    "rect": self.bundle_box(id)?.1,
                    "locked": layout.members(id).any(|item| layout.is_locked(item)),
                    // Only single sources can be in both layouts.
                    "linked": true,
                }));
            }
            let (_, item) = model.item(current.id, id).ok()?;
            Some(json!({
                "id": item.id,
                "source": item.source,
                "name": model.sources()[&item.source].name,
                "rect": item.rect,
                "crop": item.crop,
                "rotation": item.rotation,
                "flip": item.flip,
                "appear": item.appear.as_ref().map(change),
                "vanish": item.vanish.as_ref().map(change),
                "group": item.bundle,
                "locked": layout.is_locked(item),
                "linked": current.is_linked(item.source),
            }))
        });
        let here = &layout.items;
        let existing: Vec<_> = model
            .sources()
            .iter()
            .filter(|(id, source)| {
                source.scene.is_none()
                    && here.iter().all(|item| item.source != **id)
                    && !model.global_audio().contains(id)
            })
            .map(|(id, source)| json!({"source": id, "name": source.name}))
            .collect();
        let showable: Vec<_> = model
            .scenes()
            .iter()
            .filter(|scene| model.can_show(current.id, scene.id))
            .map(|scene| json!({"id": scene.id, "name": scene.name}))
            .collect();
        let places: Vec<_> = model
            .scenes()
            .iter()
            .flat_map(|scene| Layout::ALL.map(|layout| (scene, layout)))
            .flat_map(|(scene, layout)| {
                scene.group(layout).items.iter().map(move |item| {
                    json!({
                        "scene": scene.id,
                        "sceneName": scene.name,
                        "layout": layout,
                        "item": item.id,
                        "source": item.source,
                        "name": model.sources()[&item.source].name,
                    })
                })
            })
            .collect();
        vec![
            ("places", json!(places)),
            ("scenes", json!(scenes)),
            ("showableScenes", json!(showable)),
            ("scene", json!(current.id)),
            ("layout", json!(self.editing)),
            ("items", json!(items)),
            ("groups", json!(groups)),
            ("placeCopied", json!(self.copied.is_some())),
            ("itemCopied", json!(self.copied_item.is_some())),
            ("filtersCopied", json!(self.copied_filters.len())),
            ("selected", json!(selected)),
            ("existing", json!(existing)),
            ("mixer", json!(self.mixer())),
            ("transition", self.transition()),
            ("itemTransitions", json!(self.item_transitions())),
            ("verticalEmpty", json!(current.vertical.items.is_empty())),
            (
                "horizontalEmpty",
                json!(current.horizontal.items.is_empty()),
            ),
            ("canUndo", json!(self.history.can_undo(self.editing))),
            ("canRedo", json!(self.history.can_redo(self.editing))),
            (
                "message",
                json!(self.message.as_ref().map(|message| json!({
                    "id": message.id,
                    "text": message.text,
                    "isError": message.is_error,
                    "suggestion": message.suggestion,
                    "page": message.page(),
                }))),
            ),
        ]
    }

    /// Sounds of every scene first, then those of the current scene.
    fn mixer(&self) -> Vec<Value> {
        let model = &self.model;
        let current = model.current();
        let mut ids: Vec<SourceId> = model.global_audio().to_vec();
        for layout in Layout::ALL {
            for item in &current.group(layout).items {
                if !ids.contains(&item.source) {
                    ids.push(item.source);
                }
            }
        }
        ids.retain(|&id| self.engine.source(id).is_some_and(obs::Source::has_audio));
        ids.iter()
            .enumerate()
            .map(|(index, &id)| {
                let source = &model.sources()[&id];
                let twin = ids[..index].iter().map(|id| &model.sources()[id]).find(|other| {
                    !source.muted && !other.muted && source.is_same_input(other)
                });
                json!({
                    "source": id,
                    "name": source.name,
                    "kind": source.kind,
                    "sameAs": twin.map(|other| &other.name),
                    "volume": source.volume,
                    "muted": source.muted,
                    "talkKey": source.hotkeys.get(&SoundAction::PushToTalk).map(ToString::to_string),
                    "everywhere": model.global_audio().contains(&id),
                })
            })
            .collect()
    }

    fn form_state(&self) -> Vec<(&'static str, Value)> {
        let form = self.form().and_then(|form| {
            let source = form.target.live(&self.engine)?;
            let fields: Vec<_> = form.properties.fields().iter().map(field).collect();
            let form = json!({
                "source": form.target.source(),
                "filter": match form.target {
                    Target::Filter(_, filter) => Some(filter),
                    _ => None,
                },
                "fields": fields,
            });
            Some((form, form_values(source)))
        });
        let (form, values) = form.unwrap_or((Value::Null, json!({})));
        vec![
            ("form", form),
            ("formValues", values),
            ("about", json!(self.about())),
        ]
    }

    /// The source that the form belongs to, with its filters.
    fn about(&self) -> Option<Value> {
        let id = self.form()?.target.source()?;
        let model = self.model.sources().get(&id)?;
        let live = self.engine.source(id)?;
        let has_audio = live.has_audio();
        let filters: Vec<_> = model
            .filters
            .iter()
            .map(|filter| json!({"id": filter.id, "name": filter.name, "enabled": filter.enabled}))
            .collect();
        let choices: Vec<_> = self
            .filter_kinds
            .iter()
            .filter(|kind| live.accepts(kind))
            .map(|kind| json!({"value": kind.id, "label": kind.name}))
            .collect();
        let tracks: Vec<_> = (0..Source::TRACKS)
            .map(|track| model.tracks & (1 << track) != 0)
            .collect();
        Some(json!({
            "source": id,
            "name": model.name,
            "hasAudio": has_audio,
            "hasPicture": live.size() != (0, 0),
            "canInteract": live.can_interact(),
            "syncOffsetMs": model.sync_offset_ms,
            "monitored": model.monitored,
            "tracks": tracks,
            "filters": filters,
            "filterChoices": choices,
        }))
    }

    /// Without those that do nothing until they have settings.
    fn item_transitions(&self) -> Vec<Value> {
        let kinds = self.transition_kinds.iter();
        kinds
            .filter(|kind| kind.id != Transition::CUT && kind.id != "obs_stinger_transition")
            .map(|kind| json!({"value": kind.id, "label": kind.name}))
            .collect()
    }

    fn transition(&self) -> Value {
        let current = self.model.current();
        let transition = self.model.transition_to(current);
        // In Studio Mode, the one of the edited scene may not be in use yet.
        let is_live = self.studio.as_ref().is_none_or(|studio| {
            current.transition.is_none() && studio.on_air.transition.is_none()
        });
        let choices: Vec<_> = self
            .transition_kinds
            .iter()
            .map(|kind| json!({"value": kind.id, "label": kind.name}))
            .collect();
        json!({
            "kind": transition.kind,
            "durationMs": transition.duration_ms,
            "choices": choices,
            "own": current.transition.is_some(),
            "isCut": transition.kind == Transition::CUT,
            "hasForm": is_live
                && self.engine.transition().and_then(obs::Source::properties).is_some(),
        })
    }

    fn gpu_list(&self) -> Vec<Value> {
        let row = |gpu: &Gpu| json!({"label": gpu.name, "value": gpu.number});
        self.gpus.iter().map(row).collect()
    }

    fn settings_values(&mut self) -> Vec<(&'static str, Value)> {
        let destinations = &self.settings.destinations;
        let ids = destinations.iter().map(|destination| destination.id);
        self.state.read_keys(ids.collect());
        let choices: Vec<_> = self
            .choices
            .iter()
            .map(|choice| {
                json!({
                    "kind": choice.kind,
                    "label": choice.label,
                    "category": match choice.category {
                        Category::Capture => "capture",
                        Category::Media => "media",
                        Category::Audio => "audio",
                        Category::Other => "other",
                    },
                })
            })
            .collect();
        vec![
            ("savedKeys", json!(self.state.keys)),
            ("settings", json!(self.settings)),
            ("choices", json!(choices)),
            (
                "globalAudioFull",
                json!(self.model.global_audio().len() == Collection::MAX_GLOBAL_AUDIO),
            ),
            ("recordingFolder", json!(self.recording_folder())),
            ("collections", json!(self.names(COLLECTIONS))),
            ("collection", json!(self.preferences.collection)),
            ("obsFolder", json!(obs_folder("scenes"))),
            ("obsProfileFolder", json!(obs_folder("profiles"))),
            ("profiles", json!(self.names(PROFILES))),
            ("profile", json!(self.preferences.profile)),
            ("hotkeys", json!(self.hotkey_list())),
            ("log", json!(self.log)),
            ("logFolder", json!(self.log_folder())),
            (
                "hardwareTest",
                json!(self.hardware_test.as_ref().map(HardwareTest::state)),
            ),
            ("pages", json!(self.preferences.pages)),
            ("hasBrowser", json!(self.has_browser)),
            ("hasCamera", json!(self.engine.has_camera())),
            ("plugins", self.plugins.state(&self.preferences)),
            ("pluginFolder", json!(plugins::folder())),
            ("gpus", json!(self.gpu_list())),
            ("gpu", json!(self.preferences.gpu)),
            ("safeMode", json!(self.preferences.safe_mode)),
            (
                "updates",
                json!({
                    "on": self.preferences.look_for_updates,
                    "version": VERSION,
                    "newVersion": self.new_version,
                }),
            ),
            ("compact", json!(self.preferences.compact)),
            ("panels", json!(self.preferences.panels)),
            ("look", json!(self.preferences.look.checked())),
            ("studio", self.studio()),
            ("previewsPaused", json!(self.preferences.previews_paused)),
            ("previewsLocked", json!(self.preferences.previews_locked)),
            ("zooms", json!(self.zooms.map(|zoom| zoom.factor))),
            ("setupDone", json!(self.preferences.setup_done)),
        ]
    }

    /// Everything that can have a shortcut.
    fn hotkey_list(&self) -> Vec<Value> {
        let row = |group: &str, label: &str, action: Action, keys: Option<&Shortcut>| {
            json!({
                "group": group,
                "label": label,
                "action": action,
                "keys": keys.map(ToString::to_string),
            })
        };
        let app = AppAction::ALL.iter().map(|&action| {
            let label = match action {
                AppAction::GoLive => "Go live",
                AppAction::EndLive => "End the stream",
                AppAction::Record => "Start or stop recording",
                AppAction::PauseRecording => "Pause or resume recording",
                AppAction::SplitRecording => "Continue recording in a new file",
                AppAction::AddChapter => "Add a chapter to the recording",
                AppAction::SaveReplay => "Save the replay",
                AppAction::Screenshot => "Save a screenshot",
                AppAction::Camera => "Start or stop the virtual camera",
                AppAction::Studio => "Start or end Studio Mode",
                AppAction::PutOnAir => "Put the edited scene on air (Studio Mode)",
            };
            let keys = self.preferences.hotkeys.get(&action);
            row("Stream and recording", label, Action::App(action), keys)
        });
        let scenes = self.model.scenes().iter().map(|scene| {
            let action = Action::Scene(scene.id);
            row("Show a scene", &scene.name, action, scene.hotkey.as_ref())
        });
        let sounds = self.model.sources().iter().filter(|(id, source)| {
            let has_audio = self.engine.source(**id).is_some_and(obs::Source::has_audio);
            has_audio || !source.hotkeys.is_empty()
        });
        let sounds = sounds.flat_map(|(&id, source)| {
            SoundAction::ALL.map(|action| {
                let label = match action {
                    SoundAction::Mute => "Mute or unmute",
                    SoundAction::PushToTalk => "Hold to talk",
                    SoundAction::PushToMute => "Hold to mute",
                };
                let keys = source.hotkeys.get(&action);
                row(&source.name, label, Action::Sound(id, action), keys)
            })
        });
        app.chain(scenes).chain(sounds).collect()
    }

    fn outputs(&mut self) -> Value {
        let running: Vec<_> = self.engine.output_status().collect();
        let traffic = &mut self.state.traffic;
        traffic.retain(|id, _| running.iter().any(|status| status.id == *id));
        for status in &running {
            let now = Instant::now();
            let entry = traffic.entry(status.id).or_insert(Traffic {
                started: now,
                seen: now,
                measured: now,
                bytes: 0,
                kbps: 0,
            });
            if status.state == OutputState::Starting {
                entry.started = now;
            }
            if status.state == OutputState::Paused {
                entry.started += now - entry.seen;
            }
            entry.seen = now;
            let time = now - entry.measured;
            if time.as_secs_f32() > 0.9 {
                // Restarts from zero after a reconnection.
                let bytes = status.total_bytes.saturating_sub(entry.bytes);
                entry.kbps = u128_to_u64(u128::from(bytes) * 8 / time.as_millis());
                entry.measured = now;
                entry.bytes = status.total_bytes;
            }
        }
        let running = running.iter().map(|status| self.output(status));
        // These wait for their account.
        let preparing = self.accounts.preparing().map(|id| {
            json!({
                "kind": "stream",
                "destination": id,
                "layout": null,
                "name": self.output_name(OutputId::Stream(id)),
                "state": "starting",
                "seconds": 0,
                "kbps": 0,
                "dropped": 0,
                "frames": 0,
            })
        });
        json!(running.chain(preparing).collect::<Vec<_>>())
    }

    fn output(&self, status: &OutputStatus) -> Value {
        let (kind, destination, layout) = match status.id {
            OutputId::Recording(layout) => ("recording", None, Some(layout)),
            OutputId::Replay(layout) => ("replay", None, Some(layout)),
            OutputId::Camera(layout) => ("camera", None, Some(layout)),
            OutputId::Test(layout) => ("test", None, Some(layout)),
            OutputId::Stream(id) => ("stream", Some(id), None),
        };
        let traffic = &self.state.traffic[&status.id];
        json!({
            "kind": kind,
            "destination": destination,
            "layout": layout,
            "name": self.output_name(status.id),
            "state": match status.state {
                OutputState::Starting => "starting",
                OutputState::Running => "running",
                OutputState::Reconnecting => "reconnecting",
                OutputState::Paused => "paused",
                OutputState::Stopping => "stopping",
                OutputState::Stopped(_) => "stopped",
            },
            "seconds": traffic.started.elapsed().as_secs(),
            "kbps": traffic.kbps,
            "dropped": status.dropped_frames,
            "frames": status.total_frames,
        })
    }
}

fn u128_to_u64(value: u128) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

fn field(field: &Field) -> Value {
    let mut value = match &field.kind {
        FieldKind::Bool => json!({"kind": "bool"}),
        FieldKind::Int {
            min,
            max,
            step,
            suffix,
        } => json!({"kind": "int", "min": min, "max": max, "step": step, "suffix": suffix}),
        FieldKind::Float {
            min,
            max,
            step,
            suffix,
        } => json!({"kind": "float", "min": min, "max": max, "step": step, "suffix": suffix}),
        FieldKind::Text(kind) => json!({"kind": match kind {
            TextKind::Line => "text",
            TextKind::Password => "password",
            TextKind::Multiline => "multiline",
            TextKind::Info => "info",
        }}),
        FieldKind::Path { kind, filter } => json!({
            "kind": "path",
            "mode": match kind {
                PathKind::Open => "open",
                PathKind::Save => "save",
                PathKind::Folder => "folder",
            },
            "filter": filter,
        }),
        FieldKind::List { editable, options } => {
            let options: Vec<_> = options
                .iter()
                .map(|(label, value)| {
                    json!({"label": label, "value": match value {
                        ListValue::Int(value) => json!(value),
                        ListValue::Float(value) => json!(value),
                        ListValue::Text(value) => json!(value),
                        ListValue::Bool(value) => json!(value),
                    }})
                })
                .collect();
            json!({"kind": "list", "editable": editable, "options": options})
        }
        FieldKind::Colour { alpha } => json!({"kind": "colour", "alpha": alpha}),
        FieldKind::Font => json!({"kind": "font"}),
        FieldKind::EditableList { files } => json!({"kind": "strings", "files": files}),
        FieldKind::Button => json!({"kind": "button"}),
        FieldKind::Group { checkable, fields } => json!({
            "kind": "group",
            "checkable": checkable,
            "fields": fields.iter().map(self::field).collect::<Vec<_>>(),
        }),
    };
    if let Value::Object(value) = &mut value {
        value.insert("name".into(), json!(field.name));
        value.insert("label".into(), json!(field.label));
        value.insert("help".into(), json!(field.help));
        value.insert("enabled".into(), json!(field.enabled));
    }
    value
}

//! Settings that sources tell only when the app saves (SRC-01, AUD-06). Linux only
//! for now, because it loads modules from the build folder.
#![cfg(target_os = "linux")]

mod common;

use common::*;
use serde_json::json;
use twinframe_core::{Collection, Layout::Horizontal};

#[test]
fn asks_sources_for_what_they_tell_only_when_saving() {
    let (core, mut engine, _) = start("complete_settings");
    load_module(&core, "obs-vst");
    let mut model = Collection::default();
    let scene = model.current().id;
    let tone = object(json!({}));
    let item = model
        .add_source(scene, Horizontal, "Tone", "ffmpeg_source", tone)
        .unwrap();
    let id = model.item(scene, item).unwrap().1.source;
    // A VST plugin tells its state only then, here an empty one.
    let filter = model.add_filter(id, "VST", "vst_filter").unwrap();
    engine.apply(&model);
    assert!(engine.take_outside_settings().is_empty());
    engine.complete_settings();
    let changes = engine.take_outside_settings();
    assert_eq!(changes.len(), 1);
    assert_eq!((changes[0].source, changes[0].filter), (id, Some(filter)));
    assert!(changes[0].settings.contains_key("chunk_data"));
    engine.complete_settings();
    assert!(engine.take_outside_settings().is_empty());
}

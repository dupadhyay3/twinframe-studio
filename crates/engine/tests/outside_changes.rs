//! Changes that a plugin makes in `libobs` itself (UX-08). Linux only for now,
//! because it loads modules from the build folder.
#![cfg(target_os = "linux")]

mod common;

use common::*;
use serde_json::json;
use twinframe_core::{Collection, Layout::Horizontal};
use twinframe_engine::OutsideChange;

#[test]
fn reports_outside_changes_once() {
    let (_core, mut engine, _) = start("outside_changes");
    let mut model = Collection::default();
    let scene = model.current().id;
    let item = model
        .add_source(
            scene,
            Horizontal,
            "Tone",
            "ffmpeg_source",
            object(json!({})),
        )
        .unwrap();
    let id = model.item(scene, item).unwrap().1.source;
    engine.apply(&model);
    assert_eq!(engine.take_outside_changes(), []);

    let source = engine.source(id).unwrap();
    source.set_muted(true);
    source.set_volume(0.5);
    let changes = [
        OutsideChange::Muted(id, true),
        OutsideChange::Volume(id, 0.5),
    ];
    assert_eq!(engine.take_outside_changes(), changes);
    assert_eq!(engine.take_outside_changes(), []);

    assert!(engine.take_outside_settings().is_empty());
    let looping = obs::Data::from_json(r#"{"looping": true}"#).unwrap();
    engine.source(id).unwrap().update(&looping);
    let changes = engine.take_outside_settings();
    assert_eq!(changes.len(), 1);
    assert_eq!((changes[0].0, &changes[0].1["looping"]), (id, &json!(true)));
    assert!(engine.take_outside_settings().is_empty());

    // A push-to-talk key is no change of a plugin.
    engine.set_silent([id].into());
    assert_eq!(engine.take_outside_changes(), []);
}

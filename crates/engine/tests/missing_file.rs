//! Finds sources whose file is gone.
#![cfg(target_os = "linux")]

mod common;

use std::fs;

use common::{object, start};
use serde_json::json;
use twinframe_core::{Collection, Layout};

#[test]
fn finds_a_file_that_was_deleted() {
    let (_core, mut engine, folder) = start("missing_file");
    let file = folder.join("logo.png");
    fs::write(&file, "").unwrap();
    let mut model = Collection::default();
    let scene = model.current().id;
    let settings = object(json!({"file": file}));
    let item = model
        .add_source(scene, Layout::Horizontal, "Logo", "image_source", settings)
        .unwrap();
    let source = model.item(scene, item).unwrap().1.source;
    engine.apply(&model);
    assert!(!engine.source(source).unwrap().lacks_file());
    fs::remove_file(&file).unwrap();
    assert!(engine.source(source).unwrap().lacks_file());
}

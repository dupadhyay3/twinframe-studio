//! Sources, scenes and filters that a plugin adds or removes in `libobs` itself
//! (UX-08). Linux only for now, because it loads modules from the build folder.
#![cfg(target_os = "linux")]

mod common;

use common::*;
use obs::{Data, Source};
use serde_json::json;
use twinframe_core::{Collection, Layout, Layout::Horizontal};

const COLOUR: &str = "color_source_v3";

#[test]
fn takes_over_what_plugins_add_and_remove() {
    let (core, mut engine, _) = start("outside_objects");
    let mut model = Collection::default();
    let scene = model.current().id;
    let mut add = |name: &str| {
        let settings = object(json!({"width": 100, "height": 100}));
        let item = model.add_source(scene, Horizontal, name, COLOUR, settings);
        item.unwrap()
    };
    let (back, front) = (add("Back"), add("Front"));
    let source_of = |model: &Collection, item| model.item(scene, item).unwrap().1.source;
    let (back_source, front_source) = (source_of(&model, back), source_of(&model, front));
    let old = model
        .add_filter(back_source, "Old", "color_filter_v2")
        .unwrap();
    engine.apply(&model);
    assert!(!engine.adopt(&mut model));

    // A new source in the scene, with a filter.
    let settings = Data::from_json(r#"{"width": 300, "height": 200}"#).unwrap();
    let new = Source::new(&core, COLOUR, "Made", &settings).unwrap();
    let filter = Source::new_private(&core, "color_filter_v2", "Tint", &Data::default()).unwrap();
    new.add_filter(&filter);
    filter.release();
    let live = engine.scene(scene, Horizontal).unwrap();
    // A plugin does not keep these.
    std::mem::forget(live.add(&new).unwrap());
    new.release();
    assert!(engine.adopt(&mut model));
    engine.apply(&model);
    let items = &model.current().horizontal.items;
    assert_eq!(items.len(), 3);
    let made = &model.sources()[&items[2].source];
    assert_eq!(
        (made.name.as_str(), made.filters[0].name.as_str()),
        ("Made", "Tint")
    );
    assert_eq!((items[2].rect.width, items[2].rect.height), (300.0, 200.0));
    assert!(!engine.adopt(&mut model));

    // Another order, name and filter.
    let live = engine.scene(scene, Horizontal).unwrap();
    let item = live.items().remove(0).take();
    item.set_position(2);
    std::mem::forget(item);
    engine.source(front_source).unwrap().set_name("Renamed");
    let source = engine.source(back_source).unwrap();
    source.remove_filter(engine.filter(back_source, old).unwrap());
    assert!(engine.adopt(&mut model));
    engine.apply(&model);
    let front_item = model.current().horizontal.items.last().unwrap();
    assert_eq!(front_item.id, back);
    assert_eq!(model.sources()[&front_source].name, "Renamed");
    assert!(model.sources()[&back_source].filters.is_empty());
    assert!(!engine.adopt(&mut model));

    // A deleted source and a new scene on one canvas.
    engine.source(front_source).unwrap().remove();
    let made = engine.canvas(Layout::Vertical).new_scene("Tall").unwrap();
    std::mem::forget(made);
    assert!(engine.adopt(&mut model));
    engine.apply(&model);
    assert!(!model.sources().contains_key(&front_source));
    let tall = model.scenes()[1].id;
    assert_eq!(model.scenes()[1].name, "Tall");
    assert!(engine.scene(tall, Horizontal).is_some());
    assert!(!engine.adopt(&mut model));

    // A deleted scene goes, but the last one comes back.
    for (id, left) in [(tall, 1), (scene, 1)] {
        engine.scene(id, Horizontal).unwrap().remove();
        assert!(engine.adopt(&mut model));
        engine.apply(&model);
        assert_eq!(model.scenes().len(), left);
        assert!(!engine.adopt(&mut model));
    }
    assert!(!engine.scene(scene, Horizontal).unwrap().is_removed());
}

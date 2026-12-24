//! Edits a scene while a copy of it is on air, then puts it on air. Linux only
//! for now, because it loads modules from the build folder.
#![cfg(target_os = "linux")]

mod common;

use std::time::Duration;

use common::*;
use twinframe_core::{
    Collection, Layout,
    Layout::{Horizontal, Vertical},
    OutputMode, Settings, Transition,
};

const RED: u32 = 0xFF00_00FF;
const GREEN: u32 = 0xFF00_FF00;

#[test]
fn viewers_see_changes_only_on_request() {
    let (_core, mut engine, folder) = start("studio_mode");
    let mut model = Collection::default();
    let scene = model.current().id;
    model
        .set_transition(Transition {
            duration_ms: 500,
            ..Transition::default()
        })
        .unwrap();
    for layout in Layout::ALL {
        add_colour(&mut model, scene, layout, RED);
    }
    let mut settings = Settings {
        mode: OutputMode::Both,
        fps: 30,
        ..Settings::default()
    };
    settings.horizontal.quality = 480;
    settings.vertical.quality = 480;
    engine.configure(&settings).unwrap();
    engine.apply(&model);

    let files =
        Layout::ALL.map(|layout| engine.start_recording(layout, &settings, &folder).unwrap());
    engine.hold(Some(model.current().clone()));
    engine.apply(&model);
    wait_until_recorded(&mut engine, Duration::from_secs(1));
    // Neither a change of the scene nor another scene goes on air (VID-04).
    add_colour(&mut model, scene, Horizontal, GREEN);
    add_colour(&mut model, scene, Vertical, GREEN);
    engine.apply(&model);
    let other = model.add_scene("Other").unwrap();
    model.select(other).unwrap();
    engine.apply(&model);
    model.select(scene).unwrap();
    engine.apply(&model);
    wait_until_recorded(&mut engine, Duration::from_secs(3));
    // Now both layouts do (EDT-09).
    engine.hold(Some(model.current().clone()));
    engine.apply(&model);
    wait_until_recorded(&mut engine, Duration::from_secs(6));
    // The end of Studio Mode changes nothing that viewers see.
    engine.hold(None);
    engine.apply(&model);
    wait(&mut engine, Duration::from_secs(2));
    let ids: Vec<_> = engine.output_status().map(|status| status.id).collect();
    ids.into_iter().for_each(|id| engine.stop(id));
    wait_until_gone(&mut engine, |_| true);

    for file in &files {
        let colours = frame_colours(file);
        let turn = colours.iter().position(|colour| colour[1] > 128).unwrap();
        assert!(turn > 75, "{}: green at frame {turn}", file.display());
        for &colour in &colours[5..turn - 30] {
            assert_colour(file, colour, [255, 0, 0]);
        }
        for &colour in &colours[turn + 30..] {
            assert_colour(file, colour, [0, 255, 0]);
        }
    }
}

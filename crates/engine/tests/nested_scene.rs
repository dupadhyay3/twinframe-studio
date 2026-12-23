//! Records a scene inside a scene, with a sound on its own track, and checks the
//! files. Linux only for now, because it loads modules from the build folder.
#![cfg(target_os = "linux")]

mod common;

use std::time::Duration;

use common::*;
use serde_json::json;
use twinframe_core::{
    Collection, Layout,
    Layout::{Horizontal, Vertical},
    OutputMode, Settings,
};
use twinframe_engine::OutputState;

const RED: u32 = 0xFF00_00FF;
const GREEN: u32 = 0xFF00_FF00;

#[test]
fn records_a_scene_inside_a_scene() {
    let (_core, mut engine, folder) = start("nested_scene");
    let tone = folder.join("tone.wav");
    write_tone(&tone);

    // Everything is in the inner scene, whose sound is linked (SRC-06).
    let mut model = Collection::default();
    let outer = model.current().id;
    let inner = model.add_scene("Inner").unwrap();
    add_colour(&mut model, inner, Horizontal, RED);
    add_colour(&mut model, inner, Vertical, GREEN);
    let media = json!({"local_file": tone, "looping": true});
    let voice = model
        .add_source(inner, Horizontal, "Voice", "ffmpeg_source", object(media))
        .unwrap();
    model.link(inner, voice).unwrap();
    // On the second track only (AUD-05).
    let voice = model.item(inner, voice).unwrap().1.source;
    model.set_track(voice, 0, false).unwrap();
    model.set_track(voice, 1, true).unwrap();
    let nested = model.add_scene_item(outer, Horizontal, inner).unwrap();
    model.link(outer, nested).unwrap();
    let mut settings = Settings {
        mode: OutputMode::Both,
        fps: 30,
        ..Settings::default()
    };
    settings.horizontal.quality = 480;
    settings.vertical.quality = 480;
    engine.configure(&settings).unwrap();
    engine.apply(&model);
    wait(&mut engine, Duration::from_secs(1));
    let files =
        Layout::ALL.map(|layout| engine.start_recording(layout, &settings, &folder).unwrap());
    wait(&mut engine, Duration::from_secs(4));
    assert!(
        engine
            .output_status()
            .all(|status| status.state == OutputState::Running)
    );
    let ids: Vec<_> = engine.output_status().map(|status| status.id).collect();
    ids.into_iter().for_each(|id| engine.stop(id));
    wait_until_gone(&mut engine, |_| true);

    for (file, colour) in files.iter().zip([[255, 0, 0], [0, 255, 0]]) {
        assert_colour(file, frame_colours(file)[30], colour);
        assert_eq!(audio_tracks(file), 2);
        assert!(peak(file, 0) < -60.0, "the first track is silent");
        // The tone has -18 dB. Heard twice it would have -12 dB (EDT-12).
        let peak = peak(file, 1);
        let name = file.display();
        assert!((-19.0..-17.0).contains(&peak), "{name}: {peak} dB");
    }
}

//! Sounds that were set up once are the same in every mode (AUD-10). Linux only
//! for now, because it loads modules from the build folder.
#![cfg(target_os = "linux")]

mod common;

use std::time::Duration;

use common::*;
use serde_json::json;
use twinframe_core::{Collection, Layout, OutputMode, Settings};

#[test]
fn every_mode_has_the_same_sound() {
    let (_core, mut engine, folder) = start("one_audio_setup");
    let file = folder.join("tone.wav");
    write_tone(&file);
    let tone = object(json!({"local_file": file, "looping": true}));

    // For every scene, and in one layout only.
    let mut everywhere = Collection::default();
    let id = everywhere
        .add_global_audio("Tone", "ffmpeg_source")
        .unwrap();
    everywhere.set_source_settings(id, tone.clone()).unwrap();
    let mut in_scene = Collection::default();
    let scene = in_scene.current().id;
    in_scene
        .add_source(scene, Layout::Horizontal, "Tone", "ffmpeg_source", tone)
        .unwrap();

    for (name, model) in [("every scene", everywhere), ("one layout", in_scene)] {
        // As the app does before it opens another collection.
        engine.clear();
        engine.apply(&model);
        for mode in [
            OutputMode::Horizontal,
            OutputMode::Vertical,
            OutputMode::Both,
        ] {
            let mut settings = Settings {
                mode,
                fps: 30,
                ..Settings::default()
            };
            settings.horizontal.quality = 480;
            settings.vertical.quality = 480;
            engine.configure(&settings).unwrap();
            wait(&mut engine, Duration::from_millis(500));
            let files: Vec<_> = settings
                .layouts()
                .map(|layout| engine.start_recording(layout, &settings, &folder).unwrap())
                .collect();
            wait(&mut engine, Duration::from_secs(3));
            let ids: Vec<_> = engine.output_status().map(|status| status.id).collect();
            ids.into_iter().for_each(|id| engine.stop(id));
            wait_until_gone(&mut engine, |_| true);
            for file in files {
                // The tone is at an eighth of full volume, which is -18 dB.
                let peak = peak(&file, 0);
                assert!(
                    (-19.0..-17.0).contains(&peak),
                    "{name}, {mode:?}: {peak} dB"
                );
            }
        }
    }
}

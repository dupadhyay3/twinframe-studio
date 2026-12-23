//! Music that gets quieter while someone speaks (AUD-09). Linux only for now,
//! because it loads modules from the build folder.
#![cfg(target_os = "linux")]

mod common;

use std::time::{Duration, Instant};

use common::*;
use serde_json::json;
use twinframe_core::{Collection, Layout::Horizontal, SourceId};
use twinframe_engine::Engine;

/// Waits until the level of a source is in this range, in dB.
fn wait_for_level(engine: &mut Engine, id: SourceId, wanted: std::ops::Range<f32>) {
    let end = Instant::now() + Duration::from_secs(20);
    let mut level = f32::NEG_INFINITY;
    while !wanted.contains(&level) {
        assert!(Instant::now() < end, "{level} dB, wanted {wanted:?}");
        // The first reading can be from before a change.
        engine.take_levels().count();
        wait(engine, Duration::from_millis(300));
        level = engine
            .take_levels()
            .find_map(|(source, level)| (source == id).then_some(level))
            .unwrap();
    }
}

#[test]
fn music_is_quiet_while_a_voice_speaks() {
    let (_core, mut engine, folder) = start("ducking");
    let tone = folder.join("tone.wav");
    write_tone(&tone);

    let mut model = Collection::default();
    let scene = model.current().id;
    let mut add = |name| {
        let media = json!({"local_file": tone, "looping": true});
        let item = model
            .add_source(scene, Horizontal, name, "ffmpeg_source", object(media))
            .unwrap();
        model.item(scene, item).unwrap().1.source
    };
    let (music, voice) = (add("Music"), add("Voice"));
    let ducking = model
        .add_filter(music, "Ducking", "compressor_filter")
        .unwrap();
    let settings = json!({
        "sidechain_source": "Voice", "ratio": 10.0, "threshold": -40.0, "release_time": 100
    });
    model
        .set_filter_settings(music, ducking, object(settings))
        .unwrap();

    // The tone peaks at -18 dB. That is 22 dB over the threshold, of which a
    // tenth stays.
    engine.apply(&model);
    wait_for_level(&mut engine, music, -41.0..-35.0);
    model.set_muted(voice, true).unwrap();
    engine.apply(&model);
    wait_for_level(&mut engine, music, -19.0..-17.0);

    // A new name does not end it, also not after the next start.
    model.rename_source(voice, "Microphone").unwrap();
    let filter = &model.sources()[&music].filters[0];
    assert_eq!(filter.settings["sidechain_source"], "Microphone");
    model.set_muted(voice, false).unwrap();
    engine.apply(&model);
    wait_for_level(&mut engine, music, -41.0..-35.0);
}

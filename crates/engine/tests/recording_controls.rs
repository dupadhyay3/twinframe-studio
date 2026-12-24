//! Pauses and splits recordings while a stream-like output goes on, and marks a
//! chapter. Linux only for now, because it loads modules from the build folder.
#![cfg(target_os = "linux")]

mod common;

use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use common::*;
use twinframe_core::{Collection, Layout::Horizontal, RecordingQuality, Settings};
use twinframe_engine::{OutputError, OutputId, OutputState};

fn seconds(file: &Path) -> f32 {
    let file = file.to_str().unwrap();
    let entry = "format=duration";
    let (text, _) = run(
        "ffprobe",
        &[
            "-v",
            "error",
            "-show_entries",
            entry,
            "-of",
            "csv=p=0",
            file,
        ],
    );
    String::from_utf8(text).unwrap().trim().parse().unwrap()
}

fn chapters(file: &Path) -> String {
    let file = file.to_str().unwrap();
    let (text, _) = run("ffprobe", &["-v", "error", "-show_chapters", file]);
    String::from_utf8(text).unwrap()
}

fn audio_codec(file: &Path) -> String {
    let file = file.to_str().unwrap();
    let wanted = [
        "-select_streams",
        "a:0",
        "-show_entries",
        "stream=codec_name",
    ];
    let (text, _) = run(
        "ffprobe",
        &[&["-v", "error"], &wanted[..], &[file]].concat(),
    );
    String::from_utf8(text).unwrap()
}

#[test]
fn pauses_splits_and_marks_recordings() {
    let (core, mut engine, folder) = start("recording_controls");
    let mut model = Collection::default();
    let scene = model.current().id;
    add_colour(&mut model, scene, Horizontal, 0xFF00_00FF);
    engine.apply(&model);

    let mut settings = Settings {
        fps: 30,
        ..Settings::default()
    };
    settings.horizontal.quality = 480;
    assert_eq!(
        engine.pause_recordings(true),
        Err(OutputError::NotRecording)
    );
    assert!(!engine.split_recordings());

    // While both share an encoder, a pause would stop the other one.
    engine.start_test(Horizontal, &settings).unwrap();
    engine
        .start_recording(Horizontal, &settings, &folder)
        .unwrap();
    wait(&mut engine, Duration::from_secs(1));
    assert_eq!(engine.pause_recordings(true), Err(OutputError::PauseShared));
    engine.stop(OutputId::Recording(Horizontal));
    wait_until_gone(&mut engine, |id| id == OutputId::Recording(Horizontal));

    // Other pictures than those of the stream come from another encoder.
    settings.recording_quality = RecordingQuality::High;
    settings.lossless_audio = true;
    let second = folder.join("second");
    let file = engine
        .start_recording(Horizontal, &settings, &second)
        .unwrap();
    wait(&mut engine, Duration::from_secs(2));
    assert!(engine.add_chapter("Boss fight"));
    wait(&mut engine, Duration::from_secs(1));
    engine.pause_recordings(true).unwrap();
    let states: Vec<_> = engine.output_status().map(|s| (s.id, s.state)).collect();
    assert_eq!(
        states,
        [
            (OutputId::Recording(Horizontal), OutputState::Paused),
            (OutputId::Test(Horizontal), OutputState::Running)
        ]
    );
    wait(&mut engine, Duration::from_secs(5));
    engine.pause_recordings(false).unwrap();
    wait(&mut engine, Duration::from_secs(1));
    assert!(engine.split_recordings());
    // The new file starts at the next key frame, two seconds away at most.
    wait(&mut engine, Duration::from_secs(4));
    engine.stop(OutputId::Recording(Horizontal));
    engine.stop(OutputId::Test(Horizontal));
    wait_until_gone(&mut engine, |_| true);
    drop(engine);
    drop(core);

    let mut files: Vec<PathBuf> = fs::read_dir(&second)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    files.sort();
    assert_eq!(files.len(), 2, "{files:?}");
    assert!(files.contains(&file));
    let lengths: Vec<_> = files.iter().map(|file| seconds(file)).collect();
    let all: f32 = lengths.iter().sum();
    assert!((6.0..10.5).contains(&all), "without the pause: {lengths:?}");
    assert!(lengths.iter().all(|&length| length > 1.0), "{lengths:?}");
    assert!(chapters(&file).contains("Boss fight"));
    assert!(files.iter().all(|file| audio_codec(file).contains("alac")));
}

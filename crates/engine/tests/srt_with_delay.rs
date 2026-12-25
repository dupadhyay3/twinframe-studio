//! Streams over SRT with a delay. Linux only for now, because it loads modules
//! from the build folder.
#![cfg(target_os = "linux")]

mod common;

use std::{
    process::{Command, Stdio},
    time::{Duration, Instant},
};

use common::*;
use twinframe_core::{Collection, Destination, Layout::Horizontal, Service, Settings};
use twinframe_engine::{OutputId, OutputState};

const DELAY: Duration = Duration::from_secs(3);

#[test]
fn streams_over_srt_with_a_delay() {
    let (core, mut engine, folder) = start("srt_with_delay");
    let mut model = Collection::default();
    let scene = model.current().id;
    add_colour(&mut model, scene, Horizontal, 0xFF00_00FF);
    engine.apply(&model);

    let mut settings = Settings {
        fps: 30,
        delay_seconds: DELAY.as_secs() as u32,
        ..Settings::default()
    };
    settings.horizontal.quality = 480;
    settings.destinations = vec![Destination {
        id: 1,
        name: "Test".into(),
        layout: Horizontal,
        service: Service::Custom,
        custom_server: "srt://127.0.0.1:19361?mode=caller".into(),
        enabled: true,
        account: false,
        second_id: None,
    }];
    let file = folder.join("stream.ts");
    let mut server = Command::new("ffmpeg")
        .args(["-v", "error", "-i", "srt://127.0.0.1:19361?mode=listener"])
        .args(["-c", "copy", "-y"])
        .arg(&file)
        .stdin(Stdio::null())
        .spawn()
        .expect("ffmpeg is installed");

    // The key is optional here.
    engine.start_stream(1, &settings, "").unwrap();
    let states = wait(&mut engine, Duration::from_secs(8));
    assert!(states.contains(&(OutputId::Stream(1), OutputState::Running)));
    let asked = Instant::now();
    engine.stop(OutputId::Stream(1));
    wait_until_gone(&mut engine, |_| true);
    assert!(asked.elapsed() >= DELAY - Duration::from_millis(500));
    server.wait().unwrap();
    let frames = frame_colours(&file).len();
    assert!(frames > 5 * 30, "{frames} frames arrived");

    // A second stop does not wait for the delay. Nobody listens any more, so
    // this one still connects.
    engine.start_stream(1, &settings, "").unwrap();
    wait(&mut engine, Duration::from_secs(1));
    let asked = Instant::now();
    engine.stop(OutputId::Stream(1));
    engine.stop(OutputId::Stream(1));
    wait_until_gone(&mut engine, |_| true);
    assert!(asked.elapsed() < DELAY);
    drop(engine);
    drop(core);
}

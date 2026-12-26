//! Ends streams that have not reached their server yet. Linux only for now,
//! because it loads modules from the build folder.
#![cfg(target_os = "linux")]

mod common;

use std::{
    io::copy,
    net::{Shutdown, TcpListener, TcpStream},
    process::{Command, Stdio},
    thread::spawn,
    time::{Duration, Instant},
};

use common::*;
use twinframe_core::{Collection, Destination, Layout::Horizontal, Service, Settings};
use twinframe_engine::{Engine, OutputId, OutputState};

const STREAM: OutputId = OutputId::Stream(1);

/// Ends the stream while it connects. It must be gone at once.
fn end_while_connecting(engine: &mut Engine, settings: &Settings) {
    engine.start_stream(1, settings, "key").unwrap();
    wait(engine, Duration::from_millis(500));
    let states: Vec<_> = engine.output_status().map(|s| s.state).collect();
    assert_eq!(states, [OutputState::Starting]);

    let asked = Instant::now();
    engine.stop(STREAM);
    let states = wait(engine, Duration::from_millis(100));
    assert_eq!(states, [(STREAM, OutputState::Stopped(None))]);
    assert_eq!(engine.output_status().count(), 0);
    assert!(asked.elapsed() < Duration::from_secs(1));
}

#[test]
fn ends_a_stream_that_still_connects() {
    let (core, mut engine, folder) = start("stop_while_connecting");
    let mut model = Collection::default();
    let scene = model.current().id;
    add_colour(&mut model, scene, Horizontal, 0xFF00_00FF);
    engine.apply(&model);
    let mut settings = Settings {
        fps: 30,
        ..Settings::default()
    };
    settings.horizontal.quality = 480;
    settings.destinations = vec![Destination {
        id: 1,
        name: "Test".into(),
        layout: Horizontal,
        service: Service::Custom,
        custom_server: "rtmp://127.0.0.1:19371/live".into(),
        enabled: true,
        account: false,
        second_id: None,
    }];

    // This server lets the stream wait for three seconds.
    let listener = TcpListener::bind("127.0.0.1:19371").unwrap();
    let file = folder.join("stream.flv");
    let mut server = Command::new("ffmpeg")
        .args(["-v", "error", "-listen", "1"])
        .args(["-i", "rtmp://127.0.0.1:19372/live", "-c", "copy", "-y"])
        .arg(&file)
        .stdin(Stdio::null())
        .spawn()
        .expect("ffmpeg is installed");
    let relay = spawn(move || {
        let (mut app, _) = listener.accept().unwrap();
        std::thread::sleep(Duration::from_secs(3));
        let mut to = TcpStream::connect("127.0.0.1:19372").unwrap();
        let (mut from, mut back) = (to.try_clone().unwrap(), app.try_clone().unwrap());
        spawn(move || copy(&mut from, &mut back));
        let _ = copy(&mut app, &mut to);
        let _ = to.shutdown(Shutdown::Both);
        // The next one gets no answer at all.
        let silent = listener.accept().unwrap();
        std::thread::sleep(Duration::from_secs(3));
        drop(silent);
    });

    end_while_connecting(&mut engine, &settings);
    // The connection comes later, and must not become a live stream.
    let states = wait(&mut engine, Duration::from_secs(6));
    assert_eq!(states, []);
    assert!(!engine.any_running(), "it still streams");
    server.wait().unwrap();

    end_while_connecting(&mut engine, &settings);

    // The app can end it as well, and says why.
    engine.start_stream(1, &settings, "key").unwrap();
    engine.end(STREAM, "The platform ended it.".into());
    let states = wait(&mut engine, Duration::from_millis(500));
    let reason = OutputState::Stopped(Some("The platform ended it.".into()));
    assert_eq!(states, [(STREAM, reason)]);
    drop(engine);
    drop(core);
    relay.join().unwrap();
}

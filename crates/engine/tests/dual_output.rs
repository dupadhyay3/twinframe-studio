//! Records and streams both layouts, then checks the files with `ffprobe` and
//! `ffmpeg`. Linux only for now, because it loads modules from the build folder.
#![cfg(target_os = "linux")]

mod common;

use std::{
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};

use common::*;
use serde_json::json;
use twinframe_core::{
    Collection, Destination, Layout,
    Layout::{Horizontal, Vertical},
    OutputMode, Service, Settings, Transition,
};
use twinframe_engine::{OutputId, OutputState, source_choices};

const RED: u32 = 0xFF00_00FF;
const GREEN: u32 = 0xFF00_FF00;
const BLUE: u32 = 0xFFFF_0000;

#[test]
fn records_and_streams_both_layouts() {
    let (core, mut engine, folder) = start("dual_output");
    let tone = folder.join("tone.wav");
    write_tone(&tone);
    let choices = source_choices(&core);
    assert!(choices.iter().any(|c| c.label == "Image"));
    // Those of plugins too.
    for kind in core.input_kinds() {
        let offered = choices.iter().filter(|c| c.kind == kind.id).count();
        assert_eq!(offered, 1, "{} is offered {offered} times", kind.id);
    }

    // The camera stand-in is linked and has sound; each layout has its own colour.
    let mut model = Collection::default();
    let scene = model.current().id;
    add_colour(&mut model, scene, Horizontal, RED);
    add_colour(&mut model, scene, Vertical, GREEN);
    let media = json!({"local_file": tone, "looping": true});
    let item = model
        .add_source(scene, Horizontal, "Tone", "ffmpeg_source", object(media))
        .unwrap();
    model.link(scene, item).unwrap();
    // The filter doubles the sound, up to the level that the checks expect.
    let tone = model.item(scene, item).unwrap().1.source;
    let gain = model.add_filter(tone, "Gain", "gain_filter").unwrap();
    model
        .set_filter_settings(tone, gain, object(json!({"db": 6.02})))
        .unwrap();
    let second = model.add_scene("Second").unwrap();
    engine.apply(&model);

    let mut settings = Settings {
        mode: OutputMode::Both,
        fps: 30,
        ..Settings::default()
    };
    settings.horizontal.quality = 720;
    settings.vertical.quality = 480;
    settings.horizontal.bitrate_kbps = 2500;
    settings.vertical.bitrate_kbps = 1500;
    settings.destinations = vec![
        destination(1, Horizontal, 19351),
        destination(2, Vertical, 19352),
        // Nobody listens here: this one must fail without hurting the others.
        destination(3, Vertical, 19353),
    ];
    let streams = [folder.join("horizontal.flv"), folder.join("vertical.flv")];
    let servers = [server(19351, &streams[0]), server(19352, &streams[1])];

    wait(&mut engine, Duration::from_secs(1));
    let start = Instant::now();
    let recordings: Vec<PathBuf> = settings
        .layouts()
        .map(|layout| engine.start_recording(layout, &settings, &folder).unwrap())
        .collect();
    for id in 1..=3 {
        engine.start_stream(id, &settings, "test-key").unwrap();
    }

    let mut states = wait(&mut engine, Duration::from_secs(4));
    // Both layouts change with one switch.
    model.select(second).unwrap();
    add_colour(&mut model, second, Horizontal, BLUE);
    add_colour(&mut model, second, Vertical, BLUE);
    engine.apply(&model);
    // Without a GPU, `libobs` keeps the audio thread waiting while it draws, so
    // sound can run seconds late. It has to get past the fade before the next
    // switch.
    let past_fade = start.elapsed() + Duration::from_secs(2);
    states.extend(wait_until_recorded(&mut engine, past_fade));
    // Back again, without the fade.
    let cut = Transition {
        kind: Transition::CUT.into(),
        ..Transition::default()
    };
    model.set_transition(cut).unwrap();
    model.select(scene).unwrap();
    engine.apply(&model);
    states.extend(wait(&mut engine, Duration::from_secs(1)));

    for id in [1, 2] {
        assert!(states.contains(&(OutputId::Stream(id), OutputState::Running)));
    }
    assert!(
        !states.contains(&(OutputId::Stream(3), OutputState::Running)),
        "no server listens for this stream"
    );
    assert!(
        engine
            .output_status()
            .filter(|status| status.id != OutputId::Stream(3))
            .all(|status| status.state == OutputState::Running)
    );

    // One output stops while the others go on.
    engine.stop(OutputId::Recording(Vertical));
    wait_until_gone(&mut engine, |id| id == OutputId::Recording(Vertical));
    assert_eq!(engine.output_status().count(), 3, "the others go on");
    let ids: Vec<_> = engine.output_status().map(|status| status.id).collect();
    ids.into_iter().for_each(|id| engine.stop(id));
    wait_until_gone(&mut engine, |_| true);
    settings.fps = 60;
    engine.configure(&settings).expect("nothing is running");

    drop(engine);
    drop(core);
    for mut server in servers {
        server.0.wait().unwrap();
    }

    let sizes = ["1280,720", "480,852"];
    let colours = [[255, 0, 0], [0, 255, 0]];
    for files in [&recordings[..], &streams[..]] {
        for ((file, size), first) in files.iter().zip(sizes).zip(colours) {
            assert_eq!(video_size(file), size, "{}", file.display());
            let colours = frame_colours(file);
            assert_colour(file, colours[30], first);
            assert_colour(file, colours[colours.len() - 1], first);
            assert_tone_once(file);
        }
    }
    // The switch happens at the same time in both recordings (ORI-07), and the
    // tone belongs to the first scene, so it ends with the picture (ORI-08).
    let [a, b] = [0, 1].map(|index| blue_from(&recordings[index]));
    assert!((a - b).abs() < 0.1, "switched at {a} s and {b} s");
    for (file, picture) in recordings.iter().zip([a, b]) {
        // The fade makes the sound silent a little before its end.
        let sound = silent_from(file);
        assert!(
            (picture - sound).abs() < 0.25,
            "picture at {picture} s, sound at {sound} s"
        );
    }
}

fn destination(id: u64, layout: Layout, port: u16) -> Destination {
    Destination {
        id,
        name: format!("Test {id}"),
        layout,
        service: Service::Custom,
        custom_server: format!("rtmp://127.0.0.1:{port}/live"),
        enabled: true,
        account: false,
        second_id: None,
    }
}

/// A local RTMP server that saves one stream.
struct Server(Child);

impl Drop for Server {
    fn drop(&mut self) {
        // Fails if it already ended, which is what a good test does.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn server(port: u16, file: &Path) -> Server {
    let child = Command::new("ffmpeg")
        .args(["-v", "error", "-listen", "1", "-i"])
        .arg(format!("rtmp://127.0.0.1:{port}/live/test-key"))
        .args(["-c", "copy", "-y"])
        .arg(file)
        .stdin(Stdio::null())
        .spawn()
        .expect("ffmpeg is installed");
    Server(child)
}

fn blue_from(file: &Path) -> f64 {
    let frames = frame_colours(file);
    let index = frames
        .iter()
        .position(|&[r, g, b]| b > 200 && r < 50 && g < 50)
        .expect("the second scene is recorded");
    index as f64 / 30.0
}

/// The tone peaks at -12 dB. Heard twice it would peak at -6 dB (EDT-12).
fn assert_tone_once(file: &Path) {
    let peak = peak(file, 0);
    assert!(
        (-13.0..-11.0).contains(&peak),
        "{}: {peak} dB",
        file.display()
    );
}

fn silent_from(file: &Path) -> f64 {
    let (_, log) = run(
        "ffmpeg",
        &[
            "-i",
            file.to_str().unwrap(),
            "-vn",
            "-af",
            "silencedetect=n=-40dB:d=0.3",
            "-f",
            "null",
            "-",
        ],
    );
    number_after(&log, "silence_start: ")
}

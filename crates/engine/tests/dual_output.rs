//! Records and streams both layouts, then checks the files with `ffprobe` and
//! `ffmpeg`. Linux only for now, because it loads modules from the build folder.
#![cfg(target_os = "linux")]

use std::{
    f32::consts::TAU,
    fs,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    thread::sleep,
    time::{Duration, Instant},
};

use obs::Obs;
use serde_json::{Map, Value, json};
use twinframe_core::{
    Collection, Destination, Layout,
    Layout::{Horizontal, Vertical},
    OutputMode, Rect, Service, Settings, Transition,
};
use twinframe_engine::{Engine, OutputId, OutputState, source_choices};

const RED: u32 = 0xFF00_00FF;
const GREEN: u32 = 0xFF00_FF00;
const BLUE: u32 = 0xFFFF_0000;
const MODULES: [&str; 7] = [
    "image-source",
    "obs-ffmpeg",
    "obs-filters",
    "obs-outputs",
    "obs-transitions",
    "obs-x264",
    "rtmp-services",
];

#[test]
fn records_and_streams_both_layouts() {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join("dual_output");
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let tone = folder.join("tone.wav");
    write_tone(&tone);

    let core = Obs::startup("en-US", &folder).unwrap();
    core.add_data_folder(&build_folder().join("share/obs/libobs"))
        .unwrap();
    let mut engine = Engine::new(&core, &Settings::default(), 0).unwrap();
    load_modules(&core);
    assert!(source_choices(&core).iter().any(|c| c.label == "Image"));

    // The camera stand-in is linked and has sound; each layout has its own colour.
    let mut model = Collection::default();
    let scene = model.current().id;
    colour(&mut model, Horizontal, RED);
    colour(&mut model, Vertical, GREEN);
    let media = json!({"local_file": tone, "looping": true});
    let item = model
        .add_source(scene, Horizontal, "Tone", "ffmpeg_source", object(media))
        .unwrap();
    model.link(scene, item).unwrap();
    // The filter doubles the sound, up to the level that the checks expect.
    let file = tone;
    let tone = model.item(scene, item).unwrap().1.source;
    let gain = model.add_filter(tone, "Gain", "gain_filter").unwrap();
    model
        .set_filter_settings(tone, gain, object(json!({"db": 6.02})))
        .unwrap();
    // A sound for the second track only. Streams must not have it (AUD-05).
    let voice = model.add_global_audio("Voice", "ffmpeg_source").unwrap();
    model
        .set_source_settings(voice, object(json!({"local_file": file, "looping": true})))
        .unwrap();
    model.set_track(voice, 0, false).unwrap();
    model.set_track(voice, 1, true).unwrap();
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
    // sound can run more than a second late. It has to reach the end of the fade
    // before the next switch.
    states.extend(wait(&mut engine, Duration::from_secs(4)));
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
    for file in &recordings {
        assert_eq!(audio_tracks(file), 2);
        let peak = peak(file, 1);
        assert!((-19.0..-17.0).contains(&peak), "only the voice: {peak} dB");
    }
    for file in &streams {
        assert_eq!(audio_tracks(file), 1);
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
    }
}

fn colour(model: &mut Collection, layout: Layout, colour: u32) {
    let scene = model.current().id;
    add_colour(model, scene, layout, colour);
}

fn add_colour(model: &mut Collection, scene: twinframe_core::SceneId, layout: Layout, colour: u32) {
    let Rect { width, height, .. } = Rect::full(layout);
    let settings = json!({"color": colour, "width": width as u32, "height": height as u32});
    model
        .add_source(scene, layout, "Colour", "color_source_v3", object(settings))
        .unwrap();
}

fn object(value: Value) -> Map<String, Value> {
    value.as_object().unwrap().clone()
}

fn build_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../build/obs/rundir/RelWithDebInfo")
}

fn load_modules(core: &Obs) {
    let root = build_folder();
    for module in MODULES {
        let binary = root.join(format!("lib/obs-modules/core/{module}.so"));
        let data = root.join(format!("share/obs/obs-modules/core/{module}"));
        core.load_plugin(&binary, &data)
            .unwrap_or_else(|error| panic!("{module}: {error}"));
    }
    core.post_load_modules();
}

fn wait(engine: &mut Engine, time: Duration) -> Vec<(OutputId, OutputState)> {
    let end = Instant::now() + time;
    let mut states = Vec::new();
    while Instant::now() < end {
        states.extend(engine.poll().into_iter().map(|s| (s.id, s.state)));
        sleep(Duration::from_millis(20));
    }
    states
}

fn wait_until_gone(engine: &mut Engine, which: impl Fn(OutputId) -> bool) {
    // Slow computers first have to finish encoding.
    let end = Instant::now() + Duration::from_secs(30);
    while engine.output_status().any(|status| which(status.id)) {
        assert!(Instant::now() < end, "outputs did not stop");
        wait(engine, Duration::from_millis(50));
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

/// Ten seconds of a 440 Hz tone at an eighth of full volume, in stereo.
fn write_tone(path: &Path) {
    const RATE: u32 = 48_000;
    let samples: Vec<u8> = (0..RATE * 10)
        .flat_map(|index| {
            let value = (index as f32 * 440.0 * TAU / RATE as f32).sin() * 0.125;
            let bytes = ((value * f32::from(i16::MAX)) as i16).to_le_bytes();
            [bytes, bytes].concat()
        })
        .collect();
    let mut wav = Vec::new();
    wav.extend(b"RIFF");
    wav.extend((36 + samples.len() as u32).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16_u32.to_le_bytes());
    wav.extend(1_u16.to_le_bytes());
    wav.extend(2_u16.to_le_bytes());
    wav.extend(RATE.to_le_bytes());
    wav.extend((RATE * 4).to_le_bytes());
    wav.extend(4_u16.to_le_bytes());
    wav.extend(16_u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend((samples.len() as u32).to_le_bytes());
    wav.extend(samples);
    fs::write(path, wav).unwrap();
}

fn run(program: &str, arguments: &[&str]) -> (Vec<u8>, String) {
    let output = Command::new(program).args(arguments).output().unwrap();
    let errors = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(output.status.success(), "{program}: {errors}");
    (output.stdout, errors)
}

fn video_size(file: &Path) -> String {
    let (text, _) = run(
        "ffprobe",
        &[
            "-v",
            "error",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=width,height",
            "-of",
            "csv=p=0",
            file.to_str().unwrap(),
        ],
    );
    String::from_utf8(text).unwrap().trim().into()
}

/// The average colour of each frame, at 30 frames per second.
fn frame_colours(file: &Path) -> Vec<[u8; 3]> {
    let (pixels, _) = run(
        "ffmpeg",
        &[
            "-v",
            "error",
            "-i",
            file.to_str().unwrap(),
            "-vf",
            "scale=1:1:flags=area",
            "-r",
            "30",
            "-pix_fmt",
            "rgb24",
            "-f",
            "rawvideo",
            "-",
        ],
    );
    pixels.as_chunks().0.to_vec()
}

fn assert_colour(file: &Path, colour: [u8; 3], wanted: [u8; 3]) {
    let close = colour.iter().zip(wanted).all(|(&a, b)| a.abs_diff(b) < 12);
    assert!(close, "{}: {colour:?}, wanted {wanted:?}", file.display());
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

fn audio_tracks(file: &Path) -> usize {
    let file = file.to_str().unwrap();
    let entries = "stream=index";
    let arguments = [
        "-v",
        "error",
        "-select_streams",
        "a",
        "-show_entries",
        entries,
        "-of",
        "csv=p=0",
        file,
    ];
    let (text, _) = run("ffprobe", &arguments);
    String::from_utf8(text).unwrap().split_whitespace().count()
}

/// The loudest sound of an audio track in dB.
fn peak(file: &Path, track: usize) -> f64 {
    let (_, log) = run(
        "ffmpeg",
        &[
            "-ss",
            "1.5",
            "-t",
            "1.5",
            "-i",
            file.to_str().unwrap(),
            "-map",
            &format!("0:a:{track}"),
            "-af",
            "volumedetect",
            "-f",
            "null",
            "-",
        ],
    );
    number_after(&log, "max_volume: ")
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

fn number_after(log: &str, label: &str) -> f64 {
    log.split(label)
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next()?.parse().ok())
        .unwrap_or_else(|| panic!("no {label} in {log}"))
}

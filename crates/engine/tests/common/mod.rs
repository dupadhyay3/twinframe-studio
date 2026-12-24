//! What the engine tests share. Linux only for now, because modules come from
//! the build folder.

// Each test uses only a part of this.
#![allow(dead_code)]

use std::{
    f32::consts::TAU,
    fs,
    path::{Path, PathBuf},
    process::Command,
    thread::sleep,
    time::{Duration, Instant},
};

use obs::Obs;
use serde_json::{Map, Value, json};
use twinframe_core::{Collection, Layout, Rect, SceneId, Settings};
use twinframe_engine::{Engine, OutputId, OutputState};

const MODULES: [&str; 7] = [
    "image-source",
    "obs-ffmpeg",
    "obs-filters",
    "obs-outputs",
    "obs-transitions",
    "obs-x264",
    "rtmp-services",
];

/// How long slow computers get. With two processor cores and no graphics card,
/// the sound runs a minute late, and outputs only stop when it is there.
const PATIENCE: Duration = Duration::from_secs(150);

/// Starts `libobs` with an empty folder for the test.
pub fn start(name: &str) -> (Obs, Engine, PathBuf) {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&folder);
    fs::create_dir_all(&folder).unwrap();
    let core = Obs::startup("en-US", &folder).unwrap();
    core.add_data_folder(&build_folder().join("share/obs/libobs"))
        .unwrap();
    let engine = Engine::new(&core, &Settings::default(), 0).unwrap();
    load_modules(&core);
    (core, engine, folder)
}

pub fn add_colour(model: &mut Collection, scene: SceneId, layout: Layout, colour: u32) {
    let Rect { width, height, .. } = Rect::full(layout);
    let settings = json!({"color": colour, "width": width as u32, "height": height as u32});
    model
        .add_source(scene, layout, "Colour", "color_source_v3", object(settings))
        .unwrap();
}

pub fn object(value: Value) -> Map<String, Value> {
    value.as_object().unwrap().clone()
}

fn build_folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../build/obs/rundir/RelWithDebInfo")
}

fn load_modules(core: &Obs) {
    for module in MODULES {
        load_module(core, module);
    }
    core.post_load_modules();
}

pub fn load_module(core: &Obs, module: &str) {
    let root = build_folder();
    let binary = root.join(format!("lib/obs-modules/core/{module}.so"));
    let data = root.join(format!("share/obs/obs-modules/core/{module}"));
    core.load_plugin(&binary, &data)
        .unwrap_or_else(|error| panic!("{module}: {error}"));
}

pub fn wait(engine: &mut Engine, time: Duration) -> Vec<(OutputId, OutputState)> {
    let end = Instant::now() + time;
    let mut states = Vec::new();
    while Instant::now() < end {
        states.extend(engine.poll().into_iter().map(|s| (s.id, s.state)));
        sleep(Duration::from_millis(20));
    }
    states
}

/// Waits until the horizontal recording at 30 frames per second has this much.
/// It only writes a picture when the sound for it is there too.
pub fn wait_until_recorded(engine: &mut Engine, time: Duration) -> Vec<(OutputId, OutputState)> {
    let id = OutputId::Recording(Layout::Horizontal);
    let frames = (time.as_secs_f32() * 30.0) as u32;
    let end = Instant::now() + PATIENCE;
    let mut states = Vec::new();
    while engine
        .output_status()
        .any(|status| status.id == id && status.total_frames < frames)
    {
        assert!(Instant::now() < end, "the sound does not arrive");
        states.extend(wait(engine, Duration::from_millis(50)));
    }
    states
}

pub fn wait_until_gone(engine: &mut Engine, which: impl Fn(OutputId) -> bool) {
    let end = Instant::now() + PATIENCE;
    while engine.output_status().any(|status| which(status.id)) {
        assert!(Instant::now() < end, "outputs did not stop");
        wait(engine, Duration::from_millis(50));
    }
}

/// Ten seconds of a 440 Hz tone at an eighth of full volume, in stereo.
pub fn write_tone(path: &Path) {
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

pub fn run(program: &str, arguments: &[&str]) -> (Vec<u8>, String) {
    let output = Command::new(program).args(arguments).output().unwrap();
    let errors = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(output.status.success(), "{program}: {errors}");
    (output.stdout, errors)
}

pub fn video_size(file: &Path) -> String {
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

/// The colour of each frame that was recorded during `act`.
pub fn record(
    engine: &mut Engine,
    settings: &Settings,
    folder: &Path,
    act: impl FnOnce(&mut Engine),
) -> Vec<[u8; 3]> {
    let file = engine
        .start_recording(Layout::Horizontal, settings, folder)
        .unwrap();
    wait_until_recorded(engine, Duration::from_secs(1));
    act(engine);
    let ids: Vec<_> = engine.output_status().map(|status| status.id).collect();
    ids.into_iter().for_each(|id| engine.stop(id));
    wait_until_gone(engine, |_| true);
    frame_colours(&file).split_off(5)
}

/// The average colour of each frame, at 30 frames per second.
pub fn frame_colours(file: &Path) -> Vec<[u8; 3]> {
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

pub fn assert_colour(file: &Path, colour: [u8; 3], wanted: [u8; 3]) {
    let close = colour.iter().zip(wanted).all(|(&a, b)| a.abs_diff(b) < 12);
    assert!(close, "{}: {colour:?}, wanted {wanted:?}", file.display());
}

pub fn audio_tracks(file: &Path) -> usize {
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
pub fn peak(file: &Path, track: usize) -> f64 {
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

pub fn number_after(log: &str, label: &str) -> f64 {
    log.split(label)
        .nth(1)
        .and_then(|rest| rest.split_whitespace().next()?.parse().ok())
        .unwrap_or_else(|| panic!("no {label} in {log}"))
}

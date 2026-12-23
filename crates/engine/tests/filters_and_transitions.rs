//! Every filter and transition that the modules of OBS have (VID-02, VID-03,
//! VID-08, VID-09, AUD-03, AUD-07) and the slideshow (SRC-08). Linux only for
//! now, because it loads modules from the build folder.
#![cfg(target_os = "linux")]

mod common;

use std::{path::Path, time::Duration};

use common::*;
use serde_json::{Value, json};
use twinframe_core::{Collection, Layout::Horizontal, Settings, SourceId, Transition};
use twinframe_engine::Engine;

const RED: u32 = 0xFF00_00FF;
const GREEN: u32 = 0xFF00_FF00;

/// `libobs` can only run once in a process, so this is one test.
#[test]
fn everything_draws() {
    let (core, mut engine, folder) = start("filters_and_transitions");
    let mut settings = Settings {
        fps: 30,
        ..Settings::default()
    };
    settings.horizontal.quality = 480;
    engine.configure(&settings).unwrap();
    let film = |name: &str, engine: &mut Engine, action: &mut dyn FnMut(&mut Engine)| {
        record(engine, &settings, &folder.join(name), action)
    };

    // Filters of pictures.
    let mut model = Collection::default();
    let scene = model.current().id;
    add_colour(&mut model, scene, Horizontal, RED);
    let picture = model.current().horizontal.items[0].source;
    engine.apply(&model);
    let module = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../vendor/obs-studio/plugins/obs-filters/data/LUTs/invert.png");
    let looks = [
        ("clut_filter", json!({"image_path": module}), [0, 255, 255]),
        ("color_filter", json!({"brightness": -1.0}), [0, 0, 0]),
        ("chroma_key_filter", json!({}), [255, 0, 0]),
        ("color_key_filter", json!({"key_color_type": "red"}), [0; 3]),
        ("crop_filter", json!({"left": 5000}), [0, 0, 0]),
        ("sharpness_filter", json!({"sharpness": 1.0}), [255, 0, 0]),
        ("scroll_filter", json!({"speed_x": 500.0}), [255, 0, 0]),
        ("gpu_delay", json!({"delay_ms": 100}), [255, 0, 0]),
        (
            "scale_filter",
            json!({"resolution": "320x180"}),
            [255, 0, 0],
        ),
    ];
    let kinds = core.filter_kinds();
    let latest = |kind: &str| core.latest_source_kind(kind).unwrap();
    for (kind, values, wanted) in looks {
        let kind = latest(kind);
        assert!(kinds.iter().any(|k| k.id == kind), "{kind} is not offered");
        let filter = add_filter(&mut model, picture, &kind, values);
        engine.apply(&model);
        let colours = film(&kind, &mut engine, &mut |engine| {
            wait(engine, Duration::from_millis(700));
        });
        assert_colour(Path::new(&kind), *colours.last().unwrap(), wanted);
        model.remove_filter(picture, filter).unwrap();
    }

    // Filters of sound: each leaves a sound that is not silent.
    let tone = folder.join("tone.wav");
    write_tone(&tone);
    let media = object(json!({"local_file": tone, "looping": true}));
    let item = model
        .add_source(scene, Horizontal, "Tone", "ffmpeg_source", media)
        .unwrap();
    let sound = model.item(scene, item).unwrap().1.source;
    for kind in [
        "basic_eq_filter",
        "invert_polarity_filter",
        "expander_filter",
        "upward_compressor_filter",
        "compressor_filter",
        "limiter_filter",
        "gain_filter",
        "noise_gate_filter",
        "noise_suppress_filter",
        "async_delay_filter",
    ] {
        let kind = latest(kind);
        assert!(kinds.iter().any(|k| k.id == kind), "{kind} is not offered");
        let filter = add_filter(&mut model, sound, &kind, json!({}));
        engine.apply(&model);
        wait(&mut engine, Duration::from_millis(500));
        engine.take_levels().count();
        wait(&mut engine, Duration::from_millis(300));
        let level = engine.take_levels().find(|level| level.0 == sound).unwrap();
        assert!((-40.0..0.0).contains(&level.1), "{kind}: {} dB", level.1);
        model.remove_filter(sound, filter).unwrap();
    }

    // Transitions: halfway there is something of both scenes, or black.
    let green = model.add_scene("Green").unwrap();
    add_colour(&mut model, green, Horizontal, GREEN);
    let transitions = core.transition_kinds();
    for (kind, values) in [
        ("fade_transition", json!({})),
        ("swipe_transition", json!({})),
        ("slide_transition", json!({"direction": "up"})),
        (
            "fade_to_color_transition",
            json!({"color": 0xFF00_0000_u32}),
        ),
        ("wipe_transition", json!({"luma_image": "clock.png"})),
    ] {
        assert!(transitions.iter().any(|k| k.id == kind), "no {kind}");
        let transition = Transition {
            kind: kind.into(),
            duration_ms: 1000,
            settings: object(values),
        };
        model.set_transition(transition).unwrap();
        model.select(scene).unwrap();
        engine.apply(&model);
        wait(&mut engine, Duration::from_millis(1500));
        let colours = film(kind, &mut engine, &mut |engine| {
            model.select(green).unwrap();
            engine.apply(&model);
            wait(engine, Duration::from_millis(1500));
        });
        let between = colours.iter().filter(|c| c[0] < 225 && c[1] < 225).count();
        // Some move fastest in the middle.
        assert!((5..40).contains(&between), "{kind}: {between} frames");
        assert_colour(Path::new(kind), *colours.last().unwrap(), [0, 255, 0]);
    }

    // The slideshow shows one picture after the other.
    let slides = [("red", "red"), ("blue", "blue")].map(|(name, colour)| {
        let file = folder.join(format!("{name}.png"));
        let input = format!("color={colour}:s=1920x1080");
        let target = file.to_str().unwrap();
        let options = ["-v", "error", "-f", "lavfi", "-i", &input];
        run(
            "ffmpeg",
            &[&options[..], &["-frames:v", "1", target]].concat(),
        );
        json!({"value": file})
    });
    let show = json!({"files": slides, "slide_time": 700, "transition": "cut"});
    let kind = latest("slideshow");
    let third = model.add_scene("Slides").unwrap();
    model
        .add_source(third, Horizontal, "Slides", &kind, object(show))
        .unwrap();
    model.select(third).unwrap();
    engine.apply(&model);
    wait(&mut engine, Duration::from_secs(2));
    let colours = film("slides", &mut engine, &mut |engine| {
        wait(engine, Duration::from_secs(2));
    });
    assert!(colours.iter().any(|c| c[0] > 240 && c[2] < 15));
    assert!(colours.iter().any(|c| c[2] > 240 && c[0] < 15));
}

fn add_filter(
    model: &mut Collection,
    source: SourceId,
    kind: &str,
    values: Value,
) -> twinframe_core::FilterId {
    let filter = model.add_filter(source, kind, kind).unwrap();
    model
        .set_filter_settings(source, filter, object(values))
        .unwrap();
    filter
}

//! Changes how scenes change while they are on air. Linux only for now, because
//! it loads modules from the build folder.
#![cfg(target_os = "linux")]

mod common;

use std::{path::Path, time::Duration};

use common::*;
use twinframe_core::{Collection, Layout::Horizontal, SceneId, Settings, Transition};
use twinframe_engine::Engine;

const RED: u32 = 0xFF00_00FF;
const GREEN: u32 = 0xFF00_FF00;

fn transition(kind: &str, duration_ms: u32) -> Transition {
    Transition {
        kind: kind.into(),
        duration_ms,
        ..Transition::default()
    }
}

/// `libobs` can only run once in a process, so this is one test.
#[test]
fn changes_scenes_as_wanted() {
    let (_core, mut engine, folder) = start("scene_transitions");
    let mut model = Collection::default();
    let red = model.current().id;
    add_colour(&mut model, red, Horizontal, RED);
    let green = model.add_scene("Green").unwrap();
    add_colour(&mut model, green, Horizontal, GREEN);
    let mut settings = Settings {
        fps: 30,
        ..Settings::default()
    };
    settings.horizontal.quality = 480;
    engine.configure(&settings).unwrap();
    engine.apply(&model);

    let colours = record(&mut engine, &settings, &folder.join("own"), |engine| {
        a_scene_appears_in_its_own_way(engine, &mut model, red, green);
    });
    let is_mixed = |colour: &[u8; 3]| colour[0].min(colour[1]) > 20;
    let mixed: Vec<_> = (0..colours.len())
        .filter(|&index| is_mixed(&colours[index]))
        .collect();
    // One fade, of nearly a second. The way back is a cut.
    let [first, .., last] = mixed[..] else {
        panic!("no fade");
    };
    assert!((15..35).contains(&(last - first)), "{first} to {last}");
    let is_dark = |colour: &[u8; 3]| colour.iter().all(|&part| part < 60);
    assert!(!colours.iter().any(is_dark));
    assert!(colours.last().unwrap()[0] > 240);

    model.select(green).unwrap();
    engine.apply(&model);
    wait(&mut engine, Duration::from_millis(1500));
    let colours = record(&mut engine, &settings, &folder.join("gap"), |engine| {
        the_transition_changes_without_a_gap(engine, &mut model);
    });
    assert!(colours.iter().all(|colour| colour[1] > 240), "{colours:?}");

    let colours = record(&mut engine, &settings, &folder.join("item"), |engine| {
        an_item_vanishes_slowly(engine, &mut model);
    });
    let fading = colours
        .iter()
        .filter(|colour| (30..225).contains(&colour[1]));
    let fading = fading.count();
    assert!((15..35).contains(&fading), "{fading} frames");
    assert_eq!(colours.last().unwrap()[1], 0);
}

/// SRC-12.
fn an_item_vanishes_slowly(engine: &mut Engine, model: &mut Collection) {
    let scene = model.current().id;
    let item = model.current().horizontal.items[0].id;
    let fade = transition("fade_transition", 1000);
    model
        .set_item_transition(scene, item, false, Some(fade))
        .unwrap();
    engine.apply(model);
    model.set_visible(scene, item, false).unwrap();
    engine.apply(model);
    wait(engine, Duration::from_secs(2));
}

fn a_scene_appears_in_its_own_way(
    engine: &mut Engine,
    model: &mut Collection,
    red: SceneId,
    green: SceneId,
) {
    let cut = transition(Transition::CUT, 300);
    model.set_transition(cut).unwrap();
    let fade = transition("fade_transition", 1000);
    model.set_scene_transition(green, Some(fade)).unwrap();
    for scene in [green, red] {
        model.select(scene).unwrap();
        engine.apply(model);
        wait(engine, Duration::from_secs(2));
    }
}

fn the_transition_changes_without_a_gap(engine: &mut Engine, model: &mut Collection) {
    let scene = model.current().id;
    for kind in ["swipe_transition", Transition::CUT, "fade_transition"] {
        let own = Some(transition(kind, 300));
        model.set_scene_transition(scene, own).unwrap();
        engine.apply(model);
        wait(engine, Duration::from_millis(500));
    }
}

/// The colour of each frame that was recorded during `act`.
fn record(
    engine: &mut Engine,
    settings: &Settings,
    folder: &Path,
    act: impl FnOnce(&mut Engine),
) -> Vec<[u8; 3]> {
    let file = engine
        .start_recording(Horizontal, settings, folder)
        .unwrap();
    wait_until_recorded(engine, Duration::from_secs(1));
    act(engine);
    let ids: Vec<_> = engine.output_status().map(|status| status.id).collect();
    ids.into_iter().for_each(|id| engine.stop(id));
    wait_until_gone(engine, |_| true);
    frame_colours(&file).split_off(5)
}

//! Takes pictures of both layouts and of one source.
#![cfg(target_os = "linux")]

mod common;

use std::time::Duration;

use common::{add_colour, start, wait};
use twinframe_core::{Collection, Layout};

#[test]
fn takes_pictures_of_layouts_and_sources() {
    let (_core, mut engine, _folder) = start("pictures");
    let mut model = Collection::default();
    let scene = model.current().id;
    add_colour(&mut model, scene, Layout::Horizontal, 0xFF00_00FF);
    add_colour(&mut model, scene, Layout::Vertical, 0xFFFF_0000);
    engine.apply(&model);
    wait(&mut engine, Duration::from_millis(500));

    let red = [255, 0, 0];
    let blue = [0, 0, 255];
    for (layout, colour) in [(Layout::Horizontal, red), (Layout::Vertical, blue)] {
        let picture = engine.canvas(layout).picture().wait().unwrap();
        assert_eq!((picture.width, picture.height), layout.canvas_size());
        assert_eq!(
            picture.pixels.len(),
            (picture.width * picture.height * 4) as usize
        );
        for pixel in [0, picture.pixels.len() / 2, picture.pixels.len() - 4] {
            assert_eq!(picture.pixels[pixel..pixel + 3], colour, "{layout:?}");
        }
    }

    let (&source, _) = model.sources().iter().next().unwrap();
    let picture = engine.source(source).unwrap().picture().wait().unwrap();
    assert_eq!((picture.width, picture.height), (1920, 1080));
    assert_eq!(picture.pixels[..3], red);
}

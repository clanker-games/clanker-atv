//! How long the game's frames and steps take in the basin, which no test
//! measures: `cargo run -q --release --example time`. A frame is drawn and
//! rasterized from places all round the ring road, twelve times each, and the
//! least of them kept. With `bmx` after a `--` it is the BMX track, all round its way.

// A clock, to time what is drawn. Nothing here is the game's state.
#![allow(clippy::disallowed_types)]

use std::time::Instant;

use atv::basin::{MIDDLE, shape};
use atv::{Map, Start, Tuning, World, bmx};
use engine::assets::Assets;
use engine::prelude::*;
use engine::rasterize_at;

fn spread(what: &str, mut times: Vec<f64>) {
    times.sort_by(f64::total_cmp);
    let (middle, most) = (times[times.len() / 2], times[times.len() - 1]);
    println!("{what}: median {middle:.2} ms, most {most:.2}");
}

fn main() {
    if cfg!(debug_assertions) {
        println!("a debug build: run with --release for the time a shipped game takes");
    }
    let assets = match Assets::of::<World>() {
        Ok(assets) => assets,
        Err(errors) => panic!("{errors}"),
    };
    let ms = |from: Instant| from.elapsed().as_secs_f64() * 1000.0;
    let on_bmx = std::env::args().any(|word| word == "bmx");
    let tuning = || {
        let start = if on_bmx { Start::Bmx } else { Start::Middle };
        Tuning { start, ..Tuning::default() }
    };
    let (map, middle) = if on_bmx { (Map::Bmx, bmx::track::SIZE * 0.5) } else { (Map::Basin, MIDDLE) };
    let places: Vec<Vec2> = if on_bmx {
        (0..25_u8).map(|at| bmx::track::way(f32::from(at) * 220.0).0).collect()
    } else {
        shape::ring().iter().step_by(7).copied().collect()
    };
    let mut world = World::new(1, tuning());
    let mut frames = Vec::new();
    let mut slowest = (Vec2::ZERO, 0.0);
    for at in &places {
        // Along the road one time, across the whole basin the next.
        for heading in [(middle - *at).angle(), (middle - *at).angle() + 1.6] {
            let place = at.at_height(map.ground(*at).unwrap_or(0.0) + 8.0);
            world.physics.place(0, place, Turn3::about_z(heading));
            let player = world.seats[0].as_mut().expect("the first seat");
            (player.view, player.view_z) = (heading, place.z);
            let mut least = f64::INFINITY;
            for _ in 0..12 {
                let start = Instant::now();
                let mut d = DrawList::new();
                world.draw(&mut d);
                std::hint::black_box(rasterize_at(&d, assets, World::CANVAS_SIZE, Overlay::Off));
                least = least.min(ms(start));
            }
            if frames.iter().all(|&frame| frame < least) {
                slowest = (*at, heading);
            }
            frames.push(least);
        }
    }
    spread("a frame at 640x360", frames);
    println!("the slowest is from {:?}, heading {:.1}", slowest.0, slowest.1);

    let mut world = World::new(1, tuning());
    let gas = Input { up: true, ..Input::NONE };
    let mut events = Vec::new();
    let steps = (0..600).map(|_| {
        let start = Instant::now();
        world.step(&gas, &mut events);
        ms(start)
    });
    spread("a step", steps.collect());
    let start = Instant::now();
    std::hint::black_box(World::new(1, tuning()));
    println!("a new world: {:.1} ms", ms(start));
}

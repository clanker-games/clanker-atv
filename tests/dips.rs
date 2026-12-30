//! Whether a driver sees the basin's small dips and rises before they are on them: the look
//! of the ground, `src/basin/shade.rs`, from behind a vehicle, all over the basin and eight
//! ways round. `cargo test --release --test dips -- --ignored --nocapture measure` prints how
//! light and dark meet at each change of slope, on sand and on the roads.

// What is measured is a picture, and nothing here is the game's state.
#![allow(clippy::disallowed_methods)]

use atv::basin;
use atv::basin::shape::{Ground, Kind};
use atv::{GRADE, LIGHT, TINT, Tuning, World};
use engine::assets::Assets;
use engine::prelude::*;

/// How far ahead a dip has to be seen, in units: a third of a second to a second and a half
/// off at speed.
const AHEAD: (f32, f32) = (70.0, 330.0);

/// The camera of `World::camera_of`, behind a quad there that nothing hides.
fn camera(at: Vec2, way: f32) -> Camera3 {
    let tuning = Tuning::default();
    let long = atv::garage::QUAD.chassis.x;
    let at = at.at_height(basin::ground(at) + 14.0);
    let back = Vec2::from_angle(way) * -(tuning.camera_back + long);
    let from = at + back.at_height(tuning.camera_up + long * 0.3);
    let from = from
        .ground()
        .at_height(from.z.max(basin::ground(from.ground()) + 6.0));
    let ahead = Vec2::from_angle(way) * 20.0;
    Camera3::look(from, at + ahead.at_height(4.0)).angle(tuning.camera_angle)
}

/// The scene of `World::draw_seat`, with no vehicle in the way.
fn draw(camera: Camera3, graded: bool) -> DrawList {
    let horizon = Tuning::default().bg_color;
    let mut d = DrawList::new();
    d.clear(horizon);
    (d.scene(camera)
        .light(LIGHT)
        .soft()
        .baked(basin::shade::STEPS)
        .tint(TINT.0, TINT.1))
    .haze(horizon, 900.0, 3800.0)
    .sky(Color::hex(0x6f_a8_dc), horizon)
    .shadows(220.0);
    basin::draw(&mut d, camera.from, 0);
    d.end_scene();
    if graded {
        d.finish().graded(GRADE);
    }
    d
}

/// How light a color is to the eye, from 0 to 100: CIE L*.
fn lightness(color: Color) -> f64 {
    let part = |c: u8| {
        let c = f64::from(c) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let y = 0.2126 * part(color.r) + 0.7152 * part(color.g) + 0.0722 * part(color.b);
    if y > 0.008_856 {
        116.0 * y.cbrt() - 16.0
    } else {
        903.3 * y
    }
}

/// Whether a place is open sand, or with `on_roads` the middle of a road.
fn open(at: Vec2, on_roads: bool) -> bool {
    let cell = basin::shape::CELL as f32;
    let (i, j) = ((at.x / cell) as usize, (at.y / cell) as usize);
    if at.x < 60.0 || at.y < 60.0 || i > 236 || j > 236 {
        return false;
    }
    let ground = Ground::get();
    let edge = basin::shape::road_edge(at);
    let there = if on_roads {
        edge > 9.0
    } else {
        ground.kind(i, j) == Kind::Sand && edge < -8.0
    };
    there && ground.cliff(at) > 1.2
}

/// Whether nothing of the ground is between two places.
fn sees(from: Vec3, to: Vec3) -> bool {
    (1..40_u8).all(|k| {
        let at = from + (to - from) * (f32::from(k) / 40.0);
        at.z > basin::ground(at.ground())
    })
}

/// How light the ground about a place of a line is in a picture, if all of it shows.
fn seen(frame: &Framebuffer, camera: &Camera3, middle: Vec2, along: Vec2) -> Option<f64> {
    let side = vec2(-along.y, along.x);
    let (mut sum, mut count) = (0.0, 0.0);
    for a in [-7.0, -3.5, 0.0, 3.5, 7.0] {
        for b in [-6.0, -3.0, 0.0, 3.0, 6.0] {
            let at = middle + along * a + side * b;
            let at = at.at_height(basin::ground(at) + 0.3);
            let on = camera.project(at, frame.size())?;
            let (x, y) = (on.x.floor(), on.y.floor());
            let (wide, high) = frame.size();
            if x < 0.0 || y < 0.0 || x >= wide as f32 || y >= high as f32 || !sees(camera.from, at)
            {
                return None;
            }
            sum += lightness(frame.pixel(x as u32, y as u32));
            count += 1.0;
        }
    }
    Some(sum / count)
}

/// A place ahead where one stretch of 20 units meets the next: how much the slope changes
/// there, and how much lighter or darker the second is drawn.
struct Bend {
    slope: f32,
    way: usize,
    contrast: f64,
}

/// What is to be seen from `views` places strewn over the basin.
fn look(views: i32, on_roads: bool, graded: bool) -> Vec<Bend> {
    let assets = Assets::of::<World>().unwrap();
    let mut found = Vec::new();
    for k in 0..views {
        let strewn = |salt| basin::shape::mixed(k, salt, 900);
        let at = vec2(strewn(1), strewn(2)) * 4100.0 + vec2(350.0, 350.0);
        let way = (k % 8) as usize;
        if !open(at, on_roads) {
            continue;
        }
        let along = Vec2::from_angle(way as f32 * std::f32::consts::FRAC_PI_4);
        let camera = camera(at, along.angle());
        let frame = engine::rasterize_at(&draw(camera, graded), assets, (640, 360), Overlay::Off);
        for side in [-50.0, -25.0, 0.0, 25.0, 50.0] {
            let line = at + vec2(-along.y, along.x) * side;
            let mut far = AHEAD.0;
            while far < AHEAD.1 {
                let middle = line + along * far;
                let of = |off: f32| middle + along * off;
                far += 20.0;
                if ![-20.0, 0.0, 20.0]
                    .into_iter()
                    .all(|off| open(of(off), on_roads))
                {
                    continue;
                }
                let high = |off| basin::ground(of(off));
                let slope = ((high(20.0) - 2.0 * high(0.0) + high(-20.0)) / 20.0).abs();
                let light = |off| seen(&frame, &camera, of(off), along);
                if let (Some(one), Some(two)) = (light(-10.0), light(10.0)) {
                    found.push(Bend {
                        slope,
                        way,
                        contrast: (two - one).abs(),
                    });
                }
            }
        }
    }
    found
}

/// The contrast in the middle of those whose slope changes by this much, and how many there are.
fn middle_of(bends: &[Bend], (from, to): (f32, f32), way: Option<usize>) -> (f64, usize) {
    let mut of: Vec<f64> = (bends.iter())
        .filter(|bend| (from..to).contains(&bend.slope) && way.is_none_or(|way| way == bend.way))
        .map(|bend| bend.contrast)
        .collect();
    of.sort_by(f64::total_cmp);
    (of.get(of.len() / 2).copied().unwrap_or(0.0), of.len())
}

const LEVEL: (f32, f32) = (0.0, 0.02);
/// From a bump one feels to one that throws a rider: 8 to 14 cm a meter.
const SMALL: (f32, f32) = (0.08, 0.14);

/// The ground was one flat orange, a bump of it 1.2 of lightness from the ground before it, and
/// 0.3 on a road: a driver was on it before they saw it.
#[test]
fn small_dips_and_rises_are_seen_before_a_driver_is_on_them() {
    for (views, on_roads, least) in [(240, false, 3.0), (2500, true, 2.0)] {
        for graded in [true, false] {
            let bends = look(views, on_roads, graded);
            let (small, count) = middle_of(&bends, SMALL, None);
            let (level, _) = middle_of(&bends, LEVEL, None);
            let said =
                format!("on roads {on_roads}, graded {graded}: {small:.2} over {count} bends");
            assert!(count > 25, "{said}");
            assert!(small > least, "{said}");
            assert!(
                small > level * 2.5,
                "{said}, and level ground has {level:.2}"
            );
        }
    }
}

#[test]
#[ignore = "prints what the ground's look shows, for whoever changes it"]
fn measure() {
    for (views, on_roads) in [(700, false), (6000, true)] {
        let bends = look(views, on_roads, true);
        println!("{}", if on_roads { "roads" } else { "open sand" });
        for slopes in [LEVEL, (0.04, 0.08), SMALL, (0.14, 0.3)] {
            let (middle, count) = middle_of(&bends, slopes, None);
            print!("slope changes by {slopes:?}: {count}, contrast {middle:.2}; by way");
            for way in 0..8 {
                print!(" {:.1}", middle_of(&bends, slopes, Some(way)).0);
            }
            println!();
        }
    }
}

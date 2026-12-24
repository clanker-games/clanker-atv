//! The BMX track: the small map, 152 by 101 meters, fenced round. One lap of
//! four straights of jumps with banked bends between, down from a start hill
//! and back up to it.
//!
//! `track` is its ground. Here is what stands on it, `things`, and what is drawn
//! beyond its fence, which nothing reaches.

use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::OnceLock;

use engine::assets::Assets;
use engine::prelude::*;
use physics::prelude::*;

use crate::{SEATS, World};
use track::SIZE;

pub mod track;

/// The ids of the track's bodies: its ground, its fence's sides, then a body a thing.
pub const GROUND: u32 = 10;
pub const FENCE: u32 = 11;
pub const FIRST_THING: u32 = 15;

/// How far inside the land's edge the fence is, how high, and how thick.
const FENCE_IN: f32 = 12.0;
const FENCE_TALL: f32 = 44.0;
const FENCE_THICK: f32 = 8.0;
/// How long one drawn length of it is.
const PANEL: f32 = 80.0;

/// The gate a lap starts and ends at, and the way it is driven through.
pub const GATE: Vec2 = vec2(350.0, 160.0);

/// The sand beyond the fence.
const SAND: Color = Color::hex(0xcf_9b_62);

/// One thing that stands on the track. All are solid.
#[derive(Clone, Copy, Debug)]
pub struct Thing {
    pub name: &'static str,
    pub pos: Vec3,
    pub turn: f32,
    pub size: f32,
    /// Its own triangles, for what is driven through, or else the hull round it.
    pub exact: bool,
}

/// Everything that stands inside the fence, in the order of its bodies' ids.
pub fn things() -> &'static [Thing] {
    static THINGS: OnceLock<Vec<Thing>> = OnceLock::new();
    THINGS.get_or_init(|| {
        let stands = |name, x, y, turn| {
            let at = vec2(x, y);
            Thing { name, pos: at.at_height(ground(at)), turn, size: 1.0, exact: false }
        };
        let mut all = vec![Thing { exact: true, ..stands("start_gate", GATE.x, GATE.y, 0.0) }];
        // The stand looks north over the last straight, and the lamps in at the middle.
        all.extend([
            stands("bleachers", 640.0, 954.0, -FRAC_PI_2),
            stands("bleachers", 790.0, 954.0, -FRAC_PI_2),
            stands("floodlight", 48.0, 48.0, PI * 0.25),
            stands("floodlight", 1472.0, 48.0, PI * 0.75),
            stands("floodlight", 1472.0, 962.0, -PI * 0.75),
            stands("floodlight", 48.0, 962.0, -PI * 0.25),
        ]);
        // Inside the bends, and between the straights.
        for (x, y) in [(1210.0, 275.0), (390.0, 505.0), (1210.0, 735.0), (266.0, 725.0)] {
            all.push(stands("tyre_stack", x, y, 0.0));
        }
        for (x, y, turn) in [
            (870.0, 277.0, 0.3),
            (900.0, 270.0, 1.9),
            (640.0, 506.0, 0.1),
            (930.0, 503.0, 1.2),
            (560.0, 736.0, 0.2),
            (900.0, 730.0, 2.6),
        ] {
            all.push(stands("hay", x, y, turn));
        }
        // Boards along the top of each bank, which keep who runs wide on it.
        for (at, turn) in track::outsides(44.0) {
            all.push(stands("turn_board", at.x, at.y, turn));
        }
        all
    })
}

fn assets() -> &'static Assets {
    match Assets::of::<World>() {
        Ok(assets) => assets,
        Err(errors) => panic!("{errors}"),
    }
}

/// The ground as the physics has it.
fn land() -> &'static Shape3 {
    static LAND: OnceLock<Shape3> = OnceLock::new();
    LAND.get_or_init(|| Shape3::Heights {
        cell: track::CELL,
        across: track::CORNERS.0 as u32,
        heights: track::heights(),
    })
}

/// How high the ground is at a place, and None off the land.
pub fn height_at(at: Vec2) -> Option<f32> {
    land().height_at(at.x, at.y)
}

/// The same, and 0 off the land.
pub fn ground(at: Vec2) -> f32 {
    height_at(at).unwrap_or(0.0)
}

/// Where whoever rides starts, on the start hill: three beside each other behind the
/// gate, the first in the middle, and three behind them.
pub fn on_the_hill(place: usize) -> (Vec3, Turn3) {
    let across = [0.0, -30.0, 30.0][place % 3];
    let back = if place < 3 { 32.0 } else { 86.0 };
    stood(GATE + vec2(-back, across), 0.0)
}

/// Where the vehicle of a seat stands that no one rides yet: off the way, in a row by
/// the first straight.
pub fn in_the_pits(seat: usize) -> (Vec3, Turn3) {
    stood(vec2(430.0 + 44.0 * (seat % SEATS) as f32, 277.0), -FRAC_PI_2)
}

fn stood(at: Vec2, heading: f32) -> (Vec3, Turn3) {
    (at.at_height(ground(at)), Turn3::about_z(heading))
}

/// The four sides of the fence: each its middle and its size.
fn sides() -> [(Vec3, Vec3); 4] {
    let (wide, deep) = (SIZE.x - FENCE_IN * 2.0, SIZE.y - FENCE_IN * 2.0);
    // Down into the ground, or a wheel finds the edge.
    let (high, tall) = (FENCE_TALL / 2.0 - 5.0, FENCE_TALL + 10.0);
    let side = |x: f32, y: f32, along: Vec2| {
        (vec3(x, y, high), vec3(along.x + FENCE_THICK, along.y + FENCE_THICK, tall))
    };
    [
        side(SIZE.x / 2.0, FENCE_IN, vec2(wide, 0.0)),
        side(SIZE.x / 2.0, SIZE.y - FENCE_IN, vec2(wide, 0.0)),
        side(FENCE_IN, SIZE.y / 2.0, vec2(0.0, deep)),
        side(SIZE.x - FENCE_IN, SIZE.y / 2.0, vec2(0.0, deep)),
    ]
}

/// Puts the track in the physics: its ground, its fence, and a fixed body a thing.
pub fn build(physics: &mut Physics3) {
    physics.add(GROUND, NewBody3::fixed(land().clone(), Vec3::ZERO));
    for (id, (middle, size)) in (FENCE..).zip(sides()) {
        physics.add(id, NewBody3::fixed(Shape3::Box { size }, middle));
    }
    for (id, thing) in (FIRST_THING..).zip(things()) {
        let shape = if thing.exact {
            Shape3::mesh_of(assets(), thing.name, thing.size)
        } else {
            Shape3::hull_of(assets(), thing.name, thing.size)
        };
        physics.add(id, NewBody3::fixed(shape, thing.pos).turn(Turn3::about_z(thing.turn)));
    }
}

/// The ground's solids, each with its place.
fn pieces() -> &'static [(&'static str, Vec3)] {
    static PIECES: OnceLock<Vec<(&'static str, Vec3)>> = OnceLock::new();
    PIECES.get_or_init(|| {
        (assets().meshes())
            .filter_map(|mesh| Some((mesh.name(), track::place_of(mesh.name())?)))
            .collect()
    })
}

/// What stands outside the fence, to be seen from inside it: its solid, place, turn
/// and size.
const BEYOND: &[(&str, f32, f32, f32, f32)] = &[
    ("mesa", 3100.0, -500.0, 0.4, 1.7),
    ("mesa", 3500.0, 1000.0, 2.0, 1.3),
    ("mesa", 800.0, -1900.0, 1.1, 1.8),
    ("mesa", -1900.0, -300.0, 3.0, 1.6),
    ("mesa", -1100.0, 2500.0, 5.0, 1.8),
    ("mesa", 1800.0, 3000.0, 0.9, 1.5),
    ("palm", 1040.0, -40.0, 0.4, 1.3),
    ("palm", 1090.0, -70.0, 2.1, 1.6),
    ("palm", 985.0, -80.0, 4.0, 1.4),
    ("palm", 420.0, -50.0, 1.0, 1.5),
    ("palm", -60.0, 420.0, 2.5, 1.5),
    ("palm", -90.0, 480.0, 5.5, 1.3),
    ("palm", 1600.0, 480.0, 3.6, 1.6),
    ("palm", 1640.0, 540.0, 0.9, 1.3),
    ("palm", 1000.0, 1080.0, 0.2, 1.5),
    ("palm", 340.0, 1070.0, 5.0, 1.4),
    ("saguaro", 200.0, -160.0, 0.5, 1.5),
    ("saguaro", 760.0, -190.0, 2.5, 1.3),
    ("saguaro", 1400.0, -150.0, 1.5, 1.6),
    ("saguaro", 1680.0, 260.0, 0.8, 1.4),
    ("saguaro", 1700.0, 860.0, 4.0, 1.5),
    ("saguaro", -200.0, 160.0, 3.0, 1.4),
    ("saguaro", -180.0, 820.0, 2.0, 1.6),
    ("saguaro", 640.0, 1170.0, 1.0, 1.4),
    ("saguaro", 1250.0, 1150.0, 5.2, 1.5),
];

/// Draws all of it.
pub fn draw(d: &mut DrawList) {
    // Under the ground too, and wide enough to be lost in the haze.
    d.block((SIZE * 0.5).at_height(-2.0), vec3(9000.0, 9000.0, 2.0), SAND)
        .no_shadow()
        .tag("beyond", 0);
    for (index, &(name, place)) in (0..).zip(pieces()) {
        d.solid(name, place).no_shadow().tag("ground", index);
    }
    let (wide, deep) = (SIZE.x - FENCE_IN * 2.0, SIZE.y - FENCE_IN * 2.0);
    for (side, (middle, _)) in (0..).zip(sides()) {
        let (long, turn) = if side < 2 { (wide, 0.0) } else { (deep, FRAC_PI_2) };
        let count = (long / PANEL).round();
        let way = Vec2::from_angle(turn);
        for index in 0..count as u32 {
            let along = (index as f32 + 0.5) / count - 0.5;
            let name = if index % 2 == 0 { "fence_a" } else { "fence_b" };
            d.solid(name, (middle.ground() + way * (along * long)).at_height(0.0))
                .turn(turn)
                .no_shadow()
                .tag("fence", FENCE + side);
        }
    }
    for (id, thing) in (FIRST_THING..).zip(things()) {
        let one = d.solid(thing.name, thing.pos).turn(thing.turn).scale(thing.size);
        // The gate and the stand cast one that is missed, and the rest cost more than they give.
        if matches!(thing.name, "start_gate" | "bleachers" | "hay") {
            one.tag("thing", id);
        } else {
            one.no_shadow().tag("thing", id);
        }
    }
    for (index, &(name, x, y, turn, size)) in (1..).zip(BEYOND) {
        d.solid(name, vec3(x, y, -1.0)).turn(turn).scale(size).no_shadow().tag("beyond", index);
    }
}

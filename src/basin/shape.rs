//! The basin's ground as a function: how high it is at a place, what color a
//! cell of it is, and where its roads go. `assets/basin.land` is written from
//! here by `cargo run -q --example land`, and a test holds the file to it.

use std::fmt::Write as _;
use std::sync::OnceLock;

use engine::prelude::*;

use super::{BASIN, MIDDLE, THINGS};

/// The land's cells: how wide one is, and how many a side.
pub const CELL: i32 = 20;
pub const CELLS: i32 = 240;

/// The walls: how far their foot is from the land's edge, give or take how
/// much, and how high the first cliff is and the second behind it.
const WALL_FOOT: f32 = 330.0;
const WALL_WANDERS: f32 = 60.0;
const WALL_FIRST: f32 = 150.0;
const WALL_SECOND: f32 = 130.0;

/// The hill in the middle: its top's reach and height, and its four ways up,
/// north, east, south and west: where each comes to the ground and half its width.
pub const HILL_TOP: f32 = 220.0;
pub const HILL_HEIGHT: f32 = 70.0;
pub const HILL_FOOT: f32 = 640.0;
const HILL_WAY: f32 = 70.0;

/// The canyon: how deep, half its floor, and how far its sides take to rise.
pub const CANYON_DEEP: f32 = 90.0;
pub const CANYON_FLOOR: f32 = 62.0;
const CANYON_SIDE: f32 = 26.0;

/// The canyon's floor, from by the hill, under the bridge, to the stunt park:
/// each place with how deep it is there.
pub const CANYON: [(Vec2, f32); 8] = [
    (vec2(2790.0, 2020.0), 0.0),
    (vec2(3130.0, 1635.0), CANYON_DEEP),
    (vec2(3250.0, 1500.0), CANYON_DEEP),
    (vec2(3500.0, 1250.0), CANYON_DEEP),
    (vec2(3800.0, 900.0), CANYON_DEEP),
    (vec2(3680.0, 590.0), CANYON_DEEP),
    (vec2(3480.0, 560.0), CANYON_DEEP),
    (vec2(2960.0, 570.0), 0.0),
];
/// Its third way out, in the east.
pub const CANYON_EAST: [(Vec2, f32); 3] = [
    (vec2(3800.0, 900.0), CANYON_DEEP),
    (vec2(3920.0, 1040.0), CANYON_DEEP),
    (vec2(4130.0, 1520.0), 0.0),
];

/// The ring road, clockwise from the north. It is bent smooth through these.
/// It crosses the canyon's bridge, and the town's street is a part of it.
const RING: [Vec2; 22] = [
    vec2(2400.0, 1000.0),
    vec2(2700.0, 955.0),
    vec2(2936.0, 1000.0),
    vec2(3130.0, 1130.0),
    vec2(3290.0, 1290.0),
    vec2(3460.0, 1460.0),
    vec2(3620.0, 1620.0),
    vec2(3785.0, 1900.0),
    vec2(3850.0, 2400.0),
    vec2(3760.0, 2850.0),
    vec2(3605.0, 3110.0),
    vec2(3553.0, 3350.0),
    vec2(3520.0, 3590.0),
    vec2(3290.0, 3830.0),
    vec2(2850.0, 3850.0),
    vec2(2400.0, 3780.0),
    vec2(1700.0, 3700.0),
    vec2(1150.0, 3400.0),
    vec2(930.0, 2900.0),
    vec2(950.0, 2400.0),
    vec2(1050.0, 1700.0),
    vec2(1600.0, 1240.0),
];
/// Half a road's width.
pub const ROAD: f32 = 42.0;

/// Rocks with sheer sides that break up the open ground: a place, a reach and
/// a height.
pub const BUTTES: [(Vec2, f32, f32); 12] = [
    (vec2(1480.0, 1760.0), 110.0, 70.0),
    (vec2(1990.0, 1560.0), 80.0, 50.0),
    (vec2(1330.0, 2170.0), 70.0, 45.0),
    (vec2(2760.0, 1500.0), 90.0, 60.0),
    (vec2(3380.0, 2030.0), 100.0, 65.0),
    (vec2(3300.0, 2640.0), 120.0, 75.0),
    (vec2(2860.0, 3010.0), 80.0, 50.0),
    (vec2(2980.0, 3480.0), 100.0, 60.0),
    (vec2(2030.0, 3080.0), 90.0, 55.0),
    (vec2(1430.0, 2680.0), 80.0, 50.0),
    (vec2(4150.0, 2450.0), 90.0, 70.0),
    (vec2(640.0, 1850.0), 90.0, 60.0),
];

/// Heaps of what the mine dug out, to drive over: a place, a reach, a height.
pub const HEAPS: [(Vec2, f32, f32); 7] = [
    (vec2(2090.0, 4200.0), 110.0, 34.0),
    (vec2(2400.0, 4010.0), 90.0, 26.0),
    (vec2(2660.0, 4240.0), 110.0, 34.0),
    (vec2(2860.0, 4070.0), 100.0, 30.0),
    (vec2(1830.0, 4040.0), 110.0, 32.0),
    (vec2(2130.0, 3500.0), 120.0, 36.0),
    (vec2(2660.0, 3520.0), 120.0, 36.0),
];

/// Ground kept level whatever stands on it: the stunt park and the town. Each
/// is its least corner and its greatest.
const LEVEL: [(Vec2, Vec2); 2] = [
    (vec2(400.0, 420.0), vec2(2560.0, 1090.0)),
    (vec2(3260.0, 3080.0), vec2(3900.0, 3900.0)),
];

/// 0 at or below `from`, 1 at or above `to`, and eased between.
fn ease(from: f32, to: f32, at: f32) -> f32 {
    let share = ((at - from) / (to - from)).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// A number from 0 to 1 of two whole ones, the same on every machine.
fn mixed(a: i32, b: i32, salt: u32) -> f32 {
    let mut h = (a as u32)
        .wrapping_mul(0x9e37_79b1)
        .wrapping_add((b as u32).wrapping_mul(0x85eb_ca77))
        .wrapping_add(salt.wrapping_mul(0xc2b2_ae3d));
    h ^= h >> 15;
    h = h.wrapping_mul(0x2c1b_3c6d);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297a_2d39);
    h ^= h >> 15;
    (h >> 8) as f32 / 16_777_216.0
}

/// Smooth hills and hollows from 0 to 1, about `wide` from one to the next.
fn rolling(at: Vec2, wide: f32, salt: u32) -> f32 {
    let (x, y) = (at.x / wide, at.y / wide);
    let (a, b) = (x.floor(), y.floor());
    let (u, v) = (ease(0.0, 1.0, x - a), ease(0.0, 1.0, y - b));
    let (a, b) = (a as i32, b as i32);
    let row = |b: i32| mixed(a, b, salt) * (1.0 - u) + mixed(a + 1, b, salt) * u;
    row(b) * (1.0 - v) + row(b + 1) * v
}

/// How far `at` is from the line between two places, and how far along it.
fn off_line(at: Vec2, from: Vec2, to: Vec2) -> (f32, f32) {
    let line = to - from;
    let share = ((at - from).dot(line) / line.dot(line)).clamp(0.0, 1.0);
    (at.distance(from + line * share), share)
}

/// The ring road as short straight pieces, its first place again at the end.
pub fn ring() -> &'static [Vec2] {
    static ROAD: OnceLock<Vec<Vec2>> = OnceLock::new();
    ROAD.get_or_init(|| {
        const PARTS: usize = 8;
        let count = RING.len();
        let mut road = Vec::new();
        for index in 0..count {
            let [a, b, c, d] = [count - 1, 0, 1, 2].map(|step| RING[(index + step) % count]);
            for part in 0..PARTS {
                let t = part as f32 / PARTS as f32;
                let bend = (b * 2.0)
                    + (c - a) * t
                    + (a * 2.0 - b * 5.0 + c * 4.0 - d) * (t * t)
                    + (b * 3.0 - a - c * 3.0 + d) * (t * t * t);
                road.push(bend * 0.5);
            }
        }
        road.push(RING[0]);
        road
    })
}

/// The four roads from the hill's top to the ring: north, east, south, west.
pub fn spokes() -> [(Vec2, Vec2); 4] {
    [RING[0], RING[8], RING[15], RING[19]].map(|end| (MIDDLE, end))
}

/// How far `at` is from the middle of the nearest road.
pub fn off_road(at: Vec2) -> f32 {
    let ring = ring().windows(2).map(|pair| (pair[0], pair[1]));
    ring.chain(spokes())
        .map(|(from, to)| off_line(at, from, to).0)
        .fold(f32::INFINITY, f32::min)
}

/// How far a place is inside the walls' foot, less than 0 on them.
pub fn inside_walls(at: Vec2) -> f32 {
    let edge = at.x.min(at.y).min(BASIN - at.x).min(BASIN - at.y);
    let wander = (rolling(at, 420.0, 5) - 0.5) * 1.4 + (rolling(at, 130.0, 6) - 0.5) * 0.6;
    edge - WALL_FOOT - WALL_WANDERS * wander
}

fn walls(at: Vec2) -> f32 {
    let inside = inside_walls(at);
    if inside > 0.0 {
        return 0.0;
    }
    let second = if inside < -90.0 { WALL_SECOND } else { 0.0 };
    WALL_FIRST + second + rolling(at, 300.0, 7) * 40.0
}

/// The hill's height, and nothing off it. Its sides are sheer but for the ways up.
fn hill(at: Vec2) -> f32 {
    let from = at - MIDDLE;
    let far = from.length();
    if far <= HILL_TOP {
        return HILL_HEIGHT;
    }
    let on_a_way = spokes().iter().any(|&(from, to)| off_line(at, from, to).0 < HILL_WAY);
    if on_a_way { HILL_HEIGHT * (1.0 - ease(HILL_TOP - 40.0, HILL_FOOT, far)) } else { 0.0 }
}

/// How far down the canyon cuts.
fn canyon(at: Vec2) -> f32 {
    let mut cut = 0.0_f32;
    for path in [&CANYON[..], &CANYON_EAST[..]] {
        for pair in path.windows(2) {
            let ((from, deep), (to, deeper)) = (pair[0], pair[1]);
            let (off, share) = off_line(at, from, to);
            // It eases down and up, or a long vehicle scrapes at the foot.
            let floor = deep + (deeper - deep) * ease(0.0, 1.0, share);
            cut = cut.max(floor * (1.0 - ease(CANYON_FLOOR, CANYON_FLOOR + CANYON_SIDE, off)));
        }
    }
    cut
}

/// How much of the wild ground's rise and fall a place keeps: none where a
/// thing stands, on the hill, or by the canyon, and all of it `over` units off.
fn wild(at: Vec2, over: f32) -> f32 {
    let mut keeps = ease(HILL_TOP, HILL_TOP + over, at.distance(MIDDLE));
    for thing in THINGS {
        keeps = keeps.min(ease(thing.level, thing.level + over, at.distance(thing.at)));
    }
    for (least, most) in LEVEL {
        let off = vec2(
            (least.x - at.x).max(at.x - most.x).max(0.0),
            (least.y - at.y).max(at.y - most.y).max(0.0),
        );
        keeps = keeps.min(ease(0.0, over, off.length()));
    }
    for path in [&CANYON[..], &CANYON_EAST[..]] {
        for pair in path.windows(2) {
            let off = off_line(at, pair[0].0, pair[1].0).0;
            keeps = keeps.min(ease(CANYON_FLOOR + CANYON_SIDE, CANYON_FLOOR + CANYON_SIDE + over, off));
        }
    }
    keeps
}

/// How high the ground is at a place, before it is made whole.
fn height(at: Vec2) -> f32 {
    // The long swells the roads go over fade slowly: a crest much shorter than
    // this throws a vehicle at speed off the road.
    let swells = wild(at, 400.0);
    let rough = wild(at, 120.0) * ease(ROAD, ROAD + 90.0, off_road(at));
    // Dunes in the south-west, and little rises elsewhere.
    let dunes = ease(2300.0, 1500.0, at.x).min(ease(2500.0, 2900.0, at.y));
    let mut high = swells * rolling(at, 520.0, 1) * 30.0;
    high += rough * rolling(at, 170.0, 2) * (7.0 + 34.0 * dunes);
    for (middle, reach, tall) in HEAPS {
        high += tall * (1.0 - ease(0.0, reach, at.distance(middle)));
    }
    for (middle, reach, tall) in BUTTES {
        let ragged = reach * (0.8 + 0.4 * rolling(at, 70.0, 3));
        if at.distance(middle) < ragged {
            high += tall + 8.0 * rolling(at, 60.0, 4);
        }
    }
    high + hill(at) + walls(at) - canyon(at)
}

/// The height of every corner, row by row.
fn corners() -> Vec<i32> {
    let place = |j, i| vec2((i * CELL) as f32, (j * CELL) as f32);
    (0..=CELLS)
        .flat_map(|j| (0..=CELLS).map(move |i| height(place(j, i)).round() as i32))
        .collect()
}

/// A cell's color: rock where it is steep or stands high, a road's packed
/// dirt, and sand with paler drifts on it.
fn key(at: Vec2, corners: [i32; 4]) -> char {
    let low = corners.into_iter().fold(i32::MAX, i32::min);
    let high = corners.into_iter().fold(i32::MIN, i32::max);
    let near = |by: f32| {
        (BUTTES.iter()).any(|&(middle, reach, _)| at.distance(middle) < reach * 1.1 + by)
    };
    // The walls' tops and a strip along the foot of every cliff are the cliff's
    // color: far off, where the ground is drawn with fewer corners, a triangle
    // reaches from the strip up the cliff, and sand would show as teeth in it.
    if high - low > 24 || inside_walls(at) < 60.0 {
        return if low < -20 { 'L' } else { 'M' };
    }
    if off_road(at) < ROAD && low > -20 {
        return 'b';
    }
    if near(30.0) {
        return if low > 38 { 'N' } else { 'M' };
    }
    if rolling(at, 90.0, 8) * 0.7 + rolling(at, 40.0, 9) * 0.3 > 0.62 { 'd' } else { 'c' }
}

/// `basin.land`, the whole file.
pub fn land_file() -> String {
    let corners = corners();
    let across = CELLS as usize + 1;
    let mut text = String::from(
        "# The basin, written by `cargo run -q --example land` from src/basin/shape.rs.\n\
         # Change that, not this file.\n",
    );
    let _ = write!(text, "land basin\ncell {CELL}\nheights {across} {across}\n");
    for row in corners.chunks(across) {
        let row: Vec<String> = row.iter().map(i32::to_string).collect();
        let _ = writeln!(text, "{}", row.join(" "));
    }
    text.push_str("keys\n");
    for j in 0..CELLS as usize {
        for i in 0..CELLS as usize {
            let first = j * across + i;
            let at = vec2(i as f32 + 0.5, j as f32 + 0.5) * CELL as f32;
            let four = [first, first + 1, first + across, first + across + 1];
            text.push(key(at, four.map(|corner| corners[corner])));
        }
        text.push('\n');
    }
    text
}

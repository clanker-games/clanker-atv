//! The basin's ground as a function: how high it is at a place, what color a
//! cell of it is, and where its roads go. `assets/basin.land` is written from
//! here by `cargo run -q --example land`, and a test holds the file to it.

use std::fmt::Write as _;
use std::sync::OnceLock;

use engine::prelude::*;

use super::{BASIN, MIDDLE, THINGS, hills};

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
pub const HILL_WAY: f32 = 70.0;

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
/// a height. Three have a way over them, a jump of `hills`.
pub const BUTTES: [(Vec2, f32, f32); 12] = [
    (vec2(1490.0, 1760.0), 110.0, 70.0),
    (vec2(1990.0, 1560.0), 80.0, 50.0),
    (vec2(1330.0, 2170.0), 70.0, 45.0),
    (vec2(2640.0, 1290.0), 90.0, 60.0),
    (vec2(3480.0, 2190.0), 100.0, 65.0),
    (vec2(3380.0, 2640.0), 120.0, 56.0),
    (vec2(3010.0, 3080.0), 80.0, 50.0),
    (vec2(2980.0, 3480.0), 100.0, 60.0),
    (vec2(2030.0, 3080.0), 90.0, 55.0),
    (vec2(1430.0, 2680.0), 80.0, 50.0),
    (vec2(4158.0, 2450.0), 80.0, 70.0),
    (vec2(640.0, 1860.0), 90.0, 60.0),
];

/// Heaps of what the mine dug out, to drive over: a place, a reach, a height.
pub const HEAPS: [(Vec2, f32, f32); 7] = [
    (vec2(2090.0, 4200.0), 110.0, 34.0),
    (vec2(2400.0, 4010.0), 90.0, 26.0),
    (vec2(2660.0, 4240.0), 110.0, 34.0),
    (vec2(2500.0, 4290.0), 100.0, 30.0),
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
pub fn ease(from: f32, to: f32, at: f32) -> f32 {
    let share = ((at - from) / (to - from)).clamp(0.0, 1.0);
    share * share * (3.0 - 2.0 * share)
}

/// A number from 0 to 1 of two whole ones, the same on every machine.
pub fn mixed(a: i32, b: i32, salt: u32) -> f32 {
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
pub fn rolling(at: Vec2, wide: f32, salt: u32) -> f32 {
    let (x, y) = (at.x / wide, at.y / wide);
    let (a, b) = (x.floor(), y.floor());
    let (u, v) = (ease(0.0, 1.0, x - a), ease(0.0, 1.0, y - b));
    let (a, b) = (a as i32, b as i32);
    let row = |b: i32| mixed(a, b, salt) * (1.0 - u) + mixed(a + 1, b, salt) * u;
    row(b) * (1.0 - v) + row(b + 1) * v
}

/// The way square to two others, as long as the four-sided shape they span is large.
pub fn across(b: Vec3, c: Vec3) -> Vec3 {
    vec3(
        b.y * c.z - b.z * c.y,
        b.z * c.x - b.x * c.z,
        b.x * c.y - b.y * c.x,
    )
}

/// The same way, one unit long.
pub fn unit(way: Vec3) -> Vec3 {
    way * (1.0 / way.length().max(1e-6))
}

/// How far `at` is from the line between two places, and how far along it.
pub fn off_line(at: Vec2, from: Vec2, to: Vec2) -> (f32, f32) {
    let line = to - from;
    let share = ((at - from).dot(line) / line.dot(line)).clamp(0.0, 1.0);
    (at.distance(from + line * share), share)
}

/// A way bent smooth through places, as short straight pieces. One that is closed ends
/// where it begins.
pub fn bent(places: &[Vec2], closed: bool) -> Vec<Vec2> {
    const PARTS: usize = 8;
    let count = places.len();
    // The place `step` before or after the one before `index`.
    let place = |index: usize, step: usize| {
        if closed {
            places[(index + count - 1 + step) % count]
        } else {
            places[(index + step).saturating_sub(1).min(count - 1)]
        }
    };
    let mut way = Vec::new();
    for index in 0..if closed { count } else { count - 1 } {
        let [a, b, c, d] = [0, 1, 2, 3].map(|step| place(index, step));
        for part in 0..PARTS {
            let t = part as f32 / PARTS as f32;
            let bend = (b * 2.0)
                + (c - a) * t
                + (a * 2.0 - b * 5.0 + c * 4.0 - d) * (t * t)
                + (b * 3.0 - a - c * 3.0 + d) * (t * t * t);
            way.push(bend * 0.5);
        }
    }
    way.push(places[if closed { 0 } else { count - 1 }]);
    way
}

/// The ring road as short straight pieces, its first place again at the end.
pub fn ring() -> &'static [Vec2] {
    static ROAD: OnceLock<Vec<Vec2>> = OnceLock::new();
    ROAD.get_or_init(|| bent(&RING, true))
}

/// The four roads from the hill's top to the ring: north, east, south, west.
pub fn spokes() -> [(Vec2, Vec2); 4] {
    [RING[0], RING[8], RING[15], RING[19]].map(|end| (MIDDLE, end))
}

/// How far `at` is from a line of straight pieces: less than 0 to its left, as one goes along it.
pub fn beside(at: Vec2, way: &[Vec2]) -> f32 {
    let mut best = f32::INFINITY;
    for pair in way.windows(2) {
        let off = off_line(at, pair[0], pair[1]).0;
        if off < best.abs() {
            let (line, to) = (pair[1] - pair[0], at - pair[0]);
            best = if line.x * to.y - line.y * to.x < 0.0 {
                -off
            } else {
                off
            };
        }
    }
    best
}

/// How far `at` is from a way of straight pieces.
pub fn off_way(at: Vec2, way: &[Vec2]) -> f32 {
    (way.windows(2))
        .map(|pair| off_line(at, pair[0], pair[1]).0)
        .fold(f32::INFINITY, f32::min)
}

/// How far `at` is from the middle of the nearest road. The dirt track is one too, and as
/// it is less wide, its middle is as much further off.
pub fn off_road(at: Vec2) -> f32 {
    let track = off_way(at, hills::track()) + (ROAD - hills::TRACK_HALF);
    off_way(at, ring()).min(off_spokes(at)).min(track)
}

/// How far `at` is from the middle of the nearest of the hill's four roads.
pub fn off_spokes(at: Vec2) -> f32 {
    (spokes().iter())
        .map(|&(from, to)| off_line(at, from, to).0)
        .fold(f32::INFINITY, f32::min)
}

/// 0 on a road and by it, and 1 from `over` units beyond its side.
pub fn beyond_road(at: Vec2, over: f32) -> f32 {
    ease(ROAD + 8.0, ROAD + 8.0 + over, off_road(at))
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
    let on_a_way = spokes()
        .iter()
        .any(|&(from, to)| off_line(at, from, to).0 < HILL_WAY);
    if on_a_way {
        HILL_HEIGHT * (1.0 - ease(HILL_TOP - 40.0, HILL_FOOT, far))
    } else {
        0.0
    }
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

/// How much a place is of the canyon's sides, from 0 to 1, where it is deep and where it
/// starts.
fn canyon_side(at: Vec2) -> f32 {
    let mut most = 0.0_f32;
    for path in [&CANYON[..], &CANYON_EAST[..]] {
        for pair in path.windows(2) {
            let ((from, deep), (to, deeper)) = (pair[0], pair[1]);
            let (off, share) = off_line(at, from, to);
            let floor = deep + (deeper - deep) * ease(0.0, 1.0, share);
            let by = ease(CANYON_FLOOR - 50.0, CANYON_FLOOR, off)
                * ease(
                    CANYON_FLOOR + CANYON_SIDE + 45.0,
                    CANYON_FLOOR + CANYON_SIDE,
                    off,
                );
            most = most.max(by * ease(1.0, 9.0, floor));
        }
    }
    most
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
            keeps = keeps.min(ease(
                CANYON_FLOOR + CANYON_SIDE,
                CANYON_FLOOR + CANYON_SIDE + over,
                off,
            ));
        }
    }
    keeps
}

/// How far a butte of a reach goes toward `at`.
fn ragged(at: Vec2, reach: f32) -> f32 {
    reach * (0.8 + 0.4 * rolling(at, 70.0, 3))
}

/// How high the ground is at a place, before it is made whole, `ridden` of it by `hills`.
fn height(at: Vec2, ridden: f32) -> f32 {
    // The long swells the roads go over fade slowly: a crest much shorter than
    // this throws a vehicle at speed off the road. They are less on it than beside it.
    let swells = wild(at, 400.0) * (0.6 + 0.4 * beyond_road(at, 300.0));
    let rough = wild(at, 120.0) * ease(ROAD, ROAD + 90.0, off_road(at)) * (1.0 - hills::runs(at));
    // Little by a road, for who runs wide of it, and more beyond.
    let rises = 7.0 + 5.0 * beyond_road(at, 240.0);
    // Dunes in the south-west, and little rises elsewhere.
    let dunes = ease(2300.0, 1500.0, at.x).min(ease(2500.0, 2900.0, at.y));
    let mut high = swells * rolling(at, 520.0, 1) * 30.0;
    high += rough * rolling(at, 170.0, 2) * (rises + (41.0 - rises) * dunes);
    for (middle, reach, tall) in HEAPS {
        high += tall * (1.0 - ease(0.0, reach, at.distance(middle)));
    }
    let mut butte = 0.0;
    for (middle, reach, tall) in BUTTES {
        if at.distance(middle) < ragged(at, reach) {
            butte = tall + 8.0 * rolling(at, 60.0, 4);
        }
    }
    // None of it hangs into the canyon.
    let cut = canyon(at);
    let ridden = ridden * (1.0 - ease(15.0, 50.0, cut));
    // A jump may go up one side of a butte and over it, or lie against the hill.
    high + ridden.max(butte).max(hill(at)) + walls(at) - cut
}

/// What a cell of the ground is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Sand,
    Road,
    /// Level rock: the walls' tops and the buttes'.
    Rock,
    /// Too steep to climb.
    Cliff,
}

impl Kind {
    /// Its palette key.
    pub fn key(self) -> char {
        match self {
            // A road's dirt is the sand's own color, lowered, so it takes the light alike.
            Kind::Sand | Kind::Road => 'd',
            Kind::Rock => 'N',
            Kind::Cliff => 'M',
        }
    }

    /// Its key's place along its ramp.
    pub fn place(self) -> u8 {
        match self {
            Kind::Cliff => 2,
            Kind::Sand | Kind::Road | Kind::Rock => 3,
        }
    }

    pub fn is_rock(self) -> bool {
        matches!(self, Kind::Rock | Kind::Cliff)
    }
}

/// How far inside a road's edge a place is, less than 0 off the road. The edge
/// wanders a little, as wheels leave it.
pub fn road_edge(at: Vec2) -> f32 {
    ROAD + (rolling(at, 90.0, 23) - 0.5) * 9.0 - off_road(at)
}

/// The ground worked out once: what its look is made from.
pub struct Ground {
    /// Each corner's height before it is made whole, and as the file has it.
    fine: Vec<f32>,
    whole: Vec<i32>,
    /// How much higher a corner is than the ground round it.
    above: Vec<f32>,
    /// How far a corner is from the nearest cliff, in the reaches of its rubble.
    cliff: Vec<f32>,
    /// How much a corner is of a cliff's foot, from 0 to 1, with no corner far from the next.
    foot: Vec<f32>,
    /// The lowest and the highest ground within two cells of a corner.
    low: Vec<f32>,
    high: Vec<f32>,
    /// 1 at a corner a cliff falls from, with none that rises from it, else 0.
    crest: Vec<f32>,
    kinds: Vec<Kind>,
    /// Which buttress a cell of a cliff is part of.
    parts: Vec<u32>,
    /// The way down each buttress, all its cells together, and its share from 0 to 1
    /// of what tells it from the next.
    pub buttresses: Vec<(Vec2, f32)>,
    /// The way out of the ground at a corner, the mean of the triangles that meet there.
    out: [Vec<f32>; 3],
}

/// About how wide a buttress is in the walls, in a butte, and elsewhere.
const BUTTRESS: (f32, f32, f32) = (190.0, 75.0, 130.0);
/// About how wide one of the upright faces of a buttress is.
const FACET: f32 = 58.0;

const SIDE: usize = CELLS as usize + 1;

/// Each corner's number, the mean of it and those round it.
fn blurred(of: &[f32]) -> Vec<f32> {
    (0..SIDE * SIDE)
        .map(|at| {
            let (i, j) = (at % SIDE, at / SIDE);
            let (mut sum, mut count) = (0.0, 0.0);
            for b in j.saturating_sub(1)..(j + 2).min(SIDE) {
                for a in i.saturating_sub(1)..(i + 2).min(SIDE) {
                    sum += of[b * SIDE + a];
                    count += 1.0;
                }
            }
            sum / count
        })
        .collect()
}

/// The most the ground rises from a corner to the next and is a bank, not a cliff.
const BANK: f32 = 14.0;
/// A cell whose corners differ by more than this is a cliff.
const SHEER: i32 = 24;

impl Ground {
    pub fn get() -> &'static Ground {
        static GROUND: OnceLock<Ground> = OnceLock::new();
        GROUND.get_or_init(Ground::new)
    }

    fn new() -> Ground {
        let place = |i: usize, j: usize| vec2(i as f32, j as f32) * CELL as f32;
        let ridden = hills::heights();
        let fine: Vec<f32> = (0..SIDE * SIDE)
            .map(|at| height(place(at % SIDE, at / SIDE), ridden[at]))
            .collect();
        let whole: Vec<i32> = fine.iter().map(|high| high.round() as i32).collect();
        let cells = CELLS as usize;
        let four = |i: usize, j: usize| {
            [(0, 0), (1, 0), (0, 1), (1, 1)].map(|(a, b)| whole[(j + b) * SIDE + i + a])
        };
        let span = |four: [i32; 4]| {
            let low = four.into_iter().fold(i32::MAX, i32::min);
            (low, four.into_iter().fold(i32::MIN, i32::max) - low)
        };
        let sheer = |i: usize, j: usize| span(four(i, j)).1 > SHEER;
        // How far each corner is from a sheer cell, out to eight cells.
        let mut far = vec![f32::INFINITY; SIDE * SIDE];
        for j in 0..cells {
            for i in 0..cells {
                if !sheer(i, j) {
                    continue;
                }
                for b in j.saturating_sub(8)..(j + 10).min(SIDE) {
                    for a in i.saturating_sub(8)..(i + 10).min(SIDE) {
                        let dx = i.saturating_sub(a).max(a.saturating_sub(i + 1)) as f32;
                        let dy = j.saturating_sub(b).max(b.saturating_sub(j + 1)) as f32;
                        let off = vec2(dx, dy).length() * CELL as f32;
                        far[b * SIDE + a] = far[b * SIDE + a].min(off);
                    }
                }
            }
        }
        // The lowest ground within three cells: far lower at the top of a cliff.
        let low = |at: usize| {
            let (i, j) = (at % SIDE, at / SIDE);
            let rows = j.saturating_sub(3)..(j + 4).min(SIDE);
            rows.flat_map(|b| (i.saturating_sub(3)..(i + 4).min(SIDE)).map(move |a| (a, b)))
                .map(|(a, b)| fine[b * SIDE + a])
                .fold(f32::INFINITY, f32::min)
        };
        let cliff: Vec<f32> = (0..SIDE * SIDE)
            .map(|at| {
                let place = place(at % SIDE, at / SIDE);
                let reach =
                    16.0 + 44.0 * rolling(place, 95.0, 21) + 14.0 * rolling(place, 37.0, 22);
                // Less of it lies on the canyon's floor, and at the top of a cliff.
                let lies = if fine[at] < -30.0 {
                    0.6
                } else if low(at) < fine[at] - 24.0 {
                    0.45
                } else {
                    1.0
                };
                (far[at] / (reach * lies)).min(9.0)
            })
            .collect();
        let above = (0..SIDE * SIDE)
            .map(|at| {
                let (i, j) = (at % SIDE, at / SIDE);
                let (mut sum, mut count) = (0.0, 0.0);
                for b in (0..=8).map(|b| (j + b).saturating_sub(4).min(SIDE - 1)) {
                    for a in (0..=8).map(|a| (i + a).saturating_sub(4).min(SIDE - 1)) {
                        sum += fine[b * SIDE + a].clamp(fine[at] - 20.0, fine[at] + 20.0);
                        count += 1.0;
                    }
                }
                fine[at] - sum / count
            })
            .collect();
        // Soft from corner to corner, or the cells along a slanting cliff are light and
        // dark by turns. There is less of it at a cliff's top than at its foot.
        let mut foot: Vec<f32> = (0..SIDE * SIDE)
            .map(|at| {
                let top = low(at) < fine[at] - 24.0;
                let foot = (1.0 - ease(0.0, 1.5, cliff[at])) * if top { 0.25 } else { 1.0 };
                foot.max(0.7 * canyon_side(place(at % SIDE, at / SIDE)))
            })
            .collect();
        for _ in 0..3 {
            foot = blurred(&foot);
        }
        // What is over the cliff has none of it from below, or the brow of a hill is dark tiles.
        for (at, foot) in foot.iter_mut().enumerate() {
            if low(at) < fine[at] - 24.0 {
                *foot = foot.min(0.15);
            }
        }
        let near = |at: usize, reach: usize, pick: fn(f32, f32) -> f32| {
            let (i, j) = (at % SIDE, at / SIDE);
            let rows = j.saturating_sub(reach)..(j + reach + 1).min(SIDE);
            rows.flat_map(|b| {
                (i.saturating_sub(reach)..(i + reach + 1).min(SIDE)).map(move |a| (a, b))
            })
            .map(|(a, b)| whole[b * SIDE + a] as f32)
            .fold(whole[at] as f32, pick)
        };
        let crest = (0..SIDE * SIDE)
            .map(|at| {
                let (i, j) = (at % SIDE, at / SIDE);
                // Half way up a side there is more of it over the corner.
                if near(at, 1, f32::max) > whole[at] as f32 + 9.0 {
                    return 0.0;
                }
                let mut falls = false;
                for b in j.saturating_sub(1)..(j + 1).min(cells) {
                    for a in i.saturating_sub(1)..(i + 1).min(cells) {
                        let (low, tall) = span(four(a, b));
                        if tall > SHEER {
                            if (whole[at] - low) * 2 < tall {
                                return 0.0;
                            }
                            falls = true;
                        }
                    }
                }
                f32::from(u8::from(falls))
            })
            .collect();
        // Smooth too: what is cut by them is a line that goes on from cell to cell.
        let mut low: Vec<f32> = (0..SIDE * SIDE).map(|at| near(at, 2, f32::min)).collect();
        let mut high: Vec<f32> = (0..SIDE * SIDE).map(|at| near(at, 2, f32::max)).collect();
        for _ in 0..2 {
            (low, high) = (blurred(&low), blurred(&high));
        }
        let mut ground = Ground {
            fine,
            whole,
            above,
            cliff,
            foot,
            low,
            high,
            crest,
            kinds: Vec::new(),
            parts: Vec::new(),
            buttresses: Vec::new(),
            out: [Vec::new(), Vec::new(), Vec::new()],
        };
        let mut kinds = Vec::with_capacity(cells * cells);
        for j in 0..cells {
            for i in 0..cells {
                let at = place(i, j) + vec2(0.5, 0.5) * CELL as f32;
                let (low, tall) = span(
                    [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .map(|(a, b)| ground.whole[(j + b) * SIDE + i + a]),
                );
                kinds.push(if tall > SHEER {
                    Kind::Cliff
                } else if inside_walls(at) < 0.0 {
                    Kind::Rock
                } else if off_road(at) < ROAD && low > -20 {
                    Kind::Road
                } else if on_a_butte(at) {
                    Kind::Rock
                } else {
                    Kind::Sand
                });
            }
        }
        ground.kinds = kinds;
        ground.part_cliffs();
        ground
    }

    /// Groups the cells of the cliffs into buttresses: those that touch and are nearest one
    /// of the places strewn over the land, far apart or near by turns.
    fn part_cliffs(&mut self) {
        let cells = CELLS as usize;
        let nearest = |i: usize, j: usize| {
            let at = vec2(i as f32 + 0.5, j as f32 + 0.5) * CELL as f32;
            let wide = if inside_walls(at) < 60.0 {
                BUTTRESS.0
            } else if by_a_butte(at) {
                BUTTRESS.1
            } else {
                BUTTRESS.2
            };
            let (a, b) = ((at.x / wide).floor() as i32, (at.y / wide).floor() as i32);
            let mut best = (f32::INFINITY, 0, 0);
            for b in b - 2..=b + 2 {
                for a in a - 2..=a + 2 {
                    let place = vec2(a as f32 + mixed(a, b, 61), b as f32 + mixed(a, b, 62)) * wide;
                    let off = at.distance(place);
                    if off < best.0 {
                        best = (off, a, b);
                    }
                }
            }
            // The walls' second cliff is not of a part with the first.
            (best.1, best.2, self.low[j * SIDE + i] > 100.0)
        };
        const NONE: u32 = u32::MAX;
        let mut parts = vec![NONE; cells * cells];
        let mut groups: Vec<Vec<usize>> = Vec::new();
        let round = |at: usize| {
            let (i, j) = (at % cells, at / cells);
            (j.saturating_sub(1)..(j + 2).min(cells)).flat_map(move |b| {
                (i.saturating_sub(1)..(i + 2).min(cells)).map(move |a| b * cells + a)
            })
        };
        let near: Vec<_> = (0..cells * cells)
            .map(|at| (self.kinds[at] == Kind::Cliff).then(|| nearest(at % cells, at / cells)))
            .collect();
        for first in 0..cells * cells {
            if near[first].is_none() || parts[first] != NONE {
                continue;
            }
            let id = groups.len() as u32;
            let mut group = vec![first];
            parts[first] = id;
            let mut next = 0;
            while next < group.len() {
                for other in round(group[next]) {
                    if parts[other] == NONE && near[other] == near[first] {
                        parts[other] = id;
                        group.push(other);
                    }
                }
                next += 1;
            }
            groups.push(group);
        }
        // A scrap goes to the largest it touches.
        for id in 0..groups.len() {
            if groups[id].len() < 4 {
                let most = (groups[id].iter().flat_map(|&at| round(at)))
                    .map(|at| parts[at])
                    .filter(|&other| other != NONE && other != id as u32)
                    .max_by_key(|&other| (groups[other as usize].len(), other));
                if let Some(most) = most {
                    let scrap = std::mem::take(&mut groups[id]);
                    scrap.iter().for_each(|&at| parts[at] = most);
                    groups[most as usize].extend(scrap);
                }
            }
        }
        self.buttresses = (groups.iter().zip(0..))
            .map(|(group, id)| {
                let way = group.iter().fold(Vec2::ZERO, |sum, &at| {
                    let (i, j) = (at % cells, at / cells);
                    sum - self.slope(i, j, 0, true) - self.slope(i, j, 1, true)
                });
                (way.normalized(), mixed(id, 7, 63))
            })
            .collect();
        let out = |at: usize| {
            let (i, j) = (at % SIDE, at / SIDE);
            let mut sum = Vec3::ZERO;
            for b in j.saturating_sub(1)..(j + 1).min(cells) {
                for a in i.saturating_sub(1)..(i + 1).min(cells) {
                    for half in 0..2 {
                        let rises = self.slope(a, b, half, true);
                        sum = sum + unit(vec3(-rises.x, -rises.y, 1.0));
                    }
                }
            }
            unit(sum)
        };
        let out: Vec<Vec3> = (0..SIDE * SIDE).map(out).collect();
        self.out = [
            out.iter().map(|out| out.x).collect(),
            out.iter().map(|out| out.y).collect(),
            out.iter().map(|out| out.z).collect(),
        ];
        self.parts = parts;
    }

    /// The way out of the ground about a place, the same for all that meet there.
    pub fn out(&self, at: Vec2) -> Vec3 {
        let [x, y, z] = &self.out;
        unit(vec3(
            self.between(x, at),
            self.between(y, at),
            self.between(z, at),
        ))
    }

    /// What tells one upright face of a buttress from the next, from -0.5 to 0.5: the
    /// same for all of a cell, and for the few that are nearest one place.
    pub fn facet(at: Vec2) -> f32 {
        let (a, b) = ((at.x / FACET).floor() as i32, (at.y / FACET).floor() as i32);
        let mut best = (f32::INFINITY, 0.0);
        for b in b - 2..=b + 2 {
            for a in a - 2..=a + 2 {
                let place = vec2(a as f32 + mixed(a, b, 65), b as f32 + mixed(a, b, 66)) * FACET;
                let off = at.distance(place);
                if off < best.0 {
                    best = (off, mixed(a, b, 67) - 0.5);
                }
            }
        }
        best.1
    }

    /// The number of the buttress nearest a cell, within three cells.
    pub fn buttress(&self, i: usize, j: usize) -> Option<usize> {
        let cells = CELLS as usize;
        let mut best = (usize::MAX, None);
        for b in j.saturating_sub(3)..(j + 4).min(cells) {
            for a in i.saturating_sub(3)..(i + 4).min(cells) {
                let part = self.parts[b * cells + a];
                let off = a.abs_diff(i).pow(2) + b.abs_diff(j).pow(2);
                if part != u32::MAX && off < best.0 {
                    best = (off, Some(part as usize));
                }
            }
        }
        best.1
    }

    /// The lowest ground by a cell.
    pub fn low_by(&self, i: usize, j: usize) -> f32 {
        self.low[j * SIDE + i]
    }

    /// How far a place on a cliff is over the lowest ground by it, and under the highest.
    pub fn over_foot(&self, at: Vec3) -> f32 {
        at.z - self.between(&self.low, at.ground())
    }
    pub fn under_top(&self, at: Vec3) -> f32 {
        self.between(&self.high, at.ground()) - at.z
    }

    /// How near a place on a cell's first triangle or its second is to the edge a cliff
    /// falls from, 1 on it.
    pub fn crest(&self, i: usize, j: usize, half: usize, at: Vec2) -> f32 {
        let of = |a: usize, b: usize| self.crest[(j + b) * SIDE + i + a];
        let (u, v) = (at.x / CELL as f32 - i as f32, at.y / CELL as f32 - j as f32);
        let (near, far) = (of(0, 0), of(1, 1));
        if half == 0 {
            near + (of(1, 0) - near) * u + (far - of(1, 0)) * v
        } else {
            near + (far - of(0, 1)) * u + (of(0, 1) - near) * v
        }
    }

    /// A number a corner has, at a place between corners.
    fn between(&self, of: &[f32], at: Vec2) -> f32 {
        let (u, v) = (at.x / CELL as f32, at.y / CELL as f32);
        let (i, j) = ((u as usize).min(SIDE - 2), (v as usize).min(SIDE - 2));
        let (u, v) = (u - i as f32, v - j as f32);
        let corner = |a: usize, b: usize| of[(j + b) * SIDE + i + a].min(1e6);
        (corner(0, 0) * (1.0 - u) + corner(1, 0) * u) * (1.0 - v)
            + (corner(0, 1) * (1.0 - u) + corner(1, 1) * u) * v
    }

    pub fn kind(&self, i: usize, j: usize) -> Kind {
        self.kinds[j * CELLS as usize + i]
    }

    /// What a cell's own two triangles are. A road is sand made darker, so what a coarser
    /// piece has far off, the mean of them, is right at a road's edge. A cliff between
    /// sand and sand is sand with its bare rock laid on it, so no line shows along its top.
    pub fn base(&self, i: usize, j: usize) -> Kind {
        let at = vec2(i as f32 + 0.5, j as f32 + 0.5) * CELL as f32;
        match self.kind(i, j) {
            Kind::Cliff if inside_walls(at) < 30.0 || by_a_butte(at) => Kind::Cliff,
            Kind::Rock => Kind::Rock,
            _ => Kind::Sand,
        }
    }

    /// How far `at` is from a cliff, in the reaches of its foot: under 1 by it.
    pub fn cliff(&self, at: Vec2) -> f32 {
        self.between(&self.cliff, at)
    }

    /// How much a place is of a cliff's foot, from 0 to 1.
    pub fn foot(&self, at: Vec2) -> f32 {
        self.between(&self.foot, at)
    }

    /// How much higher a cell is than the ground round it.
    pub fn above(&self, i: usize, j: usize) -> f32 {
        let at = j * SIDE + i;
        (self.above[at] + self.above[at + 1] + self.above[at + SIDE] + self.above[at + SIDE + 1])
            / 4.0
    }

    /// The lie of the ground at a corner: its slope, and how much higher it is than the
    /// ground two cells about it. Both are of the ground a little smoothed, so they change
    /// from cell to cell as it does and not by halves of a cell, and what is over a cliff or
    /// under one counts as level with it.
    pub fn lie(&self, i: usize, j: usize) -> (Vec2, f32) {
        let here = self.fine[j * SIDE + i];
        let high = |a_off: i32, b_off: i32| {
            let (a, b) = (i as i32 + a_off, j as i32 + b_off);
            let at = b.clamp(0, CELLS) as usize * SIDE + a.clamp(0, CELLS) as usize;
            let steps = a_off.abs().max(b_off.abs()) as f32;
            if (self.fine[at] - here).abs() > BANK * steps {
                here
            } else {
                self.fine[at]
            }
        };
        let part = |a: i32, b: i32| (high(a, b - 1) + high(a, b) * 2.0 + high(a, b + 1)) / 4.0;
        let turned = |a: i32, b: i32| (high(b - 1, a) + high(b, a) * 2.0 + high(b + 1, a)) / 4.0;
        let slope = vec2(part(1, 0) - part(-1, 0), turned(1, 0) - turned(-1, 0));
        let near = (-1..=1).map(|a| part(a, 0) * if a == 0 { 0.5 } else { 0.25 });
        let round = (-2..=2).flat_map(|a| (-2..=2).map(move |b| (a, b)));
        let round = round.map(|(a, b)| high(a, b)).sum::<f32>() / 25.0;
        (slope / (2 * CELL) as f32, near.sum::<f32>() - round)
    }

    /// The slope of a cell's first triangle or its second.
    pub fn slope(&self, i: usize, j: usize, half: usize, whole: bool) -> Vec2 {
        let high = |a: usize, b: usize| {
            let at = (j + b) * SIDE + i + a;
            if whole {
                self.whole[at] as f32
            } else {
                self.fine[at]
            }
        };
        let (near, far) = (high(0, 0), high(1, 1));
        let slope = if half == 0 {
            vec2(high(1, 0) - near, far - high(1, 0))
        } else {
            vec2(far - high(0, 1), high(0, 1) - near)
        };
        slope / CELL as f32
    }

    /// How much of the triangle about `at` is road, by places across it.
    pub fn road(&self, at: Vec2, half: usize) -> f32 {
        let inside = road_edge(at);
        if inside < -20.0 || self.fine_at(at) < -20.0 {
            return 0.0;
        }
        if inside > 20.0 {
            return 1.0;
        }
        let cell = CELL as f32;
        let corner = vec2((at.x / cell).floor(), (at.y / cell).floor()) * cell;
        let (mut dirt, mut count) = (0.0, 0.0);
        for v in 0..6_u8 {
            for u in 0..6_u8 {
                let (u, v) = ((f32::from(u) + 0.5) / 6.0, (f32::from(v) + 0.5) / 6.0);
                if (u >= v) == (half == 0) {
                    dirt += if road_edge(corner + vec2(u, v) * cell) >= 0.0 {
                        1.0
                    } else {
                        0.0
                    };
                    count += 1.0;
                }
            }
        }
        dirt / count
    }

    /// The corners of a cell's first triangle or its second, in the land's order.
    pub fn corners_of(&self, i: usize, j: usize, half: usize) -> [Vec3; 3] {
        let side = if half == 0 {
            [(0, 0), (1, 0), (1, 1)]
        } else {
            [(0, 0), (1, 1), (0, 1)]
        };
        side.map(|(a, b)| {
            let (i, j) = (i + a, j + b);
            (vec2(i as f32, j as f32) * CELL as f32).at_height(self.whole[j * SIDE + i] as f32)
        })
    }

    pub fn fine_at(&self, at: Vec2) -> f32 {
        let (i, j) = ((at.x / CELL as f32) as usize, (at.y / CELL as f32) as usize);
        self.fine[j.min(SIDE - 1) * SIDE + i.min(SIDE - 1)]
    }
}

/// Whether a place is on a butte or its sides.
pub fn by_a_butte(at: Vec2) -> bool {
    BUTTES
        .iter()
        .any(|&(middle, reach, _)| at.distance(middle) < reach * 1.4)
}

fn on_a_butte(at: Vec2) -> bool {
    BUTTES
        .iter()
        .any(|&(middle, reach, _)| at.distance(middle) < ragged(at, reach))
}

/// `basin.land`, the whole file.
pub fn land_file() -> String {
    let ground = Ground::get();
    let across = SIDE;
    let mut text = String::from(
        "# The basin, written by `cargo run -q --example land` from src/basin/shape.rs.\n\
         # Change that, not this file.\n",
    );
    let _ = write!(text, "land basin\ncell {CELL}\nheights {across} {across}\n");
    for row in ground.whole.chunks(across) {
        let row: Vec<String> = row.iter().map(i32::to_string).collect();
        let _ = writeln!(text, "{}", row.join(" "));
    }
    text.push_str("keys\n");
    for j in 0..CELLS as usize {
        for i in 0..CELLS as usize {
            text.push(ground.base(i, j).key());
        }
        text.push('\n');
    }
    text
}

//! How light each triangle of the ground is, as the land's lines of
//! `assets/baked.txt` (the engine's A176): a land has one key a cell, and this
//! is what varies inside a kind. It is the look alone: no height is read from
//! it, so nothing here moves what a wheel stands on.
//!
//! A triangle's number is worked out from the level along its ramp it is to be
//! drawn at: what the scene's light gives its key, less that level, is how far
//! the scene's `.baked(STEPS)` lowers it.

use std::fmt::Write as _;
use std::sync::OnceLock;

use engine::assets::{AssetFile, Assets, Land};
use engine::bake::{Bake, BakedPiece, SunBake, bake, bake_sun};
use engine::prelude::*;

use super::hills;
use super::shape::{self, CELL, Ground, Kind};
use crate::{LIGHT, World};

/// The steps `.baked` lowers a triangle whose number is 0.
pub const STEPS: f32 = 4.0;

/// The level of the sand's main tone, of a road's dirt and of level rock: a
/// place along a ramp, 0 its darkest color.
const SAND: f32 = 2.5;
const DIRT: f32 = 1.55;
const ROCK: f32 = 2.45;
/// The sand lying against a cliff, stained by what falls from it.
const SCREE: f32 = 2.0;
/// The dust on the foot of a cliff.
const DUST: f32 = 1.2;
/// A cliff's main tone, how much of the light's way counts for a whole buttress, and
/// how far one buttress is from the next.
const CLIFF: f32 = 1.72;
const FACES: f32 = 0.55;
/// The same for one turned from the light: less, or a wall in the shade is a dark slab.
const TURNED: f32 = 0.1;
const APART: f32 = 0.5;
/// How far one upright face of a buttress is from the next.
const FACETS: f32 = 0.42;

/// The least of the sky's dark at the foot of things, and the most.
const SKY: f32 = 1.7;
/// The share of the sun's steps a cliff's shadow takes.
const SHADOW: f32 = 0.36;

fn mix(a: f32, b: f32, share: f32) -> f32 {
    a + (b - a) * share
}

/// What the light gives a slope that rises by `x` and `y` a unit, in steps.
fn lit(x: f32, y: f32) -> f32 {
    let up = vec3(-x, -y, 1.0);
    up.dot(LIGHT) / up.length()
}

/// A triangle of the land.
struct Tri {
    cell: (usize, usize),
    half: usize,
    /// Its middle.
    at: Vec2,
    /// Its slope as drawn.
    real: Vec2,
}

impl Tri {
    fn of(ground: &Ground, cell: (usize, usize), half: usize) -> Tri {
        let (i, j) = cell;
        let (u, v) = if half == 0 { (2.0, 1.0) } else { (1.0, 2.0) };
        Tri {
            cell,
            half,
            at: vec2(i as f32 + u / 3.0, j as f32 + v / 3.0) * CELL as f32,
            real: ground.slope(i, j, half, true),
        }
    }
}

/// How much lighter or darker a place is than its kind's main tone: broad, over 25 cells, and
/// faint. A patch of another tone reads as a rise or a dip that is not there.
fn drift(at: Vec2) -> f32 {
    (shape::rolling(at, 520.0, 11) - 0.5) * 0.4
}

/// Each cell's number, the mean of it and those round it that are ground: twice over the
/// `reach` cells about it, so it changes slowly from one cell to the next. A cliff's is left as
/// it is.
fn calmed(ground: &Ground, reach: usize, mut of: Vec<f32>) -> Vec<f32> {
    let cells = shape::CELLS as usize;
    let is_ground = |i: usize, j: usize| matches!(ground.kind(i, j), Kind::Sand | Kind::Road);
    for _ in 0..2 {
        of = (0..cells * cells)
            .map(|at| {
                let (i, j) = (at % cells, at / cells);
                if !is_ground(i, j) {
                    return of[at];
                }
                let (mut sum, mut count) = (0.0, 0.0);
                for b in j.saturating_sub(reach)..(j + reach + 1).min(cells) {
                    for a in i.saturating_sub(reach)..(i + reach + 1).min(cells) {
                        if is_ground(a, b) {
                            sum += of[b * cells + a];
                            count += 1.0;
                        }
                    }
                }
                sum / count
            })
            .collect();
    }
    of
}

/// `at` brought in under 1 either way, half of it at `half`.
fn soft(at: f32, half: f32) -> f32 {
    at / (at.abs() + half)
}

/// What the light and the lie of the ground add at each corner, in steps: what a driver
/// tells a dip or a rise by before they are on it. A slope of a tenth is nothing to the
/// scene's own light, and throws a vehicle at speed, so it is drawn as a low sun would.
fn relief(ground: &Ground) -> &'static [f32] {
    static RELIEF: OnceLock<Vec<f32>> = OnceLock::new();
    const SIDE: usize = shape::CELLS as usize + 1;
    /// How many cells about a corner are the hillside it is on.
    const HILLSIDE: usize = 3;
    RELIEF.get_or_init(|| {
        let toward = LIGHT.ground().normalized();
        let across = vec2(-toward.y, toward.x);
        let lies: Vec<(Vec2, f32)> = (0..SIDE * SIDE)
            .map(|at| ground.lie(at % SIDE, at / SIDE))
            .collect();
        (0..SIDE * SIDE)
            .map(|at| {
                let (i, j) = (at % SIDE, at / SIDE);
                let (mut hillside, mut count) = (Vec2::ZERO, 0.0);
                for b in j.saturating_sub(HILLSIDE)..(j + HILLSIDE + 1).min(SIDE) {
                    for a in i.saturating_sub(HILLSIDE)..(i + HILLSIDE + 1).min(SIDE) {
                        hillside += lies[b * SIDE + a].0;
                        count += 1.0;
                    }
                }
                let hillside = hillside / count;
                let (slope, over) = lies[at];
                // The hillside is one side of it light and one dark, softly, and what bends
                // on it more, or a bump on a slope is lost in the slope's own shade.
                soft(-hillside.dot(toward), 0.2) * 1.0
                    + soft((hillside - slope).dot(toward), 0.1) * 1.9
                    // What lies along the light has no light side and no dark one: it is
                    // darker as it is steep, and its crest is light and its hollow dark.
                    - soft(slope.dot(across).abs(), 0.12) * 0.7
                    + soft(over, 0.8) * 1.0
            })
            .collect()
    })
}

/// The same at the three corners of a cell's first triangle or its second.
fn reliefs(ground: &Ground, (i, j): (usize, usize), half: usize) -> [f32; 3] {
    let three = if half == 0 {
        [(0, 0), (1, 0), (1, 1)]
    } else {
        [(0, 0), (1, 1), (0, 1)]
    };
    let side = shape::CELLS as usize + 1;
    three.map(|(a, b)| relief(ground)[(j + b) * side + i + a])
}

/// The same for the whole triangle.
fn slopes(ground: &Ground, tri: &Tri) -> f32 {
    reliefs(ground, tri.cell, tri.half).iter().sum::<f32>() / 3.0
}

/// Ground worn down by wheels where there is no road, softly: a line, half its
/// width, and how many steps.
const WORN: [(Vec2, Vec2, f32, f32); 9] = [
    // The run at the big jump, off its landing, and through the loop.
    (vec2(560.0, 620.0), vec2(1250.0, 620.0), 34.0, 0.6),
    (vec2(2370.0, 620.0), vec2(2400.0, 1000.0), 34.0, 0.45),
    (vec2(2060.0, 1054.0), vec2(800.0, 893.0), 34.0, 0.6),
    (vec2(2050.0, 860.0), vec2(2400.0, 860.0), 34.0, 0.45),
    // The town's yard, both sides of its street.
    (vec2(3480.0, 3130.0), vec2(3440.0, 3620.0), 62.0, 0.5),
    (vec2(3680.0, 3230.0), vec2(3680.0, 3400.0), 62.0, 0.5),
    // Round the mine.
    (vec2(2400.0, 3780.0), vec2(2380.0, 4120.0), 48.0, 0.6),
    (vec2(2010.0, 4000.0), vec2(2690.0, 4060.0), 48.0, 0.55),
    (vec2(1690.0, 3700.0), vec2(1560.0, 3080.0), 30.0, 0.35),
];

/// How many steps darker the ground is where it is worn, or dug from the mine.
pub fn worn(at: Vec2) -> f32 {
    let mut most = 0.0_f32;
    let ragged = 1.0 + (shape::rolling(at, 80.0, 24) - 0.5) * 0.9;
    for (from, to, wide, steps) in WORN {
        let off = shape::off_line(at, from, to).0 / (wide * ragged);
        most = most.max(steps * shape::ease(1.35, 0.7, off));
    }
    // The ways in to the jumps and down from them.
    for jump in &hills::JUMPS {
        let from = jump.lip - jump.way * (jump.up + 70.0);
        let to = jump.lip + jump.way * (jump.gap + jump.down);
        let off = shape::off_line(at, from, to).0 / (jump.half * 0.62 * ragged);
        most = most.max(0.6 * shape::ease(1.35, 0.7, off));
    }
    for (middle, reach, _) in shape::HEAPS {
        most = most.max(0.45 * shape::ease(1.0, 0.45, at.distance(middle) / (reach * ragged)));
    }
    most
}

/// The level of sand that lies on a cliff, with no road by it: no lighter than the darkest of
/// the ground it goes on from.
fn open_sand(ground: &Ground, tri: &Tri) -> f32 {
    let corners = reliefs(ground, tri.cell, tri.half);
    sand_of(ground, tri, corners.into_iter().fold(0.0, f32::min))
}

/// The level of sand with no road by it, where the lie of the ground adds `slopes`.
fn sand_of(ground: &Ground, tri: &Tri, slopes: f32) -> f32 {
    let foot = (ground.foot(tri.at) * 1.5).min(1.0);
    let slopes = slopes * mix(1.0, 0.2, foot);
    // The dark side of a dune by a road keeps lighter than the road.
    let dark = mix(
        0.5,
        1.0,
        shape::ease(10.0, 110.0, -shape::road_edge(tri.at)),
    );
    let sand = SAND + drift(tri.at) * 2.0 + if slopes < 0.0 { slopes * dark } else { slopes };
    bright(mix(sand - worn(tri.at), SCREE + drift(tri.at) * 0.5, foot))
}

/// A level of sand, the lightest of it brought in softly: cut off at the end of its ramp, the
/// bright places would be flat patches with an edge.
fn bright(level: f32) -> f32 {
    const FROM: f32 = 2.8;
    const ROOM: f32 = 1.1;
    let over = (level - FROM).max(0.0);
    (level.min(FROM) + ROOM * over / (ROOM + over)).max(0.8)
}

/// The level a triangle of level rock is to be drawn at, before what hides it.
fn level_rock(ground: &Ground, tri: &Tri) -> f32 {
    ROCK + drift(tri.at) + slopes(ground, tri).clamp(-0.8, 0.5)
}

/// The same for a triangle of sand or of a road, where the lie of the ground adds `slopes`.
fn level(ground: &Ground, tri: &Tri, kind: Kind, slopes: f32) -> f32 {
    /// How much of what the light adds shows on a road's dirt, which is darker.
    const ON_DIRT: f32 = 0.8;
    let sand = sand_of(ground, tri, slopes);
    if kind == Kind::Road {
        DIRT + (sand - SAND) * ON_DIRT
    } else {
        sand + bank(tri.at)
    }
}

/// The level of a whole buttress and how squarely it faces the light: every triangle of it
/// is drawn alike, whichever way each one is turned, or a wall is a comb of light and dark.
fn buttress(ground: &Ground, number: usize) -> (f32, f32) {
    let (way, apart) = ground.buttresses[number];
    let toward = way.dot(LIGHT.ground());
    (
        CLIFF + toward * if toward > 0.0 { FACES } else { TURNED } + (apart - 0.5) * APART,
        toward * 0.9 / LIGHT.length(),
    )
}

/// How light a color of a ramp is once the light's tint is on it: the level along the
/// ramp, and the way to the light, rules 51 and 52.
fn seen(kind: Kind, level: f32, facing: f32) -> f32 {
    const ROCKS: [[f32; 3]; 5] = [
        [90.0, 47.0, 40.0],
        [133.0, 72.0, 58.0],
        [174.0, 104.0, 80.0],
        [207.0, 144.0, 116.0],
        [207.0, 144.0, 116.0],
    ];
    const SANDS: [[f32; 3]; 5] = [
        [124.0, 85.0, 52.0],
        [168.0, 118.0, 72.0],
        [207.0, 155.0, 98.0],
        [230.0, 189.0, 133.0],
        [246.0, 222.0, 176.0],
    ];
    let ramp = if kind.is_rock() { ROCKS } else { SANDS };
    let level = level.clamp(0.0, most(kind));
    let at = (level as usize).min(3);
    let (over, most) = if facing > 0.0 {
        ([255.0, 214.0, 150.0], 40.0)
    } else {
        ([70.0, 84.0, 160.0], 64.0)
    };
    let share = facing.abs() * most / 255.0;
    let part = |c: usize| {
        mix(
            mix(ramp[at][c], ramp[at + 1][c], level - at as f32),
            over[c],
            share,
        )
    };
    0.30 * part(0) + 0.59 * part(1) + 0.11 * part(2)
}

/// The last level of a kind's ramp.
fn most(kind: Kind) -> f32 {
    if kind.is_rock() { 3.0 } else { 4.0 }
}

/// The number that draws a face that looks along `up` and whose key is `place` along its
/// ramp as light as the level `wants` is on a face that turns `faces` to the light, and
/// how far off that it is.
fn alike(kind: Kind, place: u8, up: Vec3, (wants, faces): (f32, f32)) -> (i32, f32) {
    let light = up.dot(LIGHT) / up.length();
    let has = (f32::from(place) + light).clamp(0.0, most(kind));
    let wants = seen(kind, wants, faces);
    let off = |number: i32| {
        let lowered = (256 - number) as f32 / 256.0 * STEPS;
        (seen(kind, has - lowered, light / LIGHT.length()) - wants).abs()
    };
    (0..=128)
        .rev()
        .map(|half| (half * 2, off(half * 2)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap_or((256, 0.0))
}

/// What tells the upright face at a place in a piece from the next. It is that of the wider
/// triangles a piece has at `level` of its coarse meshes, and near the eye that of the first
/// of them, so a wall keeps its faces when it is drawn with the other.
fn facet(at: Vec2, first: Vec2, level: usize) -> f32 {
    let wide = (CELL << (level + 1)) as f32;
    let middle = vec2((at.x / wide).floor() + 0.5, (at.y / wide).floor() + 0.5) * wide;
    Ground::facet(first + middle)
}

/// The number that draws a face of a cliff as light as its buttress is.
fn cliff_number(up: Vec3, tone: (f32, f32)) -> i32 {
    alike(Kind::Cliff, Kind::Cliff.place(), up, tone).0
}

/// The numbers of both its sides: at the edge of a pleat a sliver may show from behind.
fn cliff_numbers(up: Vec3, tone: (f32, f32)) -> [i32; 2] {
    [up, up * -1.0].map(|up| cliff_number(up, tone))
}

/// The key and the number that draw sand lying on a steep face as light as the level sand
/// before it is, at `wants` with `sun` of the sun: a face turned from the light needs a
/// lighter key. The numbers are of both its sides.
fn steep_sand(up: Vec3, wants: f32, sun: u16) -> (char, [i32; 2]) {
    let faces = 1.0 / LIGHT.length();
    // As rule 55 lowers it, with the light on level sand 3 steps up its ramp.
    let open = (1.0 - (3.0 - wants) / STEPS) * (1.0 - (1.0 - f32::from(sun) / 256.0) * faces);
    // And a little lower in the shade, where level sand has the cold of it as well.
    let cold = 0.45 * (1.0 - f32::from(sun) / 256.0);
    let level = (3.0 - (1.0 - open) * STEPS - cold, faces);
    let [c, d, e] = [('c', 2), ('d', 3), ('e', 4)].map(|(key, place)| {
        let (number, off) = alike(Kind::Sand, place, up, level);
        (
            key,
            [number, alike(Kind::Sand, place, up * -1.0, level).0],
            off,
        )
    });
    let best = [c, d, e].into_iter().find(|one| one.2 < 1.5).unwrap_or(e);
    (best.0, best.1)
}

/// The sand thrown up along a road.
fn bank(at: Vec2) -> f32 {
    let off = -shape::road_edge(at);
    0.28 * shape::ease(-10.0, 0.0, off) * shape::ease(34.0, 12.0, off)
}

/// Every triangle's level, piece by piece as the engine cuts the land.
fn pieces(land: &Land) -> Vec<(String, Vec<Tri>)> {
    let ground = Ground::get();
    let cell = CELL as f32;
    (land.pieces())
        .map(|piece| {
            let (i0, j0) = (piece.at.x / cell, piece.at.y / cell);
            let mut tris = Vec::new();
            for j in 0..piece.cells.1 as usize {
                for i in 0..piece.cells.0 as usize {
                    let cell = (i0 as usize + i, j0 as usize + j);
                    tris.extend([0, 1].map(|half| Tri::of(ground, cell, half)));
                }
            }
            (piece.name.to_string(), tris)
        })
        .collect()
}

/// The two files of the look: the thin pieces laid on the ground where a cell is
/// too wide for an edge, `trim.mesh`, and the light of those and of the land,
/// `baked.txt`.
pub struct Look {
    pub trim: String,
    pub baked: String,
}

/// The number that draws a face of `kind`, sloped as `real`, at the level `wants`.
fn number(kind: Kind, real: Vec2, wants: f32) -> i32 {
    let has = (f32::from(kind.place()) + lit(real.x, real.y)).clamp(0.0, most(kind));
    // To the even ones: a 128th of 4 steps is less than the eye sees, and packs smaller.
    256 - (((has - wants) / STEPS).clamp(0.0, 1.0) * 128.0).round() as i32 * 2
}

/// How high the sand lies against a cliff that is `tall` at a place: hardly at all where it
/// stands upright, or it is a board of sand leaned on it.
fn piled(at: Vec2, tall: f32) -> f32 {
    let high = 0.3 + shape::rolling(at, 85.0, 31) * 1.1 + shape::rolling(at, 24.0, 32) * 0.6;
    high * mix(6.0, 1.5, shape::ease(25.0, 65.0, tall))
}

/// The slope under which a triangle by a cliff is ground and none of the cliff.
const GENTLE: f32 = 0.5;

/// How high over the sand a cliff is under its dust: most of all in the canyon.
fn dusty(at: Vec3) -> f32 {
    let (deep, at) = (mix(1.0, 0.4, shape::ease(-70.0, -20.0, at.z)), at.ground());
    deep * 3.0
        + deep * shape::rolling(at, 47.0, 36) * 10.0
        + deep * shape::rolling(at, 17.0, 37) * 8.0
}

/// How far the sand at the top of a cliff hangs over its edge.
fn spills(at: Vec2) -> f32 {
    1.0 + shape::rolling(at, 60.0, 33) * 6.0 + shape::rolling(at, 21.0, 34) * 3.0
}

/// A wheel's track along a way, one of a pair that wander over it together and come and
/// go: how far a place is across from its middle, and half its width there, less than 0
/// where there is none. `side` is which of the two.
fn track(at: Vec2, way: &[Vec2], side: f32, salt: u32, wide: f32, wanders: f32) -> (f32, f32) {
    let middle = (shape::rolling(at, 330.0, salt) - 0.5) * wanders;
    let there = shape::rolling(at, 390.0, salt + 1) * 0.8
        + shape::rolling(at, 110.0, salt + 2 + u32::from(side > 0.0)) * 0.2;
    let wide = ((there - 0.36) * 5.0).clamp(-0.5, 1.0) * wide;
    (shape::beside(at, way) - middle - side * 8.5, wide)
}

/// Old ways over the open sand, seldom driven: each bends through these.
fn trails() -> &'static [Vec<Vec2>] {
    static TRAILS: OnceLock<Vec<Vec<Vec2>>> = OnceLock::new();
    const ENDS: [(Vec2, Vec2, f32); 13] = [
        (vec2(2330.0, 1200.0), vec2(960.0, 2180.0), 260.0),
        (vec2(1150.0, 1720.0), vec2(2000.0, 2350.0), -180.0),
        (vec2(2450.0, 1250.0), vec2(2780.0, 2020.0), 90.0),
        (vec2(3130.0, 2280.0), vec2(3820.0, 2150.0), 120.0),
        (vec2(2950.0, 2450.0), vec2(3480.0, 3220.0), -170.0),
        (vec2(2500.0, 3040.0), vec2(3520.0, 3560.0), 200.0),
        (vec2(2300.0, 3650.0), vec2(1500.0, 3200.0), 130.0),
        (vec2(1950.0, 2480.0), vec2(1000.0, 2650.0), -120.0),
        (vec2(900.0, 2350.0), vec2(520.0, 1420.0), -140.0),
        (vec2(900.0, 2900.0), vec2(1000.0, 3650.0), 260.0),
        (vec2(1700.0, 3760.0), vec2(620.0, 4080.0), -120.0),
        (vec2(3870.0, 2300.0), vec2(4180.0, 1500.0), 130.0),
        (vec2(3000.0, 3870.0), vec2(4100.0, 4000.0), 150.0),
    ];
    TRAILS.get_or_init(|| {
        (ENDS.iter())
            .map(|&(from, to, bend)| {
                let line = to - from;
                let out = vec2(-line.y, line.x).normalized();
                (0..=24)
                    .map(|k| {
                        let share = k as f32 / 24.0;
                        let turn = engine::trig::sin(share * std::f32::consts::TAU) * 0.35;
                        from + line * share + out * (bend * (4.0 * share * (1.0 - share) + turn))
                    })
                    .collect()
            })
            .collect()
    })
}

/// The part of `larger`, a triangle made wider, where `side` is 0 or more on the triangle
/// itself. The line is straight across the triangle and goes on past it: cut by `side` out
/// there, the lines of two neighbors part, and a sliver of one shows.
fn part_of(larger: &[Vec3], shape: &[Vec3; 3], side: impl Fn(Vec3) -> f32) -> Vec<Vec3> {
    let at = shape.map(&side);
    let over = at.map(|at| at >= 0.0);
    if over == [true; 3] || over == [false; 3] {
        return if over[0] { larger.to_vec() } else { Vec::new() };
    }
    // The line's two ends are where `cut` puts them.
    let ends: Vec<Vec3> = (cut(shape, &side).into_iter())
        .filter(|one| !shape.contains(one))
        .collect();
    let [a, b] = ends[..] else {
        return cut(larger, side);
    };
    let (line, up) = (
        b - a,
        shape::across(shape[1] - shape[0], shape[2] - shape[0]),
    );
    let out = shape::across(up, line);
    let most = [0, 1, 2]
        .into_iter()
        .max_by(|&k, &l| at[k].abs().total_cmp(&at[l].abs()))
        .unwrap_or(0);
    let way = if ((shape[most] - a).dot(out) >= 0.0) == over[most] {
        1.0
    } else {
        -1.0
    };
    cut(larger, |at| (at - a).dot(out) * way)
}

/// What `corners` of a triangle come to at a place on it.
fn across_a_cell(shape: &[Vec3; 3], corners: &[f32; 3], at: Vec2) -> f32 {
    let [a, b, c] = shape.map(Vec3::ground);
    let turn = |b: Vec2, c: Vec2| b.x * c.y - b.y * c.x;
    let whole = turn(b - a, c - a);
    let (v, w) = (turn(at - a, c - a) / whole, turn(b - a, at - a) / whole);
    corners[0] * (1.0 - v - w) + corners[1] * v + corners[2] * w
}

/// The part of a flat shape where `side` is 0 or more.
fn cut(shape: &[Vec3], side: impl Fn(Vec3) -> f32) -> Vec<Vec3> {
    let mut out = Vec::new();
    for (index, &a) in shape.iter().enumerate() {
        let b = shape[(index + 1) % shape.len()];
        let (at_a, at_b) = (side(a), side(b));
        if at_a >= 0.0 {
            out.push(a);
        }
        if (at_a >= 0.0) != (at_b >= 0.0) {
            // From the same end whichever triangle the edge is cut for, or the two miss each
            // other by a hair, and a line shows.
            let first = (a.x, a.y, a.z) < (b.x, b.y, b.z);
            let (a, b) = if first { (a, b) } else { (b, a) };
            let (at_a, at_b) = if first { (at_a, at_b) } else { (at_b, at_a) };
            // Two steps of the secant, for an edge that is not quite straight.
            let mut share = at_a / (at_a - at_b);
            let there = side(a + (b - a) * share);
            share = if (there >= 0.0) == (at_a >= 0.0) {
                share + (1.0 - share) * there / (there - at_b)
            } else {
                share * at_a / (at_a - there)
            };
            out.push(a + (b - a) * share);
        }
    }
    out
}

/// Every cell's number for the sun, the mean of it and those round it that are ground as it
/// is: a shadow's edge is a slope of shade, and no saw of light and dark triangles. A cell
/// of a cliff has that of the ground before it, for the sand that lies on its foot.
fn suns(ground: &Ground, pieces: &[BakedPiece]) -> Vec<u16> {
    let cells = shape::CELLS as usize;
    let across = cells / 16;
    // A piece wholly in the sun is not among them.
    let mut is = vec![256.0; cells * cells];
    for piece in pieces {
        let mut parts = piece
            .name
            .split('.')
            .skip(1)
            .map(|part| part.parse().unwrap_or(0));
        let (column, row): (usize, usize) = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));
        for (at, two) in piece.sun.chunks(2).enumerate() {
            let (i, j) = (column * across + at % across, row * across + at / across);
            is[j * cells + i] = f32::from(two[0] + two[1]) / 2.0;
        }
    }
    let steep = |i: usize, j: usize| ground.kind(i, j) == Kind::Cliff;
    let soft: Vec<f32> = (0..cells * cells)
        .map(|at| {
            let (i, j) = (at % cells, at / cells);
            let mean = |reach: usize| {
                let (mut sum, mut count) = (0.0, 0.0);
                for b in j.saturating_sub(reach)..(j + reach + 1).min(cells) {
                    for a in i.saturating_sub(reach)..(i + reach + 1).min(cells) {
                        // Not what lies on top of the cliff.
                        let over = ground.low_by(a, b) > ground.low_by(i, j) + 12.0;
                        if !steep(a, b) && !over {
                            sum += is[b * cells + a];
                            count += 1.0;
                        }
                    }
                }
                (count > 0.0).then(|| sum / count)
            };
            mean(1).or_else(|| mean(2)).unwrap_or(256.0)
        })
        .collect();
    // And calm, so the edge of a wall's shadow is no row of dark tiles by a row of light ones.
    let soft = calmed(ground, 1, soft);
    (0..cells * cells)
        .map(|at| {
            let (i, j) = (at % cells, at / cells);
            let mut sun = soft[at];
            if steep(i, j) {
                // As dark as the darkest ground by it, which is what lies at its foot.
                let mut least = f32::INFINITY;
                for b in j.saturating_sub(1)..(j + 2).min(cells) {
                    for a in i.saturating_sub(1)..(i + 2).min(cells) {
                        if !steep(a, b) {
                            least = least.min(soft[b * cells + a]);
                        }
                    }
                }
                sun = if least.is_finite() { least } else { sun };
            }
            // To the 64ths: a 16th was an edge one sees on level sand.
            let left = 256.0 - (256.0 - sun) * SHADOW;
            ((left / 4.0).round() * 4.0).min(256.0) as u16
        })
        .collect()
}

/// A triangle a little wider on its own plane: what is cut from it goes on under the same
/// line on the next one, so no line of the ground shows between the two.
fn wider(shape: &[Vec3; 3], by: f32) -> [Vec3; 3] {
    [0, 1, 2].map(|k| {
        let [one, other] = [1, 2].map(|step| shape::unit(shape[k] - shape[(k + step) % 3]));
        // Each edge goes out by as much, and a sharp corner by no more than a few times that.
        let part = one.dot(other);
        let sharp = (1.0 - part * part).max(0.05).sqrt();
        shape[k] + (one + other) * (by / sharp)
    })
}
/// By how much on a cliff, on the ground, where what is laid on it lies closer, and for the
/// ground's own shades, which are near each other's.
const WIDER: [f32; 3] = [1.1, 0.8, 0.35];

/// How thick a flat shape is across its longest way.
fn thin(shape: &[Vec3]) -> f32 {
    let mut twice = Vec3::ZERO;
    let mut long = 0.0_f32;
    for (k, &a) in shape.iter().enumerate() {
        let (b, c) = (a - shape[0], shape[(k + 1) % shape.len()] - shape[0]);
        twice = twice + shape::across(b, c);
        for &other in shape {
            long = long.max((other - a).length());
        }
    }
    if long > 0.0 {
        twice.length() / long
    } else {
        0.0
    }
}

/// The trim of one piece of the land, as solids of no more than a mesh holds.
#[derive(Default)]
struct Trim {
    corners: Vec<[i32; 3]>,
    triangles: Vec<([usize; 3], char, [i32; 2], u16)>,
    /// The piece's place, for shapes that lie on a cliff: a little out from it, by a way that is
    /// the same for all that meet at a place, or a line shows between them.
    cliff: Option<Vec2>,
    /// Whether they are triangles of the land itself, which lie right on it.
    flush: bool,
    /// Whether they are the ground's own shades, which roads and tracks lie on.
    under: bool,
    /// The slope of the ground it lies on and the height of that at (0, 0), where the
    /// slope is gentle: its corners are then brought to half units on that plane, which no
    /// eye tells and which makes the file a fifth smaller.
    plane: Option<(Vec2, f32)>,
}

impl Trim {
    /// Adds a flat shape, a little off the ground it lies on.
    fn add(&mut self, shape: &[Vec3], kind: Kind, number: i32, sun: u16) {
        // Its underside alike: at the top of a cliff a sliver may show from below.
        self.add_two(shape, kind, [number; 2], sun);
    }

    /// The same, with a number for the side its corners go round clockwise seen from above,
    /// and one for the other.
    fn add_two(&mut self, shape: &[Vec3], kind: Kind, number: [i32; 2], sun: u16) {
        self.add_key(shape, kind.key(), number, sun);
    }

    fn add_key(&mut self, shape: &[Vec3], key: char, number: [i32; 2], sun: u16) {
        // A scrap thinner than a unit is a hairline or a row of dots.
        if thin(shape) < 0.6 {
            return;
        }
        let turned = |b: Vec3, c: Vec3| shape::unit(shape::across(b, c)).dot(LIGHT);
        let whole = (2..shape.len())
            .map(|k| shape::across(shape[k - 1] - shape[0], shape[k] - shape[0]))
            .fold(Vec3::ZERO, |sum, one| sum + one);
        let whole = shape::unit(whole).dot(LIGHT);
        let mut ids: Vec<usize> = Vec::new();
        for &corner in shape {
            let corner = match self.plane {
                Some((slope, high)) => {
                    let at = vec2((corner.x * 2.0).round(), (corner.y * 2.0).round()) * 0.5;
                    at.at_height(high + slope.dot(at))
                }
                None => corner,
            };
            let corner = match self.cliff {
                _ if self.flush => corner,
                Some(first) => {
                    let out = Ground::get().out(corner.ground() + first);
                    // No more than it takes: under what stands off level ground, one sees.
                    corner + out * (LIFT * mix(2.5, 1.0, shape::ease(0.6, 0.9, out.z)))
                }
                None => corner + vec3(0.0, 0.0, if self.under { LIFT } else { OVER }),
            };
            let key = [corner.x, corner.y, corner.z].map(|v| (v * 10.0).round() as i32);
            let id = self
                .corners
                .iter()
                .position(|&one| one == key)
                .unwrap_or_else(|| {
                    self.corners.push(key);
                    self.corners.len() - 1
                });
            if ids.last() != Some(&id) && ids.first() != Some(&id) {
                ids.push(id);
            }
        }
        // From the corner that leaves the thinnest triangle widest: brought to tenths, a sliver
        // leans its own way and takes another light than the rest.
        let place = |id: usize| {
            let [x, y, z] = self.corners[id].map(|v| v as f32 / 10.0);
            vec3(x, y, z)
        };
        let least = |ids: &[usize]| {
            (2..ids.len())
                .map(|k| thin(&[ids[0], ids[k - 1], ids[k]].map(place)))
                .fold(f32::INFINITY, f32::min)
        };
        let begun = |by: usize| {
            let mut ids = ids.clone();
            ids.rotate_left(by);
            ids
        };
        let ids = (0..ids.len())
            .map(begun)
            .max_by(|a, b| least(a).total_cmp(&least(b)))
            .unwrap_or_default();
        for k in 2..ids.len() {
            let three = [ids[0], ids[k - 1], ids[k]];
            let [a, b, c] = three.map(|id| {
                let [x, y, z] = self.corners[id].map(|v| v as f32 / 10.0);
                vec3(x, y, z)
            });
            let (b, c) = (b - a, c - a);
            let across = shape::across(b, c);
            let area = across.length() / 2.0;
            if area > 0.05 {
                // What it still leans is taken from its number, or it is a line across a wall.
                let leans = if self.cliff.is_some() {
                    turned(b, c) - whole
                } else {
                    0.0
                };
                let less = (leans / STEPS * 128.0).round() as i32 * 2;
                let number = [number[0] - less, number[1] + less].map(|one| one.clamp(0, 256));
                self.triangles.push((three, key, number, sun));
            }
        }
    }

    /// Writes it as solids `NAME_N`, and their light.
    fn write(&self, name: &str, look: &mut Look) {
        let mut rest = &self.triangles[..];
        let mut count = 0;
        while !rest.is_empty() {
            let mut used: Vec<usize> = Vec::new();
            let mut take = 0;
            for (three, ..) in rest {
                let fresh = three.iter().filter(|id| !used.contains(id)).count();
                if used.len() + fresh > 256 || take == 512 {
                    break;
                }
                for id in three {
                    if !used.contains(id) {
                        used.push(*id);
                    }
                }
                take += 1;
            }
            let _ = writeln!(look.trim, "solid {name}_{count}");
            for (index, &id) in used.iter().enumerate() {
                let [x, y, z] = self.corners[id].map(|v| f64::from(v) / 10.0);
                let _ = writeln!(look.trim, "corner {} {x} {y} {z}", short(index));
            }
            let (mut sky, mut sun) = (String::new(), String::new());
            for (three, key, number, shade) in &rest[..take] {
                let [a, b, c] = three.map(|id| used.iter().position(|&one| one == id).unwrap_or(0));
                let [a, b, c] = [a, b, c].map(short);
                let _ = writeln!(look.trim, "triangle {a} {b} {c} {key}");
                let _ = write!(sky, " {} {}", number[0], number[1]);
                let _ = write!(sun, " {shade}");
            }
            let _ = writeln!(look.baked, "{name}_{count}{sky}");
            if rest[..take].iter().any(|one| one.3 < 256) {
                let _ = writeln!(look.baked, "{name}_{count} sun{sun}");
            }
            rest = &rest[take..];
            count += 1;
        }
    }
}

/// A corner's name, as short as it can be: the file has a hundred thousand of them.
fn short(index: usize) -> String {
    let letter = |at: usize| char::from(b'a' + (at % 26) as u8);
    if index < 26 {
        letter(index).to_string()
    } else {
        format!("{}{}", letter(index / 26 - 1), letter(index))
    }
}

/// The stones that fell from the cliffs, of the cliffs' own color: `scatter` strews them.
pub const STONES: [&str; 3] = ["trim_stone_a_0", "trim_stone_b_0", "trim_stone_c_0"];

/// Writes the stones: some 10 units wide, a wide ring on the ground, a small one on top.
fn stones(look: &mut Look) {
    for (index, name) in (0..).zip(STONES) {
        let mut trim = Trim {
            flush: true,
            ..Trim::default()
        };
        let ring = |count: i32, wide: f32, high: f32, salt: u32| -> Vec<Vec3> {
            (0..count)
                .map(|k| {
                    let share = |more: u32| shape::mixed(k, index, salt + more);
                    let turn = (k as f32 + share(0) * 0.7) / count as f32 * std::f32::consts::TAU;
                    let out = Vec2::from_angle(turn) * (wide * (0.75 + 0.5 * share(1)));
                    vec2(out.x, out.y * 0.8).at_height(high * (0.75 + 0.5 * share(2)))
                })
                .collect()
        };
        let foot: Vec<Vec3> = (ring(6, 5.0, 0.0, 111).iter())
            .map(|at| at.ground().at_height(-1.5))
            .collect();
        let top = ring(3, 2.7, [5.2, 3.2, 6.6][index as usize], 121);
        let mut faces: Vec<([Vec3; 3], f32)> = vec![([top[0], top[1], top[2]], 0.2)];
        for k in 0..6 {
            let (a, b) = (foot[k], foot[(k + 1) % 6]);
            faces.push(([a, b, top[k / 2]], -0.25 + 0.2 * (k % 2) as f32));
            if k % 2 == 1 {
                faces.push(([b, top[(k / 2 + 1) % 3], top[k / 2]], 0.0));
            }
        }
        for (shape, more) in faces {
            let number = 216 + (more * 64.0) as i32;
            trim.add(&shape, Kind::Cliff, number, 256);
        }
        trim.write(name.trim_end_matches("_0"), look);
    }
}

/// How far off the ground the trim lies, and how far what lies on that does.
const LIFT: f32 = 0.12;
const OVER: f32 = 0.24;

/// How far apart in steps the shades are that a triangle is cut into, and how far apart its
/// corners' are for it to be. Whole, a row of them along a crest would be a saw of light and
/// dark: cut, the shade's edge is a line that goes on from one to the next.
const SHADES: f32 = 0.55;
const CUT: f32 = 1.2;

/// How far apart the ground's relief is over a triangle's corners.
fn spread(ground: &Ground, i: usize, j: usize, half: usize) -> f32 {
    let of = reliefs(ground, (i, j), half);
    of.iter().fold(f32::NEG_INFINITY, |a, &b| a.max(b))
        - of.iter().fold(f32::INFINITY, |a, &b| a.min(b))
}

/// The shades a triangle of sand or a road is cut into, the first the one of its middle: each
/// one's number of [`SHADES`]. None where it is drawn whole.
fn shades_of(ground: &Ground, tri: &Tri) -> Vec<i32> {
    let (i, j) = tri.cell;
    let own = spread(ground, i, j, tri.half);
    // The three it has a side with. A line that stops at once is a stray corner of shade, so
    // one is not cut alone, and next to a cut one a lesser spread is enough.
    let last = shape::CELLS as usize - 1;
    let beside = if tri.half == 0 {
        [
            (i, j, 1),
            (i, j.saturating_sub(1), 1),
            ((i + 1).min(last), j, 1),
        ]
    } else {
        [
            (i, j, 0),
            (i, (j + 1).min(last), 0),
            (i.saturating_sub(1), j, 0),
        ]
    };
    let beside = beside.map(|(i, j, half)| spread(ground, i, j, half));
    let next_to = |least: f32| beside.iter().any(|&one| one > least);
    // By a road one is the last of its row, with nothing past it to go on into.
    let by_a_road = shape::road_edge(tri.at).abs() < 24.0;
    let cut = own > CUT && next_to(CUT * 0.5)
        || own > CUT * 0.5 && next_to(CUT)
        || own > CUT * 0.4 && by_a_road;
    if !cut || ground.foot(tri.at) > 0.3 {
        return Vec::new();
    }
    let of = |relief: f32| (relief / SHADES).round() as i32;
    let corners = reliefs(ground, tri.cell, tri.half).map(of);
    let [a, b, c] = corners;
    let middle = of(slopes(ground, tri));
    let mut all: Vec<i32> = (a.min(b).min(c)..=a.max(b).max(c)).collect();
    all.retain(|&one| one != middle);
    all.insert(0, middle);
    all
}

/// Both files, whole.
pub fn files() -> Result<Look, String> {
    let text = shape::land_file();
    let mut files: Vec<AssetFile<'_>> = (World::ASSETS.iter())
        .filter(|file| !["baked.txt", "basin.land", "trim.mesh"].contains(&file.name))
        .map(|file| AssetFile {
            name: file.name,
            bytes: file.bytes,
        })
        .collect();
    files.push(AssetFile {
        name: "basin.land",
        bytes: text.as_bytes(),
    });
    let assets = Assets::load(&files).map_err(|errors| errors.to_string())?;
    let assets: &'static Assets = Box::leak(Box::new(assets));
    let land = assets
        .land("basin")
        .ok_or("the assets have no land `basin`")?;
    // What stands on it and its own cliffs hide of the sky.
    let mut d = DrawList::new();
    d.scene(Camera3::look(vec3(0.0, 0.0, 500.0), Vec3::ZERO));
    land.draw(&mut d, Vec3::ZERO, None);
    for thing in super::THINGS {
        d.solid(thing.name, thing.pos_on(land)).turn(thing.turn);
    }
    d.end_scene();
    let sky = bake(
        &d,
        assets,
        &Bake {
            reach: 60.0,
            lines: 64,
        },
    );
    let baked = bake_sun(
        land,
        &SunBake {
            toward: LIGHT,
            reach: 900.0,
            near: 30.0,
            soft: 20.0,
        },
    );
    let ground = Ground::get();
    let suns = suns(ground, &baked);
    // The sky a cell does not see, from 64 lines a triangle: calmed, or their grain shows.
    let hides = {
        let mut of = vec![0.0; (shape::CELLS * shape::CELLS) as usize];
        for (index, (_, tris)) in pieces(land).iter().enumerate() {
            for (tri, open) in tris.iter().zip(&sky[index].open) {
                of[tri.cell.1 * shape::CELLS as usize + tri.cell.0] +=
                    (1.0 - f32::from(open[0]) / 256.0) * SKY * 0.5;
            }
        }
        calmed(ground, 2, of)
    };
    let head = "written by `cargo run -q --release --example land`\n# from src/basin/shade.rs. \
                Change that, not this file.\n";
    let mut look = Look {
        trim: format!("# The roads' edges and tracks, and the bare rock of the cliffs, {head}"),
        baked: format!("# How light the ground's triangles are, {head}"),
    };
    stones(&mut look);
    for (index, (name, tris)) in pieces(land).iter().enumerate() {
        let mut trim = Trim::default();
        let first = vec2((index % 16) as f32, (index / 16) as f32) * (15 * CELL) as f32;
        look.baked.push_str(name);
        let foot = |at: Vec3| {
            let over = ground.over_foot(at);
            piled(at.ground(), over + ground.under_top(at)) - over
        };
        let top = |at: Vec3| {
            (spills(at.ground()) - ground.under_top(at)).min(ground.over_foot(at) - 30.0)
        };
        let mut suns_kept = Vec::with_capacity(tris.len());
        for tri in tris {
            let (i, j) = tri.cell;
            let sun = suns[j * shape::CELLS as usize + i];
            let facet = facet(tri.at - first, first, 0) * FACETS;
            let shape = ground.corners_of(i, j, tri.half);
            let shape = shape.map(|corner| corner - first.at_height(0.0));
            let place = |corner: Vec3| corner + first.at_height(0.0);
            let part = ground.buttress(i, j);
            // By a cliff the sky is less the nearer it is, whichever way a triangle is cut, or
            // the foot of a slanting one is a saw.
            let hidden = if part.is_some() {
                0.3 * ground.foot(tri.at)
            } else {
                hides[j * shape::CELLS as usize + i]
            };
            let base = ground.base(i, j);
            let rises = vec3(-tri.real.x, -tri.real.y, 1.0);
            // The bare rock of a cliff, its lower part weathered to a height that goes up and
            // down along it.
            let bare_rock = |trim: &mut Trim, bare: &[Vec3], part: usize| {
                let (level, faces) = buttress(ground, part);
                let level = level + facet;
                let apart = ground.buttresses[part].1;
                let under = |at: Vec3| {
                    let at = place(at);
                    let tall = ground.over_foot(at) + ground.under_top(at);
                    let high = 0.12 + 0.76 * shape::rolling(at.ground(), 140.0, 64);
                    tall * high + shape::rolling(at.ground(), 45.0, 35) * 14.0
                        - 7.0
                        - ground.over_foot(at)
                };
                let dark = cliff_numbers(rises, (level - 0.18 - 0.16 * apart, faces));
                let light = cliff_numbers(rises, (level, faces));
                trim.add_two(&cut(bare, under), Kind::Cliff, dark, 256);
                if base != Kind::Cliff {
                    trim.add_two(&cut(bare, |at| -under(at)), Kind::Cliff, light, 256);
                }
            };
            let before_a_cliff = |slope: Vec2, shape: &[Vec3; 3]| {
                let low = shape.iter().all(|at| ground.over_foot(place(*at)) < 20.0);
                slope.length() < GENTLE && low
            };
            let flat = |at: &Vec3| ground.under_top(place(*at)) < 3.0;
            if let (Kind::Cliff, Some(part)) = (base, part) {
                let (level, faces) = buttress(ground, part);
                let level = level + facet;
                let _ = write!(look.baked, " {} 0", cliff_number(rises, (level, faces)));
                suns_kept.push(256);
                trim.cliff = Some(first);
                trim.plane = None;
                let mut bare = shape.to_vec();
                let first_cliff = ground.low_by(i, j) < 100.0;
                if first_cliff {
                    // Sand against its foot, but not on the ledge of the walls' first cliff. It
                    // goes on a little under the ground before it, so no rock shows between.
                    let before = Tri {
                        real: Vec2::ZERO,
                        ..*tri
                    };
                    let (key, light) = steep_sand(rises, open_sand(ground, &before) - hidden, sun);
                    let larger = wider(&shape, WIDER[0]);
                    // A half of a cell that lies nearly level before the cliff is all sand.
                    let level = before_a_cliff(tri.real, &shape);
                    let foot = |at: Vec3| if level { 1.0 } else { foot(at) };
                    let sand = part_of(&larger, &shape, |at| foot(place(at)));
                    if level {
                        // As the ground it goes on from, its color too.
                        let wants = open_sand(ground, &before) - hidden;
                        trim.add(&sand, Kind::Sand, number(Kind::Sand, tri.real, wants), sun);
                    } else {
                        trim.add_key(&sand, key, light, 256);
                    }
                    bare = cut(&shape, |at| -foot(place(at)));
                }
                if shape.iter().all(flat) {
                    trim.flush = true;
                    let light = number(Kind::Rock, tri.real, ROCK + drift(tri.at));
                    trim.add(&shape, Kind::Rock, light, 256);
                    trim.flush = false;
                } else if first_cliff {
                    bare_rock(&mut trim, &bare, part);
                }
                continue;
            }
            suns_kept.push(sun);
            trim.cliff = None;
            trim.plane = Some((tri.real, shape[0].z - tri.real.dot(shape[0].ground())));
            let kind = base;
            let cliff = ground.kind(i, j) == Kind::Cliff;
            // Of sand or of a road: where a road's edge crosses it, it is what most of it is,
            // and the rest is laid on it.
            let ground_kind = if ground.road(tri.at, tri.half) < 0.5 {
                Kind::Sand
            } else {
                Kind::Road
            };
            let shades = if cliff || kind != Kind::Sand {
                Vec::new()
            } else {
                shades_of(ground, tri)
            };
            let slopes_of = |shade: Option<i32>| match shade {
                Some(shade) => shade as f32 * SHADES,
                None => slopes(ground, tri),
            };
            let wants = if kind == Kind::Rock {
                level_rock(ground, tri)
            } else {
                level(ground, tri, ground_kind, slopes_of(shades.first().copied()))
            } - hidden;
            let _ = write!(look.baked, " {} 0", number(kind, tri.real, wants));
            if let (true, Some(part)) = (
                cliff && !before_a_cliff(tri.real, &shape)
                    || kind == Kind::Sand && tri.real.length() > GENTLE,
                part,
            ) {
                trim.cliff = Some(first);
                trim.plane = None;
                let bare = cut(&shape, |at| -top(place(at)));
                // It ends in a point where the cliff grows low, as at the canyon's mouth.
                let tall = |at| ground.over_foot(at) + ground.under_top(at) - 38.0;
                let bare = cut(&bare, |at| tall(place(at)));
                // Nor up to the edge it falls from, where it would be seen from behind.
                let bare = cut(&bare, |at| {
                    0.97 - ground.crest(i, j, tri.half, place(at).ground())
                });
                // Its lowest part is under dust, half the color of the sand: the foot goes in
                // and out with the cells, and a hard edge there is a saw.
                let dust = |at: Vec3| {
                    let at = place(at);
                    foot(at) + dusty(at)
                };
                let dusted = (DUST + drift(tri.at) * 0.4).min(open_sand(ground, tri) - hidden);
                let (key, light) = steep_sand(rises, dusted, sun);
                trim.add_key(&cut(&bare, dust), key, light, 256);
                bare_rock(&mut trim, &cut(&bare, |at| -dust(at)), part);
                continue;
            }
            if kind.is_rock() || ground.fine_at(tri.at) < -20.0 {
                continue;
            }
            let larger = wider(&shape, WIDER[1]);
            let little = wider(&shape, WIDER[2]);
            let on = |corner: Vec3| shape::road_edge(corner.ground() + first);
            let sides = shape.map(|corner| on(corner) >= 0.0);
            let crossed = sides != [true; 3] && sides != [false; 3];
            // Its parts: each of its shades, of a road and of the sand beside that.
            let corners = reliefs(ground, tri.cell, tri.half);
            let relief = |at: Vec3| across_a_cell(&shape, &corners, at.ground());
            let mut parts: Vec<(Vec<Vec3>, Kind, f32)> = Vec::new();
            let each = (0..shades.len().max(1)).map(|at| shades.get(at).copied());
            for (at, shade) in each.enumerate() {
                let slopes = slopes_of(shade);
                let mut whole = if crossed { larger } else { little }.to_vec();
                if shade.is_some() {
                    whole = part_of(&whole, &shape, |at| relief(at) - slopes + SHADES * 0.5);
                    whole = part_of(&whole, &shape, |at| slopes + SHADES * 0.5 - relief(at));
                }
                for kind in [Kind::Sand, Kind::Road] {
                    let side = if kind == Kind::Road { 1.0 } else { -1.0 };
                    if !crossed && kind != ground_kind {
                        continue;
                    }
                    let part = if crossed {
                        part_of(&whole, &shape, |at| on(at) * side)
                    } else {
                        whole.clone()
                    };
                    let wants = level(ground, tri, kind, slopes) - hidden;
                    // The first of its own kind is the triangle itself.
                    if at > 0 || kind != ground_kind {
                        // Over a crest one sees a hair of its other side, which the light is
                        // under: as light as it can be, or it is a dark line along the crest.
                        let under = (wants, 1.0 / LIGHT.length());
                        let under = alike(kind, kind.place(), rises * -1.0, under).0;
                        trim.under = true;
                        trim.add_two(&part, kind, [number(kind, tri.real, wants), under], sun);
                        trim.under = false;
                    }
                    parts.push((part, kind, wants));
                }
            }
            let edge = shape::road_edge(tri.at);
            // The wheels' tracks, on the roads and off them.
            let ends = |at: Vec2| {
                let joint = (shape::spokes().iter())
                    .map(|&(_, end)| at.distance(end))
                    .fold(at.distance(super::MIDDLE) - 50.0, f32::min);
                shape::ease(48.0, 160.0, joint)
            };
            let mut wheels = |way: &[Vec2], salt, wide, wanders, kind, darker| {
                if shape::beside(tri.at, way).abs() > 45.0 {
                    return;
                }
                for side in [-1.0, 1.0] {
                    // They come to a point before two roads meet, and before a road.
                    let across = |corner: Vec3| {
                        let at = corner.ground() + first;
                        let left = if kind == Kind::Road {
                            ends(at)
                        } else {
                            shape::ease(-12.0, -70.0, shape::road_edge(at))
                        };
                        let (off, half) = track(at, way, side, salt, wide, wanders);
                        (off, half - wide * 1.2 * (1.0 - left))
                    };
                    for (part, of, wants) in &parts {
                        if *of != kind {
                            continue;
                        }
                        let over = part_of(part, &shape, |at| {
                            let (off, wide) = across(at);
                            wide + off
                        });
                        let both = part_of(&over, &shape, |at| {
                            let (off, wide) = across(at);
                            wide - off
                        });
                        trim.add(&both, kind, number(kind, tri.real, wants - darker), sun);
                    }
                }
            };
            if edge > 14.0 {
                wheels(shape::ring(), 71, 2.1, 26.0, Kind::Road, 0.26);
                wheels(hills::track(), 171, 2.1, 20.0, Kind::Road, 0.26);
                for (index, (from, to)) in (0..).zip(shape::spokes()) {
                    if tri.at.distance(super::MIDDLE) > 110.0 {
                        wheels(&[from, to], 81 + index * 5, 2.1, 26.0, Kind::Road, 0.26);
                    }
                }
            } else if edge <= -14.0 && ground.cliff(tri.at) > 1.0 {
                for (index, way) in (0..).zip(trails()) {
                    wheels(way, 101 + index * 5, 1.7, 14.0, Kind::Sand, 0.24);
                }
            }
        }
        look.baked.push('\n');
        if suns_kept.iter().any(|&sun| sun < 232) {
            let _ = write!(look.baked, "{name} sun");
            for sun in suns_kept {
                let _ = write!(look.baked, " {sun}");
            }
            look.baked.push('\n');
        }
        trim.write(&trim_name(index as u32), &mut look);
        // Far off a cliff is of wider triangles, and each is drawn over again as light as its
        // buttress: what baked light a coarser piece has is the mean of the whole one's, which
        // is right for the ground and leaves a wall light and dark by turns.
        let piece = land.pieces().nth(index).ok_or("no such piece")?;
        for (level, mesh) in piece.coarse.iter().enumerate() {
            let mesh = assets.mesh(mesh).ok_or("no such coarse piece")?;
            let mut trim = Trim {
                flush: true,
                ..Trim::default()
            };
            for face in mesh.triangles() {
                let shape = face.corners.map(|at| {
                    let corner = &mesh.corners()[at];
                    vec3(corner.x, corner.y, corner.height)
                });
                let (b, c) = (shape[1] - shape[0], shape[2] - shape[0]);
                let up = shape::across(b, c);
                let at = (shape[0] + shape[1] + shape[2]) * (1.0 / 3.0) + first.at_height(0.0);
                let cell = [at.x, at.y].map(|at| (at / CELL as f32) as usize);
                let highs = shape.map(|corner| corner.z);
                let tall =
                    highs[0].max(highs[1]).max(highs[2]) - highs[0].min(highs[1]).min(highs[2]);
                // The skirts under its edges too, where they are tall.
                if up.z.abs() > 0.87 * up.length() || (up.z.abs() < 1.0 && tall < 45.0) {
                    continue;
                }
                let cell = cell.map(|at| at.min(shape::CELLS as usize - 1));
                if let Some(part) = ground.buttress(cell[0], cell[1]) {
                    // The mean of it and of its weathered foot.
                    let (tone, faces) = buttress(ground, part);
                    // All of a coarse cell alike.
                    let facet = facet(at.ground() - first, first, level) * FACETS;
                    let tone = (tone - 0.13 + facet, faces);
                    let light = cliff_numbers(up, tone);
                    trim.add_two(&shape, Kind::Cliff, light, 256);
                }
            }
            trim.write(&far_name(index as u32, level), &mut look);
        }
    }
    Ok(look)
}

/// The start of the names of the cliffs of a piece drawn coarser: at `level` 0 of every
/// second corner, at 1 of every fourth.
pub fn far_name(piece: u32, level: usize) -> String {
    format!("trim_far{level}_{piece}")
}

/// The start of the names of a piece's trim.
pub fn trim_name(piece: u32) -> String {
    format!("trim_{piece}")
}

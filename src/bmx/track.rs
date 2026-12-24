//! The BMX track's ground as a function: one closed way of straights and
//! banked bends, what there is to ride on each straight, and how high and of
//! what each place is. `assets/bmx.mesh` is written from here by
//! `cargo run -q --release --example land`, and a test holds the file to it.
//!
//! The way is cut into sections. A place's height is what the section beside it
//! has there, its profile along the way and its bank across it, falling off to
//! the level ground at the sides. Where two sections reach one place the higher
//! has it. The physics and the drawing take the same corners, so a wheel stands
//! on what is seen.

use std::f32::consts::{FRAC_PI_2, PI, TAU};
use std::fmt::Write as _;
use std::sync::OnceLock;

use engine::prelude::*;

use crate::LIGHT;
use crate::basin::shape::{across, ease, rolling, unit};

/// How far apart the ground's corners are, how many cells there are along x and
/// along y, and so the land's size, from (0, 0).
pub const CELL: f32 = 10.0;
pub const CELLS: (usize, usize) = (152, 101);
pub const SIZE: Vec2 = vec2(CELLS.0 as f32 * CELL, CELLS.1 as f32 * CELL);

/// Half the way's width, and how much more it has on the start hill.
pub const HALF: f32 = 42.0;
const WIDER: f32 = 24.0;
/// How far the bends' middle line is from their middle.
pub const REACH: f32 = 115.0;
/// How high the start hill is.
pub const HILL: f32 = 45.0;
/// How high the outside of a bend is, and how wide its top.
const BANK: f32 = 38.0;
const TOP: f32 = 8.0;
/// How far along the way a bank comes up, before its bend and in it.
const BANKS_FROM: (f32, f32) = (45.0, 65.0);

/// The y of each straight, the first in the north, and the x of the ends.
const ROWS: [f32; 4] = [160.0, 390.0, 620.0, 850.0];
const EAST_END: f32 = 1220.0;
const WEST_END: f32 = 380.0;
/// The x where the first straight begins and the last ends, and of the way back up.
const HOME: f32 = 250.0;
const UP_X: f32 = HOME - REACH;

/// How the ground goes from one height to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Goes {
    Straight,
    /// Level at both ends.
    Eased,
    /// Steeper and steeper, up to a lip that throws what comes off it.
    Lip,
    /// Down a landing: steepest at its top and level at its foot.
    Lands,
}
use Goes::{Eased, Lands, Lip, Straight};

/// A section's ground: from the start of it to so far along, up or down to a height.
type Profile = &'static [(f32, f32, Goes)];

#[derive(Clone, Copy, Debug)]
enum Line {
    Straight { from: Vec2, way: Vec2 },
    /// From an angle about its middle, a turn to the right or to the left.
    Bend { middle: Vec2, begins: f32, right: bool },
}

/// A piece of the way.
#[derive(Clone, Copy, Debug)]
struct Section {
    line: Line,
    long: f32,
    /// How high its ground begins.
    begins: f32,
    profile: Profile,
}

const EAST: Vec2 = vec2(1.0, 0.0);
const WEST: Vec2 = vec2(-1.0, 0.0);
const NORTH: Vec2 = vec2(0.0, -1.0);

const fn bend(x: f32, y: f32, begins: f32, right: bool, turns: f32, high: f32) -> Section {
    Section {
        line: Line::Bend { middle: vec2(x, y), begins, right },
        long: turns * REACH,
        begins: high,
        profile: &[],
    }
}

/// The way in the order it is ridden, from the top of the start hill back to it.
/// Lips and the feet of jumps lie on the grid's lines, so they are clean edges.
const WAY: [Section; 10] = [
    // Down the start hill, a double and a table.
    Section {
        line: Line::Straight { from: vec2(HOME, ROWS[0]), way: EAST },
        long: EAST_END - HOME,
        begins: HILL,
        profile: &[
            (110.0, HILL, Straight),
            (250.0, 0.0, Eased),
            (310.0, 0.0, Straight),
            (390.0, 17.0, Lip),
            (420.0, 9.0, Eased),
            (460.0, 9.0, Straight),
            (490.0, 17.0, Eased),
            (600.0, 0.0, Lands),
            (640.0, 0.0, Straight),
            (710.0, 18.0, Lip),
            (770.0, 18.0, Straight),
            (870.0, 0.0, Lands),
        ],
    },
    bend(EAST_END, (ROWS[0] + ROWS[1]) / 2.0, -FRAC_PI_2, true, PI, 0.0),
    // Rollers, and a step up.
    Section {
        line: Line::Straight { from: vec2(EAST_END, ROWS[1]), way: WEST },
        long: EAST_END - WEST_END,
        begins: 0.0,
        profile: &[
            (90.0, 0.0, Straight),
            (130.0, 5.0, Eased),
            (170.0, 0.0, Eased),
            (210.0, 5.0, Eased),
            (250.0, 0.0, Eased),
            (290.0, 5.0, Eased),
            (330.0, 0.0, Eased),
            (370.0, 5.0, Eased),
            (410.0, 0.0, Eased),
            (440.0, 0.0, Straight),
            (500.0, 14.0, Lip),
            (520.0, 9.0, Eased),
            (550.0, 9.0, Straight),
            (570.0, 20.0, Eased),
            (610.0, 20.0, Straight),
            (730.0, 0.0, Lands),
        ],
    },
    bend(WEST_END, (ROWS[1] + ROWS[2]) / 2.0, -FRAC_PI_2, false, PI, 0.0),
    // A triple, and two tables close together.
    Section {
        line: Line::Straight { from: vec2(WEST_END, ROWS[2]), way: EAST },
        long: EAST_END - WEST_END,
        begins: 0.0,
        profile: &[
            (80.0, 0.0, Straight),
            (150.0, 17.0, Lip),
            (170.0, 8.0, Eased),
            (200.0, 12.0, Eased),
            (230.0, 8.0, Eased),
            (250.0, 17.0, Eased),
            (350.0, 0.0, Lands),
            (400.0, 0.0, Straight),
            (450.0, 12.0, Lip),
            (500.0, 12.0, Straight),
            (570.0, 0.0, Lands),
            (590.0, 0.0, Straight),
            (640.0, 12.0, Lip),
            (680.0, 12.0, Straight),
            (750.0, 0.0, Lands),
        ],
    },
    bend(EAST_END, (ROWS[2] + ROWS[3]) / 2.0, -FRAC_PI_2, true, PI, 0.0),
    // Seven whoops, and the big table.
    Section {
        line: Line::Straight { from: vec2(EAST_END, ROWS[3]), way: WEST },
        long: EAST_END - HOME,
        begins: 0.0,
        profile: &[
            (80.0, 0.0, Straight),
            (110.0, 3.5, Eased),
            (130.0, 0.0, Eased),
            (160.0, 3.5, Eased),
            (180.0, 0.0, Eased),
            (210.0, 3.5, Eased),
            (230.0, 0.0, Eased),
            (260.0, 3.5, Eased),
            (280.0, 0.0, Eased),
            (310.0, 3.5, Eased),
            (330.0, 0.0, Eased),
            (360.0, 3.5, Eased),
            (380.0, 0.0, Eased),
            (410.0, 3.5, Eased),
            (430.0, 0.0, Eased),
            (510.0, 0.0, Straight),
            (600.0, 24.0, Lip),
            (710.0, 24.0, Straight),
            (840.0, 0.0, Lands),
        ],
    },
    bend(HOME, ROWS[3] - REACH, FRAC_PI_2, true, FRAC_PI_2, 0.0),
    // Back up to the start hill, with a step on the way.
    Section {
        line: Line::Straight { from: vec2(UP_X, ROWS[3] - REACH), way: NORTH },
        long: ROWS[3] - ROWS[0] - 2.0 * REACH,
        begins: 0.0,
        profile: &[
            (50.0, 0.0, Straight),
            (190.0, 21.0, Eased),
            (240.0, 21.0, Straight),
            (400.0, HILL, Eased),
        ],
    },
    bend(HOME, ROWS[0] + REACH, PI, true, FRAC_PI_2, HILL),
];

impl Section {
    /// How far along it a place is, and how far to the right of its middle line,
    /// or None for a place that is not beside it.
    fn beside(&self, at: Vec2) -> Option<(f32, f32)> {
        match self.line {
            Line::Straight { from, way } => {
                let to = at - from;
                let along = to.dot(way);
                (0.0..=self.long).contains(&along).then_some((along, way.x * to.y - way.y * to.x))
            }
            Line::Bend { middle, begins, right } => {
                let to = at - middle;
                let turned = if right { to.angle() - begins } else { begins - to.angle() };
                let along = turned.rem_euclid(TAU) * REACH;
                let out = to.length() - REACH;
                (along <= self.long).then_some((along, if right { -out } else { out }))
            }
        }
    }

    /// The middle of the way, so far along it.
    fn place(&self, along: f32) -> Vec2 {
        match self.line {
            Line::Straight { from, way } => from + way * along,
            Line::Bend { middle, begins, right } => {
                let turned = along / REACH;
                middle + Vec2::from_angle(if right { begins + turned } else { begins - turned }) * REACH
            }
        }
    }

    /// How high its middle is, so far along it.
    fn high(&self, along: f32) -> f32 {
        let (mut from, mut high) = (0.0, self.begins);
        for &(to, next, goes) in self.profile {
            if along < to {
                let share = (along - from) / (to - from);
                let done = match goes {
                    Straight => share,
                    Eased => ease(0.0, 1.0, share),
                    Lip => share * share.sqrt(),
                    Lands => {
                        let left = 1.0 - share;
                        1.0 - left * left.sqrt()
                    }
                };
                return high + (next - high) * done;
            }
            (from, high) = (to, next);
        }
        high
    }
}

/// Half the way's width in a section, so far along it: more on the start hill.
fn half(section: usize, along: f32) -> f32 {
    HALF + WIDER
        * match section {
            0 => ease(330.0, 150.0, along),
            9 => ease(80.0, WAY[9].long, along),
            _ => 0.0,
        }
}

/// How much of its bank the way has, from 0 to 1, how high that is, and whether it
/// bends to the right: in a bend, and a little before it and after it. The bend at the
/// top of the start hill has less of one.
fn banked(section: usize, along: f32) -> (f32, f32, bool) {
    let comes = |into: f32| ease(-BANKS_FROM.0, BANKS_FROM.1, into);
    let right = |section: usize| match WAY[section].line {
        Line::Bend { right, .. } => Some(right),
        Line::Straight { .. } => None,
    };
    let count = WAY.len();
    let (before, after) = ((section + count - 1) % count, (section + 1) % count);
    let left = WAY[section].long - along;
    let (share, bend) = match right(section) {
        Some(_) => (comes(along) * comes(left), section),
        None if along < left => (comes(-along), before),
        None => (comes(-left), after),
    };
    let tall = if bend == WAY.len() - 1 { BANK * 0.4 } else { BANK };
    (share, tall * share, right(bend).unwrap_or(true))
}

/// What a place is of the way.
#[derive(Clone, Copy, Debug)]
pub struct Spot {
    pub high: f32,
    /// How far it is outside the way's edge, less than 0 on it.
    pub off: f32,
    /// The section it is beside and how far along it.
    pub section: usize,
    pub along: f32,
    /// How much of a bend's bank the way has there, 0 to 1.
    pub bank: f32,
}

/// What a place is, and how high.
pub fn spot(at: Vec2) -> Spot {
    let mut spot = Spot { high: 0.0, off: f32::INFINITY, section: 0, along: 0.0, bank: 0.0 };
    for (section, of) in WAY.iter().enumerate() {
        let Some((along, right)) = of.beside(at) else { continue };
        let half = half(section, along);
        let off = right.abs() - half;
        let (bank, tall, to_right) = banked(section, along);
        // The bank is on the outside of its bend.
        let out = if to_right { -right } else { right };
        let over = |out: f32| {
            let share = ((out + 34.0) / (half + 34.0)).clamp(0.0, 1.0);
            tall * share * share.sqrt()
        };
        let level = of.high(along);
        let edge = if out > 0.0 { half + TOP * bank } else { half };
        let high = if right.abs() <= edge {
            level + over(out)
        } else {
            // Down to the ground, as far out as it is high.
            let top = level + if out > 0.0 { tall } else { 0.0 };
            let wide = 14.0 + top * 1.15;
            top * (1.0 - ease(edge, edge + wide, right.abs()))
        };
        spot.high = spot.high.max(high);
        if off < spot.off {
            spot = Spot { off, section, along, bank, ..spot };
        }
    }
    // The ground beside it is not quite level.
    let wild = ease(24.0, 70.0, spot.off) * ease(0.0, 30.0, inside(at));
    spot.high += wild * 3.0 * rolling(at, 105.0, 301);
    spot
}

/// How far a place is inside the land's edge.
pub fn inside(at: Vec2) -> f32 {
    at.x.min(at.y).min(SIZE.x - at.x).min(SIZE.y - at.y)
}

/// The land's corners across and down.
pub const CORNERS: (usize, usize) = (CELLS.0 + 1, CELLS.1 + 1);

fn corner(i: usize, j: usize) -> Vec2 {
    vec2(i as f32, j as f32) * CELL
}

/// What each corner is, row by row, its height in whole tenths.
fn spots() -> &'static [Spot] {
    static SPOTS: OnceLock<Vec<Spot>> = OnceLock::new();
    SPOTS.get_or_init(|| {
        (0..CORNERS.0 * CORNERS.1)
            .map(|at| {
                let spot = spot(corner(at % CORNERS.0, at / CORNERS.0));
                Spot { high: (spot.high * 10.0).round() / 10.0, ..spot }
            })
            .collect()
    })
}

/// The height of each corner, row by row.
pub fn heights() -> Vec<f32> {
    spots().iter().map(|spot| spot.high).collect()
}

/// The length of a lap along the middle of the way.
pub fn length() -> f32 {
    WAY.iter().map(|section| section.long).sum()
}

/// The middle of the way and which way it goes, `along` from the start hill's back.
pub fn way(along: f32) -> (Vec2, f32) {
    let place = |along: f32| {
        let mut left = along.rem_euclid(length());
        for section in &WAY {
            if left <= section.long {
                return section.place(left);
            }
            left -= section.long;
        }
        WAY[0].place(0.0)
    };
    (place(along), (place(along + 2.0) - place(along - 2.0)).angle())
}

/// How far along the way each lip is that a jump leaves from, and how high.
pub fn lips() -> Vec<(f32, f32)> {
    let mut from = 0.0;
    let mut all = Vec::new();
    for section in &WAY {
        all.extend(lips_of(section).map(|(along, high)| (from + along, high)));
        from += section.long;
    }
    all
}

fn lips_of(section: &Section) -> impl Iterator<Item = (f32, f32)> {
    section.profile.iter().filter(|part| part.2 == Lip).map(|part| (part.0, part.1))
}

/// Where to stand boards `long` on the outsides of the bends, end to end: each place, and
/// the way the bend goes there.
pub fn outsides(long: f32) -> Vec<(Vec2, f32)> {
    const OUT: f32 = REACH + HALF + TOP + 4.0;
    // A little over each other: a wheel along them finds no end.
    let apart = long * 0.96 * REACH / OUT;
    let mut all = Vec::new();
    for section in &WAY[..8] {
        let Line::Bend { middle, right, .. } = section.line else { continue };
        let count = ((section.long - 10.0) / apart).floor();
        for index in 0..=count as u32 {
            let along = section.long / 2.0 + (index as f32 - count / 2.0) * apart;
            let out = (section.place(along) - middle).normalized();
            let ahead = if right { vec2(-out.y, out.x) } else { vec2(out.y, -out.x) };
            all.push((middle + out * OUT, ahead.angle()));
        }
    }
    all
}

// ---- How it looks ------------------------------------------------------------

/// The numbers a triangle is cut by, each of its corners': how far off the way's edge,
/// how much bank, how far past the nearest lip, and how green the ground is.
const OFF: usize = 0;
const BANKED: usize = 1;
const LIPPED: usize = 2;
const GREEN: usize = 3;

#[derive(Clone, Copy)]
struct Corner {
    at: Vec3,
    of: [f32; 4],
}

/// The two parts of a flat shape either side of where a number is `level`: under it, and over.
fn cut(shape: &[Corner], number: usize, level: f32) -> [Vec<Corner>; 2] {
    let mut parts = [Vec::new(), Vec::new()];
    for (index, one) in shape.iter().enumerate() {
        let two = &shape[(index + 1) % shape.len()];
        let (a, b) = (one.of[number] - level, two.of[number] - level);
        parts[usize::from(a > 0.0)].push(*one);
        if (a > 0.0) != (b > 0.0) {
            // From the same end whichever triangle asks, so the two at an edge agree.
            let (low, high, share) = if a < b { (one, two, a / (a - b)) } else { (two, one, b / (b - a)) };
            let mix = |a: f32, b: f32| a + (b - a) * share;
            let made = Corner {
                at: vec3(
                    mix(low.at.x, high.at.x),
                    mix(low.at.y, high.at.y),
                    mix(low.at.z, high.at.z),
                ),
                of: std::array::from_fn(|k| mix(low.of[k], high.of[k])),
            };
            parts[0].push(made);
            parts[1].push(made);
        }
    }
    parts
}

/// What the ground is made of: its key, and how far its hue and its light are moved.
type Paint = (char, i32, i32);

const LINE: Paint = ('B', 0, 0);

fn toned((key, hue, light): Paint, tone: f32) -> Paint {
    (key, hue, light + tone.round() as i32)
}

/// How much lighter or darker than its main tone a place is, all of it broad.
fn drift(at: Vec2) -> f32 {
    (rolling(at, 170.0, 311) - 0.5) * 7.0 + (rolling(at, 60.0, 312) - 0.5) * 5.0
}

/// A triangle of the ground cut into what it is of.
fn painted(three: [Corner; 3], lined: bool) -> Vec<(Vec<Corner>, Paint)> {
    let middle = (three[0].at + three[1].at + three[2].at) * (1.0 / 3.0);
    // Lighter where it faces the sun and darker where it does not, by more than the
    // scene's light has it, so a jump's face shows from far off.
    let up = unit(across(three[1].at - three[0].at, three[2].at - three[0].at));
    let up = if up.z < 0.0 { up * -1.0 } else { up };
    let faces = (up.dot(unit(LIGHT)) - unit(LIGHT).z) * 26.0;
    let drift = |at: Vec2| drift(at) + faces.clamp(-12.0, 7.0);
    let at = middle.ground();
    let mut out = Vec::new();
    let [on, beside] = cut(&three, OFF, 0.0);
    let [sand, green] = cut(&beside, GREEN, 0.0);
    out.push((sand, toned(('c', 0, 0), drift(at))));
    out.push((green, toned(('i', -22, -2), drift(at) * 0.8)));
    let [dirt, tar] = cut(&on, BANKED, 0.5);
    // Ridden darker along its middle.
    let worn = ease(-6.0, -34.0, three.iter().map(|one| one.of[OFF]).sum::<f32>() / 3.0);
    let earth = toned(('M', 2, -5), drift(at) - worn * 5.0);
    if lined {
        let [before, past] = cut(&dirt, LIPPED, -4.0);
        let [line, past] = cut(&past, LIPPED, 0.0);
        out.extend([(before, earth), (line, LINE), (past, earth)]);
    } else {
        out.push((dirt, earth));
    }
    let black = toned(('4', 0, -2), drift(at) * 0.5 - worn * 3.0);
    let [inner, rest] = cut(&tar, OFF, -6.0);
    let [line, outer] = cut(&rest, OFF, -3.0);
    out.extend([(inner, black), (line, LINE), (outer, black)]);
    out.retain(|(shape, _)| shape.len() > 2);
    out
}

/// How many cells a side the pieces are that the ground is drawn in.
const PIECE: usize = 10;

/// The pieces' names, each with its place, in the order of the file.
fn piece_place(index: usize) -> Vec2 {
    let wide = CELLS.0.div_ceil(PIECE);
    corner(index % wide * PIECE, index / wide * PIECE)
}

/// The place of the ground's solid of this name, or None if it is no piece of it.
pub fn place_of(solid: &str) -> Option<Vec3> {
    let index = solid.strip_prefix("bmx_ground_")?.split('_').next()?.parse().ok()?;
    Some(piece_place(index).at_height(0.0))
}

/// A solid being written: its corners in hundredths, and its triangles.
#[derive(Default)]
struct Piece {
    corners: Vec<[i32; 3]>,
    triangles: Vec<([usize; 3], Paint)>,
}

impl Piece {
    fn add(&mut self, shape: &[Corner], from: Vec2, paint: Paint) {
        let mut ids: Vec<usize> = Vec::new();
        for one in shape {
            let at = one.at - from.at_height(0.0);
            let key = [at.x, at.y, at.z].map(|part| (part * 100.0).round() as i32);
            let id = self.corners.iter().position(|corner| *corner == key).unwrap_or_else(|| {
                self.corners.push(key);
                self.corners.len() - 1
            });
            if !ids.contains(&id) {
                ids.push(id);
            }
        }
        for k in 2..ids.len() {
            self.triangles.push(([ids[0], ids[k - 1], ids[k]], paint));
        }
    }

    /// Writes it as solids `NAME_N` of no more corners and triangles than one may have.
    fn write(&self, name: &str, text: &mut String) {
        let (mut rest, mut count) = (&self.triangles[..], 0);
        while !rest.is_empty() {
            let mut used: Vec<usize> = Vec::new();
            let mut take = 0;
            for (three, _) in rest {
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
            let _ = writeln!(text, "solid {name}_{count}");
            for (index, &id) in used.iter().enumerate() {
                let [x, y, z] = self.corners[id].map(|part| f64::from(part) / 100.0);
                let _ = writeln!(text, "corner {} {x} {y} {z}", short(index));
            }
            for (three, (key, hue, light)) in &rest[..take] {
                let [a, b, c] = three.map(|id| used.iter().position(|one| *one == id).unwrap_or(0));
                let [a, b, c] = [a, b, c].map(short);
                let _ = write!(text, "triangle {a} {b} {c} {key}");
                if (*hue, *light) != (0, 0) {
                    let _ = write!(text, " nudge {hue} {light}");
                }
                text.push('\n');
            }
            rest = &rest[take..];
            count += 1;
        }
    }
}

/// A corner's name, as short as it can be.
fn short(index: usize) -> String {
    let letter = |at: usize| char::from(b'a' + (at % 26) as u8);
    if index < 26 { letter(index).to_string() } else { format!("{}{}", letter(index / 26 - 1), letter(index)) }
}

/// `assets/bmx.mesh`, the whole file.
pub fn mesh_file() -> String {
    let mut text = String::from(
        "# The ground of the BMX track, written by `cargo run -q --release --example land`\n\
         # from src/bmx/track.rs. Change that, not this file.\n",
    );
    let spots = spots();
    let (wide, down) = (CELLS.0.div_ceil(PIECE), CELLS.1.div_ceil(PIECE));
    for index in 0..wide * down {
        let (first_i, first_j) = (index % wide * PIECE, index / wide * PIECE);
        let mut piece = Piece::default();
        for j in first_j..(first_j + PIECE).min(CELLS.1) {
            for i in first_i..(first_i + PIECE).min(CELLS.0) {
                // The cut of `Shape3::Heights`: from the corner nearest (0, 0) to the furthest.
                for half in [[(0, 0), (1, 0), (1, 1)], [(0, 0), (1, 1), (0, 1)]] {
                    let of = half.map(|(a, b)| &spots[(j + b) * CORNERS.0 + i + a]);
                    let one = of[0].section;
                    let mean = of.iter().map(|spot| spot.along).sum::<f32>() / 3.0;
                    let lip = (lips_of(&WAY[one]))
                        .map(|(along, _)| along)
                        .find(|lip| (lip - mean).abs() < 12.0)
                        .filter(|_| of.iter().all(|spot| spot.section == one));
                    let mut corners = [0, 1, 2].map(|k| {
                        let at = corner(i + half[k].0, j + half[k].1);
                        let green = (rolling(at, 95.0, 321) - 0.36)
                            .min((of[k].off - 14.0) / 60.0)
                            .min((inside(at) - 26.0) / 60.0);
                        let past = lip.map_or(0.0, |lip| of[k].along - lip);
                        Corner { at: at.at_height(of[k].high), of: [of[k].off, of[k].bank, past, green] }
                    });
                    // Far from the way its edge is nowhere near.
                    for one in &mut corners {
                        one.of[OFF] = one.of[OFF].min(400.0);
                    }
                    for (shape, paint) in painted(corners, lip.is_some()) {
                        piece.add(&shape, corner(first_i, first_j), paint);
                    }
                }
            }
        }
        piece.write(&format!("bmx_ground_{index}"), &mut text);
    }
    text
}

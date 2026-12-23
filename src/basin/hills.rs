//! What there is to ride on between the roads: jumps with a slope to land on,
//! long humps, a bowl, a snake of a ridge, the great hill in the south-east, dunes,
//! and a dirt track with banked bends. All of it is ground, so it costs a match
//! nothing: `shape` asks here how much higher or lower each place is.
//!
//! A cell of the land is 20 units and one that rises more than 24 is a cliff, so
//! nothing here is steeper than `STEEPEST`. A jump's lip is cleanest where it
//! lies along the cells: most go due north, south, east or west.

use std::sync::OnceLock;

use engine::prelude::*;

use super::shape::{self, CELL, CELLS, ease, off_line, rolling};
use super::{MIDDLE, THINGS};

const NORTH: Vec2 = vec2(0.0, -1.0);
const SOUTH: Vec2 = vec2(0.0, 1.0);
const EAST: Vec2 = vec2(1.0, 0.0);
/// Half of the square root of two: the ways between.
const SLANT: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// A jump of dirt: up to a lip, over a gap, and down a slope to land on.
#[derive(Clone, Copy, Debug)]
pub struct Jump {
    /// The middle of its lip, and the way it is ridden.
    pub lip: Vec2,
    pub way: Vec2,
    /// Half its width.
    pub half: f32,
    /// How long the way up is, and how high the lip.
    pub up: f32,
    pub tall: f32,
    /// How far from the lip the far side begins, and how high the ground between is: as
    /// high as the lip and it is a table, to roll over.
    pub gap: f32,
    pub between: f32,
    /// How high the far side is, and how long the way down.
    pub far: f32,
    pub down: f32,
}

const fn table(lip: Vec2, way: Vec2, half: f32, up: f32, tall: f32, gap: f32, down: f32) -> Jump {
    Jump { lip, way, half, up, tall, gap, between: tall, far: tall, down }
}

const fn double(lip: Vec2, way: Vec2, half: f32, up: f32, tall: f32, gap: f32, down: f32) -> Jump {
    Jump { lip, way, half, up, tall, gap, between: tall * 0.25, far: tall * 0.9, down }
}

/// Every jump of the land. A way down is longer than a vehicle at speed flies, or it is
/// landed past its foot, on the flat.
pub const JUMPS: [Jump; 14] = [
    // Three buttes with a way up one side, over the top and off the other.
    table(vec2(640.0, 1760.0), SOUTH, 50.0, 300.0, 69.0, 200.0, 290.0),
    table(vec2(1380.0, 1760.0), EAST, 55.0, 280.0, 79.0, 220.0, 330.0),
    table(vec2(3260.0, 2640.0), EAST, 55.0, 250.0, 65.0, 240.0, 255.0),
    // Over the canyon, from the hill's side to the east.
    Jump {
        lip: vec2(2930.0, 1716.0),
        way: vec2(0.9, 0.436),
        half: 48.0,
        up: 190.0,
        tall: 46.0,
        gap: 205.0,
        between: 0.0,
        far: 26.0,
        down: 180.0,
    },
    // A long table on the way north from the hill.
    table(vec2(2180.0, 1850.0), NORTH, 42.0, 150.0, 36.0, 170.0, 200.0),
    // Two doubles in the south, on the way to the great hill.
    double(vec2(2960.0, 4070.0), EAST, 45.0, 110.0, 26.0, 160.0, 160.0),
    double(vec2(3460.0, 4070.0), EAST, 45.0, 120.0, 30.0, 180.0, 160.0),
    // What one lands on who leaps off the tower's hill: north-east, south-west, north-west.
    drop(vec2(SLANT, -SLANT)),
    drop(vec2(-SLANT, SLANT)),
    drop(vec2(-SLANT, -SLANT)),
    // On the dirt track: two tables going north, one through its bends, two going south.
    table(vec2(4000.0, 2700.0), NORTH, 44.0, 100.0, 24.0, 90.0, 120.0),
    table(vec2(4120.0, 2060.0), NORTH, 44.0, 80.0, 18.0, 60.0, 90.0),
    table(vec2(4320.0, 2060.0), SOUTH, 44.0, 90.0, 22.0, 90.0, 120.0),
    table(vec2(4320.0, 2700.0), SOUTH, 44.0, 90.0, 20.0, 80.0, 90.0),
];

/// The slope under the edge of the tower's hill, for a leap off it: a shelf against the
/// hill's side and a long way down from it.
const fn drop(way: Vec2) -> Jump {
    const FROM: f32 = 205.0;
    Jump {
        lip: vec2(MIDDLE.x + way.x * FROM, MIDDLE.y + way.y * FROM),
        way,
        half: 52.0,
        up: 60.0,
        tall: 50.0,
        gap: 70.0,
        between: 50.0,
        far: 50.0,
        down: 210.0,
    }
}

impl Jump {
    /// How high it is at a place.
    fn at(&self, at: Vec2) -> f32 {
        let from = at - self.lip;
        let along = from.dot(self.way);
        let side = (from.x * self.way.y - from.y * self.way.x).abs();
        let slope = 30.0 + 1.8 * self.tall.max(self.far);
        if along < -self.up || along > self.gap + self.down || side > self.half + slope {
            return 0.0;
        }
        // A cell's width of level ground at either edge, or the grid makes saws of them.
        const EDGE: f32 = 20.0;
        let high = if along < 0.0 {
            // Steeper toward the lip, which throws the nose up.
            let share = 1.0 + along / self.up;
            self.tall * share * share.sqrt()
        } else if along < self.gap {
            let falls = ease(EDGE, EDGE + self.tall * 2.4, along);
            let rises = ease(self.gap - EDGE * 0.5, self.gap - EDGE * 0.5 - self.far * 2.4, along);
            let near = self.tall + (self.between - self.tall) * falls;
            let far = self.far + (self.between - self.far) * rises;
            if self.between >= self.tall { self.tall } else { near.max(far) }
        } else {
            self.far * (1.0 - (along - self.gap) / self.down)
        };
        high * (1.0 - ease(self.half, self.half + slope, side))
    }
}

/// A row of humps to ride over, the top of the first at `from`.
struct Humps {
    from: Vec2,
    way: Vec2,
    half: f32,
    count: u8,
    apart: f32,
    tall: f32,
}

const HUMPS: [Humps; 4] = [
    // The camel's back, down the west side.
    Humps { from: vec2(640.0, 2380.0), way: SOUTH, half: 130.0, count: 4, apart: 120.0, tall: 22.0 },
    // The whoops of the dirt track.
    Humps { from: vec2(4320.0, 2340.0), way: SOUTH, half: 44.0, count: 5, apart: 60.0, tall: 6.0 },
    // A lane of them in the stunt park, beside the run at the big jump.
    Humps { from: vec2(600.0, 480.0), way: EAST, half: 30.0, count: 7, apart: 70.0, tall: 7.0 },
    // And of the north, between the stunt park and the rock arch.
    Humps { from: vec2(2640.0, 480.0), way: SOUTH, half: 60.0, count: 5, apart: 80.0, tall: 9.0 },
];

impl Humps {
    fn at(&self, at: Vec2) -> f32 {
        let from = at - self.from;
        let along = from.dot(self.way);
        let side = (from.x * self.way.y - from.y * self.way.x).abs();
        let last = self.apart * f32::from(self.count - 1);
        let near = along.clamp(0.0, last);
        let nearest = (near / self.apart).round() * self.apart;
        let off = (along - nearest).abs();
        self.tall
            * (1.0 - ease(0.0, self.apart * 0.5, off))
            * (1.0 - ease(self.half, self.half + 30.0 + self.tall, side))
    }
}

/// A cone in the stunt park, to leap over from any side: its top, and how high and wide.
pub const CONE: Vec2 = vec2(1630.0, 820.0);
const CONE_TALL: f32 = 36.0;
const CONE_TOP: f32 = 24.0;
const CONE_FOOT: f32 = 130.0;

fn cone(at: Vec2) -> f32 {
    let share = 1.0 - ((at.distance(CONE) - CONE_TOP) / (CONE_FOOT - CONE_TOP)).clamp(0.0, 1.0);
    CONE_TALL * share * share.sqrt()
}

/// The bowl south-east of the tower: its middle, how wide its floor is, how far out
/// its rim is and the foot outside it, how deep it is and how high the rim.
pub const BOWL: Vec2 = vec2(2740.0, 2800.0);
const BOWL_FLOOR: f32 = 60.0;
pub const BOWL_RIM: f32 = 200.0;
const BOWL_FOOT: f32 = 285.0;
const BOWL_DEEP: f32 = 38.0;
const BOWL_LIP: f32 = 22.0;

fn bowl(at: Vec2) -> f32 {
    let off = at.distance(BOWL);
    if off <= BOWL_FLOOR {
        -BOWL_DEEP
    } else if off <= BOWL_RIM {
        // Steeper the higher, so it throws a vehicle that comes out of it up.
        let share = (off - BOWL_FLOOR) / (BOWL_RIM - BOWL_FLOOR);
        -BOWL_DEEP + (BOWL_DEEP + BOWL_LIP) * share * share.sqrt()
    } else {
        BOWL_LIP * (1.0 - ease(BOWL_RIM, BOWL_FOOT, off))
    }
}

/// The great hill in the south-east: its top, how high it is, and how far its foot
/// is to the west, where it is steepest, and on its other sides.
pub const GREAT_HILL: Vec2 = vec2(4080.0, 4060.0);
pub const GREAT_HILL_TALL: f32 = 140.0;
const GREAT_HILL_TOP: f32 = 36.0;
const GREAT_HILL_STEEP: f32 = 310.0;
const GREAT_HILL_FOOT: f32 = 370.0;

fn great_hill(at: Vec2) -> f32 {
    let from = at - GREAT_HILL;
    let off = from.length();
    if off <= GREAT_HILL_TOP {
        return GREAT_HILL_TALL;
    }
    let west = (-from.x / off).max(0.0);
    let foot = GREAT_HILL_FOOT + (GREAT_HILL_STEEP - GREAT_HILL_FOOT) * west * west;
    let share = 1.0 - ((off - GREAT_HILL_TOP) / (foot - GREAT_HILL_TOP)).clamp(0.0, 1.0);
    // All but straight, and eased at its foot.
    let plain = GREAT_HILL_TALL * share * (0.55 + 0.45 * ease(0.0, 0.5, share));
    // Down its north side three drops, each a lip and a slope to land on.
    let north = ease(110.0, 50.0, from.x.abs()) * ease(-30.0, -70.0, from.y);
    if north == 0.0 {
        return plain;
    }
    const STEP: f32 = 112.0;
    let down = (-from.y - GREAT_HILL_TOP).max(0.0);
    let step = (down / STEP).floor().min(2.0);
    let along = down - step * STEP;
    let fall = GREAT_HILL_TALL / 3.0;
    let stairs = GREAT_HILL_TALL - step * fall - fall * ease(28.0, STEP, along);
    plain + (stairs.max(0.0) - plain) * north
}

/// The snake: a ridge that winds round the butte in the south, to ride along the top of.
pub const SNAKE: [Vec2; 9] = [
    vec2(2060.0, 2760.0),
    vec2(1950.0, 2860.0),
    vec2(1880.0, 2990.0),
    vec2(1890.0, 3120.0),
    vec2(1980.0, 3240.0),
    vec2(2110.0, 3280.0),
    vec2(2230.0, 3210.0),
    vec2(2265.0, 3080.0),
    vec2(2210.0, 2960.0),
];
const SNAKE_TALL: f32 = 32.0;

fn snake(at: Vec2) -> f32 {
    static BENT: OnceLock<Vec<Vec2>> = OnceLock::new();
    let way = BENT.get_or_init(|| shape::bent(&SNAKE, false));
    let mut best = (f32::INFINITY, 0.0);
    for (index, pair) in way.windows(2).enumerate() {
        let (off, share) = off_line(at, pair[0], pair[1]);
        if off < best.0 {
            best = (off, (index as f32 + share) / (way.len() - 1) as f32);
        }
    }
    let (off, along) = best;
    // It comes up out of the ground at both ends.
    let tall = SNAKE_TALL * ease(0.0, 0.14, along) * ease(1.0, 0.86, along);
    tall * (1.0 - ease(16.0, 108.0, off))
}

/// Ground that is all hills: its middle, how far they go each way, how far apart they
/// are and how high.
const HILLY: [(Vec2, Vec2, f32, f32); 10] = [
    // East of the bowl, round the butte with a way over it.
    (vec2(3330.0, 2760.0), vec2(420.0, 300.0), 125.0, 54.0),
    // The far north-east, over the canyon.
    (vec2(4190.0, 820.0), vec2(290.0, 420.0), 125.0, 58.0),
    // Between the stunt park and the big butte.
    (vec2(1720.0, 1500.0), vec2(330.0, 200.0), 115.0, 48.0),
    // South of the west road.
    (vec2(1560.0, 2580.0), vec2(420.0, 150.0), 110.0, 44.0),
    // By the mine's road.
    (vec2(2860.0, 3320.0), vec2(330.0, 240.0), 120.0, 52.0),
    // Between the town and the dirt track.
    (vec2(4170.0, 3330.0), vec2(270.0, 270.0), 120.0, 52.0),
    // East of the tower, north of the east road, and between the ring road and the canyon.
    (vec2(3080.0, 2190.0), vec2(290.0, 170.0), 115.0, 46.0),
    (vec2(3660.0, 2100.0), vec2(170.0, 260.0), 115.0, 44.0),
    (vec2(2960.0, 1260.0), vec2(220.0, 230.0), 115.0, 42.0),
    // Inside the ring road's west bend.
    (vec2(1270.0, 2090.0), vec2(260.0, 220.0), 110.0, 44.0),
];

fn hilly(at: Vec2) -> f32 {
    let mut most = 0.0_f32;
    for (salt, (middle, reach, wide, tall)) in (71..).zip(HILLY) {
        let from = at - middle;
        let off = vec2(from.x / reach.x, from.y / reach.y).length();
        if off < 1.0 {
            most = most.max(tall * rolling(at, wide, salt) * ease(1.0, 0.55, off));
        }
    }
    most
}

/// The sea of dunes in the south-west, outside the ring road: long and gentle toward the
/// wind, and steep away from it, each with a crest to leap off.
fn dunes(at: Vec2) -> f32 {
    let there = ease(1850.0, 1550.0, at.x) * ease(2850.0, 3150.0, at.y)
        // Outside the ring road, which goes from (930, 2900) through (1700, 3700) here.
        * ease(-60.0, 120.0, (at - vec2(1120.0, 3480.0)).dot(vec2(-0.6, 0.8)));
    if there <= 0.0 {
        return 0.0;
    }
    const APART: f32 = 330.0;
    /// The share of a dune that rises.
    const RISES: f32 = 0.62;
    let along = at.dot(vec2(0.8, 0.6)) + (rolling(at, 420.0, 81) - 0.5) * 260.0;
    let share = (along / APART).rem_euclid(1.0);
    let high = if share < RISES {
        share / RISES
    } else {
        1.0 - ease(0.0, 1.0, (share - RISES) / (1.0 - RISES))
    };
    there * high * (34.0 + 34.0 * rolling(at, 300.0, 82))
}

/// The dirt track in the east, round a butte, clockwise seen from above: its west
/// side goes north and its east side south. It is bent smooth through these.
const TRACK: [Vec2; 19] = [
    vec2(4000.0, 2860.0),
    vec2(4000.0, 2700.0),
    vec2(4000.0, 2540.0),
    vec2(4000.0, 2380.0),
    vec2(4010.0, 2260.0),
    vec2(4090.0, 2170.0),
    vec2(4120.0, 2060.0),
    vec2(4110.0, 1940.0),
    vec2(4090.0, 1820.0),
    vec2(4140.0, 1720.0),
    vec2(4250.0, 1720.0),
    vec2(4315.0, 1820.0),
    vec2(4320.0, 1960.0),
    vec2(4320.0, 2300.0),
    vec2(4320.0, 2560.0),
    vec2(4320.0, 2820.0),
    vec2(4290.0, 2940.0),
    vec2(4170.0, 2990.0),
    vec2(4040.0, 2960.0),
];
/// Half the dirt track's width.
pub const TRACK_HALF: f32 = 36.0;

/// The dirt track as short straight pieces, its first place again at the end.
pub fn track() -> &'static [Vec2] {
    static BENT: OnceLock<Vec<Vec2>> = OnceLock::new();
    BENT.get_or_init(|| shape::bent(&TRACK, true))
}

/// How high the outside of a bend of the dirt track is.
const BANK_TALL: f32 = 20.0;

fn banks(at: Vec2) -> f32 {
    /// How hard each piece of the track bends, to the right more than 0, in radians a unit.
    fn bends() -> &'static [f32] {
        static BENDS: OnceLock<Vec<f32>> = OnceLock::new();
        BENDS.get_or_init(|| {
            let way = track();
            let count = way.len() - 1;
            let heading = |index: usize| (way[(index % count) + 1] - way[index % count]).angle();
            let sharp: Vec<f32> = (0..count)
                .map(|index| {
                    let (before, after) = ((index + count - 3) % count, index + 3);
                    let turn = heading(after) - heading(before);
                    let half = std::f32::consts::PI;
                    let turn = (turn + half).rem_euclid(half * 2.0) - half;
                    let long: f32 = (0..6)
                        .map(|k| {
                            let at = (before + k) % count;
                            way[at].distance(way[at + 1])
                        })
                        .sum();
                    turn / long
                })
                .collect();
            // A bank comes up slowly before its bend and goes down after it.
            (0..count)
                .map(|index| {
                    (0..9).map(|k| sharp[(index + count + k - 4) % count]).sum::<f32>() / 9.0
                })
                .collect()
        })
    }
    let way = track();
    let mut best = (f32::INFINITY, 0, 0.0);
    for (index, pair) in way.windows(2).enumerate() {
        let (off, share) = off_line(at, pair[0], pair[1]);
        if off < best.0 {
            best = (off, index, share);
        }
    }
    let (off, index, share) = best;
    if off > TRACK_HALF + 130.0 {
        return 0.0;
    }
    let (line, to) = (way[index + 1] - way[index], at - way[index]);
    // More than 0 to the right of the way it is ridden.
    let right = if line.x * to.y - line.y * to.x > 0.0 { off } else { -off };
    let next = bends()[(index + 1) % bends().len()];
    let bend = bends()[index] + (next - bends()[index]) * share;
    // The outside is to the left where it bends to the right.
    let out = if bend > 0.0 { -right } else { right };
    let hard = ease(0.0015, 0.006, bend.abs());
    let over = ease(-TRACK_HALF * 0.4, TRACK_HALF + 12.0, out);
    BANK_TALL * hard * over * ease(TRACK_HALF + 125.0, TRACK_HALF + 25.0, off)
}

/// 0 at the foot of the walls and of a butte, and 1 further off: sand piled there would
/// be a way up, and stained as a cliff's foot is.
fn off_cliffs(at: Vec2) -> f32 {
    off_buttes(at, 1.25, 130.0).min(ease(20.0, 150.0, shape::inside_walls(at)))
}

/// 0 within so many times a butte's reach, and 1 from `over` units beyond.
fn off_buttes(at: Vec2, times: f32, over: f32) -> f32 {
    (shape::BUTTES.iter())
        .map(|&(middle, reach, _)| ease(reach * times, reach * times + over, at.distance(middle)))
        .fold(1.0, f32::min)
}

/// How much of what is here a place takes, by what stands there: none where the ground
/// under a thing must lie level.
fn clear(at: Vec2) -> f32 {
    THINGS
        .iter()
        .map(|thing| {
            // A cell's width more than what has to be level.
            let from = thing.level * 0.6 + 28.0;
            ease(from, from + 50.0, at.distance(thing.at))
        })
        .fold(1.0, f32::min)
}

/// The most the ground here rises, a unit along it.
const STEEPEST: f32 = 0.66;

/// How much higher than the plain ground each corner of the land is, or lower, row by row:
/// what `over` has, brought down where one side of it is too steep to be ground.
pub fn heights() -> Vec<f32> {
    let side = CELLS as usize + 1;
    let mut high: Vec<f32> = (0..side * side)
        .map(|at| over(vec2((at % side) as f32, (at / side) as f32) * CELL as f32))
        .collect();
    // No corner is higher than the way up to it from any other: once over the land, and once
    // back, each from the four corners beside it that it has come by.
    let (next, slant) = (CELL as f32 * STEEPEST, CELL as f32 * STEEPEST * std::f32::consts::SQRT_2);
    let ways = [(-1, 0, next), (-1, -1, slant), (0, -1, next), (1, -1, slant)];
    for back in [false, true] {
        for step in 0..side * side {
            let at = if back { side * side - 1 - step } else { step };
            let (i, j) = ((at % side) as i32, (at / side) as i32);
            for (a, b, rise) in ways {
                let (a, b) = if back { (i - a, j - b) } else { (i + a, j + b) };
                let last = side as i32 - 1;
                if (0..=last).contains(&a) && (0..=last).contains(&b) {
                    high[at] = high[at].min(high[b as usize * side + a as usize] + rise);
                }
            }
        }
    }
    high
}

/// How much higher than the plain ground a place is, or lower.
fn over(at: Vec2) -> f32 {
    let inside = ease(0.0, 70.0, shape::inside_walls(at));
    if inside == 0.0 {
        return 0.0;
    }
    let snake = snake(at) * off_buttes(at, 1.25, 40.0);
    let mut high = great_hill(at).max(snake).max(banks(at)).max(cone(at));
    for jump in &JUMPS {
        high = high.max(jump.at(at));
    }
    for humps in &HUMPS {
        high = high.max(humps.at(at));
    }
    // The ways up the tower's hill keep their sides.
    high *= ease(shape::HILL_WAY + 5.0, shape::HILL_WAY + 70.0, shape::off_spokes(at));
    // What nobody laid out keeps off the roads, and off what somebody did.
    let wild = hilly(at).max(dunes(at)) * shape::beyond_road(at, 130.0) * off_cliffs(at);
    let wild = wild * (1.0 - ease(4.0, 24.0, high)) * (1.0 - runs(at));
    (high.max(wild) + bowl(at)) * clear(at) * inside
}

/// What is driven flat out in the stunt park: the run at the big jump, the line through the
/// loop and the one over the table.
const PARK: [(Vec2, Vec2, f32); 3] = [
    (vec2(400.0, 620.0), vec2(2700.0, 620.0), 60.0),
    (vec2(2250.0, 1078.0), vec2(600.0, 867.0), 50.0),
    (vec2(1950.0, 860.0), vec2(2600.0, 860.0), 50.0),
];

/// 1 on the ways in to the jumps and out of them, and round the bowl, and 0 off them:
/// the ground there is calm, so a vehicle comes to the lip straight.
pub fn runs(at: Vec2) -> f32 {
    let mut most = ease(BOWL_FOOT + 60.0, BOWL_FOOT, at.distance(BOWL));
    for (from, to, half) in PARK {
        most = most.max(ease(half + 60.0, half, off_line(at, from, to).0));
    }
    for jump in &JUMPS {
        let from = jump.lip - jump.way * (jump.up + 130.0);
        let to = jump.lip + jump.way * (jump.gap + jump.down + 70.0);
        let off = off_line(at, from, to).0;
        most = most.max(ease(jump.half + 60.0, jump.half, off));
    }
    for humps in &HUMPS {
        let to = humps.from + humps.way * (humps.apart * f32::from(humps.count));
        let off = off_line(at, humps.from - humps.way * humps.apart, to).0;
        most = most.max(ease(humps.half + 60.0, humps.half, off));
    }
    most
}

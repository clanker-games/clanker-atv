//! What grows and lies on the basin's ground, small enough to drive through:
//! grass and shrubs in clumps, and stones at the foot of cliffs. It is drawn
//! and no more: it is not solid and not in the state.

use std::sync::OnceLock;

use engine::prelude::*;

use super::shape::{self, CELL, CELLS, Ground, Kind};
use super::{BASIN, THINGS, ground, shade};

/// How far off a small thing is drawn, and over how much before that it grows
/// from nothing, so none springs up.
const REACH: f32 = 420.0;
const GROWS: f32 = 120.0;

/// How far apart the squares are that each may hold one.
const SQUARE: f32 = 34.0;

/// One small thing: its solid in the assets, where, and how large.
pub struct Small {
    pub name: &'static str,
    pub pos: Vec3,
    turn: f32,
    pub size: f32,
}

/// Every small thing, worked out once.
pub fn all() -> &'static [Small] {
    static ALL: OnceLock<Vec<Small>> = OnceLock::new();
    ALL.get_or_init(|| {
        let ground_of = Ground::get();
        let count = (BASIN / SQUARE) as i32;
        let mut out = Vec::new();
        for j in 0..count {
            for i in 0..count {
                let share = |salt: u32| shape::mixed(i, j, salt);
                let at = vec2(i as f32 + share(41), j as f32 + share(42)) * SQUARE;
                let cell = at / CELL as f32;
                let last = CELLS as usize - 1;
                let (a, b) = ((cell.x as usize).min(last), (cell.y as usize).min(last));
                let kind = ground_of.kind(a, b);
                let stands = (THINGS.iter()).any(|thing| {
                    let room = if thing.level > 200.0 { 0.75 } else { 0.55 };
                    at.distance(thing.at) < thing.level * room
                });
                let road = shape::road_edge(at);
                let bare = stands || road > -9.0 || shade::worn(at) > 0.1;
                if kind == Kind::Cliff || kind == Kind::Road || bare {
                    continue;
                }
                let cliff = ground_of.cliff(at);
                let clump =
                    shape::rolling(at, 240.0, 45) * 0.6 + shape::rolling(at, 75.0, 46) * 0.4;
                let low = (-ground_of.above(a, b) / 40.0).clamp(-0.1, 0.1);
                let (name, chance, size) = if kind == Kind::Rock || cliff < 1.1 {
                    // Fallen stone, larger the nearer the cliff it fell from, with a large
                    // shrub between here and there: no one drives here.
                    let near = 1.0 - (cliff / 1.1).min(1.0);
                    if share(43) < 0.16
                        && kind == Kind::Sand
                        && near > 0.45
                        && ground_of.over_foot(at.at_height(ground(at))) < 12.0
                    {
                        ("shrub", 0.6, 0.5 + 0.5 * share(44))
                    } else {
                        (stone(share(49)), 0.55, 0.14 + 0.4 * near * share(44))
                    }
                } else {
                    // Clumps with bare ground between, thicker in the hollows. All of it is
                    // far lower than a wheel, which goes through it.
                    let chance = shape::ease(0.52, 0.72, clump + low) * 0.75 + 0.08;
                    let kind = share(43);
                    let size = share(44);
                    if kind < 0.6 {
                        ("dry_grass", chance, 0.32 + 0.22 * size)
                    } else if kind < 0.85 {
                        ("shrub", chance, 0.26 + 0.14 * size)
                    } else {
                        (stone(share(49)), chance, 0.1 + 0.14 * size)
                    }
                };
                if share(47) >= chance || shape::inside_walls(at) < 0.0 {
                    continue;
                }
                // Down to the lowest ground under it, so no side hangs.
                let foot = [
                    vec2(1.0, 0.0),
                    vec2(-1.0, 0.0),
                    vec2(0.0, 1.0),
                    vec2(0.0, -1.0),
                ]
                .map(|way| ground(at + way * 5.0 * size))
                .into_iter()
                .fold(ground(at), f32::min);
                // None at the top of a cliff, where it would hang over the edge.
                let edge = (0..8).any(|way: u8| {
                    let way = Vec2::from_angle(f32::from(way) * std::f32::consts::FRAC_PI_4);
                    ground(at + way * 16.0) < foot - 12.0
                });
                if edge {
                    continue;
                }
                let turn = share(48) * std::f32::consts::TAU;
                out.push(Small {
                    name,
                    pos: at.at_height(foot - 0.2),
                    turn,
                    size,
                });
            }
        }
        fallen(&mut out);
        patches(&mut out);
        out
    })
}

fn stone(share: f32) -> &'static str {
    shade::STONES[(share * 3.0) as usize % 3]
}

/// Stones along the foot of the cliffs, thick in the canyon and round the hill, where the
/// foot goes in and out with the cells, and here and there at the walls and the buttes.
/// Each lies where a wheel does not come: against a face too steep for it.
fn fallen(out: &mut Vec<Small>) {
    const APART: f32 = 9.0;
    /// How high up a cliff its foot is, for a stone.
    const FOOT: f32 = 8.0;
    let ground_of = Ground::get();
    let count = (BASIN / APART) as i32;
    let over = |at: Vec2| ground_of.over_foot(at.at_height(ground(at)));
    let mut lie: Vec<(Vec2, f32)> = Vec::new();
    for (j, i) in (0..count).flat_map(|j| (0..count).map(move |i| (j, i))) {
        let share = |salt: u32| shape::mixed(i, j, salt);
        let at = vec2(i as f32 + share(121), j as f32 + share(122)) * APART;
        if ground_of.cliff(at) > 0.8 || shape::road_edge(at) > -4.0 {
            continue;
        }
        let way = ground_of.out(at).ground();
        if way.length() < 0.1 || over(at) > FOOT || over(at - way.normalized() * 7.0) < FOOT {
            continue;
        }
        let deep = shape::inside_walls(at) > 60.0 && !shape::by_a_butte(at);
        let clump = shape::rolling(at, 120.0, 123);
        let chance = if deep {
            0.35 + 0.8 * clump
        } else {
            0.9 * clump - 0.15
        };
        let size = 0.3 + 0.75 * share(124) * share(125);
        let room = lie
            .iter()
            .rev()
            .take(400)
            .all(|&(other, wide)| other.distance(at) > (wide + size) * 4.0);
        let stands = THINGS
            .iter()
            .any(|thing| at.distance(thing.at) < thing.level * 0.4);
        if share(126) > chance || !room || stands {
            continue;
        }
        lie.push((at, size));
        // On the ground before the cliff, against it.
        let at = at + way.normalized() * (3.0 * size);
        let foot = [
            vec2(0.0, 0.0),
            vec2(1.0, 0.0),
            vec2(-1.0, 0.0),
            vec2(0.0, 1.0),
            vec2(0.0, -1.0),
        ]
        .map(|way| ground(at + way * 3.0 * size))
        .into_iter()
        .fold(f32::INFINITY, f32::min);
        out.push(Small {
            name: stone(share(127)),
            pos: at.at_height(foot - 0.4),
            turn: share(128) * std::f32::consts::TAU,
            size,
        });
    }
}

/// Patches of small stones on the open sand, a few to a patch.
fn patches(out: &mut Vec<Small>) {
    const APART: f32 = 105.0;
    let ground_of = Ground::get();
    let count = (BASIN / APART) as i32;
    for (j, i) in (0..count).flat_map(|j| (0..count).map(move |i| (j, i))) {
        let share = |salt: u32| shape::mixed(i, j, salt);
        if share(91) > 0.7 {
            continue;
        }
        let middle = vec2(i as f32 + share(92), j as f32 + share(93)) * APART;
        let long = Vec2::from_angle(share(94) * std::f32::consts::TAU);
        for k in 0..5 + (share(95) * 7.0) as i32 {
            let share = |salt: u32| shape::mixed(i * 64 + k, j, salt);
            // Nearer the middle more of them, and the patch longer than it is wide.
            let off = vec2(share(96) - 0.5, share(97) - 0.5) * (0.4 + share(98));
            let at = middle + long * (off.x * 58.0) + vec2(-long.y, long.x) * (off.y * 26.0);
            let cell = at / CELL as f32;
            let last = CELLS as usize - 1;
            if at.x < 0.0 || at.y < 0.0 || shape::inside_walls(at) < 30.0 {
                continue;
            }
            let (a, b) = ((cell.x as usize).min(last), (cell.y as usize).min(last));
            let stands = (THINGS.iter()).any(|thing| at.distance(thing.at) < thing.level * 0.6);
            let sand = ground_of.kind(a, b) == Kind::Sand && ground_of.cliff(at) > 1.2;
            if stands || !sand || shape::road_edge(at) > -6.0 || shade::worn(at) > 0.1 {
                continue;
            }
            let name = stone(share(99));
            let size = 0.06 + 0.11 * share(100) * share(101);
            let turn = share(102) * std::f32::consts::TAU;
            out.push(Small {
                name,
                pos: at.at_height(ground(at) - 0.15),
                turn,
                size,
            });
        }
    }
}

/// Draws what is near `eye`.
pub fn draw(d: &mut DrawList, eye: Vec3) {
    for (index, small) in (0..).zip(all()) {
        // The smallest are under a pixel long before the others.
        let reach = if small.size < 0.18 {
            REACH * 0.6
        } else {
            REACH
        };
        let off = small.pos.ground().distance(eye.ground());
        if off < reach {
            let size = small.size * ((reach - off) / GROWS).min(1.0);
            d.solid(small.name, small.pos)
                .turn(small.turn)
                .scale(size)
                .tag("small", index);
        }
    }
}

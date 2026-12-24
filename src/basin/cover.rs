//! What stands on the open ground to steer round and to hide behind: tall
//! cacti, trees and boulders. Each is solid, so none stands on a road, on the
//! way in to a jump or out of one, or on the line of a run.

use std::sync::OnceLock;

use engine::prelude::*;
use physics::prelude::*;

use super::shape::{self, CELL, CELLS, Ground, Kind};
use super::{BASIN, THINGS, assets, ground, hills};
use crate::challenges::{CANS, RUNS};
use crate::start::Start;
use crate::travel::Map;

/// The id of the first one's body.
pub const FIRST_COVER: u32 = 100;

/// How far apart the squares are that each may hold one.
const SQUARE: f32 = 175.0;
/// How far off one is drawn, and over how much before that it grows from nothing.
pub(super) const REACH: f32 = 1500.0;
const GROWS: f32 = 200.0;

/// One of them.
pub struct Cover {
    pub name: &'static str,
    pub pos: Vec3,
    pub turn: f32,
    pub size: f32,
}

/// All of it, worked out once.
pub fn all() -> &'static [Cover] {
    static ALL: OnceLock<Vec<Cover>> = OnceLock::new();
    ALL.get_or_init(|| {
        let count = (BASIN / SQUARE) as i32;
        let mut out = Vec::new();
        for (j, i) in (0..count).flat_map(|j| (0..count).map(move |i| (j, i))) {
            let share = |salt: u32| shape::mixed(i, j, salt);
            let at = vec2(i as f32 + share(201), j as f32 + share(202)) * SQUARE;
            if share(203) > 0.46 || !is_free(at) {
                continue;
            }
            let (name, size) = match share(204) {
                kind if kind < 0.42 => ("saguaro", 1.1 + 0.5 * share(205)),
                kind if kind < 0.62 => ("joshua", 1.0 + 0.4 * share(205)),
                kind if kind < 0.74 => ("dead_tree", 1.0 + 0.4 * share(205)),
                _ => ("boulder", 0.55 + 0.5 * share(205)),
            };
            // Down to the lowest ground under it, so no side hangs.
            let foot = [vec2(1.0, 0.0), vec2(-1.0, 0.0), vec2(0.0, 1.0), vec2(0.0, -1.0)]
                .map(|way| ground(at + way * 8.0 * size))
                .into_iter()
                .fold(ground(at), f32::min);
            out.push(Cover {
                name,
                pos: at.at_height(foot),
                turn: share(206) * std::f32::consts::TAU,
                size,
            });
        }
        out
    })
}

/// Whether one may stand at a place.
fn is_free(at: Vec2) -> bool {
    let last = CELLS as usize - 1;
    let cell = at / CELL as f32;
    let (i, j) = ((cell.x as usize).min(last), (cell.y as usize).min(last));
    let ground_of = Ground::get();
    let on_a_line = RUNS.iter().filter(|run| run.map == Map::Basin).any(|run| {
        let mut from = run.gate - Vec2::from_angle(run.heading) * 160.0;
        std::iter::once(run.gate).chain(run.places.iter().copied()).any(|to| {
            let off = shape::off_line(at, from, to).0;
            from = to;
            off < 60.0
        })
    });
    ground_of.kind(i, j) == Kind::Sand
        && ground_of.cliff(at) > 1.3
        && shape::inside_walls(at) > 40.0
        && shape::road_edge(at) < -30.0
        && hills::runs(at) < 0.02
        && !on_a_line
        && !(THINGS.iter()).any(|thing| thing.at.distance(at) < thing.level * 0.8 + 30.0)
        && !CANS.iter().any(|&(place, _)| place.distance(at) < 60.0)
        && !Start::BASIN.iter().any(|start| start.place().0.ground().distance(at) < 220.0)
}

/// Puts it in the physics: a post a plant, and a hull a boulder.
pub(super) fn build(physics: &mut Physics3) {
    for (id, one) in (FIRST_COVER..).zip(all()) {
        let turn = Turn3::about_z(one.turn);
        let (shape, pos) = if one.name == "boulder" {
            (Shape3::hull_of(assets(), one.name, one.size), one.pos)
        } else {
            let (radius, height) = (2.6 * one.size, 34.0 * one.size);
            (Shape3::Cylinder { radius, height }, one.pos + vec3(0.0, 0.0, height / 2.0 - 2.0))
        };
        physics.add(id, NewBody3::fixed(shape, pos).turn(turn));
    }
}

/// Draws what is within `reach` of `eye`.
pub(super) fn draw(d: &mut DrawList, eye: Vec3, reach: f32) {
    for (id, one) in (FIRST_COVER..).zip(all()) {
        let off = one.pos.ground().distance(eye.ground());
        if off < reach {
            let size = one.size * ((reach - off) / GROWS).min(1.0);
            d.solid(one.name, one.pos).turn(one.turn).scale(size).tag("cover", id);
        }
    }
}

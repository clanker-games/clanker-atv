//! The bar of keys at the bottom of a seat's picture, and when it shows.
//!
//! What a player learns once makes way for the land: the driving keys show for
//! the first seconds of a ride, and come back when a vehicle gets nowhere, since
//! whoever drives it is stuck, lost or looking round. The map and the next
//! vehicle are among them then, where they are of use. The keys for tricks show
//! in a jump with time for one, and how to get back up whenever one lies.
//!
//! It is in the state, a [`Keys`] a seat, and no rule of the driving reads it.

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::crash::Rider;
use crate::ride::{Kind, LANDING_AIR};
use crate::{World, ground};

pub const BAR: HintBar = HintBar {
    actions: World::ACTIONS,
    ..HintBar::new(Rect::new(0.0, 349.0, 640.0, 11.0))
};

/// A vehicle this near to where it was, in units, has got nowhere. It is more
/// than one shakes by with its gas held against a wall.
const NOWHERE: f32 = 30.0;

/// When the bar shows, in seconds: `[keys]` of the tuning, which explains them.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shows {
    pub first: f32,
    pub stuck: f32,
    pub after: f32,
    pub air: f32,
}

impl Shows {
    pub(crate) fn check(&self) -> Result<(), String> {
        let all = [self.first, self.stuck, self.after, self.air];
        if all.iter().all(|seconds| (0.0..=600.0).contains(seconds)) {
            Ok(())
        } else {
            Err(format!("[keys] has a time that is not from 0 to 600 seconds: {self:?}"))
        }
    }
}

/// What a seat's bar goes by.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Keys {
    /// Seconds left that the driving keys show for.
    pub left: f32,
    /// Where the vehicle last got to, and for how many seconds it has been there.
    pub at: Vec3,
    pub there: f32,
    /// Whether this jump has time for a trick. It holds until the wheels are
    /// down, so the bar does not come and go on the way.
    pub jump: bool,
}

impl Keys {
    /// Those of a player who has yet to ride off.
    pub fn first(shows: &Shows) -> Keys {
        Keys { left: shows.first, at: Vec3::ZERO, there: 0.0, jump: false }
    }
}

/// How long one falls until it is `high` units lower, going up at `up` now.
fn falls_for(high: f32, up: f32, gravity: f32) -> f32 {
    let gravity = gravity.max(1.0);
    (up + (up * up + 2.0 * gravity * high.max(0.0)).sqrt()) / gravity
}

impl World {
    /// Counts for every seat's bar, once the step is done.
    pub(crate) fn follow_keys(&mut self) {
        let (shows, map) = (self.tuning.keys, self.start.map());
        for (seat, player) in self.seats.iter_mut().enumerate() {
            let (Some(player), Some(body)) = (player, self.physics.body(seat as u32)) else {
                continue;
            };
            let (ride, keys) = (&player.ride, &mut player.keys);
            let on = player.rider == Rider::On;
            let picks = self.travel.seats.get(seat).is_some_and(|choice| choice.open.is_some());
            // The time counts only while they could read it and drive.
            if !player.ridden || !on || picks {
                (keys.at, keys.there, keys.jump) = (body.pos, 0.0, false);
                continue;
            }
            if (body.pos - keys.at).length() > NOWHERE {
                (keys.at, keys.there) = (body.pos, 0.0);
            } else {
                keys.there = (keys.there + DT).min(shows.stuck);
            }
            keys.left = (keys.left - DT).max(0.0);
            if keys.there >= shows.stuck {
                keys.left = keys.left.max(shows.after);
            }
            // One that lies or slides on its side has its wheels off the ground too.
            let flies = ride.air > LANDING_AIR && ride.lies == 0 && ride.righting == 0;
            keys.jump = flies && (keys.jump || {
                let under = ground(map, body.pos.ground()).unwrap_or(0.0) + ride.vehicle().stands();
                falls_for(body.pos.z - under, body.vel.z, self.tuning.gravity) >= shows.air
            });
        }
    }

    /// What a seat's bar says now, and nothing for no bar.
    pub fn hints(&self, seat: usize) -> Vec<Hint> {
        let mut hints = Vec::new();
        if let Some(hints) = self.map_hints(seat) {
            return BAR.fit(hints);
        }
        let Some(player) = self.seat(seat) else {
            return hints;
        };
        if player.rider != Rider::On {
            if matches!(player.rider, Rider::Down { .. }) {
                hints.push(Hint::key("{slide}", "get back on"));
            }
            return BAR.fit(hints);
        }
        if player.ride.lies > 10 {
            hints.push(Hint::key("{slide}", "get back up"));
        } else if player.keys.jump {
            hints.push(Hint::key("^v", "lean"));
            if player.ride.kind != Kind::Truck {
                hints.push(Hint::key("{trick}", "trick"));
            }
            if self.tuning.handling(player.ride.kind).roll_turn > 0.0 {
                hints.push(Hint::key("{trick}+<>", "roll"));
            } else {
                hints.push(Hint::key("{big_trick}", "big trick, each with <>^v too"));
            }
            hints.push(Hint::key("{slide}+<>", "spin"));
        } else if player.keys.left > 0.0 {
            hints.push(Hint::key(buttons::A, "gas"));
            hints.push(Hint::key("v", "brake"));
            hints.push(Hint::key("<>", "steer"));
            hints.push(Hint::key("{slide}", "slide"));
            hints.push(Hint::key("{lean_back}", "lean back"));
            hints.push(Hint::key("{lean_forward}", "forward"));
            if self.next_kind(seat).is_some() {
                // Before what the bar leaves out when it is full.
                hints.insert(3, Hint::key("{map}", "map"));
                hints.push(Hint::key(buttons::START, "next vehicle"));
            }
        }
        BAR.fit(hints)
    }
}

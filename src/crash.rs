//! Crashes: a rider thrown off, tumbling, and getting back on.
//!
//! A rider sits on their vehicle as a drawing alone, `garage::seated`. One who
//! lands too hard, too far off the slope, or on anything but the wheels, comes
//! off as a ragdoll: a body in the physics for each part drawn, held together at
//! the neck, shoulders, elbows, hips and knees. The tuning says how bad a
//! landing throws them, `land_angle` and `land_speed` of each vehicle, and how
//! long they are down. Then the ragdoll is taken away, its last places are kept,
//! and the parts are drawn on their way from there to the seat while the vehicle
//! is put on its wheels.
//!
//! The parts are in the state, so every player of a match sees the same fall.
//! They are there only while a rider is down. Wheels, walls and the camera look
//! past them, by [`ray_past_riders`]: a chassis shoves one, and no vehicle rides
//! up on it.

use std::f32::consts::{FRAC_PI_2, PI};

use engine::prelude::*;
use physics::prelude::*;
use serde::{Deserialize, Serialize};

use crate::garage::{LENGTHS, LIMBS, Limb, METER, SIDES, placed, posed, seated};
use crate::ride::{LANDING_AIR, Landing, cross, unit};
use crate::seat::{SEATS, Seat};
use crate::{Event, Map, Tuning, World, ground};

/// The first id of the riders' parts among the bodies, [`LIMBS`] for each seat.
/// All else in the physics has a lower one.
const FIRST_PART: u32 = 100_000;

/// Past this tilt, in radians, with its chassis on the ground and not all of its
/// wheels, a vehicle that came down so has crashed, and one that did not, on its
/// way up a wall say, has gone over: either way its rider is off.
const GONE_OVER: (f32, f32) = (1.0, 1.3);
/// A rider slower than this lies still, in units a second.
const STILL: f32 = 12.0;
/// How fast one goes back to the seat, in steps: at least, and for each unit of
/// the way, and at most.
const BACK_ON: (f32, f32, f32) = (28.0, 0.12, 70.0);
/// How much of how hard they came down throws them back up.
const BOUNCE: f32 = 0.2;
/// How fast they tumble, in radians a second: the way the vehicle leaned over
/// the ground, for all of a lean, and the way they were going.
const TUMBLE: (f32, f32) = (7.0, 2.0);

/// Each part's shape: how thick it is, how far in from its origin and from its
/// end it begins and stops, and its mass in kilograms. A limb stops short of its
/// joints, so it can fold there.
struct Build {
    radius: f32,
    from: f32,
    short: f32,
    mass: f32,
}

const fn build(radius: f32, from: f32, short: f32, mass: f32) -> Build {
    Build { radius, from, short, mass }
}

const BUILDS: [Build; LIMBS] = [
    build(1.4, -0.7, 0.2, 36.0),
    build(1.3, 0.2, 0.0, 6.0),
    build(0.55, 0.0, 0.6, 3.0),
    build(0.5, 0.6, -0.4, 2.0),
    build(0.7, 0.0, 0.8, 9.0),
    build(0.6, 0.7, -0.3, 5.0),
    build(0.55, 0.0, 0.6, 3.0),
    build(0.5, 0.6, -0.4, 2.0),
    build(0.7, 0.0, 0.8, 9.0),
    build(0.6, 0.7, -0.3, 5.0),
];

/// How far a head nods either way, and how far an elbow and a knee open and
/// shut, in radians from straight.
const NOD: (f32, f32) = (-0.6, 0.7);
const FOLD: (f32, f32) = (0.05, 2.3);
/// What keeps a leg from swinging up behind: a line from in front of the belly,
/// from the hips, to the knee, and its length.
const BELLY: Vec3 = vec3(3.0, 1.0, 1.0);
const LEASH: f32 = 6.5;

/// Where a player is to their vehicle.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "is", rename_all = "snake_case")]
pub enum Rider {
    /// On it, and driving.
    #[default]
    On,
    /// Off it, their parts in the physics, for this many steps now.
    Down { steps: u32 },
    /// On their way back to it, `steps` of `of` done, from where they lay.
    Mounting { steps: u32, of: u32, from: Box<[Limb; LIMBS]> },
}

/// The body of a part of a seat's rider.
pub fn part(seat: usize, limb: usize) -> u32 {
    FIRST_PART + (seat * LIMBS + limb) as u32
}

/// Whether a body is a part of a rider who is down.
pub fn is_part(id: u32) -> bool {
    id >= FIRST_PART
}

/// The first body between two places that is not a part of a rider, leaving out
/// `skip`: [`Physics3::ray`], and on past whoever lies in the way.
pub fn ray_past_riders(
    physics: &Physics3,
    from: Vec3,
    to: Vec3,
    skip: Option<u32>,
) -> Option<RayHit3> {
    /// No part is as thick as this many of these, and no more are in a line.
    const STRIDE: f32 = 1.5;
    const MOST: usize = 24;
    let hit = physics.ray(from, to, skip)?;
    if !is_part(hit.body) {
        return Some(hit);
    }
    let length = (to - from).length();
    let way = (to - from) * (1.0 / length);
    let mut gone = hit.distance;
    for _ in 0..MOST {
        gone += STRIDE;
        if gone >= length {
            return None;
        }
        let hit = physics.ray(from + way * gone, to, skip)?;
        if !is_part(hit.body) {
            // One it starts inside of began within the last stride.
            return Some(RayHit3 { distance: gone + hit.distance, ..hit });
        }
        gone += hit.distance;
    }
    None
}

/// The turn from a part's body, whose capsule stands along z, to the part as it
/// is drawn, whose length is along x if it is a limb.
fn lies(limb: usize) -> Turn3 {
    if limb < SIDES[0] {
        Turn3::NONE
    } else {
        Turn3::about(vec3(0.0, 1.0, 0.0), FRAC_PI_2)
    }
}

/// How long a part's capsule is, and how far its middle is from its origin.
fn capsule(limb: usize) -> (f32, f32) {
    let Build { radius, from, short, .. } = BUILDS[limb];
    let height = (LENGTHS[limb] - from - short).max(radius * 2.0 + 0.1);
    (height, from + height / 2.0)
}

/// Which way a part's length goes, as it is turned.
fn line(limb: usize, turn: Turn3) -> Vec3 {
    if limb < SIDES[0] {
        turn.apply(vec3(0.0, 0.0, 1.0))
    } else {
        turn.apply(vec3(1.0, 0.0, 0.0))
    }
}

/// The middles of the two round ends of a part, and how thick it is.
fn ends(limb: usize, at: &Limb) -> ([Vec3; 2], f32) {
    let (height, middle) = capsule(limb);
    let radius = BUILDS[limb].radius;
    let (line, half) = (line(limb, at.turn), height / 2.0 - radius);
    ([at.at + line * (middle - half), at.at + line * (middle + half)], radius)
}

/// The body of a part, there as it is drawn.
fn body(limb: usize, at: &Limb) -> NewBody3 {
    let Build { radius, mass, .. } = BUILDS[limb];
    let (height, middle) = capsule(limb);
    let volume = PI * radius * radius * (height - radius * 2.0 / 3.0);
    NewBody3::dynamic(
        Shape3::Capsule { radius, height },
        at.at + line(limb, at.turn) * middle,
    )
    .turn(at.turn * lies(limb))
    .density(mass / volume)
    .friction(0.7)
    .restitution(0.15)
    .damping(0.1, 2.5)
    .bullet()
}

/// The parts of a rider who is down as they are now, and None for one who is not.
pub fn fallen(physics: &Physics3, seat: usize) -> Option<[Limb; LIMBS]> {
    let mut limbs = [Limb { at: Vec3::ZERO, turn: Turn3::NONE }; LIMBS];
    for (index, limb) in limbs.iter_mut().enumerate() {
        let body = physics.body(part(seat, index))?;
        limb.turn = body.turn * lies(index).inverse();
        limb.at = body.pos - line(index, limb.turn) * capsule(index).1;
    }
    Some(limbs)
}

/// Joins the parts of a rider who has just been put in the physics.
fn join(physics: &mut Physics3, seat: usize, limbs: &[Limb; LIMBS]) {
    let id = |limb: usize| part(seat, limb);
    let trunk = limbs[0];
    let across = trunk.turn.apply(vec3(0.0, 1.0, 0.0));
    // The head may sit bent already, and nods from upright.
    let bent = {
        let (chest, head) = (line(0, trunk.turn), line(1, limbs[1].turn));
        trig::atan2(cross(chest, head).dot(across), chest.dot(head))
    };
    let nod = (NOD.0.min(bent) - bent, NOD.1.max(bent) - bent);
    physics.hinge(id(1), Some(id(0)), limbs[1].at, across, Some(nod));
    for (side, from) in [-1.0, 1.0].into_iter().zip(SIDES) {
        for (upper, lower) in [(from, from + 1), (from + 2, from + 3)] {
            physics.join(id(upper), NewJoint3::ball(id(upper), Some(id(0)), limbs[upper].at));
            let (one, two) = (line(upper, limbs[upper].turn), line(lower, limbs[lower].turn));
            let about = cross(one, two);
            let folded = trig::atan2(about.length(), one.dot(two));
            let axis = if about.length() > 1e-3 { about } else { across };
            let limits = (FOLD.0.min(folded) - folded, FOLD.1.max(folded) - folded);
            physics.hinge(id(lower), Some(id(upper)), limbs[lower].at, axis, Some(limits));
        }
        let belly = trunk.at + trunk.turn.apply(vec3(BELLY.x, BELLY.y * side, BELLY.z));
        let knee = limbs[from + 3].at;
        let length = LEASH.max((knee - belly).length());
        physics.join(id(from + 3), NewJoint3::rope(id(from + 2), knee, Some(id(0)), belly, length));
    }
}

/// Takes a seat's rider out of the physics, if they are there.
pub(crate) fn clear(physics: &mut Physics3, seat: usize) {
    for limb in 0..LIMBS {
        physics.remove(part(seat, limb));
    }
}

/// How far off a vehicle its rider must be put, along `way`, to be clear of its
/// chassis: their parts, given in the scene, moved until none is in the box.
fn off(limbs: &[Limb; LIMBS], body: &Body3, chassis: Vec3, way: Vec3) -> f32 {
    const STRIDE: f32 = 0.5;
    const MOST: u8 = 100;
    let back = body.turn.inverse();
    let inside = |far: f32| {
        limbs.iter().enumerate().any(|(index, limb)| {
            let (ends, radius) = ends(index, limb);
            let middle = (ends[0] + ends[1]) * 0.5;
            [ends[0], middle, ends[1]].into_iter().any(|at| {
                let at = back.apply(at + way * far - body.pos);
                at.x.abs() < chassis.x / 2.0 + radius
                    && at.y.abs() < chassis.y / 2.0 + radius
                    && at.z.abs() < chassis.z / 2.0 + radius
            })
        })
    };
    let mut far = 0.0;
    for _ in 0..MOST {
        if !inside(far) {
            break;
        }
        far += STRIDE;
    }
    far
}

/// Throws a rider off their vehicle, which came down on ground that faces
/// `normal`, `into` it as fast as this.
pub(crate) fn throw(
    seat: usize,
    player: &mut Seat,
    physics: &mut Physics3,
    tuning: &Tuning,
    map: Map,
    (normal, into): (Vec3, f32),
) {
    let Some(vehicle) = physics.body(seat as u32).copied() else {
        return;
    };
    let kind = player.ride.vehicle();
    let up = vehicle.turn.apply(vec3(0.0, 0.0, 1.0));
    let going = vehicle.vel.ground();
    let ahead = if going.length() > 10.0 { going.normalized().at_height(0.0) } else { Vec3::ZERO };
    let side = Vec2::from_angle(vehicle.turn.heading() + FRAC_PI_2).at_height(0.3);

    // Off the top of it, and from under one that is over, out the way it goes or
    // to a side, wherever there is room.
    let sits = posed(kind, player.ride.lean, &player.ride.poses(), &player.tricks.posing);
    let sits = placed(&sits, vehicle.pos, vehicle.turn);
    let ways = [
        if up.z > 0.2 { up } else { Vec3::ZERO },
        ahead + vec3(0.0, 0.0, 0.3),
        side,
        vec3(-side.x, -side.y, side.z),
    ];
    let clear = |way: Vec3| {
        let way = (way.length() > 0.5).then(|| unit(way))?;
        let far = off(&sits, &vehicle, kind.chassis, way);
        let to = vehicle.pos + way * (far + kind.chassis.length() / 2.0);
        ray_past_riders(physics, vehicle.pos, to, Some(vehicle.id)).is_none().then_some(way * far)
    };
    let over = vec3(0.0, 0.0, 1.0);
    let moved = (ways.into_iter().find_map(clear))
        .unwrap_or_else(|| over * off(&sits, &vehicle, kind.chassis, over));
    let mut limbs = sits.map(|limb| Limb { at: limb.at + moved, ..limb });
    // And none of them in the ground.
    let sunk = (limbs.iter().enumerate())
        .flat_map(|(index, limb)| {
            let (ends, radius) = ends(index, limb);
            ends.map(|end| ground(map, end.ground()).map_or(0.0, |high| high + radius - end.z))
        })
        .fold(0.0, f32::max);
    for limb in &mut limbs {
        limb.at.z += sunk;
    }

    // They go on as the vehicle went, but off the ground, and over the way it
    // leaned.
    let hard = (into / tuning.handling(player.ride.kind).land_speed.max(1.0)).min(1.0);
    let down = vehicle.vel.dot(normal).min(0.0);
    let vel = vehicle.vel
        - normal * (down * (1.0 + BOUNCE))
        + over * (tuning.crash_toss * (0.35 + 0.65 * hard));
    let leaned = up - normal * up.dot(normal);
    let spin = cross(normal, leaned * TUMBLE.0 + ahead * TUMBLE.1) + vehicle.spin * 0.4;
    let middle = limbs[0].at + line(0, limbs[0].turn) * (LENGTHS[0] / 2.0);

    clear_and_add(seat, physics, &limbs, |at| (vel + cross(spin, at - middle), spin));
    player.rider = Rider::Down { steps: 0 };
}

fn clear_and_add(
    seat: usize,
    physics: &mut Physics3,
    limbs: &[Limb; LIMBS],
    moves: impl Fn(Vec3) -> (Vec3, Vec3),
) {
    clear(physics, seat);
    for (index, limb) in limbs.iter().enumerate() {
        let body = body(index, limb);
        let (vel, spin) = moves(body.pos);
        physics.add(part(seat, index), body.velocity(vel).spin(spin));
    }
    join(physics, seat, limbs);
}

/// `share` of the way from one place to another, over a hop, turning the short
/// way round.
fn between(from: &Limb, to: &Limb, share: f32) -> Limb {
    let far = (to.at - from.at).length();
    let hop = (4.0 * share * (1.0 - share)) * (far * 0.2).min(METER);
    let (a, b) = (from.turn, to.turn);
    let near = if a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w < 0.0 { -1.0 } else { 1.0 };
    let (s, t) = (f64::from(1.0 - share), f64::from(share) * near);
    let turn = Turn3::new(
        a.x * s + b.x * t,
        a.y * s + b.y * t,
        a.z * s + b.z * t,
        a.w * s + b.w * t,
    );
    Limb {
        at: from.at + (to.at - from.at) * share + vec3(0.0, 0.0, hop),
        turn: turn.unit().unwrap_or(b),
    }
}

/// How far on their way they are, easing in and out.
fn eased(steps: u32, of: u32) -> f32 {
    let share = (steps as f32 / of.max(1) as f32).min(1.0);
    share * share * (3.0 - 2.0 * share)
}

impl World {
    /// The parts of a seat's rider while they are off their vehicle.
    pub fn off_it(&self, seat: usize) -> Option<[Limb; LIMBS]> {
        let player = self.seat(seat)?;
        match &player.rider {
            Rider::On => None,
            Rider::Down { .. } => fallen(&self.physics, seat),
            Rider::Mounting { steps, of, from } => {
                let body = self.physics.body(seat as u32)?;
                let sits = seated(player.ride.vehicle(), player.ride.lean, &player.ride.poses());
                let (sits, share) = (placed(&sits, body.pos, body.turn), eased(*steps, *of));
                Some(std::array::from_fn(|index| between(&from[index], &sits[index], share)))
            }
        }
    }

    /// What a seat's camera follows: the vehicle, or its rider while they are off
    /// it, and from one to the other as they get back on.
    pub fn followed(&self, seat: usize) -> Option<Vec3> {
        let body = self.physics.body(seat as u32)?;
        match &self.seat(seat)?.rider {
            Rider::On => Some(body.pos),
            Rider::Down { .. } => self.physics.body(part(seat, 0)).map(|trunk| trunk.pos),
            Rider::Mounting { steps, of, from } => {
                let from = from[0].at + line(0, from[0].turn) * capsule(0).1;
                Some(from + (body.pos - from) * eased(*steps, *of))
            }
        }
    }

    /// Before the vehicles are driven: throws whoever has crashed since the last
    /// step in a way their wheels did not feel, and brings back whoever has lain
    /// long enough. `asked` is each seat's wish to get up now.
    pub(crate) fn falls(&mut self, asked: &[bool; SEATS], events: &mut Vec<Event>) {
        let map = self.start.map();
        for (seat, asked) in asked.iter().enumerate() {
            let Some(player) = &mut self.seats[seat] else {
                continue;
            };
            let vehicle = seat as u32;
            let Some(body) = self.physics.body(vehicle).copied() else {
                continue;
            };
            let handling = self.tuning.handling(player.ride.kind);
            match &mut player.rider {
                Rider::On => {
                    let jolt = std::mem::take(&mut player.jolt);
                    if !player.ridden || !handling.throws() || player.ride.righting > 0 {
                        continue;
                    }
                    let tilt = body.turn.tilt();
                    let held = player.ride.grounded() == player.ride.wheels.len();
                    let most = if jolt > 0.0 { GONE_OVER.0 } else { GONE_OVER.1 };
                    let over = tilt > most && !held;
                    let over = over && {
                        let touches = self.physics.touching(vehicle);
                        touches.iter().any(|touch| !is_part(touch.other) && touch.normal.z > 0.2)
                    };
                    if !over && jolt < handling.land_speed {
                        continue;
                    }
                    let up = vec3(0.0, 0.0, 1.0);
                    throw(seat, player, &mut self.physics, &self.tuning, map, (up, jolt));
                    events.push(Event::Thrown { vehicle, into: jolt, angle: tilt });
                }
                Rider::Down { steps } => {
                    *steps += 1;
                    let down = *steps as f32 * DT;
                    let trunk = self.physics.body(part(seat, 0)).copied();
                    let lost = trunk.is_none_or(|trunk| {
                        let high = ground(map, trunk.pos.ground());
                        high.is_none_or(|high| trunk.pos.z < high - METER)
                    });
                    let still = trunk.is_none_or(|trunk| trunk.vel.length() < STILL);
                    let rested = down >= self.tuning.crash_least && (still || *asked);
                    if !(lost || rested || down >= self.tuning.crash_most) {
                        continue;
                    }
                    if let Some(from) = fallen(&self.physics, seat) {
                        let far = (from[0].at - body.pos).length();
                        let of = (BACK_ON.0 + far * BACK_ON.1).min(BACK_ON.2) as u32;
                        player.rider = Rider::Mounting { steps: 0, of, from: Box::new(from) };
                    } else {
                        player.rider = Rider::On;
                    }
                    clear(&mut self.physics, seat);
                    player.ride.stand_up(&self.physics);
                }
                Rider::Mounting { steps, of, .. } => {
                    *steps += 1;
                    if *steps >= *of && player.ride.righting == 0 {
                        player.rider = Rider::On;
                        events.push(Event::BackOn { vehicle });
                    }
                }
            }
        }
    }

    /// After the physics steps: how hard each vehicle's chassis was stopped by
    /// what it struck as it came down, from its velocities before the step.
    pub(crate) fn feel_jolts(&mut self, hits: &[Hit3], before: &[Vec3; SEATS]) {
        for (seat, before) in before.iter().enumerate() {
            let vehicle = seat as u32;
            let struck = hits.iter().any(|hit| {
                (hit.a == vehicle && !is_part(hit.b)) || (hit.b == vehicle && !is_part(hit.a))
            });
            if let (true, Some(player), Some(body)) =
                (struck, &mut self.seats[seat], self.physics.body(vehicle))
                && player.rider == Rider::On
                && player.ride.air >= LANDING_AIR
            {
                player.jolt = (body.vel - *before).length();
            }
        }
    }
}

/// Throws the rider of a landing that was too bad to ride out, or who was still
/// out in a trick.
pub(crate) fn land(
    seat: usize,
    player: &mut Seat,
    physics: &mut Physics3,
    tuning: &Tuning,
    map: Map,
    landing: &Landing,
) -> bool {
    let handling = tuning.handling(player.ride.kind);
    let late = handling.throws() && player.tricks.reach() > tuning.tricks.late;
    let bad = landing.strain(handling) > 1.0 || late;
    if !(bad && player.ridden && player.rider == Rider::On) {
        return false;
    }
    throw(seat, player, physics, tuning, map, (landing.normal, landing.into));
    true
}

//! Getting back on: a rider who has lain long enough gets up off the ground and
//! springs into the seat.
//!
//! How a body gets up, and how it goes from one pose to the next, is the engine's
//! `people` (its A210). The spring is this game's own, [`tucked`]. All of it takes
//! as long as `crash.rs` says and changes nothing there: a [`Mount`] is only seen,
//! and is in the state so that every player of a match sees the same.

use engine::people::{Frame, Hold, Lies, Person, Pose, Walk, rising};
use engine::prelude::*;
use physics::prelude::*;
use serde::{Deserialize, Serialize};

use crate::World;
use crate::crash::{Rider, ray_past_riders};
use crate::garage::{LENGTHS, LIMBS, Limb, METER, RIDER, frame_of, joints, limbs, pose, turn_of_frame};
use crate::seat::SEATS;

/// How a rider stands, which getting up goes toward.
const WALK: Walk = Walk { turns: 0.13, ..Walk::PLAIN };
/// The move of the spring, by its number.
const SPRINGS: u32 = 1;

/// How much of the way back is getting up, and at most how many steps of it. The
/// rest is the spring.
const UP: (f32, f32) = (0.45, 26.0);
/// How far up they get before they spring: their knees are still bent.
const RISEN: f32 = 0.8;
/// From this much of getting up on, they turn to the vehicle.
const TURNS: f32 = 0.4;
/// How high they spring: at least, for each unit of the way, and at most.
const SPRING: (f32, f32, f32) = (0.6 * METER, 0.1, 1.6 * METER);
/// By this much of the spring they are turned as the vehicle is.
const FACES: f32 = 0.75;

/// A rider on their way back.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mount {
    person: Person,
    lies: Lies,
    /// Where they stand up, between their feet, and the way they face first.
    feet: Vec3,
    heading: f32,
    /// The middle of the trunk as they lay, which the camera leaves from.
    from: Vec3,
}

/// Where the seat is: the vehicle's body, and how its rider is held on it.
struct Saddle {
    at: Vec3,
    turn: Turn3,
    sits: Pose,
}

/// `share` of the way, slow at both ends.
fn smooth(share: f32) -> f32 {
    share * share * (3.0 - 2.0 * share)
}

/// How many steps of `of` go to getting up.
fn rises(of: u32) -> u32 {
    (of as f32 * UP.0).min(UP.1) as u32
}

/// How far through the spring they are, from 0 to 1.
fn sprung(steps: u32, of: u32) -> f32 {
    let up = rises(of);
    (steps.saturating_sub(up) as f32 / of.saturating_sub(up).max(1) as f32).min(1.0)
}

/// What a rider stands on near a place.
fn floor(physics: &Physics3, vehicle: u32, at: Vec3) -> Option<f32> {
    let (from, to) = (at + vec3(0.0, 0.0, 0.8 * METER), at - vec3(0.0, 0.0, 1.5 * METER));
    ray_past_riders(physics, from, to, Some(vehicle)).map(|hit| hit.at.z)
}

/// In the middle of the spring: the knees up and apart, to clear the vehicle, and
/// the hands out for the bars.
fn tucked(sits: &Pose) -> Pose {
    let mut to = *sits;
    let by = vec3(-1.5, 0.0, 2.5);
    (to.hips, to.neck) = (sits.hips + by, sits.neck + by);
    for (side, sign) in [-1.0, 1.0].into_iter().enumerate() {
        to.hands[side] = sits.hands[side] + vec3(-1.0, sign * 1.2, 2.8);
        to.elbows[side] = vec3(-0.4, sign, 0.0);
        to.ankles[side] = to.hips + vec3(-1.0, sign * 5.0, -4.0);
        to.knees[side] = vec3(1.0, sign * 0.8, 0.6);
    }
    to
}

/// `share` of the way from one turn to another, the short way round.
fn turned(a: Turn3, b: Turn3, share: f32) -> Turn3 {
    let near = if a.x * b.x + a.y * b.y + a.z * b.z + a.w * b.w < 0.0 { -1.0 } else { 1.0 };
    let (s, t) = (f64::from(1.0 - share), f64::from(share) * near);
    let mix = Turn3::new(a.x * s + b.x * t, a.y * s + b.y * t, a.z * s + b.z * t, a.w * s + b.w * t);
    mix.unit().unwrap_or(b)
}

impl Mount {
    /// One who lies as a crash has left them, about to get up.
    pub(crate) fn new(physics: &Physics3, vehicle: u32, lying: &[Limb; LIMBS]) -> Mount {
        let trunk = lying[0];
        let mut person = Person::new(&RIDER, &WALK, trunk.at, 0.0);
        person.lies_as(&joints(lying));
        let (lies, feet, heading) = person.gets_up(&RIDER);
        let feet = feet.at_height(trunk.at.z);
        let stands = floor(physics, vehicle, feet).or_else(|| floor(physics, vehicle, trunk.at));
        let feet = feet.ground().at_height(stands.unwrap_or(trunk.at.z - 1.0));
        let from = trunk.at + trunk.turn.apply(vec3(0.0, 0.0, LENGTHS[0] / 2.0));
        Mount { person, lies, feet, heading, from }
    }

    /// Goes on to step `steps` of `of`.
    fn step(&mut self, physics: &Physics3, vehicle: u32, saddle: &Saddle, steps: u32, of: u32) {
        let up = rises(of);
        if steps < up {
            let share = steps as f32 / up as f32;
            let to = (saddle.at - self.feet).ground();
            let heading = if share > TURNS && to.length() > 1.0 { to.angle() } else { self.heading };
            self.person.goes(&RIDER, &WALK, self.feet, heading);
            let hold = rising(&RIDER, &WALK, self.lies, share * RISEN).over(up.max(4) as u16);
            self.person.hold(&RIDER, &hold, |at| floor(physics, vehicle, at));
            return;
        }
        let share = sprung(steps, of);
        let stood = Frame::level(self.feet, self.person.heading);
        let far = (saddle.at - self.feet).length();
        let high = (SPRING.0 + far * SPRING.1).min(SPRING.2) * 4.0 * share * (1.0 - share);
        let at = self.feet + (saddle.at - self.feet) * smooth(share) + vec3(0.0, 0.0, high);
        // The vehicle may still be on its way onto its wheels, and they come down
        // on it as it will stand.
        let stands = turned(Turn3::about_z(saddle.turn.heading()), saddle.turn, share * share * share);
        let frame = frame_of(at, turned(turn_of_frame(&stood), stands, smooth((share / FACES).min(1.0))));
        let tuck = tucked(&saddle.sits);
        let hold = Hold::new(SPRINGS, Pose::along(&[(0.0, tuck), (0.55, tuck), (1.0, saddle.sits)], share));
        let of = (of - up) as u16;
        self.person.hold(&RIDER, &hold.over(of / 2).in_frame(frame), |_| None);
    }

    /// Their parts, to draw.
    pub(crate) fn limbs(&self) -> [Limb; LIMBS] {
        limbs(&self.person.joints(&RIDER))
    }

    /// Where a camera that follows them looks, with their vehicle at `to`.
    pub(crate) fn followed(&self, to: Vec3, steps: u32, of: u32) -> Vec3 {
        self.from + (to - self.from) * smooth(sprung(steps, of))
    }
}

impl World {
    /// After the physics steps: everyone who is on their way back to their vehicle.
    pub(crate) fn mounts(&mut self) {
        for seat in 0..SEATS {
            let vehicle = seat as u32;
            let (Some(player), Some(body)) = (&mut self.seats[seat], self.physics.body(vehicle)) else {
                continue;
            };
            let Rider::Mounting { steps, of, back } = &mut player.rider else {
                continue;
            };
            let ride = &player.ride;
            let sits = pose(ride.vehicle(), ride.lean, &ride.poses(), &Default::default());
            let saddle = Saddle { at: body.pos, turn: body.turn, sits };
            back.step(&self.physics, vehicle, &saddle, *steps, *of);
        }
    }
}

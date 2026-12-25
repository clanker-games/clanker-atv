//! A rider's body: how it is built, and its parts from how it is held.
//!
//! How a body works is the engine's `people` (its A210): bones that keep their
//! length, a knee and an elbow that bend one way, and the way from a pose to
//! another. What is this game's own is how its riders sit, lean and do tricks,
//! `poses.rs` and `drawing.rs`, how they crash, `crash.rs`, and how they get back
//! on, `mount.rs`.

use std::f32::consts::FRAC_PI_2;

use engine::people::{Build, Frame, Joints, Part, Pose, turn_of};
use engine::prelude::*;
use serde::{Deserialize, Serialize};

/// The bones of a rider: those of `LIMBS` in `scripts/models.py`, whose boot is of
/// one piece with its shin.
pub const RIDER: Build = Build {
    thigh: 4.3,
    shin: 4.4,
    ankle: 0.35,
    toe: 1.9,
    heel: 0.6,
    upper_arm: 3.0,
    forearm: 2.9,
    spine: 5.1,
    head: 1.45,
    hip_out: 0.9,
    shoulder_out: 1.9,
    shoulder_down: 0.9,
};

/// A part of a rider as it is drawn: which, where its solid's origin is and how
/// it is turned. A trunk and a helmet stand up along z from there, and a limb
/// goes along x.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Limb {
    pub at: Vec3,
    pub turn: Turn3,
}

/// How many parts a rider has: a trunk and a helmet, then of the left side and
/// of the right an upper arm, a forearm, a thigh and a shin.
pub const LIMBS: usize = 10;
/// Where each side's four begin in them.
pub const SIDES: [usize; 2] = [2, 6];
/// The length of each part, from its origin to where the next one hangs. A
/// helmet's is to its top.
pub const LENGTHS: [f32; LIMBS] = [
    RIDER.spine, RIDER.head * 2.0,
    RIDER.upper_arm, RIDER.forearm, RIDER.thigh, RIDER.shin,
    RIDER.upper_arm, RIDER.forearm, RIDER.thigh, RIDER.shin,
];
/// The engine's bone that each part is drawn on.
const BONES: [Part; LIMBS] = [
    Part::Hips, Part::Head,
    Part::UpperArmLeft, Part::ForearmLeft, Part::ThighLeft, Part::ShinLeft,
    Part::UpperArmRight, Part::ForearmRight, Part::ThighRight, Part::ShinRight,
];

const AHEAD: Vec3 = vec3(1.0, 0.0, 0.0);
const RIGHT: Vec3 = vec3(0.0, 1.0, 0.0);
const UP: Vec3 = vec3(0.0, 0.0, 1.0);

/// The frame of a thing at a place, turned so: a chassis, for whoever sits on it.
pub fn frame_of(pos: Vec3, turn: Turn3) -> Frame {
    Frame { at: pos, fore: turn.apply(AHEAD), right: turn.apply(RIGHT), up: turn.apply(UP) }
}

/// The turn of a thing that has a frame so: [`frame_of`] the other way round.
pub fn turn_of_frame(frame: &Frame) -> Turn3 {
    turn_of(frame.up, frame.right)
}

/// The turn from a part's own line, up along z, to the part as it is drawn, whose
/// length is along x if it is a limb, and hangs.
pub fn lies(limb: usize) -> Turn3 {
    if limb < SIDES[0] { Turn3::NONE } else { Turn3::about(RIGHT, FRAC_PI_2) }
}

/// The parts of a rider whose joints are here.
pub fn limbs(joints: &Joints) -> [Limb; LIMBS] {
    let bones = joints.bones(&RIDER);
    std::array::from_fn(|limb| {
        let bone = bones[BONES[limb] as usize];
        Limb { at: bone.at, turn: bone.turn * lies(limb) }
    })
}

/// The parts of a rider held so, in the scene.
pub fn held(pose: &Pose, frame: &Frame) -> [Limb; LIMBS] {
    limbs(&Joints::of(&RIDER, pose, frame))
}

/// The joints of a rider whose parts are here: those of a crash, which the physics
/// moves.
pub fn joints(limbs: &[Limb; LIMBS]) -> Joints {
    let way = |limb: usize, of: Vec3| limbs[limb].turn.apply(of);
    let both = |f: &dyn Fn(usize) -> Vec3| SIDES.map(f);
    let end = |limb: usize| limbs[limb].at + way(limb, AHEAD * LENGTHS[limb]);
    let right = way(0, RIGHT);
    Joints {
        hips: limbs[0].at,
        neck: limbs[0].at + way(0, UP * LENGTHS[0]),
        hip_right: right,
        chest_right: right,
        face: way(1, AHEAD),
        crown: way(1, UP),
        shoulders: both(&|side| limbs[side].at),
        elbows: both(&|side| limbs[side + 1].at),
        wrists: both(&|side| end(side + 1)),
        hip_joints: both(&|side| limbs[side + 2].at),
        knees: both(&|side| limbs[side + 3].at),
        ankles: both(&|side| end(side + 3)),
        // A boot points up from its shin's end, toward its +z.
        feet: both(&|side| way(side + 3, UP)),
    }
}

//! How a vehicle and its rider are drawn: which solids, and where each goes for
//! the wheels as they are now. It only draws; no rule of the game reads it.
//!
//! Places here are from the chassis's origin until [`Frame`] puts them in the
//! scene. The solids are those of `scripts/models.py`.

use super::{BIKE, BUGGY, QUAD, TRUCK, Vehicle, WheelPose};
use engine::prelude::*;
use engine::trig;
use serde::{Deserialize, Serialize};

/// The players' paints, by their number.
pub const PAINTS: [&str; 6] = ["red", "blue", "yellow", "green", "violet", "cyan"];

/// The six solids of one shape, a paint each, as `scripts/models.py` names them.
macro_rules! painted {
    ($start:literal) => {
        [
            concat!($start, "red"),
            concat!($start, "blue"),
            concat!($start, "yellow"),
            concat!($start, "green"),
            concat!($start, "violet"),
            concat!($start, "cyan"),
        ]
    };
}

const QUAD_PAINT: [&str; 6] = painted!("quad_");
const BIKE_PAINT: [&str; 6] = painted!("bike_");
const BIKE_NOSE: [&str; 6] = painted!("bike_nose_");
const BUGGY_PAINT: [&str; 6] = painted!("buggy_");
const TRUCK_PAINT: [&str; 6] = painted!("truck_");
const RIDER: [&str; 6] = painted!("rider_");
const HELMET: [&str; 6] = painted!("helmet_");

/// The lengths of a rider's limbs, those of `LIMBS` in `scripts/models.py`.
const THIGH: f32 = 4.3;
const SHIN: f32 = 4.4;
const UPPER: f32 = 3.0;
const FORE: f32 = 2.9;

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
pub const LENGTHS: [f32; LIMBS] = [5.1, 2.9, UPPER, FORE, THIGH, SHIN, UPPER, FORE, THIGH, SHIN];

/// The head of the bike's fork, and from it the front hub at rest.
const BIKE_HEAD: Vec3 = vec3(4.6, 0.0, 3.6);
const BIKE_FORK: Vec3 = vec3(3.0, 0.0, -6.4);
/// Its bars.
const BIKE_BARS: Vec3 = vec3(4.4, 0.0, 4.1);
/// The foot of the quad's bars, and the middle of the buggy's steering wheel.
const QUAD_HEAD: Vec3 = vec3(3.4, 0.0, 4.6);
const BUGGY_COLUMN: Vec3 = vec3(4.4, 0.0, 2.7);
/// The pivot of the bike's swingarm.
const BIKE_PIVOT: Vec3 = vec3(-1.8, 0.0, -1.6);

/// A vehicle as it is now: what a frame needs to draw it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stance<'a> {
    /// The place and turn of its body in the physics.
    pub pos: Vec3,
    pub turn: Turn3,
    /// A pose for each of [`Vehicle::wheels`], in that order.
    pub wheels: &'a [WheelPose],
    /// How far the rider leans forward and to the right, each from −1 to 1.
    pub lean: Vec2,
    /// Whether anyone is on it. A thrown rider is drawn by the game.
    pub ridden: bool,
}

/// Where the chassis is, to put a place and a turn of its own in the scene.
#[derive(Clone, Copy)]
struct Frame {
    pos: Vec3,
    turn: Turn3,
    id: u32,
}

impl Frame {
    fn solid(self, d: &mut DrawList, name: &'static str, at: Vec3, turn: Turn3) {
        self.sized(d, name, at, turn, 1.0);
    }

    fn sized(self, d: &mut DrawList, name: &'static str, at: Vec3, turn: Turn3, scale: f32) {
        d.solid(name, self.pos + self.turn.apply(at))
            .orient(self.turn * turn)
            .scale(scale)
            .tag("vehicle", self.id);
    }
}

/// Draws `vehicle` in one of the [`PAINTS`], tagged `vehicle` with `id`, between
/// `d.scene` and `d.end_scene`.
///
/// Panics if `paint` is no paint, or if the stance has not a pose for each wheel.
pub fn draw_vehicle(d: &mut DrawList, vehicle: &Vehicle, paint: usize, stance: &Stance, id: u32) {
    assert_eq!(
        stance.wheels.len(),
        vehicle.wheels.len(),
        "the {} wants a pose for each wheel",
        vehicle.name
    );
    let frame = Frame {
        pos: stance.pos,
        turn: stance.turn,
        id,
    };
    let steer = steer_of(vehicle, stance.wheels);
    // A truck's glass is dark, so its driver is not drawn.
    if stance.ridden && vehicle.name != TRUCK.name {
        let sits = seated(vehicle, stance.lean, stance.wheels);
        draw_rider(d, paint, &placed(&sits, stance.pos, stance.turn), "vehicle", id);
    }
    match vehicle.name {
        name if name == QUAD.name => quad(d, frame, paint, stance, steer),
        name if name == BIKE.name => bike(d, frame, paint, stance, steer),
        name if name == BUGGY.name => buggy(d, frame, paint, stance, steer),
        name if name == TRUCK.name => truck(d, frame, paint, stance),
        name => panic!("no drawing for a vehicle named {name}"),
    }
}

fn quad(d: &mut DrawList, frame: Frame, paint: usize, stance: &Stance, steer: f32) {
    frame.solid(d, "quad_frame", Vec3::ZERO, Turn3::NONE);
    frame.solid(d, QUAD_PAINT[paint], Vec3::ZERO, Turn3::NONE);
    frame.solid(d, "quad_bars", QUAD_HEAD, Turn3::about_z(steer));
    corners(
        d,
        frame,
        &QUAD,
        stance,
        &Corner {
            arm: "quad_arm",
            length: 3.2,
            shocks: [(2.0, 0.9); 2],
        },
    );
}

fn bike(d: &mut DrawList, frame: Frame, paint: usize, stance: &Stance, steer: f32) {
    frame.solid(d, "bike_frame", Vec3::ZERO, Turn3::NONE);
    frame.solid(d, BIKE_PAINT[paint], Vec3::ZERO, Turn3::NONE);
    // The fork turns about its own line, and the hub slides along it.
    let turned = fork(steer);
    let (front, rear) = (stance.wheels[0], stance.wheels[1]);
    let hub = BIKE_HEAD + turned.apply(BIKE_FORK * (1.0 + front.lift / BIKE_FORK.z));
    frame.solid(d, "bike_fork", BIKE_HEAD, turned);
    frame.solid(d, BIKE_NOSE[paint], BIKE_HEAD, turned);
    frame.solid(d, "bike_legs", hub, turned);
    frame.solid(d, "bike_front", hub, turned * rolled(front.roll));
    frame.solid(d, "bike_bars", BIKE_BARS, turned);
    let hub = BIKE.wheels[1].hub + vec3(0.0, 0.0, rear.lift);
    frame.solid(d, "bike_swing", BIKE_PIVOT, along(BIKE_PIVOT - hub));
    frame.solid(d, "bike_rear", hub, rolled(rear.roll));
}

fn buggy(d: &mut DrawList, frame: Frame, paint: usize, stance: &Stance, steer: f32) {
    frame.solid(d, "buggy_cage", Vec3::ZERO, Turn3::NONE);
    frame.solid(d, "buggy_frame", Vec3::ZERO, Turn3::NONE);
    frame.solid(d, BUGGY_PAINT[paint], Vec3::ZERO, Turn3::NONE);
    corners(
        d,
        frame,
        &BUGGY,
        stance,
        &Corner {
            arm: "buggy_arm",
            length: 5.0,
            shocks: [(3.6, 1.3); 2],
        },
    );
    frame.solid(d, "steering_wheel", BUGGY_COLUMN, column(steer));
}

fn truck(d: &mut DrawList, frame: Frame, paint: usize, stance: &Stance) {
    frame.solid(d, "truck_frame", Vec3::ZERO, Turn3::NONE);
    frame.solid(d, "truck_rig", Vec3::ZERO, Turn3::NONE);
    frame.solid(d, TRUCK_PAINT[paint], Vec3::ZERO, Turn3::NONE);
    corners(
        d,
        frame,
        &TRUCK,
        stance,
        &Corner {
            arm: "truck_arm",
            length: 4.6,
            shocks: [(4.0, 1.6), (0.9, 1.0)],
        },
    );
}

/// What holds a wheel of a vehicle with one at each corner: its wishbone, how
/// long that is, and of a front and a rear shock the height of its top mount and
/// its scale.
struct Corner {
    arm: &'static str,
    length: f32,
    shocks: [(f32, f32); 2],
}

fn corners(d: &mut DrawList, frame: Frame, vehicle: &Vehicle, stance: &Stance, corner: &Corner) {
    let about_x = |angle: f32| Turn3::about(vec3(1.0, 0.0, 0.0), angle);
    let half = Turn3::about_z(std::f32::consts::PI);
    for (wheel, pose) in vehicle.wheels.iter().zip(stance.wheels) {
        let side = if wheel.hub.y < 0.0 { -1.0 } else { 1.0 };
        let hub = wheel.hub + vec3(0.0, 0.0, pose.lift);
        // A wheel's spokes are on its right face: a left one is turned about,
        // and so rolls the other way.
        let turned = Turn3::about_z(pose.steer);
        let spun = if side < 0.0 {
            half * rolled(-pose.roll)
        } else {
            rolled(pose.roll)
        };
        frame.solid(d, wheel.solid, hub, turned * spun);
        let pivot = vec3(wheel.hub.x, wheel.hub.y - side * corner.length, wheel.hub.z);
        let rise = trig::atan2(pose.lift, corner.length);
        let arm = if side < 0.0 {
            about_x(-rise) * half
        } else {
            about_x(rise)
        };
        frame.solid(d, corner.arm, pivot, arm);
        let (high, scale) = corner.shocks[usize::from(wheel.hub.x < 0.0)];
        let top = vec3(pivot.x, pivot.y + side * 0.3, high);
        let foot = pivot + (hub - pivot) * 0.7;
        frame.sized(d, "shock_spring", top, along(foot - top), scale);
        frame.sized(d, "shock_rod", foot, along(top - foot), scale);
    }
}

/// A turn of a wheel about its axle, positive going forward.
fn rolled(angle: f32) -> Turn3 {
    Turn3::about(vec3(0.0, 1.0, 0.0), angle)
}

/// The turn that takes +x to `way`, tipping forward or back and then to a side,
/// so a shin that points down keeps its foot forward.
fn along(way: Vec3) -> Turn3 {
    let across = vec2(way.y, way.z).length();
    let tip = trig::atan2(across, way.x);
    let roll = if across > 1e-3 {
        trig::atan2(way.y, -way.z)
    } else {
        0.0
    };
    Turn3::about(vec3(1.0, 0.0, 0.0), roll) * Turn3::about(vec3(0.0, 1.0, 0.0), tip)
}

/// The steering angle of a vehicle's front wheels as they are posed.
fn steer_of(vehicle: &Vehicle, wheels: &[WheelPose]) -> f32 {
    (vehicle.wheels.iter().zip(wheels))
        .find(|(wheel, _)| wheel.steers)
        .map_or(0.0, |(_, pose)| pose.steer)
}

/// How the bike's fork is turned: about its own line.
fn fork(steer: f32) -> Turn3 {
    Turn3::about(BIKE_FORK * -1.0, steer)
}

/// How the buggy's steering wheel is turned. Its column comes up and back, so
/// the wheel in hand leans with it.
fn column(steer: f32) -> Turn3 {
    along(vec3(-2.6, 0.0, 2.6)) * Turn3::about(vec3(1.0, 0.0, 0.0), steer * -2.0)
}

/// Where a rider sits, how far they bend forward, and how far out their elbows are.
struct Seat {
    hips: Vec3,
    pitch: f32,
    lean: Vec2,
    elbow: f32,
}

/// The parts of a rider who sits on `vehicle`, from its chassis's origin, with
/// their hands on its bars and their feet on its pegs. One in a truck, who is
/// not drawn, sits as in the buggy.
pub fn seated(vehicle: &Vehicle, lean: Vec2, wheels: &[WheelPose]) -> [Limb; LIMBS] {
    let steer = steer_of(vehicle, wheels);
    match vehicle.name {
        name if name == QUAD.name => {
            let bars = Turn3::about_z(steer);
            sit(
                &Seat {
                    hips: QUAD.seat + vec3(0.0, 0.0, 0.6),
                    pitch: 0.42,
                    lean,
                    elbow: 0.9,
                },
                |side| QUAD_HEAD + bars.apply(vec3(-0.6, side * 3.4, 1.6)),
                |side| vec3(0.4, side * 3.0, -1.7),
            )
        }
        name if name == BIKE.name => {
            let turned = fork(steer);
            sit(
                &Seat {
                    hips: BIKE.seat + vec3(0.0, 0.0, 0.3),
                    pitch: 0.5,
                    lean,
                    elbow: 1.2,
                },
                |side| BIKE_BARS + turned.apply(vec3(-0.6, side * 3.1, 1.4)),
                |side| vec3(-1.2, side * 1.7, -1.5),
            )
        }
        _ => {
            let wheel = column(steer);
            let mut sits = sit(
                &Seat {
                    hips: vec3(-0.6, 0.0, 0.0),
                    pitch: -0.2,
                    lean: lean * 0.3,
                    elbow: 0.4,
                },
                |side| BUGGY_COLUMN + wheel.apply(vec3(0.0, side * 1.5, 0.2)),
                |side| vec3(6.3, side * 1.2, -1.4),
            );
            for limb in &mut sits {
                limb.at = limb.at + vehicle.seat;
            }
            sits
        }
    }
}

fn sit(seat: &Seat, grips: impl Fn(f32) -> Vec3, pegs: impl Fn(f32) -> Vec3) -> [Limb; LIMBS] {
    // Leaning, the hips shift under the shoulders. Forward they rise off the
    // seat and the chest goes over the bars; back they go out over the rear
    // wheels with the arms straight.
    let (ahead, back) = (seat.lean.x.max(0.0), (-seat.lean.x).max(0.0));
    let hips = seat.hips
        + vec3(
            ahead * 1.6 - back * 1.9,
            seat.lean.y * 0.9,
            ahead * 1.2 - back * 0.2,
        );
    let pitch = seat.pitch + ahead * 0.35 + back * 0.18;
    let bend = Turn3::about(vec3(1.0, 0.0, 0.0), seat.lean.y * -0.35)
        * Turn3::about(vec3(0.0, 1.0, 0.0), pitch);
    let none = Limb { at: hips, turn: bend };
    let mut limbs = [none; LIMBS];
    limbs[1] = Limb {
        at: hips + bend.apply(vec3(0.0, 0.0, LENGTHS[0])),
        // The head stays up as the back bends.
        turn: Turn3::about(vec3(0.0, 1.0, 0.0), seat.pitch * 0.3),
    };
    for (side, from) in [-1.0, 1.0].into_iter().zip(SIDES) {
        let shoulder = hips + bend.apply(vec3(0.0, side * 1.9, 4.2));
        let out = vec3(-0.4, side * seat.elbow, -0.4);
        let arm = bent([shoulder, grips(side)], [UPPER, FORE], out);
        let hip = hips + vec3(0.2, side * 0.9, 0.0);
        let knee = vec3(1.0, side * 0.35, 0.5);
        let leg = bent([hip, pegs(side)], [THIGH, SHIN], knee);
        limbs[from..from + 4].copy_from_slice(&[arm[0], arm[1], leg[0], leg[1]]);
    }
    limbs
}

/// Two parts of a limb from one place to another, its joint toward `out`.
fn bent(ends: [Vec3; 2], lengths: [f32; 2], out: Vec3) -> [Limb; 2] {
    let [from, to] = ends;
    let [a, b] = lengths;
    let reach = to - from;
    let far = reach.length().clamp(0.1, (a + b) * 0.999);
    let way = reach * (1.0 / reach.length().max(0.1));
    let along_way = (a * a - b * b + far * far) / (2.0 * far);
    let off = (a * a - along_way * along_way).max(0.0).sqrt();
    let square = out - way * out.dot(way);
    let joint = from + way * along_way + square * (off / square.length().max(1e-3));
    [
        Limb { at: from, turn: along(joint - from) },
        Limb { at: joint, turn: along(to - joint) },
    ]
}

/// Parts given from an origin, in the scene.
pub fn placed(limbs: &[Limb; LIMBS], pos: Vec3, turn: Turn3) -> [Limb; LIMBS] {
    limbs.map(|limb| Limb {
        at: pos + turn.apply(limb.at),
        turn: turn * limb.turn,
    })
}

/// Draws a rider in the paint of their vehicle, wherever their parts are, each
/// tagged `tag` with `id`.
pub fn draw_rider(
    d: &mut DrawList,
    paint: usize,
    limbs: &[Limb; LIMBS],
    tag: &'static str,
    id: u32,
) {
    let arm_and_leg = ["rider_upper", "rider_fore", "rider_thigh", "rider_shin"];
    let names = [RIDER[paint], HELMET[paint]].into_iter().chain(arm_and_leg).chain(arm_and_leg);
    for (name, limb) in names.zip(limbs) {
        d.solid(name, limb.at).orient(limb.turn).tag(tag, id);
    }
}

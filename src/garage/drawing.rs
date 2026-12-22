//! How a vehicle and its rider are drawn: which solids, and where each goes for
//! the wheels as they are now. It only draws; no rule of the game reads it.
//!
//! Places here are from the chassis's origin until [`Frame`] puts them in the
//! scene. The solids are those of `scripts/models.py`.

use super::{BIKE, BUGGY, QUAD, TRUCK, Vehicle, WheelPose};
use engine::prelude::*;
use engine::trig;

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

/// The head of the bike's fork, and from it the front hub at rest.
const BIKE_HEAD: Vec3 = vec3(4.6, 0.0, 3.6);
const BIKE_FORK: Vec3 = vec3(3.0, 0.0, -6.4);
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
    let steer = (vehicle.wheels.iter().zip(stance.wheels))
        .find(|(wheel, _)| wheel.steers)
        .map_or(0.0, |(_, pose)| pose.steer);
    match vehicle.name {
        name if name == QUAD.name => quad(d, frame, paint, stance, steer),
        name if name == BIKE.name => bike(d, frame, paint, stance, steer),
        name if name == BUGGY.name => buggy(d, frame, paint, stance, steer),
        name if name == TRUCK.name => truck(d, frame, paint, stance),
        name => panic!("no drawing for a vehicle named {name}"),
    }
}

fn quad(d: &mut DrawList, frame: Frame, paint: usize, stance: &Stance, steer: f32) {
    let head = vec3(3.4, 0.0, 4.6);
    let bars = Turn3::about_z(steer);
    frame.solid(d, "quad_frame", Vec3::ZERO, Turn3::NONE);
    frame.solid(d, QUAD_PAINT[paint], Vec3::ZERO, Turn3::NONE);
    frame.solid(d, "quad_bars", head, bars);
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
    if stance.ridden {
        let grips = |side: f32| head + bars.apply(vec3(-0.6, side * 3.4, 1.6));
        let pegs = |side: f32| vec3(0.4, side * 3.0, -1.7);
        rider(
            d,
            frame,
            paint,
            &Seat {
                hips: QUAD.seat + vec3(0.0, 0.0, 0.6),
                pitch: 0.42,
                lean: stance.lean,
                elbow: 0.9,
            },
            grips,
            pegs,
        );
    }
}

fn bike(d: &mut DrawList, frame: Frame, paint: usize, stance: &Stance, steer: f32) {
    frame.solid(d, "bike_frame", Vec3::ZERO, Turn3::NONE);
    frame.solid(d, BIKE_PAINT[paint], Vec3::ZERO, Turn3::NONE);
    // The fork turns about its own line, and the hub slides along it.
    let turned = Turn3::about(BIKE_FORK * -1.0, steer);
    let (front, rear) = (stance.wheels[0], stance.wheels[1]);
    let hub = BIKE_HEAD + turned.apply(BIKE_FORK * (1.0 + front.lift / BIKE_FORK.z));
    frame.solid(d, "bike_fork", BIKE_HEAD, turned);
    frame.solid(d, BIKE_NOSE[paint], BIKE_HEAD, turned);
    frame.solid(d, "bike_legs", hub, turned);
    frame.solid(d, "bike_front", hub, turned * rolled(front.roll));
    let bars = BIKE_HEAD + vec3(-0.2, 0.0, 0.5);
    frame.solid(d, "bike_bars", bars, turned);
    let hub = BIKE.wheels[1].hub + vec3(0.0, 0.0, rear.lift);
    frame.solid(d, "bike_swing", BIKE_PIVOT, along(BIKE_PIVOT - hub));
    frame.solid(d, "bike_rear", hub, rolled(rear.roll));
    if stance.ridden {
        let grips = |side: f32| bars + turned.apply(vec3(-0.6, side * 3.1, 1.4));
        let pegs = |side: f32| vec3(-1.2, side * 1.7, -1.5);
        rider(
            d,
            frame,
            paint,
            &Seat {
                hips: BIKE.seat + vec3(0.0, 0.0, 0.3),
                pitch: 0.5,
                lean: stance.lean,
                elbow: 1.2,
            },
            grips,
            pegs,
        );
    }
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
    // The column comes up and back, so the wheel in hand leans with it.
    let middle = vec3(4.4, 0.0, 2.7);
    let wheel = along(vec3(-2.6, 0.0, 2.6)) * Turn3::about(vec3(1.0, 0.0, 0.0), steer * -2.0);
    frame.solid(d, "steering_wheel", middle, wheel);
    if stance.ridden {
        let grips = |side: f32| middle + wheel.apply(vec3(0.0, side * 1.5, 0.2));
        let pegs = |side: f32| vec3(6.3, side * 1.2, -1.4);
        let lean = stance.lean * 0.3;
        rider(
            d,
            frame,
            paint,
            &Seat {
                hips: vec3(-0.6, 0.0, 0.0),
                pitch: -0.2,
                lean,
                elbow: 0.4,
            },
            grips,
            pegs,
        );
    }
}

fn truck(d: &mut DrawList, frame: Frame, paint: usize, stance: &Stance) {
    // Its glass is dark, so no driver is drawn.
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

/// Where a rider sits, how far they bend forward, and how far out their elbows are.
struct Seat {
    hips: Vec3,
    pitch: f32,
    lean: Vec2,
    elbow: f32,
}

fn rider(
    d: &mut DrawList,
    frame: Frame,
    paint: usize,
    seat: &Seat,
    grips: impl Fn(f32) -> Vec3,
    pegs: impl Fn(f32) -> Vec3,
) {
    // Leaning, the hips shift under the shoulders; leaning forward also rises
    // off the seat.
    let hips = seat.hips
        + vec3(
            seat.lean.x * 1.2,
            seat.lean.y * 0.9,
            seat.lean.x.max(0.0) * 0.8,
        );
    let bend = Turn3::about(vec3(1.0, 0.0, 0.0), seat.lean.y * -0.35)
        * Turn3::about(vec3(0.0, 1.0, 0.0), seat.pitch + seat.lean.x * 0.25);
    frame.solid(d, RIDER[paint], hips, bend);
    let neck = hips + bend.apply(vec3(0.0, 0.0, 5.1));
    // The head stays up as the back bends.
    let look = Turn3::about(vec3(0.0, 1.0, 0.0), seat.pitch * 0.3);
    frame.solid(d, HELMET[paint], neck, look);
    for side in [-1.0, 1.0] {
        let shoulder = hips + bend.apply(vec3(0.0, side * 1.9, 4.2));
        let out = vec3(-0.4, side * seat.elbow, -0.4);
        limb(
            d,
            frame,
            ["rider_upper", "rider_fore"],
            [shoulder, grips(side)],
            [UPPER, FORE],
            out,
        );
        let hip = hips + vec3(0.2, side * 0.9, 0.0);
        let knee = vec3(1.0, side * 0.35, 0.5);
        limb(
            d,
            frame,
            ["rider_thigh", "rider_shin"],
            [hip, pegs(side)],
            [THIGH, SHIN],
            knee,
        );
    }
}

/// Two parts of a limb from one place to another, its joint toward `out`.
fn limb(
    d: &mut DrawList,
    frame: Frame,
    names: [&'static str; 2],
    ends: [Vec3; 2],
    lengths: [f32; 2],
    out: Vec3,
) {
    let [from, to] = ends;
    let [a, b] = lengths;
    let reach = to - from;
    let far = reach.length().clamp(0.1, (a + b) * 0.999);
    let way = reach * (1.0 / reach.length().max(0.1));
    let along_way = (a * a - b * b + far * far) / (2.0 * far);
    let off = (a * a - along_way * along_way).max(0.0).sqrt();
    let square = out - way * out.dot(way);
    let joint = from + way * along_way + square * (off / square.length().max(1e-3));
    frame.solid(d, names[0], from, along(joint - from));
    frame.solid(d, names[1], joint, along(to - joint));
}

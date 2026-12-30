//! Riding: a vehicle as one body on springs.
//!
//! A vehicle is a single dynamic box, `Vehicle::chassis`, in a `Physics3`. Its
//! wheels are not bodies. Each step, before `physics.step()`, [`Ride::step`]
//! feels for the ground under each wheel with rays down the chassis's own z,
//! and gives the chassis three forces at each wheel that touches: the spring
//! and damper along the ground's normal, and the tyre's grip forward and
//! sideways. The rays ask only the physics, so boxes and a land of heights are
//! the same to it.
//!
//! At rest on flat ground each spring carries exactly its wheel's part of the
//! weight with its hub at `Wheel::hub`, whatever the tuning.
//!
//! Everything a ride remembers is in [`Ride`]: plain numbers, no clock and no
//! chance, so a rollback match can step it again.

use engine::prelude::*;
use physics::prelude::*;
use serde::{Deserialize, Serialize};

use crate::crash;
use crate::garage::{BIKE, BUGGY, METER, QUAD, TRUCK, Vehicle, Wheel, WheelPose};

/// Where along a wheel its rays go down, as shares of its radius ahead of the
/// hub. Three points of the rim meet a bump before the hub is over it.
const RAYS: [f32; 3] = [0.0, 0.6, -0.6];
/// How stiff the stop past `Vehicle::bump` is, as radians a second of the mass
/// on the wheel.
const STOP: f32 = 45.0;
/// How much of what would stop it dead the stop takes out of a hard landing in
/// a step, so it does not throw the vehicle back up.
const STOP_DAMP: f32 = 0.35;
/// The part of its push the stop gives back as the wheel comes off it: rubber,
/// not a spring.
const STOP_BACK: f32 = 0.25;
/// How much of what a wheel gives ahead counts against what it can give to the
/// side: at 1 a vehicle under power has little grip left to turn with.
const AHEAD_COUNTS: f32 = 0.55;
/// The most load a tyre holds by, in its weights at rest. A loop presses nearly
/// this much and a landing many times it, for a step or two: with the wheels
/// turned, all of that to the side would throw the vehicle over.
const MOST_LOADED: f32 = 6.0;
/// How many times faster a slide with the rear wheels dragged may turn it.
const SLIDE_TURN: f32 = 1.7;
/// A slide brakes with all the grip there is slower than the first of these, in
/// units a second, and by `slide_brake` alone faster than the second.
const SLIDES_ON: (f32, f32) = (20.0, 60.0);
/// Where a damper gives way: pressed in faster than this, in units a second, it
/// pushes little harder. A sharp bump is let through and a slow heave is not.
const BLOW_OFF: f32 = 25.0;
/// How many times more a damper pushes at full bump, over what it does at rest.
const DEEP_DAMP: f32 = 3.0;
/// How stiff a wheel's side is against a wall, the same way.
const WALL: f32 = 25.0;
/// A ground that faces further from the chassis's up than this holds no wheel.
const LEAST_FACING: f32 = 0.2;
/// Slower than this, a vehicle with no throttle holds still, in units a second.
const PARK_SPEED: f32 = 10.0;
/// How fast a hanging hub drops, in units a second. Only drawing sees it.
const HANG_SPEED: f32 = 50.0;
/// Steps in the air before touching down is a landing.
pub const LANDING_AIR: u32 = 12;
/// How quickly the nose takes up the turn the rider's lean asks for in the air,
/// and how quickly it stops where they let go, a second.
const LEAN_TAKES: f32 = 7.0;
const LEAN_STOPS: f32 = 16.0;
/// How much of its path the nose finds in a hop over a bump, which no rider
/// steers, and the steps in the air by which a hop has become a jump.
const HOP_FOLLOWS: f32 = 0.6;
const HOPS: (f32, f32) = (20.0, 40.0);
/// How fast a bike's rider leans it into a turn and out of it, radians a second:
/// quicker, and its wheels leave the ground under it. And the furthest over.
const BANKS: f32 = 2.8;
const BANKED: f32 = 0.65;
/// Ground whose normal is less upright than the second of these holds a bike's
/// balance by itself, as in a loop, and past the first the world's up alone does.
const STEEP: (f32, f32) = (0.7, 0.3);
/// And only for one that goes up it, down it or over its top, not along it: from
/// none of it to all, by how far up or down the nose is, 1 straight up.
const CLIMBS: (f32, f32) = (0.2, 0.5);
/// How far to a side a bike's rider lets less steep ground tip what they hold
/// upright, in radians: a loop begins to turn over a bike that goes in at a slant.
const SETTLES: f32 = 0.15;
/// A chassis whose up is less upright than this is in a flip: past 60 degrees.
const FLIPS: f32 = 0.5;
/// How near its path, in radians, a spin that is let go of finds its way to it,
/// and how firmly, radians a second.
const SPIN_FINDS: f32 = 1.0;
const SPIN_FOLLOWS: f32 = 6.0;
/// Slower than this, in units a second, how a landing is turned counts for less.
const SLOW: f32 = 60.0;
/// How far a vehicle with a wheel up may tip, in radians, before its rider leans
/// against it, and how firmly they do, radians a second.
const CATCHES: f32 = 0.2;
const CATCH: f32 = 8.0;
/// The furthest over, in radians, that a bike is still held up.
const LOST_BALANCE: f32 = 1.15;
/// Past this tilt, in radians, a vehicle lies rather than stands.
const LYING: f32 = 1.0;
/// Steps a vehicle lies still before it is righted unasked, and when asked.
const LIES_FOR: u32 = 90;
const ASKED_AFTER: u32 = 10;
/// One being righted that falls slower than this, in units a second, with no
/// ground under it, is held up by something.
const HANGING: f32 = 5.0;
/// How hard it is then pushed off, in units a second squared.
const OFF_AN_EDGE: f32 = 80.0;
/// The most steps one righting takes.
const RIGHTING: u32 = 120;

/// The vehicles there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Quad,
    Bike,
    Buggy,
    Truck,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Quad, Kind::Bike, Kind::Buggy, Kind::Truck];

    pub const fn vehicle(self) -> &'static Vehicle {
        match self {
            Kind::Quad => &QUAD,
            Kind::Bike => &BIKE,
            Kind::Buggy => &BUGGY,
            Kind::Truck => &TRUCK,
        }
    }
}

/// How a vehicle drives: its table in `tuning.toml`, which says what each is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Handling {
    pub mass: f32,
    pub top_speed: f32,
    pub reverse_speed: f32,
    pub push: f32,
    pub brake: f32,
    pub coast: f32,
    pub steer: f32,
    pub steer_rate: f32,
    pub corner: f32,
    pub caster: f32,
    pub grip_front: f32,
    pub grip_rear: f32,
    pub slide: f32,
    pub slide_speed: f32,
    pub slide_brake: f32,
    pub bite: f32,
    pub bump_load: f32,
    pub damp_bump: f32,
    pub damp_droop: f32,
    pub roll: f32,
    pub squat: f32,
    pub air_level: f32,
    pub air_pitch: f32,
    pub air_follow: f32,
    pub lean_turn: f32,
    pub flip_turn: f32,
    pub lean_shift: f32,
    pub spin_turn: f32,
    pub roll_turn: f32,
    pub land_angle: f32,
    pub land_speed: f32,
    pub land_firm: f32,
    pub balance: f32,
    pub catch: f32,
    pub steady: f32,
}

impl Handling {
    /// Ok, or the first number no vehicle can drive with.
    pub fn check(&self) -> Result<(), String> {
        let above = [
            ("mass", self.mass),
            ("top_speed", self.top_speed),
            ("reverse_speed", self.reverse_speed),
            ("steer_rate", self.steer_rate),
            ("slide_speed", self.slide_speed),
            ("bump_load", self.bump_load),
        ];
        let not_below = [
            ("push", self.push),
            ("brake", self.brake),
            ("coast", self.coast),
            ("steer", self.steer),
            ("corner", self.corner),
            ("grip_front", self.grip_front),
            ("grip_rear", self.grip_rear),
            ("slide_brake", self.slide_brake),
            ("bite", self.bite),
            ("damp_bump", self.damp_bump),
            ("damp_droop", self.damp_droop),
            ("lean_turn", self.lean_turn),
            ("flip_turn", self.flip_turn),
            ("lean_shift", self.lean_shift),
            ("spin_turn", self.spin_turn),
            ("roll_turn", self.roll_turn),
            ("land_angle", self.land_angle),
            ("land_speed", self.land_speed),
            ("land_firm", self.land_firm),
            ("balance", self.balance),
            ("catch", self.catch),
            ("steady", self.steady),
        ];
        if let Some((name, value)) = above.iter().find(|(_, value)| value.is_nan() || *value <= 0.0) {
            return Err(format!("{name} is {value}; it must be above 0"));
        }
        if let Some((name, value)) = not_below.iter().find(|(_, value)| value.is_nan() || *value < 0.0) {
            return Err(format!("{name} is {value}; it may not be below 0"));
        }
        Ok(())
    }

    /// Whether a crash throws its rider at all: one with a limit of 0 is
    /// strapped in.
    pub fn throws(&self) -> bool {
        self.land_angle > 0.0 && self.land_speed > 0.0
    }
}

/// What the driver asks for in a step.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Controls {
    /// 1 is all the throttle; -1 brakes, and goes backward once it has stopped.
    pub throttle: f32,
    /// 1 is all the way right, -1 left.
    pub steer: f32,
    /// In the air, 1 tips the nose down a little and -1 up: the gas or the brake
    /// still held from the ground.
    pub pitch: f32,
    /// How far the rider leans, 1 all the way forward and -1 back. In the air
    /// the nose turns that way for as long as they do, and stays where they let
    /// go. On the ground it is their weight on the front or the rear wheels.
    pub lean: f32,
    /// In the air, 1 spins it to the right and -1 to the left, flat round, for
    /// as long as it is asked.
    pub spin: f32,
    /// In the air, 1 rolls it over its right side and -1 over its left.
    pub roll: f32,
    /// Locks the rear wheels.
    pub slide: bool,
    /// Asks to be put back on its wheels, for a vehicle that lies.
    pub right: bool,
    /// Nobody is on it: it rolls to a stop as it may, falls over if it is a
    /// bike, and lies where it falls until [`Ride::stand_up`].
    pub loose: bool,
}

/// One wheel now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct WheelState {
    /// How to draw it.
    pub pose: WheelPose,
    /// How fast it turns, in radians a second, positive going forward.
    pub spin: f32,
    /// How hard the ground presses it, 1 its part of the weight at rest and 0
    /// off the ground.
    pub load: f32,
    /// How fast it slips over the ground, in units a second: dust and noise.
    pub slip: f32,
}

/// A touch down after a while in the air.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Landing {
    /// Steps in the air.
    pub air: u32,
    /// How fast it came down, in units a second.
    pub speed: f32,
    /// How fast it went into the ground it met, along the ground's normal. Down
    /// a slope that falls as its path does, this is much less than `speed`.
    pub into: f32,
    /// How far its wheels were off the ground's own slope, in radians.
    pub angle: f32,
    /// How fast it was going, whichever way.
    pub going: f32,
    /// The normal of the ground it met.
    pub normal: Vec3,
}

impl Landing {
    /// How bad it was: over 1 throws the rider. A landing flat on the slope may
    /// be as hard as `land_speed`, one with no weight in it as far off the slope
    /// as `land_angle`, and each leaves less room for the other. How it is turned
    /// counts for less the softer it comes down, under `land_firm`: a hop over a
    /// bump may touch down on one wheel, and if that puts it over, the ground
    /// throws them. One that hardly moves, tipping back off a bank say, may touch
    /// down as it likes. 0 for a vehicle that throws no one.
    pub fn strain(&self, handling: &Handling) -> f32 {
        if !handling.throws() {
            return 0.0;
        }
        let hard = self.into / handling.land_speed;
        let firm = (self.into / handling.land_firm.max(1.0)).min(1.0);
        let off = self.angle / handling.land_angle * (self.going / SLOW).min(1.0) * firm;
        (hard * hard + off * off).sqrt()
    }
}

/// A vehicle being driven, or parked. Its place, turn and velocity are its
/// body's in the physics; this is the rest.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ride {
    pub kind: Kind,
    /// Its body's id.
    pub body: u32,
    /// In the order of `Vehicle::wheels`.
    pub wheels: Vec<WheelState>,
    /// The steering angle in radians, positive to the right.
    pub steer: f32,
    /// How far the rider leans forward and to the right, each from -1 to 1.
    /// Only drawing reads it.
    pub lean: Vec2,
    /// How far a bike's rider holds it over to its right, in radians. It follows
    /// what is steered and not the bumps, and lasts through a hop.
    pub bank: f32,
    /// The normal of the ground it last had its wheels on.
    pub floor: Vec3,
    /// Steps since a wheel last touched.
    pub air: u32,
    /// Whether the rider has leaned since then, and so set the nose themselves.
    pub set_nose: bool,
    /// Whether it has been spun since then.
    pub set_spin: bool,
    /// Steps it has lain still.
    pub lies: u32,
    /// Steps left of a righting, 0 when it is not being righted.
    pub righting: u32,
}

impl Ride {
    /// A vehicle at rest on ground at `ground`, facing `heading`, its body
    /// added to the physics with the id `body`.
    pub fn new(
        kind: Kind,
        physics: &mut Physics3,
        body: u32,
        ground: Vec3,
        turn: Turn3,
        handling: &Handling,
    ) -> Ride {
        let vehicle = kind.vehicle();
        let size = vehicle.chassis;
        let up = turn.apply(vec3(0.0, 0.0, vehicle.stands()));
        physics.add(
            body,
            NewBody3::dynamic(Shape3::Box { size }, ground + up)
                .turn(turn)
                .density(handling.mass / (size.x * size.y * size.z))
                .friction(0.3)
                .damping(0.0, 0.4),
        );
        Ride {
            kind,
            body,
            wheels: vec![WheelState::default(); vehicle.wheels.len()],
            steer: 0.0,
            lean: Vec2::ZERO,
            bank: 0.0,
            floor: vec3(0.0, 0.0, 1.0),
            air: 0,
            set_nose: false,
            set_spin: false,
            lies: 0,
            righting: 0,
        }
    }

    pub fn vehicle(&self) -> &'static Vehicle {
        self.kind.vehicle()
    }

    /// How each wheel is drawn, in the order of `Vehicle::wheels`.
    pub fn poses(&self) -> Vec<WheelPose> {
        self.wheels.iter().map(|wheel| wheel.pose).collect()
    }

    /// How many wheels touch the ground.
    pub fn grounded(&self) -> usize {
        self.wheels.iter().filter(|wheel| wheel.load > 0.0).count()
    }

    /// Puts it somewhere at once, still and standing.
    pub fn place(&mut self, physics: &mut Physics3, ground: Vec3, turn: Turn3) {
        let up = turn.apply(vec3(0.0, 0.0, self.vehicle().stands()));
        physics.place(self.body, ground + up, turn);
        physics.set_velocity(self.body, Vec3::ZERO);
        physics.set_spin(self.body, Vec3::ZERO);
        *self = Ride {
            kind: self.kind,
            body: self.body,
            wheels: vec![WheelState::default(); self.wheels.len()],
            steer: 0.0,
            lean: Vec2::ZERO,
            bank: 0.0,
            floor: vec3(0.0, 0.0, 1.0),
            air: 0,
            set_nose: false,
            set_spin: false,
            lies: 0,
            righting: 0,
        };
    }

    /// Drives it for one step: every force on it but gravity and what it
    /// strikes. Call it before `physics.step()`. The rays see the world as of
    /// the last step.
    pub fn step(
        &mut self,
        physics: &mut Physics3,
        controls: &Controls,
        handling: &Handling,
    ) -> Option<Landing> {
        let vehicle = self.vehicle();
        let chassis = Chassis::read(physics, self.body, vehicle)?;
        self.turn_wheel(&chassis, controls, handling);

        // What each wheel feels, all before any force.
        let feels: Vec<Option<Feel>> = (vehicle.wheels.iter())
            .map(|wheel| feel(physics, &chassis, vehicle, wheel, self.steer))
            .collect();
        let driven = (vehicle.wheels.iter().zip(&feels))
            .filter(|(wheel, feel)| wheel.drives && feel.is_some())
            .count();

        // The twist the wheels give about the line the vehicle faces along,
        // which a bike's rider answers.
        let mut rolling = 0.0;
        for (index, wheel) in vehicle.wheels.iter().enumerate() {
            if let Some(push) = side_of_wheel(physics, &chassis, wheel, &self.wheels[index]) {
                push.give(physics, &chassis);
            }
            let state = &mut self.wheels[index];
            state.pose.steer = if wheel.steers { self.steer } else { 0.0 };
            let Some(feel) = feels[index] else {
                hang(state, wheel, vehicle, controls, handling);
                continue;
            };
            let share = chassis.mass * wheel_share(vehicle, wheel);
            // The wheel across from it, if that is pressed onto its stop too.
            let across = (vehicle.wheels.iter().zip(&feels))
                .find(|(other, _)| other.hub.x == wheel.hub.x && other.hub.y == -wheel.hub.y)
                .filter(|_| wheel.hub.y != 0.0)
                .and_then(|(_, feel)| feel.as_ref())
                .filter(|other| other.lift > vehicle.bump);
            let press = press(&chassis, vehicle, handling, &feel, share, across, wheel.hub.y);
            let tyre = Tyre {
                share,
                press,
                engine: if wheel.drives {
                    chassis.mass / driven.max(1) as f32
                } else {
                    0.0
                },
                rear: wheel.hub.x < 0.0,
            };
            let grip = tyre.grip(&chassis, controls, handling, &feel);

            let below = (chassis.pos - feel.at).dot(chassis.up).max(0.0);
            let behind = feel.at + chassis.up * (below * (1.0 - handling.squat));
            // To the side its height is over the ground, whichever way the chassis
            // leans: by the chassis's own up, a tyre's grip in a hard turn would tip
            // it further the more it leaned, and take it right over from one bump.
            let over = (chassis.pos - feel.at).dot(feel.normal).max(0.0);
            let aside = feel.at + feel.normal * (over * (1.0 - handling.roll));
            for push in [
                Push { on: feel.on, force: feel.normal * press, at: feel.at },
                Push { on: feel.on, force: feel.ahead * grip.ahead, at: behind },
                Push { on: feel.on, force: feel.side * grip.side, at: aside },
            ] {
                push.give(physics, &chassis);
                rolling += cross(push.at - chassis.pos, push.force).dot(chassis.ahead);
            }

            state.pose.lift = feel.lift.clamp(-vehicle.droop, vehicle.bump);
            state.load = press / (share * chassis.gravity);
            state.slip = grip.slip;
            state.spin = grip.spin / wheel.radius;
            state.pose.roll = wrapped(state.pose.roll + state.spin * DT);
        }

        let landing = self.count_air(&chassis, &feels);
        let floor = (feels.iter().flatten()).fold(Vec3::ZERO, |all, feel| all + feel.normal);
        if floor != Vec3::ZERO {
            self.floor = unit(floor);
        }
        self.lean_rider(controls);
        self.bank_over(&chassis, controls, handling);
        if !controls.loose {
            self.shift_weight(physics, &chassis, controls, handling);
            self.hold_up(physics, &chassis, controls, handling, rolling);
        }
        self.right(physics, &chassis, controls);
        landing
    }

    /// Turns the steering toward what is asked, narrower the faster it goes:
    /// all of it asks for a turn of `corner` gravities. The wheels also swing
    /// toward the way the vehicle really moves, which catches a slide.
    fn turn_wheel(&mut self, chassis: &Chassis, controls: &Controls, handling: &Handling) {
        let along = chassis.vel.dot(chassis.ahead);
        let across = chassis.vel.dot(chassis.side);
        let most = self.most_steer(chassis, handling);
        let drift = if along > 30.0 && self.air == 0 {
            // A tyre slips a little to hold the turn asked for: only more than
            // that is a slide.
            let turn = handling.corner * chassis.gravity * controls.steer.abs().min(1.0);
            let holds = turn * DT / handling.bite.max(0.01);
            trig::atan2(across - across.clamp(-holds, holds), along) * handling.caster
        } else {
            0.0
        };
        let wanted = (controls.steer.clamp(-1.0, 1.0) * most + drift)
            .clamp(-handling.steer, handling.steer);
        let rate = handling.steer_rate * DT;
        self.steer += (wanted - self.steer).clamp(-rate, rate);
    }

    /// The furthest the wheels are turned at the speed it goes, in radians.
    fn most_steer(&self, chassis: &Chassis, handling: &Handling) -> f32 {
        // By its speed whichever way it slides: by the speed ahead alone, a slide
        // would turn the wheels further and so spin it. And along its own floor,
        // not the land's, for a loop.
        let speed = (chassis.vel - chassis.up * chassis.vel.dot(chassis.up)).length();
        let base = wheel_base(self.vehicle());
        // Wheels held over turn a tighter circle than upright ones.
        let corner = handling.corner * chassis.gravity * trig::cos(self.bank);
        let narrow = trig::atan(base * corner / speed.powi(2).max(1.0));
        handling.steer.min(narrow)
    }

    /// How much the floor it is on is a wall it climbs or a ceiling, from 0 to 1.
    fn steep(&self, chassis: &Chassis) -> f32 {
        ((STEEP.0 - self.floor.z) / (STEEP.0 - STEEP.1)).clamp(0.0, 1.0) * chassis.climbs()
    }

    /// Moves a bike's lean toward the one that balances the turn asked for. In a
    /// hop it stays as it was, and it comes upright through a jump.
    fn bank_over(&mut self, chassis: &Chassis, controls: &Controls, handling: &Handling) {
        if handling.balance <= 0.0 {
            return;
        }
        let wanted = if controls.loose || self.righting > 0 {
            0.0
        } else if self.air > 0 {
            if self.air < LANDING_AIR { self.bank } else { 0.0 }
        } else {
            let along = chassis.vel.dot(chassis.ahead);
            let steer = controls.steer.clamp(-1.0, 1.0) * self.most_steer(chassis, handling);
            let circle = wheel_base(self.vehicle()) * trig::cos(self.bank);
            let pull = along * along * trig::tan(steer) / circle;
            // A loop presses it to its floor harder than gravity does the flat.
            trig::atan(pull / chassis.gravity).clamp(-BANKED, BANKED) * (1.0 - self.steep(chassis))
        };
        let rate = BANKS * DT;
        self.bank += (wanted - self.bank).clamp(-rate, rate);
    }

    /// Moves the rider toward the inside of the turn, forward a little on the
    /// gas and back on the brake, and in the air the way the nose is tipped.
    fn lean_rider(&mut self, controls: &Controls) {
        const FOLLOWS: f32 = 0.12;
        let forward = if controls.lean != 0.0 {
            controls.lean
        } else if self.air > 0 {
            controls.pitch * 0.3
        } else if controls.throttle < 0.0 {
            -0.5
        } else {
            controls.throttle * 0.3
        };
        let wanted = vec2(forward.clamp(-1.0, 1.0), controls.steer.clamp(-1.0, 1.0));
        self.lean = self.lean + (wanted - self.lean) * FOLLOWS;
    }

    fn count_air(&mut self, chassis: &Chassis, feels: &[Option<Feel>]) -> Option<Landing> {
        if self.grounded() == 0 {
            self.air = self.air.saturating_add(1);
            return None;
        }
        let air = std::mem::take(&mut self.air);
        self.set_nose = false;
        self.set_spin = false;
        if air < LANDING_AIR {
            return None;
        }
        let normals = (feels.iter().flatten()).fold(Vec3::ZERO, |all, feel| all + feel.normal);
        let normal = unit(normals);
        let off = |up: Vec3| trig::atan2(cross(up, normal).length(), up.dot(normal));
        // A bike held over into its turn may land so: that is no miss.
        let (sin, cos) = trig::sin_cos(self.bank);
        let held = chassis.up * cos + cross(chassis.ahead, chassis.up) * sin;
        Some(Landing {
            air,
            speed: (-chassis.vel.z).max(0.0),
            into: (-chassis.vel.dot(normal)).max(0.0),
            angle: off(chassis.up).min(off(held)),
            going: chassis.vel.length(),
            normal,
        })
    }

    /// The rider's lean with wheels on the ground: it takes weight off one end
    /// and puts it on the other, `lean_shift` of what an end carries. So the
    /// nose rises or dips as it leaves a crest.
    fn shift_weight(
        &self,
        physics: &mut Physics3,
        chassis: &Chassis,
        controls: &Controls,
        handling: &Handling,
    ) {
        if self.air > 0 || self.grounded() == 0 || controls.lean == 0.0 || self.righting > 0 {
            return;
        }
        let lean = controls.lean.clamp(-1.0, 1.0);
        let arm = wheel_base(self.vehicle()) / 2.0 * handling.lean_shift;
        let turn = chassis.mass * chassis.gravity * arm / chassis.inertia.y;
        chassis.speed_turn(physics, chassis.side * (lean * turn));
    }

    /// The driver's own weight: a bike held upright and leaned into its turn,
    /// and any vehicle in the air brought level, its nose along its path or
    /// where the driver asks.
    fn hold_up(
        &mut self,
        physics: &mut Physics3,
        chassis: &Chassis,
        controls: &Controls,
        handling: &Handling,
        rolling: f32,
    ) {
        if self.righting > 0 {
            return;
        }
        // Off a steep floor for a moment, a bike in a loop rides on as it was.
        let steep = self.steep(chassis);
        let rides = self.air == 0 || (self.air < LANDING_AIR && steep > 0.0);
        let rides = rides && handling.balance > 0.0;
        let flying = self.air > 0 && !rides;
        if flying {
            self.turn_nose(physics, chassis, controls, handling);
            self.turn_round(physics, chassis, controls, handling);
            if controls.roll != 0.0 && handling.roll_turn > 0.0 {
                let leaning = -chassis.spin.dot(chassis.ahead);
                let wanted = controls.roll.clamp(-1.0, 1.0) * handling.roll_turn;
                chassis.speed_turn(physics, chassis.ahead * (-LEAN_TAKES * (wanted - leaning)));
                return;
            }
        }
        // Upside down it turns on as it was, so a flip comes round.
        if chassis.up.z <= 0.0 && !(rides && steep > 0.0) {
            return;
        }
        // How far it leans to its right, from upright.
        let level = chassis.ahead.ground().length().max(0.05);
        let right = vec3(-chassis.ahead.y / level, chassis.ahead.x / level, 0.0);
        let upright = if flying && chassis.up.z < 0.6 {
            // In a flip its nose far up or down is no lean to a side.
            vec2(chassis.up.z, chassis.ahead.z).length()
        } else {
            chassis.up.z
        };
        let mut lean = trig::atan2(chassis.up.dot(right), upright);
        if rides {
            // From the floor's up the steeper that is: on a wall, or over the top
            // of a loop, the world's says nothing of how a bike stands.
            let side = cross(self.floor, chassis.ahead);
            let stands = trig::atan2(chassis.up.dot(side), chassis.up.dot(self.floor));
            let most = SETTLES * chassis.climbs() + steep * std::f32::consts::PI;
            lean = wrapped(lean - wrapped(lean - stands).clamp(-most, most));
        }
        let leaning = -chassis.spin.dot(chassis.ahead);
        let mut turn = Vec3::ZERO;

        if handling.balance > 0.0 && lean.abs() < LOST_BALANCE {
            let k = handling.balance;
            let speed_up = k * k * (self.bank - lean) - 2.0 * k * leaning;
            turn = turn + chassis.ahead * -speed_up;
            // The rider also takes up what the wheels do to the balance, all
            // through the step as they do it: at once, before it, would carry the
            // bike further over than it is held each step.
            for way in [-0.5, 0.5] {
                let at = chassis.pos + chassis.side * (way * 2.0);
                physics.force(chassis.id, chassis.up * (-rolling * way), Some(at));
            }
        } else if flying && lean.abs() < LOST_BALANCE {
            let k = handling.air_level;
            turn = turn + chassis.ahead * -(-k * k * lean - 1.6 * k * leaning);
        }

        if handling.catch > 0.0 && self.air == 0 && self.grounded() < self.wheels.len() {
            turn = turn + self.caught(chassis, controls, handling);
        }

        if self.grounded() * 2 >= self.wheels.len() {
            // Toward turning as fast as the front wheels point, which keeps a
            // slide from becoming a spin.
            let along = chassis.vel.dot(chassis.ahead);
            let base = wheel_base(self.vehicle());
            let faster = if controls.slide { SLIDE_TURN } else { 1.0 };
            let wanted = along * trig::tan(self.steer) / base * faster;
            let turning = chassis.spin.dot(chassis.up);
            turn = turn + chassis.up * ((wanted - turning) * handling.steady);
        }

        chassis.speed_turn(physics, turn);
    }

    /// The rider's weight against a tip, with only some of the wheels down: a wheel
    /// that catches a bump tips a narrow vehicle, and on the ground nothing else
    /// holds it back. It is no more than `catch`, so a hard one still goes over.
    fn caught(&self, chassis: &Chassis, controls: &Controls, handling: &Handling) -> Vec3 {
        // How far it is tipped, from upright or from the floor it is on, whichever is
        // nearer: one that stands on a slope is not tipping.
        let tipped = |along: Vec3, floor: Vec3| {
            let flat = along - floor * along.dot(floor);
            trig::atan2(along.dot(floor), flat.length())
        };
        let up = vec3(0.0, 0.0, 1.0);
        let least = |along: Vec3| {
            let (world, floor) = (tipped(along, up), tipped(along, self.floor));
            if world * floor <= 0.0 { 0.0 } else { floor.signum() * world.abs().min(floor.abs()) }
        };
        let most = handling.catch;
        let push = |tip: f32, rate: f32| {
            let past = tip - tip.clamp(-CATCHES, CATCHES);
            if past == 0.0 { 0.0 } else { (-CATCH * CATCH * past - CATCH * rate).clamp(-most, most) }
        };
        // Its right side up is a roll to the left, about the way it faces.
        let roll = push(least(chassis.side), chassis.spin.dot(chassis.ahead));
        // A nose the rider lifts or drops themselves is theirs.
        let pitch = if controls.lean == 0.0 {
            push(least(chassis.ahead), -chassis.spin.dot(chassis.side))
        } else {
            0.0
        };
        chassis.ahead * roll + chassis.side * -pitch
    }

    /// The nose in the air. While the rider leans it turns the way they lean, as
    /// far round as they hold it, and where they let go it stays. Until they do,
    /// it finds its own way toward its path, less than all of it.
    fn turn_nose(
        &mut self,
        physics: &mut Physics3,
        chassis: &Chassis,
        controls: &Controls,
        handling: &Handling,
    ) {
        let lean = controls.lean.clamp(-1.0, 1.0);
        let rising = -chassis.spin.dot(chassis.side);
        self.set_nose |= lean != 0.0;
        let faster = if lean != 0.0 {
            // Past a steep slope it is a flip, tucked in and quicker, until it is
            // nearly round.
            let flips = chassis.up.z < FLIPS;
            let turn = if flips { handling.flip_turn } else { handling.lean_turn };
            LEAN_TAKES * (-lean * turn - rising)
        } else if chassis.up.z <= 0.0 {
            return;
        } else if self.set_nose {
            -LEAN_STOPS * rising
        } else {
            let k = handling.air_level;
            let nose = trig::atan2(chassis.ahead.z, chassis.ahead.ground().length().max(0.05));
            let path = trig::atan2(chassis.vel.z, chassis.vel.ground().length().max(40.0));
            let tipped = controls.pitch.clamp(-1.0, 1.0) * handling.air_pitch;
            // One that was spun meets the slope with the end it has ahead.
            let faces = if self.set_spin { chassis.faces_its_way() } else { 1.0 };
            let path = path * faces;
            let jump = ((self.air as f32 - HOPS.0) / (HOPS.1 - HOPS.0)).clamp(0.0, 1.0);
            let follow = HOP_FOLLOWS + (handling.air_follow - HOP_FOLLOWS) * jump;
            k * k * (path * follow - tipped - nose) - 1.6 * k * rising
        };
        chassis.speed_turn(physics, chassis.side * -faster);
    }

    /// A spin in the air, flat round, for as long as it is asked. Let go of, it
    /// finds its way to its path if it is near it, either end first, so one that
    /// is nearly round lands straight, and else it stops where it is.
    fn turn_round(
        &mut self,
        physics: &mut Physics3,
        chassis: &Chassis,
        controls: &Controls,
        handling: &Handling,
    ) {
        let spin = controls.spin.clamp(-1.0, 1.0);
        self.set_spin |= spin != 0.0 && handling.spin_turn > 0.0;
        if !self.set_spin {
            return;
        }
        let turning = chassis.spin.dot(chassis.up);
        let going = chassis.vel.ground();
        let faster = if spin != 0.0 {
            LEAN_TAKES * (spin * handling.spin_turn - turning)
        } else if chassis.up.z > 0.5 && going.length() > SLOW {
            let off = wrapped(going.angle() - chassis.ahead.ground().angle());
            let back = wrapped(off + std::f32::consts::PI);
            let off = if back.abs() < off.abs() { back } else { off };
            let finds = if off.abs() < SPIN_FINDS { SPIN_FOLLOWS * SPIN_FOLLOWS * off } else { 0.0 };
            finds - 2.0 * SPIN_FOLLOWS * turning
        } else {
            -LEAN_STOPS * turning
        };
        chassis.speed_turn(physics, chassis.up * faster);
    }

    /// Starts putting it back on its wheels, if it is not on them. A
    /// [`Controls::loose`] one waits for this.
    pub fn stand_up(&mut self, physics: &Physics3) {
        let tilt = physics.body(self.body).map_or(0.0, |body| body.turn.tilt());
        let held = self.grounded() * 2 >= self.wheels.len() && tilt < LYING * 0.7;
        if !held {
            self.lies = 0;
            self.righting = RIGHTING;
        }
    }

    /// Counts how long it has lain still, and puts it back on its wheels: it
    /// is lifted a little and turned upright, facing as it did.
    fn right(&mut self, physics: &mut Physics3, chassis: &Chassis, controls: &Controls) {
        let tilt = trig::atan2(chassis.up.ground().length(), chassis.up.z);
        if self.righting > 0 {
            self.righting -= 1;
            if tilt < 0.2 {
                self.righting = 0;
            }
        } else if controls.loose {
            self.lies = 0;
        } else {
            let held = self.grounded() * 2 >= self.wheels.len() && tilt < LYING;
            let still = chassis.vel.length() < 25.0 && chassis.spin.length() < 2.0;
            self.lies = if held || !still { 0 } else { self.lies + 1 };
            if self.lies >= LIES_FOR || (controls.right && self.lies >= ASKED_AFTER) {
                self.lies = 0;
                self.righting = RIGHTING;
            }
        }
        if self.righting == 0 {
            return;
        }
        let axis = cross(chassis.up, vec3(0.0, 0.0, 1.0));
        let axis = if axis.length() > 0.1 { unit(axis) } else { chassis.ahead };
        chassis.speed_turn(physics, axis * (tilt * 40.0) - chassis.spin * 11.0);

        let stands = self.vehicle().stands();
        let reach = vec3(0.0, 0.0, stands * 6.0);
        let height = (crash::ray_past_riders(physics, chassis.pos, chassis.pos - reach, Some(self.body)))
            .map(|hit| hit.distance);
        // Nothing under its middle, and yet it does not fall: it hangs on an
        // edge, and is lifted off it and on the way it faces.
        let hangs = height.is_none() && chassis.vel.z > -HANGING;
        let on = if hangs { unit(chassis.ahead.ground().at_height(0.0)) * OFF_AN_EDGE } else { Vec3::ZERO };
        let height = height.unwrap_or(if hangs { 0.0 } else { reach.z });
        let rise = (stands * 1.3 - height).clamp(-stands, stands) * 30.0 - chassis.vel.z * 9.0;
        let lift = vec3(
            on.x - chassis.vel.x * 2.0,
            on.y - chassis.vel.y * 2.0,
            (chassis.gravity + rise).max(0.0),
        );
        physics.force(self.body, lift * chassis.mass, None);
    }
}

/// The body as a step begins, and the lines it is turned along.
struct Chassis {
    id: u32,
    pos: Vec3,
    vel: Vec3,
    spin: Vec3,
    turn: Turn3,
    ahead: Vec3,
    side: Vec3,
    up: Vec3,
    mass: f32,
    /// About each of its own axes.
    inertia: Vec3,
    /// How strong gravity is, and gravity.
    gravity: f32,
    pull: Vec3,
}

impl Chassis {
    fn read(physics: &Physics3, id: u32, vehicle: &Vehicle) -> Option<Chassis> {
        let body = physics.body(id)?;
        let mass = physics.mass(id)?;
        let size = vehicle.chassis;
        let part = mass / 12.0;
        let (x, y, z) = (size.x * size.x, size.y * size.y, size.z * size.z);
        Some(Chassis {
            id,
            pos: body.pos,
            vel: body.vel,
            spin: body.spin,
            turn: body.turn,
            ahead: body.turn.apply(vec3(1.0, 0.0, 0.0)),
            side: body.turn.apply(vec3(0.0, 1.0, 0.0)),
            up: body.turn.apply(vec3(0.0, 0.0, 1.0)),
            mass,
            inertia: vec3(part * (y + z), part * (x + z), part * (x + y)),
            gravity: physics.gravity().length().max(1.0),
            pull: physics.gravity(),
        })
    }

    /// A place given from the chassis's origin, in the world.
    fn at(&self, local: Vec3) -> Vec3 {
        self.pos + self.turn.apply(local)
    }

    /// How far it faces the way it goes, seen from above: 1 all of it, -1 for one
    /// that goes tail first.
    fn faces_its_way(&self) -> f32 {
        let (ahead, going) = (self.ahead.ground(), self.vel.ground());
        ahead.dot(going) / (ahead.length() * going.length()).max(1.0e-3)
    }

    /// How much it goes up, down or upside down, and not level, from 0 to 1.
    fn climbs(&self) -> f32 {
        let far = self.ahead.z.abs().max(-self.up.z);
        ((far - CLIMBS.0) / (CLIMBS.1 - CLIMBS.0)).clamp(0.0, 1.0)
    }

    /// How fast the place `at` on it moves.
    fn vel_at(&self, at: Vec3) -> Vec3 {
        self.vel + cross(self.spin, at - self.pos)
    }

    /// The mass a push at `at` along `way` has to move: less than all of it the
    /// more the push would turn it instead.
    fn mass_at(&self, at: Vec3, way: Vec3) -> f32 {
        let arm = cross(at - self.pos, way);
        let part = |line: Vec3, inertia: f32| arm.dot(line).powi(2) / inertia;
        1.0 / (1.0 / self.mass
            + part(self.ahead, self.inertia.x)
            + part(self.side, self.inertia.y)
            + part(self.up, self.inertia.z))
    }

    /// Turns it faster by `rate`, in radians a second squared, for a step.
    fn speed_turn(&self, physics: &mut Physics3, rate: Vec3) {
        if rate == Vec3::ZERO {
            return;
        }
        let twist = self.ahead * (rate.dot(self.ahead) * self.inertia.x)
            + self.side * (rate.dot(self.side) * self.inertia.y)
            + self.up * (rate.dot(self.up) * self.inertia.z);
        physics.twist(self.id, twist * DT);
    }
}

/// A force on the vehicle, and its answer on what the wheel stands on, which
/// moves it only if it is a body that can move: another vehicle.
struct Push {
    on: u32,
    force: Vec3,
    at: Vec3,
}

impl Push {
    fn give(&self, physics: &mut Physics3, chassis: &Chassis) {
        physics.force(chassis.id, self.force, Some(self.at));
        physics.force(self.on, self.force * -1.0, Some(self.at));
    }
}

/// The ground a wheel touches.
#[derive(Clone, Copy)]
struct Feel {
    /// Whose ground it is.
    on: u32,
    at: Vec3,
    normal: Vec3,
    /// The way the wheel rolls and its axle, both along the ground.
    ahead: Vec3,
    side: Vec3,
    /// How far up from rest the ground holds the hub. It may be past `bump`.
    lift: f32,
    /// How fast the wheel's place moves over the ground.
    vel: Vec3,
}

/// Feels for the ground under a wheel: a ray from the wheel's top at full bump
/// down to its foot at full droop, at each of [`RAYS`]. The ground that holds
/// the round wheel highest is the one it stands on.
fn feel(
    physics: &Physics3,
    chassis: &Chassis,
    vehicle: &Vehicle,
    wheel: &Wheel,
    steer: f32,
) -> Option<Feel> {
    let (sin, cos) = trig::sin_cos(if wheel.steers { steer } else { 0.0 });
    let above = vehicle.bump + wheel.radius;
    let length = above + vehicle.droop + wheel.radius;
    let mut best: Option<(f32, RayHit3)> = None;
    for share in RAYS {
        let along = share * wheel.radius;
        let from = chassis.at(wheel.hub + vec3(cos * along, sin * along, above));
        let to = from - chassis.up * length;
        let Some(hit) = crash::ray_past_riders(physics, from, to, Some(chassis.id)) else {
            continue;
        };
        // One that starts inside a thing found a wall beside the wheel.
        if hit.distance <= 0.0 || hit.normal.dot(chassis.up) < LEAST_FACING {
            continue;
        }
        // Flat on its back, the wheel's top is under the land, whose underside
        // is no ground: pressing on it would hold the vehicle down for good. The
        // top of a loop faces down too, but nothing is between it and the chassis.
        if hit.normal.z < 0.0
            && crash::ray_past_riders(physics, chassis.pos, from, Some(chassis.id)).is_some()
        {
            continue;
        }
        let rim = (wheel.radius * wheel.radius - along * along).sqrt();
        let lift = above - hit.distance + rim;
        if best.is_none_or(|(most, _)| lift > most) {
            best = Some((lift, hit));
        }
    }
    let (lift, hit) = best.filter(|(lift, _)| *lift > -vehicle.droop)?;
    let axle = chassis.turn.apply(vec3(-sin, cos, 0.0));
    let side = unit(axle - hit.normal * axle.dot(hit.normal));
    Some(Feel {
        on: hit.body,
        at: hit.at,
        normal: hit.normal,
        ahead: cross(side, hit.normal),
        side,
        lift,
        vel: chassis.vel_at(hit.at) - vel_of(physics, hit.body, hit.at),
    })
}

/// How hard the ground presses the wheel: the spring, its damper and the stop.
/// `across` is the wheel at the axle's other end, when both are on their stops,
/// and `out` how far to the side this one is.
fn press(
    chassis: &Chassis,
    vehicle: &Vehicle,
    handling: &Handling,
    feel: &Feel,
    share: f32,
    across: Option<&Feel>,
    out: f32,
) -> f32 {
    let weight = share * chassis.gravity;
    // From nothing at full droop, through the wheel's weight at rest, to
    // `bump_load` weights at full bump, with no corner at rest.
    let curve = (handling.bump_load - 1.0 - vehicle.bump / vehicle.droop).max(0.0);
    let pressed = feel.lift.clamp(0.0, vehicle.bump) / vehicle.bump;
    let spring = 1.0 + feel.lift.min(vehicle.bump) / vehicle.droop + curve * pressed * pressed;
    let past = (feel.lift - vehicle.bump).max(0.0);

    let closes = |feel: &Feel| -feel.vel.dot(feel.normal) / feel.normal.dot(chassis.up);
    let closing = closes(feel);
    let natural = 2.0 * (chassis.gravity / vehicle.droop).sqrt();
    let damper = if closing > 0.0 {
        // Stiffer the further in, as a desert racer's is, for landings.
        let deep = 1.0 + DEEP_DAMP * pressed * pressed;
        natural * handling.damp_bump * deep * closing / (1.0 + closing / BLOW_OFF)
    } else {
        natural * handling.damp_droop * closing
    };
    let mut press = weight * spring + share * damper;
    if past > 0.0 {
        // A hard stop is worked from the mass the wheel really moves there, or
        // it would throw a narrow vehicle about its middle.
        let moves = chassis.mass_at(feel.at, feel.normal).min(share);
        let stop = |past: f32, closing: f32| {
            let back = if closing > 0.0 { 1.0 } else { STOP_BACK };
            STOP * STOP * past * back + STOP_DAMP / DT * closing.max(0.0)
        };
        press += match across {
            None => moves * stop(past, closing),
            // What both do alike stops its fall. What they do apart only rolls
            // it, which takes little: by the mass that falls, the two would throw
            // it from one side to the other, harder each step.
            Some(other) => {
                let all = stop(past, closing);
                let alike = (all + stop(other.lift - vehicle.bump, closes(other))) / 2.0;
                let rolls = (chassis.inertia.x / (4.0 * out * out)).min(moves);
                moves * alike + rolls * (all - alike)
            }
        };
    }
    press.max(0.0)
}

/// What a tyre has to work with.
struct Tyre {
    /// The mass its wheel carries at rest.
    share: f32,
    /// How hard the ground presses it.
    press: f32,
    /// The mass its part of the engine moves.
    engine: f32,
    rear: bool,
}

/// What a tyre does: its forces ahead and to the side, how fast it slips, and
/// how fast its rim goes.
struct Grip {
    ahead: f32,
    side: f32,
    slip: f32,
    spin: f32,
}

impl Tyre {
    fn grip(
        &self,
        chassis: &Chassis,
        controls: &Controls,
        handling: &Handling,
        feel: &Feel,
    ) -> Grip {
        let along = feel.vel.dot(feel.ahead);
        let across = feel.vel.dot(feel.side);
        // What stops this wheel's mass over the ground in a few steps, and
        // holds up the weight on it against a slope.
        let steep = chassis.pull.dot(feel.normal).abs().max(chassis.gravity * 0.3);
        let weight = self.press.min(self.share * chassis.gravity * 2.0);
        let stop = |speed: f32, way: Vec3| {
            -self.share * speed * handling.bite / DT - weight * chassis.pull.dot(way) / steep
        };
        let throttle = controls.throttle.clamp(-1.0, 1.0);
        let locked = controls.slide && self.rear;
        let top = if throttle < 0.0 { handling.reverse_speed } else { handling.top_speed };
        let braking = throttle * along < 0.0 && along.abs() > PARK_SPEED;

        let ahead = if locked {
            // Dragged and not held: what is left of the grip still turns it.
            let fast = ((along.abs() - SLIDES_ON.0) / (SLIDES_ON.1 - SLIDES_ON.0)).clamp(0.0, 1.0);
            let drags = 1.0 - (1.0 - handling.slide_brake) * fast;
            let most = self.press * handling.grip_rear * handling.slide * drags;
            stop(along, feel.ahead).clamp(-most, most)
        } else if braking || (throttle == 0.0 && along.abs() < PARK_SPEED) {
            let most = handling.brake * self.share;
            stop(along, feel.ahead).clamp(-most, most)
        } else if throttle == 0.0 {
            -handling.coast * self.share * along.signum()
        } else {
            let left = 1.0 - (along * throttle.signum() / top).max(0.0).powi(2);
            let drag = if left < 0.0 { handling.coast } else { handling.push };
            throttle * left.max(-1.0) * drag * self.engine
        };
        let side = stop(across, feel.side);

        let slip = if locked { vec2(along, across).length() } else { across.abs() };
        let best = if self.rear { handling.grip_rear } else { handling.grip_front };
        let slid = (slip / handling.slide_speed).min(1.0);
        let holds = self.press.min(self.share * chassis.gravity * MOST_LOADED);
        let most = holds * best * (1.0 + (handling.slide - 1.0) * slid);
        let counts = if locked { 1.0 } else { AHEAD_COUNTS };
        let asked = vec2(ahead * counts, side).length().max(ahead.abs());
        let cut = if asked > most { most / asked } else { 1.0 };
        // A wheel asked for more than the ground gives spins.
        let spins = if cut < 1.0 && throttle != 0.0 && !braking && self.engine > 0.0 {
            (top * 0.3 * (1.0 - cut)) * throttle
        } else {
            0.0
        };
        let mut push = vec2(ahead, side) * cut;
        if controls.slide {
            // Sideways, all that a tyre holds by would stop it. What pushes back
            // along the way it goes counts for less, and what turns it for all.
            let going = vec2(along, across);
            let speed = going.length();
            let fast = ((speed - SLIDES_ON.0) / (SLIDES_ON.1 - SLIDES_ON.0)).clamp(0.0, 1.0);
            let way = going * (1.0 / speed.max(1.0));
            let back = push.dot(way).min(0.0);
            push -= way * (back * (1.0 - handling.slide_brake) * fast);
        }
        Grip {
            ahead: push.x,
            side: push.y,
            slip: slip.max(spins.abs()),
            spin: if locked { 0.0 } else { along + spins },
        }
    }
}

/// A wheel off the ground: its hub drops until it hangs, and it turns as the
/// engine and the brake have it.
fn hang(
    state: &mut WheelState,
    wheel: &Wheel,
    vehicle: &Vehicle,
    controls: &Controls,
    handling: &Handling,
) {
    state.pose.lift = (state.pose.lift - HANG_SPEED * DT).max(-vehicle.droop);
    state.load = 0.0;
    state.slip = 0.0;
    let wanted = if controls.slide && wheel.hub.x < 0.0 {
        0.0
    } else if wheel.drives && controls.throttle > 0.0 {
        handling.top_speed / wheel.radius
    } else {
        state.spin * 0.9
    };
    state.spin += (wanted - state.spin) * 0.08;
    state.pose.roll = wrapped(state.pose.roll + state.spin * DT);
}

/// A wheel that sticks out past the chassis has a side too: a ray along its
/// axle finds a wall, or another vehicle, and pushes off it.
fn side_of_wheel(
    physics: &Physics3,
    chassis: &Chassis,
    wheel: &Wheel,
    state: &WheelState,
) -> Option<Push> {
    if wheel.hub.y == 0.0 {
        return None;
    }
    let height = wheel.hub.z + state.pose.lift;
    let out = wheel.hub.y + wheel.hub.y.signum() * wheel.width / 2.0;
    let from = chassis.at(vec3(wheel.hub.x, 0.0, height));
    let to = chassis.at(vec3(wheel.hub.x, out, height));
    let hit = crash::ray_past_riders(physics, from, to, Some(chassis.id))?;
    if hit.distance <= 0.0 || hit.normal.z.abs() > 0.5 {
        return None;
    }
    let share = chassis.mass / 4.0;
    let closing = -(chassis.vel_at(hit.at) - vel_of(physics, hit.body, hit.at)).dot(hit.normal);
    let depth = out.abs() - hit.distance;
    let force = share * (WALL * WALL * depth + WALL * closing).max(0.0);
    // At the height of the middle, so a wall does not tip it over.
    let at = hit.at + chassis.up * (chassis.pos - hit.at).dot(chassis.up);
    Some(Push { on: hit.body, force: hit.normal * force, at })
}

/// The part of a vehicle's weight a wheel carries at rest, from how far each
/// axle is from its middle.
pub fn wheel_share(vehicle: &Vehicle, wheel: &Wheel) -> f32 {
    let front = axle(vehicle, true);
    let rear = axle(vehicle, false);
    let is_front = wheel.hub.x > 0.0;
    let beside = (vehicle.wheels.iter())
        .filter(|other| (other.hub.x > 0.0) == is_front)
        .count();
    let arm = if is_front { -rear } else { front };
    arm / (front - rear) / beside as f32
}

/// How far apart a vehicle's axles are.
pub fn wheel_base(vehicle: &Vehicle) -> f32 {
    axle(vehicle, true) - axle(vehicle, false)
}

/// Where along x the front or the rear axle is.
fn axle(vehicle: &Vehicle, front: bool) -> f32 {
    let hubs = || vehicle.wheels.iter().map(|wheel| wheel.hub.x);
    if front {
        hubs().fold(0.0, f32::max)
    } else {
        hubs().fold(0.0, f32::min)
    }
}

/// How fast a place on a body moves, still for one that is not there.
fn vel_of(physics: &Physics3, id: u32, at: Vec3) -> Vec3 {
    physics.body(id).map_or(Vec3::ZERO, |body| {
        body.vel + cross(body.spin, at - body.pos)
    })
}

/// Kilometers an hour, for the HUD, from units a second.
pub fn km_per_hour(speed: f32) -> f32 {
    speed / METER * 3.6
}

pub(crate) fn cross(a: Vec3, b: Vec3) -> Vec3 {
    vec3(
        a.y * b.z - a.z * b.y,
        a.z * b.x - a.x * b.z,
        a.x * b.y - a.y * b.x,
    )
}

/// `v` with a length of 1, or `v` when it has none.
pub(crate) fn unit(v: Vec3) -> Vec3 {
    let length = v.length();
    if length > 0.0 { v * (1.0 / length) } else { v }
}

/// An angle brought to between −π and π.
pub fn wrapped(angle: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    (angle + PI).rem_euclid(TAU) - PI
}

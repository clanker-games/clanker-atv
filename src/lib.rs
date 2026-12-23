//! The game. So far it is the vehicles in the basin, or on a test course: four
//! of them, one driven and three parked, that can be driven into.
//!
//! Its tuning is `tuning.toml`, its asset files go in `assets/`, and its tests are
//! in `tests/`. `cargo sim` runs it headless; `cargo play` opens its window.

use engine::Grade;
use engine::prelude::*;
use physics::prelude::*;
use serde::{Deserialize, Serialize};

use course::COURSE;
use ride::{Controls, Handling, Kind, Ride};
pub use start::{Map, Start};

pub mod basin;
pub mod course;
pub mod garage;
pub mod ride;
pub mod start;

/// The canvas, in pixels.
pub const CANVAS_SIZE: (u32, u32) = (640, 360);

/// A vehicle this far under the ground, or below where there is none, has left the land.
const FALL: f32 = 60.0;
/// A chassis that strikes something slower than this makes no event.
const STRIKE_SPEED: f32 = 15.0;
/// How far round the view the shadows reach, in units. They are half of a
/// frame's time: `examples/time.rs` measures it.
const SHADOW_REACH: f32 = 220.0;

/// Where the haze begins and where it hides all, in units.
const HAZE: (f32, f32) = (900.0, 3800.0);

/// What the picture is moved by once the scene is drawn, and before the HUD:
/// a little more contrast and color, warm where it is light, as the sand is, and
/// violet in the shade. It is the look only, and a player may turn it off.
pub const GRADE: Grade = Grade {
    contrast: 1.1,
    saturation: 1.12,
    light: Color::rgba(255, 224, 165, 45),
    dark: Color::rgba(60, 40, 120, 70),
};

/// The way toward the sun, its length the steps it lifts what faces it.
pub const LIGHT: Vec3 = vec3(-0.5, 0.35, 1.0);

/// The color of the light and of the shade.
pub const TINT: (Color, Color) =
    (Color::rgba(255, 214, 150, 40), Color::rgba(70, 84, 160, 64));

const HUD_INK: Color = Color::hex(0xff_f4_d8);

const BAR: HintBar = HintBar::new(Rect::new(0.0, 349.0, 640.0, 11.0));

/// The numbers a person tunes while watching.
///
/// `tuning.toml` is the only place the values live. It is embedded here as the
/// default, `play` watches it on disk, and `sim` replaces or overrides it per run.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tuning {
    pub bg_color: Color,
    pub vehicle: Kind,
    pub start: Start,
    pub gravity: f32,
    pub camera_back: f32,
    pub camera_up: f32,
    pub camera_turn: f32,
    pub camera_angle: f32,
    pub quad: Handling,
    pub bike: Handling,
    pub buggy: Handling,
    pub truck: Handling,
}

impl Tuning {
    pub fn handling(&self, kind: Kind) -> &Handling {
        match kind {
            Kind::Quad => &self.quad,
            Kind::Bike => &self.bike,
            Kind::Buggy => &self.buggy,
            Kind::Truck => &self.truck,
        }
    }
}

impl Default for Tuning {
    /// The embedded `tuning.toml`. Panics if that file is not a complete tuning,
    /// which any test that makes a world would catch.
    fn default() -> Self {
        match parse_tuning(include_str!("../tuning.toml")) {
            Ok(tuning) => tuning,
            Err(error) => panic!("tuning.toml: {error}"),
        }
    }
}

/// A fact the game emits during a step. `vehicle` is an index in `World::rides`.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// It touched down after `air` steps, falling at `speed`.
    Landed { vehicle: u32, air: u32, speed: f32 },
    /// Its chassis struck body `other`: the course, or another vehicle.
    Struck { vehicle: u32, other: u32, speed: f32 },
    /// It lay still and is being put back on its wheels.
    Righted { vehicle: u32 },
    /// It left the course and was put back where it parks.
    Returned { vehicle: u32 },
    /// The player drives this one now.
    Swapped { vehicle: u32 },
}

/// The whole state of the game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct World {
    pub rng: Rng,
    pub tuning: Tuning,
    /// Where it started, which says the land it is on.
    pub start: Start,
    pub physics: Physics3,
    /// One of each kind, in the order of `Kind::ALL`. A ride's body has its
    /// index as its id.
    pub rides: Vec<Ride>,
    /// The index of the one the player drives.
    pub driven: u32,
    /// The way the camera looks, seen from above, which turns after the vehicle.
    pub view: f32,
    /// The height the camera follows, which smooths the bumps out.
    pub view_z: f32,
    pub prev_input: Input,
}

/// How high the ground is at a place of a land, and `None` off it.
fn ground(map: Map, at: Vec2) -> Option<f32> {
    let course = Rect::new(-40.0, -40.0, COURSE.x + 80.0, COURSE.y + 80.0);
    match map {
        Map::Course => course.contains(at).then_some(0.0),
        Map::Basin => basin::land().height_at(at.x, at.y),
    }
}

impl World {
    pub fn ride(&self) -> &Ride {
        &self.rides[self.driven as usize]
    }

    /// The driven vehicle's body.
    pub fn body(&self) -> &Body3 {
        self.body_of(self.driven as usize)
    }

    /// The body of a vehicle by its index.
    pub fn body_of(&self, index: usize) -> &Body3 {
        match self.physics.body(self.rides[index].body) {
            Some(body) => body,
            None => panic!("vehicle {index} has no body"),
        }
    }

    /// The camera: behind the driven vehicle and above it, and nearer where
    /// something stands between them.
    pub fn camera(&self) -> Camera3 {
        let body = self.body();
        let length = self.ride().vehicle().chassis.x;
        let at = body.pos.ground().at_height(self.view_z + 6.0);
        let back = Vec2::from_angle(self.view) * -(self.tuning.camera_back + length);
        let wanted = back.at_height(self.tuning.camera_up + length * 0.3);
        let share = match self.physics.ray(at, at + wanted, Some(body.id)) {
            Some(hit) => (hit.distance / wanted.length() * 0.9).max(0.2),
            None => 1.0,
        };
        let ahead = Vec2::from_angle(self.view) * 20.0;
        Camera3::look(at + wanted * share, at + ahead.at_height(4.0))
            .angle(self.tuning.camera_angle)
    }

    fn controls(input: &Input) -> Controls {
        let gas = input.up || input.a;
        Controls {
            throttle: f32::from(gas) - f32::from(input.down),
            steer: input.axis_x(),
            pitch: -input.axis_y(),
            slide: input.b,
            right: input.b,
        }
    }

    fn follow(&mut self) {
        let body = self.body();
        let going = body.vel.ground();
        let ahead = body.turn.apply(vec3(1.0, 0.0, 0.0)).ground();
        let (z, share) = (body.pos.z, self.tuning.camera_turn * DT);
        // Between the way it faces and the way it goes, so a slide shows. One
        // on its end or going backward leaves the view as it is.
        if ahead.length() > 0.3 {
            let mut way = ahead.normalized();
            if going.dot(way) > 40.0 {
                way = (way + going.normalized()).normalized();
            }
            self.view = ride::wrapped(self.view + ride::wrapped(way.angle() - self.view) * share);
        }
        self.view_z += (z - self.view_z) * (8.0 * DT);
    }
}

impl Game for World {
    const NAME: &'static str = "atv";
    const TITLE: &'static str = "Clanker ATV";
    const ICON: Option<&'static [u8]> = Some(include_bytes!("../icon.png"));

    const CANVAS_SIZE: (u32, u32) = CANVAS_SIZE;

    /// The window draws the scene on the GPU, at its own size (the engine's A192).
    const GPU_SCENE: bool = true;

    /// Every file in `assets/`, listed beside the vehicles that use them.
    const ASSETS: &'static [AssetFile<'static>] = garage::ASSETS;

    type Tuning = Tuning;
    type Event = Event;
    type Frame = DrawList;

    fn new(seed: u64, tuning: Tuning) -> Self {
        let units = garage::METER;
        let mut physics = Physics3::new(units, vec3(0.0, 0.0, -tuning.gravity));
        match tuning.start.map() {
            Map::Course => course::build(&mut physics),
            Map::Basin => basin::build(&mut physics),
        }
        // One step, so the first frame's rays see the course.
        physics.step();
        let mut driven = 0;
        let mut rides = Vec::new();
        for (index, kind) in Kind::ALL.into_iter().enumerate() {
            let (ground, turn) = if kind == tuning.vehicle {
                driven = index as u32;
                tuning.start.place()
            } else {
                tuning.start.parked(index)
            };
            let handling = tuning.handling(kind);
            let ride = Ride::new(kind, &mut physics, index as u32, ground, turn, handling);
            rides.push(ride);
        }
        let mut world = World {
            rng: Rng::new(seed),
            start: tuning.start,
            tuning,
            physics,
            rides,
            driven,
            view: 0.0,
            view_z: 0.0,
            prev_input: Input::NONE,
        };
        world.view = world.body().turn.heading();
        world.view_z = world.body().pos.z;
        world
    }

    fn step(&mut self, input: &Input, events: &mut Vec<Event>) {
        if input.newly_pressed(&self.prev_input).start {
            self.driven = (self.driven + 1) % self.rides.len() as u32;
            self.view = self.body().turn.heading();
            self.view_z = self.body().pos.z;
            events.push(Event::Swapped { vehicle: self.driven });
        }
        self.prev_input = *input;

        for (index, ride) in self.rides.iter_mut().enumerate() {
            let vehicle = index as u32;
            let controls = if vehicle == self.driven {
                World::controls(input)
            } else {
                Controls::default()
            };
            let was = ride.righting;
            let handling = self.tuning.handling(ride.kind);
            if let Some(landing) = ride.step(&mut self.physics, &controls, handling) {
                let (air, speed) = (landing.air, landing.speed);
                events.push(Event::Landed { vehicle, air, speed });
            }
            if ride.righting > was {
                events.push(Event::Righted { vehicle });
            }
        }

        for hit in self.physics.step() {
            if hit.speed >= STRIKE_SPEED {
                let (vehicle, other, speed) = (hit.a, hit.b, hit.speed);
                events.push(Event::Struck { vehicle, other, speed });
            }
        }

        for (index, ride) in self.rides.iter_mut().enumerate() {
            let gone = (self.physics.body(ride.body)).is_none_or(|body| {
                body.pos.z < ground(self.start.map(), body.pos.ground()).unwrap_or(0.0) - FALL
            });
            if gone {
                let (ground, turn) = self.start.parked(index);
                ride.place(&mut self.physics, ground, turn);
                events.push(Event::Returned { vehicle: index as u32 });
            }
        }
        self.follow();
    }

    fn draw(&self, d: &mut DrawList) {
        let horizon = self.tuning.bg_color;
        d.clear(horizon);
        let camera = self.camera();
        d.scene(camera)
            .light(LIGHT)
            .soft()
            .baked(basin::shade::STEPS)
            .tint(TINT.0, TINT.1)
            .haze(horizon, HAZE.0, HAZE.1)
            .sky(Color::hex(0x6f_a8_dc), horizon)
            .shadows(SHADOW_REACH);
        match self.start.map() {
            Map::Course => course::draw(d, camera.from),
            Map::Basin => basin::draw(d, camera.from),
        }
        for (index, ride) in self.rides.iter().enumerate() {
            let (body, id) = (self.body_of(index), index as u32);
            let stance = garage::Stance {
                pos: body.pos,
                turn: body.turn,
                wheels: &ride.poses(),
                lean: ride.lean,
                // The parked ones stand empty.
                ridden: id == self.driven,
            };
            garage::draw_vehicle(d, ride.vehicle(), index, &stance, id);
        }
        d.end_scene();
        d.finish().graded(GRADE);

        let ride = self.ride();
        let speed = ride::km_per_hour(self.body().vel.length());
        let said = format!("{}  {speed:.0} km/h", ride.vehicle().name.to_uppercase());
        d.text(vec2(8.0, 8.0), &said, HUD_INK).tag("hud", 0);
        BAR.draw(&self.hints(), d);
    }

    fn set_tuning(&mut self, tuning: Tuning) {
        self.physics.set_gravity(vec3(0.0, 0.0, -tuning.gravity));
        self.tuning = tuning;
    }

    /// Every vehicle is on the land, finite, at a speed a vehicle can have,
    /// with its hubs within their travel.
    fn check_invariants(&self) -> Result<(), String> {
        for kind in Kind::ALL {
            let name = kind.vehicle().name;
            (self.tuning.handling(kind).check()).map_err(|error| format!("{name}: {error}"))?;
        }
        for (index, ride) in self.rides.iter().enumerate() {
            let vehicle = ride.vehicle();
            let name = vehicle.name;
            let body = self.body_of(index);
            let (pos, vel) = (body.pos, body.vel);
            if !(pos.is_finite() && vel.is_finite() && body.spin.is_finite()) {
                return Err(format!("the {name} is at {pos:?} going {vel:?}"));
            }
            let under = ground(self.start.map(), pos.ground()).is_some_and(|high| pos.z < high);
            if under {
                return Err(format!("the {name} is under the ground at {pos:?}"));
            }
            if vel.length() > 1000.0 {
                return Err(format!("the {name} goes {} units a second", vel.length()));
            }
            for (wheel, state) in ride.wheels.iter().enumerate() {
                let lift = state.pose.lift;
                if !(lift >= -vehicle.droop && lift <= vehicle.bump) {
                    return Err(format!("wheel {wheel} of the {name} has a lift of {lift}"));
                }
            }
        }
        Ok(())
    }

    /// Off the ground for a second, on the slope, and in each vehicle.
    fn goals(&self, goals: &mut Goals) {
        let pos = self.body().pos;
        goals.reach("long_jump", self.ride().air > 60);
        match self.start.map() {
            Map::Course => {
                goals.reach("on_the_slope", pos.y > course::SLOPE_Y.0 && pos.z > 40.0);
            }
            Map::Basin => {
                goals.reach("off_the_hill", pos.ground().distance(basin::MIDDLE) > 700.0);
                goals.reach("in_the_canyon", pos.z < -50.0);
            }
        }
        goals.reach("righted", self.rides.iter().any(|ride| ride.righting > 0));
    }

    /// A stretch of driving, mostly on the gas, now and then another vehicle.
    fn next_move(&self, rng: &mut Rng) -> Option<Move> {
        let held = [
            "up", "up", "up+left", "up+right", "a+down", "up+right+b", "up+left+b", "down",
            "down+left", "right",
        ];
        let swap = if rng.chance(0.08) { "start wait " } else { "" };
        let frames = rng.range_i32(15, 200);
        let script = format!("{swap}{}:{frames}", held[rng.index(held.len())]);
        let script = Script::parse_inline(&script)
            .unwrap_or_else(|error| panic!("a stretch of driving is a script: {error:?}"));
        Some(Move::new(script))
    }
}

impl World {
    fn hints(&self) -> Vec<Hint> {
        let mut hints = Vec::new();
        if self.ride().lies > 10 {
            hints.push(Hint::key(buttons::B, "get back up"));
        } else if self.ride().air > 15 {
            hints.push(Hint::key("^v", "tip the nose"));
        } else {
            hints.push(Hint::key(buttons::A, "gas"));
            hints.push(Hint::key("v", "brake"));
            hints.push(Hint::key("<>", "steer"));
            hints.push(Hint::key(buttons::B, "slide"));
        }
        hints.push(Hint::key(buttons::START, "next vehicle"));
        BAR.fit(hints)
    }
}

//! The game. So far it is the vehicles in the basin, or on a test course: one
//! for each of up to six players, `seat.rs`, who play a rollback match.
//!
//! Its tuning is `tuning.toml`, its asset files go in `assets/`, and its tests are
//! in `tests/`. `cargo sim` runs it headless; `cargo play` opens its window.

use engine::Grade;
use engine::prelude::*;
use physics::prelude::*;
use serde::{Deserialize, Serialize};

use challenges::Challenges;
use crash::Rider;
use ride::{Handling, Kind, Ride};
pub use seat::{SEATS, Seat};
pub use start::Start;
pub use travel::{Map, Travel};

pub mod basin;
pub mod bmx;
pub mod challenges;
pub mod course;
pub mod crash;
pub mod garage;
pub mod motor;
pub mod mount;
pub mod ride;
pub mod seat;
pub mod start;
pub mod travel;
pub mod tricks;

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

const BAR: HintBar = HintBar {
    actions: World::ACTIONS,
    ..HintBar::new(Rect::new(0.0, 349.0, 640.0, 11.0))
};

/// The rider's weight forward and back, on the ground and in the air.
pub const LEAN_FORWARD: Act = Act::of(World::ACTIONS, "lean_forward");
pub const LEAN_BACK: Act = Act::of(World::ACTIONS, "lean_back");
/// Opens the picker of maps, `travel.rs`.
pub const MAP: Act = Act::of(World::ACTIONS, "map");
/// The rear wheels' brake, a spin in the air, and what gets one back up.
pub const SLIDE: Act = Act::of(World::ACTIONS, "slide");
/// What only gets one back up.
pub const GET_UP: Act = Act::of(World::ACTIONS, "get_up");

/// Whether the rear wheels' brake is held. `b` is the touch screen's button for it,
/// which has none for an action.
pub fn slides(input: &Input) -> bool {
    input.b || input.held(SLIDE)
}

/// Whether a player asks to get back up.
pub fn asks_up(input: &Input) -> bool {
    slides(input) || input.held(GET_UP)
}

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
    pub camera_trick: f32,
    pub camera_angle: f32,
    pub crash_toss: f32,
    pub crash_least: f32,
    pub crash_most: f32,
    pub tricks: tricks::Worth,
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

/// A fact the game emits during a step. `vehicle` is the seat whose it is.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    /// It touched down after `air` steps, falling at `speed`, `into` the ground's
    /// slope as fast as this and its wheels off it by `angle`, in radians.
    Landed { vehicle: u32, air: u32, speed: f32, into: f32, angle: f32 },
    /// It came down too hard, too far off the slope or not on its wheels, and
    /// threw its rider.
    Thrown { vehicle: u32, into: f32, angle: f32 },
    /// Its rider is on it again.
    BackOn { vehicle: u32 },
    /// Its chassis struck body `other`: the course, or another vehicle.
    Struck { vehicle: u32, other: u32, speed: f32 },
    /// It lay still and is being put back on its wheels.
    Righted { vehicle: u32 },
    /// It left the land and was put back where it starts.
    Returned { vehicle: u32 },
    /// Its player changed it for one of this kind.
    Swapped { vehicle: u32, kind: Kind },
    /// Its player joined the match, or came back to it.
    Joined { vehicle: u32 },
    /// Its player left the match, and it is gone.
    Left { vehicle: u32 },
    /// Its player found one of `challenges::CANS`.
    Found { vehicle: u32, can: u32 },
    /// It cleared one of `challenges::LEAPS`, and rode on.
    Leapt { vehicle: u32, leap: u32, meters: f32 },
    /// It went through the gate of one of `challenges::RUNS`.
    Started { vehicle: u32, run: u32 },
    /// It came to the run's end after `steps`, the player's `best` or not.
    Finished { vehicle: u32, run: u32, steps: u32, best: bool },
    /// Its player did a trick, for this many points in their combo: `turns` times
    /// round, of a flip, a spin or a roll.
    Tricked { vehicle: u32, name: &'static str, turns: u32, points: u32 },
    /// It landed a combo of this many tricks, the player's `best` or not.
    Banked { vehicle: u32, points: u32, tricks: u32, best: bool },
    /// It crashed out of one.
    Lost { vehicle: u32, points: u32 },
    /// Everyone went to another map.
    Travelled { map: Map },
}

/// The whole state of the game.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct World {
    pub rng: Rng,
    pub tuning: Tuning,
    /// Where the players start, which says the land they are on.
    pub start: Start,
    pub physics: Physics3,
    /// Each seat's player, [`SEATS`] of them, and `None` where no one plays. The
    /// body of a seat's vehicle has the seat as its id.
    pub seats: Vec<Option<Seat>>,
    /// Each seat's input of the last step.
    pub prev_inputs: Vec<Input>,
    /// What each seat has found and done in the basin.
    pub challenges: Challenges,
    /// Each seat's picker of maps.
    pub travel: Travel,
}

/// How high the ground is at a place of a land, and `None` off it.
fn ground(map: Map, at: Vec2) -> Option<f32> {
    map.ground(at)
}

impl World {
    /// The first seat's vehicle. Panics if no one plays it: the rules read
    /// [`World::seat`], and this is for one who drives alone, a test say.
    pub fn ride(&self) -> &Ride {
        match self.seat(0) {
            Some(seat) => &seat.ride,
            None => panic!("no one plays the first seat"),
        }
    }

    /// The first seat's body.
    pub fn body(&self) -> &Body3 {
        self.body_of(0)
    }

    /// The body of a seat's vehicle. Panics if no one plays it.
    pub fn body_of(&self, seat: usize) -> &Body3 {
        match self.physics.body(seat as u32) {
            Some(body) => body,
            None => panic!("seat {seat} has no vehicle"),
        }
    }

    /// Whether a place is under the land, or off it and falling.
    fn is_off(&self, at: Vec3) -> bool {
        at.z < ground(self.start.map(), at.ground()).unwrap_or(0.0) - FALL
    }
}

impl Game for World {
    const NAME: &'static str = "atv";
    const TITLE: &'static str = "ATV";
    const ICON: Option<&'static [u8]> = Some(include_bytes!("../icon.png"));

    const CANVAS_SIZE: (u32, u32) = CANVAS_SIZE;

    /// The window draws the scene on the GPU, at its own size (the engine's A192).
    const GPU_SCENE: bool = true;

    /// A seat a player, and the seats no one takes away (the engine's A134).
    const PLAYERS: u32 = SEATS as u32;
    /// Each player's own driving answers at once (the engine's A128). The match
    /// is found in the hub, so the game names no server.
    const NETCODE: Netcode = Netcode::Rollback;
    /// A friend may come into a match that is on.
    const JOIN_RUNNING: Joining = Joining::Friends;

    /// Every file in `assets/`, listed beside the vehicles that use them.
    const ASSETS: &'static [AssetFile<'static>] = garage::ASSETS;

    /// The rider's lean, which the right stick is too, and the picker of maps, which
    /// the menu has as well.
    const ACTIONS: &'static [Action] = &[
        Action::new("lean_forward", "Lean forward").key(Bind::E).pad(Bind::PadRB),
        Action::new("lean_back", "Lean back").key(Bind::Q).pad(Bind::PadLB),
        Action::new("trick", "Trick").key(Bind::F).key(Bind::J).pad(Bind::PadWest),
        Action::new("big_trick", "Big trick").key(Bind::C).key(Bind::K).pad(Bind::PadNorth),
        Action::new("map", "Pick a map").key(Bind::M).pad(Bind::PadRightStick).menu(),
        // They take their keys from `b`, which is left the touch screen's.
        Action::new("slide", "Slide, spin").key(Bind::Shift).pad(Bind::PadEast),
        Action::new("get_up", "Get back up").key(Bind::X),
    ];
    const AIM: bool = true;

    type Tuning = Tuning;
    type Event = Event;
    type Frame = DrawList;

    fn new(seed: u64, tuning: Tuning) -> Self {
        let mut physics = tuning.start.map().physics(tuning.gravity);
        let seats = seat::all(&mut physics, &tuning);
        World {
            rng: Rng::new(seed),
            start: tuning.start,
            tuning,
            physics,
            seats,
            prev_inputs: vec![Input::NONE; SEATS],
            challenges: Challenges::new(),
            travel: Travel::new(),
        }
    }

    /// One player alone: the other seats hold nothing, so their vehicles stand
    /// parked, as the window gives them too.
    fn step(&mut self, input: &Input, events: &mut Vec<Event>) {
        let mut inputs = [Input::NONE; SEATS];
        inputs[0] = *input;
        self.step_players(&inputs, events);
    }

    /// Every seat alike, in seat order at each stage: who comes and goes, every
    /// player's buttons, every vehicle's driving, the physics, then what it did.
    fn step_players(&mut self, inputs: &[Input], events: &mut Vec<Event>) {
        let inputs: [Input; SEATS] =
            std::array::from_fn(|seat| inputs.get(seat).copied().unwrap_or(Input::AWAY));
        let inputs = self.pick_maps(&inputs, events);
        self.comings_and_goings(&inputs, events);
        for (seat, input) in inputs.iter().enumerate() {
            self.press(seat, input, events);
        }
        self.falls(&inputs.map(|input| asks_up(&input)), events);
        self.drive(&inputs, events);
        let before = std::array::from_fn(|seat| {
            self.physics.body(seat as u32).map_or(Vec3::ZERO, |body| body.vel)
        });
        let hits = self.physics.step();
        self.feel_jolts(&hits, &before);
        for hit in hits {
            if hit.speed >= STRIKE_SPEED && hit.a < SEATS as u32 && !crash::is_part(hit.b) {
                let (vehicle, other, speed) = (hit.a, hit.b, hit.speed);
                events.push(Event::Struck { vehicle, other, speed });
            }
        }
        self.mounts();
        self.put_back_and_follow(events);
        self.follow_tricks(events);
        self.follow_challenges(events);
    }

    fn draw(&self, d: &mut DrawList) {
        self.draw_seat(0, d);
    }

    /// The land from behind a seat's own vehicle, and its own HUD.
    fn draw_seat(&self, seat: u32, d: &mut DrawList) {
        let seat = seat as usize;
        let horizon = self.tuning.bg_color;
        d.clear(horizon);
        let camera = self.camera_of(seat);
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
            Map::Basin => basin::draw(d, camera.from, self.challenges.clock),
            Map::Bmx => bmx::draw(d),
        }
        for (other, player, body) in self.riding() {
            let stance = garage::Stance {
                pos: body.pos,
                turn: body.turn,
                wheels: &player.ride.poses(),
                lean: player.ride.lean,
                posing: player.tricks.posing,
                // One no one has touched stands empty, but never one's own.
                ridden: (player.ridden || other == seat) && player.rider == Rider::On,
            };
            garage::draw_vehicle(d, player.ride.vehicle(), other, &stance, other as u32);
            if let Some(limbs) = self.off_it(other) {
                garage::draw_rider(d, other, &limbs, "rider", other as u32);
            }
        }
        self.draw_challenges(seat, camera.from, d);
        d.end_scene();
        d.finish().graded(GRADE);

        self.draw_others(seat, &camera, d);
        self.draw_speed(seat, d);
        self.draw_challenges_hud(seat, &camera, d);
        self.draw_tricks(seat, d);
        self.draw_travel(seat, d);
        BAR.draw(&self.hints(seat), d);
    }

    const HEARING: f32 = motor::HEARING;

    /// From whom the seat's camera follows, by the way it looks.
    fn listener(&self, seat: u32) -> Option<Listener> {
        let camera = self.camera_of(seat as usize);
        Some(camera.listener(self.followed(seat as usize).unwrap_or(camera.at)))
    }

    /// Every vehicle's engine: the seat's own first, in the middle, and the others
    /// where they are. The engine tells two voices of one sound apart by their
    /// order, so one's own goes on whoever comes, goes or changes vehicle.
    fn voices(&self, seat: u32, voices: &mut Voices) {
        if let Some(own) = self.seat(seat as usize) {
            own.motor.sounds(own.ride.kind, None, voices);
        }
        for (_, player, body) in self.riding().filter(|(other, _, _)| *other != seat as usize) {
            player.motor.sounds(player.ride.kind, Some(body.pos), voices);
        }
    }

    fn set_tuning(&mut self, tuning: Tuning) {
        self.physics.set_gravity(vec3(0.0, 0.0, -tuning.gravity));
        self.tuning = tuning;
    }

    /// Every seat has a vehicle in the physics when it is played and only then.
    /// Every vehicle is on the land, finite, at a speed a vehicle can have,
    /// with its hubs within their travel.
    fn check_invariants(&self) -> Result<(), String> {
        for kind in Kind::ALL {
            let name = kind.vehicle().name;
            (self.tuning.handling(kind).check()).map_err(|error| format!("{name}: {error}"))?;
        }
        if self.seats.len() != SEATS || self.prev_inputs.len() != SEATS {
            return Err(format!("{} seats and {} inputs, not {SEATS}", self.seats.len(), self.prev_inputs.len()));
        }
        self.challenges.check(self.start.map())?;
        self.tuning.tricks.check()?;
        for (seat, player) in self.seats.iter().enumerate() {
            let tricks = player.as_ref().map_or(Ok(()), |player| player.tricks.check());
            tricks.map_err(|wrong| format!("seat {seat}: {wrong}"))?;
        }
        if self.travel.seats.len() != SEATS {
            return Err(format!("the pickers of {} seats, not {SEATS}", self.travel.seats.len()));
        }
        for seat in 0..SEATS {
            let (played, there) = (self.seat(seat).is_some(), self.physics.body(seat as u32).is_some());
            if played != there {
                return Err(format!("seat {seat} is played: {played}, and has a vehicle: {there}"));
            }
            // A thrown rider's parts are in the physics while they are down, and
            // no other's.
            let down = self.seat(seat).is_some_and(|player| matches!(player.rider, Rider::Down { .. }));
            let parts = (0..garage::LIMBS)
                .filter_map(|limb| self.physics.body(crash::part(seat, limb)))
                .collect::<Vec<_>>();
            if parts.len() != if down { garage::LIMBS } else { 0 } {
                return Err(format!("seat {seat} is down: {down}, with {} parts", parts.len()));
            }
            let wild = |part: &&&Body3| !part.pos.is_finite() || part.vel.length() > 1500.0;
            if let Some(wild) = parts.iter().find(wild) {
                return Err(format!("a part of seat {seat}'s rider goes {:?}", wild.vel));
            }
        }
        for (_, player, body) in self.riding() {
            let ride = &player.ride;
            let vehicle = ride.vehicle();
            let name = vehicle.name;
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
        let Some((_, player, body)) = self.riding().next() else {
            return;
        };
        let pos = body.pos;
        goals.reach("long_jump", player.ride.air > 60);
        match self.start.map() {
            Map::Course => {
                goals.reach("on_the_slope", pos.y > course::SLOPE_Y.0 && pos.z > 40.0);
            }
            Map::Basin => {
                goals.reach("off_the_hill", pos.ground().distance(basin::MIDDLE) > 700.0);
                goals.reach("in_the_canyon", pos.z < -50.0);
                goals.reach("a_can", self.challenges.seats.iter().any(|seat| seat.cans != 0));
                goals.reach("on_a_run", self.challenges.seats.iter().any(|seat| seat.under.is_some()));
            }
            Map::Bmx => {
                goals.reach("on_the_bmx_track", true);
                goals.reach("off_the_start_hill", pos.x > 600.0 && pos.z < 40.0);
            }
        }
        goals.reach("thrown", self.riding().any(|(_, player, _)| player.rider != Rider::On));
        goals.reach("a_trick", player.tricks.posing.now.is_some());
        goals.reach("a_combo", player.tricks.combo.as_ref().is_some_and(|combo| combo.times() > 1));
        goals.reach("banked", player.tricks.best > 0);
        goals.reach("righted", self.riding().any(|(_, player, _)| player.ride.righting > 0));
    }

    /// A stretch of driving, mostly on the gas, now and then another vehicle.
    fn next_move(&self, rng: &mut Rng) -> Option<Move> {
        let held = [
            "up", "up", "up+left", "up+right", "a+down", "up+right+b", "up+left+b", "down",
            "down+left", "right", "a+lean_back", "a+lean_forward", "lean_forward", "trick",
            "a+trick+left", "big_trick", "a+down+trick", "up+big_trick", "b+right", "lean_back+trick",
        ];
        let swap = if rng.chance(0.08) { "start wait " } else { "" };
        let frames = rng.range_i32(15, 200);
        let script = format!("{swap}{}:{frames}", held[rng.index(held.len())]);
        let script = Script::parse_for::<World>(&script)
            .unwrap_or_else(|error| panic!("a stretch of driving is a script: {error:?}"));
        Some(Move::new(script))
    }
}

impl World {
    fn hints(&self, seat: usize) -> Vec<Hint> {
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
        } else if player.ride.air > 15 {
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
        } else {
            hints.push(Hint::key(buttons::A, "gas"));
            hints.push(Hint::key("v", "brake"));
            hints.push(Hint::key("<>", "steer"));
            hints.push(Hint::key("{slide}", "slide"));
            hints.push(Hint::key("{lean_back}", "lean back"));
            hints.push(Hint::key("{lean_forward}", "forward"));
        }
        if self.next_kind(seat).is_some() {
            // Before what the bar leaves out when it is full.
            hints.insert(hints.len().min(3), Hint::key("{map}", "map"));
            hints.push(Hint::key(buttons::START, "next vehicle"));
        }
        BAR.fit(hints)
    }
}

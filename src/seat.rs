//! The seats: a player each, with a vehicle and a view of their own.
//!
//! A match is up to [`SEATS`] players in a rollback match (the engine's A128).
//! Every client steps all the seats alike, in seat order, and only `draw_seat`
//! knows whose window it is. A seat no one plays is given `Input::AWAY`, and
//! has no vehicle on the land. One that is played and has not touched a button
//! yet stands parked with no rider: alone, those are the five others, which can
//! be driven into.

use engine::prelude::*;
use physics::prelude::*;
use serde::{Deserialize, Serialize};

use crate::crash::{self, Rider};
use crate::keys::Keys;
use crate::motor::{self, Motor};
use crate::ride::{self, Controls, Kind, Ride};
use crate::tricks::{BIG_TRICK, TRICK, Tricks};
use crate::{
    CANVAS_SIZE, Event, GET_UP, HUD_INK, LEAN_BACK, LEAN_FORWARD, SLIDE, Tuning, World, asks_up,
    basin, garage, slides,
};
use crate::travel::Map;

/// The most players of a match: a paint each, `garage::PAINTS`.
pub const SEATS: usize = garage::PAINTS.len();

/// A place to stand this near another vehicle is taken, in units.
const TAKEN: f32 = 35.0;
/// Faster than this, in units a second, a vehicle is not changed for another.
const CHANGE_SPEED: f32 = 30.0;
/// How far above the ground the new one is put, which falls onto its springs.
const CHANGE_DROP: f32 = 1.0;

/// How quickly the camera swings to a side for a trick and back, a second.
const SWINGS: f32 = 3.5;

/// How long the camera takes to swing out to the side of a loop, and back.
const LOOP_SECONDS: f32 = 0.7;
/// How much farther off it is there, to see the loop round the vehicle, and yet
/// within the loop's legs on the way out: one close by would hide everything.
const LOOP_BACK: f32 = 1.2;
/// A vehicle in the loop on a floor less upright than this is on its way round.
const LOOP_FLOOR: f32 = 0.96;

/// Up to this many steps after its wheels left the ground, the gas or the brake
/// pressed is still that, and not a lean: a hop over a bump is no jump.
const HOP: u32 = 5;

/// Each seat's color in the HUD: its paint, light enough to read on the land.
const INKS: [Color; SEATS] = [
    Color::hex(0xff_7a_66),
    Color::hex(0x7c_b4_ff),
    Color::hex(0xff_e0_5c),
    Color::hex(0x7e_e0_78),
    Color::hex(0xd0_9c_ff),
    Color::hex(0x6c_ec_ec),
];
/// What a name is written on.
const PLATE: Color = Color::rgba(30, 20, 30, 170);

/// A player in the match.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Seat {
    /// Their vehicle, whose body's id is the seat.
    pub ride: Ride,
    /// Whether they have touched a button, and so sit on it.
    pub ridden: bool,
    /// Whether they are on it, or a crash has thrown them off.
    pub rider: Rider,
    /// Whether the gas and the brake have been held since the wheels were on the
    /// ground. One pressed in the air is the rider's lean.
    pub held: (bool, bool),
    /// The same for the slide, which pressed in the air asks for a spin.
    pub held_slide: bool,
    /// What they do in the air, and the combo it makes.
    pub tricks: Tricks,
    /// How hard the chassis was stopped in the last step as it came down, in
    /// units a second: 0 but for a crash.
    pub jolt: f32,
    /// The way their camera looks, seen from above, which turns after the vehicle.
    pub view: f32,
    /// How far round to a side it is, to show a trick.
    pub swing: f32,
    /// The height their camera follows, which smooths the bumps out.
    pub view_z: f32,
    /// How far out to the side of the loop it is, from 0 to 1: a camera cannot
    /// roll, so none can follow a vehicle over the top from behind.
    pub looping: f32,
    /// Their vehicle's engine, for the ear alone.
    pub motor: Motor,
    /// Which keys their bar shows, for the eye alone.
    pub keys: Keys,
}

impl Seat {
    fn new(kind: Kind, physics: &mut Physics3, seat: usize, at: (Vec3, Turn3), tuning: &Tuning) -> Seat {
        let (ground, turn) = at;
        let ride = Ride::new(kind, physics, seat as u32, ground, turn, tuning.handling(kind));
        Seat {
            ride,
            ridden: false,
            rider: Rider::On,
            held: (false, false),
            held_slide: false,
            tricks: Tricks::default(),
            jolt: 0.0,
            view: turn.heading(),
            swing: 0.0,
            view_z: ground.z + kind.vehicle().stands(),
            looping: 0.0,
            motor: Motor::default(),
            keys: Keys::first(&tuning.keys),
        }
    }

    /// Turns the camera after the vehicle, for one step. It looks the same way
    /// while its rider is off, `at` the place it follows, and all the way round a
    /// loop, `at_loop` being whether it is at one.
    fn follow(&mut self, body: &Body3, at: Vec3, at_loop: bool, (camera_turn, camera_trick): (f32, f32)) {
        let up = body.turn.apply(vec3(0.0, 0.0, 1.0)).z;
        let loops = at_loop && self.rider == Rider::On && (self.ride.floor.z < LOOP_FLOOR || up < 0.5);
        let step = DT / LOOP_SECONDS;
        self.looping = (self.looping + if loops { step } else { -step }).clamp(0.0, 1.0);
        let swung = if self.tricks.posing.now.is_some() { camera_trick } else { 0.0 };
        self.swing += (swung - self.swing) * (SWINGS * DT);
        let going = body.vel.ground();
        let ahead = body.turn.apply(vec3(1.0, 0.0, 0.0)).ground();
        // Between the way it faces and the way it goes, so a slide shows. One
        // on its end or going backward leaves the view as it is.
        // In a jump it is the way it goes alone, whichever way a flip has its nose.
        let jumps = self.ride.air > ride::LANDING_AIR;
        if !loops && ahead.length() > 0.3 && self.rider == Rider::On && !(jumps && going.length() < 40.0) {
            let mut way = ahead.normalized();
            if jumps {
                way = going.normalized();
            } else if going.dot(way) > 40.0 {
                way = (way + going.normalized()).normalized();
            }
            // Slowly at first for one flung out of a loop, as it is far out there.
            let share = camera_turn * DT * (1.0 - self.looping);
            self.view = ride::wrapped(self.view + ride::wrapped(way.angle() - self.view) * share);
        }
        // In a loop there are no bumps, and it goes up and down fast.
        self.view_z += (at.z - self.view_z) * ((8.0 + 22.0 * self.looping) * DT);
    }
}

/// Every seat at the start, in its place: the first in the vehicle the tuning
/// names, and the kinds after it for the others.
pub(crate) fn all(physics: &mut Physics3, tuning: &Tuning) -> Vec<Option<Seat>> {
    (0..SEATS)
        .map(|seat| Some(Seat::new(first_kind(seat, tuning), physics, seat, tuning.start.slot(seat), tuning)))
        .collect()
}

fn after(kind: Kind, by: usize) -> Kind {
    let at = Kind::ALL.iter().position(|each| *each == kind).unwrap_or(0);
    Kind::ALL[(at + by) % Kind::ALL.len()]
}

fn first_kind(seat: usize, tuning: &Tuning) -> Kind {
    after(tuning.vehicle, seat)
}

/// Whether any button that drives is held.
pub(crate) fn touched(input: &Input) -> bool {
    input.up || input.down || input.left || input.right || input.a || input.b || input.start
        || [LEAN_FORWARD, LEAN_BACK, TRICK, BIG_TRICK, SLIDE, GET_UP].into_iter().any(|act| input.held(act))
}

/// A vehicle's box seen from above: its middle, the way it faces and its half
/// length and width.
struct Footprint {
    at: Vec2,
    ahead: Vec2,
    half: Vec2,
}

impl Footprint {
    fn of(kind: Kind, body: &Body3) -> Footprint {
        let size = kind.vehicle().chassis;
        Footprint {
            at: body.pos.ground(),
            ahead: Vec2::from_angle(body.turn.heading()),
            half: vec2(size.x, size.y) * 0.5,
        }
    }

    /// Half of its width along a line that faces `way`.
    fn reach(&self, way: Vec2) -> f32 {
        let side = vec2(-self.ahead.y, self.ahead.x);
        self.ahead.dot(way).abs() * self.half.x + side.dot(way).abs() * self.half.y
    }

    /// Whether two of them overlap: no line along a side of either parts them.
    fn meets(&self, other: &Footprint) -> bool {
        let sides = |one: &Footprint| [one.ahead, vec2(-one.ahead.y, one.ahead.x)];
        (sides(self).into_iter().chain(sides(other)))
            .all(|way| (other.at - self.at).dot(way).abs() < self.reach(way) + other.reach(way))
    }
}

impl World {
    /// A seat's player, and `None` where no one plays.
    pub fn seat(&self, seat: usize) -> Option<&Seat> {
        self.seats.get(seat)?.as_ref()
    }

    /// The bodies of the seats that are played, each with its seat.
    pub fn riding(&self) -> impl Iterator<Item = (usize, &Seat, &Body3)> {
        (self.seats.iter().enumerate())
            .filter_map(|(seat, played)| Some((seat, played.as_ref()?, self.physics.body(seat as u32)?)))
    }

    /// Where a seat is put on the land: its own place if nobody stands there,
    /// else the place furthest from everyone.
    fn clear_slot(&self, seat: usize) -> (Vec3, Turn3) {
        let nearest = |slot: usize| {
            let at = self.start.slot(slot).0;
            (self.riding())
                .filter(|(other, _, _)| *other != seat)
                .map(|(_, _, body)| (body.pos - at).length())
                .fold(f32::INFINITY, f32::min)
        };
        let mut best = (seat, nearest(seat));
        if best.1 < TAKEN {
            for slot in 0..SEATS {
                let room = nearest(slot);
                if room > best.1 {
                    best = (slot, room);
                }
            }
        }
        self.start.slot(best.0)
    }

    /// Puts everyone on the land the world has now, each in the vehicle they had.
    pub(crate) fn set_down(&mut self) {
        let mut riders = 0;
        for seat in 0..SEATS {
            let Some(player) = &self.seats[seat] else {
                continue;
            };
            let (kind, ridden) = (player.ride.kind, player.ridden);
            // Their best combo is theirs on every land.
            let best = player.tricks.best;
            let at = self.start.slot_among(seat, ridden.then_some(riders));
            riders += usize::from(ridden);
            let mut new = Seat::new(kind, &mut self.physics, seat, at, &self.tuning);
            (new.ridden, new.tricks.best) = (ridden, best);
            self.seats[seat] = Some(new);
        }
    }

    /// Takes the vehicle of a player who left off the land, and puts one there
    /// for a player who joined or came back.
    pub(crate) fn comings_and_goings(&mut self, inputs: &[Input; SEATS], events: &mut Vec<Event>) {
        for (seat, input) in inputs.iter().enumerate() {
            let vehicle = seat as u32;
            if input.away && self.seats[seat].is_some() {
                self.physics.remove(vehicle);
                crash::clear(&mut self.physics, seat);
                self.seats[seat] = None;
                events.push(Event::Left { vehicle });
            } else if !input.away && self.seats[seat].is_none() {
                let at = self.clear_slot(seat);
                let kind = first_kind(seat, &self.tuning);
                let player = Seat::new(kind, &mut self.physics, seat, at, &self.tuning);
                self.seats[seat] = Some(player);
                // What they hold as they come is not pressed anew.
                self.prev_inputs[seat] = *input;
                events.push(Event::Joined { vehicle });
            }
        }
    }

    /// The vehicle a seat may change to now: it stands on its wheels, nearly
    /// still, with room for the next one among the others.
    pub fn next_kind(&self, seat: usize) -> Option<Kind> {
        let (player, body) = (self.seat(seat)?, self.physics.body(seat as u32)?);
        let ride = &player.ride;
        let up = body.turn.apply(vec3(0.0, 0.0, 1.0)).z;
        let stands = ride.air == 0 && ride.righting == 0 && up > 0.7 && player.rider == Rider::On;
        if !stands || body.vel.length() > CHANGE_SPEED {
            return None;
        }
        let kind = after(ride.kind, 1);
        let wanted = Footprint::of(kind, body);
        let room = (self.riding())
            .filter(|(other, _, _)| *other != seat)
            .all(|(_, other, body)| !wanted.meets(&Footprint::of(other.ride.kind, body)));
        room.then_some(kind)
    }

    /// Reads a seat's buttons but for the driving: the first makes its player
    /// sit on the vehicle, and `start` changes it for the next where it stands.
    pub(crate) fn press(&mut self, seat: usize, input: &Input, events: &mut Vec<Event>) {
        let pressed = input.newly_pressed(&self.prev_inputs[seat]);
        self.prev_inputs[seat] = *input;
        let Some(player) = &mut self.seats[seat] else {
            return;
        };
        player.ridden |= touched(input);
        if !pressed.start {
            return;
        }
        let (Some(kind), Some(body)) = (self.next_kind(seat), self.physics.body(seat as u32).copied())
        else {
            return;
        };
        let Some(player) = &mut self.seats[seat] else {
            return;
        };
        let stood = player.ride.vehicle().stands() - CHANGE_DROP;
        let ground = body.pos - body.turn.apply(vec3(0.0, 0.0, stood));
        let vehicle = seat as u32;
        self.physics.remove(vehicle);
        let handling = self.tuning.handling(kind);
        player.ride = Ride::new(kind, &mut self.physics, vehicle, ground, body.turn, handling);
        player.motor = Motor::default();
        player.keys = Keys::first(&self.tuning.keys);
        events.push(Event::Swapped { vehicle, kind });
    }

    /// Every vehicle's driving for a step, before the physics steps.
    pub(crate) fn drive(&mut self, inputs: &[Input; SEATS], events: &mut Vec<Event>) {
        for (index, input) in inputs.iter().enumerate() {
            let Some(player) = &mut self.seats[index] else {
                continue;
            };
            let vehicle = index as u32;
            let controls = player.controls(input);
            let ride = &mut player.ride;
            let was = ride.righting;
            let handling = self.tuning.handling(ride.kind);
            if let Some(landing) = ride.step(&mut self.physics, &controls, handling) {
                let (air, speed, into, angle) =
                    (landing.air, landing.speed, landing.into, landing.angle);
                events.push(Event::Landed { vehicle, air, speed, into, angle });
                let map = self.start.map();
                if crash::land(index, player, &mut self.physics, &self.tuning, map, &landing) {
                    events.push(Event::Thrown { vehicle, into, angle });
                }
            }
            if player.ride.righting > was {
                events.push(Event::Righted { vehicle });
            }
            if let Some(body) = self.physics.body(vehicle) {
                let along = body.vel.dot(body.turn.apply(vec3(1.0, 0.0, 0.0)));
                // A hop over a bump is not a jump.
                let grounded = player.ride.air <= HOP;
                // Backward it is driven too, but the brake is no gas, nor is
                // leaning back in the air.
                let backs = controls.throttle < 0.0 && along < 0.0 && grounded;
                player.motor.step(&motor::Drive {
                    running: player.ridden,
                    gas: controls.throttle > 0.0 || backs,
                    speed: along / if along < 0.0 { handling.reverse_speed } else { handling.top_speed },
                    grounded,
                    locked: controls.slide,
                });
            }
        }
    }

    /// Puts back whoever left the land, and turns every camera.
    pub(crate) fn put_back_and_follow(&mut self, events: &mut Vec<Event>) {
        let map = self.start.map();
        for seat in 0..SEATS {
            if self.seats[seat].is_none() {
                continue;
            }
            let vehicle = seat as u32;
            if self.physics.body(vehicle).is_none_or(|body| self.is_off(body.pos)) {
                let (ground, turn) = self.clear_slot(seat);
                if let Some(player) = &mut self.seats[seat] {
                    player.ride.place(&mut self.physics, ground, turn);
                    player.rider = Rider::On;
                }
                crash::clear(&mut self.physics, seat);
                events.push(Event::Returned { vehicle });
            }
            let at = self.followed(seat);
            if let (Some(player), Some(body)) = (&mut self.seats[seat], self.physics.body(vehicle)) {
                let turns = (self.tuning.camera_turn, self.tuning.camera_trick);
                let at_loop = map == Map::Basin && basin::at_loop(body.pos);
                player.follow(body, at.unwrap_or(body.pos), at_loop, turns);
            }
        }
    }

    /// A seat's camera: behind its vehicle, or its rider while they are off it, and above, and nearer where
    /// something stands between them. A seat no one plays sees its place.
    pub fn camera_of(&self, seat: usize) -> Camera3 {
        let body = self.physics.body(seat as u32);
        // Out to the side the vehicle came in from, where nothing hides it.
        let out = self.seat(seat).map_or(0.0, |player| {
            player.looping * player.looping * (3.0 - 2.0 * player.looping)
        });
        let (at, view, length) = match (self.seat(seat), self.followed(seat)) {
            (Some(player), Some(at)) => (
                at.ground().at_height(player.view_z + 6.0),
                player.view + player.swing + out * std::f32::consts::FRAC_PI_2,
                player.ride.vehicle().chassis.x,
            ),
            _ => {
                let (ground, turn) = self.start.slot(seat.min(SEATS - 1));
                (ground + vec3(0.0, 0.0, 10.0), turn.heading(), garage::QUAD.chassis.x)
            }
        };
        let back = Vec2::from_angle(view) * -((self.tuning.camera_back + length) * (1.0 + (LOOP_BACK - 1.0) * out));
        // Level with it in a loop: from above, the loop's own edge hides it.
        let wanted = back.at_height((self.tuning.camera_up + length * 0.3) * (1.0 - out));
        let share = match crash::ray_past_riders(&self.physics, at, at + wanted, body.map(|body| body.id)) {
            Some(hit) => (hit.distance / wanted.length() * 0.9).max(0.2),
            None => 1.0,
        };
        // The loop's poles go by in front of it there, and do not push it in.
        let share = share + (1.0 - share) * (out * 20.0).min(1.0);
        let ahead = Vec2::from_angle(view) * 20.0;
        Camera3::look(at + wanted * share, at + ahead.at_height(4.0)).angle(self.tuning.camera_angle)
    }

    /// Says where the other players are: over each one's vehicle, and at the
    /// side of the picture to turn to for one that is out of it. The nearest
    /// keeps its place, and a name that would cover it goes above. A vehicle no
    /// one has sat on has no name.
    pub(crate) fn draw_others(&self, seat: usize, camera: &Camera3, d: &mut DrawList) {
        const GLYPH: f32 = 8.0;
        const EDGE: f32 = 6.0;
        const ROW: f32 = 12.0;
        let (wide, high) = (CANVAS_SIZE.0 as f32, CANVAS_SIZE.1 as f32);
        let from = (self.physics.body(seat as u32)).map_or(camera.from, |body| body.pos);
        let ahead = (camera.at - camera.from).ground();
        let mut others: Vec<(f32, usize, Vec3)> = (self.riding())
            .filter(|(other, player, _)| *other != seat && player.ridden)
            .map(|(other, _, body)| ((body.pos - from).length() / garage::METER, other, body.pos))
            .collect();
        others.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut plates: Vec<Rect> = Vec::new();
        for (far, other, pos) in others {
            let said = format!("P{} {far:.0}m", other + 1);
            let width = said.len() as f32 * GLYPH;
            let shown = (camera.project(pos + vec3(0.0, 0.0, 16.0), CANVAS_SIZE))
                .filter(|on| on.x > 0.0 && on.x < wide && on.y > 0.0 && on.y < high);
            let at = match shown {
                Some(on) => vec2((on.x - width / 2.0).clamp(EDGE, wide - width - EDGE), on.y - 10.0),
                None => {
                    let to = (pos - camera.from).ground();
                    let right = ahead.x * to.y - ahead.y * to.x > 0.0;
                    vec2(if right { wide - width - EDGE } else { EDGE }, high * 0.5)
                }
            };
            // At most a row a player above it, so there is always room.
            let lowest = high - 40.0;
            let top = 20.0 + ROW * SEATS as f32;
            let at = vec2(at.x.floor(), at.y.clamp(top, lowest).floor());
            let mut plate = Rect::new(at.x - 2.0, at.y - 2.0, width + 3.0, ROW - 1.0);
            while plates.iter().any(|other| other.overlaps(plate)) {
                plate.y -= 1.0;
            }
            plates.push(plate);
            d.rect(plate, PLATE).tag("name", other as u32);
            d.text(vec2(plate.x + 2.0, plate.y + 2.0), &said, INKS[other]).tag("name", other as u32);
        }
    }

    /// A seat's own vehicle and speed.
    pub(crate) fn draw_speed(&self, seat: usize, d: &mut DrawList) {
        let (Some(player), Some(body)) = (self.seat(seat), self.physics.body(seat as u32)) else {
            return;
        };
        let speed = ride::km_per_hour(body.vel.length());
        let said = format!("{}  {speed:.0} km/h", player.ride.vehicle().name.to_uppercase());
        d.text(vec2(8.0, 8.0), &said, HUD_INK).tag("hud", 0);
    }
}

impl Seat {
    /// What a player's buttons ask of their vehicle in this step. Up and down
    /// are the gas and the brake with wheels on the ground. Pressed in the air
    /// they are the rider's lean, as the two buttons and the stick for it are
    /// anywhere; still held from the ground they only tip the nose a little, so
    /// one who keeps the gas on over a jump is not put on their head.
    fn controls(&mut self, input: &Input) -> Controls {
        if self.rider != Rider::On {
            // The rear wheels lock, so it does not roll far from them.
            let loose = matches!(self.rider, Rider::Down { .. });
            return Controls { slide: true, loose, ..Controls::default() };
        }
        if self.ride.air <= HOP {
            self.held = (input.up, input.down);
            self.held_slide = slides(input);
        } else {
            self.held = (self.held.0 && input.up, self.held.1 && input.down);
            self.held_slide &= slides(input);
        }
        let toward = |forward: bool, back: bool| f32::from(forward) - f32::from(back);
        let pressed = (input.up && !self.held.0, input.down && !self.held.1);
        // Up and down pick a trick while its button is held, and lean no one.
        let picks = self.tricks.ask(input, self.ride.kind, pressed);
        let pressed = toward(pressed.0 && !picks.0, pressed.1 && !picks.1);
        let spins = slides(input) && !self.held_slide;
        let tricks = input.held(TRICK) || input.held(BIG_TRICK);
        let asked = toward(input.held(LEAN_FORWARD), input.held(LEAN_BACK));
        let stick = f32::from(input.aim.1) / -127.0;
        let gas = input.up || input.a;
        Controls {
            throttle: f32::from(gas) - f32::from(input.down),
            steer: input.axis_x(),
            pitch: toward(self.held.0, self.held.1),
            lean: (pressed + asked + stick).clamp(-1.0, 1.0),
            spin: if spins { input.axis_x() } else { 0.0 },
            // Only those with a `roll_turn` do.
            roll: if tricks { input.axis_x() } else { 0.0 },
            slide: slides(input),
            right: asks_up(input),
            loose: false,
        }
    }
}

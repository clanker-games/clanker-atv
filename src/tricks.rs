//! Tricks in the air, and the combos they make.
//!
//! A rider on the quad or the bike has eight tricks: a small one on `trick` and a
//! big one on `big_trick`, each another with left or right, up or down. One goes
//! all the way out, stays there while its button is held, and comes back; the
//! next may begin from it. Leaning round is a flip, `b` with left or right spins
//! any vehicle flat round, and the buggy and the truck, whose drivers are
//! strapped in, roll over their side.
//!
//! What is done goes into a combo: the points of all of it, times how many
//! different tricks are in it. It stays open for a while after a clean landing,
//! and through a slide, so the next jump may go on with it, and then it is
//! banked. A crash loses it, and so does a landing on the back; a rider still out
//! in a trick as they come down is thrown (`crash::land`). None of it gives
//! anything in tag.
//!
//! All of it is by seat, in [`Tricks`] of `Seat`, so every player of a match sees
//! the same trick. `garage` draws it from [`Tricks::posing`].

use std::f32::consts::{PI, TAU};

use engine::prelude::*;
use physics::prelude::*;
use serde::{Deserialize, Serialize};

use crate::crash::{self, Rider};
use crate::garage::{Figure, Posing, Trick};
use crate::ride::{Kind, LANDING_AIR, Ride};
use crate::{CANVAS_SIZE, Event, HUD_INK, SEATS, World};

/// The small tricks' button and the big ones'.
pub const TRICK: Act = Act::of(World::ACTIONS, "trick");
pub const BIG_TRICK: Act = Act::of(World::ACTIONS, "big_trick");

/// Steps a trick asked for too soon waits for the vehicle to be in the air.
const WAITS: u32 = 24;
/// How much short of all the way round a flip or a roll counts, and a half turn
/// of a spin, in radians.
const SHORT: (f32, f32) = (0.7, 0.55);
/// Turned back by this much, in radians, a turn begins again.
const TURNED_BACK: f32 = 1.0;
/// Past this tilt, in radians, a vehicle does not stand, and one that touches the
/// ground so has crashed.
const FALLEN: f32 = 1.05;
/// Sideways this fast on its wheels, in units a second, a vehicle slides.
const SLIDES: f32 = 35.0;
/// How many of a combo's tricks are named in a line.
const NAMED: usize = 4;
/// How long what became of a combo stands, in steps.
const STANDS: u32 = 150;

const GOLD: Color = Color::hex(0xff_d2_4a);
const PALE: Color = Color::hex(0xff_f0_b0);
const RED: Color = Color::hex(0xff_8a_70);
const PLATE: Color = Color::rgba(30, 20, 30, 170);

/// What tricks take and what they are worth: `[tricks]` in `tuning.toml`, which
/// says what each number is.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Worth {
    pub small_in: f32,
    pub small_out: f32,
    pub big_in: f32,
    pub big_out: f32,
    pub late: f32,
    pub hold: f32,
    pub repeat: f32,
    pub link: f32,
    pub slide: f32,
    pub no_hander: f32,
    pub can_can: f32,
    pub superman: f32,
    pub lazy_boy: f32,
    pub heel_clicker: f32,
    pub nac_nac: f32,
    pub cliffhanger: f32,
    pub handstand: f32,
    pub hands_up: f32,
    pub flip: f32,
    pub spin: f32,
    pub roll: f32,
}

impl Worth {
    /// Ok, or the first number no trick can be done with.
    pub fn check(&self) -> Result<(), String> {
        let times = [
            ("small_in", self.small_in),
            ("small_out", self.small_out),
            ("big_in", self.big_in),
            ("big_out", self.big_out),
        ];
        if let Some((name, time)) = times.iter().find(|(_, time)| time.is_nan() || *time <= 0.0) {
            return Err(format!("tricks.{name} is {time}; it must be above 0"));
        }
        let shares = [("late", self.late), ("repeat", self.repeat)];
        if let Some((name, share)) = shares.iter().find(|(_, share)| !(0.0..=1.0).contains(share)) {
            return Err(format!("tricks.{name} is {share}; it is from 0 to 1"));
        }
        let rest = [("hold", self.hold), ("link", self.link), ("slide", self.slide)];
        let points = Move::ALL.map(|what| (what.name(), self.of(what)));
        let wrong = |points: &&(&str, f32)| !(0.0..=1.0e5).contains(&points.1);
        if let Some((name, points)) = rest.iter().chain(&points).find(wrong) {
            return Err(format!("tricks: {name} is {points}; it is from 0 to 100000"));
        }
        Ok(())
    }

    fn of(&self, what: Move) -> f32 {
        match what {
            Move::Rider(Trick::NoHander) => self.no_hander,
            Move::Rider(Trick::CanCan) => self.can_can,
            Move::Rider(Trick::Superman) => self.superman,
            Move::Rider(Trick::LazyBoy) => self.lazy_boy,
            Move::Rider(Trick::HeelClicker) => self.heel_clicker,
            Move::Rider(Trick::NacNac) => self.nac_nac,
            Move::Rider(Trick::Cliffhanger) => self.cliffhanger,
            Move::Rider(Trick::Handstand) => self.handstand,
            Move::Rider(Trick::HandsUp) => self.hands_up,
            Move::Backflip | Move::Frontflip => self.flip,
            Move::Spin => self.spin,
            Move::Roll => self.roll,
        }
    }

    /// The seconds a trick takes out, and back.
    fn takes(&self, trick: Trick) -> (f32, f32) {
        if trick.is_big() { (self.big_in, self.big_out) } else { (self.small_in, self.small_out) }
    }
}

/// One of the things that go into a combo.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Move {
    Rider(Trick),
    Backflip,
    Frontflip,
    Spin,
    Roll,
}

/// How many there are.
pub const MOVES: usize = Trick::ALL.len() + 4;

impl Move {
    pub const ALL: [Move; MOVES] = [
        Move::Rider(Trick::NoHander),
        Move::Rider(Trick::CanCan),
        Move::Rider(Trick::Superman),
        Move::Rider(Trick::LazyBoy),
        Move::Rider(Trick::HeelClicker),
        Move::Rider(Trick::NacNac),
        Move::Rider(Trick::Cliffhanger),
        Move::Rider(Trick::Handstand),
        Move::Rider(Trick::HandsUp),
        Move::Backflip,
        Move::Frontflip,
        Move::Spin,
        Move::Roll,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Move::Rider(trick) => trick.name(),
            Move::Backflip => "BACKFLIP",
            Move::Frontflip => "FRONTFLIP",
            Move::Spin => "SPIN",
            Move::Roll => "BARREL ROLL",
        }
    }

    fn index(self) -> usize {
        match self {
            Move::Rider(trick) => trick as usize,
            Move::Backflip => MOVES - 4,
            Move::Frontflip => MOVES - 3,
            Move::Spin => MOVES - 2,
            Move::Roll => MOVES - 1,
        }
    }
}

/// A trick of a combo: how many times round, for one that turns.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Done {
    pub what: Move,
    pub turns: u32,
    /// What it is worth of its points, less each time it is in the combo.
    pub share: f32,
}

impl Done {
    /// As a combo's line has it: `DOUBLE BACKFLIP`, `360 SPIN`.
    pub fn said(&self) -> String {
        let name = self.what.name();
        match (self.what, self.turns) {
            (Move::Spin, turns) => format!("{} {name}", turns * 180),
            (_, 0 | 1) => name.to_string(),
            (_, 2) => format!("DOUBLE {name}"),
            (_, 3) => format!("TRIPLE {name}"),
            (_, turns) => format!("{turns}X {name}"),
        }
    }
}

/// Tricks one after another, not banked yet.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Combo {
    /// Of all its tricks, before they are multiplied.
    pub points: f32,
    /// How often each of [`Move::ALL`] is in it.
    pub done: [u8; MOVES],
    /// The last of them, [`NAMED`] at most.
    pub last: Vec<Done>,
    /// How many tricks it has.
    pub tricks: u32,
    /// Steps on the ground since the last landing with a trick in it.
    pub down: u32,
}

impl Combo {
    /// What its points are multiplied by: how many different tricks it has.
    pub fn times(&self) -> u32 {
        self.done.iter().filter(|times| **times > 0).count() as u32
    }

    /// What it is worth now, to a ten.
    pub fn worth(&self) -> u32 {
        ((self.points * self.times() as f32 / 10.0).round() as u32).saturating_mul(10)
    }

    /// Puts a trick in it.
    fn add(&mut self, what: Move, points: f32, repeat: f32) {
        let times = &mut self.done[what.index()];
        let share = repeat.powi(i32::from(*times));
        *times = times.saturating_add(1);
        self.points += points * share;
        self.tricks = self.tricks.saturating_add(1);
        if self.last.len() == NAMED {
            self.last.remove(0);
        }
        self.last.push(Done { what, turns: 1, share });
    }
}

/// How far a vehicle has turned about one of its lines since it left the ground.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Turned {
    pub angle: f32,
    /// The furthest it was, the same way.
    pub most: f32,
    /// How many turns of it have counted.
    pub counted: u32,
}

impl Turned {
    /// Turns it on by `by` radians, and says how many turns of `whole` it has now
    /// if that is one more than before.
    fn turn(&mut self, by: f32, whole: f32, short: f32) -> Option<u32> {
        self.angle += by;
        let back = self.most - self.angle;
        if self.angle.abs() > self.most.abs() || self.angle * self.most < 0.0 {
            self.most = self.angle;
        } else if back.abs() > TURNED_BACK {
            *self = Turned { angle: -back, most: -back, counted: 0 };
        }
        let turns = ((self.angle.abs() + short) / whole).floor() as u32;
        (turns > self.counted).then(|| {
            self.counted += 1;
            self.counted
        })
    }
}

/// Which way a trick goes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Way {
    /// Out, all the way, whatever is held.
    #[default]
    Out,
    /// There for as long as its button is held.
    Held,
    Back,
}

/// What became of the last combo.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Said {
    Banked { points: u32, tricks: u32, times: u32, best: bool },
    Lost { points: u32 },
}

/// A trick asked for, and how many steps ago.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Asked {
    pub trick: Trick,
    pub right: bool,
    pub age: u32,
}

/// One player's.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Tricks {
    /// What the rider does now, which is what is drawn.
    pub posing: Posing,
    way: Way,
    /// Whether each of the two buttons is held.
    held: [bool; 2],
    /// Up and down, held since they were pressed with one of the two.
    picks: (bool, bool),
    asked: Option<Asked>,
    /// Over its nose or its tail, flat round, and over its side.
    pub turned: [Turned; 3],
    /// It has touched the ground lying since it was last on its wheels, and
    /// nothing counts until it is again.
    spoiled: bool,
    pub combo: Option<Combo>,
    /// What became of the last one, and how many steps ago.
    pub said: Option<(Said, u32)>,
    /// The most a combo was banked for.
    pub best: u32,
}

/// The trick a button and a way ask for.
fn picked(kind: Kind, big: bool, side: bool, (up, down): (bool, bool)) -> Option<Trick> {
    match kind {
        Kind::Truck => return None,
        Kind::Buggy => return (!side).then_some(Trick::HandsUp),
        Kind::Quad | Kind::Bike => {}
    }
    Some(match (big, up, down) {
        (false, true, _) => Trick::Superman,
        (false, _, true) => Trick::LazyBoy,
        (false, ..) if side => Trick::CanCan,
        (false, ..) => Trick::NoHander,
        (true, true, _) => Trick::Cliffhanger,
        (true, _, true) => Trick::Handstand,
        (true, ..) if side => Trick::NacNac,
        (true, ..) => Trick::HeelClicker,
    })
}

impl Tricks {
    /// Ok, or what no play leads to.
    pub fn check(&self) -> Result<(), String> {
        for figure in self.posing.now.iter().chain(&self.posing.from) {
            if !(0.0..=1.0).contains(&figure.share) {
                return Err(format!("is out in a trick by {}", figure.share));
            }
        }
        if let Some(combo) = &self.combo
            && (combo.last.len() > NAMED || combo.tricks == 0 || !combo.points.is_finite())
        {
            return Err(format!("has a combo no one makes: {combo:?}"));
        }
        Ok(())
    }

    /// How far out in a trick the rider is, from 0 on the seat to 1.
    pub fn reach(&self) -> f32 {
        let share = |figure: Option<Figure>| figure.map_or(0.0, |figure| figure.share);
        share(self.posing.now).max(share(self.posing.from))
    }

    /// Reads the two buttons, with up and down where they were pressed in the
    /// air. Gives which of those pick a trick, and so are no lean.
    pub(crate) fn ask(&mut self, input: &Input, kind: Kind, (up, down): (bool, bool)) -> (bool, bool) {
        let held = [input.held(TRICK), input.held(BIG_TRICK)];
        let any = held[0] || held[1];
        self.picks = ((self.picks.0 || any) && up, (self.picks.1 || any) && down);
        for (big, button) in [false, true].into_iter().zip(0..) {
            if held[button] && !self.held[button] {
                let side = input.axis_x();
                if let Some(trick) = picked(kind, big, side != 0.0, (up, down)) {
                    self.asked = Some(Asked { trick, right: side > 0.0, age: 0 });
                }
            }
        }
        self.held = held;
        self.picks
    }

    /// Moves the rider for a step, and gives the trick that is all the way out as
    /// of now.
    fn pose(&mut self, air: u32, worth: &Worth) -> Option<Trick> {
        let flies = air >= LANDING_AIR && !self.spoiled;
        if let Some(asked) = &mut self.asked {
            let free = self.posing.now.is_none() || self.way != Way::Out;
            if flies && free {
                let Asked { trick, right, .. } = *asked;
                // From the one it is out in, if it is out in one.
                let now = Figure { trick, right, share: 0.0 };
                self.posing = Posing { now: Some(now), from: self.posing.now, ..self.posing };
                self.way = Way::Out;
                self.asked = None;
            } else {
                asked.age += 1;
                if asked.age > WAITS {
                    self.asked = None;
                }
            }
        }
        let Posing { now: Some(figure), from, age } = &mut self.posing else {
            return None;
        };
        *age += 1;
        let (out, back) = worth.takes(figure.trick);
        if air == 0 {
            self.way = Way::Back;
        }
        match self.way {
            Way::Out => {
                // From one to the other goes by a little of the way to the seat,
                // and takes less than all of the way there and out again.
                let mut out = out;
                if let Some(last) = from {
                    out += worth.takes(last.trick).1 * 0.8;
                    last.share = (last.share - DT / out).max(0.0);
                }
                figure.share = (figure.share + DT / out).min(1.0);
                if figure.share < 1.0 {
                    return None;
                }
                *from = None;
                self.way = Way::Held;
                return Some(figure.trick);
            }
            Way::Held => {
                let held = match figure.trick {
                    Trick::HandsUp => self.held[0] || self.held[1],
                    trick => self.held[usize::from(trick.is_big())],
                };
                if held {
                    if let Some(combo) = &mut self.combo {
                        combo.points += worth.hold * DT;
                    }
                } else {
                    self.way = Way::Back;
                }
            }
            Way::Back => {
                figure.share = (figure.share - DT / back).max(0.0);
                if let Some(last) = from {
                    last.share = (last.share - DT / back).max(0.0);
                }
                if self.reach() == 0.0 {
                    self.posing = Posing::default();
                }
            }
        }
        None
    }

    /// Counts how far it turned in this step, while it flies, and gives what came
    /// all the way round, each with its turns.
    fn turn(&mut self, body: &Body3) -> impl Iterator<Item = (Move, u32)> {
        let about = |x: f32, y: f32, z: f32| body.spin.dot(body.turn.apply(vec3(x, y, z))) * DT;
        let [flip, spin, roll] = &mut self.turned;
        let flips = flip.turn(-about(0.0, 1.0, 0.0), TAU, SHORT.0);
        let flip = if flip.angle > 0.0 { Move::Backflip } else { Move::Frontflip };
        let spins = spin.turn(about(0.0, 0.0, 1.0), PI, SHORT.1);
        let rolls = roll.turn(about(1.0, 0.0, 0.0), TAU, SHORT.0);
        [(flip, flips), (Move::Spin, spins), (Move::Roll, rolls)]
            .into_iter()
            .filter_map(|(what, turns)| Some((what, turns?)))
    }

    /// Puts a trick in the combo, or another turn of one that is in it from this
    /// jump, and gives what it is worth alone.
    fn add(&mut self, what: Move, turns: u32, worth: &Worth) -> u32 {
        let combo = self.combo.get_or_insert_default();
        combo.down = 0;
        let points = worth.of(what) * turns as f32;
        let again = (combo.last.iter_mut().rev())
            .find(|done| turns > 1 && done.what == what && done.turns == turns - 1);
        if let Some(done) = again {
            done.turns = turns;
            let points = points * done.share;
            combo.points += points;
            return points.round() as u32;
        }
        let before = combo.points;
        combo.add(what, points, worth.repeat);
        (combo.points - before).round() as u32
    }

    fn lose(&mut self, vehicle: u32, events: &mut Vec<Event>) {
        if let Some(combo) = self.combo.take() {
            let points = combo.worth();
            self.said = Some((Said::Lost { points }, 0));
            events.push(Event::Lost { vehicle, points });
        }
    }

    fn bank(&mut self, vehicle: u32, events: &mut Vec<Event>) {
        if let Some(combo) = self.combo.take() {
            let (points, tricks, times) = (combo.worth(), combo.tricks, combo.times());
            let best = points > self.best;
            self.best = self.best.max(points);
            self.said = Some((Said::Banked { points, tricks, times, best }, 0));
            events.push(Event::Banked { vehicle, points, tricks, best });
        }
    }

    /// One seat's for a step, after the physics: `lies` is whether it touches the
    /// ground and not with its wheels alone, `on` whether its rider is on it.
    fn follow(
        &mut self,
        vehicle: u32,
        (ride, body): (&Ride, &Body3),
        (on, lies): (bool, bool),
        worth: &Worth,
        events: &mut Vec<Event>,
    ) {
        if let Some((_, age)) = &mut self.said {
            *age += 1;
            if *age > STANDS {
                self.said = None;
            }
        }
        if !on || lies || ride.righting > 0 {
            self.lose(vehicle, events);
            self.spoiled = true;
        }
        if !on {
            self.posing = Posing::default();
            self.asked = None;
            return;
        }
        let out = self.pose(ride.air, worth);
        let mut done: Vec<(Move, u32)> = out.map(|trick| (Move::Rider(trick), 1)).into_iter().collect();
        let stands = ride.grounded() * 2 >= ride.wheels.len() && body.turn.tilt() < FALLEN;
        if ride.air > 0 {
            if ride.air == 1 {
                self.turned = Default::default();
            }
            done.extend(self.turn(body));
        } else if stands {
            self.spoiled = false;
        }
        if self.spoiled {
            return;
        }
        for (what, turns) in done {
            let points = self.add(what, turns, worth);
            events.push(Event::Tricked { vehicle, name: what.name(), turns, points });
        }
        let Some(combo) = &mut self.combo else {
            return;
        };
        if ride.air > 0 || !stands {
            return;
        }
        let across = body.vel.dot(body.turn.apply(vec3(0.0, 1.0, 0.0))).abs();
        if across > SLIDES {
            combo.points += worth.slide * DT;
            return;
        }
        combo.down += 1;
        if combo.down as f32 * DT >= worth.link {
            self.bank(vehicle, events);
        }
    }
}

/// A number with its thousands apart: `12,400`.
fn grouped(number: u32) -> String {
    let digits = number.to_string();
    let mut said = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            said.push(',');
        }
        said.push(digit);
    }
    said
}

fn glyphs(text: &str) -> f32 {
    text.len() as f32 * 8.0
}

/// A line of text in the middle of the picture, on a plate.
fn middle(d: &mut DrawList, y: f32, scale: u32, text: &str, color: Color) {
    let size = scale as f32;
    let long = glyphs(text) * size;
    let x = ((CANVAS_SIZE.0 as f32 - long) / 2.0).floor();
    d.rect(Rect::new(x - 3.0, y - 2.0, long + 5.0, 8.0 * size + 3.0), PLATE).tag("combo", 0);
    d.text_scaled(vec2(x, y), text, scale, color).tag("combo", 0);
}

impl World {
    /// Every seat's tricks, after the physics.
    pub(crate) fn follow_tricks(&mut self, events: &mut Vec<Event>) {
        for seat in 0..SEATS {
            let vehicle = seat as u32;
            let Some(body) = self.physics.body(vehicle).copied() else { continue };
            let Some(player) = &mut self.seats[seat] else { continue };
            if !player.ridden {
                continue;
            }
            let lies = body.turn.tilt() > FALLEN && {
                let touches = self.physics.touching(vehicle);
                touches.iter().any(|touch| !crash::is_part(touch.other) && touch.normal.z > 0.2)
            };
            let on = player.rider == Rider::On;
            let tuning = &self.tuning.tricks;
            player.tricks.follow(vehicle, (&player.ride, &body), (on, lies), tuning, events);
        }
    }

    /// A seat's combo as it grows, how long it is still open, what became of the
    /// last one, and the best ones.
    pub(crate) fn draw_tricks(&self, seat: usize, d: &mut DrawList) {
        /// Where the lines go, over the hint bar.
        const ROWS: (f32, f32, f32) = (298.0, 311.0, 333.0);
        const BAR: f32 = 120.0;
        let Some(player) = self.seat(seat) else { return };
        let tricks = &player.tricks;
        let own = (tricks.best > 0).then(|| format!("BEST {}", grouped(tricks.best)));
        let others = (self.seats.iter().enumerate())
            .filter(|(other, _)| *other != seat)
            .filter_map(|(other, player)| Some((player.as_ref()?.tricks.best, other)))
            .max_by_key(|(best, other)| (*best, SEATS - other))
            .filter(|(best, _)| *best > 0)
            .map(|(best, other)| format!("P{} {}", other + 1, grouped(best)));
        for (said, row) in own.iter().chain(&others).zip([30.0, 41.0]) {
            let at = vec2(CANVAS_SIZE.0 as f32 - 8.0 - glyphs(said), row);
            d.rect(Rect::new(at.x - 3.0, at.y - 2.0, glyphs(said) + 5.0, 11.0), PLATE).tag("hud", 3);
            d.text(at, said.as_str(), HUD_INK).tag("hud", 3);
        }
        if let Some(combo) = &tricks.combo {
            let names: Vec<String> = combo.last.iter().map(Done::said).collect();
            let more = if combo.tricks as usize > names.len() { ".. " } else { "" };
            middle(d, ROWS.0, 1, &format!("{more}{}", names.join(" + ")), PALE);
            let points = grouped(combo.points.round() as u32);
            middle(d, ROWS.1, 2, &format!("{points} x{}", combo.times()), GOLD);
            if player.ride.air == 0 && combo.down > 0 {
                let left = 1.0 - combo.down as f32 * DT / self.tuning.tricks.link.max(DT);
                let x = (CANVAS_SIZE.0 as f32 - BAR) / 2.0;
                d.rect(Rect::new(x - 1.0, ROWS.2 - 1.0, BAR + 2.0, 5.0), PLATE).tag("combo", 0);
                let left = (BAR * left.clamp(0.0, 1.0)).round();
                d.rect(Rect::new(x, ROWS.2, left, 3.0), GOLD).tag("combo", 0);
            }
            return;
        }
        let Some((said, age)) = tricks.said else { return };
        let fades = |color: Color| if age + 30 > STANDS { color.with_alpha(120) } else { color };
        let (small, big, ink) = match said {
            Said::Banked { points, tricks, times, best } => {
                let plural = if tricks == 1 { "" } else { "s" };
                let best = if best { "  your best" } else { "" };
                let small = format!("{tricks} trick{plural}, {times} different{best}");
                (small, format!("+{}", grouped(points)), GOLD)
            }
            Said::Lost { points } => ("combo lost".to_string(), format!("-{}", grouped(points)), RED),
        };
        middle(d, ROWS.0, 1, &small, fades(PALE));
        middle(d, ROWS.1, 2, &big, fades(ink));
    }
}

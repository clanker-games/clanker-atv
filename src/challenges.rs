//! What there is to do besides driving: laps of the BMX track, and in the basin timed runs through
//! checkpoints, big jumps with a name, and cans of fuel to find.
//!
//! Each player has their own of all of it, kept by seat in the state, so in a
//! match nobody takes another's can or stops another's run, and the best time
//! of the others is there to beat. None of it gives anything in tag. All of it
//! begins by driving: through a gate, off a lip, into a can.
//!
//! A step reads every seat's body and draws nothing. What is drawn is for the
//! seat whose window it is.

use engine::prelude::*;
use physics::prelude::*;
use serde::{Deserialize, Serialize};

use crate::garage::METER;
use crate::travel::Map;
use crate::{CANVAS_SIZE, Event, HUD_INK, SEATS, World, basin, bmx};

/// A way through checkpoints against the clock.
#[derive(Debug)]
pub struct Run {
    /// The land it is on.
    pub map: Map,
    pub name: &'static str,
    /// Its gate, a `start_gate` that stands there, and the way it is driven through.
    pub gate: Vec2,
    pub heading: f32,
    /// The checkpoints in their order, the last of them its end.
    pub places: &'static [Vec2],
    /// The time for gold, in seconds: about what the best of the tests' drivers takes. Silver and bronze are [`SILVER`] and
    /// [`BRONZE`] times that.
    pub gold: f32,
}

const SILVER: f32 = 1.15;
const BRONZE: f32 = 1.4;

pub const RUNS: [Run; 7] = [
    Run {
        map: Map::Basin,
        name: "DIRT TRACK",
        gate: vec2(4000.0, 2862.0),
        heading: -std::f32::consts::FRAC_PI_2,
        places: &[
            vec2(4000.0, 2500.0),
            vec2(4120.0, 2050.0),
            vec2(4195.0, 1712.0),
            vec2(4320.0, 1960.0),
            vec2(4320.0, 2540.0),
            vec2(4230.0, 2972.0),
            vec2(4000.0, 2862.0),
        ],
        gold: 21.0,
    },
    Run {
        map: Map::Basin,
        name: "CANYON RUN",
        gate: vec2(2790.0, 2020.0),
        heading: -0.847,
        places: &[
            vec2(3130.0, 1635.0),
            vec2(3500.0, 1250.0),
            vec2(3800.0, 900.0),
            vec2(3480.0, 560.0),
            vec2(2820.0, 575.0),
            vec2(2640.0, 830.0),
            vec2(2400.0, 1150.0),
            vec2(2400.0, 1900.0),
            vec2(2400.0, 2230.0),
        ],
        gold: 28.0,
    },
    Run {
        map: Map::Basin,
        name: "DUNE DASH",
        gate: vec2(610.0, 3130.0),
        heading: std::f32::consts::FRAC_PI_2,
        places: &[
            vec2(560.0, 3560.0),
            vec2(700.0, 4000.0),
            vec2(1000.0, 4230.0),
            vec2(1180.0, 3880.0),
            vec2(1450.0, 4150.0),
            vec2(1760.0, 4240.0),
        ],
        gold: 24.0,
    },
    Run {
        map: Map::Basin,
        name: "BIG CLIMB",
        gate: vec2(2800.0, 4070.0),
        heading: 0.0,
        places: &[
            vec2(3290.0, 4070.0),
            vec2(3700.0, 4070.0),
            vec2(4080.0, 4060.0),
            vec2(4080.0, 3600.0),
            vec2(4170.0, 3330.0),
        ],
        gold: 17.0,
    },
    Run {
        map: Map::Basin,
        name: "CAMEL RUN",
        gate: vec2(640.0, 1240.0),
        heading: std::f32::consts::FRAC_PI_2,
        places: &[
            vec2(640.0, 1500.0),
            vec2(640.0, 1860.0),
            vec2(640.0, 2280.0),
            vec2(640.0, 2800.0),
        ],
        gold: 11.0,
    },
    Run {
        map: Map::Basin,
        name: "RING ROAD",
        gate: vec2(1904.0, 1125.0),
        heading: -0.28,
        places: &[
            vec2(2400.0, 1000.0),
            vec2(3375.0, 1375.0),
            vec2(3850.0, 2400.0),
            vec2(3553.0, 3350.0),
            vec2(2850.0, 3850.0),
            vec2(1700.0, 3700.0),
            vec2(950.0, 2400.0),
            vec2(1281.2, 1441.2),
            vec2(1904.0, 1125.0),
        ],
        gold: 52.0,
    },
    Run {
        map: Map::Bmx,
        name: "BMX LAP",
        gate: bmx::GATE,
        heading: 0.0,
        places: &[
            vec2(1335.0, 275.0),
            vec2(800.0, 390.0),
            vec2(265.0, 505.0),
            vec2(800.0, 620.0),
            vec2(1335.0, 735.0),
            vec2(700.0, 850.0),
            vec2(135.0, 500.0),
            bmx::GATE,
        ],
        gold: 39.0,
    },
];

/// How near a checkpoint one has to come, and how far to a gate's side it is
/// still driven through, in units.
const PASSES: f32 = 72.0;
/// The same on the BMX track, for who runs wide over a bank.
const PASSES_BMX: f32 = 105.0;
const GATE_HALF: f32 = 58.0;
/// Seconds without a checkpoint that end a run.
const GIVES_UP: f32 = 40.0;

/// A jump with a name: it counts from one place over to the other.
#[derive(Debug)]
pub struct Leap {
    pub name: &'static str,
    pub from: Vec2,
    pub to: Vec2,
}

/// How far from a leap's two places its ends may be, and how long one rides on
/// after it, upright, before it counts, in steps.
const LEAP_REACH: f32 = 130.0;
const RIDES_ON: u32 = 40;

pub const LEAPS: [Leap; 8] = [
    Leap { name: "CANYON LEAP", from: vec2(2930.0, 1716.0), to: vec2(3170.0, 1832.0) },
    Leap { name: "PARK BIG AIR", from: vec2(1640.0, 620.0), to: vec2(2090.0, 620.0) },
    Leap { name: "BIG BUTTE", from: vec2(1600.0, 1760.0), to: vec2(1800.0, 1760.0) },
    Leap { name: "CAMEL ROCK", from: vec2(640.0, 1960.0), to: vec2(640.0, 2160.0) },
    Leap { name: "TABLE ROCK", from: vec2(3500.0, 2640.0), to: vec2(3690.0, 2640.0) },
    Leap { name: "TOWER DROP NORTH", from: vec2(2556.0, 2244.0), to: vec2(2633.0, 2167.0) },
    Leap { name: "TOWER DROP SOUTH", from: vec2(2244.0, 2556.0), to: vec2(2167.0, 2633.0) },
    Leap { name: "TOWER DROP WEST", from: vec2(2244.0, 2244.0), to: vec2(2167.0, 2167.0) },
];

/// A jump that is measured, by its steps in the air, and one with no name that is worth a
/// word, in meters.
const LONG_AIR: u32 = 26;
const LONG_JUMP: f32 = 18.0;

/// Where the cans are, each with how high its middle is over the ground.
pub const CANS: [(Vec2, f32); 28] = [
    (vec2(2290.0, 2290.0), 14.0), // on the tower's hill
    (vec2(2740.0, 2800.0), 14.0), // in the bowl
    (vec2(1890.0, 3120.0), 14.0), // on the snake
    (vec2(1490.0, 1760.0), 14.0), // on three buttes
    (vec2(640.0, 1860.0), 14.0),
    (vec2(3380.0, 2640.0), 14.0),
    (vec2(4080.0, 4060.0), 14.0), // on the great hill
    (vec2(3700.0, 640.0), 14.0),  // in the canyon: its bend, under the bridge, its east arm
    (vec2(3375.0, 1375.0), 14.0),
    (vec2(3990.0, 1200.0), 14.0),
    (vec2(1300.0, 3060.0), 14.0), // in the wreck, and among the ribs
    (vec2(1690.0, 3290.0), 14.0),
    (vec2(3730.0, 3600.0), 14.0), // under the dinosaur
    (vec2(3300.0, 3460.0), 14.0), // in the container
    (vec2(3350.0, 3330.0), 14.0), // behind the diner
    (vec2(2820.0, 575.0), 14.0),  // under the rock arch
    (vec2(1630.0, 820.0), 14.0),  // on the park's cone
    (vec2(640.0, 480.0), 14.0),   // on its lane of bumps
    (vec2(2240.0, 4080.0), 14.0), // under the mine's tower
    (vec2(800.0, 3900.0), 14.0),  // in the dunes
    (vec2(1300.0, 4260.0), 14.0),
    (vec2(480.0, 4320.0), 14.0),
    (vec2(4190.0, 820.0), 14.0), // in the hills north-east, and by the town
    (vec2(4170.0, 3330.0), 14.0),
    (vec2(4200.0, 2250.0), 14.0), // inside the dirt track
    (vec2(480.0, 1420.0), 14.0),  // in the north-west
    (vec2(4330.0, 4330.0), 14.0), // behind the great hill
    (vec2(2180.0, 1760.0), 34.0), // over the long table
];
/// How near one has to come, along the ground and up.
const TAKES: (f32, f32) = (24.0, 24.0);
/// How far off a can is drawn, and a checkpoint's light.
const CAN_REACH: f32 = 1100.0;

const GOLD: Color = Color::hex(0xff_d2_4a);
const PALE: Color = Color::hex(0xff_f0_b0);
const PLATE: Color = Color::rgba(30, 20, 30, 170);
/// How long a word stands, in steps.
const STANDS: u32 = 170;

/// A run that is on.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Under {
    pub run: u8,
    /// Which of its places is next.
    pub next: u8,
    pub steps: u32,
    /// Steps since the last place.
    pub since: u32,
}

/// The last jump: where it left the ground, and once it is down, where and for
/// how long it has ridden on.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Flight {
    pub from: Vec3,
    pub air: u32,
    pub down: Option<Vec3>,
    pub rides: u32,
    /// Where it last left the ground since: the next jump, if it stays up.
    pub again: Vec3,
}

impl Flight {
    fn from(from: Vec3, air: u32) -> Flight {
        Flight { from, air, down: None, rides: 0, again: from }
    }
}

/// What a player is told, in the middle of the picture.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Word {
    Can,
    Leap { leap: u8, meters: f32, first: bool },
    Jump { meters: f32, best: bool },
    Go { run: u8 },
    Done { run: u8, steps: u32, best: bool },
    GaveUp { run: u8 },
}

/// One player's.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Outing {
    /// A bit for each of [`CANS`] found and of [`LEAPS`] done.
    pub cans: u32,
    pub leaps: u32,
    /// The longest jump, in meters.
    pub longest: f32,
    /// The best time of each of [`RUNS`], in steps, 0 before the first.
    pub bests: [u32; RUNS.len()],
    pub under: Option<Under>,
    pub flight: Option<Flight>,
    /// What was last said, and how many steps ago.
    pub word: Option<(Word, u32)>,
}

/// Everyone's, by seat.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Challenges {
    /// Steps since the start: what turns and rocks on the land goes by it.
    pub clock: u32,
    pub seats: Vec<Outing>,
}

impl Challenges {
    pub fn new() -> Challenges {
        Challenges { clock: 0, seats: vec![Outing::default(); SEATS] }
    }

    /// Ends what is on, for everyone: they go to another land.
    pub(crate) fn leave(&mut self) {
        for outing in &mut self.seats {
            (outing.under, outing.flight, outing.word) = (None, None, None);
        }
    }

    /// Ok, or what no play leads to on a land.
    pub fn check(&self, map: Map) -> Result<(), String> {
        if self.seats.len() != SEATS {
            return Err(format!("the challenges of {} seats, not {SEATS}", self.seats.len()));
        }
        for (seat, outing) in self.seats.iter().enumerate() {
            if let Some(under) = outing.under {
                let run = RUNS.get(usize::from(under.run));
                if run.is_none_or(|run| run.map != map || usize::from(under.next) >= run.places.len()) {
                    return Err(format!("seat {seat} is on {under:?}, which is no run"));
                }
            }
            if outing.cans >> CANS.len() != 0 || outing.leaps >> LEAPS.len() != 0 {
                return Err(format!("seat {seat} has more than there is to find"));
            }
        }
        Ok(())
    }
}

impl Default for Challenges {
    fn default() -> Self {
        Challenges::new()
    }
}

impl Outing {
    fn say(&mut self, word: Word) {
        self.word = Some((word, 0));
    }

    /// Reads where a vehicle is now, after the step's physics.
    fn follow(&mut self, map: Map, vehicle: u32, air: u32, body: &Body3, events: &mut Vec<Event>) {
        if let Some((_, age)) = &mut self.word {
            *age += 1;
            if *age > STANDS {
                self.word = None;
            }
        }
        if map == Map::Basin {
            self.find(vehicle, body, events);
        }
        self.fly(map, vehicle, air, body, events);
        self.race(map, vehicle, body, events);
    }

    fn find(&mut self, vehicle: u32, body: &Body3, events: &mut Vec<Event>) {
        for (can, (at, over)) in CANS.into_iter().enumerate() {
            if self.cans & (1 << can) != 0 || at.distance(body.pos.ground()) > TAKES.0 {
                continue;
            }
            if (basin::ground(at) + over - body.pos.z).abs() < TAKES.1 {
                self.cans |= 1 << can;
                self.say(Word::Can);
                events.push(Event::Found { vehicle, can: can as u32 });
            }
        }
    }

    /// Measures a jump from where the last wheel left the ground to where the
    /// first came down. It counts once its driver has ridden on.
    fn fly(&mut self, map: Map, vehicle: u32, air: u32, body: &Body3, events: &mut Vec<Event>) {
        let upright = body.turn.apply(vec3(0.0, 0.0, 1.0)).z > 0.6;
        let Some(flight) = &mut self.flight else {
            if air == 1 {
                self.flight = Some(Flight::from(body.pos, air));
            }
            return;
        };
        let Some(down) = flight.down else {
            if air > 0 {
                flight.air = air;
            } else if flight.air < LONG_AIR {
                self.flight = None;
            } else {
                flight.down = Some(body.pos);
            }
            return;
        };
        if air == 1 {
            flight.again = body.pos;
        }
        if !upright {
            self.flight = None;
            return;
        }
        // A bounce as it lands is part of the landing, and a long one the next jump.
        flight.rides += 1;
        if flight.rides < RIDES_ON && air < LONG_AIR {
            return;
        }
        // It may be up again by now, and that jump began where it left the ground.
        let next = (air > 0).then(|| Flight::from(flight.again, air));
        let (from, down) = (flight.from.ground(), down.ground());
        self.flight = next;
        let meters = from.distance(down) / METER;
        let best = meters > self.longest;
        self.longest = self.longest.max(meters);
        let leap = LEAPS.iter().position(|leap| {
            map == Map::Basin
                && from.distance(leap.from) < LEAP_REACH
                && down.distance(leap.to) < LEAP_REACH
        });
        if let Some(leap) = leap {
            let first = self.leaps & (1 << leap) == 0;
            self.leaps |= 1 << leap;
            self.say(Word::Leap { leap: leap as u8, meters, first });
            events.push(Event::Leapt { vehicle, leap: leap as u32, meters });
        } else if meters >= LONG_JUMP {
            self.say(Word::Jump { meters, best });
        }
    }

    fn race(&mut self, map: Map, vehicle: u32, body: &Body3, events: &mut Vec<Event>) {
        let at = body.pos.ground();
        if let Some(under) = &mut self.under {
            under.steps += 1;
            under.since += 1;
            let index = usize::from(under.run);
            let places = RUNS[index].places;
            let passes = if map == Map::Bmx { PASSES_BMX } else { PASSES };
            if at.distance(places[usize::from(under.next)]) < passes {
                under.next += 1;
                under.since = 0;
                let (run, steps) = (under.run, under.steps);
                if usize::from(under.next) == places.len() {
                    let best = self.bests[index] == 0 || steps < self.bests[index];
                    if best {
                        self.bests[index] = steps;
                    }
                    self.under = None;
                    self.say(Word::Done { run, steps, best });
                    events.push(Event::Finished { vehicle, run: u32::from(run), steps, best });
                    // The end of a lap may be the gate of the next.
                }
            } else if under.since as f32 * DT > GIVES_UP {
                let run = under.run;
                self.under = None;
                self.say(Word::GaveUp { run });
            }
        }
        // Through a gate the way it is driven, whatever else is on: the one that
        // goes through it again begins again.
        let before = at - body.vel.ground() * DT;
        for (run, of) in (0..).zip(&RUNS).filter(|(_, of)| of.map == map) {
            let way = Vec2::from_angle(of.heading);
            let (was, is) = ((before - of.gate).dot(way), (at - of.gate).dot(way));
            let to = at - of.gate;
            let beside = (to.x * way.y - to.y * way.x).abs();
            if was < 0.0 && is >= 0.0 && beside < GATE_HALF {
                self.under = Some(Under { run, next: 0, steps: 0, since: 0 });
                let lap = matches!(self.word, Some((Word::Done { .. }, age)) if age < STANDS / 2);
                if !lap {
                    self.say(Word::Go { run });
                }
                events.push(Event::Started { vehicle, run: u32::from(run) });
            }
        }
    }
}

/// Steps as a clock shows them: `0:42.3`.
pub fn clock(steps: u32) -> String {
    let tenths = steps / 6;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

/// The medal a time is worth.
pub fn medal(run: &Run, steps: u32) -> Option<&'static str> {
    let seconds = steps as f32 * DT;
    [("GOLD", 1.0), ("SILVER", SILVER), ("BRONZE", BRONZE)]
        .into_iter()
        .find(|(_, times)| seconds <= run.gold * times)
        .map(|(name, _)| name)
}

impl World {
    /// Every seat's challenges, last in a step: the vehicles are where they go.
    pub(crate) fn follow_challenges(&mut self, events: &mut Vec<Event>) {
        self.challenges.clock = self.challenges.clock.wrapping_add(1);
        let map = self.start.map();
        if map == Map::Course {
            return;
        }
        for seat in 0..SEATS {
            let Some(player) = &self.seats[seat] else {
                // A seat left is anyone's: the next one begins anew.
                if self.challenges.seats[seat] != Outing::default() {
                    self.challenges.seats[seat] = Outing::default();
                }
                continue;
            };
            let Some(body) = self.physics.body(seat as u32) else { continue };
            if player.ridden {
                self.challenges.seats[seat].follow(map, seat as u32, player.ride.air, body, events);
            }
        }
    }

    /// The best time of a run among the other seats, and whose it is.
    fn to_beat(&self, seat: usize, run: usize) -> Option<(u32, usize)> {
        (self.challenges.seats.iter().enumerate())
            .filter(|(other, outing)| *other != seat && outing.bests[run] > 0)
            .map(|(other, outing)| (outing.bests[run], other))
            .min()
    }

    /// The place a seat's run goes to next, and the one after it.
    pub fn next_places(&self, seat: usize) -> Option<(Vec2, Option<Vec2>)> {
        let under = self.challenges.seats.get(seat)?.under?;
        let places = RUNS[usize::from(under.run)].places;
        let next = usize::from(under.next);
        Some((places[next], places.get(next + 1).copied()))
    }

    /// The cans a seat has not found, and the checkpoint it drives to, in the scene.
    pub(crate) fn draw_challenges(&self, seat: usize, eye: Vec3, d: &mut DrawList) {
        let map = self.start.map();
        if map == Map::Course {
            return;
        }
        let (outing, now) = (&self.challenges.seats[seat], self.challenges.clock);
        for (can, (at, over)) in (0..).zip(CANS).filter(|_| map == Map::Basin) {
            let off = at.distance(eye.ground());
            if outing.cans & (1 << can) != 0 || off > CAN_REACH {
                continue;
            }
            // It comes up from nothing, so none springs into view.
            let size = 1.5 * ((CAN_REACH - off) / 200.0).min(1.0);
            let turns = (now % 180) as f32 / 180.0 * std::f32::consts::TAU;
            let bob = trig::sin(turns) * 1.5;
            d.solid("fuel_can", at.at_height(basin::ground(at) + over + bob))
                .turn(turns)
                .scale(size)
                .shine(0.5)
                .tag("can", can);
        }
        let Some((next, after)) = self.next_places(seat) else { return };
        let from = self.physics.body(seat as u32).map_or(eye.ground(), |body| body.pos.ground());
        let ground = |at: Vec2| at.at_height(map.ground(at).unwrap_or(0.0));
        d.solid("checkpoint", ground(next)).turn((next - from).angle()).no_shadow().shine(0.8).tag("next", 0);
        // A thin light over it, seen over the hills between.
        d.block(ground(next) + vec3(0.0, 0.0, 230.0), vec3(3.0, 3.0, 300.0), GOLD)
            .no_shadow()
            .shine(1.0)
            .tag("next", 0);
        if let Some(after) = after {
            d.solid("checkpoint", ground(after)).turn((after - next).angle()).no_shadow().tag("next", 1);
        }
    }

    /// The clock of a run, which way its next place is, what was found, and the
    /// last word.
    pub(crate) fn draw_challenges_hud(&self, seat: usize, camera: &Camera3, d: &mut DrawList) {
        let (Some(_), Some(body)) = (self.seat(seat), self.physics.body(seat as u32)) else { return };
        let map = self.start.map();
        if map == Map::Course {
            return;
        }
        let outing = &self.challenges.seats[seat];
        let wide = CANVAS_SIZE.0 as f32;
        let found = format!("CANS {}/{}", outing.cans.count_ones(), CANS.len());
        let leapt = format!("LEAPS {}/{}", outing.leaps.count_ones(), LEAPS.len());
        let both = [(0.0, &found), (1.0, &leapt)];
        for (row, said) in both.into_iter().filter(|_| map == Map::Basin) {
            let at = vec2(wide - 8.0 - glyphs(said), 8.0 + row * 11.0);
            d.rect(Rect::new(at.x - 3.0, at.y - 2.0, glyphs(said) + 5.0, 11.0), PLATE).tag("hud", 1);
            d.text(at, said.as_str(), HUD_INK).tag("hud", 1);
        }

        let near = (RUNS.iter().enumerate())
            .find(|(_, run)| run.map == map && run.gate.distance(body.pos.ground()) < 320.0);
        if let Some(under) = outing.under {
            let run = &RUNS[usize::from(under.run)];
            let line = format!("{}  {}/{}", run.name, under.next, run.places.len());
            middle(d, 8.0, 1, &line, HUD_INK);
            middle(d, 20.0, 2, &clock(under.steps), GOLD);
            let next = run.places[usize::from(under.next)];
            self.point_to(next, body.pos, camera, d);
        } else if let Some((index, run)) = near {
            middle(d, 8.0, 1, run.name, GOLD);
            let mut line = format!("gold {}", clock((run.gold * 60.0) as u32));
            if outing.bests[index] > 0 {
                line += &format!("  best {}", clock(outing.bests[index]));
            }
            if let Some((steps, other)) = self.to_beat(seat, index) {
                line += &format!("  P{} {}", other + 1, clock(steps));
            }
            middle(d, 19.0, 1, &line, HUD_INK);
        }

        let Some((word, age)) = outing.word else { return };
        let (big, small) = match word {
            Word::Can if outing.cans.count_ones() as usize == CANS.len() => {
                ("ALL CANS FOUND".to_string(), String::new())
            }
            Word::Can => ("FUEL CAN".to_string(), format!("{} of {}", outing.cans.count_ones(), CANS.len())),
            Word::Leap { leap, meters, first } => (
                LEAPS[usize::from(leap)].name.to_string(),
                format!("{meters:.0} m{}", if first { "  first time" } else { "" }),
            ),
            Word::Jump { meters, best } => (
                format!("{meters:.0} m"),
                if best { "your longest jump".to_string() } else { "jump".to_string() },
            ),
            Word::Go { run } => ("GO".to_string(), RUNS[usize::from(run)].name.to_string()),
            Word::Done { run, steps, best } => {
                let index = usize::from(run);
                let medal = medal(&RUNS[index], steps).unwrap_or("DONE");
                let mut line = format!("{}  {medal}", RUNS[index].name);
                if best {
                    line += "  your best";
                }
                if self.to_beat(seat, index).is_some_and(|(other, _)| steps < other) {
                    line += "  fastest here";
                }
                (clock(steps), line)
            }
            Word::GaveUp { run } => ("RUN ENDED".to_string(), RUNS[usize::from(run)].name.to_string()),
        };
        middle(d, 74.0, 2, &big, fades(GOLD, age, STANDS));
        middle(d, 94.0, 1, &small, fades(PALE, age, STANDS));
    }

    /// How far off the next place is: over it, or at the side of the picture to
    /// turn to.
    fn point_to(&self, next: Vec2, from: Vec3, camera: &Camera3, d: &mut DrawList) {
        let high = CANVAS_SIZE.1 as f32;
        let wide = CANVAS_SIZE.0 as f32;
        let place = next.at_height(self.start.map().ground(next).unwrap_or(0.0) + 95.0);
        let far = next.distance(from.ground()) / METER;
        let ahead = (camera.at - camera.from).ground();
        let to = next - camera.from.ground();
        let right = ahead.x * to.y - ahead.y * to.x > 0.0;
        let shown = (camera.project(place, CANVAS_SIZE))
            .filter(|on| on.x > 20.0 && on.x < wide - 20.0);
        let (said, at) = match shown {
            Some(on) => {
                let said = format!("{far:.0}m");
                let x = on.x - glyphs(&said) / 2.0;
                (said, vec2(x, (on.y - 10.0).clamp(40.0, high - 40.0)))
            }
            None if right => {
                let said = format!("{far:.0}m >>");
                let x = wide - 8.0 - glyphs(&said);
                (said, vec2(x, high * 0.42))
            }
            None => (format!("<< {far:.0}m"), vec2(8.0, high * 0.42)),
        };
        let at = vec2(at.x.floor(), at.y.floor());
        d.rect(Rect::new(at.x - 2.0, at.y - 2.0, glyphs(&said) + 3.0, 11.0), PLATE).tag("next", 2);
        d.text(at, said, GOLD).tag("next", 2);
    }
}

fn glyphs(text: &str) -> f32 {
    text.len() as f32 * 8.0
}

/// The color of a word that goes as it came: the last half second of its steps at half
/// its strength.
pub(crate) fn fades(color: Color, age: u32, stands: u32) -> Color {
    if age + 30 > stands { color.with_alpha(120) } else { color }
}

/// A line of text in the middle of the picture, on a plate.
pub(crate) fn middle(d: &mut DrawList, y: f32, scale: u32, text: &str, color: Color) {
    if text.is_empty() {
        return;
    }
    let size = scale as f32;
    let long = glyphs(text) * size;
    let x = ((CANVAS_SIZE.0 as f32 - long) / 2.0).floor();
    d.rect(Rect::new(x - 3.0, y - 2.0, long + 5.0, 8.0 * size + 3.0), PLATE).tag("hud", 2);
    d.text_scaled(vec2(x, y), text, scale, color).tag("hud", 2);
}

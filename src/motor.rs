//! The engine of a vehicle: how fast it turns over, and the sound that makes.
//!
//! A [`Motor`] is in the state, a seat's own, and only the ear knows of it: no
//! rule of driving reads it. It has gears, so the revs climb and fall back as a
//! vehicle gathers speed, and it races when the wheels leave the ground with the
//! gas on. A [`Timbre`] is the recordings a kind of vehicle is heard by, each
//! bent to the revs, one crossing into the next.

use engine::prelude::*;
use engine::trig;
use serde::{Deserialize, Serialize};

use crate::ride::Kind;

/// How far off another's engine is heard, in units: a tenth of them is a meter.
pub const HEARING: f32 = 1200.0;

/// The gears, each by the share of the top speed at which it is at the red line.
const GEARS: [f32; 4] = [0.28, 0.48, 0.72, 1.0];
/// The revs, from 0 at idle to 1 at the red line, at which it goes up a gear,
/// and down one.
const UP: f32 = 0.97;
const DOWN: f32 = 0.42;
/// How high the clutch slips with the gas on, as it pulls away.
const PULLS: f32 = 0.45;
/// How long it stays there once the gas is let go, in seconds, so that tapping
/// the gas to creep along does not sweep the revs up and down.
const LINGERS: f32 = 0.6;
/// The revs in the first gear under which it opens with the gas off, so the
/// engine drops to idle and does not drone down with the wheels, and over which
/// it closes again.
const OPENS: (f32, f32) = (0.42, 0.55);
/// How high the revs go at full speed backward, in a gear of its own.
const BACKWARD: f32 = 0.85;
/// How high the revs go with the gas on and the rear wheels locked.
const SLIPS: f32 = 0.8;
/// How quickly the revs climb and fall, and the load and the running with them,
/// a second.
const CLIMBS: f32 = 7.0;
const FALLS: f32 = 3.5;
const LOADS: f32 = 9.0;
const STARTS: f32 = 5.0;
/// How loud it is with the gas off, times its level with it on, and at idle
/// times its level at the red line.
const COASTS: f32 = 0.6;
const IDLES: f32 = 0.55;
/// One's own engine, which is heard all the time, and another's at its side.
const OWN: f32 = 0.5;
const OTHERS: f32 = 0.6;

/// A vehicle's engine now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Motor {
    /// Its gear, from 0.
    pub gear: u32,
    /// From 0 at idle to 1 at the red line.
    pub revs: f32,
    /// How hard it works: 1 with the gas on, 0 with it off.
    pub load: f32,
    /// From 0, off, to 1, running.
    pub on: f32,
    /// The seconds the clutch still holds the revs up after the gas.
    pub lingers: f32,
}

/// What a step asks of an engine.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Drive {
    /// Whether anyone has started it.
    pub running: bool,
    /// Whether it is driven, the way it goes.
    pub gas: bool,
    /// How fast it goes forward, as a share of its top speed. Below 0 it goes
    /// backward, and is a share of its top speed that way.
    pub speed: f32,
    /// Whether its wheels are on the ground, and its rear ones locked.
    pub grounded: bool,
    pub locked: bool,
}

impl Motor {
    /// One step of it.
    pub fn step(&mut self, drive: &Drive) {
        let gas = f32::from(drive.running && drive.gas);
        self.lingers = if gas > 0.0 { LINGERS } else { (self.lingers - DT).max(0.0) };
        let pulls = if self.lingers > 0.0 { PULLS } else { 0.0 };
        let wanted = if !drive.grounded {
            // Nothing holds it back.
            gas
        } else if drive.locked {
            (gas * SLIPS).max(pulls)
        } else if drive.speed < 0.0 {
            // Landed or slid backward it goes far faster than it can be driven that
            // way, so it is the gas that turns it and never the wheels.
            self.gear = 0;
            (gas * BACKWARD * (-drive.speed).min(1.0)).max(pulls)
        } else {
            let top = |gear: u32| GEARS[(gear as usize).min(GEARS.len() - 1)];
            if drive.speed > UP * top(self.gear) && self.gear + 1 < GEARS.len() as u32 {
                self.gear += 1;
            } else if self.gear > 0 && drive.speed < DOWN * top(self.gear) {
                self.gear -= 1;
            }
            self.held(drive.speed / top(self.gear), pulls)
        };
        let toward = |now: f32, to: f32, rate: f32| now + (to - now) * (rate * DT);
        self.revs = toward(self.revs, wanted, if wanted > self.revs { CLIMBS } else { FALLS });
        self.load = toward(self.load, gas, LOADS);
        self.on = toward(self.on, f32::from(drive.running), STARTS);
    }

    /// The revs the wheels hold it to, which turn it at `revs`, by the clutch.
    fn held(&self, revs: f32, pulls: f32) -> f32 {
        let open = if self.revs < OPENS.0 * 0.8 { OPENS.1 } else { OPENS.0 };
        if self.gear == 0 && revs < open { pulls } else { revs.clamp(pulls, 1.0) }
    }

    /// Names what is heard of it: each recording of its kind, always in one
    /// order and silent where it is not needed, so that none begins again as the
    /// revs come to it. `at` is where it is, and `None` for one's own.
    pub fn sounds(&self, kind: Kind, at: Option<Vec3>, voices: &mut Voices) {
        let timbre = Timbre::of(kind);
        let rpm = timbre.rpm(self.revs);
        let works = (COASTS + (1.0 - COASTS) * self.load) * (IDLES + (1.0 - IDLES) * self.revs);
        let level = self.on * works * if at.is_some() { OTHERS } else { OWN };
        for (index, take) in timbre.takes.iter().enumerate() {
            let one = voices.play(take.name);
            one.level(level * take.level * timbre.share(index, rpm)).pitch(rpm / take.rpm);
            if let Some(at) = at {
                one.place(at.into());
            }
        }
    }
}

/// A recording of an engine at steady revs, which goes round.
#[derive(Clone, Copy, Debug)]
pub struct Take {
    /// The sound's name in the assets.
    pub name: &'static str,
    /// Its revs a minute, by ear and by its pulses.
    pub rpm: f32,
    /// What makes it as loud to the ear as the others: `cargo sim sound` prints
    /// how `loud` each is, and this brings it to -33 dB, the truck's deep idle to
    /// -36.
    pub level: f32,
    /// The revs from which, and up to which, it is heard alone.
    pub alone: (f32, f32),
}

/// How a kind of vehicle sounds: its takes from the slowest, and its revs at
/// idle and at the red line.
#[derive(Clone, Copy, Debug)]
pub struct Timbre {
    pub takes: &'static [Take],
    pub idle: f32,
    pub red: f32,
}

const fn take(name: &'static str, rpm: f32, level: f32, alone: (f32, f32)) -> Take {
    Take { name, rpm, level, alone }
}

/// The owner heard these on 2026-12-24 and found each good.
const QUAD: Timbre = Timbre {
    takes: &[
        take("engine_quad_low", 2640.0, 1.26, (0.0, 2640.0)),
        take("engine_quad_mid", 2940.0, 1.41, (2940.0, 2940.0)),
        take("engine_quad_high", 3840.0, 1.7, (3840.0, f32::INFINITY)),
    ],
    idle: 2000.0,
    red: 7000.0,
};
const BIKE: Timbre = Timbre {
    takes: &[
        take("engine_bike_low", 2190.0, 1.19, (0.0, 2600.0)),
        take("engine_bike_mid", 5280.0, 0.98, (4200.0, 5280.0)),
        take("engine_bike_high", 6560.0, 0.84, (6560.0, f32::INFINITY)),
    ],
    idle: 1900.0,
    red: 9500.0,
};
const BUGGY: Timbre = Timbre {
    takes: &[take("engine_buggy", 1200.0, 0.97, (0.0, f32::INFINITY))],
    idle: 1050.0,
    red: 3100.0,
};
/// Its recording has an idle and a roar and nothing between them, and one bent
/// to meet the other sounds wrong: the owner heard it. So it goes over in a
/// narrow span below where the gas holds the revs, and the clutch drops it
/// through that span as it stops.
const TRUCK: Timbre = Timbre {
    takes: &[
        take("engine_truck_low", 1200.0, 2.1, (0.0, 2100.0)),
        take("engine_truck_high", 6450.0, 0.77, (3000.0, f32::INFINITY)),
    ],
    idle: 1100.0,
    red: 6600.0,
};

impl Timbre {
    pub fn of(kind: Kind) -> &'static Timbre {
        match kind {
            Kind::Quad => &QUAD,
            Kind::Bike => &BIKE,
            Kind::Buggy => &BUGGY,
            Kind::Truck => &TRUCK,
        }
    }

    /// The revs a minute at `revs`, from 0 at idle to 1 at the red line.
    pub fn rpm(&self, revs: f32) -> f32 {
        self.idle + (self.red - self.idle) * revs.clamp(0.0, 1.0)
    }

    /// How much of a take is heard at `rpm`. Two that cross hold as much power
    /// together as one alone.
    pub fn share(&self, index: usize, rpm: f32) -> f32 {
        let (from, to) = self.takes[index].alone;
        let across = |low: f32, high: f32| ((rpm - low) / (high - low)).clamp(0.0, 1.0);
        if rpm < from {
            let below = index.checked_sub(1).map_or(from, |before| self.takes[before].alone.1);
            trig::sin(across(below, from) * std::f32::consts::FRAC_PI_2)
        } else if rpm > to {
            let above = self.takes.get(index + 1).map_or(to, |after| after.alone.0);
            trig::cos(across(to, above) * std::f32::consts::FRAC_PI_2).max(0.0)
        } else {
            1.0
        }
    }
}

//! Where a run starts, and so which land it is on: the basin or the BMX track,
//! which the game is played on, or the test course.

use std::f32::consts::{FRAC_PI_2, PI};

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::travel::Map;
use crate::{basin, bmx, course};

/// Where the first seat starts, and the others by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Start {
    Flat,
    Bumps,
    Jump,
    Slope,
    Middle,
    Stunts,
    Loop,
    Canyon,
    Town,
    Wreck,
    Mine,
    Track,
    Dunes,
    Climb,
    Camel,
    Bmx,
}

impl Start {
    /// The starts on the test course.
    pub const COURSE: [Start; 4] = [Start::Flat, Start::Bumps, Start::Jump, Start::Slope];
    /// The starts in the basin.
    pub const BASIN: [Start; 11] = [
        Start::Middle,
        Start::Stunts,
        Start::Loop,
        Start::Canyon,
        Start::Town,
        Start::Wreck,
        Start::Mine,
        Start::Track,
        Start::Dunes,
        Start::Climb,
        Start::Camel,
    ];

    pub fn map(self) -> Map {
        match self {
            Start::Bmx => Map::Bmx,
            _ if Start::COURSE.contains(&self) => Map::Course,
            _ => Map::Basin,
        }
    }

    /// The ground it starts on and how it is turned there.
    pub fn place(self) -> (Vec3, Turn3) {
        let (x, y, heading) = match self {
            Start::Flat => return (vec3(200.0, 300.0, 0.0), Turn3::NONE),
            Start::Bumps => return (vec3(200.0, 1600.0, 0.0), Turn3::NONE),
            Start::Jump => return (vec3(200.0, 1900.0, 0.0), Turn3::NONE),
            Start::Slope => return course::on_the_slope(),
            Start::Bmx => return bmx::on_the_hill(0),
            // On the hill, by the way down to the east, clear of the tower for all.
            Start::Middle => (2590.0, 2400.0, 0.0),
            // In line with the big jump, and with the loop. The bike rocks as it lands
            // from the jump, by how much hangs on where it set off: from 522 to 524 it
            // never leans past 0.4, and from 520 it does past 0.6.
            Start::Stunts => (523.0, 620.0, 0.0),
            Start::Loop => (2100.0, 1059.0, PI + 0.1274),
            // On the canyon's way down from the hill.
            Start::Canyon => (2790.0, 2020.0, -0.847),
            // On the ring road: into the town, by the wreck, by the mine.
            Start::Town => (3600.0, 3130.0, 1.77),
            Start::Wreck => (1150.0, 3400.0, -2.2),
            Start::Mine => (2400.0, 3500.0, FRAC_PI_2),
            // Beside the dirt track, and before the gates of three runs: the dunes, the
            // great hill and the camel's back.
            Start::Track => (3905.0, 2700.0, -FRAC_PI_2),
            Start::Dunes => (610.0, 3030.0, FRAC_PI_2),
            Start::Climb => (2690.0, 4070.0, 0.0),
            Start::Camel => (640.0, 1175.0, FRAC_PI_2),
        };
        let at = vec2(x, y);
        (at.at_height(basin::ground(at)), Turn3::about_z(heading))
    }

    /// Where a seat's vehicle starts: the first at the place itself, the next
    /// beside it, and the others in a row behind, out of the first two's view.
    pub fn slot(self, seat: usize) -> (Vec3, Turn3) {
        let (from, turn) = self.place();
        if seat == 0 {
            return (from, turn);
        }
        match self.map() {
            Map::Course => return (vec3(200.0, 40.0 * seat as f32, 0.0), Turn3::NONE),
            Map::Bmx => return bmx::in_the_pits(seat),
            Map::Basin => {}
        }
        let ahead = turn.apply(vec3(1.0, 0.0, 0.0)).ground();
        let (back, across) = match seat {
            1 => (0.0, 40.0),
            _ => (90.0, (seat - 2) as f32 * 40.0 - 60.0),
        };
        let at = from.ground() - ahead * back + vec2(-ahead.y, ahead.x) * across;
        (at.at_height(basin::ground(at)), turn)
    }

    /// Where a seat starts among those who come here together, `riders` who ride before
    /// it: on the BMX track they line up at the gate.
    pub fn slot_among(self, seat: usize, riders: Option<usize>) -> (Vec3, Turn3) {
        match (self.map(), riders) {
            (Map::Bmx, Some(riders)) => bmx::on_the_hill(riders),
            _ => self.slot(seat),
        }
    }
}

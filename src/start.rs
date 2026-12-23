//! Where a run starts, and so which land it is on: the basin the game is
//! played in, or the test course.

use std::f32::consts::{FRAC_PI_2, PI};

use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::{basin, course};

/// The lands there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Map {
    Course,
    Basin,
}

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
        if Start::COURSE.contains(&self) { Map::Course } else { Map::Basin }
    }

    /// The ground it starts on and how it is turned there.
    pub fn place(self) -> (Vec3, Turn3) {
        let (x, y, heading) = match self {
            Start::Flat => return (vec3(200.0, 300.0, 0.0), Turn3::NONE),
            Start::Bumps => return (vec3(200.0, 1600.0, 0.0), Turn3::NONE),
            Start::Jump => return (vec3(200.0, 1900.0, 0.0), Turn3::NONE),
            Start::Slope => return course::on_the_slope(),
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
        if self.map() == Map::Course {
            return (vec3(200.0, 40.0 * seat as f32, 0.0), Turn3::NONE);
        }
        let ahead = turn.apply(vec3(1.0, 0.0, 0.0)).ground();
        let (back, across) = match seat {
            1 => (0.0, 40.0),
            _ => (90.0, (seat - 2) as f32 * 40.0 - 60.0),
        };
        let at = from.ground() - ahead * back + vec2(-ahead.y, ahead.x) * across;
        (at.at_height(basin::ground(at)), turn)
    }
}

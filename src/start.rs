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

/// Where the driven vehicle starts.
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
}

impl Start {
    /// The starts on the test course.
    pub const COURSE: [Start; 4] = [Start::Flat, Start::Bumps, Start::Jump, Start::Slope];
    /// The starts in the basin.
    pub const BASIN: [Start; 7] = [
        Start::Middle,
        Start::Stunts,
        Start::Loop,
        Start::Canyon,
        Start::Town,
        Start::Wreck,
        Start::Mine,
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
            // On the hill, by the way down to the east.
            Start::Middle => (2470.0, 2400.0, 0.0),
            // In line with the big jump, and with the loop.
            Start::Stunts => (480.0, 620.0, 0.0),
            Start::Loop => (2100.0, 1059.0, PI + 0.1274),
            // On the canyon's way down from the hill.
            Start::Canyon => (2790.0, 2020.0, -0.847),
            // On the ring road: into the town, by the wreck, by the mine.
            Start::Town => (3600.0, 3130.0, 1.77),
            Start::Wreck => (1150.0, 3400.0, -2.2),
            Start::Mine => (2400.0, 3500.0, FRAC_PI_2),
        };
        let at = vec2(x, y);
        (at.at_height(basin::ground(at)), Turn3::about_z(heading))
    }

    /// Where vehicle `index` parks when another is the one that starts.
    pub fn parked(self, index: usize) -> (Vec3, Turn3) {
        if self.map() == Map::Course {
            return (vec3(200.0, 80.0 + 40.0 * index as f32, 0.0), Turn3::NONE);
        }
        // Behind it, in a row across.
        let (from, turn) = self.place();
        let ahead = turn.apply(vec3(1.0, 0.0, 0.0)).ground();
        let across = vec2(-ahead.y, ahead.x) * (index as f32 * 40.0 - 60.0);
        let at = from.ground() - ahead * 45.0 + across;
        (at.at_height(basin::ground(at)), turn)
    }
}

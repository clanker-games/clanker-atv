//! Picking a map. A player opens the picker with the `map` action, chooses a land
//! and confirms. Alone they go there at once. In a match it is a wish, shown to
//! the others, and all go together once more than half of who rides want the same.
//!
//! It is all in the state and done by the players' buttons alone, so a rollback
//! match steps it again like the rest. A land's physics is made once and copied,
//! since a step that goes there may be made again.

use std::sync::OnceLock;

use engine::prelude::*;
use physics::prelude::*;
use serde::{Deserialize, Serialize};

use crate::challenges::{fades, middle};
use crate::seat::touched;
use crate::{
    CANVAS_SIZE, Event, HUD_INK, MAP, SEATS, Start, World, asks_up, basin, bmx, course, garage,
};

/// The lands there are.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Map {
    Course,
    Basin,
    Bmx,
}

impl Map {
    /// Those a player may pick, in the picker's order.
    pub const PICKS: [Map; 2] = [Map::Basin, Map::Bmx];

    pub const fn name(self) -> &'static str {
        match self {
            Map::Course => "TEST COURSE",
            Map::Basin => "DESERT BASIN",
            Map::Bmx => "BMX TRACK",
        }
    }

    /// What it is, in a few words.
    const fn says(self) -> &'static str {
        match self {
            Map::Course => "flat ground to test on",
            Map::Basin => "the open world: runs, leaps and cans",
            Map::Bmx => "a tight lap of jumps and banked turns",
        }
    }

    /// Where a player who goes there starts.
    const fn start(self) -> Start {
        match self {
            Map::Course => Start::Flat,
            Map::Basin => Start::Middle,
            Map::Bmx => Start::Bmx,
        }
    }

    /// The one `by` places on among those to pick.
    fn along(self, by: usize) -> Map {
        let at = Map::PICKS.iter().position(|map| *map == self).unwrap_or(0);
        Map::PICKS[(at + by) % Map::PICKS.len()]
    }

    /// How high the ground is at a place of it, and `None` off it.
    pub fn ground(self, at: Vec2) -> Option<f32> {
        let course = Rect::new(-40.0, -40.0, course::COURSE.x + 80.0, course::COURSE.y + 80.0);
        match self {
            Map::Course => course.contains(at).then_some(0.0),
            Map::Basin => basin::land().height_at(at.x, at.y),
            Map::Bmx => bmx::height_at(at),
        }
    }

    /// Its physics with no vehicle in it, made the first time it is asked for.
    pub(crate) fn physics(self, gravity: f32) -> Physics3 {
        static MADE: [OnceLock<Physics3>; 3] = [const { OnceLock::new() }; 3];
        let mut physics = (MADE[self as usize].get_or_init(|| {
            let mut physics = Physics3::new(garage::METER, Vec3::ZERO);
            match self {
                Map::Course => course::build(&mut physics),
                Map::Basin => basin::build(&mut physics),
                Map::Bmx => bmx::build(&mut physics),
            }
            // One step, so the first frame's rays see it.
            physics.step();
            physics
        }))
        .clone();
        physics.set_gravity(vec3(0.0, 0.0, -gravity));
        physics
    }
}

/// How long a wish to go somewhere stands, and how long the name of the land one
/// came to does, in steps.
const WISH: u32 = 60 * 30;
const NAMED: u32 = 150;

/// One player's part in it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Choice {
    /// The land shown in their picker, while it is open.
    pub open: Option<Map>,
    /// Where they want to go, and for how many steps more.
    pub wants: Option<(Map, u32)>,
    /// Whether the buttons they closed it with are still held: they drive nothing.
    pub shut: bool,
    /// What they held in the last step.
    prev: Input,
}

/// Everyone's, by seat.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Travel {
    pub seats: Vec<Choice>,
    /// Steps left of the name of the land they came to.
    pub named: u32,
}

impl Travel {
    pub fn new() -> Travel {
        Travel { seats: vec![Choice::default(); SEATS], named: 0 }
    }
}

impl Default for Travel {
    fn default() -> Self {
        Travel::new()
    }
}

impl World {
    /// Reads every seat's picker, and goes where more than half want to. The inputs
    /// the vehicles are driven by: none of who has theirs open.
    pub(crate) fn pick_maps(&mut self, inputs: &[Input; SEATS], events: &mut Vec<Event>) -> [Input; SEATS] {
        let mut driven = *inputs;
        self.travel.named = self.travel.named.saturating_sub(1);
        let here = self.start.map();
        // What another wants is what a picker opens on.
        let wished = self.travel.seats.iter().find_map(|choice| choice.wants).map(|(map, _)| map);
        for (seat, input) in inputs.iter().enumerate() {
            let choice = &mut self.travel.seats[seat];
            let Some(player) = self.seats[seat].as_mut().filter(|_| !input.away) else {
                *choice = Choice { prev: *input, ..Choice::default() };
                continue;
            };
            let pressed = input.newly_pressed(&choice.prev);
            choice.prev = *input;
            choice.wants = choice.wants.and_then(|(map, left)| Some((map, left.checked_sub(1)?)));
            match choice.open {
                None if pressed.held(MAP) => {
                    choice.open = Some(wished.unwrap_or(here.along(1)));
                    // Who picks a land plays.
                    player.ridden = true;
                }
                None => {}
                Some(map) if pressed.a || pressed.start => {
                    choice.wants = (map != here).then_some((map, WISH));
                    (choice.open, choice.shut) = (None, true);
                }
                Some(_) if asks_up(&pressed) || pressed.held(MAP) => {
                    (choice.open, choice.shut) = (None, true);
                }
                Some(map) if pressed.right || pressed.down => choice.open = Some(map.along(1)),
                Some(map) if pressed.left || pressed.up => {
                    choice.open = Some(map.along(Map::PICKS.len() - 1));
                }
                Some(_) => {}
            }
            choice.shut &= touched(input);
            if choice.open.is_some() || choice.shut {
                driven[seat] = Input::NONE;
            }
        }
        let goes = Map::PICKS.into_iter().find(|&map| {
            let (want, ride) = self.wishes(map);
            want * 2 > ride
        });
        if let Some(map) = goes {
            self.travel_to(map);
            events.push(Event::Travelled { map });
        }
        driven
    }

    /// How many want to go to a land, and how many ride.
    pub fn wishes(&self, map: Map) -> (usize, usize) {
        let rides = |seat: &usize| self.seat(*seat).is_some_and(|player| player.ridden);
        let want = (0..SEATS)
            .filter(rides)
            .filter(|&seat| self.travel.seats[seat].wants.is_some_and(|(to, _)| to == map))
            .count();
        (want, (0..SEATS).filter(rides).count())
    }

    /// Everyone to a land, each in the vehicle they have. What they found and their best
    /// times stay theirs.
    fn travel_to(&mut self, map: Map) {
        self.start = if self.tuning.start.map() == map { self.tuning.start } else { map.start() };
        self.physics = map.physics(self.tuning.gravity);
        self.set_down();
        self.challenges.leave();
        for choice in &mut self.travel.seats {
            // What is held as they go drives nothing until it is let go.
            (choice.open, choice.wants, choice.shut) = (None, None, true);
        }
        self.travel.named = NAMED;
    }

    /// What the buttons do in a seat's picker, while it is open.
    pub(crate) fn map_hints(&self, seat: usize) -> Option<Vec<Hint>> {
        self.travel.seats.get(seat)?.open?;
        Some(vec![
            Hint::key("<>", "choose"),
            Hint::key(buttons::A, "go"),
            Hint::key("{slide}", "stay"),
        ])
    }

    /// A seat's picker, or what the players want, or the name of the land they came to.
    pub(crate) fn draw_travel(&self, seat: usize, d: &mut DrawList) {
        const PANEL: Rect = Rect::new(140.0, 118.0, 360.0, 96.0);
        const DARK: Color = Color::rgba(30, 20, 30, 215);
        const GOLD: Color = Color::hex(0xff_d2_4a);
        if self.seat(seat).is_none() {
            return;
        }
        let choice = &self.travel.seats[seat];
        if let Some(map) = choice.open {
            d.rect(PANEL, DARK).tag("map", 0);
            let line = |d: &mut DrawList, y: f32, scale: u32, text: &str, color: Color| {
                let long = text.len() as f32 * 8.0 * scale as f32;
                let x = ((CANVAS_SIZE.0 as f32 - long) / 2.0).floor();
                d.text_scaled(vec2(x, y), text, scale, color).tag("map", 0);
            };
            line(d, PANEL.y + 10.0, 1, "PICK A MAP", HUD_INK);
            line(d, PANEL.y + 30.0, 2, &format!("< {} >", map.name()), GOLD);
            line(d, PANEL.y + 54.0, 1, map.says(), HUD_INK);
            let ride = self.wishes(map).1;
            let last = if map == self.start.map() {
                "you are here".to_string()
            } else if ride > 1 {
                format!("goes when {} of {ride} riders want it", ride / 2 + 1)
            } else {
                "you go at once".to_string()
            };
            line(d, PANEL.y + 74.0, 1, &last, HUD_INK);
            return;
        }
        // The first that anyone wants to go to.
        let wished = (0..SEATS).find_map(|other| Some((other, self.travel.seats[other].wants?.0)));
        if let Some((other, map)) = wished {
            let (want, ride) = self.wishes(map);
            let mine = choice.wants.is_some_and(|(to, _)| to == map);
            let said = if mine {
                format!("{}: {want} of {ride} want it", map.name())
            } else {
                format!("P{} wants {}, {{map}} to join", other + 1, map.name())
            };
            middle(d, 44.0, 1, &said, GOLD);
        } else if self.travel.named > 0 {
            middle(d, 110.0, 3, self.start.map().name(), fades(GOLD, NAMED - self.travel.named, NAMED));
        }
    }
}

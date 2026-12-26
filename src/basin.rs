//! The basin: the desert the game is played in, 480 meters a side with walls of
//! rock round it. A tower on a hill in the middle, a ring road, and out along it
//! the stunt park, the canyon, the town, the mine and the wreck.
//!
//! `shape` is its ground. Here is what stands on it: one list, `THINGS`, which
//! is drawn, is solid, and has the ground under it made level.

use std::f32::consts::{FRAC_PI_2, PI};
use std::sync::OnceLock;

use engine::assets::{Assets, Land};
use engine::prelude::*;
use physics::prelude::*;

use crate::World;

pub mod cover;
pub mod hills;
pub mod scatter;
pub mod shade;
pub mod shape;

/// The land's size a side, from (0, 0).
pub const BASIN: f32 = (shape::CELL * shape::CELLS) as f32;
pub const MIDDLE: Vec2 = vec2(BASIN / 2.0, BASIN / 2.0);

/// The ids of the basin's bodies: its ground, then a body a thing.
pub const GROUND: u32 = 10;
pub const FIRST_THING: u32 = 11;

/// How far off the ground is drawn whole, with half its corners, and at all.
const REACHES: [f32; 3] = [700.0, 1500.0, 3600.0];

/// What a thing is to what drives into it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Solid {
    /// Its own triangles, for what is driven on, through or under.
    Exact,
    /// The hull round it, which costs the state little.
    Hull,
}

/// One thing that stands on the land.
#[derive(Clone, Copy, Debug)]
pub struct Thing {
    /// Its solid in the assets.
    pub name: &'static str,
    pub at: Vec2,
    pub turn: f32,
    pub solid: Solid,
    /// How far round it the ground is level.
    pub level: f32,
}

const fn exact(name: &'static str, x: f32, y: f32, turn: f32, level: f32) -> Thing {
    Thing { name, at: vec2(x, y), turn, solid: Solid::Exact, level }
}

const fn hull(name: &'static str, x: f32, y: f32, turn: f32, level: f32) -> Thing {
    Thing { name, at: vec2(x, y), turn, solid: Solid::Hull, level }
}

/// Everything that stands in the basin, in the order of its bodies' ids.
pub const THINGS: &[Thing] = &[
    // The middle.
    hull("radio_tower", MIDDLE.x, MIDDLE.y, 0.0, 60.0),
    // The stunt park, in the north-west. The big jump goes east and the loop west.
    exact("big_ramp", 1250.0, 620.0, 0.0, 300.0),
    exact("landing", 1970.0, 620.0, 0.0, 300.0),
    exact("loop", 1050.0, 900.0, PI, 220.0),
    exact("quarter_pipe", 640.0, 1010.0, PI, 150.0),
    exact("tabletop", 2230.0, 860.0, 0.0, 200.0),
    // The canyon, in the north-east.
    exact("bridge", 3375.0, 1375.0, PI / 4.0, 190.0),
    exact("rock_arch", 2820.0, 575.0, 0.0, 170.0),
    hull("hoodoo", 3420.0, 1060.0, 0.4, 50.0),
    hull("hoodoo", 3700.0, 1350.0, 2.0, 50.0),
    hull("hoodoo", 3040.0, 1420.0, 4.0, 50.0),
    // The town, in the south-east, its street from north to south.
    hull("billboard", 3870.0, 3010.0, -FRAC_PI_2, 90.0),
    exact("shack", 3420.0, 3150.0, 0.0, 70.0),
    hull("diner", 3440.0, 3330.0, 0.0, 110.0),
    exact("gas_canopy", 3690.0, 3300.0, FRAC_PI_2, 80.0),
    hull("gas_pump", 3690.0, 3270.0, 0.0, 10.0),
    hull("gas_pump", 3690.0, 3330.0, 0.0, 10.0),
    exact("water_tower", 3440.0, 3540.0, 0.0, 50.0),
    exact("dinosaur", 3730.0, 3600.0, -FRAC_PI_2, 170.0),
    exact("container", 3300.0, 3460.0, FRAC_PI_2, 70.0),
    exact("bus", 3370.0, 3620.0, 0.5, 70.0),
    hull("camper", 3850.0, 3420.0, 2.4, 40.0),
    // The wreck and the bones, in the south-west.
    exact("plane_wreck", 1300.0, 3060.0, 0.6, 170.0),
    exact("plane_tail", 1080.0, 2820.0, 1.1, 80.0),
    exact("plane_wing", 1660.0, 2880.0, 0.3, 160.0),
    exact("ribs", 1690.0, 3290.0, -0.4, 110.0),
    hull("skull", 1840.0, 3227.0, -0.4, 60.0),
    // The mine, in the south.
    exact("mine_tower", 2240.0, 4080.0, 0.0, 80.0),
    hull("mine_cart", 2330.0, 4130.0, 0.5, 15.0),
    hull("silo", 2520.0, 4130.0, 0.0, 50.0),
    hull("pumpjack", 1980.0, 3930.0, 0.3, 60.0),
    hull("pumpjack", 2700.0, 3950.0, 2.9, 60.0),
    // The gates of the runs, `challenges::RUNS`, in their order.
    exact("start_gate", 4000.0, 2862.0, -FRAC_PI_2, 35.0),
    exact("start_gate", 2790.0, 2020.0, -0.847, 35.0),
    exact("start_gate", 610.0, 3130.0, FRAC_PI_2, 35.0),
    exact("start_gate", 2800.0, 4070.0, 0.0, 35.0),
    exact("start_gate", 640.0, 1240.0, FRAC_PI_2, 35.0),
    exact("start_gate", 1904.0, 1125.0, -0.28, 90.0),
];

fn assets() -> &'static Assets {
    match Assets::of::<World>() {
        Ok(assets) => assets,
        Err(errors) => panic!("{errors}"),
    }
}

/// The land of the assets.
pub fn land() -> &'static Land {
    static LAND: OnceLock<&'static Land> = OnceLock::new();
    LAND.get_or_init(|| match assets().land("basin") {
        Some(land) => land,
        None => panic!("the assets have no land `basin`"),
    })
}

/// How high the ground is at a place, and 0 off the land.
pub fn ground(at: Vec2) -> f32 {
    land().height_at(at.x, at.y).unwrap_or(0.0)
}

/// Whether a place is within the loop's own ground, or above that.
pub fn at_loop(pos: Vec3) -> bool {
    /// Half its length and its width, without its way in and out.
    const HALF: Vec2 = vec2(75.0, 65.0);
    (THINGS.iter().filter(|thing| thing.name == "loop")).any(|thing| {
        let off = Turn3::about_z(-thing.turn).apply(pos - thing.at.at_height(0.0));
        off.x.abs() < HALF.x && off.y.abs() < HALF.y
    })
}

impl Thing {
    /// Where its solid's origin is.
    pub fn pos(&self) -> Vec3 {
        // The bridge hangs from its ends over the canyon.
        self.pos_on(land())
    }

    /// Where it is on a land that is not in the assets yet.
    pub fn pos_on(&self, land: &Land) -> Vec3 {
        let high = land.height_at(self.at.x, self.at.y).unwrap_or(0.0);
        self.at.at_height(if self.name == "bridge" { 0.0 } else { high })
    }
}

/// Puts the basin in the physics: its ground, and a fixed body a thing.
pub fn build(physics: &mut Physics3) {
    let assets = assets();
    physics.add(GROUND, NewBody3::fixed(Shape3::land(land()), Vec3::ZERO));
    for (id, thing) in (FIRST_THING..).zip(THINGS) {
        let shape = match thing.solid {
            Solid::Exact => Shape3::mesh_of(assets, thing.name, 1.0),
            Solid::Hull => Shape3::hull_of(assets, thing.name, 1.0),
        };
        let turn = Turn3::about_z(thing.turn);
        physics.add(id, NewBody3::fixed(shape, thing.pos()).turn(turn));
    }
    cover::build(physics);
}

/// The solids of each piece's trim, by the piece's number: on the land drawn whole, and
/// on its two coarser meshes.
fn trim() -> &'static [[Vec<&'static str>; 3]] {
    static TRIM: OnceLock<Vec<[Vec<&'static str>; 3]>> = OnceLock::new();
    TRIM.get_or_init(|| {
        let mut all = vec![[Vec::new(), Vec::new(), Vec::new()]; land().pieces().count()];
        for mesh in assets().meshes() {
            let mut parts = mesh.name().split('_');
            if parts.next() != Some("trim") {
                continue;
            }
            let (level, piece) = match parts.next() {
                Some("far0") => (1, parts.next()),
                Some("far1") => (2, parts.next()),
                other => (0, other),
            };
            if let Some(piece) = piece.and_then(|text| text.parse::<usize>().ok()) {
                all[piece][level].push(mesh.name());
            }
        }
        all
    })
}

/// How far a pumpjack's beam rocks, in radians, and how many steps it takes there and back.
const ROCKS: f32 = 0.32;
const ROCKING: u32 = 270;

/// Draws it as seen from `eye`, `clock` steps after the start.
pub fn draw(d: &mut DrawList, eye: Vec3, clock: u32) {
    draw_within(d, eye, clock, REACHES);
    scatter::draw(d, eye);
    cover::draw(d, eye, cover::REACH);
}

/// Draws all of it whole, but for what is too small to see from far over it: a map.
pub fn draw_whole(d: &mut DrawList) {
    draw_within(d, MIDDLE.at_height(0.0), 0, [BASIN; 3]);
    cover::draw(d, MIDDLE.at_height(0.0), BASIN);
}

fn draw_within(d: &mut DrawList, eye: Vec3, clock: u32, reaches: [f32; 3]) {
    land().draw_far(d, Vec3::ZERO, eye, reaches);
    // Each piece's trim is the one of the mesh the land drew it with, by the same distance.
    let mut drawn = vec![false; trim().len()];
    for (level, reach) in reaches.into_iter().enumerate() {
        for piece in land().pieces_near(eye.x, eye.y, reach) {
            if std::mem::replace(&mut drawn[piece.index as usize], true) {
                continue;
            }
            for name in &trim()[piece.index as usize][level] {
                d.solid(name, piece.at).no_shadow().tag("trim", piece.index);
            }
        }
    }
    for (id, thing) in (FIRST_THING..).zip(THINGS) {
        d.solid(thing.name, thing.pos()).turn(thing.turn).tag("thing", id);
        if thing.name == "pumpjack" {
            let beam = thing.pos() + vec3(0.0, 0.0, 70.0);
            // Each in a time of its own.
            let share = ((clock + id * 97) % ROCKING) as f32 / ROCKING as f32;
            let rocks = trig::sin(share * std::f32::consts::TAU) * ROCKS;
            let turn = Turn3::about_z(thing.turn) * Turn3::about(vec3(0.0, 1.0, 0.0), rocks);
            d.solid("pumpjack_beam", beam).orient(turn).tag("thing", id);
        }
    }
}

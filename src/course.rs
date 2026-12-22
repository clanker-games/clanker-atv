//! The test course, until there is a land: flat ground with walls round it, a
//! row of bumps, a jump with a table, and a side slope. Each thing is one block,
//! which is its body in the physics and its drawing both.

use engine::prelude::*;
use physics::prelude::*;
use serde::{Deserialize, Serialize};

/// The ground's size, from (0, 0), its top at height 0.
pub const COURSE: Vec2 = vec2(4000.0, 3000.0);

/// The ids of the vehicles' bodies are 0 to 3 and the course's go on from here.
pub const FIRST_BLOCK: u32 = 10;

const DIRT: Color = Color::hex(0xb0_85_58);
const DIRT_DARK: Color = Color::hex(0xa6_7c_51);
const PACKED: Color = Color::hex(0xc4_96_5e);
const WALL: Color = Color::hex(0x7d_6a_5c);

/// The bumps: where the row starts, how many, how far apart, and their sizes.
pub const BUMPS_FROM: f32 = 600.0;
pub const BUMPS: u32 = 12;
pub const BUMP_GAP: f32 = 80.0;
pub const BUMP_LENGTH: f32 = 28.0;
pub const BUMP_HEIGHT: f32 = 2.4;

/// The jump: a curve up from the ground to its lip, in slabs, flat across, and down again.
pub const JUMP_FROM: f32 = 800.0;
pub const JUMP_LIP: f32 = 1040.0;
pub const JUMP_EDGE: f32 = 1230.0;
pub const JUMP_TO: f32 = 1430.0;
pub const JUMP_HEIGHT: f32 = 34.0;

/// The side slope: its ends along x, its low and high edges along y, and how
/// high the high edge is.
pub const SLOPE_X: (f32, f32) = (500.0, 2100.0);
pub const SLOPE_Y: (f32, f32) = (2200.0, 2500.0);
pub const SLOPE_HEIGHT: f32 = 100.0;

/// Where the driven vehicle starts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Start {
    Flat,
    Bumps,
    Jump,
    Slope,
}

impl Start {
    pub const ALL: [Start; 4] = [Start::Flat, Start::Bumps, Start::Jump, Start::Slope];

    /// The ground it starts on and how it is turned there, facing +x.
    pub fn place(self) -> (Vec3, Turn3) {
        match self {
            Start::Flat => (vec3(200.0, 300.0, 0.0), Turn3::NONE),
            Start::Bumps => (vec3(200.0, 1600.0, 0.0), Turn3::NONE),
            Start::Jump => (vec3(200.0, 1900.0, 0.0), Turn3::NONE),
            Start::Slope => {
                let y = (SLOPE_Y.0 + SLOPE_Y.1) / 2.0;
                (vec3(620.0, y, SLOPE_HEIGHT / 2.0), slope_turn())
            }
        }
    }
}

/// One thing of the course.
pub struct Block {
    pub kind: &'static str,
    pub center: Vec3,
    pub size: Vec3,
    pub turn: Turn3,
    pub color: Color,
}

fn slope_turn() -> Turn3 {
    let rise = trig::atan2(SLOPE_HEIGHT, SLOPE_Y.1 - SLOPE_Y.0);
    Turn3::about(vec3(1.0, 0.0, 0.0), rise)
}

/// A slab whose top goes along x from one height to another, `wide` about `y`.
fn slab(kind: &'static str, from: Vec2, to: Vec2, y: f32, wide: f32, color: Color) -> Block {
    const THICK: f32 = 12.0;
    let run = to - from;
    let turn = Turn3::about(vec3(0.0, 1.0, 0.0), -trig::atan2(run.y, run.x));
    let middle = (from + to) * 0.5;
    let down = turn.apply(vec3(0.0, 0.0, -THICK / 2.0));
    Block {
        kind,
        center: vec3(middle.x, y, middle.y) + down,
        size: vec3(run.length(), wide, THICK),
        turn,
        color,
    }
}

fn level(kind: &'static str, center: Vec3, size: Vec3, color: Color) -> Block {
    Block { kind, center, size, turn: Turn3::NONE, color }
}

/// Everything of the course, in the order of its bodies' ids.
pub fn blocks() -> Vec<Block> {
    let middle = COURSE * 0.5;
    let mut blocks = vec![level(
        "ground",
        middle.at_height(-20.0),
        vec3(COURSE.x, COURSE.y, 40.0),
        DIRT,
    )];
    for (x, y, wide, deep) in [
        (middle.x, -20.0, COURSE.x + 80.0, 40.0),
        (middle.x, COURSE.y + 20.0, COURSE.x + 80.0, 40.0),
        (-20.0, middle.y, 40.0, COURSE.y),
        (COURSE.x + 20.0, middle.y, 40.0, COURSE.y),
    ] {
        blocks.push(level("wall", vec3(x, y, 0.0), vec3(wide, deep, 60.0), WALL));
    }

    let y = Start::Bumps.place().0.y;
    for bump in 0..BUMPS {
        let from = vec2(BUMPS_FROM + bump as f32 * BUMP_GAP, 0.0);
        let top = from + vec2(BUMP_LENGTH / 2.0, BUMP_HEIGHT);
        let to = from + vec2(BUMP_LENGTH, 0.0);
        blocks.push(slab("bump", from, top, y, 140.0, PACKED));
        blocks.push(slab("bump", top, to, y, 140.0, PACKED));
    }

    let y = Start::Jump.place().0.y;
    let (lip, edge) = (vec2(JUMP_LIP, JUMP_HEIGHT), vec2(JUMP_EDGE, JUMP_HEIGHT));
    const CURVE: u32 = 6;
    let curve = |part: u32| {
        let part = part as f32 / CURVE as f32;
        vec2(JUMP_FROM + (JUMP_LIP - JUMP_FROM) * part, JUMP_HEIGHT * part * part)
    };
    for part in 0..CURVE {
        blocks.push(slab("jump", curve(part), curve(part + 1), y, 160.0, PACKED));
    }
    blocks.push(slab("jump", lip, edge, y, 160.0, PACKED));
    blocks.push(slab("jump", edge, vec2(JUMP_TO, 0.0), y, 160.0, PACKED));

    let turn = slope_turn();
    let run = vec2(SLOPE_Y.1 - SLOPE_Y.0, SLOPE_HEIGHT);
    let top = vec3(
        (SLOPE_X.0 + SLOPE_X.1) / 2.0,
        (SLOPE_Y.0 + SLOPE_Y.1) / 2.0,
        SLOPE_HEIGHT / 2.0,
    );
    blocks.push(Block {
        kind: "slope",
        center: top + turn.apply(vec3(0.0, 0.0, -6.0)),
        size: vec3(SLOPE_X.1 - SLOPE_X.0, run.length(), 12.0),
        turn,
        color: PACKED,
    });
    blocks
}

/// Puts the course in the physics, a fixed body a block.
pub fn build(physics: &mut Physics3) {
    for (index, block) in blocks().into_iter().enumerate() {
        physics.add(
            FIRST_BLOCK + index as u32,
            NewBody3::fixed(Shape3::Box { size: block.size }, block.center).turn(block.turn),
        );
    }
}

/// Draws it as seen from `eye`. The ground near the eye is laid with squares of
/// a second shade, so speed shows.
pub fn draw(d: &mut DrawList, eye: Vec3) {
    const SQUARE: f32 = 100.0;
    const REACH: f32 = 1200.0;
    for (index, block) in blocks().iter().enumerate() {
        d.block(block.center, block.size, block.color)
            .orient(block.turn)
            .tag(block.kind, FIRST_BLOCK + index as u32);
    }
    for row in 0..(COURSE.y / SQUARE) as u32 {
        for column in 0..(COURSE.x / SQUARE) as u32 {
            let corner = vec2(column as f32, row as f32) * SQUARE;
            let center = corner + vec2(SQUARE / 2.0, SQUARE / 2.0);
            if (row + column) % 2 == 0 && center.distance(eye.ground()) < REACH {
                d.block(center.at_height(-0.9), vec3(SQUARE, SQUARE, 2.0), DIRT_DARK)
                    .no_shadow()
                    .tag("ground", FIRST_BLOCK);
            }
        }
    }
}

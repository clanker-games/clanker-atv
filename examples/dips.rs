//! Draws the basin as a driver sees it, over small dips and rises, on every side of the sun:
//! `cargo run -q --release --example dips -- NAME` draws `VIEWS` to `out/dips/NAME`, to set
//! beside those of another name after a change to `src/basin/shade.rs`. `tests/dips.rs`
//! measures the same.

use std::path::Path;

use atv::garage::{self, Stance};
use atv::{GRADE, LIGHT, TINT, Tuning, World, basin};
use engine::assets::Assets;
use engine::prelude::*;

/// Places a driver comes by, and the way they go: over small ground, with it on every side
/// of the sun.
const VIEWS: [(&str, f32, f32, f32); 14] = [
    ("dirt_track", 4060.0, 2780.0, -1.57),
    ("spoke", 2000.0, 2400.0, std::f32::consts::PI),
    ("open_east", 1500.0, 2450.0, 0.0),
    ("open_sun", 1700.0, 2700.0, 2.53),
    ("open_away", 1250.0, 2000.0, -0.61),
    ("dunes", 1000.0, 3650.0, 0.9),
    ("dunes_back", 1450.0, 4000.0, -2.2),
    ("south", 3050.0, 4150.0, 3.0),
    ("east", 4060.0, 2100.0, 1.7),
    ("north", 1700.0, 1330.0, -1.9),
    ("stunts", 760.0, 740.0, 0.0),
    ("track", 4050.0, 2900.0, -1.2),
    ("ring", 1010.0, 2000.0, 1.6),
    ("canyon", 3100.0, 1900.0, -0.8),
];

/// What the first seat sees, with no HUD.
fn driven(world: &World) -> DrawList {
    draw(world.camera_of(0), |d| {
        let (ride, body) = (world.ride(), world.body());
        let posing = Default::default();
        let wheels = &ride.poses();
        let stance = Stance {
            pos: body.pos,
            turn: body.turn,
            wheels,
            lean: ride.lean,
            posing,
            ridden: true,
        };
        garage::draw_vehicle(d, ride.vehicle(), 0, &stance, 0);
    })
}

fn draw(camera: Camera3, more: impl Fn(&mut DrawList)) -> DrawList {
    let horizon = Tuning::default().bg_color;
    let mut d = DrawList::new();
    d.clear(horizon);
    (d.scene(camera)
        .light(LIGHT)
        .soft()
        .baked(basin::shade::STEPS)
        .tint(TINT.0, TINT.1))
    .haze(horizon, 900.0, 3800.0)
    .sky(Color::hex(0x6f_a8_dc), horizon)
    .shadows(220.0);
    basin::draw(&mut d, camera.from, 0);
    more(&mut d);
    d.end_scene();
    d.finish().graded(GRADE);
    d
}

fn main() {
    let assets = Assets::of::<World>().unwrap_or_else(|errors| panic!("{errors}"));
    let name = std::env::args().nth(1).unwrap_or_else(|| "now".to_string());
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("out/dips")
        .join(name);
    std::fs::create_dir_all(&folder).unwrap_or_else(|error| panic!("{error}"));
    for (view, x, y, way) in VIEWS {
        let mut world = World::new(1, Tuning::default());
        let place = vec2(x, y).at_height(basin::ground(vec2(x, y)) + 8.0);
        world.physics.place(0, place, Turn3::about_z(way));
        if let Some(player) = world.seats[0].as_mut() {
            (player.view, player.view_z) = (way, place.z);
        }
        let picture = engine::rasterize_at(&driven(&world), assets, (1280, 720), Overlay::Off);
        let file = folder.join(format!("{view}.png"));
        picture
            .write_png(&file, 1)
            .unwrap_or_else(|error| panic!("{error}"));
    }
    println!("{}", folder.display());
}

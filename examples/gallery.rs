//! Draws the models to `out/gallery/`, for looking at them alone:
//! `cargo run -q --example gallery`, or with the names of the pictures wanted.
//! `line` is every vehicle and paint, `NAME` one vehicle from four sides,
//! `springs` the suspension pressed, at rest and hanging, `scenery` the land's things, `small`
//! the small ones close by, and `land` how it might look in play.

use atv::World;
use atv::garage::{PAINTS, Stance, VEHICLES, Vehicle, WheelPose, draw_vehicle};
use engine::assets::Assets;
use engine::prelude::*;

const SIZE: (u32, u32) = (1280, 720);
const LIGHT: Vec3 = vec3(-0.55, 0.5, 0.95);

fn open(d: &mut DrawList, middle: Vec3, from: Vec3, angle: f32, reach: f32) {
    d.scene(Camera3::look(middle + from, middle).angle(angle))
        .light(LIGHT)
        .shadows(reach)
        .soft()
        .tint(Color::rgba(255, 206, 140, 44), Color::rgba(64, 86, 170, 64))
        .sky(Color::hex(0x5b_9b_d0), Color::hex(0xe8_d3_ae));
}

fn floor(d: &mut DrawList, middle: Vec3) {
    d.block(
        vec3(middle.x, middle.y, -1.0),
        vec3(900.0, 900.0, 2.0),
        Color::hex(0xcf_9b_62),
    );
}

fn put(
    d: &mut DrawList,
    vehicle: &Vehicle,
    paint: usize,
    at: Vec2,
    heading: f32,
    poses: &[WheelPose],
    lean: Vec2,
) {
    let stance = Stance {
        pos: at.at_height(vehicle.stands()),
        turn: Turn3::about_z(heading),
        wheels: poses,
        lean,
        ridden: true,
    };
    draw_vehicle(d, vehicle, paint, &stance, paint as u32);
}

/// Every wheel the same: how far up, steered if it steers, and rolled.
fn poses(vehicle: &Vehicle, lift: f32, steer: f32) -> Vec<WheelPose> {
    (vehicle.wheels.iter())
        .map(|wheel| WheelPose {
            lift,
            steer: if wheel.steers { steer } else { 0.0 },
            roll: 0.4,
        })
        .collect()
}

fn line(d: &mut DrawList) {
    let middle = vec3(0.0, 10.0, 6.0);
    open(d, middle, vec3(95.0, 165.0, 95.0), 0.5, 160.0);
    floor(d, middle);
    for (row, vehicle) in VEHICLES.iter().enumerate() {
        for paint in 0..PAINTS.len() {
            let at = vec2(
                row as f32 * 42.0 - 62.0 + if row == 3 { 14.0 } else { 0.0 },
                paint as f32 * 30.0 - 85.0,
            );
            put(
                d,
                vehicle,
                paint,
                at,
                0.35,
                &poses(vehicle, 0.0, 0.25),
                Vec2::ZERO,
            );
        }
    }
}

fn sides(d: &mut DrawList, vehicle: &Vehicle, paint: usize) {
    let long = vehicle.chassis.x;
    let middle = vec3(0.0, 0.0, 4.0);
    open(
        d,
        middle,
        vec3(long * 0.1, long * 3.4, long * 1.9),
        0.62,
        long * 4.0,
    );
    floor(d, middle);
    for (index, heading) in [0.0, 0.7, 2.4, -1.57].into_iter().enumerate() {
        let at = vec2(
            (index % 2) as f32 * long * 2.0 - long,
            (index / 2) as f32 * long * 1.5 - long * 0.7,
        );
        put(
            d,
            vehicle,
            paint,
            at,
            heading,
            &poses(vehicle, 0.0, if index == 1 { 0.4 } else { 0.0 }),
            Vec2::ZERO,
        );
    }
}

fn springs(d: &mut DrawList) {
    let middle = vec3(0.0, 0.0, 5.0);
    open(d, middle, vec3(150.0, 60.0, 34.0), 0.52, 130.0);
    floor(d, middle);
    for (row, vehicle) in VEHICLES.iter().enumerate() {
        for (column, lift) in [vehicle.bump, 0.0, -vehicle.droop].into_iter().enumerate() {
            let at = vec2(45.0 - row as f32 * 38.0, column as f32 * 34.0 - 34.0);
            let lean = vec2(lift / vehicle.bump, column as f32 - 1.0);
            let mut wheels = poses(vehicle, lift, 0.0);
            // The body sits by its lift, so the wheels stay on the ground.
            for pose in &mut wheels {
                pose.steer = 0.0;
            }
            let stance = Stance {
                pos: at.at_height(vehicle.stands() - lift),
                turn: Turn3::NONE,
                wheels: &wheels,
                lean,
                ridden: true,
            };
            draw_vehicle(d, vehicle, column, &stance, column as u32);
        }
    }
}

fn scenery(d: &mut DrawList) {
    let middle = vec3(10.0, 10.0, 20.0);
    open(d, middle, vec3(40.0, 330.0, 170.0), 0.75, 320.0);
    floor(d, middle);
    d.solid("mesa", vec3(200.0, -1300.0, 0.0));
    d.solid("mesa", vec3(-900.0, -1700.0, 0.0)).turn(2.0);
    let mut x = -190.0;
    for (name, wide) in [
        ("water_tower", 80.0),
        ("shack", 120.0),
        ("windmill", 60.0),
        ("saguaro", 40.0),
        ("joshua", 40.0),
        ("dead_tree", 40.0),
    ] {
        d.solid(name, vec3(x + wide / 2.0, -50.0, 0.0)).turn(0.5);
        if name == "windmill" {
            let turn = Turn3::about_z(0.5);
            d.solid(
                "windmill_wheel",
                vec3(x + wide / 2.0, -50.0, 0.0) + turn.apply(vec3(4.0, 0.0, 100.0)),
            )
            .orient(turn);
        }
        x += wide;
    }
    let mut x = -170.0;
    for (name, wide) in [
        ("kicker", 120.0),
        ("fence", 50.0),
        ("boulder", 50.0),
        ("rock_flat", 34.0),
        ("rock_small", 22.0),
        ("hay", 24.0),
        ("tyre_stack", 18.0),
        ("drum", 16.0),
        ("cone", 14.0),
        ("shrub", 20.0),
        ("barrel_cactus", 16.0),
    ] {
        d.solid(name, vec3(x + wide / 2.0, 70.0, 0.0)).turn(0.4);
        x += wide;
    }
    put(
        d,
        VEHICLES[0],
        0,
        vec2(-60.0, 130.0),
        0.3,
        &poses(VEHICLES[0], 0.0, 0.0),
        Vec2::ZERO,
    );
    put(
        d,
        VEHICLES[3],
        2,
        vec2(60.0, 130.0),
        0.3,
        &poses(VEHICLES[3], 0.0, 0.0),
        Vec2::ZERO,
    );
}

fn small(d: &mut DrawList) {
    let middle = vec3(0.0, 0.0, 12.0);
    open(d, middle, vec3(30.0, 130.0, 60.0), 0.7, 130.0);
    floor(d, middle);
    let mut x = -75.0;
    for name in ["saguaro", "joshua", "dead_tree", "boulder", "hay"] {
        d.solid(name, vec3(x, -24.0, 0.0)).turn(1.2);
        x += 36.0;
    }
    let mut x = -58.0;
    for name in [
        "rock_flat",
        "rock_small",
        "tyre_stack",
        "drum",
        "cone",
        "shrub",
        "barrel_cactus",
    ] {
        d.solid(name, vec3(x, 24.0, 0.0)).turn(0.4);
        x += 19.0;
    }
}

fn land(d: &mut DrawList) {
    let car = vec2(0.0, 0.0);
    d.scene(Camera3::look(
        vec3(-62.0, 16.0, 26.0),
        vec3(40.0, -4.0, 8.0),
    ))
    .light(LIGHT)
    .shadows(260.0)
    .soft()
    .tint(Color::rgba(255, 206, 140, 44), Color::rgba(64, 86, 170, 64))
    .haze(Color::rgba(232, 211, 174, 210), 300.0, 3200.0)
    .sky(Color::hex(0x5b_9b_d0), Color::hex(0xe8_d3_ae));
    d.block(
        vec3(1500.0, 0.0, -1.0),
        vec3(4000.0, 6000.0, 2.0),
        Color::hex(0xcf_9b_62),
    );
    for (x, y, turn) in [
        (1700.0, -900.0, 0.0),
        (2100.0, 700.0, 2.0),
        (2600.0, -200.0, 4.0),
    ] {
        d.solid("mesa", vec3(x, y, 0.0)).turn(turn);
    }
    d.solid("kicker", vec3(190.0, -55.0, 0.0));
    d.solid("water_tower", vec3(420.0, 150.0, 0.0));
    d.solid("shack", vec3(330.0, 190.0, 0.0)).turn(2.6);
    for index in 0..26_u8 {
        let step = f32::from(index);
        let name = [
            "shrub",
            "saguaro",
            "rock_small",
            "joshua",
            "barrel_cactus",
            "boulder",
        ][usize::from(index % 6)];
        let side = if index % 2 == 0 { 1.0 } else { -1.0 };
        d.solid(
            name,
            vec3(
                60.0 + step * 31.0,
                side * (48.0 + (step * 37.0) % 170.0),
                0.0,
            ),
        )
        .turn(step);
    }
    put(
        d,
        VEHICLES[0],
        0,
        car,
        0.0,
        &poses(VEHICLES[0], 0.0, 0.15),
        vec2(0.4, 0.4),
    );
    let tagged = vec2(95.0, 14.0);
    put(
        d,
        VEHICLES[2],
        1,
        tagged,
        -0.4,
        &poses(VEHICLES[2], 0.0, -0.3),
        Vec2::ZERO,
    );
    d.solid("it_sign", tagged.at_height(20.0)).no_shadow();
    put(
        d,
        VEHICLES[1],
        2,
        vec2(70.0, -34.0),
        0.2,
        &poses(VEHICLES[1], 0.0, 0.0),
        Vec2::ZERO,
    );
}

fn main() {
    // The files as they are on disk, so a changed model needs no build.
    let read: Vec<(&str, Vec<u8>)> = (World::ASSETS.iter())
        .map(|file| {
            (
                file.name,
                std::fs::read(format!("assets/{}", file.name))
                    .expect("run it from the game's folder"),
            )
        })
        .collect();
    let files: Vec<AssetFile> = read
        .iter()
        .map(|(name, bytes)| AssetFile { name, bytes })
        .collect();
    let assets = match Assets::load(&files) {
        Ok(assets) => assets,
        Err(errors) => {
            eprintln!("{errors}");
            std::process::exit(1);
        }
    };
    let wanted: Vec<String> = std::env::args().skip(1).collect();
    std::fs::create_dir_all("out/gallery").expect("the folder can be made");
    for name in [
        "line", "quad", "bike", "buggy", "truck", "springs", "scenery", "small", "land",
    ] {
        if !wanted.is_empty() && !wanted.iter().any(|one| one == name) {
            continue;
        }
        let mut d = DrawList::new();
        match name {
            "line" => line(&mut d),
            "springs" => springs(&mut d),
            "scenery" => scenery(&mut d),
            "small" => small(&mut d),
            "land" => land(&mut d),
            _ => {
                let index = VEHICLES
                    .iter()
                    .position(|vehicle| vehicle.name == name)
                    .expect("a vehicle");
                sides(&mut d, VEHICLES[index], index);
            }
        }
        d.end_scene();
        let path = format!("out/gallery/{name}.png");
        rasterize_at(&d, &assets, SIZE, Overlay::Off)
            .write_png(&path, 1)
            .expect("the picture can be written");
        println!("{path}");
    }
}

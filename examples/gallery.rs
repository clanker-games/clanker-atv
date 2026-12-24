//! Draws the models to `out/gallery/`, for looking at them alone:
//! `cargo run -q --example gallery`, or with the names of the pictures wanted.
//! `line` is every vehicle and paint, `NAME` one vehicle from four sides,
//! `springs` the suspension pressed, at rest and hanging, `scenery` the land's things, `small`
//! the small ones close by, `stunts`, `landmarks`, `places` and
//! `plants` the rest of the world's things, and `land` and `park` how it might look
//! in play. `tricks` is each of the rider's tricks, a picture each, on its way out and all
//! the way: the quad behind and the bike in front.

use atv::World;
use atv::garage::{Figure, PAINTS, Posing, Stance, Trick, VEHICLES, Vehicle, WheelPose, draw_vehicle};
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
        posing: Posing::default(),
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
                posing: Posing::default(),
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

/// Solids in their places, each a name, x, y and a turn, seen from `from`.
fn set(
    d: &mut DrawList,
    middle: Vec3,
    from: Vec3,
    angle: f32,
    things: &[(&'static str, f32, f32, f32)],
) {
    open(d, middle, from, angle, 700.0);
    d.block(
        vec3(0.0, 0.0, -1.0),
        vec3(3000.0, 3000.0, 2.0),
        Color::hex(0xcf_9b_62),
    );
    for (name, x, y, turn) in things {
        d.solid(name, vec3(*x, *y, 0.0)).turn(*turn);
    }
    // Something of a known size.
    let near = middle + from * 0.45;
    put(
        d,
        VEHICLES[0],
        0,
        vec2(near.x, near.y),
        0.3,
        &poses(VEHICLES[0], 0.0, 0.0),
        Vec2::ZERO,
    );
}

fn stunts(d: &mut DrawList) {
    let things = [
        ("big_ramp", -380.0, -200.0, 0.0),
        ("landing", 330.0, -200.0, 0.0),
        ("loop", -330.0, 30.0, 0.3),
        ("hoop", -150.0, 30.0, 0.9),
        ("quarter_pipe", -20.0, 30.0, 0.5),
        ("berm", 120.0, 120.0, 0.0),
        ("gate", 410.0, 60.0, 0.9),
        ("tabletop", -220.0, 230.0, 0.0),
        ("roller", 0.0, 230.0, 0.0),
        ("roller", 60.0, 230.0, 0.0),
        ("culvert", 180.0, 230.0, 0.5),
        ("container", 320.0, 230.0, 0.4),
        ("barrier", 400.0, 250.0, 0.2),
    ];
    set(
        d,
        vec3(40.0, 40.0, 20.0),
        vec3(60.0, 720.0, 420.0),
        0.75,
        &things,
    );
}

fn landmarks(d: &mut DrawList) {
    let things = [
        ("radio_tower", 330.0, -260.0, 0.3),
        ("rock_arch", -290.0, -60.0, 1.2),
        ("hoodoo", -150.0, -120.0, 0.0),
        ("dinosaur", 40.0, -60.0, 0.4),
        ("silo", 220.0, -120.0, 0.0),
        ("mine_tower", 330.0, 30.0, 0.5),
        ("ribs", -110.0, 160.0, 0.3),
        ("skull", 20.0, 200.0, 0.5),
        ("pumpjack", 180.0, 140.0, 0.5),
        ("mine_cart", 270.0, 130.0, 0.5),
    ];
    set(
        d,
        vec3(0.0, 0.0, 70.0),
        vec3(80.0, 640.0, 190.0),
        0.8,
        &things,
    );
    d.solid("pumpjack_beam", vec3(180.0, 140.0, 70.0))
        .orient(Turn3::about_z(0.5) * Turn3::about(vec3(0.0, 1.0, 0.0), 0.2));
}

fn places(d: &mut DrawList) {
    let things = [
        ("diner", -230.0, -60.0, 1.2),
        ("billboard", -20.0, -170.0, 1.3),
        ("gas_canopy", -60.0, 0.0, 0.2),
        ("gas_pump", -90.0, 5.0, 1.4),
        ("gas_pump", -30.0, 15.0, 1.4),
        ("plane_wreck", 170.0, -90.0, 0.4),
        ("plane_tail", 330.0, 0.0, 0.8),
        ("plane_wing", 130.0, 70.0, 0.6),
        ("bus", -190.0, 140.0, 0.3),
        ("camper", -80.0, 140.0, 0.5),
        ("power_pole", 30.0, 60.0, 0.3),
        ("arrow_sign", 40.0, 170.0, 1.3),
        ("crate", 90.0, 170.0, 0.3),
        ("fence", 170.0, 180.0, 0.2),
    ];
    set(
        d,
        vec3(0.0, 10.0, 20.0),
        vec3(60.0, 520.0, 270.0),
        0.75,
        &things,
    );
    d.solid("bridge", vec3(0.0, -330.0, 95.0)).turn(0.1);
}

fn plants(d: &mut DrawList) {
    let things = [
        ("palm", -80.0, -30.0, 0.2),
        ("palm", -52.0, -50.0, 2.4),
        ("saguaro", -10.0, -30.0, 1.2),
        ("joshua", 30.0, -30.0, 0.0),
        ("dead_tree", 66.0, -30.0, 0.0),
        ("prickly_pear", -50.0, 24.0, 1.3),
        ("agave", -20.0, 26.0, 0.0),
        ("dry_grass", 26.0, 30.0, 0.0),
        ("barrel_cactus", 46.0, 30.0, 0.0),
        ("shrub", 66.0, 30.0, 0.0),
    ];
    set(
        d,
        vec3(0.0, 0.0, 26.0),
        vec3(20.0, 170.0, 70.0),
        0.7,
        &things,
    );
    d.solid("tumbleweed", vec3(6.0, 30.0, 6.4));
}

fn park(d: &mut DrawList) {
    d.scene(Camera3::look(
        vec3(-300.0, 96.0, 74.0),
        vec3(60.0, -10.0, 52.0),
    ))
    .light(LIGHT)
    .shadows(420.0)
    .soft()
    .tint(Color::rgba(255, 206, 140, 44), Color::rgba(64, 86, 170, 64))
    .haze(Color::rgba(232, 211, 174, 210), 400.0, 3400.0)
    .sky(Color::hex(0x5b_9b_d0), Color::hex(0xe8_d3_ae));
    d.block(
        vec3(1500.0, 0.0, -1.0),
        vec3(5000.0, 6000.0, 2.0),
        Color::hex(0xcf_9b_62),
    );
    for (name, x, y, turn) in [
        ("big_ramp", -160.0, -60.0, 0.0),
        ("landing", 560.0, -60.0, 0.0),
        ("loop", 160.0, 150.0, 0.0),
        ("hoop", 330.0, -60.0, 0.0),
        ("dinosaur", 420.0, 330.0, 3.6),
        ("rock_arch", 900.0, 250.0, 0.4),
        ("radio_tower", 900.0, -420.0, 0.0),
        ("quarter_pipe", 120.0, -260.0, -0.9),
        ("mesa", 2000.0, -900.0, 0.0),
        ("mesa", 2300.0, 500.0, 2.0),
        ("palm", -120.0, 150.0, 1.0),
        ("saguaro", 20.0, -150.0, 1.0),
        ("shrub", -190.0, 40.0, 1.0),
        ("dry_grass", -230.0, 60.0, 1.0),
        ("agave", -200.0, 100.0, 1.0),
    ] {
        d.solid(name, vec3(x, y, 0.0)).turn(turn);
    }
    // One in the middle of a back flip over the gap, one in the loop, one behind.
    let back = |angle: f32| Turn3::about(vec3(0.0, 1.0, 0.0), -angle);
    for (index, paint, pos, turn) in [
        (0, 0, vec3(296.0, -60.0, 176.0), back(2.2)),
        (1, 2, vec3(225.0, 147.0, 80.0), back(1.6)),
        (
            2,
            1,
            vec3(-170.0, 20.0, VEHICLES[2].stands()),
            Turn3::about_z(-0.25),
        ),
    ] {
        let vehicle = VEHICLES[index];
        let wheels = poses(vehicle, if index == 0 { -vehicle.droop } else { 0.0 }, 0.0);
        let stance = Stance {
            pos,
            turn,
            wheels: &wheels,
            lean: vec2(-0.5, 0.0),
            ridden: true,
            posing: Posing::default(),
        };
        draw_vehicle(d, vehicle, paint, &stance, index as u32);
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

/// A trick a third of the way out, two thirds and all the way, in the air.
fn trick(d: &mut DrawList, trick: Trick) {
    let middle = vec3(0.0, 0.0, 62.0);
    open(d, middle, vec3(-46.0, 92.0, 26.0), 0.62, 200.0);
    floor(d, middle);
    let rows: &[(usize, f32)] = if trick == Trick::HandsUp { &[(2, 0.0)] } else { &[(1, 0.0), (0, -34.0)] };
    for &(index, back) in rows {
        let vehicle = VEHICLES[index];
        let wheels = poses(vehicle, -vehicle.droop, 0.0);
        for (step, share) in [0.33, 0.66, 1.0].into_iter().enumerate() {
            let now = Some(Figure { trick, right: trick != Trick::CanCan, share });
            let stance = Stance {
                pos: vec3(step as f32 * 30.0 - 30.0, back, 60.0 - back * 0.4),
                turn: Turn3::about(vec3(0.0, 1.0, 0.0), -0.15),
                wheels: &wheels,
                lean: Vec2::ZERO,
                posing: Posing { now, from: None, age: 8 },
                ridden: true,
            };
            draw_vehicle(d, vehicle, index, &stance, step as u32);
        }
    }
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
    let save = |d: &DrawList, name: &str| {
        let path = format!("out/gallery/{name}.png");
        rasterize_at(d, &assets, SIZE, Overlay::Off)
            .write_png(&path, 1)
            .expect("the picture can be written");
        println!("{path}");
    };
    if wanted.is_empty() || wanted.iter().any(|one| one == "tricks") {
        for which in Trick::ALL {
            let mut d = DrawList::new();
            trick(&mut d, which);
            d.end_scene();
            save(&d, &format!("trick_{}", which.name().to_lowercase().replace(' ', "_")));
        }
    }
    for name in [
        "line",
        "quad",
        "bike",
        "buggy",
        "truck",
        "springs",
        "scenery",
        "small",
        "stunts",
        "landmarks",
        "places",
        "plants",
        "land",
        "park",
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
            "stunts" => stunts(&mut d),
            "landmarks" => landmarks(&mut d),
            "places" => places(&mut d),
            "plants" => plants(&mut d),
            "land" => land(&mut d),
            "park" => park(&mut d),
            _ => {
                let index = VEHICLES
                    .iter()
                    .position(|vehicle| vehicle.name == name)
                    .expect("a vehicle");
                sides(&mut d, VEHICLES[index], index);
            }
        }
        d.end_scene();
        save(&d, name);
    }
}

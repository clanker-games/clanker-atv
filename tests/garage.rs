//! The models are the shapes the rules of driving use: every solid a vehicle is
//! drawn with is there in every paint, and its wheels are the sizes and in the
//! places `src/garage.rs` says.

use atv::World;
use atv::garage::{PAINTS, Posing, Stance, VEHICLES, Vehicle, WheelPose, draw_vehicle};
use engine::assets::Assets;
use engine::prelude::*;

fn assets() -> Assets {
    Assets::load(World::ASSETS).unwrap_or_else(|errors| panic!("{errors}"))
}

fn drawn(
    vehicle: &Vehicle,
    paint: usize,
    wheels: &[WheelPose],
    lean: Vec2,
    turn: Turn3,
) -> DrawList {
    let mut d = DrawList::new();
    d.scene(Camera3::look(vec3(80.0, 60.0, 50.0), vec3(0.0, 0.0, 5.0)));
    let stance = Stance {
        pos: vec3(0.0, 0.0, vehicle.stands()),
        turn,
        wheels,
        lean,
        ridden: true,
        posing: Posing::default(),
    };
    draw_vehicle(&mut d, vehicle, paint, &stance, 7);
    d.end_scene();
    d
}

/// Every solid of a list: its name, its place and its turn.
fn solids(d: &DrawList) -> Vec<(&'static str, Vec3, Turn3)> {
    (d.commands().iter())
        .filter_map(|command| match &command.op {
            Op::Solid {
                name, pos, orient, ..
            } => Some((*name, *pos, orient.unwrap_or(Turn3::NONE))),
            _ => None,
        })
        .collect()
}

#[test]
fn a_wheel_is_drawn_at_the_size_the_rules_use() {
    let assets = assets();
    for vehicle in VEHICLES {
        for wheel in vehicle.wheels {
            let mesh = assets.mesh(wheel.solid).expect("the wheel's solid");
            let radius = (mesh.corners().iter())
                .map(|corner| vec2(corner.x, corner.height).length())
                .fold(0.0, f32::max);
            assert!(
                (radius - wheel.radius).abs() < 0.02,
                "{} is {radius}, not {}",
                wheel.solid,
                wheel.radius
            );
        }
    }
}

#[test]
fn every_wheel_at_rest_stands_on_flat_ground_where_the_rules_have_it() {
    for vehicle in VEHICLES {
        let rest = vec![WheelPose::default(); vehicle.wheels.len()];
        let all = solids(&drawn(vehicle, 0, &rest, Vec2::ZERO, Turn3::NONE));
        for wheel in vehicle.wheels {
            let hub = wheel.hub + vec3(0.0, 0.0, vehicle.stands());
            assert!(
                (hub.z - wheel.radius).abs() < 0.05,
                "a {} wheel is off the ground",
                vehicle.name
            );
            let there = all
                .iter()
                .any(|(name, at, _)| *name == wheel.solid && (*at - hub).length() < 0.05);
            assert!(there, "no {} at {hub:?}", wheel.solid);
        }
    }
}

#[test]
fn every_vehicle_draws_in_every_paint_at_the_ends_of_its_suspension() {
    let assets = assets();
    let turn = Turn3::about(vec3(1.0, 0.4, 0.2), 1.1);
    for vehicle in VEHICLES {
        for paint in 0..PAINTS.len() {
            for (lift, steer, lean) in [
                (vehicle.bump, 0.6, vec2(1.0, 1.0)),
                (0.0, 0.0, Vec2::ZERO),
                (-vehicle.droop, -0.6, vec2(-1.0, -1.0)),
            ] {
                let pose = WheelPose {
                    lift,
                    steer,
                    roll: 2.0,
                };
                let d = drawn(
                    vehicle,
                    paint,
                    &vec![pose; vehicle.wheels.len()],
                    lean,
                    turn,
                );
                d.check_names(&assets)
                    .unwrap_or_else(|error| panic!("{}: {error}", vehicle.name));
                for (name, at, turn) in solids(&d) {
                    assert!(
                        at.is_finite() && turn.is_finite(),
                        "{name} of the {}",
                        vehicle.name
                    );
                    assert!(
                        (at - vec3(0.0, 0.0, vehicle.stands())).length() < vehicle.chassis.x,
                        "{name} has come off"
                    );
                }
            }
        }
    }
}

#[test]
fn every_solid_is_drawn_or_is_scenery_and_shows_no_inside() {
    let assets = assets();
    // The lands' pieces and the trim laid on them are sheets, seen from above alone.
    let sheets = ["basin.", "trim_", "bmx_ground_"];
    let land = |name: &str| sheets.iter().any(|sheet| name.starts_with(sheet));
    for mesh in assets.meshes().filter(|mesh| !land(mesh.name())) {
        assert!(mesh.is_solid(), "{} is no solid", mesh.name());
        let lone = mesh
            .open_edges()
            .iter()
            .filter(|(_, count)| *count == 1)
            .count();
        assert_eq!(lone, 0, "{} has open edges", mesh.name());
    }
}

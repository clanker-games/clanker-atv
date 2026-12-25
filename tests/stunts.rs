//! The stunt pieces and what is driven through or over can be: each vehicle is
//! driven at each, flat out down its middle, on the solid's own triangles.

use atv::Tuning;
use atv::garage::ASSETS;
use atv::ride::{Controls, Kind, Ride};
use engine::assets::Assets;
use engine::prelude::*;
use engine::trig;
use physics::prelude::*;

const CAR: u32 = 0;

/// Where the loop's line in begins to rise, and how far it leans, as the note on
/// its solid has them.
const LOOP_IN: Vec2 = vec2(-66.0, -33.0);
const LOOP_LEAN: f32 = 0.1274;

/// What a drive did.
#[derive(Debug)]
struct Drive {
    /// The furthest along x, the highest the body was over its rest height, and
    /// the widest it strayed.
    far: f32,
    high: f32,
    wide: f32,
    /// The hardest its chassis struck the thing, in units a second.
    struck: f32,
    /// Whether it was ever upside down on its wheels, as in the loop.
    over: bool,
    /// Whether it ended upright and on its wheels, and how fast.
    upright: bool,
    speed: f32,
}

/// Flat ground, and `things` on it, each a solid, its place and its turn.
fn course_of(things: &[(&str, Vec3, f32)]) -> Physics3 {
    let assets = Assets::load(ASSETS).unwrap_or_else(|errors| panic!("{errors}"));
    let tuning = Tuning::default();
    let mut physics = Physics3::new(10.0, vec3(0.0, 0.0, -tuning.gravity));
    physics.add(
        1,
        NewBody3::fixed(
            Shape3::Box {
                size: vec3(12000.0, 4000.0, 20.0),
            },
            vec3(0.0, 0.0, -10.0),
        ),
    );
    for (index, (name, at, turn)) in things.iter().enumerate() {
        let shape = Shape3::mesh_of(&assets, name, 1.0);
        physics.add(
            10 + index as u32,
            NewBody3::fixed(shape, *at).turn(Turn3::about_z(*turn)),
        );
    }
    physics
}

/// Drives `kind` at `things`, each a solid, its place and its turn, from
/// `start` along `heading`, no faster than `most`.
fn drive(
    kind: Kind,
    things: &[(&str, Vec3, f32)],
    start: Vec2,
    heading: f32,
    most: f32,
    steps: u32,
) -> Drive {
    let tuning = Tuning::default();
    let handling = tuning.handling(kind);
    let mut physics = course_of(things);
    let mut ride = Ride::new(
        kind,
        &mut physics,
        CAR,
        start.at_height(0.0),
        Turn3::about_z(heading),
        handling,
    );
    // The first step fills the world the rays read.
    physics.step();
    let mut out = Drive {
        far: start.x,
        high: 0.0,
        wide: 0.0,
        struck: 0.0,
        over: false,
        upright: false,
        speed: 0.0,
    };
    for _ in 0..steps {
        // It holds its line, as a player would.
        let body = *physics.body(CAR).expect("the car");
        let ahead = body.turn.apply(vec3(1.0, 0.0, 0.0));
        let up = body.turn.apply(vec3(0.0, 0.0, 1.0)).z;
        let steer = if up > 0.7 {
            ((heading - ahead.ground().angle()) * 2.0).clamp(-1.0, 1.0)
        } else {
            0.0
        };
        let controls = Controls {
            throttle: if body.vel.length() < most { 1.0 } else { 0.0 },
            steer,
            ..Controls::default()
        };
        ride.step(&mut physics, &controls, handling);
        let hits = physics.step();
        let body = *physics.body(CAR).expect("the car");
        out.far = out.far.max(body.pos.x);
        out.high = out.high.max(body.pos.z - kind.vehicle().stands());
        out.wide = out.wide.max((body.pos.y - start.y).abs());
        for hit in hits.iter().filter(|hit| hit.b >= 10) {
            out.struck = out.struck.max(hit.speed);
        }
        out.over |= up < -0.8 && ride.grounded() * 2 >= ride.wheels.len();
    }
    let body = physics.body(CAR).expect("the car");
    out.upright = body.turn.apply(vec3(0.0, 0.0, 1.0)).z > 0.8 && ride.grounded() > 0;
    out.speed = body.vel.length();
    out
}

/// A thing at the origin, driven at from far off down its middle.
fn flat_out(kind: Kind, name: &'static str) -> Drive {
    drive(
        kind,
        &[(name, Vec3::ZERO, 0.0)],
        vec2(-1500.0, 0.0),
        0.0,
        1000.0,
        1000,
    )
}

#[test]
fn what_is_driven_through_lets_every_vehicle_through() {
    for name in [
        "culvert",
        "container",
        "bus",
        "plane_wreck",
        "bridge",
        "rock_arch",
        "ribs",
        "dinosaur",
        "gate",
    ] {
        for kind in Kind::ALL {
            if name == "bus" && kind == Kind::Truck {
                continue; // too tall for it, as its note says
            }
            let drive = flat_out(kind, name);
            assert!(
                drive.far > 1000.0 && drive.struck == 0.0 && drive.upright,
                "{kind:?} in {name}: {drive:?}"
            );
        }
    }
}

#[test]
fn every_jump_is_landed_by_every_vehicle() {
    // How high each throws at least, over the ground.
    for (name, high) in [
        ("kicker", 40.0),
        ("plane_wing", 50.0),
        ("tabletop", 50.0),
        ("big_ramp", 150.0),
        ("landing", 100.0),
    ] {
        for kind in Kind::ALL {
            let drive = flat_out(kind, name);
            assert!(
                drive.high > high && drive.far > 900.0 && drive.upright && drive.speed > 150.0,
                "{kind:?} on {name}: {drive:?}"
            );
        }
    }
}

#[test]
fn a_row_of_rollers_is_crossed_flat_out() {
    let row: Vec<_> = (0..5_u8)
        .map(|index| ("roller", vec3(f32::from(index) * 80.0, 0.0, 0.0), 0.0))
        .collect();
    for kind in Kind::ALL {
        let drive = drive(kind, &row, vec2(-1500.0, 0.0), 0.0, 1000.0, 900);
        assert!(drive.far > 1000.0 && drive.upright, "{kind:?}: {drive:?}");
    }
}

#[test]
fn the_quad_and_the_bike_fly_off_the_quarter_pipe() {
    for kind in [Kind::Quad, Kind::Bike] {
        let drive = flat_out(kind, "quarter_pipe");
        assert!(drive.high > 150.0 && drive.upright, "{kind:?}: {drive:?}");
    }
}

/// The bike does not: its balance holds it up from the ground, not from the
/// wall it is on. The truck bottoms out.
#[test]
fn the_quad_and_the_buggy_go_round_the_loop() {
    let start = vec2(
        -1000.0,
        LOOP_IN.y - (1000.0 + LOOP_IN.x) * trig::tan(LOOP_LEAN),
    );
    for kind in [Kind::Quad, Kind::Buggy] {
        let drive = drive(
            kind,
            &[("loop", Vec3::ZERO, 0.0)],
            start,
            LOOP_LEAN,
            190.0,
            900,
        );
        assert!(
            drive.over && drive.far > 300.0 && drive.upright && drive.speed > 180.0,
            "{kind:?}: {drive:?}"
        );
    }
}

/// Each vehicle put flat on its back over each piece's own triangles, the lowest of it 3
/// units over them, with nothing held and with the gas: it is on its wheels again in 15 s,
/// there or on the ground beside. The loop's are its line in, its line out and its top.
#[test]
fn one_on_its_back_on_a_piece_is_righted() {
    let pieces = [
        ("tabletop", &[vec2(150.0, 0.0), vec2(120.0, 10.0), vec2(60.0, 0.0)][..]),
        ("landing", &[vec2(230.0, 0.0), vec2(330.0, 0.0), vec2(450.0, 20.0)]),
        ("big_ramp", &[vec2(100.0, 0.0), vec2(250.0, 0.0)]),
        ("roller", &[vec2(0.0, 0.0), vec2(20.0, 0.0)]),
        ("loop", &[LOOP_IN, vec2(0.0, -25.0), vec2(0.0, 0.0), vec2(0.0, 25.0), vec2(66.0, 33.0)]),
    ];
    let over = |name: &str, places: &[Vec2]| {
        let course = course_of(&[(name, Vec3::ZERO, 0.0)]);
        let mut left = Vec::new();
        for (index, at) in places.iter().enumerate() {
            for kind in Kind::ALL {
                for (heading, throttle) in [0.0, 0.8, 1.6].map(|turn| [(turn, 0.0), (turn, 1.0)]).concat() {
                    if !righted(kind, course.clone(), *at, heading, throttle) {
                        left.push(format!("{kind:?} on {name} {index}, turned {heading}, gas {throttle}"));
                    }
                }
            }
        }
        left
    };
    // Each piece on a thread of its own.
    let left: Vec<String> = std::thread::scope(|scope| {
        let over = &over;
        let all = pieces.map(|(name, places)| scope.spawn(move || over(name, places)));
        all.into_iter().flat_map(|one| one.join().expect("a piece")).collect()
    });
    assert!(left.is_empty(), "{} stay over: {left:#?}", left.len());
}

fn righted(kind: Kind, mut physics: Physics3, at: Vec2, heading: f32, throttle: f32) -> bool {
    let tuning = Tuning::default();
    let handling = tuning.handling(kind);
    let mut ride = Ride::new(kind, &mut physics, CAR, vec3(-2000.0, 0.0, 0.0), Turn3::NONE, handling);
    // The first step fills the world the rays read.
    physics.step();
    let turn = Turn3::about_z(heading) * Turn3::about(vec3(1.0, 0.0, 0.0), std::f32::consts::PI);
    let half = kind.vehicle().chassis * 0.5;
    // Its top is down: at nine places of it, how high the thing is over its middle's height.
    let high = (0..9_u8)
        .map(|k| {
            let (x, y) = (f32::from(k % 3) - 1.0, f32::from(k / 3) - 1.0);
            let place = turn.apply(vec3(x * half.x, y * half.y, half.z));
            let under = at + place.ground();
            let hit = physics.ray(under.at_height(400.0), under.at_height(-1.0), Some(CAR));
            hit.map_or(0.0, |hit| hit.at.z) - place.z
        })
        .fold(f32::MIN, f32::max);
    physics.place(CAR, at.at_height(high + 3.0), turn);
    let controls = Controls { throttle, ..Controls::default() };
    (0..900).any(|_| {
        ride.step(&mut physics, &controls, handling);
        physics.step();
        let body = physics.body(CAR).expect("the car");
        body.turn.tilt() < 0.5 && ride.grounded() * 2 >= ride.wheels.len()
    })
}

//! The basin: its file is what its code gives, its things stand on level
//! ground, and every vehicle can drive its roads, its canyon and its stunts and
//! not leave it.

use std::f32::consts::{FRAC_PI_2, FRAC_PI_8, PI};
use std::sync::OnceLock;

use atv::basin::{self, BASIN, FIRST_THING, MIDDLE, THINGS, shape};
use atv::garage::METER;
use atv::ride::{Controls, Kind, Ride, wrapped};
use atv::{Event, SEATS, Start, Tuning, World};
use engine::assets::Assets;
use engine::prelude::*;
use physics::prelude::*;

const CAR: u32 = 0;

fn name(kind: Kind) -> &'static str {
    kind.vehicle().name
}

/// The basin's physics with no vehicle in it, made once.
fn empty() -> Physics3 {
    static EMPTY: OnceLock<Physics3> = OnceLock::new();
    (EMPTY.get_or_init(|| {
        let mut physics = Physics3::new(METER, vec3(0.0, 0.0, -Tuning::default().gravity));
        basin::build(&mut physics);
        physics.step();
        physics
    }))
    .clone()
}

/// A vehicle driven along a way by a driver who looks ahead and slows for bends.
struct Drive {
    kind: Kind,
    physics: Physics3,
    ride: Ride,
    tuning: Tuning,
    steps: u32,
    /// The steps with no wheel down, and the longest run of them.
    air: u32,
    longest: u32,
    /// The hardest its chassis struck anything, what that was, and where.
    struck: (f32, u32, Vec3),
    /// The furthest it was from the way, where that was, and the most it tipped.
    off: f32,
    lost: Vec2,
    tilt: f32,
    high: f32,
    /// Whether it was ever upside down on its wheels.
    over: bool,
}

impl Drive {
    fn new(kind: Kind, from: Vec2, heading: f32) -> Drive {
        let tuning = Tuning::default();
        let mut physics = empty();
        let ground = from.at_height(basin::ground(from));
        let turn = Turn3::about_z(heading);
        let ride = Ride::new(kind, &mut physics, CAR, ground, turn, tuning.handling(kind));
        Drive {
            kind,
            physics,
            ride,
            tuning,
            steps: 0,
            air: 0,
            longest: 0,
            struck: (0.0, 0, Vec3::ZERO),
            off: 0.0,
            lost: Vec2::ZERO,
            tilt: 0.0,
            high: f32::MIN,
            over: false,
        }
    }

    fn body(&self) -> Body3 {
        *self.physics.body(CAR).expect("the vehicle")
    }

    fn step(&mut self, throttle: f32, steer: f32) {
        let controls = Controls { throttle, steer, ..Controls::default() };
        let handling = self.tuning.handling(self.kind);
        self.ride.step(&mut self.physics, &controls, handling);
        for hit in self.physics.step() {
            if hit.speed > self.struck.0 {
                self.struck = (hit.speed, hit.a.max(hit.b), self.body().pos);
            }
        }
        let body = self.body();
        self.steps += 1;
        self.air += u32::from(self.ride.grounded() == 0);
        self.longest = self.longest.max(self.ride.air);
        self.tilt = self.tilt.max(body.turn.tilt());
        self.high = self.high.max(body.pos.z);
        let up = body.turn.apply(vec3(0.0, 0.0, 1.0)).z;
        self.over |= up < -0.8 && self.ride.grounded() * 2 >= self.ride.wheels.len();
    }

    /// Holds a heading with the gas down.
    fn hold(&mut self, heading: f32, most: f32) {
        let body = self.body();
        let ahead = body.turn.apply(vec3(1.0, 0.0, 0.0)).ground().angle();
        let upright = body.turn.apply(vec3(0.0, 0.0, 1.0)).z > 0.7;
        let steer = (wrapped(heading - ahead) * 2.0).clamp(-1.0, 1.0);
        let gas = if body.vel.length() < most { 1.0 } else { 0.0 };
        self.step(gas, if upright { steer } else { 0.0 });
    }

    /// Drives along `way` to its end, no faster than `most`, or for a time that
    /// is more than it needs. Whether it got there.
    fn follow(&mut self, way: &[Vec2], most: f32) -> bool {
        let long: f32 = way.windows(2).map(|pair| pair[0].distance(pair[1])).sum();
        let limit = self.steps + 600 + (long / most.min(120.0) * 60.0) as u32;
        let mut next = 0;
        while self.steps < limit {
            let body = self.body();
            let at = body.pos.ground();
            // Along the way to the first place that is far enough ahead.
            let look = 45.0 + body.vel.length() * 0.35;
            while next + 1 < way.len() && at.distance(way[next]) < look {
                next += 1;
            }
            if next + 1 == way.len() && at.distance(way[next]) < 60.0 {
                return true;
            }
            let near = (way.windows(2)).map(|pair| off_line(at, pair[0], pair[1]));
            let off = near.fold(f32::INFINITY, f32::min);
            if off > self.off {
                (self.off, self.lost) = (off, at);
            }
            let ahead = body.turn.apply(vec3(1.0, 0.0, 0.0)).ground().angle();
            let bend = wrapped((way[next] - at).angle() - ahead);
            let most = (most * (1.0 - bend.abs() * 0.8).max(0.3)).min(bends(way, at, next));
            let speed = body.vel.length();
            let gas = if speed < most { 1.0 } else if speed > most * 1.25 { -0.6 } else { 0.0 };
            self.step(gas, (bend * 2.5).clamp(-1.0, 1.0));
        }
        false
    }

    fn said(&self) -> String {
        let body = self.body();
        format!(
            "the {} at {:?} going {:.0} after {} steps: struck {:?}, off {:.0} at {:?}, tilt {:.2}, air {}, longest {}, high {:.0}",
            name(self.kind),
            body.pos,
            body.vel.length(),
            self.steps,
            self.struck,
            self.off,
            self.lost,
            self.tilt,
            self.air,
            self.longest,
            self.high,
        )
    }
}

fn off_line(at: Vec2, from: Vec2, to: Vec2) -> f32 {
    let line = to - from;
    let share = ((at - from).dot(line) / line.dot(line).max(0.001)).clamp(0.0, 1.0);
    at.distance(from + line * share)
}

/// How fast the bends ahead let a vehicle go here: each at half a gravity sideways,
/// and more the further off it is, by what the brakes take away.
fn bends(way: &[Vec2], at: Vec2, next: usize) -> f32 {
    let mut most = f32::INFINITY;
    for index in next.max(3).saturating_sub(4)..(next + 16).min(way.len()) {
        if index < 3 || index + 3 >= way.len() {
            continue;
        }
        let (before, here, after) = (way[index - 3], way[index], way[index + 3]);
        let turn = wrapped((after - here).angle() - (here - before).angle()).abs();
        let radius = before.distance(after) / 2.0 / turn.max(0.001);
        let far = (at.distance(here) - 40.0).max(0.0);
        most = most.min((55.0 * radius + 2.0 * 40.0 * far).sqrt());
    }
    most
}

/// A way cut into short pieces.
fn fine(way: &[Vec2]) -> Vec<Vec2> {
    let mut out = Vec::new();
    for pair in way.windows(2) {
        let parts = (pair[0].distance(pair[1]) / 25.0).ceil();
        for part in 0..parts as u32 {
            out.push(pair[0] + (pair[1] - pair[0]) * (part as f32 / parts));
        }
    }
    out.extend(way.last());
    out
}

fn follow(kind: Kind, way: &[Vec2], most: f32) -> (bool, Drive) {
    let way = fine(way);
    let mut drive = Drive::new(kind, way[0], (way[2] - way[0]).angle());
    let there = drive.follow(&way, most);
    (there, drive)
}

/// Each kind on a thread of its own.
fn each_kind(run: impl Fn(Kind) + Sync) {
    std::thread::scope(|scope| {
        for kind in Kind::ALL {
            let run = &run;
            scope.spawn(move || run(kind));
        }
    });
}

#[test]
fn the_land_file_is_what_its_code_gives() {
    let file = include_str!("../assets/basin.land").replace("\r\n", "\n");
    assert!(file == shape::land_file(), "run `cargo run -q --release --example land`");
}

#[test]
fn the_look_of_the_ground_is_what_its_code_gives() {
    let look = basin::shade::files().unwrap();
    for (name, file, gives) in [
        ("trim.mesh", include_str!("../assets/trim.mesh"), look.trim),
        ("baked.txt", include_str!("../assets/baked.txt"), look.baked),
    ] {
        let same = file.replace("\r\n", "\n") == gives;
        assert!(same, "{name}: run `cargo run -q --release --example land`");
    }
}

/// The middle of a mesh's triangle from the mesh's place, the way it faces, upward, and its
/// area.
fn triangle_of(mesh: &engine::assets::Mesh, index: usize) -> (Vec3, Vec3, f32) {
    let [a, b, c] = mesh.triangles()[index].corners.map(|corner| {
        let corner = &mesh.corners()[corner];
        vec3(corner.x, corner.y, corner.height)
    });
    let up = shape::across(b - a, c - a);
    let up = if up.z < 0.0 { up * -1.0 } else { up };
    ((a + b + c) * (1.0 / 3.0), shape::unit(up), up.length() / 2.0)
}

/// How bright the sand at a place is drawn, seen from `from`, and whether it is the land's
/// own and none laid on it: the game's light on one piece of the land and its trim, and
/// nothing else. None if something other than sand is seen there.
fn sand_seen_at(piece: usize, at: Vec3, from: Vec3) -> Option<(f32, bool)> {
    let assets = Assets::of::<World>().unwrap();
    let mut d = DrawList::new();
    d.scene(Camera3::look(from, at))
        .light(atv::LIGHT)
        .soft()
        .baked(basin::shade::STEPS)
        .tint(atv::TINT.0, atv::TINT.1);
    let part = basin::land().pieces().nth(piece).unwrap();
    d.solid(part.name, part.at);
    let trim = format!("trim_{piece}_");
    for mesh in assets.meshes().filter(|mesh| mesh.name().starts_with(&trim)) {
        d.solid(mesh.name(), part.at);
    }
    d.end_scene();
    let faces = engine::pixel_faces_at(&d, assets, (33, 33), 16, 16);
    let top = faces.iter().find(|face| face.won)?;
    let engine::Op::Solid { name, .. } = &d.commands()[top.command].op else { return None };
    let (mesh, face) = (assets.mesh(name).unwrap(), top.face as usize);
    if !SANDS.contains(mesh.triangles()[face].key) {
        return None;
    }
    // The pixel, which has the sun a hill hides, and not the face's own color.
    let shown = engine::rasterize_at(&d, assets, (33, 33), engine::Overlay::Off).pixel(16, 16);
    let [r, g, b] = [shown.r, shown.g, shown.b].map(f32::from);
    Some((r * 0.2126 + g * 0.7152 + b * 0.0722, mesh.is_land()))
}

/// The keys sand is drawn with.
const SANDS: &str = "cde";

/// Sand blown against a wall that stands in shadow was drawn as if the sun were on it: a
/// yellow triangle on dark ground. The two sides are one sand, so none is much lighter.
#[test]
fn sand_against_a_cliff_is_no_lighter_than_the_sand_before_it() {
    let (mut tried, mut lighter) = (0, Vec::new());
    for (index, piece) in basin::land().pieces().enumerate() {
        let trim = format!("trim_{index}_");
        let meshes = Assets::of::<World>().unwrap().meshes();
        for mesh in meshes.filter(|mesh| mesh.name().starts_with(&trim)) {
            let sand = (0..mesh.triangles().len())
                .filter(|&one| SANDS.contains(mesh.triangles()[one].key))
                .map(|one| triangle_of(mesh, one))
                // What is large enough to be seen.
                .filter(|&(.., area)| area > 12.0);
            for (at, up, _) in sand {
                let at = piece.at + at;
                // Open ground, with what hangs a hair over a cliff from it, and the side of a
                // bank far from any cliff have what light they face.
                let ground = shape::Ground::get();
                let on_a_cliff = [(0.5, 0.0), (-0.5, 0.0), (0.0, 0.5), (0.0, -0.5)].iter().all(|off| {
                    let [i, j] = [at.x + off.0, at.y + off.1].map(|at| (at / shape::CELL as f32) as usize);
                    ground.kind(i, j) == shape::Kind::Cliff
                });
                if !on_a_cliff || ground.cliff(at.ground()) > 2.0 {
                    continue;
                }
                let Some((steep, _)) = sand_seen_at(index, at, at + up * 12.0) else { continue };
                // The first level sand out from it, on the same piece.
                let out = ground.out(at.ground()).ground();
                if out.length() < 0.25 {
                    continue;
                }
                let out = out * (1.0 / out.length());
                let level = (1..10).find_map(|step| {
                    let to = at.ground() + out * (step as f32 * 5.0);
                    let to = to.at_height(basin::ground(to));
                    let here = basin::land().piece_at(to.x, to.y) == Some(index as u32);
                    let seen = here.then(|| sand_seen_at(index, to, to + vec3(0.1, 0.0, 30.0)));
                    seen.flatten().filter(|&(_, of_the_land)| of_the_land)
                });
                let Some((level, _)) = level else { continue };
                tried += 1;
                // Thirty of the sun's 256 numbers are about this much.
                if steep > level * 1.08 {
                    lighter.push((steep / level, at));
                }
            }
        }
    }
    assert!(tried > 750, "only {tried} places had sand on both sides");
    assert!(lighter.is_empty(), "{} of {tried} places: {lighter:?}", lighter.len());
}

/// They are not solid, so a vehicle goes through them, and one that reaches over its wheel
/// looks like a fault.
#[test]
fn what_grows_on_open_ground_is_lower_than_the_smallest_wheel() {
    let assets = Assets::of::<World>().unwrap();
    let wheel = (Kind::ALL.iter())
        .flat_map(|kind| kind.vehicle().wheels.iter().map(|wheel| wheel.radius * 2.0))
        .fold(f32::INFINITY, f32::min);
    let (mut open, mut highest) = (0, 0.0_f32);
    for small in basin::scatter::all() {
        if shape::Ground::get().cliff(small.pos.ground()) >= 1.1 {
            let (least, most) = assets.mesh(small.name).unwrap().bounds();
            let size = [0, 1].map(|axis| (most[axis] - least[axis]) * small.size);
            assert!(size[0].min(size[1]) < wheel, "{} {} wide", small.name, small.size);
            highest = highest.max(most[2] * small.size);
            open += 1;
        }
    }
    assert!(open > 500 && highest < wheel * 0.75, "{open} things, {highest} by {wheel}");
}

#[test]
fn everything_stands_on_level_ground() {
    for thing in THINGS.iter().filter(|thing| thing.name != "bridge") {
        for step in 0..16_u8 {
            let way = Vec2::from_angle(f32::from(step) * FRAC_PI_8);
            let high = basin::ground(thing.at + way * thing.level * 0.6);
            let off = (high - thing.pos().z).abs();
            assert!(off <= 1.0, "the ground by the {} at {:?} is {off} off", thing.name, thing.at);
        }
    }
}

#[test]
fn every_vehicle_laps_the_ring_road_and_strikes_nothing() {
    let ring = shape::ring();
    let count = ring.len() - 1;
    each_kind(|kind| {
        // Flat out, but for the bike: over 220 it runs wide of the bends.
        let most = if kind == Kind::Bike { 220.0 } else { 1000.0 };
        // From more places than one, as a lap that only just holds is luck.
        for first in [0, count / 3, count * 2 / 3] {
            let way: Vec<Vec2> = (0..=count).map(|at| ring[(first + at) % count]).collect();
            let (there, drive) = follow(kind, &way, most);
            let said = drive.said();
            assert!(there && drive.struck.0 < 15.0 && drive.tilt < 0.9, "{said}");
            assert!(drive.off < shape::ROAD * 1.5, "{said}");
        }
    });
}

#[test]
fn every_vehicle_climbs_the_hill_and_leaves_it_by_all_four_ways() {
    each_kind(|kind| {
        for (middle, end) in shape::spokes() {
            let top = middle + (end - middle).normalized() * 100.0;
            for way in [[top, end], [end, top]] {
                let (there, drive) = follow(kind, &way, 1000.0);
                assert!(there && drive.struck.0 < 15.0 && drive.tilt < 0.9, "{}", drive.said());
            }
        }
    });
}

#[test]
fn every_vehicle_drives_the_canyon_by_its_three_ways_out() {
    // To one side of its middle, between two of the bridge's legs.
    let beside = |(at, _): (Vec2, f32)| at + vec2(23.0, 23.0);
    let main: Vec<Vec2> = shape::CANYON.map(beside).to_vec();
    let mut east: Vec<Vec2> = main[..4].to_vec();
    east.extend(shape::CANYON_EAST.map(beside));
    each_kind(|kind| {
        for way in [&main, &east] {
            let back: Vec<Vec2> = way.iter().rev().copied().collect();
            for way in [way, &back] {
                let (there, drive) = follow(kind, way, 150.0);
                assert!(there && drive.struck.0 < 15.0 && drive.tilt < 0.9, "{}", drive.said());
            }
        }
    });
}

#[test]
fn no_vehicle_gets_over_the_walls() {
    each_kind(|kind| {
        // Flat out at them from 700 units off, all the way round.
        for step in 0..32_u8 {
            let side = f32::from(step % 8) * 480.0 + 700.0;
            let (from, heading) = match step / 8 {
                0 => (vec2(side, 1000.0), -FRAC_PI_2),
                1 => (vec2(BASIN - 1000.0, side), 0.0),
                2 => (vec2(side, BASIN - 1000.0), FRAC_PI_2),
                _ => (vec2(1000.0, side), PI),
            };
            let in_a_thing = THINGS.iter().any(|thing| thing.at.distance(from) < 150.0);
            if in_a_thing || basin::ground(from) < -5.0 || basin::ground(from) > 40.0 {
                continue;
            }
            let mut drive = Drive::new(kind, from, heading);
            for _ in 0..480 {
                drive.hold(heading, 1000.0);
                let at = drive.body().pos.ground();
                assert!(shape::inside_walls(at) > -60.0, "from {from:?}: {}", drive.said());
            }
        }
    });
}

#[test]
fn the_big_jump_is_landed_from_the_park_s_own_run_up() {
    each_kind(|kind| {
        let (from, turn) = Start::Stunts.place();
        let mut drive = Drive::new(kind, from.ground(), turn.heading());
        for _ in 0..840 {
            drive.hold(0.0, 1000.0);
            if drive.body().pos.x > 2450.0 {
                break;
            }
        }
        assert!(drive.longest > 60 && drive.high > 130.0, "{}", drive.said());
        assert!(drive.body().pos.x > 2450.0 && drive.body().turn.tilt() < 0.6, "{}", drive.said());
    });
}

#[test]
fn all_but_the_truck_go_round_the_loop_in_the_park() {
    for kind in [Kind::Quad, Kind::Bike, Kind::Buggy] {
        let (from, turn) = Start::Loop.place();
        let mut drive = Drive::new(kind, from.ground(), turn.heading());
        while drive.steps < 900 && drive.body().pos.x > 800.0 {
            drive.hold(turn.heading(), 190.0);
        }
        assert!(drive.over && drive.body().turn.tilt() < 0.6, "{}", drive.said());
        assert!(drive.body().pos.x <= 800.0, "{}", drive.said());
    }
}

#[test]
fn every_start_is_on_the_ground_with_room_for_every_seat() {
    for (start, kind) in Start::BASIN.into_iter().zip(Kind::ALL.into_iter().cycle()) {
        let tuning = Tuning { vehicle: kind, start, ..Tuning::default() };
        let mut world = World::new(1, tuning);
        let before = world.clone();
        let mut events = Vec::new();
        for _ in 0..180 {
            world.step(&Input::NONE, &mut events);
            world.check_invariants().unwrap();
        }
        let struck = events.iter().any(|event| matches!(event, Event::Struck { .. }));
        assert!(!struck, "{start:?}: {events:?}");
        for index in 0..SEATS {
            let (was, is) = (before.body_of(index), world.body_of(index));
            let went = was.pos.ground().distance(is.pos.ground());
            assert!(went < 5.0 && is.turn.tilt() < 0.35, "{start:?}: vehicle {index} went {went}");
        }
    }
}

#[test]
fn the_tower_is_seen_from_every_side_of_the_ring_road() {
    let tower = THINGS.iter().position(|thing| thing.name == "radio_tower").unwrap() as u32;
    for at in shape::ring().iter().step_by(28) {
        let mut world = World::new(1, Tuning::default());
        let heading = (MIDDLE - *at).angle();
        let place = at.at_height(basin::ground(*at) + 8.0);
        world.physics.place(0, place, Turn3::about_z(heading));
        let player = world.seats[0].as_mut().expect("the first seat");
        (player.view, player.view_z) = (heading, place.z);
        let seen = engine::seen(&world);
        let tower = seen.tag("thing", FIRST_THING + tower).expect("the tower is drawn");
        assert!(tower.seen > 100, "from {at:?} {} of the tower's pixels show", tower.seen);
    }
}

#[test]
#[ignore = "it prints numbers and checks nothing"]
fn measure() {
    each_kind(|kind| {
        let (there, drive) = follow(kind, shape::ring(), 1000.0);
        println!("ring, there {there}: {}", drive.said());
        let (from, _) = Start::Stunts.place();
        let mut drive = Drive::new(kind, from.ground(), 0.0);
        let mut flight = Vec::new();
        for _ in 0..700 {
            drive.hold(0.0, 1000.0);
            let body = drive.body();
            if drive.ride.air > 0 && drive.ride.air % 10 == 1 {
                flight.push((body.pos.x as i32, body.pos.z as i32));
            }
        }
        println!("jump: {flight:?} {}", drive.said());
    });
}

//! The BMX track: its file is what its code gives, a wheel stands on what is
//! drawn, every vehicle laps it, its fence holds, and players go there together.

use std::f32::consts::PI;

use atv::bmx::{self, track};
use atv::challenges::RUNS;
use atv::ride::{Kind, wrapped};
use atv::tricks::TRICK;
use atv::{Event, MAP, Map, SEATS, Start, Tuning, World};
use engine::assets::Assets;
use engine::prelude::*;
use engine::seen_at;

/// The number of its lap among the runs.
const LAP: usize = 6;

fn on_the_track(kind: Kind) -> World {
    World::new(1, Tuning { vehicle: kind, start: Start::Bmx, ..Tuning::default() })
}

/// One player's input, and every other seat away.
fn alone(first: Input) -> [Input; SEATS] {
    let mut inputs = [Input::AWAY; SEATS];
    inputs[0] = first;
    inputs
}

fn put(world: &mut World, at: Vec2, heading: f32) {
    let ground = at.at_height(bmx::ground(at) + 1.0);
    let World { physics, seats, .. } = world;
    let ride = &mut seats[0].as_mut().expect("the first seat").ride;
    ride.place(physics, ground, Turn3::about_z(heading));
}

/// How a drive went.
#[derive(Debug, Default)]
struct Drive {
    /// The tricks that counted, and the points banked.
    tricks: u32,
    banked: u32,
    laps: Vec<u32>,
    thrown: Vec<Vec2>,
    returned: u32,
    /// The longest jump, in steps, and the furthest it was off the way's middle.
    air: u32,
    off: f32,
    fastest: f32,
}

/// Goes round by the middle of the way for `laps`, no faster than `most`: it looks ahead,
/// slows for the bends, and leans to match the ground it comes down on.
fn lapped(kind: Kind, laps: usize, most: f32, behind: f32) -> (Drive, World) {
    rode(kind, laps, most, behind, false)
}

/// The same, with a trick held for a third of a second off each of the four big lips if it
/// `tricks`: a hop over a roller has no room for one.
fn rode(kind: Kind, laps: usize, most: f32, behind: f32, tricks: bool) -> (Drive, World) {
    let mut world = on_the_track(kind);
    let mut events = Vec::new();
    world.step_players(&alone(Input::NONE), &mut events);
    put(&mut world, bmx::GATE - vec2(behind, 0.0), 0.0);
    let mut drive = Drive::default();
    let (mut along, mut stands) = (100.0 - behind, 0);
    let big: Vec<f32> = track::lips().iter().filter(|lip| lip.1 > 16.0).map(|lip| lip.0).collect();
    assert_eq!(big.len(), 4);
    for _ in 0..60 * 90 * laps {
        let body = *world.body();
        let at = body.pos.ground();
        // The nearest place of the way, a little on from the last.
        let near = |by: &f32| at.distance(track::way(along + by).0);
        let on = (0..16).map(|k| k as f32 * 4.0 - 8.0).min_by(|a, b| near(a).total_cmp(&near(b)));
        along += on.unwrap_or(0.0);
        let speed = body.vel.length();
        drive.off = drive.off.max(at.distance(track::way(along).0));
        drive.fastest = drive.fastest.max(speed);
        // Stuck against something, it goes back a little.
        stands = if speed < 12.0 || stands > 60 { stands + 1 } else { 0 };
        let mut input = held(&world, along, most, if kind == Kind::Bike { 118.0 } else { 104.0 });
        if stands > 60 {
            input = Input { down: true, left: input.right, right: input.left, ..Input::NONE };
            stands = if stands > 110 { 0 } else { stands };
        }
        let round = along.rem_euclid(track::length());
        let off_a_lip = big.iter().any(|lip| (0.0..100.0).contains(&(round - lip)));
        if tricks && off_a_lip && (8..28).contains(&world.ride().air) {
            input = input.holding(TRICK);
        }
        world.step_players(&alone(input), &mut events);
        if let Err(wrong) = world.check_invariants() {
            panic!("the {kind:?} at {at:?}: {wrong}");
        }
        drive.air = drive.air.max(world.ride().air);
        for event in events.drain(..) {
            match event {
                Event::Finished { run, steps, .. } if run as usize == LAP => drive.laps.push(steps),
                Event::Thrown { .. } => drive.thrown.push(at),
                Event::Returned { .. } => drive.returned += 1,
                Event::Tricked { .. } => drive.tricks += 1,
                Event::Banked { points, .. } => drive.banked += points,
                _ => {}
            }
        }
        if drive.laps.len() == laps {
            break;
        }
    }
    (drive, world)
}

fn held(world: &World, along: f32, most: f32, round: f32) -> Input {
    let body = world.body();
    let speed = body.vel.length();
    let ahead = body.turn.apply(vec3(1.0, 0.0, 0.0));
    let to = track::way(along + 24.0 + speed * 0.25).0;
    let bend = wrapped((to - body.pos.ground()).angle() - ahead.ground().angle());
    // How far the way turns in what it needs to slow down.
    let turns = wrapped(track::way(along + 30.0 + speed * 0.7).1 - track::way(along).1).abs();
    let most = if turns > 0.5 { most.min(round) } else { most };
    let mut input = Input {
        a: speed < most,
        down: speed > most * 1.15 && world.ride().air == 0,
        left: bend < -0.05,
        right: bend > 0.05,
        b: world.seat(0).is_some_and(|seat| seat.rider != atv::crash::Rider::On),
        ..Input::NONE
    };
    if world.ride().air > 8 {
        // The slope it will come down on, against the nose.
        let from = body.pos.ground() + body.vel.ground() * 0.25;
        let way = body.vel.ground().normalized();
        let slope = (bmx::ground(from + way * 8.0) - bmx::ground(from - way * 8.0)) / 16.0;
        let nose = ahead.z / ahead.ground().length().max(0.1);
        if nose > slope + 0.12 {
            input = input.holding(atv::LEAN_FORWARD);
        } else if nose < slope - 0.12 {
            input = input.holding(atv::LEAN_BACK);
        }
    }
    input
}

/// Runs each on a thread of its own.
fn each<T: Send>(count: usize, run: impl Fn(usize) -> T + Sync) -> Vec<T> {
    std::thread::scope(|scope| {
        let run = &run;
        let all: Vec<_> = (0..count).map(|index| scope.spawn(move || run(index))).collect();
        all.into_iter().map(|one| one.join().expect("a drive")).collect()
    })
}

#[test]
fn the_file_is_what_the_code_gives() {
    let file = include_str!("../assets/bmx.mesh").replace("\r\n", "\n");
    assert!(file == track::mesh_file(), "run `cargo run -q --release --example land`");
}

#[test]
fn a_wheel_stands_on_what_is_drawn() {
    let assets = Assets::of::<World>().unwrap_or_else(|errors| panic!("{errors}"));
    let mut corners = 0;
    for mesh in assets.meshes() {
        let Some(place) = track::place_of(mesh.name()) else { continue };
        for corner in mesh.corners() {
            let at = place + vec3(corner.x, corner.y, corner.height);
            // A corner made where a line cuts a triangle is brought to hundredths.
            let ground = bmx::ground(at.ground());
            assert!((ground - at.z).abs() < 0.04, "{} at {at:?}, the ground at {ground}", mesh.name());
            corners += 1;
        }
    }
    assert!(corners > track::CORNERS.0 * track::CORNERS.1);
}

#[test]
fn the_way_is_one_closed_line_with_no_step_in_it() {
    let long = track::length();
    let mut last = track::way(0.0).0;
    let mut high = bmx::ground(last);
    for step in 1..=(long / 5.0) as u32 {
        let at = track::way(step as f32 * 5.0).0;
        assert!(at.distance(last) < 6.0, "{last:?} to {at:?}");
        assert!(track::inside(at) > 60.0);
        let now = bmx::ground(at);
        assert!((now - high).abs() < 4.6, "from {high} to {now} at {at:?}");
        (last, high) = (at, now);
    }
    assert!(last.distance(track::way(0.0).0) < 6.0);
    // Its gate and its checkpoints lie on it in their order.
    let run = &RUNS[LAP];
    assert_eq!((run.map, run.gate), (Map::Bmx, bmx::GATE));
    let mut from = 100.0;
    for place in run.places {
        let nearest = (0..(long / 5.0) as u32)
            .map(|step| step as f32 * 5.0 + 101.0)
            .min_by(|a, b| {
                place.distance(track::way(*a).0).total_cmp(&place.distance(track::way(*b).0))
            })
            .expect("the way");
        assert!(place.distance(track::way(nearest).0) < 12.0, "{place:?}");
        assert!(nearest > from || *place == run.gate, "{place:?} is not after the last");
        from = nearest;
    }
}

#[test]
fn what_stands_there_is_beside_the_way_and_inside_the_fence() {
    for thing in bmx::things() {
        let at = thing.pos.ground();
        assert!(track::inside(at) > 30.0, "{thing:?}");
        if thing.name != "start_gate" {
            assert!(track::spot(at).off > 9.0, "{thing:?} is on the way");
        }
    }
    for seat in 0..SEATS {
        let (at, _) = bmx::in_the_pits(seat);
        assert!(track::spot(at.ground()).off > 26.0, "seat {seat} waits on the way");
        assert!(track::spot(bmx::on_the_hill(seat).0.ground()).off < -14.0);
    }
}

#[test]
fn every_vehicle_laps_it() {
    let wrong: Vec<String> = each(Kind::ALL.len() * 2, |index| {
        let (kind, most) = (Kind::ALL[index % 4], [115.0, 150.0][index / 4]);
        let (drive, _) = lapped(kind, 2, most, 32.0);
        (drive.laps.len() < 2 || drive.returned > 0).then(|| format!("{kind:?} at {most}: {drive:?}"))
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn the_quad_and_the_bike_lap_it_with_their_riders_on() {
    // A spread of speeds and starts: how one meets the jumps is a matter of
    // rhythm, and one ride alone says little.
    for (kind, most) in [(Kind::Quad, 4), (Kind::Bike, 0)] {
        let wrong: Vec<String> = each(16, |index| {
            let (behind, fast) = (32.0 + (index / 4) as f32 * 8.0, 110.0 + (index % 4) as f32 * 10.0);
            let (drive, _) = lapped(kind, 2, fast, behind);
            assert_eq!(drive.laps.len(), 2, "{kind:?} at {fast} from {behind}: {drive:?}");
            (!drive.thrown.is_empty()).then(|| format!("at {fast} from {behind}: {drive:?}"))
        })
        .into_iter()
        .flatten()
        .collect();
        assert!(wrong.len() <= most, "{kind:?} throws in {} of 16: {wrong:#?}", wrong.len());
    }
}

#[test]
fn its_jumps_leave_room_for_a_trick() {
    for (kind, most) in [(Kind::Quad, 4), (Kind::Bike, 0)] {
        let drives = each(16, |index| {
            let (behind, fast) = (32.0 + (index / 4) as f32 * 8.0, 110.0 + (index % 4) as f32 * 10.0);
            rode(kind, 2, fast, behind, true).0
        });
        for drive in &drives {
            assert_eq!(drive.laps.len(), 2, "{kind:?}: {drive:?}");
            let clean = drive.thrown.is_empty();
            assert!(!clean || drive.tricks >= 6 && drive.banked > 0, "{kind:?}: {drive:?}");
        }
        let thrown = drives.iter().filter(|drive| !drive.thrown.is_empty()).count();
        assert!(thrown <= most, "{kind:?} throws in {thrown} of 16: {drives:?}");
    }
}

#[test]
fn the_fence_holds_whoever_drives_at_it() {
    let middle = track::SIZE * 0.5;
    let tries: Vec<(Kind, Vec2, f32)> = (Kind::ALL.into_iter())
        .flat_map(|kind| {
            [
                (kind, vec2(middle.x, 260.0), -1.5),
                (kind, vec2(830.0, 735.0), 1.6),
                (kind, vec2(470.0, 505.0), 3.1),
                (kind, vec2(1000.0, 505.0), 0.1),
                // Off the end of two straights, over their banks.
                (kind, vec2(700.0, 160.0), 0.0),
                (kind, vec2(700.0, 620.0), 0.0),
            ]
        })
        .collect();
    let out: Vec<String> = each(tries.len(), |index| {
        let (kind, from, heading) = tries[index];
        let mut world = on_the_track(kind);
        let mut events = Vec::new();
        world.step_players(&alone(Input::NONE), &mut events);
        put(&mut world, from, heading);
        for _ in 0..420 {
            world.step_players(&alone(Input { a: true, ..Input::NONE }), &mut events);
            world.check_invariants().unwrap_or_else(|wrong| panic!("{kind:?}: {wrong}"));
        }
        let returned = events.iter().any(|event| matches!(event, Event::Returned { .. }));
        let at = world.body().pos;
        (returned || track::inside(at.ground()) < 0.0)
            .then(|| format!("the {kind:?} from {from:?} is at {at:?}"))
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(out.is_empty(), "{out:#?}");
}

// ---- Going there -------------------------------------------------------------

fn press(world: &mut World, seat: usize, input: Input, others: Input) -> Vec<Event> {
    let mut events = Vec::new();
    let mut inputs = [others; SEATS];
    for held in [input, Input::NONE] {
        inputs[seat] = held;
        world.step_players(&inputs, &mut events);
        world.check_invariants().unwrap_or_else(|wrong| panic!("{wrong}"));
    }
    events
}

fn map_key() -> Input {
    Input::NONE.holding(MAP)
}

const GO: Input = Input { a: true, ..Input::NONE };

fn went(events: &[Event]) -> Option<Map> {
    events.iter().find_map(|event| match event {
        Event::Travelled { map } => Some(*map),
        _ => None,
    })
}

#[test]
fn one_who_plays_alone_picks_the_track_and_the_basin_again() {
    let mut world = World::new(1, Tuning { vehicle: Kind::Bike, ..Tuning::default() });
    world.challenges.seats[0].cans = 5;
    world.seats[0].as_mut().unwrap().tricks.best = 700;
    assert_eq!(went(&press(&mut world, 0, map_key(), Input::NONE)), None);
    assert_eq!(world.travel.seats[0].open, Some(Map::Bmx));
    // The buttons work the picker and not the vehicle.
    let stood = world.body().pos;
    press(&mut world, 0, Input { right: true, ..Input::NONE }, Input::NONE);
    assert_eq!(world.travel.seats[0].open, Some(Map::Basin));
    press(&mut world, 0, Input { up: true, ..Input::NONE }, Input::NONE);
    assert_eq!(world.travel.seats[0].open, Some(Map::Bmx));
    assert!((world.body().pos - stood).length() < 1.0);
    assert_eq!(went(&press(&mut world, 0, GO, Input::NONE)), Some(Map::Bmx));
    assert_eq!((world.start, world.ride().kind), (Start::Bmx, Kind::Bike));
    let (at, _) = bmx::on_the_hill(0);
    assert!((world.body().pos - at).ground().length() < 3.0, "{:?}", world.body().pos);
    // And it drives there.
    let mut events = Vec::new();
    for _ in 0..90 {
        world.step(&GO, &mut events);
    }
    assert!(events.iter().any(|event| matches!(event, Event::Started { run, .. } if *run as usize == LAP)));

    press(&mut world, 0, map_key(), Input::NONE);
    assert_eq!(went(&press(&mut world, 0, GO, Input::NONE)), Some(Map::Basin));
    assert_eq!((world.start, world.challenges.seats[0].cans), (Start::Middle, 5));
    assert!(world.challenges.seats[0].under.is_none());
    assert_eq!(world.seat(0).unwrap().tricks.best, 700);
}

#[test]
fn the_picker_closes_and_nobody_goes() {
    let mut world = World::new(1, Tuning::default());
    for close in [Input { b: true, ..Input::NONE }, map_key()] {
        press(&mut world, 0, map_key(), Input::NONE);
        assert_eq!(went(&press(&mut world, 0, close, Input::NONE)), None);
        let choice = world.travel.seats[0];
        assert!(choice.open.is_none() && choice.wants.is_none() && !choice.shut);
    }
    // Nor does one who picks where they are.
    press(&mut world, 0, map_key(), Input::NONE);
    press(&mut world, 0, Input { left: true, ..Input::NONE }, Input::NONE);
    assert_eq!(went(&press(&mut world, 0, GO, Input::NONE)), None);
    assert_eq!(world.start, Start::Middle);
}

#[test]
fn a_match_goes_when_more_than_half_of_who_rides_want_to() {
    let mut world = World::new(1, Tuning::default());
    // Three ride, and three have not touched a button.
    for seat in 0..3 {
        press(&mut world, seat, Input { b: true, ..Input::NONE }, Input::NONE);
    }
    press(&mut world, 2, map_key(), Input::NONE);
    assert_eq!(went(&press(&mut world, 2, GO, Input::NONE)), None);
    assert_eq!(world.wishes(Map::Bmx), (1, 3));
    // The others are told, and theirs opens on it.
    let mut list = DrawList::new();
    world.draw_seat(0, &mut list);
    let assets = Assets::of::<World>().unwrap_or_else(|errors| panic!("{errors}"));
    assert!(seen_at(&list, assets, World::CANVAS_SIZE).tag("vehicle", 0).is_some());
    press(&mut world, 0, map_key(), Input::NONE);
    assert_eq!(went(&press(&mut world, 0, GO, Input::NONE)), Some(Map::Bmx));
    // Who rides stands at the gate, clear of each other, and who does not in the pits.
    for seat in 0..SEATS {
        let at = world.body_of(seat).pos.ground();
        let place = if seat < 3 { bmx::on_the_hill(seat).0 } else { bmx::in_the_pits(seat).0 };
        assert!(at.distance(place.ground()) < 3.0, "seat {seat} is at {at:?}");
        assert_eq!(world.seat(seat).unwrap().ridden, seat < 3);
    }
    assert!(world.travel.seats.iter().all(|choice| choice.wants.is_none()));
}

#[test]
fn a_wish_to_go_ends_by_itself_and_with_who_had_it() {
    let mut world = World::new(1, Tuning::default());
    for seat in 0..2 {
        press(&mut world, seat, Input { b: true, ..Input::NONE }, Input::NONE);
    }
    press(&mut world, 1, map_key(), Input::NONE);
    press(&mut world, 1, GO, Input::NONE);
    assert_eq!(world.wishes(Map::Bmx), (1, 2));
    let mut later = world.clone();
    let mut events = Vec::new();
    for _ in 0..60 * 31 {
        later.step_players(&[Input::NONE; SEATS], &mut events);
    }
    assert_eq!(later.wishes(Map::Bmx), (0, 2));
    // One leaves who wanted it: the other does not go alone.
    let mut inputs = [Input::NONE; SEATS];
    inputs[1] = Input::AWAY;
    world.step_players(&inputs, &mut events);
    world.step_players(&inputs, &mut events);
    assert_eq!((world.wishes(Map::Bmx), world.start), ((0, 1), Start::Middle));
}

#[test]
fn six_of_the_largest_start_together_and_none_touches_another() {
    let mut world = World::new(1, Tuning { start: Start::Flat, ..Tuning::default() });
    // Each changes theirs until it is a truck.
    for _ in 0..3 {
        for seat in 0..SEATS {
            if world.seat(seat).unwrap().ride.kind != Kind::Truck {
                press(&mut world, seat, Input { start: true, ..Input::NONE }, Input::NONE);
            }
        }
        for _ in 0..60 {
            world.step_players(&[Input::NONE; SEATS], &mut Vec::new());
        }
    }
    for player in world.seats.iter().flatten() {
        assert!(player.ridden || player.ride.kind == Kind::Truck);
    }
    for seat in 0..SEATS {
        press(&mut world, seat, Input { b: true, ..Input::NONE }, Input::NONE);
    }
    for seat in 0..4 {
        press(&mut world, seat, map_key(), Input::NONE);
        press(&mut world, seat, GO, Input::NONE);
    }
    assert_eq!(world.start, Start::Bmx);
    let mut events = Vec::new();
    for _ in 0..120 {
        world.step_players(&[Input::NONE; SEATS], &mut events);
    }
    for seat in 0..SEATS {
        let (body, place) = (world.body_of(seat), bmx::on_the_hill(seat).0);
        assert!((body.pos - place).ground().length() < 5.0, "seat {seat} went to {:?}", body.pos);
        assert_eq!(world.seat(seat).unwrap().ride.grounded(), 4, "seat {seat}");
    }
    assert!(!events.iter().any(|event| matches!(event, Event::Struck { .. })), "{events:?}");
}

#[test]
fn the_picker_shows_and_the_vehicle_shows_on_the_hill() {
    let assets = Assets::of::<World>().unwrap_or_else(|errors| panic!("{errors}"));
    let mut world = on_the_track(Kind::Quad);
    press(&mut world, 0, map_key(), Input::NONE);
    let mut list = DrawList::new();
    world.draw(&mut list);
    assert!(list.tagged("map").count() >= 5);
    let seen = seen_at(&list, assets, World::CANVAS_SIZE);
    assert!(seen.tag("vehicle", 0).is_some_and(|own| own.seen > 100));
}

/// Puts the first seat's vehicle flat on its back, still, the lowest of it 3 units over the
/// ground, and says after how many steps it was first on its wheels again, if within 15 s.
fn righted(kind: Kind, at: Vec2, heading: f32, input: Input) -> Option<u32> {
    let mut world = on_the_track(kind);
    let mut events = Vec::new();
    // Its rider is on from the first button.
    for _ in 0..2 {
        world.step_players(&alone(Input { up: true, ..Input::NONE }), &mut events);
    }
    let vehicle = kind.vehicle();
    let turn = Turn3::about_z(heading) * Turn3::about(vec3(1.0, 0.0, 0.0), PI);
    // Its top is down: at nine places of it, how high the ground is over its middle's height.
    let half = vehicle.chassis * 0.5;
    let high = (0..9)
        .map(|k| {
            let (x, y) = ((k % 3) as f32 - 1.0, (k / 3) as f32 - 1.0);
            let place = turn.apply(vec3(x * half.x, y * half.y, half.z));
            bmx::ground(at + place.ground()) - place.z
        })
        .fold(f32::MIN, f32::max);
    world.physics.place(0, at.at_height(high + 3.0), turn);
    world.physics.set_velocity(0, Vec3::ZERO);
    world.physics.set_spin(0, Vec3::ZERO);
    (1..=900).find(|_| {
        world.step_players(&alone(input), &mut events);
        world.check_invariants().unwrap();
        world.body().turn.tilt() < 0.5 && world.ride().grounded() * 2 >= vehicle.wheels.len()
    })
}

/// Each vehicle on its back at places `apart` over the whole track, turned four ways, and
/// those that were never righted.
fn left_over(apart: f32, input: Input) -> (usize, Vec<String>) {
    let mut places = Vec::new();
    let (across, down) = ((track::SIZE.x / apart) as usize, (track::SIZE.y / apart) as usize);
    for index in 0..across * down {
        let at = vec2((index % across) as f32 + 0.5, (index / across) as f32 + 0.5) * apart;
        if track::inside(at) > 60.0 {
            places.push(at);
        }
    }
    let count = places.len() * 4;
    let left = each(Kind::ALL.len() * 4, |index| {
        let (kind, heading) = (Kind::ALL[index % 4], (index / 4) as f32 * 0.8);
        (places.iter())
            .filter(|at| righted(kind, **at, heading, input).is_none())
            .map(|at| format!("{kind:?} at {at:?}, turned {heading}"))
            .collect::<Vec<_>>()
    });
    (count * Kind::ALL.len(), left.concat())
}

/// A land is a surface, and the wheels of one flat on its back begin under it: they must
/// not press on its underside, or it is held down for good.
#[test]
fn one_on_its_back_anywhere_on_the_land_is_righted() {
    for input in [Input::NONE, Input { up: true, ..Input::NONE }, Input { up: true, left: true, ..Input::NONE }] {
        let (tried, left) = left_over(240.0, input);
        assert!(left.is_empty(), "{} of {tried} stay over with {input:?}: {left:#?}", left.len());
    }
}

#[test]
#[ignore = "it prints numbers and checks nothing"]
fn measure() {
    for (name, input) in [("nothing", Input::NONE), ("the gas", Input { up: true, ..Input::NONE })] {
        let (tried, left) = left_over(100.0, input);
        println!("on their backs with {name} held: {} of {tried} stay over {left:?}", left.len());
    }
    for most in [115.0, 130.0, 150.0, 170.0, 1000.0] {
        for (kind, (drive, _)) in Kind::ALL.iter().zip(each(4, |index| lapped(Kind::ALL[index], 2, most, 32.0))) {
            let laps: Vec<String> = drive.laps.iter().map(|&steps| format!("{:.1}", steps as f32 / 60.0)).collect();
            println!("{most} {kind:?}: laps {laps:?}, {drive:?}");
        }
    }
}

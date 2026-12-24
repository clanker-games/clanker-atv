//! What there is to do in the basin can be done: each run is driven from its
//! gate to its end, each named jump is cleared, each can is where a vehicle
//! comes to it, and each player has their own of all of it.

use atv::basin::{self, THINGS, shape};
use atv::challenges::{CANS, LEAPS, Leap, RUNS, Run, medal};
use atv::ride::{Kind, wrapped};
use atv::{Event, Map, SEATS, Start, Tuning, World};
use engine::prelude::*;

/// How many of the runs are the basin's: the first of them. `tests/bmx.rs` has the other.
const RUNS_HERE: usize = 6;

/// A basin with the first seat's vehicle at a place, and nobody else's in the way.
fn world(kind: Kind, from: Vec2, heading: f32) -> World {
    let tuning = Tuning { vehicle: kind, ..Tuning::default() };
    let mut world = World::new(1, tuning);
    let mut events = Vec::new();
    world.step_players(&inputs(Input::NONE), &mut events);
    put(&mut world, from, heading);
    world
}

fn put(world: &mut World, at: Vec2, heading: f32) {
    let ground = at.at_height(basin::ground(at) + 1.0);
    let World { physics, seats, .. } = world;
    let ride = &mut seats[0].as_mut().expect("the first seat").ride;
    ride.place(physics, ground, Turn3::about_z(heading));
}

/// One player's input, and every other seat away.
fn inputs(first: Input) -> [Input; SEATS] {
    let mut inputs = [Input::AWAY; SEATS];
    inputs[0] = first;
    inputs
}

/// The buttons a driver holds who heads for `to` no faster than `most`.
fn toward(world: &World, to: Vec2, most: f32) -> Input {
    let body = world.body();
    let ahead = body.turn.apply(vec3(1.0, 0.0, 0.0)).ground().angle();
    let bend = wrapped((to - body.pos.ground()).angle() - ahead);
    let speed = body.vel.length();
    let most = most * (1.0 - bend.abs() * 0.7).max(0.35);
    Input {
        // Not `up`, which tips the nose down in the air.
        a: speed < most,
        down: speed > most * 1.3,
        left: bend < -0.06,
        right: bend > 0.06,
        ..Input::NONE
    }
}

/// Drives a run through its gate to its end. The steps it took, or where it was lost.
fn driven(kind: Kind, run: usize, most: f32) -> Result<u32, String> {
    let of: &Run = &RUNS[run];
    let way = Vec2::from_angle(of.heading);
    let mut world = world(kind, of.gate - way * 110.0, of.heading);
    let mut events = Vec::new();
    let mut line = vec![of.gate + way * 40.0];
    // Where it bends between two checkpoints a driver sees the way.
    match of.name {
        "CANYON RUN" => {
            line.extend(shape::CANYON[1..].iter().map(|&(at, _)| at + vec2(23.0, 23.0)));
            line.extend(&of.places[4..]);
        }
        "RING ROAD" => {
            let ring = &shape::ring()[..shape::ring().len() - 1];
            let near = |at: &usize| (ring[*at].distance(of.gate + way * 200.0) * 10.0) as u32;
            let first = (0..ring.len()).min_by_key(near).expect("the road");
            line.extend((0..ring.len()).step_by(2).map(|step| ring[(first + step) % ring.len()]));
            line.push(of.gate);
        }
        _ => line.extend(of.places),
    }
    let (mut next, mut stands) = (0, 0);
    for _ in 0..60 * 150 {
        let at = world.body().pos.ground();
        if next + 1 < line.len() && at.distance(line[next]) < 60.0 {
            next += 1;
        }
        // Stuck against something, it goes back a little.
        stands = if world.body().vel.length() < 12.0 || stands > 90 { stands + 1 } else { 0 };
        let mut input = toward(&world, line[next], most);
        if stands > 90 {
            input = Input { down: true, left: true, ..Input::NONE };
            stands = if stands > 160 { 0 } else { stands };
        }
        world.step_players(&inputs(input), &mut events);
        world.check_invariants()?;
        for event in events.drain(..) {
            if let Event::Finished { run: done, steps, best, .. } = event {
                assert!(best && done as usize == run && world.challenges.seats[0].bests[run] == steps);
                return Ok(steps);
            }
        }
    }
    Err(format!("the {kind:?} was lost in {} at {:?}, for {:?}", of.name, world.body().pos, line[next]))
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
fn every_run_is_driven_from_its_gate_to_its_end_by_every_vehicle() {
    let lost: Vec<String> = each(RUNS_HERE * Kind::ALL.len(), |index| {
        driven(Kind::ALL[index % 4], index / 4, 150.0).err()
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(lost.is_empty(), "{lost:#?}");
}

#[test]
fn every_run_has_a_gate_that_faces_its_way() {
    let gates: Vec<_> = THINGS.iter().filter(|thing| thing.name == "start_gate").collect();
    let here: Vec<&Run> = RUNS.iter().filter(|run| run.map == Map::Basin).collect();
    assert_eq!((gates.len(), RUNS_HERE), (here.len(), here.len()));
    for (gate, run) in gates.into_iter().zip(here) {
        assert_eq!((gate.at, gate.turn), (run.gate, run.heading), "{}", run.name);
        assert!(run.places.len() > 3 && run.gold > 5.0);
    }
}

/// Goes flat out along a leap's line from `back` units before it.
fn leapt(kind: Kind, leap: &Leap, back: f32) -> (Vec<Event>, World) {
    let way = (leap.to - leap.from).normalized();
    let mut world = world(kind, leap.from - way * back, way.angle());
    let (mut events, mut all) = (Vec::new(), Vec::new());
    let mut rode = 0;
    for _ in 0..900 {
        let to = leap.to + way * 400.0;
        let input = toward(&world, to, 1000.0);
        world.step_players(&inputs(input), &mut events);
        all.append(&mut events);
        let past = (world.body().pos.ground() - leap.to).dot(way) > -40.0;
        rode += u32::from(past && world.ride().grounded() > 0);
        if rode > 60 {
            break;
        }
    }
    (all, world)
}

/// How far back the way in to each leap is clear: a hill's top is short.
fn run_up(leap: &Leap) -> f32 {
    if leap.name.starts_with("TOWER") {
        190.0
    } else if leap.name == "PARK BIG AIR" {
        1110.0
    } else {
        430.0
    }
}

#[test]
fn every_named_jump_is_cleared_and_landed_by_the_quad_and_the_bike() {
    const KINDS: [Kind; 2] = [Kind::Quad, Kind::Bike];
    // From a little further back and less far, which changes how it bounces on the way.
    const BACKS: [f32; 4] = [0.0, 15.0, 30.0, 50.0];
    let missed: Vec<String> = each(LEAPS.len() * KINDS.len() * BACKS.len(), |index| {
        let leap = &LEAPS[index % LEAPS.len()];
        let index = index / LEAPS.len();
        let (kind, less) = (KINDS[index % KINDS.len()], BACKS[index / KINDS.len()]);
        let (events, world) = leapt(kind, leap, run_up(leap) - less);
        let is_it = |event: &Event| {
            matches!(event, Event::Leapt { leap: one, .. } if LEAPS[*one as usize].name == leap.name)
        };
        let clear = events.iter().any(is_it);
        // What comes after it is counted is not the jump: flat out, the camel's back throws one.
        let mut before = events.iter().take_while(|event| !is_it(event));
        let thrown = before.any(|event| matches!(event, Event::Thrown { .. }));
        (!clear || thrown).then(|| {
            format!("{} by the {kind:?} from {less} less: ends at {:?}, {events:?}", leap.name, world.body().pos)
        })
    })
    .into_iter()
    .flatten()
    .collect();
    assert!(missed.is_empty(), "{missed:#?}");
}

#[test]
fn every_can_is_in_the_open_a_little_over_what_is_driven_on() {
    let world = World::new(1, Tuning::default());
    for (at, over) in CANS {
        let ground = basin::ground(at);
        assert!(shape::inside_walls(at) > 0.0, "{at:?} is in the walls");
        let middle = at.at_height(ground + over);
        // Nothing stands where it hangs, and it can be come at from some side.
        let open = (0..8_u8)
            .filter(|&way| {
                let way = Vec2::from_angle(f32::from(way) * std::f32::consts::FRAC_PI_4);
                let from = middle + (way * 60.0).at_height(8.0);
                world.physics.ray(from, middle, None).is_none()
            })
            .count();
        assert!(open >= 2, "the can at {at:?} is open to {open} sides of 8");
    }
}

#[test]
fn a_can_is_found_once_and_by_the_one_who_drives_into_it() {
    let (at, _) = CANS[1];
    let mut world = World::new(1, Tuning::default());
    let mut events = Vec::new();
    let gas = Input { up: true, ..Input::NONE };
    let mut held = [Input::NONE; SEATS];
    held[0] = gas;
    world.step_players(&held, &mut events);
    put(&mut world, at, 0.0);
    for _ in 0..30 {
        world.step_players(&held, &mut events);
    }
    let found = events.iter().filter(|event| matches!(event, Event::Found { vehicle: 0, can: 1 }));
    assert_eq!(found.count(), 1);
    let cans: Vec<u32> = world.challenges.seats.iter().map(|seat| seat.cans).collect();
    assert_eq!(cans, [2, 0, 0, 0, 0, 0]);
    // Whoever takes the seat after them has all of them to find.
    held[0] = Input::AWAY;
    world.step_players(&held, &mut events);
    assert_eq!(world.challenges.seats[0].cans, 0);
}

#[test]
fn a_run_ends_that_nobody_drives() {
    let run = &RUNS[5];
    let way = Vec2::from_angle(run.heading);
    let mut world = world(Kind::Quad, run.gate - way * 60.0, run.heading);
    let mut events = Vec::new();
    let gas = Input { up: true, ..Input::NONE };
    for _ in 0..150 {
        world.step_players(&inputs(gas), &mut events);
    }
    assert!(world.challenges.seats[0].under.is_some(), "{events:?}");
    for _ in 0..60 * 45 {
        world.step_players(&inputs(Input { b: true, ..Input::NONE }), &mut events);
    }
    assert!(world.challenges.seats[0].under.is_none());
}

#[test]
fn a_medal_is_for_a_time_and_none_for_a_slow_one() {
    let run = &RUNS[0];
    let steps = |share: f32| (run.gold * share * 60.0) as u32;
    let medals = [0.99, 1.1, 1.3, 2.0].map(|share| medal(run, steps(share)));
    assert_eq!(medals, [Some("GOLD"), Some("SILVER"), Some("BRONZE"), None]);
}

/// On a run the next checkpoint is drawn, and the picture says how far it is, whichever way
/// the vehicle faces.
#[test]
fn the_way_to_the_next_checkpoint_shows_from_every_side() {
    let mut world = world(Kind::Quad, RUNS[1].gate - Vec2::from_angle(RUNS[1].heading) * 60.0, RUNS[1].heading);
    let mut events = Vec::new();
    for _ in 0..100 {
        world.step_players(&inputs(Input { up: true, ..Input::NONE }), &mut events);
    }
    assert!(world.next_places(0).is_some(), "{events:?}");
    for turn in 0..8_u8 {
        world.seats[0].as_mut().unwrap().view = f32::from(turn) * 0.78 - 3.1;
        let mut d = DrawList::new();
        world.draw(&mut d);
        assert!(d.tagged("next").count() >= 5, "turned {turn}");
    }
}

#[test]
fn every_new_start_goes_through_its_gate() {
    for (start, run) in [(Start::Dunes, 2), (Start::Climb, 3), (Start::Camel, 4)] {
        let mut world = World::new(1, Tuning { start, ..Tuning::default() });
        let mut events = Vec::new();
        for _ in 0..180 {
            world.step(&Input { up: true, ..Input::NONE }, &mut events);
        }
        let began = events.iter().any(|event| matches!(event, Event::Started { run: one, .. } if *one == run));
        assert!(began, "{start:?}: {events:?}");
    }
}

#[test]
#[ignore = "it prints numbers and checks nothing"]
fn measure() {
    for most in [150.0, 190.0, 1000.0] {
        let all = each(RUNS_HERE * Kind::ALL.len(), |index| driven(Kind::ALL[index % 4], index / 4, most));
        for (index, drive) in all.into_iter().enumerate() {
            let said = drive.map(|steps| format!("{:.1} s", steps as f32 / 60.0));
            println!("{most} {:?} {}: {said:?}", Kind::ALL[index % 4], RUNS[index / 4].name);
        }
    }
    for leap in &LEAPS {
        for kind in Kind::ALL {
            let (events, world) = leapt(kind, leap, run_up(leap));
            let told: Vec<_> = (events.iter())
                .filter(|event| matches!(event, Event::Leapt { .. } | Event::Landed { .. } | Event::Struck { .. }))
                .collect();
            println!("{} {kind:?} to {:?}: {told:?}", leap.name, world.body().pos);
        }
    }
}

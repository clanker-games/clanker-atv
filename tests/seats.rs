//! The seats of a match: each player drives their own vehicle and sees it, one
//! who leaves takes it with them, one who comes finds room, and a vehicle is
//! changed only where the next one fits.

use atv::ride::Kind;
use atv::{Event, SEATS, Start, Tuning, World};
use engine::parts::check_gpu;
use engine::prelude::*;
use engine::seen_at;

/// The inputs of a step: `played` seats hold nothing and the rest are away.
fn seated(played: usize) -> [Input; SEATS] {
    std::array::from_fn(|seat| if seat < played { Input::NONE } else { Input::AWAY })
}

fn gas() -> Input {
    Input { up: true, ..Input::NONE }
}

fn steps(world: &mut World, inputs: &[Input; SEATS], count: u32) -> Vec<Event> {
    let mut events = Vec::new();
    for _ in 0..count {
        world.step_players(inputs, &mut events);
        world.check_invariants().unwrap_or_else(|wrong| panic!("{wrong}"));
    }
    events
}

fn flat() -> World {
    World::new(1, Tuning { start: Start::Flat, ..Tuning::default() })
}

#[test]
fn seats_no_one_plays_have_no_vehicle() {
    let mut world = World::new(1, Tuning::default());
    let events = steps(&mut world, &seated(2), 1);
    let left: Vec<Event> = (2..SEATS as u32).map(|vehicle| Event::Left { vehicle }).collect();
    assert_eq!(events, left);
    assert_eq!(world.riding().count(), 2);
    assert!(world.seat(1).is_some() && world.seat(2).is_none());
}

#[test]
fn each_player_drives_their_own_vehicle_and_no_other() {
    for driver in 0..SEATS {
        let mut world = World::new(1, Tuning::default());
        let before = world.clone();
        let mut inputs = seated(SEATS);
        inputs[driver] = gas();
        steps(&mut world, &inputs, 60);
        for seat in 0..SEATS {
            let went = (world.body_of(seat).pos - before.body_of(seat).pos).length();
            assert_eq!(went > 5.0, seat == driver, "seat {seat} went {went} as {driver} drove");
            assert_eq!(world.seat(seat).unwrap().ridden, seat == driver);
        }
    }
}

#[test]
fn each_seat_sees_its_own_vehicle_and_its_own_paint() {
    // One is drawn from behind its seat, near the middle, whoever else is by.
    let mut world = World::new(1, Tuning::default());
    steps(&mut world, &seated(SEATS), 30);
    let assets = engine::assets::Assets::of::<World>().unwrap_or_else(|errors| panic!("{errors}"));
    for seat in 0..SEATS as u32 {
        let mut list = DrawList::new();
        world.draw_seat(seat, &mut list);
        check_gpu::<World>(&list).unwrap_or_else(|why| panic!("seat {seat}: {why}"));
        let seen = seen_at(&list, assets, World::CANVAS_SIZE);
        let own = seen.tag("vehicle", seat).expect("their vehicle is drawn");
        assert!(own.seen > 300 && own.off == 0.0, "seat {seat} sees {} of theirs", own.seen);
    }
}

#[test]
fn a_seat_no_one_plays_still_has_a_picture() {
    let mut world = World::new(1, Tuning::default());
    steps(&mut world, &seated(1), 1);
    for seat in 0..SEATS as u32 {
        let mut list = DrawList::new();
        world.draw_seat(seat, &mut list);
        check_gpu::<World>(&list).unwrap_or_else(|why| panic!("seat {seat}: {why}"));
    }
    // And the first may be the one to leave.
    let mut inputs = seated(2);
    inputs[0] = Input::AWAY;
    steps(&mut world, &inputs, 30);
    assert!(world.seat(0).is_none() && world.seat(1).is_some());
    world.draw(&mut DrawList::new());
    world.goals(&mut Goals::default());
}

#[test]
fn others_are_named_once_they_ride_wherever_they_are() {
    let named = |world: &World, seat: u32| {
        let mut list = DrawList::new();
        world.draw_seat(seat, &mut list);
        (list.commands().iter())
            .filter_map(|command| command.tag.filter(|tag| tag.kind == "name"))
            .map(|tag| tag.id)
            .collect::<std::collections::BTreeSet<u32>>()
    };
    let mut world = World::new(1, Tuning::default());
    steps(&mut world, &seated(SEATS), 1);
    assert!(named(&world, 0).is_empty(), "a parked vehicle has a name");
    let mut inputs = seated(3);
    (inputs[0], inputs[1]) = (gas(), gas());
    steps(&mut world, &inputs, 60);
    // Seat 0 sees seat 1, seat 1 sees seat 0, and the third sees both.
    assert_eq!(named(&world, 0), [1].into());
    assert_eq!(named(&world, 1), [0].into());
    assert_eq!(named(&world, 2), [0, 1].into());
    // Behind the camera, too.
    world.physics.place(1, world.body().pos - vec3(900.0, 0.0, -200.0), Turn3::NONE);
    assert_eq!(named(&world, 0), [1].into());
}

#[test]
fn one_who_leaves_is_gone_and_comes_back_where_there_is_room() {
    let mut world = World::new(1, Tuning::default());
    steps(&mut world, &seated(3), 30);
    let events = steps(&mut world, &seated(2), 10);
    assert_eq!(events, [Event::Left { vehicle: 2 }]);
    // The first parks on the third's place while they are gone.
    let (taken, turn) = Start::Middle.slot(2);
    world.physics.place(0, taken + vec3(0.0, 0.0, 5.0), turn);
    steps(&mut world, &seated(2), 60);
    let events = steps(&mut world, &seated(3), 60);
    assert_eq!(events[0], Event::Joined { vehicle: 2 });
    assert!(!events.iter().any(|event| matches!(event, Event::Struck { .. })), "{events:?}");
    let apart = (world.body_of(2).pos - world.body_of(0).pos).length();
    assert!(apart > 35.0, "they came {apart} from another");
}

#[test]
fn a_button_held_while_joining_is_not_pressed() {
    let mut world = flat();
    steps(&mut world, &seated(1), 5);
    let mut inputs = seated(2);
    inputs[1] = Input { start: true, ..Input::NONE };
    let events = steps(&mut world, &inputs, 5);
    assert!(!events.iter().any(|event| matches!(event, Event::Swapped { .. })), "{events:?}");
}

#[test]
fn a_vehicle_is_changed_only_standing_and_where_the_next_one_fits() {
    let start = Input { start: true, ..Input::NONE };
    let with = |input: Input| {
        let mut inputs = seated(2);
        inputs[0] = input;
        inputs
    };
    // Every kind changes to the next in its place, and settles there.
    let mut world = flat();
    steps(&mut world, &seated(2), 30);
    let place = world.body().pos;
    for kind in [Kind::Bike, Kind::Buggy, Kind::Truck, Kind::Quad] {
        let events = steps(&mut world, &with(start), 1);
        assert!(events.contains(&Event::Swapped { vehicle: 0, kind }), "{events:?}");
        steps(&mut world, &seated(2), 90);
        assert_eq!(world.ride().kind, kind);
        assert_eq!(world.ride().grounded(), kind.vehicle().wheels.len());
        let went = (world.body().pos - place).ground().length();
        assert!(went < 3.0, "the {kind:?} went {went}");
    }
    // Not at speed.
    steps(&mut world, &with(gas()), 120);
    let events = steps(&mut world, &with(start), 1);
    assert!(!events.contains(&Event::Swapped { vehicle: 0, kind: Kind::Bike }), "{events:?}");
    // Nor into one that stands beside it: a buggy here cannot be a truck.
    let mut world = World::new(1, Tuning { vehicle: Kind::Buggy, start: Start::Flat, ..Tuning::default() });
    steps(&mut world, &seated(2), 30);
    assert_eq!(world.next_kind(0), Some(Kind::Truck));
    let near = world.body().pos + vec3(0.0, 15.0, 0.0);
    world.physics.place(1, near.ground().at_height(world.body_of(1).pos.z), Turn3::NONE);
    assert_eq!(world.next_kind(0), None);
}

#[test]
fn players_who_come_go_and_mash_every_button_keep_the_world_whole() {
    // The engine's fuzz makes no seat away without shared worlds, so this does.
    for seed in 0..6 {
        let mut rng = Rng::new(seed);
        let start = Start::BASIN[seed as usize % Start::BASIN.len()];
        let mut world = World::new(seed, Tuning { start, ..Tuning::default() });
        let mut inputs = seated(SEATS);
        for frame in 0..1500 {
            for input in &mut inputs {
                if rng.chance(0.03) {
                    let held = |rng: &mut Rng, share: f32| rng.chance(share);
                    *input = Input {
                        up: held(&mut rng, 0.7),
                        down: held(&mut rng, 0.2),
                        left: held(&mut rng, 0.3),
                        right: held(&mut rng, 0.3),
                        b: held(&mut rng, 0.2),
                        start: held(&mut rng, 0.3),
                        ..Input::NONE
                    };
                    if rng.chance(0.15) {
                        *input = Input::AWAY;
                    }
                }
            }
            world.step_players(&inputs, &mut Vec::new());
            if let Err(wrong) = world.check_invariants() {
                panic!("seed {seed}, frame {frame}: {wrong}");
            }
        }
    }
}

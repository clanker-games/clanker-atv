//! The bar of keys: the driving keys at the start of a ride and for whoever gets
//! nowhere, the tricks' in a jump with time for one, how to get back up, each
//! player's own on their own screen, and nothing at all the rest of the time.

use atv::keys::{BAR, Keys};
use atv::ride::Kind;
use atv::{MAP, SEATS, Start, Tuning, World};
use engine::prelude::*;

fn world(kind: Kind, start: Start) -> World {
    World::new(1, Tuning { vehicle: kind, start, ..Tuning::default() })
}

fn gas() -> Input {
    Input { up: true, ..Input::NONE }
}

fn steps(world: &mut World, input: Input, count: u32) {
    for _ in 0..count {
        world.step(&input, &mut Vec::new());
        world.check_invariants().unwrap_or_else(|wrong| panic!("{wrong}"));
    }
}

fn seconds(world: &mut World, input: Input, count: f32) {
    steps(world, input, (count * 60.0).round() as u32);
}

/// The bar of a seat as a player at the keyboard reads it.
fn bar(world: &World, seat: usize) -> String {
    BAR.line(&world.hints(seat), Device::Keyboard)
}

fn drives(world: &World) -> bool {
    bar(world, 0).contains("gas")
}

/// Whether anything is drawn where the bar is.
fn drawn(world: &World, seat: u32) -> bool {
    let mut list = DrawList::new();
    world.draw_seat(seat, &mut list);
    list.commands().iter().any(|command| {
        matches!(&command.op, Op::Rect { rect, .. } if *rect == BAR.band)
    })
}

/// One who has ridden so long that the bar has made way.
fn riding(kind: Kind, start: Start) -> World {
    let mut world = world(kind, start);
    steps(&mut world, gas(), 1);
    world.seats[0].as_mut().unwrap().keys.left = 0.0;
    world
}

#[test]
fn the_driving_keys_show_at_the_start_of_a_ride_and_then_make_way() {
    for kind in Kind::ALL {
        let mut world = world(kind, Start::Flat);
        let first = world.tuning.keys.first;
        // Parked they wait for the player, however long that is.
        seconds(&mut world, Input::NONE, first + 5.0);
        assert!(drives(&world) && drawn(&world, 0), "the {kind:?} parked: {}", bar(&world, 0));
        seconds(&mut world, gas(), first - 0.5);
        assert!(drives(&world) && drawn(&world, 0), "the {kind:?} soon after: {}", bar(&world, 0));
        seconds(&mut world, gas(), 1.0);
        assert_eq!(bar(&world, 0), "", "the {kind:?} later");
        assert!(!drawn(&world, 0), "the {kind:?} has an empty band");
    }
}

#[test]
fn one_who_stands_a_while_sees_them_again_with_the_map_and_the_next_vehicle() {
    let mut world = riding(Kind::Quad, Start::Flat);
    let shows = world.tuning.keys;
    steps(&mut world, Input::NONE, 5);
    assert_eq!(bar(&world, 0), "", "at once");
    seconds(&mut world, Input::NONE, shows.stuck + 1.0);
    let said = bar(&world, 0);
    for word in ["gas", "map", "next vehicle"] {
        assert!(said.contains(word), "{word} is not in {said}");
    }
    // And a while after they are on their way.
    seconds(&mut world, gas(), 1.0);
    assert!(drives(&world), "they went as it set off");
    seconds(&mut world, gas(), shows.after + 0.5);
    assert_eq!(bar(&world, 0), "");
}

#[test]
fn one_stuck_against_a_wall_sees_them_with_the_gas_held() {
    for kind in Kind::ALL {
        let mut world = riding(kind, Start::Flat);
        let pos = world.body().pos;
        world.physics.place(0, vec3(3950.0, pos.y, pos.z), Turn3::NONE);
        seconds(&mut world, gas(), 5.0);
        assert!(world.body().pos.x > 3900.0, "the {kind:?} is not at the wall");
        for step in 0..240 {
            steps(&mut world, gas(), 1);
            assert!(drives(&world), "the {kind:?} at {step}: {}", bar(&world, 0));
        }
    }
}

#[test]
fn another_vehicle_shows_its_keys_anew() {
    let mut world = riding(Kind::Quad, Start::Flat);
    seconds(&mut world, Input::NONE, 1.0);
    assert_eq!(bar(&world, 0), "");
    steps(&mut world, Input { start: true, ..Input::NONE }, 1);
    assert_eq!(world.ride().kind, Kind::Bike);
    let first = world.tuning.keys.first;
    seconds(&mut world, gas(), first - 1.0);
    assert!(drives(&world));
    seconds(&mut world, gas(), 1.5);
    assert_eq!(bar(&world, 0), "");
}

/// The bar's words at each step of a stretch with the gas held, and whether the
/// vehicle was off the ground.
fn along(world: &mut World, count: u32) -> Vec<(bool, String)> {
    (0..count)
        .map(|_| {
            steps(world, gas(), 1);
            (world.ride().air > 0, bar(world, 0))
        })
        .collect()
}

#[test]
fn a_long_jump_shows_the_tricks_until_it_lands_and_comes_and_goes_once() {
    for (kind, word) in [(Kind::Quad, "big trick"), (Kind::Bike, "big trick"), (Kind::Buggy, "roll"), (Kind::Truck, "roll")] {
        let mut world = riding(kind, Start::Jump);
        let said = along(&mut world, 520);
        let shown = |at: usize| said[at].1.contains(word);
        let came = (1..said.len()).filter(|at| shown(*at) && !shown(at - 1)).count();
        assert_eq!(came, 1, "the {kind:?}");
        let first = (0..said.len()).find(|at| shown(*at)).unwrap();
        let down = (first..said.len()).find(|at| !said[*at].0).unwrap();
        assert!(down - first > 24, "the {kind:?} had {} steps to read them", down - first);
        assert!((first..down).all(shown), "the {kind:?}: they went before it was down");
        assert!(!shown(down), "the {kind:?}: they stayed on the ground");
    }
}

#[test]
fn hops_over_bumps_show_nothing() {
    let mut hops = 0;
    for kind in Kind::ALL {
        let mut world = riding(kind, Start::Bumps);
        let said = along(&mut world, 480);
        hops += said.iter().filter(|(flies, _)| *flies).count();
        let first = said.iter().position(|(_, words)| !words.is_empty());
        assert_eq!(first, None, "the {kind:?}: {:?}", first.map(|at| &said[at].1));
    }
    assert!(hops > 100, "off the ground for {hops} steps in all");
}

#[test]
fn one_on_its_back_reads_how_to_get_up_and_no_tricks() {
    let mut world = riding(Kind::Truck, Start::Flat);
    let pos = world.body().pos;
    world.physics.place(0, pos + vec3(0.0, 0.0, 6.0), Turn3::about(vec3(1.0, 0.0, 0.0), 3.0));
    let mut seen = false;
    for _ in 0..90 {
        steps(&mut world, Input::NONE, 1);
        let said = bar(&world, 0);
        assert!(said.is_empty() || said.contains("get back up"), "{said}");
        seen |= said.contains("get back up");
    }
    assert!(seen);
}

#[test]
fn each_player_has_their_own_bar() {
    let mut world = world(Kind::Quad, Start::Flat);
    let mut inputs = [Input::NONE; SEATS];
    let play = |world: &mut World, inputs: &[Input; SEATS], count: f32| {
        for _ in 0..(count * 60.0) as u32 {
            world.step_players(inputs, &mut Vec::new());
        }
    };
    inputs[0] = gas();
    play(&mut world, &inputs, 5.0);
    // The second player comes to it five seconds later.
    inputs[1] = gas();
    play(&mut world, &inputs, 4.0);
    assert!(!drawn(&world, 0), "the first: {}", bar(&world, 0));
    assert!(drawn(&world, 1) && bar(&world, 1).contains("gas"), "the second: {}", bar(&world, 1));
}

#[test]
fn the_picker_of_maps_has_its_own_and_the_time_waits() {
    let mut world = world(Kind::Quad, Start::Flat);
    steps(&mut world, gas(), 1);
    let before = world.seat(0).unwrap().keys.left;
    steps(&mut world, Input::NONE.holding(MAP), 1);
    seconds(&mut world, Input::NONE, 20.0);
    assert!(bar(&world, 0).contains("choose"), "{}", bar(&world, 0));
    assert_eq!(world.seat(0).unwrap().keys.left, before);
}

#[test]
fn a_gamepad_reads_its_own_buttons() {
    let world = world(Kind::Quad, Start::Flat);
    let said = BAR.line(&world.hints(0), Device::Pad);
    assert!(said.contains("A gas") && said.contains("LB lean back"), "{said}");
}

#[test]
fn the_bar_moves_no_one() {
    // The same drive with the bar gone from the start and with it there for good.
    let drive = |first: f32| {
        let mut world = world(Kind::Bike, Start::Jump);
        world.tuning.keys.first = first;
        world.seats[0].as_mut().unwrap().keys = Keys::first(&world.tuning.keys);
        steps(&mut world, gas(), 400);
        world.physics
    };
    assert!(drive(0.0) == drive(600.0));
}

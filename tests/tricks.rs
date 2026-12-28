//! Tricks and combos: that each button does its own, that a rider goes there and
//! back without a jump, what is worth what, and what banks a combo or loses it.

use atv::crash::{Rider, ray_past_riders};
use atv::garage::{Figure, LENGTHS, LIMBS, Limb, Posing, SIDES, Trick, WheelPose, grips, posed};
use atv::ride::Kind;
use atv::tricks::{BIG_TRICK, Move, Said, TRICK};
use atv::{Event, LEAN_BACK, LEAN_FORWARD, SEATS, Start, Tuning, World};
use engine::parts::check_gpu;
use engine::prelude::*;

const OPEN: [Kind; 2] = [Kind::Quad, Kind::Bike];
const SHUT: [Kind; 2] = [Kind::Buggy, Kind::Truck];

const NONE: Input = Input::NONE;
const GAS: Input = Input { a: true, ..Input::NONE };
const LEFT: Input = Input { left: true, ..Input::NONE };
const RIGHT: Input = Input { right: true, ..Input::NONE };
const UP: Input = Input { up: true, ..Input::NONE };
const DOWN: Input = Input { down: true, ..Input::NONE };

fn world(kind: Kind, start: Start) -> World {
    World::new(1, Tuning { vehicle: kind, start, ..Tuning::default() })
}

fn steps(world: &mut World, input: Input, count: u32) -> Vec<Event> {
    let mut events = Vec::new();
    for _ in 0..count {
        world.step(&input, &mut events);
        world.check_invariants().unwrap_or_else(|wrong| panic!("{wrong}: {events:?}"));
    }
    events
}

/// The first seat's vehicle, sat on, in the air over the flat this high, going
/// ahead at 150 and up at `rise`.
fn flying(kind: Kind, high: f32, rise: f32) -> World {
    let mut world = world(kind, Start::Flat);
    steps(&mut world, GAS, 2);
    lift(&mut world, high, rise);
    world
}

fn lift(world: &mut World, high: f32, rise: f32) {
    world.physics.place(0, vec3(700.0, 1300.0, high), Turn3::NONE);
    world.physics.set_velocity(0, vec3(150.0, 0.0, rise));
    world.physics.set_spin(0, Vec3::ZERO);
    let seat = world.seats[0].as_mut().unwrap();
    // As if it had been in the air a while.
    seat.ride.air = 30;
    seat.held = (false, false);
    seat.held_slide = false;
}

/// The tricks done, by name, each with its turns.
fn done(events: &[Event]) -> Vec<(&'static str, u32)> {
    (events.iter())
        .filter_map(|event| match event {
            Event::Tricked { name, turns, .. } => Some((*name, *turns)),
            _ => None,
        })
        .collect()
}

fn banked(events: &[Event]) -> Option<(u32, u32)> {
    events.iter().find_map(|event| match event {
        Event::Banked { points, tricks, .. } => Some((*points, *tricks)),
        _ => None,
    })
}

fn has(events: &[Event], wanted: fn(&Event) -> bool) -> bool {
    events.iter().any(wanted)
}

fn is_lost(event: &Event) -> bool {
    matches!(event, Event::Lost { .. })
}

fn is_thrown(event: &Event) -> bool {
    matches!(event, Event::Thrown { .. })
}

/// Every trick of a rider with the way and the button that ask for it.
const ASKS: [(Input, Act, Trick); 8] = [
    (NONE, TRICK, Trick::NoHander),
    (LEFT, TRICK, Trick::CanCan),
    (UP, TRICK, Trick::Superman),
    (DOWN, TRICK, Trick::LazyBoy),
    (NONE, BIG_TRICK, Trick::HeelClicker),
    (RIGHT, BIG_TRICK, Trick::NacNac),
    (UP, BIG_TRICK, Trick::Cliffhanger),
    (DOWN, BIG_TRICK, Trick::Handstand),
];

#[test]
fn each_button_and_way_is_a_trick_of_its_own_there_and_back() {
    for kind in OPEN {
        for (way, button, trick) in ASKS {
            let mut world = flying(kind, 500.0, 60.0);
            // A tap, which goes all the way out by itself.
            let mut events = steps(&mut world, way.holding(button), 3);
            events.extend(steps(&mut world, NONE, 60));
            assert_eq!(done(&events), [(trick.name(), 1)], "the {kind:?}");
            let tricks = &world.seat(0).unwrap().tricks;
            assert_eq!(tricks.posing, Posing::default(), "they are not back from {trick:?}");
            assert_eq!(tricks.reach(), 0.0);
        }
    }
}

#[test]
fn a_trick_held_stays_out_and_earns_more() {
    let points = |hold: u32| {
        let mut world = flying(Kind::Bike, 500.0, 60.0);
        steps(&mut world, UP.holding(TRICK), hold);
        let figure = world.seat(0).unwrap().tricks.posing.now.expect("they are out");
        assert_eq!((figure.trick, figure.share), (Trick::Superman, 1.0));
        world.seat(0).unwrap().tricks.combo.as_ref().unwrap().points
    };
    let (short, long) = (points(20), points(80));
    assert!((long - short - 150.0).abs() < 5.0, "{short} then {long}");
}

#[test]
fn a_way_held_with_a_trick_does_not_turn_the_vehicle() {
    for kind in OPEN {
        for (way, button, trick) in ASKS {
            let mut world = flying(kind, 500.0, 60.0);
            steps(&mut world, way.holding(button), 50);
            let turned = world.body().turn;
            assert!(turned.tilt() < 0.35 && turned.heading().abs() < 0.05, "{kind:?} {trick:?}");
        }
    }
}

#[test]
fn gas_held_since_the_ground_picks_no_trick_and_pressed_anew_it_does() {
    let mut world = world(Kind::Quad, Start::Flat);
    steps(&mut world, UP, 60);
    world.physics.place(0, vec3(700.0, 1300.0, 400.0), Turn3::NONE);
    let mut events = steps(&mut world, UP, 20);
    events.extend(steps(&mut world, UP.holding(TRICK), 20));
    assert_eq!(done(&events), [("NO HANDER", 1)]);
    steps(&mut world, NONE, 30);
    let events = steps(&mut world, UP.holding(TRICK), 20);
    assert_eq!(done(&events), [("SUPERMAN", 1)]);
}

#[test]
fn no_trick_begins_on_the_ground_and_one_asked_for_early_waits_for_the_air() {
    let mut world = world(Kind::Quad, Start::Flat);
    steps(&mut world, GAS, 60);
    let events = steps(&mut world, GAS.holding(TRICK), 60);
    assert_eq!(done(&events), []);
    assert_eq!(world.seat(0).unwrap().tricks.posing, Posing::default());
    steps(&mut world, GAS, 5);
    // Asked for as the wheels leave the ground.
    steps(&mut world, GAS.holding(TRICK), 2);
    world.physics.place(0, vec3(700.0, 1300.0, 300.0), Turn3::NONE);
    let events = steps(&mut world, GAS, 60);
    assert_eq!(done(&events), [("NO HANDER", 1)]);
}

#[test]
fn a_short_hop_has_room_for_a_tapped_trick() {
    // 0.75 seconds up: a small jump.
    for kind in OPEN {
        let mut world = flying(kind, kind.vehicle().stands() + 1.0, 37.0);
        world.seats[0].as_mut().unwrap().ride.air = 1;
        let mut events = steps(&mut world, NONE.holding(TRICK), 3);
        events.extend(steps(&mut world, NONE, 200));
        assert_eq!(done(&events), [("NO HANDER", 1)], "the {kind:?}: {events:?}");
        assert!(!has(&events, is_thrown), "the {kind:?}: {events:?}");
        assert!(banked(&events).is_some(), "the {kind:?}: {events:?}");
    }
}

fn wheels(kind: Kind) -> Vec<WheelPose> {
    vec![WheelPose::default(); kind.vehicle().wheels.len()]
}

fn end(limbs: &[Limb; LIMBS], limb: usize) -> Vec3 {
    limbs[limb].at + limbs[limb].turn.apply(vec3(LENGTHS[limb], 0.0, 0.0))
}

#[test]
fn hands_that_hold_on_reach_the_bars_all_the_way() {
    for kind in OPEN {
        let (vehicle, wheels) = (kind.vehicle(), wheels(kind));
        let bars = grips(vehicle, &wheels);
        for trick in Trick::ALL.into_iter().filter(|trick| trick.holds_on()) {
            for right in [false, true] {
                for (step, age) in (0..=20_u8).flat_map(|step| [(step, 0), (step, 9), (step, 21)]) {
                    let share = f32::from(step) / 20.0;
                    let now = Some(Figure { trick, right, share });
                    let limbs = posed(vehicle, Vec2::ZERO, &wheels, &Posing { now, from: None, age });
                    for (from, grip) in SIDES.into_iter().zip(bars) {
                        let off = (end(&limbs, from + 1) - grip).length();
                        assert!(off < 0.6, "{kind:?} {trick:?} {right} at {share}: a hand is {off} off");
                    }
                }
            }
        }
    }
}

/// The most any part of a rider moves in a step from one posing to the next, the
/// place of its two ends, and the most it turns about its own length.
fn moved(a: &[Limb; LIMBS], b: &[Limb; LIMBS]) -> (f32, f32) {
    let mut most = (0.0_f32, 0.0_f32);
    for limb in 0..LIMBS {
        most.0 = most.0.max((a[limb].at - b[limb].at).length());
        // A sleeve is the same all round, and a boot is not.
        let arm = SIDES.iter().any(|from| (*from..from + 2).contains(&limb));
        for way in [vec3(1.0, 0.0, 0.0), vec3(0.0, 0.0, 1.0)].into_iter().take(if arm { 1 } else { 2 }) {
            let turned = a[limb].turn.apply(way).dot(b[limb].turn.apply(way));
            most.1 = most.1.max(1.0 - turned);
        }
    }
    most
}

#[test]
fn a_rider_goes_from_trick_to_trick_and_back_with_no_jump() {
    let mut wrong = Vec::new();
    for kind in OPEN {
        for (way, button, first) in ASKS {
            for (then, other, second) in ASKS {
                let mut world = flying(kind, 900.0, 60.0);
                let mut before = None;
                for step in 0..110 {
                    let input = match step {
                        0..30 => way.holding(button),
                        // Let go for a step, so the next is pressed anew.
                        30 => NONE,
                        31..70 => then.holding(other),
                        _ => NONE,
                    };
                    steps(&mut world, input, 1);
                    let seat = world.seat(0).unwrap();
                    let limbs = posed(
                        kind.vehicle(),
                        Vec2::ZERO,
                        &wheels(kind),
                        &seat.tricks.posing,
                    );
                    if let Some(before) = &before {
                        let (far, turned) = moved(before, &limbs);
                        let what = format!("{kind:?} {first:?} to {second:?}, step {step}");
                        // Straight from one to the other is a quicker move.
                        let most = if (31..62).contains(&step) { (4.8, 1.1) } else { (3.2, 0.75) };
                        if far > most.0 || turned > most.1 {
                            wrong.push(format!("{what}: {far:.1} and {turned:.2}"));
                        }
                    }
                    before = Some(limbs);
                }
            }
        }
    }
    assert!(wrong.is_empty(), "a part of the rider jumps, or spins about: {wrong:#?}");
}

#[test]
fn each_trick_looks_like_no_other() {
    for kind in OPEN {
        let limbs = |trick: Trick| {
            let now = Some(Figure { trick, right: true, share: 1.0 });
            posed(kind.vehicle(), Vec2::ZERO, &wheels(kind), &Posing { now, from: None, age: 8 })
        };
        let riders = ASKS.map(|(_, _, trick)| (trick, limbs(trick)));
        for (index, (one, a)) in riders.iter().enumerate() {
            for (other, b) in &riders[index + 1..] {
                let far = [3, 5, 7, 9].map(|limb| (end(a, limb) - end(b, limb)).length());
                let far: f32 = far.into_iter().sum();
                assert!(far > 8.0, "{kind:?}: {one:?} is {far} from {other:?}");
            }
        }
    }
}

#[test]
fn one_still_out_in_a_trick_as_they_land_is_thrown_and_loses_the_combo() {
    for kind in OPEN {
        for (way, button, trick) in ASKS {
            let mut world = flying(kind, 40.0, 20.0);
            let events = steps(&mut world, way.holding(button), 120);
            assert_eq!(done(&events)[0], (trick.name(), 1));
            assert!(has(&events, is_thrown) && has(&events, is_lost), "{kind:?} {trick:?}: {events:?}");
            assert_eq!(banked(&events), None);
            assert_ne!(world.seat(0).unwrap().rider, Rider::On);
        }
        // One who is back on the seat is not.
        let mut world = flying(kind, 40.0, 20.0);
        let mut events = steps(&mut world, UP.holding(TRICK), 20);
        events.extend(steps(&mut world, NONE, 200));
        assert!(!has(&events, is_thrown) && !has(&events, is_lost), "{kind:?}: {events:?}");
        assert!(banked(&events).is_some());
    }
}

/// Holds an input until the first seat has turned this far about a line of its
/// own, then lets go until it is down, and rides on.
fn turned(world: &mut World, input: Input, line: Vec3, far: f32) -> Vec<Event> {
    let (mut round, mut events) = (0.0, Vec::new());
    for _ in 0..900 {
        let hold = round < far && world.ride().air > 0;
        events.extend(steps(world, if hold { input } else { NONE }, 1));
        let body = world.body();
        round += body.spin.dot(body.turn.apply(line)).abs() * DT;
        if world.ride().air == 0 {
            break;
        }
    }
    events.extend(steps(world, NONE, 200));
    events
}

#[test]
fn a_flip_counts_each_time_round_and_the_next_is_worth_more() {
    let side = vec3(0.0, 1.0, 0.0);
    for kind in OPEN {
        for (lean, name) in [(LEAN_BACK, "BACKFLIP"), (LEAN_FORWARD, "FRONTFLIP")] {
            let mut world = flying(kind, 14.0, 110.0);
            let events = turned(&mut world, NONE.holding(lean), side, 5.95);
            assert_eq!(done(&events), [(name, 1)], "the {kind:?}: {events:?}");
            assert_eq!(banked(&events), Some((500, 1)), "the {kind:?}: {events:?}");
        }
        let mut world = flying(kind, 14.0, 200.0);
        let events = turned(&mut world, NONE.holding(LEAN_BACK), side, 12.2);
        assert_eq!(done(&events), [("BACKFLIP", 1), ("BACKFLIP", 2)], "the {kind:?}");
        let points = |event: &Event| match event {
            Event::Tricked { points, .. } => *points,
            _ => 0,
        };
        assert_eq!(events.iter().map(points).sum::<u32>(), 1500);
    }
    // Rocking to and fro is no flip.
    let mut world = flying(Kind::Quad, 900.0, 60.0);
    let mut events = Vec::new();
    for _ in 0..6 {
        events.extend(steps(&mut world, NONE.holding(LEAN_BACK), 30));
        events.extend(steps(&mut world, NONE.holding(LEAN_FORWARD), 30));
    }
    assert_eq!(done(&events), []);
}

#[test]
fn a_spin_goes_flat_round_finds_its_path_and_lands() {
    for kind in Kind::ALL {
        for (way, sign) in [(LEFT, -1.0), (RIGHT, 1.0)] {
            for (half_turns, far) in [(1, 2.7), (2, 5.8)] {
                let mut world = flying(kind, 14.0, 130.0);
                let input = Input { b: true, ..way };
                let events = turned(&mut world, input, vec3(0.0, 0.0, 1.0), far);
                let what = format!("the {kind:?}, {half_turns} to {sign}: {events:?}");
                assert_eq!(done(&events).last(), Some(&("SPIN", half_turns)), "{what}");
                assert!(!has(&events, is_thrown) && !has(&events, is_lost), "{what}");
                assert!(banked(&events).is_some(), "{what}");
            }
        }
    }
}

#[test]
fn a_slide_held_off_a_crest_is_no_spin() {
    let mut world = world(Kind::Quad, Start::Flat);
    let slide = Input { a: true, b: true, ..NONE };
    steps(&mut world, GAS, 60);
    steps(&mut world, slide, 5);
    world.physics.place(0, vec3(700.0, 1300.0, 300.0), Turn3::NONE);
    let heading = world.body().turn.heading();
    let events = steps(&mut world, Input { left: true, ..slide }, 50);
    assert_eq!(done(&events), []);
    assert!((world.body().turn.heading() - heading).abs() < 0.3);
}

#[test]
fn the_buggy_and_the_truck_roll_and_their_drivers_stay_in() {
    for kind in SHUT {
        for way in [LEFT, RIGHT] {
            let mut world = flying(kind, 20.0, 140.0);
            let input = way.holding(TRICK);
            let events = turned(&mut world, input, vec3(1.0, 0.0, 0.0), 5.6);
            assert_eq!(done(&events), [("BARREL ROLL", 1)], "the {kind:?}: {events:?}");
            // It may slide a little as it lands, which earns too.
            let points = banked(&events).map(|(points, _)| points);
            assert!(points.is_some_and(|points| (400..500).contains(&points)), "the {kind:?}: {events:?}");
        }
        // Half round is on its roof, and nothing is banked.
        let mut world = flying(kind, 12.0, 30.0);
        let events = turned(&mut world, LEFT.holding(TRICK), vec3(1.0, 0.0, 0.0), 9.0);
        assert!(!has(&events, is_thrown));
        assert_eq!(banked(&events), None, "the {kind:?}: {events:?}");
    }
    // The buggy's driver has a trick, and nobody sees the truck's.
    let mut world = flying(Kind::Buggy, 300.0, 60.0);
    assert_eq!(done(&steps(&mut world, NONE.holding(BIG_TRICK), 30)), [("HANDS UP", 1)]);
    let mut world = flying(Kind::Truck, 300.0, 60.0);
    assert_eq!(done(&steps(&mut world, NONE.holding(TRICK), 30)), []);
}

#[test]
fn a_combo_is_its_points_times_its_different_tricks_and_a_repeat_is_worth_less() {
    let mut world = flying(Kind::Bike, 700.0, 60.0);
    let tap = |world: &mut World, way: Input, button: Act| {
        steps(world, way.holding(button), 2);
        // It ends before it earns by being held.
        steps(world, NONE, 45);
        let combo = world.seat(0).unwrap().tricks.combo.clone().expect("a combo is on");
        (combo.points.round() as u32, combo.times(), combo.worth())
    };
    let worth = world.tuning.tricks.clone();
    assert_eq!((worth.no_hander, worth.superman, worth.repeat), (100.0, 180.0, 0.5));
    assert_eq!(tap(&mut world, NONE, TRICK), (100, 1, 100));
    assert_eq!(tap(&mut world, UP, TRICK), (280, 2, 560));
    assert_eq!(tap(&mut world, UP, TRICK), (370, 2, 740));
    assert_eq!(tap(&mut world, NONE, TRICK), (420, 2, 840));
}

/// Lets go until it has been on its wheels for a while.
fn down(world: &mut World) -> Vec<Event> {
    let (mut events, mut held) = (Vec::new(), 0);
    while held < 30 {
        events.extend(steps(world, NONE, 1));
        held += u32::from(world.ride().air == 0);
    }
    events
}

#[test]
fn the_next_jump_goes_on_with_a_combo_and_time_on_the_ground_banks_it() {
    for kind in OPEN {
        let mut world = flying(kind, 40.0, 40.0);
        let mut events = steps(&mut world, NONE.holding(TRICK), 2);
        events.extend(down(&mut world));
        assert_eq!(banked(&events), None, "the {kind:?}: {events:?}");
        // Off again before the time is up.
        lift(&mut world, 40.0, 40.0);
        events.extend(steps(&mut world, UP.holding(TRICK), 2));
        events.extend(down(&mut world));
        assert_eq!(banked(&events), None);
        events.extend(steps(&mut world, NONE, 150));
        assert_eq!(banked(&events), Some((560, 2)), "the {kind:?}: {events:?}");
        let tricks = &world.seat(0).unwrap().tricks;
        assert_eq!((tricks.best, &tricks.combo), (560, &None));
        assert!(matches!(tricks.said, Some((Said::Banked { points: 560, best: true, .. }, _))));
    }
}

#[test]
fn a_slide_keeps_a_combo_open() {
    let mut world = flying(Kind::Quad, 40.0, 40.0);
    steps(&mut world, NONE.holding(TRICK), 2);
    down(&mut world);
    let mut slid = 0;
    let mut events = Vec::new();
    for _ in 0..150 {
        let before = world.seat(0).unwrap().tricks.combo.as_ref().map(|combo| combo.points);
        events.extend(steps(&mut world, Input { a: true, b: true, right: true, ..NONE }, 1));
        let after = world.seat(0).unwrap().tricks.combo.as_ref().map(|combo| combo.points);
        slid += u32::from(after > before);
    }
    assert!(slid > 30, "it slid for {slid} steps: {events:?}");
    assert!(!has(&events, is_thrown), "{events:?}");
}

#[test]
fn a_flip_with_a_trick_in_it_is_both() {
    let mut world = flying(Kind::Bike, 14.0, 130.0);
    let (mut round, mut events) = (0.0_f32, Vec::new());
    for step in 0..400 {
        let mut input = NONE;
        if round < 5.95 {
            input = input.holding(LEAN_BACK);
        }
        if (20..60).contains(&step) {
            input = Input { up: true, ..input }.holding(BIG_TRICK);
        }
        events.extend(steps(&mut world, input, 1));
        round -= world.body().spin.dot(world.body().turn.apply(vec3(0.0, 1.0, 0.0))) * DT;
    }
    assert_eq!(done(&events), [("CLIFFHANGER", 1), ("BACKFLIP", 1)], "{events:?}");
    assert!(banked(&events).is_some_and(|(points, _)| points >= 1700), "{events:?}");
}

#[test]
fn a_combo_restores_and_runs_on_the_same_from_any_step() {
    let mut world = flying(Kind::Bike, 60.0, 80.0);
    for step in 0..260 {
        if step % 20 == 7 {
            let text = snapshot_json(&world, step);
            let mut back = restore::<World>(&text).expect("a snapshot restores").state;
            assert!(back == world, "it comes back otherwise at step {step}");
            let mut on = world.clone();
            for _ in 0..60 {
                on.step(&LEFT.holding(BIG_TRICK), &mut Vec::new());
                back.step(&LEFT.holding(BIG_TRICK), &mut Vec::new());
            }
            assert!(state_hash(&on) == state_hash(&back), "from step {step} it goes otherwise");
        }
        let input = if step % 60 < 30 { UP.holding(TRICK) } else { NONE.holding(LEAN_BACK) };
        world.step(&input, &mut Vec::new());
    }
}

/// The words of a seat's picture.
fn words(world: &World, seat: u32) -> Vec<String> {
    let mut d = DrawList::new();
    world.draw_seat(seat, &mut d);
    check_gpu::<World>(&d).unwrap_or_else(|why| panic!("{why}"));
    (d.commands().iter())
        .filter_map(|command| match &command.op {
            Op::Text { text, .. } => Some(text.to_string()),
            _ => None,
        })
        .collect()
}

#[test]
fn the_combo_shows_as_it_grows_and_what_became_of_it() {
    let mut world = flying(Kind::Quad, 40.0, 40.0);
    let shows = |world: &World, seat: u32, wanted: &str| {
        let words = words(world, seat);
        assert!(words.iter().any(|line| line.contains(wanted)), "no {wanted:?} in {words:?}");
    };
    steps(&mut world, NONE.holding(TRICK), 2);
    // The bar of keys, which goes by the steps.
    shows(&world, 0, "trick");
    steps(&mut world, NONE, 28);
    steps(&mut world, UP.holding(TRICK), 2);
    steps(&mut world, NONE, 26);
    shows(&world, 0, "NO HANDER + SUPERMAN");
    shows(&world, 0, "280 x2");
    steps(&mut world, NONE, 170);
    shows(&world, 0, "+560");
    shows(&world, 0, "2 tricks, 2 different  your best");
    shows(&world, 0, "BEST 560");
    // The others see whose it is.
    shows(&world, 1, "P1 560");
    let mut world = flying(Kind::Quad, 40.0, 20.0);
    steps(&mut world, UP.holding(BIG_TRICK), 90);
    shows(&world, 0, "combo lost");
}

#[test]
fn another_players_trick_shows_and_theirs_is_their_own() {
    let mut world = flying(Kind::Quad, 500.0, 40.0);
    let mut inputs = [NONE; SEATS];
    inputs[0] = UP.holding(TRICK);
    let drawn = |world: &World| {
        let mut d = DrawList::new();
        world.draw_seat(1, &mut d);
        (d.commands().iter())
            .filter_map(|command| match &command.op {
                Op::Solid { name: "rider_shin", pos, .. } => Some(*pos - world.body().pos),
                _ => None,
            })
            .map(|at| at.x)
            .fold(0.0, f32::min)
    };
    let sits = drawn(&world);
    for _ in 0..30 {
        world.step_players(&inputs, &mut Vec::new());
    }
    assert!(drawn(&world) < sits - 5.0, "the second player sees no superman");
    assert_eq!(world.seat(1).unwrap().tricks, Default::default());
}

#[test]
fn the_tuning_of_tricks_is_checked_and_every_trick_is_worth_something() {
    let worth = Tuning::default().tricks;
    worth.check().unwrap();
    assert!(atv::tricks::Worth { small_in: 0.0, ..worth.clone() }.check().is_err());
    assert!(atv::tricks::Worth { late: 1.5, ..worth.clone() }.check().is_err());
    assert!(atv::tricks::Worth { flip: f32::NAN, ..worth }.check().is_err());
    let mut names: Vec<_> = Move::ALL.iter().map(|what| what.name()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), Move::ALL.len());
}

/// Where the first vehicle comes down, by its path as it goes now: in how many
/// steps, and how far the ground slopes up ahead there, in radians.
fn comes_down(world: &World) -> (u32, f32) {
    let body = world.body();
    let going = body.vel.ground().normalized();
    let (mut at, mut vel) = (body.pos, body.vel);
    for step in 0..400 {
        let next = at + vel * DT;
        vel.z -= world.tuning.gravity * DT;
        if let Some(hit) = ray_past_riders(&world.physics, at, next, Some(0)) {
            return (step, trig::atan2(-hit.normal.ground().dot(going), hit.normal.z));
        }
        at = next;
    }
    (400, 0.0)
}

/// A driver flat out who does what there is time for: a flip on a big jump, a
/// trick after another for as long as each has room, and the nose to the slope.
#[derive(Default)]
struct Player {
    flips: bool,
    /// Whether they let go of it all once they are down from a big jump.
    once: bool,
    done: bool,
    flipping: bool,
    next: usize,
    since: u32,
}

impl Player {
    fn holds(&mut self, world: &World) -> Input {
        let ride = world.ride();
        if ride.air == 0 {
            (self.flipping, self.since) = (false, 0);
            self.done |= self.once && self.next > 0;
        }
        if self.done {
            return NONE;
        }
        if ride.air < 12 || world.seat(0).unwrap().rider != Rider::On {
            return GAS;
        }
        let (left, slope) = comes_down(world);
        let body = world.body();
        let ahead = body.turn.apply(vec3(1.0, 0.0, 0.0));
        let nose = trig::atan2(ahead.z, ahead.ground().length());
        let handling = world.tuning.handling(ride.kind);
        // The seconds of a flip: a third of it at a lean's pace.
        let takes = 2.1 / handling.lean_turn + 4.2 / handling.flip_turn;
        if ride.air == 12 {
            // Round once, with a third of a second over.
            self.flipping = self.flips && left as f32 * DT > takes + 0.35;
        }
        self.flipping &= world.seat(0).unwrap().tricks.turned[0].angle < 5.9;
        let mut input = GAS;
        if self.flipping {
            input = input.holding(LEAN_BACK);
        } else if (nose - slope).abs() > 0.1 && body.turn.tilt() < 1.5 {
            input = input.holding(if nose > slope { LEAN_FORWARD } else { LEAN_BACK });
        }
        // Out, back, and a tenth of a second to spare.
        let (way, button, trick) = ASKS[self.next % ASKS.len()];
        let takes = if trick.is_big() { 42 } else { 30 };
        if self.since > 0 {
            self.since -= 1;
            if self.since + 3 > takes {
                input = Input { a: true, ..way }.holding(button);
            }
        } else if left > takes + 4 {
            (self.next, self.since) = (self.next + 1, takes);
            input = Input { a: true, ..way }.holding(button);
        }
        input
    }
}

struct Outcome {
    banked: Vec<(u32, u32)>,
    air: Vec<u32>,
    lost: usize,
    names: Vec<&'static str>,
}

fn played(kind: Kind, start: Start, mut player: Player, count: u32) -> Outcome {
    let mut world = world(kind, start);
    let mut events = Vec::new();
    for _ in 0..count {
        let input = player.holds(&world);
        events.extend(steps(&mut world, input, 1));
    }
    let mut out = Outcome { banked: Vec::new(), air: Vec::new(), lost: 0, names: Vec::new() };
    for event in &events {
        match event {
            Event::Banked { points, tricks, .. } => out.banked.push((*points, *tricks)),
            Event::Landed { air, .. } if *air > 24 => out.air.push(*air),
            Event::Lost { .. } => out.lost += 1,
            Event::Tricked { name, .. } => out.names.push(name),
            _ => {}
        }
    }
    out
}

#[test]
fn the_jumps_of_the_basin_have_room_for_a_combo() {
    for kind in OPEN {
        // The park's big jump, and a flip over it with tricks after.
        for flips in [false, true] {
            let out = played(kind, Start::Stunts, Player { flips, once: true, ..Player::default() }, 900);
            assert!(out.names.len() >= 4, "the {kind:?}: {:?}", out.names);
            assert_eq!(out.names.contains(&"BACKFLIP"), flips, "the {kind:?}: {:?}", out.names);
            assert_eq!(out.lost, 0, "the {kind:?}, flips {flips}: {:?}", out.names);
            assert!(out.banked.iter().any(|(points, _)| *points >= 2000), "{kind:?}: {:?}", out.banked);
        }
    }
}

/// Prints what a driver who never lets a trick run late banks from each start:
/// `cargo test --release --test tricks -- --ignored --nocapture measure`.
#[test]
#[ignore = "it prints numbers and checks nothing"]
fn measure() {
    for start in [Start::Jump, Start::Stunts, Start::Camel, Start::Canyon, Start::Climb, Start::Dunes, Start::Track] {
        for kind in OPEN {
            for flips in [false, true] {
                let out = played(kind, start, Player { flips, ..Player::default() }, 1200);
                let Outcome { banked, air, lost, .. } = out;
                println!("{start:?} {kind:?} flips {flips}: air {air:?}, banked {banked:?}, lost {lost}");
            }
        }
    }
}

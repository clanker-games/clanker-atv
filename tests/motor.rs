//! The engines: their recordings go round and are credited, their revs follow
//! the driving, and each player hears their own and the others'.

use atv::motor::{Drive, Motor, Timbre};
use atv::ride::Kind;
use atv::{Event, SEATS, Start, Tuning, World};
use engine::assets::Assets;
use engine::prelude::*;

/// Plays a script alone with every step's voices checked, and calls `see` after each.
fn play(kind: Kind, start: Start, script: &str, mut see: impl FnMut(u64, &World)) -> World {
    let tuning = Tuning { vehicle: kind, start, ..Tuning::default() };
    let run = Run::<World>::new(1, tuning, Script::parse_inline(script).expect("a script"));
    let mut runner = run.runner();
    while runner.frame() < run.end() {
        runner.step();
        if let Err(wrong) = check_voices(runner.state()) {
            panic!("frame {}: {wrong}", runner.frame());
        }
        see(runner.frame(), runner.state());
    }
    runner.into_state()
}

fn motor(world: &World) -> Motor {
    world.seat(0).expect("the first seat").motor
}

/// What a seat hears.
fn heard(world: &World, seat: u32) -> Voices {
    let mut voices = Voices::new();
    world.voices(seat, &mut voices);
    voices
}

fn driving(speed: f32) -> Drive {
    Drive { running: true, gas: true, speed, grounded: true, locked: false }
}

#[test]
fn every_recording_goes_round_with_no_click_and_is_credited() {
    let assets = Assets::of::<World>().unwrap_or_else(|errors| panic!("{errors}"));
    let credits = include_str!("../CREDITS.txt");
    let mut takes = 0;
    for take in Kind::ALL.iter().flat_map(|kind| Timbre::of(*kind).takes) {
        let sound = assets.sound(take.name).unwrap_or_else(|| panic!("no {}", take.name)).sound();
        assert!(sound.seam() <= 1.0, "{} clicks: {}", take.name, sound.seam());
        let line = format!("assets/{}.wav: ", take.name);
        assert!(credits.lines().any(|credit| credit.starts_with(&line)), "{line}");
        takes += 1;
    }
    assert_eq!(takes, assets.sounds().count(), "a recording no vehicle has");
}

#[test]
fn one_recording_crosses_into_the_next_at_an_even_power() {
    for kind in Kind::ALL {
        let timbre = Timbre::of(kind);
        for step in 0..=200 {
            let rpm = timbre.rpm(step as f32 / 200.0);
            let shares: Vec<f32> = (0..timbre.takes.len()).map(|take| timbre.share(take, rpm)).collect();
            let power: f32 = shares.iter().map(|share| share * share).sum();
            assert!((power - 1.0).abs() < 1e-3, "the {kind:?} at {rpm}: {shares:?}");
            // None is bent past what a recording bears, where it is heard at all.
            for (take, share) in timbre.takes.iter().zip(&shares) {
                let bent = rpm / take.rpm;
                assert!(*share < 0.1 || (0.3..2.7).contains(&bent), "{} at {rpm}: {bent}", take.name);
            }
        }
    }
}

#[test]
fn the_revs_climb_through_the_gears_and_come_down_again() {
    let mut motor = Motor::default();
    let (mut gears, mut falls) = (vec![0], 0);
    for step in 0..900 {
        let was = motor.revs;
        motor.step(&driving(step as f32 / 900.0));
        if motor.gear != gears[gears.len() - 1] {
            gears.push(motor.gear);
        }
        falls += u32::from(was - motor.revs > 0.001);
    }
    assert_eq!(gears, [0, 1, 2, 3], "each gear once, with no hunting between two");
    assert!(falls > 20 && motor.revs > 0.9, "{falls} {motor:?}");
    for step in (0..600).rev() {
        motor.step(&Drive { gas: false, ..driving(step as f32 / 600.0) });
    }
    for _ in 0..120 {
        motor.step(&Drive { gas: false, ..driving(0.0) });
    }
    assert!(motor.gear == 0 && motor.revs < 0.01 && motor.load < 0.01, "{motor:?}");
}

#[test]
fn it_holds_a_gear_at_any_steady_speed() {
    for speed in 0..=120 {
        let mut motor = Motor::default();
        let mut last = 0;
        for step in 0..600 {
            motor.step(&driving(speed as f32 / 100.0));
            if step == 300 {
                last = motor.gear;
            }
            assert!((0.0..=1.0).contains(&motor.revs), "{motor:?}");
            assert!(step <= 300 || motor.gear == last, "it hunts at {speed}: {motor:?}");
        }
    }
}

#[test]
fn it_races_off_the_ground_with_the_gas_on_and_falls_with_it_off() {
    let start = Motor { gear: 2, revs: 0.6, load: 1.0, on: 1.0, ..Motor::default() };
    for (gas, over) in [(true, true), (false, false)] {
        let mut motor = start;
        for _ in 0..40 {
            motor.step(&Drive { gas, grounded: false, ..driving(0.4) });
        }
        assert_eq!(motor.revs > start.revs, over, "{motor:?}");
        assert_eq!(motor.gear, 2);
    }
}

/// What the owner found bad was the truck's idle bent up to meet its roar.
#[test]
fn the_truck_is_between_its_two_recordings_for_a_moment_only() {
    let timbre = Timbre::of(Kind::Truck);
    // Pulling away, pulling away and rolling to a stop, and braking to go backward.
    for (script, crossings) in [("wait:30 up:600", 1), ("up:60 wait:700", 2), ("up:300 wait:1500", 2), ("up:200 down:300", 3)] {
        let (mut between, mut longest, mut now, mut roars) = (0, 0, 0, 0);
        play(Kind::Truck, Start::Flat, script, |_, world| {
            let rpm = timbre.rpm(motor(world).revs);
            let crosses = timbre.share(0, rpm) > 0.1 && timbre.share(1, rpm) > 0.1;
            now = if crosses { now + 1 } else { 0 };
            longest = longest.max(now);
            between += u32::from(crosses);
            roars += u32::from(timbre.share(1, rpm) == 1.0);
        });
        assert!(longest <= 15 && between <= 15 * crossings, "{script}: {longest} in a row of {between}");
        assert!(roars > 50, "{script}: {roars}");
    }
}

#[test]
fn it_does_not_scream_backward_or_down_a_hill() {
    for kind in Kind::ALL {
        let mut most = 0.0_f32;
        // Not so long that it backs into the wall.
        let world = play(kind, Start::Flat, "down:150", |_, world| most = most.max(motor(world).revs));
        let body = world.body();
        let along = body.vel.dot(body.turn.apply(vec3(1.0, 0.0, 0.0)));
        assert!(along < -20.0 && (0.4..0.9).contains(&most), "the {kind:?}: {along} at {most}");
        assert!(motor(&world).load > 0.9, "it is driven backward: {:?}", motor(&world));
    }
    // Rolling down the start hill of the BMX track, none is held at the red line.
    for kind in Kind::ALL {
        let mut high = 0;
        play(kind, Start::Bmx, "up:40 wait:260", |_, world| high += u32::from(motor(world).revs > 0.95));
        assert!(high < 20, "the {kind:?}: {high} steps");
    }
}

#[test]
fn it_changes_up_without_the_gas_as_it_gathers_speed() {
    let mut motor = Motor::default();
    let mut high = 0;
    for step in 0..900 {
        motor.step(&Drive { gas: false, ..driving(step as f32 / 900.0) });
        // At the top of the last gear it may be.
        high += u32::from(motor.gear < 3 && motor.revs > 0.95);
    }
    assert!(motor.gear == 3 && high < 20, "{high} steps, {motor:?}");
}

/// Creeping along by tapping the gas.
#[test]
fn a_tapped_gas_does_not_sweep_the_truck_between_its_recordings() {
    let timbre = Timbre::of(Kind::Truck);
    for (off, on) in [(6, 6), (12, 4), (15, 8), (20, 10), (30, 10), (45, 10)] {
        let script = format!("up:20 {}", format!("wait:{off} up:{on} ").repeat(500 / (off + on)));
        let (mut now, mut longest, mut between) = (0, 0, 0);
        play(Kind::Truck, Start::Flat, &script, |_, world| {
            let rpm = timbre.rpm(motor(world).revs);
            let crosses = timbre.share(0, rpm) > 0.1 && timbre.share(1, rpm) > 0.1;
            now = if crosses { now + 1 } else { 0 };
            longest = longest.max(now);
            between += u32::from(crosses);
        });
        assert!(longest <= 15 && (off > 30 || between <= 15), "{off} off, {on} on: {longest} in a row of {between}");
    }
}

#[test]
fn landed_backward_it_does_not_scream() {
    for kind in [Kind::Quad, Kind::Bike] {
        let (mut high, mut backward) = (0, 0);
        play(kind, Start::Jump, "up:366 wait:3 b+left:45 wait:300", |frame, world| {
            let body = world.body();
            let along = body.vel.dot(body.turn.apply(vec3(1.0, 0.0, 0.0)));
            if frame > 460 {
                backward += u32::from(along < -100.0);
                high += u32::from(motor(world).revs > 0.5);
            }
        });
        assert!(backward > 60 && high == 0, "the {kind:?}: {high} steps of {backward} backward");
    }
}

#[test]
fn leaning_back_in_the_air_is_no_gas() {
    let mut over = 0;
    play(Kind::Quad, Start::Jump, "up:366 wait:4 down:45", |frame, world| {
        if frame > 396 {
            let body = world.body();
            over += u32::from(body.vel.dot(body.turn.apply(vec3(1.0, 0.0, 0.0))) < 0.0);
            assert!(motor(world).load < 0.05 && motor(world).revs < 0.3, "frame {frame}: {:?}", motor(world));
        }
    });
    assert!(over > 5, "it turned past upright: {over}");
}

/// The engine tells voices of one sound apart by their order in the frame.
#[test]
fn ones_own_engine_goes_on_whoever_changes_vehicle_or_leaves() {
    let mut world = World::new(1, Tuning { start: Start::Flat, ..Tuning::default() });
    let mut inputs = [Input::NONE; SEATS];
    inputs[4] = Input { right: true, ..Input::NONE };
    let own = |world: &World| {
        let voices = heard(world, 4);
        let takes = Timbre::of(world.seat(4).unwrap().ride.kind).takes;
        (takes.iter().enumerate())
            .all(|(index, take)| voices.list()[index].sound == take.name && voices.list()[index].placed().is_none())
    };
    let mut swaps = 0;
    for step in 0..200 {
        inputs[0] = if step > 150 { Input::AWAY } else { Input { start: step % 20 == 10, ..Input::NONE } };
        let mut events = Vec::new();
        world.step_players(&inputs, &mut events);
        swaps += events.iter().filter(|event| matches!(event, Event::Swapped { vehicle: 0, .. })).count();
        assert!(own(&world), "step {step}");
    }
    assert!(swaps >= 4 && world.seat(0).is_none(), "{swaps}");
}

#[test]
fn an_engine_runs_once_its_player_has_touched_a_button() {
    let world = play(Kind::Quad, Start::Flat, "wait:60 up:240", |frame, world| {
        if frame == 60 {
            assert!(heard(world, 0).list().iter().all(|voice| voice.level == 0.0));
        }
    });
    let voices = heard(&world, 0);
    let own = &voices.list()[..3];
    assert!(own.iter().any(|voice| voice.level > 0.2 && voice.placed().is_none()), "{own:?}");
    // The five who are parked are silent, and named all the same.
    let rest = &voices.list()[3..];
    let takes: usize = world.riding().map(|(_, player, _)| Timbre::of(player.ride.kind).takes.len()).sum();
    assert_eq!(voices.list().len(), takes);
    assert!(rest.iter().all(|voice| voice.level == 0.0 && voice.placed().is_some()), "{rest:?}");
}

#[test]
fn each_player_hears_the_others_from_where_they_are() {
    let mut world = World::new(1, Tuning { start: Start::Flat, ..Tuning::default() });
    let gas = Input { up: true, ..Input::NONE };
    let mut inputs = [Input::AWAY; SEATS];
    (inputs[0], inputs[1]) = (gas, gas);
    for _ in 0..120 {
        world.step_players(&inputs, &mut Vec::new());
        check_voices(&world).unwrap_or_else(|wrong| panic!("{wrong}"));
    }
    let kinds = [0, 1].map(|seat| world.seat(seat).unwrap().ride.kind);
    for (seat, other) in [(0, 1), (1, 0)] {
        let voices = heard(&world, seat as u32);
        let place: [f32; 3] = world.body_of(other).pos.into();
        for take in Timbre::of(kinds[other]).takes {
            let voice = voices.list().iter().find(|voice| voice.sound == take.name).unwrap();
            assert_eq!(voice.placed(), Some(place));
        }
        for take in Timbre::of(kinds[seat]).takes {
            let voice = voices.list().iter().find(|voice| voice.sound == take.name).unwrap();
            assert_eq!(voice.placed(), None);
        }
        assert!(world.listener(seat as u32).is_some());
    }
    // One who leaves is heard no more.
    inputs[1] = Input::AWAY;
    world.step_players(&inputs, &mut Vec::new());
    assert_eq!(heard(&world, 0).list().len(), Timbre::of(kinds[0]).takes.len());
}

#[test]
fn a_new_vehicle_has_its_own_engine() {
    let mut names = Vec::new();
    play(Kind::Quad, Start::Flat, "right:30 start wait:40", |frame, world| {
        if frame == 30 || frame == 71 {
            names.push(heard(world, 0).list()[0].sound);
            assert!(motor(world).on > 0.8, "{:?}", motor(world));
        }
    });
    assert_eq!(names, ["engine_quad_low", "engine_bike_low"]);
}

#[test]
fn a_thrown_rider_s_engine_falls_to_idle() {
    let mut world = World::new(1, Tuning { start: Start::Flat, ..Tuning::default() });
    let gas = Input { up: true, ..Input::NONE };
    let mut events = Vec::new();
    for _ in 0..180 {
        world.step(&gas, &mut events);
    }
    let raced = motor(&world).revs;
    // Dropped on its back.
    let at = world.body().pos + vec3(0.0, 0.0, 60.0);
    world.physics.place(0, at, Turn3::about(vec3(1.0, 0.0, 0.0), 3.1));
    let mut down = 0;
    for _ in 0..240 {
        world.step(&gas, &mut events);
        if world.seat(0).unwrap().rider != atv::crash::Rider::On {
            down += 1;
            if down == 60 {
                assert!(motor(&world).revs < 0.2 && raced > 0.4, "{raced} {:?}", motor(&world));
            }
        }
    }
    assert!(events.iter().any(|event| matches!(event, Event::Thrown { .. })));
    assert!(down >= 60, "{down}");
}

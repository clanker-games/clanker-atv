//! How the vehicles ride and drive, on the test course and on a land of heights.

use atv::course;
use atv::garage::METER;
use atv::ride::{Controls, Kind, Ride, km_per_hour, wheel_share};
use atv::{Event, Start, Tuning, World};
use engine::prelude::*;
use physics::prelude::*;

fn tuning(kind: Kind, start: Start) -> Tuning {
    Tuning { vehicle: kind, start, ..Tuning::default() }
}

fn name(kind: Kind) -> &'static str {
    kind.vehicle().name
}

fn speed(world: &World) -> f32 {
    world.body().vel.length()
}

/// Plays a script, calling `see` with the world after each step.
fn play(tuning: Tuning, script: &str, mut see: impl FnMut(u64, &World)) -> (World, Vec<Event>) {
    let script = Script::parse_inline(script).expect("a valid inline script");
    let run = Run::<World>::new(1, tuning, script);
    let mut runner = run.runner();
    while runner.frame() < run.end() {
        runner.step();
        let world = runner.state();
        if let Err(wrong) = world.check_invariants() {
            panic!("frame {}: {wrong}", runner.frame());
        }
        see(runner.frame(), world);
    }
    let events = runner.events().iter().map(|event| event.event.clone()).collect();
    (runner.into_state(), events)
}

fn strikes(events: &[Event]) -> Vec<&Event> {
    (events.iter())
        .filter(|event| matches!(event, Event::Struck { .. }))
        .collect()
}

#[test]
fn each_vehicle_stands_at_its_height_and_stays_still() {
    for kind in Kind::ALL {
        let start = World::new(1, tuning(kind, Start::Flat)).body().pos;
        let (world, _) = play(tuning(kind, Start::Flat), "wait:300", |frame, world| {
            let off = (world.body().pos - start).length();
            assert!(off < 0.05, "the {} moved {off} by frame {frame}", name(kind));
        });
        assert!((world.body().pos.z - kind.vehicle().stands()).abs() < 0.01);
        assert!(speed(&world) < 0.01, "the {} goes {}", name(kind), speed(&world));
        for (wheel, state) in world.ride().wheels.iter().enumerate() {
            let (lift, load) = (state.pose.lift, state.load);
            assert!(lift.abs() < 0.01, "wheel {wheel} of the {}: {lift}", name(kind));
            assert!((load - 1.0).abs() < 0.01, "wheel {wheel} of the {}: {load}", name(kind));
        }
    }
}

#[test]
fn the_rest_height_is_the_garage_s_whatever_the_springs() {
    for kind in Kind::ALL {
        let shares = kind.vehicle().wheels.iter().map(|wheel| wheel_share(kind.vehicle(), wheel));
        assert!((shares.sum::<f32>() - 1.0).abs() < 1e-5);
        let mut tuning = tuning(kind, Start::Flat);
        tuning.gravity = 60.0;
        for handling in [&mut tuning.quad, &mut tuning.bike, &mut tuning.buggy, &mut tuning.truck] {
            handling.mass *= 3.0;
            handling.bump_load = 7.0;
        }
        let (world, _) = play(tuning, "wait:200", |_, _| {});
        let z = world.body().pos.z;
        assert!((z - kind.vehicle().stands()).abs() < 0.02, "the {} is at {z}", name(kind));
    }
}

#[test]
fn a_vehicle_dropped_settles_on_its_springs() {
    for kind in Kind::ALL {
        let mut world = World::new(1, tuning(kind, Start::Flat));
        let id = 0;
        let up = world.body().pos + vec3(0.0, 0.0, 12.0);
        world.physics.place(id, up, Turn3::NONE);
        let mut events = Vec::new();
        for _ in 0..240 {
            world.step(&Input::NONE, &mut events);
        }
        assert!((world.body().pos.z - kind.vehicle().stands()).abs() < 0.02, "{}", name(kind));
        assert!(speed(&world) < 0.05, "the {} still goes {}", name(kind), speed(&world));
        assert!(strikes(&events).is_empty(), "the {}: {events:?}", name(kind));
        assert!(events.iter().any(|event| matches!(event, Event::Landed { .. })));
    }
}

#[test]
fn a_parked_vehicle_holds_on_the_side_slope() {
    for kind in Kind::ALL {
        let mut at = Vec3::ZERO;
        let (world, _) = play(tuning(kind, Start::Slope), "wait:360", |frame, world| {
            if frame == 90 {
                at = world.body().pos;
            }
        });
        let slid = (world.body().pos - at).length();
        assert!(slid < 0.3, "the {} slid {slid} standing", name(kind));
    }
}

#[test]
fn it_goes_over_the_bumps_and_its_chassis_never_strikes() {
    // Flat out, and coasting in from a run.
    for kind in Kind::ALL {
        for script in ["up:480", "up:170 wait:300"] {
            let mut worked = 0.0_f32;
            let (world, events) = play(tuning(kind, Start::Bumps), script, |_, world| {
                let lifts = world.ride().poses().into_iter().map(|pose| pose.lift);
                worked = worked.max(lifts.fold(0.0, f32::max));
            });
            assert!(strikes(&events).is_empty(), "the {}: {events:?}", name(kind));
            assert!(world.body().pos.x > course::BUMPS_FROM + 3.0 * course::BUMP_GAP);
            assert!(worked > 0.8, "the {}'s springs moved only {worked}", name(kind));
            assert!(world.body().turn.tilt() < 0.6, "the {} tips", name(kind));
            let end = world.body().pos;
            let off = (end.y - Start::Bumps.place().0.y).abs();
            assert!(off < 10.0, "the {} went {off} off its line", name(kind));
        }
    }
}

#[test]
fn it_lands_the_jump_on_its_wheels() {
    for kind in Kind::ALL {
        let mut tilt = 0.0_f32;
        let (world, events) = play(tuning(kind, Start::Jump), "up:520", |_, world| {
            tilt = tilt.max(world.body().turn.tilt());
        });
        let long = events.iter().find_map(|event| match event {
            Event::Landed { air, speed, .. } if *air > 45 => Some((*air, *speed)),
            _ => None,
        });
        assert!(long.is_some(), "the {} made no jump: {events:?}", name(kind));
        assert!(strikes(&events).is_empty(), "the {}: {events:?}", name(kind));
        assert!(tilt < 0.7, "the {} tipped {tilt}", name(kind));
        assert!(world.body().pos.x > course::JUMP_TO, "the {} did not go on", name(kind));
        assert_eq!(world.ride().grounded(), kind.vehicle().wheels.len());
    }
}

#[test]
fn the_driver_tips_the_nose_in_the_air() {
    for kind in Kind::ALL {
        // At speed, put high in the air, and held so for half a second.
        let nose = |held: &str| {
            let mut world = play(tuning(kind, Start::Flat), "a:120", |_, _| {}).0;
            let id = 0;
            world.physics.place(id, vec3(400.0, 1000.0, 120.0), Turn3::NONE);
            let script = Script::parse_inline(&format!("{held}:30")).unwrap();
            let run = Run::from_state(world, 0, script);
            let mut runner = run.runner();
            runner.run_to(run.end());
            runner.state().body().turn.apply(vec3(1.0, 0.0, 0.0)).z
        };
        let (down, none, up) = (nose("up"), nose("wait"), nose("down"));
        assert!(down < none - 0.02 && none < up - 0.02, "{}: {down} {none} {up}", name(kind));
    }
}

#[test]
fn it_comes_to_its_top_speed_and_stops() {
    for kind in Kind::ALL {
        let tuning = tuning(kind, Start::Flat);
        let top = tuning.handling(kind).top_speed;
        let mut fast = 0.0_f32;
        let (mut from, mut stopped) = (Vec3::ZERO, None);
        play(tuning, "up:660 down:300", |frame, world| {
            fast = fast.max(speed(world));
            if frame == 660 {
                from = world.body().pos;
            }
            if frame > 660 && stopped.is_none() && world.body().vel.x <= 0.0 {
                stopped = Some((world.body().pos - from).length());
            }
        });
        assert!(fast > top * 0.94 && fast < top * 1.02, "the {}: {fast} of {top}", name(kind));
        let stopped = stopped.unwrap_or_else(|| panic!("the {} did not stop", name(kind)));
        assert!(stopped < 700.0, "the {} took {stopped} to stop", name(kind));
    }
}

#[test]
fn the_brake_held_goes_backward_and_letting_go_stops() {
    for kind in Kind::ALL {
        let (world, _) = play(tuning(kind, Start::Jump), "down:120", |_, _| {});
        let back = tuning(kind, Start::Jump).handling(kind).reverse_speed;
        let went = -world.body().vel.x;
        assert!(went > back * 0.7 && went < back * 1.05, "the {}: {went}", name(kind));
        let (world, _) = play(tuning(kind, Start::Flat), "up:60 wait:600", |_, _| {});
        assert!(speed(&world) < 0.1, "the {} rolls on at {}", name(kind), speed(&world));
    }
}

#[test]
fn it_turns_the_way_it_is_steered() {
    // Seen from above y is down, so its right is +y.
    for kind in Kind::ALL {
        for (held, way) in [("right", 1.0), ("left", -1.0)] {
            let from = Start::Flat.place().0;
            let (world, _) = play(tuning(kind, Start::Flat), &format!("up:80 up+{held}:50"), |_, _| {});
            let heading = world.body().turn.heading() * way;
            let off = (world.body().pos.y - from.y) * way;
            assert!(heading > 0.3, "the {} held {held}: {heading}", name(kind));
            assert!(off > 5.0, "the {} held {held} went {off} that way", name(kind));
            assert!(world.body().turn.tilt() < 1.0, "the {} fell over", name(kind));
        }
    }
}

#[test]
fn all_the_steering_at_top_speed_tips_none_over() {
    for kind in Kind::ALL {
        let (world, _) = play(tuning(kind, Start::Flat), "up:420 up+right:200", |_, _| {});
        let tilt = world.body().turn.tilt();
        assert!(tilt < 1.0, "the {} is tipped {tilt}", name(kind));
        assert!(speed(&world) > 100.0, "the {} spun out", name(kind));
    }
}

/// How far across the circle is that it drives held right, with the gas kept to
/// `fast`, in units, and how fast it goes round it.
fn circle(kind: Kind, fast: f32) -> (f32, f32) {
    let mut world = World::new(1, tuning(kind, Start::Flat));
    let (mut turned, mut went) = (0.0, 0.0);
    for step in 0..900 {
        let (up, right) = (speed(&world) < fast, step >= 300);
        world.step(&Input { up, right, ..Input::NONE }, &mut Vec::new());
        if step >= 600 {
            turned += world.body().spin.z * DT;
            went += speed(&world) * DT;
        }
    }
    (2.0 * went / turned, went / 5.0)
}

#[test]
fn the_four_differ_as_they_are_meant_to() {
    for fast in [30.0, 120.0] {
        let circles = Kind::ALL.map(|kind| {
            let (across, went) = circle(kind, fast);
            assert!(went > fast * 0.8, "the {} slows to {went} of {fast}", name(kind));
            across
        });
        let [quad, bike, buggy, truck] = circles;
        let right = 0.0 < bike && bike < quad && quad < buggy && buggy < truck;
        assert!(right, "circles at {fast}: {circles:?}");
    }

    // The most each leans in the same hard turn: the buggy the least of all.
    let leans = Kind::ALL.map(|kind| {
        let mut most = 0.0_f32;
        play(tuning(kind, Start::Flat), "up:240 up+right:120", |_, world| {
            most = most.max(world.body().turn.tilt());
        });
        most
    });
    assert!(leans[2] < leans[0].min(leans[1]).min(leans[3]), "leaning: {leans:?}");
}

#[test]
fn the_bike_leans_into_its_turn() {
    for (held, way) in [("right", 1.0), ("left", -1.0)] {
        let script = format!("up:150 up+{held}:60");
        let (world, _) = play(tuning(Kind::Bike, Start::Flat), &script, |_, _| {});
        let turn = world.body().turn;
        let up = turn.apply(vec3(0.0, 0.0, 1.0));
        let right = Turn3::about_z(turn.heading()).apply(vec3(0.0, 1.0, 0.0));
        let lean = up.dot(right) * way;
        assert!(lean > 0.3, "held {held} it leans {lean} into the turn");
    }
}

#[test]
fn the_rider_leans_with_the_driving() {
    let lean = |script: &str| play(tuning(Kind::Quad, Start::Flat), script, |_, _| {}).0.ride().lean;
    let (right, left, brake) = (lean("up:60 up+right:40"), lean("up:60 up+left:40"), lean("up:90 down:40"));
    assert!(right.y > 0.9 && right.x > 0.0, "{right:?}");
    assert!(left.y < -0.9, "{left:?}");
    assert!(brake.x < -0.4, "{brake:?}");
}

#[test]
fn the_locked_rear_wheels_slide_it() {
    for kind in Kind::ALL {
        let drift = |held: &str| {
            let mut most = 0.0_f32;
            let script = format!("up:200 up+right:15 up+right{held}:30");
            let (world, _) = play(tuning(kind, Start::Flat), &script, |_, world| {
                let across = world.body().turn.apply(vec3(0.0, 1.0, 0.0));
                most = most.max(world.body().vel.dot(across).abs());
            });
            (most, world.body().turn.heading())
        };
        let (held, slid) = (drift(""), drift("+b"));
        assert!(slid.0 > held.0 + 15.0, "the {}: {held:?} {slid:?}", name(kind));
        assert!(slid.1.abs() < 2.6, "the {} spun round: {}", name(kind), slid.1);
    }
}

#[test]
fn one_on_its_back_is_put_back_on_its_wheels() {
    for kind in Kind::ALL {
        // By itself, and sooner when `b` asks.
        for (input, within) in [(Input::NONE, 330), (Input { b: true, ..Input::NONE }, 220)] {
            for tilt in [std::f32::consts::PI, 1.7, -1.7] {
                let mut world = World::new(1, tuning(kind, Start::Flat));
                let id = 0;
                let over = Turn3::about(vec3(1.0, 0.0, 0.0), tilt);
                world.physics.place(id, vec3(400.0, 400.0, 14.0), over);
                let mut events = Vec::new();
                for _ in 0..within {
                    world.step(&input, &mut events);
                    world.check_invariants().unwrap();
                }
                let now = world.body().turn.tilt();
                assert!(now < 0.1, "the {} from {tilt} is tipped {now}: {events:?}", name(kind));
                assert_eq!(world.ride().grounded(), kind.vehicle().wheels.len());
            }
        }
    }
}

#[test]
fn the_truck_shoves_and_the_bike_does_not() {
    // Each driven into the side of the parked buggy.
    let shoved = |kind: Kind| {
        let mut world = World::new(1, tuning(kind, Start::Flat));
        let other = 2;
        let across = Turn3::about_z(std::f32::consts::FRAC_PI_2);
        let place = Kind::Buggy.vehicle().stands();
        // Seat 2 in a buggy, whatever the first is in.
        world.physics.remove(other as u32);
        let handling = world.tuning.buggy.clone();
        let ride = Ride::new(Kind::Buggy, &mut world.physics, other as u32, vec3(700.0, 300.0, 0.0), across, &handling);
        assert!((world.body_of(other).pos.z - place).abs() < 0.01);
        world.seats[other].as_mut().expect("the third seat").ride = ride;
        let mut events = Vec::new();
        for _ in 0..400 {
            world.step(&Input { up: true, ..Input::NONE }, &mut events);
            world.check_invariants().unwrap();
        }
        world.body_of(other).pos.x - 700.0
    };
    let (truck, bike) = (shoved(Kind::Truck), shoved(Kind::Bike));
    assert!(truck > 100.0 && truck > bike * 2.0, "the truck {truck}, the bike {bike}");
}

#[test]
fn wheels_hold_on_a_land_of_heights_as_on_boxes() {
    // Rolling ground of cells of 16 units, as a `*.land` is.
    let across = 120;
    let mut heights = Vec::new();
    for j in 0..60 {
        for i in 0..across {
            let (x, y) = (i as f32 * 0.35, j as f32 * 0.25);
            heights.push(8.0 * trig::sin(x) + 5.0 * trig::cos(y));
        }
    }
    let land = Shape3::Heights { cell: 16.0, across, heights };
    let tuning = Tuning::default();
    for kind in Kind::ALL {
        let mut physics = Physics3::new(METER, vec3(0.0, 0.0, -tuning.gravity));
        physics.add(9, NewBody3::fixed(land.clone(), Vec3::ZERO));
        physics.step();
        let height = |x, y| land.height_at(x, y).unwrap_or(0.0);
        let ground = vec3(200.0, 480.0, height(200.0, 480.0) + 3.0);
        let handling = tuning.handling(kind);
        let mut ride = Ride::new(kind, &mut physics, 0, ground, Turn3::NONE, handling);
        let mut touched = 0;
        for step in 0..420 {
            let throttle = if step < 60 { 0.0 } else { 0.5 };
            ride.step(&mut physics, &Controls { throttle, ..Controls::default() }, handling);
            physics.step();
            touched += u32::from(ride.grounded() > 0);
            let pos = physics.body(0).unwrap().pos;
            let above = pos.z - height(pos.x, pos.y);
            assert!(above > 1.0, "step {step}: the {} is {above} above", name(kind));
        }
        let body = physics.body(0).unwrap();
        assert!(body.pos.x > 400.0, "the {} got to {:?}", name(kind), body.pos);
        assert!(body.turn.tilt() < 0.8, "the {} tips {}", name(kind), body.turn.tilt());
        assert!(touched > 250, "the {} touched in {touched} steps", name(kind));
    }
}

/// A run with a jump, a turn, a slide, a change of vehicle and a crash in it.
fn busy(kind: Kind) -> Run<World> {
    let script = "up:330 down:40 up+right:60 up+right+b:30 left:20 start up:120 up+left:60";
    let script = Script::parse_inline(script).unwrap();
    Run::new(1, tuning(kind, Start::Jump), script)
}

#[test]
fn the_same_input_gives_the_same_run_and_a_restore_goes_on_the_same() {
    std::thread::scope(|scope| {
        for kind in Kind::ALL {
            scope.spawn(move || {
                let run = busy(kind);
                if let Err(wrong) = check_determinism(&run) {
                    panic!("the {}: {wrong:?}", name(kind));
                }
                let mut straight = run.runner();
                straight.run_to(run.end());
                let end = state_hash(straight.state());
                // In the air, in the slide, and after the change.
                for frame in [90, 345, 440, 520] {
                    let mut first = run.runner();
                    first.run_to(frame);
                    let text = snapshot_json(first.state(), frame);
                    let back = restore::<World>(&text).expect("a snapshot restores");
                    let rest = run.after(back.frame, back.state);
                    let mut second = rest.runner();
                    second.run_to(run.end());
                    let hash = state_hash(second.state());
                    assert_eq!(hash, end, "the {} from {frame}", name(kind));
                }
            });
        }
    });
}

/// Prints how each vehicle feels in numbers: `cargo test --test ride -- --ignored
/// --nocapture measure`.
#[test]
#[ignore = "it prints numbers and checks nothing"]
fn measure() {
    for kind in Kind::ALL {
        let name = name(kind);
        let mut to_50 = 0;
        let (world, _) = play(tuning(kind, Start::Flat), "up:720", |frame, world| {
            if to_50 == 0 && km_per_hour(speed(world)) > 50.0 {
                to_50 = frame;
            }
        });
        let top = speed(&world);

        let mut from = Vec3::ZERO;
        let mut fast = 0.0;
        let mut stopped = (0, Vec3::ZERO);
        play(tuning(kind, Start::Flat), "up:600 down:300", |frame, world| {
            if frame == 600 {
                (from, fast) = (world.body().pos, speed(world));
            }
            if frame > 600 && stopped.0 == 0 && world.body().vel.x < 5.0 {
                stopped = (frame - 600, world.body().pos);
            }
        });
        println!(
            "{name}: top {:.0} km/h, 50 km/h in {:.1} s; from {:.0} km/h stops in {:.1} m, {:.1} s",
            km_per_hour(top),
            to_50 as f32 / 60.0,
            km_per_hour(fast),
            (stopped.1 - from).length() / METER,
            stopped.0 as f32 / 60.0,
        );

        for fast in [30.0, 60.0, 120.0, 180.0] {
            let (across, fast) = circle(kind, fast);
            let across = across / METER;
            println!("  a circle at {:.0} km/h is {across:.1} m across", km_per_hour(fast));
        }
        for (what, script, last) in [
            ("fast", "up:300 up+right:240", 90),
            ("slide", "up:200 up+right:15 up+right+b:25 up:60", 30),
            ("donut", "up:150 up+right+b:60 up+right:60", 30),
        ] {
            let end = Script::parse_inline(script).unwrap().len();
            let (mut turned, mut went, mut lean, mut tilt, mut lifted) = (0.0, 0.0, 0.0_f32, 0.0_f32, 0);
            let mut slip = 0.0_f32;
            let (world, _) = play(tuning(kind, Start::Flat), script, |frame, world| {
                let body = world.body();
                tilt = tilt.max(body.turn.tilt());
                lifted += u32::from(world.ride().grounded() < world.ride().wheels.len());
                if frame > end - last {
                    turned += body.spin.z / 60.0;
                    went += body.vel.ground().length() / 60.0;
                    lean = lean.max(body.turn.tilt());
                    slip = slip.max(world.ride().wheels[world.ride().wheels.len() - 1].slip);
                }
            });
            println!(
                "  {what}: heads {:.2}, circle {:.1} m across at {:.0} km/h, {:.0} deg/s, lean {:.2}, most tilt {:.2}, slip {slip:.0}, off {lifted}, y {:.0}",
                world.body().turn.heading(),
                2.0 * went / f32::abs(turned) / METER,
                km_per_hour(speed(&world)),
                turned.to_degrees() * 60.0 / last as f32,
                lean, tilt, world.body().pos.y,
            );
        }

        let (mut air, mut off, mut high, mut noses) = (0, 0.0, 0.0_f32, (0.0_f32, 0.0_f32));
        let (_, events) = play(tuning(kind, Start::Jump), "up:480", |_, world| {
            let body = world.body();
            if world.ride().air > 0 && body.pos.x > course::JUMP_LIP - 20.0 {
                if world.ride().air > air { off += body.vel.x / 60.0; }
                air = air.max(world.ride().air);
                high = high.max(body.pos.z);
                let nose = body.turn.apply(vec3(1.0, 0.0, 0.0)).z;
                noses = (noses.0.min(nose), noses.1.max(nose));
            }
        });
        println!("  jump: {:.1} m, {:.2} s, {:.1} m high, nose {noses:.2?}, {events:?}", off / METER, air as f32 / 60.0, high / METER);

        for script in ["up:480", "up:60 wait:12 up:6 wait:12 up:6 wait:12 up:6 wait:12 up:6 wait:12 up:6 wait:12 up:6 wait:12 up:6 wait:12 up:6 wait:200"] {
            let (mut low, mut most, mut fast) = (f32::MAX, 0.0_f32, 0.0_f32);
            let (world, events) = play(tuning(kind, Start::Bumps), script, |_, world| {
                let body = world.body();
                if (course::BUMPS_FROM..course::BUMPS_FROM + 960.0).contains(&body.pos.x) {
                    fast = fast.max(speed(world));
                    low = low.min(body.pos.z);
                    most = most.max(body.pos.z);
                }
            });
            println!("  bumps: at {:.0} km/h, z {low:.1} to {most:.1}, y {:.1}, end x {:.0}, {events:?}", km_per_hour(fast), world.body().pos.y, world.body().pos.x);
        }

        let mut low = f32::MAX;
        let (world, _) = play(tuning(kind, Start::Slope), "wait:300", |_, world| low = low.min(world.body().pos.z));
        let from = Start::Slope.place().0;
        println!("  slope: slid {:.2} m, tilt {:.2}", (world.body().pos.x - from.x).abs() / METER, world.body().turn.tilt());
        let (world, _) = play(tuning(kind, Start::Slope), "up:240", |_, _| {});
        println!("  slope driven: y {:.0} from {:.0}, x {:.0} tilt {:.2}", world.body().pos.y, from.y, world.body().pos.x, world.body().turn.tilt());

        let mut z = (f32::MAX, f32::MIN);
        let (world, _) = play(tuning(kind, Start::Flat), "wait:240", |frame, world| {
            if frame > 60 { z = (z.0.min(world.body().pos.z), z.1.max(world.body().pos.z)); }
        });
        println!("  rest: z {z:?} of {}, lifts {:?}, vel {:.4}", kind.vehicle().stands(), world.ride().poses().iter().map(|p| p.lift).collect::<Vec<_>>(), speed(&world));
    }
}

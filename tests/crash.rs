//! Crashes and the rider's lean: what throws a rider and what does not, that
//! they tumble on the land and get back on, and how the lean turns the nose.

use atv::crash::{Rider, fallen, is_part, part, ray_past_riders};
use atv::garage::{LENGTHS, LIMBS, Limb, SIDES, frame_of, held, pose};
use atv::ride::{Controls, Kind, Landing, Ride};
use atv::{Event, LEAN_BACK, LEAN_FORWARD, SEATS, Start, Tuning, World};
use engine::parts::check_gpu;
use engine::prelude::*;
use engine::seen_at;
use physics::prelude::*;

/// Those whose riders sit on them, and those whose drivers are strapped in.
const OPEN: [Kind; 2] = [Kind::Quad, Kind::Bike];
const SHUT: [Kind; 2] = [Kind::Buggy, Kind::Truck];

fn world(kind: Kind, start: Start) -> World {
    World::new(1, Tuning { vehicle: kind, start, ..Tuning::default() })
}

fn gas() -> Input {
    Input { a: true, ..Input::NONE }
}

fn steps(world: &mut World, input: Input, count: u32) -> Vec<Event> {
    let mut events = Vec::new();
    for _ in 0..count {
        world.step(&input, &mut events);
        world.check_invariants().unwrap_or_else(|wrong| panic!("{wrong}: {events:?}"));
    }
    events
}

fn thrown(events: &[Event]) -> usize {
    events.iter().filter(|event| matches!(event, Event::Thrown { .. })).count()
}

fn nose(world: &World) -> f32 {
    let ahead = world.body().turn.apply(vec3(1.0, 0.0, 0.0));
    trig::atan2(ahead.z, ahead.ground().length())
}

/// The first seat's vehicle, sat on, put in the air over the flat: its nose down
/// by `pitch`, over to its right by `roll`, going ahead and falling this fast.
fn dropped(kind: Kind, high: f32, pitch: f32, roll: f32, vel: Vec3) -> World {
    let mut world = world(kind, Start::Flat);
    steps(&mut world, gas(), 2);
    let turn = Turn3::about(vec3(0.0, 1.0, 0.0), pitch) * Turn3::about(vec3(1.0, 0.0, 0.0), roll);
    world.physics.place(0, vec3(700.0, 700.0, high), turn);
    world.physics.set_velocity(0, vel);
    world.physics.set_spin(0, Vec3::ZERO);
    // As if it had been in the air a while.
    world.seats[0].as_mut().unwrap().ride.air = 30;
    world
}

#[test]
fn a_jump_with_no_lean_is_landed_clean() {
    for kind in Kind::ALL {
        for held in [gas(), Input { up: true, ..Input::NONE }] {
            let mut world = world(kind, Start::Jump);
            let events = steps(&mut world, held, 520);
            let long = events.iter().any(|event| matches!(event, Event::Landed { air, .. } if *air > 45));
            assert!(long, "the {kind:?} made no jump: {events:?}");
            assert_eq!(thrown(&events), 0, "the {kind:?}: {events:?}");
            assert_eq!(world.seat(0).unwrap().rider, Rider::On);
        }
    }
}

#[test]
fn too_hard_a_landing_throws_the_rider_and_a_strapped_in_driver_stays() {
    for kind in Kind::ALL {
        let fall = |speed: f32| {
            let mut world = dropped(kind, 60.0, 0.0, 0.0, vec3(100.0, 0.0, -speed));
            thrown(&steps(&mut world, Input::NONE, 60))
        };
        assert_eq!(fall(20.0), 0, "the {kind:?} throws at a soft landing");
        assert_eq!(fall(260.0), usize::from(OPEN.contains(&kind)), "the {kind:?}");
    }
}

#[test]
fn landing_on_the_nose_the_side_or_the_back_throws_the_rider() {
    for kind in OPEN {
        for (what, pitch, roll) in [
            ("nose", 1.2, 0.0),
            ("tail", -1.3, 0.0),
            ("right side", 0.0, 1.5),
            ("left side", 0.0, -1.5),
            ("back", 0.0, 3.1),
        ] {
            let mut world = dropped(kind, 16.0, pitch, roll, vec3(90.0, 0.0, -60.0));
            let events = steps(&mut world, Input::NONE, 60);
            assert_eq!(thrown(&events), 1, "the {kind:?} on its {what}: {events:?}");
        }
    }
    for kind in SHUT {
        let mut world = dropped(kind, 24.0, 0.0, 3.1, vec3(90.0, 0.0, -60.0));
        let events = steps(&mut world, Input::NONE, 300);
        assert_eq!(thrown(&events), 0, "the {kind:?}: {events:?}");
        assert!(world.body().turn.tilt() < 0.2, "the {kind:?} lies where it fell");
    }
}

#[test]
fn a_thrown_rider_tumbles_on_the_ground_and_gets_back_on() {
    for kind in OPEN {
        for (pitch, roll) in [(1.2, 0.0), (0.0, 1.5), (0.0, 3.1), (-1.3, 0.4)] {
            let mut world = dropped(kind, 20.0, pitch, roll, vec3(120.0, 0.0, -60.0));
            let (mut down, mut spread) = (0, 0.0_f32);
            let mut events = Vec::new();
            for _ in 0..600 {
                events.extend(steps(&mut world, Input::NONE, 1));
                let Some(limbs) = fallen(&world.physics, 0) else {
                    if thrown(&events) > 0 {
                        break;
                    }
                    continue;
                };
                down += 1;
                // Whole: each joint holds, but for the give of the fall itself.
                for from in SIDES {
                    for (upper, lower) in [(from, from + 1), (from + 2, from + 3)] {
                        let end = limbs[upper].at
                            + limbs[upper].turn.apply(vec3(LENGTHS[upper], 0.0, 0.0));
                        let gap = (end - limbs[lower].at).length();
                        assert!(gap < 1.5, "the {kind:?}'s rider comes apart by {gap}, step {down}");
                    }
                }
                for limb in 0..LIMBS {
                    let at = world.physics.body(part(0, limb)).unwrap().pos;
                    assert!(at.z > -0.5, "part {limb} is in the ground at {at:?}");
                    spread = spread.max((at - world.body().pos).length());
                }
            }
            assert_eq!(thrown(&events), 1, "the {kind:?} {pitch} {roll}: {events:?}");
            assert!(spread > 12.0, "they fell only {spread} from the {kind:?}");
            let tuning = &world.tuning;
            let (least, most) = (tuning.crash_least * 60.0, tuning.crash_most * 60.0);
            assert!(down as f32 >= least - 2.0 && down as f32 <= most + 2.0, "down {down} steps");
            // On their way back, then on it, on its wheels, with none of them left.
            assert!(matches!(world.seat(0).unwrap().rider, Rider::Mounting { .. }));
            let events = steps(&mut world, Input::NONE, 200);
            assert!(events.contains(&Event::BackOn { vehicle: 0 }), "{events:?}");
            assert!(!world.physics.bodies().any(|body| is_part(body.id)));
            assert_eq!(world.ride().grounded(), kind.vehicle().wheels.len());
            // And they drive on.
            let from = world.body().pos;
            let events = steps(&mut world, gas(), 90);
            assert!((world.body().pos - from).length() > 40.0, "the {kind:?} is stuck");
            assert_eq!(thrown(&events), 0, "{events:?}");
        }
    }
}

/// The parts of the first seat's rider as they are drawn, on their vehicle or off it.
fn drawn(world: &World) -> [Limb; LIMBS] {
    world.off_it(0).unwrap_or_else(|| {
        let (seat, body) = (world.seat(0).unwrap(), world.body());
        let ride = &seat.ride;
        let sits = pose(ride.vehicle(), ride.lean, &ride.poses(), &seat.tricks.posing);
        held(&sits, &frame_of(body.pos, body.turn))
    })
}

#[test]
fn one_who_gets_back_on_gets_up_whole_and_comes_to_the_seat_with_no_jump() {
    for kind in OPEN {
        for (pitch, roll, vel) in [
            (1.2, 0.0, vec3(120.0, 0.0, -60.0)),
            (0.0, 1.5, vec3(120.0, 0.0, -60.0)),
            (0.0, 3.1, vec3(20.0, 0.0, -60.0)),
            (0.9, 0.0, vec3(330.0, 0.0, -80.0)),
        ] {
            let mut world = dropped(kind, 24.0, pitch, roll, vel);
            let (mut was, mut on, mut stood) = (None::<[Limb; LIMBS]>, 0, 0);
            let mut before = Vec3::ZERO;
            for step in 0..500 {
                steps(&mut world, Input::NONE, 1);
                let rider = &world.seat(0).unwrap().rider;
                let back = matches!(rider, Rider::Mounting { .. });
                if !back && on == 0 {
                    was = matches!(rider, Rider::Down { .. }).then(|| drawn(&world));
                    continue;
                }
                on += u32::from(back);
                let limbs = drawn(&world);
                let said = format!("the {kind:?} {pitch} {roll}, step {step}");
                for from in SIDES {
                    for (upper, lower) in [(from, from + 1), (from + 2, from + 3)] {
                        let end = limbs[upper].at + limbs[upper].turn.apply(vec3(LENGTHS[upper], 0.0, 0.0));
                        let gap = (end - limbs[lower].at).length();
                        assert!(gap < 0.01, "{said}: they are apart by {gap}");
                    }
                }
                // Up off the ground: on their knees or their feet, or sat up on the way.
                let up = limbs[0].turn.apply(vec3(0.0, 0.0, 1.0)).z;
                stood += u32::from(up > 0.4 && limbs[0].at.z < 9.0 && limbs[1].at.z > 4.0);
                let low = limbs.iter().map(|limb| limb.at.z).fold(f32::INFINITY, f32::min);
                assert!(!back || low > -3.0, "{said}: a part is {low} in the ground");
                let was = was.replace(limbs).expect("they were down");
                // A long way back is a fast spring, but never a sudden one.
                let moved = limbs[0].at - was[0].at;
                let jump = (moved - before).length();
                assert!(jump < 3.5 && moved.length() < 20.0, "{said}: they jump by {jump}, {moved:?}");
                before = moved;
                if !back {
                    break;
                }
            }
            assert!(on > 27, "the {kind:?} {pitch} {roll}: back in {on} steps");
            assert!(stood > 4, "the {kind:?} {pitch} {roll}: they get up in {stood} steps");
        }
    }
}

#[test]
fn asking_gets_them_up_sooner() {
    let down = |b: bool| {
        let mut world = dropped(Kind::Quad, 20.0, 0.6, 0.0, vec3(200.0, 0.0, -200.0));
        let mut events = Vec::new();
        for step in 0..900 {
            events.extend(steps(&mut world, Input { b, ..Input::NONE }, 1));
            if events.contains(&Event::BackOn { vehicle: 0 }) {
                return step;
            }
        }
        panic!("never back on: {events:?}");
    };
    let (asked, left) = (down(true), down(false));
    assert!(asked <= left && left < 420, "{asked} asked, {left} not");
}

#[test]
fn leaning_with_the_slope_lands_what_throws_one_who_does_not() {
    // Fallen onto a hillside that goes down ahead at 0.7 radians, from a jump.
    let slope = 0.7;
    let tuning = Tuning::default();
    for kind in OPEN {
        let landing = |lean: bool| -> Landing {
            let mut physics = Physics3::new(10.0, vec3(0.0, 0.0, -tuning.gravity));
            let turn = Turn3::about(vec3(0.0, 1.0, 0.0), slope);
            let size = vec3(4000.0, 400.0, 40.0);
            physics.add(9, NewBody3::fixed(Shape3::Box { size }, vec3(0.0, 0.0, -20.0)).turn(turn));
            let handling = tuning.handling(kind);
            let at = vec3(0.0, 0.0, 60.0);
            let mut ride = Ride::new(kind, &mut physics, 0, at, Turn3::NONE, handling);
            physics.set_velocity(0, vec3(130.0, 0.0, 0.0));
            physics.step();
            for _ in 0..400 {
                let body = physics.body(0).unwrap();
                let ahead = body.turn.apply(vec3(1.0, 0.0, 0.0));
                let down = trig::atan2(-ahead.z, ahead.x);
                let forward = if lean && down < slope - 0.12 { 1.0 } else { 0.0 };
                let controls = Controls { lean: forward, ..Controls::default() };
                if let Some(landing) = ride.step(&mut physics, &controls, handling) {
                    return landing;
                }
                physics.step();
            }
            panic!("the {kind:?} never came down");
        };
        let handling = tuning.handling(kind);
        let (with, without) = (landing(true), landing(false));
        assert!(with.angle < 0.25 && with.angle < without.angle - 0.2, "{with:?} {without:?}");
        assert!(with.strain(handling) < 0.85, "the {kind:?} leaned: {with:?}");
        assert!(with.strain(handling) < without.strain(handling) - 0.15, "{with:?} {without:?}");
    }
}

#[test]
fn a_lean_turns_the_nose_as_long_as_it_is_held_and_leaves_it_there() {
    for kind in Kind::ALL {
        for (lean, way) in [(LEAN_FORWARD, -1.0), (LEAN_BACK, 1.0)] {
            let mut world = dropped(kind, 400.0, 0.0, 0.0, vec3(150.0, 0.0, 60.0));
            steps(&mut world, Input::NONE.holding(lean), 14);
            steps(&mut world, Input::NONE, 20);
            let set = nose(&world);
            assert!(set * way > 0.1, "the {kind:?}'s nose is at {set}");
            steps(&mut world, Input::NONE, 40);
            let later = nose(&world);
            assert!((later - set).abs() < 0.1, "the {kind:?}'s nose went from {set} to {later}");
        }
    }
}

#[test]
fn the_stick_leans_too_and_by_as_much_as_it_is_tipped() {
    let after = |aim: (i8, i8)| {
        let mut world = dropped(Kind::Quad, 400.0, 0.0, 0.0, vec3(150.0, 0.0, 60.0));
        steps(&mut world, Input { aim, ..Input::NONE }, 24);
        nose(&world)
    };
    let (none, half, all, back) = (after((0, 0)), after((0, -60)), after((0, -127)), after((0, 127)));
    assert!(all < half - 0.1 && half < none - 0.1 && back > none + 0.2, "{none} {half} {all} {back}");
}

#[test]
fn gas_held_over_a_jump_is_gas_and_pressed_in_the_air_it_is_a_lean() {
    let flown = |before: Input, after: Input| {
        let mut world = world(Kind::Quad, Start::Flat);
        steps(&mut world, before, 60);
        world.physics.place(0, vec3(700.0, 700.0, 400.0), Turn3::NONE);
        steps(&mut world, before, 10);
        steps(&mut world, after, 30);
        nose(&world)
    };
    let up = Input { up: true, ..Input::NONE };
    let (kept, pressed) = (flown(up, up), flown(gas(), up));
    assert!(kept > -0.35, "gas kept on puts the nose at {kept}");
    assert!(pressed < kept - 0.4, "pressed anew it is at {pressed}, kept {kept}");
}

#[test]
fn a_lean_held_goes_all_the_way_round_and_lands() {
    for kind in OPEN {
        for (lean, way) in [(LEAN_BACK, 1.0), (LEAN_FORWARD, -1.0)] {
            let mut world = dropped(kind, 14.0, 0.0, 0.0, vec3(150.0, 0.0, 110.0));
            let (mut turned, mut events) = (0.0, Vec::new());
            for _ in 0..400 {
                let left = std::f32::consts::TAU - turned * way;
                let input = if left > 0.35 { Input::NONE.holding(lean) } else { Input::NONE };
                events.extend(steps(&mut world, input, 1));
                let side = world.body().turn.apply(vec3(0.0, 1.0, 0.0));
                turned -= world.body().spin.dot(side) * DT;
                if world.ride().air == 0 && world.body().vel.z <= 0.0 {
                    break;
                }
            }
            let view = world.seat(0).unwrap().view;
            assert!(view.abs() < 0.3, "the view turned to {view} with the {kind:?}");
            let round = turned * way;
            assert!(round > 5.8 && round < 6.9, "the {kind:?} went round by {round}");
            assert_eq!(thrown(&events), 0, "the {kind:?}: {events:?}");
        }
    }
}

#[test]
fn a_lean_on_the_ground_moves_the_weight() {
    for kind in Kind::ALL {
        let front = |lean: Option<Act>| {
            let mut world = world(kind, Start::Flat);
            let input = lean.map_or(Input::NONE, |lean| Input::NONE.holding(lean));
            let events = steps(&mut world, input, 120);
            assert_eq!(thrown(&events), 0);
            assert!(world.body().vel.length() < 1.0, "the {kind:?} creeps");
            world.ride().wheels[0].load
        };
        let (forward, none, back) = (front(Some(LEAN_FORWARD)), front(None), front(Some(LEAN_BACK)));
        assert!(forward > none + 0.03 && back < none - 0.03, "{kind:?}: {forward} {none} {back}");
        assert!(back > 0.0, "the {kind:?} stands on its rear wheels");
    }
}

#[test]
fn one_no_one_sits_on_throws_no_one() {
    let mut world = world(Kind::Quad, Start::Flat);
    let over = Turn3::about(vec3(1.0, 0.0, 0.0), 3.0);
    world.physics.place(0, vec3(700.0, 700.0, 40.0), over);
    let events = steps(&mut world, Input::NONE, 330);
    assert_eq!(thrown(&events), 0, "{events:?}");
    assert!(world.body().turn.tilt() < 0.1, "it was not righted: {events:?}");
}

#[test]
fn a_crash_restores_and_runs_on_the_same_from_any_step() {
    let mut straight = dropped(Kind::Quad, 40.0, 0.9, 0.4, vec3(150.0, 20.0, -80.0));
    let mut events = Vec::new();
    for step in 0..420 {
        // The step it is thrown at, while they are down, and on the way back.
        if [1, 8, 12, 13, 14, 15, 16, 17, 60, 120, 200, 230].contains(&step) {
            let text = snapshot_json(&straight, step);
            let mut back = restore::<World>(&text).expect("a snapshot restores").state;
            assert!(back == straight, "it comes back otherwise at step {step}");
            let mut on = straight.clone();
            for _ in 0..90 {
                on.step(&gas(), &mut Vec::new());
                back.step(&gas(), &mut Vec::new());
            }
            assert!(state_hash(&on) == state_hash(&back), "from step {step} it goes otherwise");
        }
        straight.step(&Input::NONE, &mut events);
    }
    assert_eq!(thrown(&events), 1, "{events:?}");
    assert!(events.contains(&Event::BackOn { vehicle: 0 }));
}

#[test]
fn one_who_leaves_while_down_leaves_nothing_behind() {
    let mut world = dropped(Kind::Quad, 20.0, 1.2, 0.0, vec3(90.0, 0.0, -60.0));
    let events = steps(&mut world, Input::NONE, 40);
    assert_eq!(thrown(&events), 1);
    let mut inputs = [Input::NONE; SEATS];
    inputs[0] = Input::AWAY;
    world.step_players(&inputs, &mut Vec::new());
    world.check_invariants().unwrap();
    assert!(!world.physics.bodies().any(|body| is_part(body.id)));
    world.step_players(&[Input::NONE; SEATS], &mut Vec::new());
    assert_eq!(world.seat(0).unwrap().rider, Rider::On);
}

#[test]
fn a_ray_goes_past_a_rider_who_is_down_to_what_is_behind() {
    let mut world = dropped(Kind::Quad, 20.0, 0.0, 1.6, vec3(90.0, 0.0, -60.0));
    steps(&mut world, Input::NONE, 80);
    let trunk = world.physics.body(part(0, 0)).expect("they are down").pos;
    let (from, to) = (trunk + vec3(0.0, 0.0, 60.0), trunk - vec3(0.0, 0.0, 60.0));
    let hit = world.physics.ray(from, to, Some(0)).unwrap();
    assert!(is_part(hit.body), "{hit:?}");
    let hit = ray_past_riders(&world.physics, from, to, Some(0)).unwrap();
    // It may go on from a little inside of what a part lies on, less than its stride.
    assert!(!is_part(hit.body) && hit.at.z < 0.01 && hit.at.z > -1.5, "{hit:?}");
    assert!((hit.distance - (from.z - hit.at.z)).abs() < 0.01, "{hit:?}");
}

#[test]
fn the_fall_is_drawn_and_the_camera_goes_with_it() {
    let assets = engine::assets::Assets::of::<World>().unwrap_or_else(|errors| panic!("{errors}"));
    let mut world = dropped(Kind::Quad, 20.0, 0.9, 0.0, vec3(180.0, 0.0, -80.0));
    let (mut before, mut drawn, mut hidden) = (world.camera_of(0).from, 0, 0);
    for step in 0..330 {
        steps(&mut world, Input::NONE, 1);
        let from = world.camera_of(0).from;
        let moved = (from - before).length();
        assert!(moved < 16.0, "the camera jumps {moved} at step {step}");
        before = from;
        if step % 15 == 0 && world.off_it(0).is_some() {
            let mut list = DrawList::new();
            world.draw(&mut list);
            check_gpu::<World>(&list).unwrap_or_else(|why| panic!("step {step}: {why}"));
            let seen = seen_at(&list, assets, World::CANVAS_SIZE);
            let rider = seen.tag("rider", 0).expect("their parts are drawn");
            // Their quad may roll by between them and the camera, for a moment.
            hidden = if rider.seen > 60 { 0 } else { hidden + 1 };
            assert!(hidden < 3, "step {step}: only {} of the rider is seen", rider.seen);
            drawn += 1;
        }
    }
    assert!(drawn > 5, "{drawn}");
}

/// What the ground slopes along the way it goes where the first vehicle will
/// come down, by its path as it goes now: up ahead is above 0, in radians.
fn slope_below(world: &World) -> f32 {
    let body = world.body();
    let heading = Vec2::from_angle(body.turn.heading());
    let (mut at, mut vel) = (body.pos, body.vel);
    for _ in 0..400 {
        let next = at + vel * DT;
        vel.z -= world.tuning.gravity * DT;
        if let Some(hit) = ray_past_riders(&world.physics, at, next, Some(0)) {
            return trig::atan2(-hit.normal.ground().dot(heading), hit.normal.z);
        }
        at = next;
    }
    0.0
}

/// The input with a lean that brings the nose to the slope it will come down on.
fn matched(world: &World, input: Input) -> Input {
    let off = nose(world) - slope_below(world);
    match off {
        _ if world.ride().air < 8 || world.seat(0).unwrap().rider != Rider::On => input,
        _ if off > 0.1 => input.holding(LEAN_FORWARD),
        _ if off < -0.1 => input.holding(LEAN_BACK),
        _ => input,
    }
}

/// Prints how each vehicle comes down from the jumps, and how a minute flat out
/// across the basin goes, for one who never leans, one who leans to the slope and
/// one who holds a lean: `cargo test --release --test crash -- --ignored
/// --nocapture measure`.
#[test]
#[ignore = "it prints numbers and checks nothing"]
fn measure() {
    type How = (&'static str, fn(&World, Input) -> Input);
    let ways: [How; 4] = [
        ("no lean", |_, input| input),
        ("to the slope", matched),
        ("forward", |_, input| input.holding(LEAN_FORWARD)),
        ("back", |_, input| input.holding(LEAN_BACK)),
    ];
    for start in [Start::Jump, Start::Stunts] {
        for kind in Kind::ALL {
            for (how, lean) in ways {
                let mut world = world(kind, start);
                let mut said = String::new();
                for _ in 0..700 {
                    let input = if world.ride().air > 8 { lean(&world, gas()) } else { gas() };
                    for event in steps(&mut world, input, 1) {
                        match event {
                            Event::Landed { air, into, angle, .. } if air > 40 => {
                                said += &format!("  {air} steps, into {into:.0}, off {angle:.2}");
                            }
                            Event::Thrown { .. } => said += " THROWN",
                            _ => {}
                        }
                    }
                }
                println!("{start:?} {kind:?}, {how}:{said}");
            }
        }
    }
    std::thread::scope(|scope| {
        for kind in OPEN {
            for (how, lean) in [ways[0], ways[1]] {
                scope.spawn(move || {
                    let (mut jumps, mut threw, mut far, mut over) = (0, 0, 0.0, 0);
                    let mut causes = String::new();
                    for seed in 0..14_u64 {
                        let mut rng = Rng::new(seed);
                        let mut world = world(kind, Start::BASIN[seed as usize % Start::BASIN.len()]);
                        let mut input = gas();
                        for _ in 0..3600 {
                            if rng.chance(0.03) {
                                let way = rng.range_i32(0, 6);
                                (input.left, input.right) = (way == 0, way == 1);
                            }
                            let held = lean(&world, input);
                            let events = steps(&mut world, held, 1);
                            far += world.body().vel.length() * DT;
                            over += u32::from(world.seat(0).unwrap().rider != Rider::On);
                            for event in events {
                                match event {
                                    Event::Landed { air, .. } if air > 40 => jumps += 1,
                                    Event::Thrown { into, angle, .. } => {
                                        threw += 1;
                                        causes += &format!(" {into:.0}/{angle:.1}");
                                    }
                                    _ => {}
                                }
                            }
                        }
                    }
                    println!(
                        "14 minutes, {kind:?}, {how}: {jumps} jumps, {threw} thrown, {:.0} km/h, off {:.0} s:{causes}",
                        far / 840.0 * 0.36,
                        over as f32 / 60.0,
                    );
                });
            }
        }
    });
}

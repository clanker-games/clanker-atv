//! The game: its assets folder is its asset list, its course and its vehicles
//! are drawn where the physics has them, and what is driven can be seen.

use std::path::Path;

use atv::ride::Kind;
use atv::{Event, SEATS, Start, Tuning, World};
use engine::assets::check_folder;
use engine::parts::check_gpu;
use engine::prelude::*;
use engine::seen;

#[test]
fn the_assets_folder_is_the_asset_list_and_it_loads() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets");
    if let Err(problems) = check_folder(&folder, World::ASSETS) {
        panic!("assets:\n{problems}");
    }
}

#[test]
fn the_driven_vehicle_shows_through_a_drive_on_every_part_of_the_course() {
    for (kind, start) in Kind::ALL.into_iter().zip(Start::COURSE) {
        let tuning = Tuning { vehicle: kind, start, ..Tuning::default() };
        let script = Script::parse_inline("up:240 up+right:60 down:60").unwrap();
        let run = Run::<World>::new(1, tuning, script);
        let mut runner = run.runner();
        for frame in (0..=run.end()).step_by(60) {
            runner.run_to(frame);
            let world = runner.state();
            let seen = seen(world);
            let vehicle = seen.tag("vehicle", 0).unwrap();
            let name = kind.vehicle().name;
            assert!(vehicle.seen > 300, "frame {frame}: {} of the {name} show", vehicle.seen);
            assert_eq!(vehicle.off, 0.0, "frame {frame}: the {name} is off the canvas");
        }
    }
}

#[test]
fn start_changes_the_vehicle_where_it_stands_and_the_others_stand() {
    let script = Script::parse_inline("start wait:9 start wait:9 up:60").unwrap();
    let run = Run::<World>::new(1, Tuning::default(), script);
    let mut runner = run.runner();
    let before = runner.state().clone();
    runner.run_to(run.end());
    let swaps: Vec<Event> = runner.events().iter().map(|event| event.event.clone()).collect();
    let swap = |event: &&Event| matches!(event, Event::Swapped { .. });
    let kinds = [Kind::Bike, Kind::Buggy].map(|kind| Event::Swapped { vehicle: 0, kind });
    assert_eq!(swaps.iter().filter(swap).cloned().collect::<Vec<_>>(), kinds);
    let world = runner.state();
    for index in 0..SEATS {
        let went = (world.body_of(index).pos - before.body_of(index).pos).length();
        assert_eq!(went > 5.0, index == 0, "vehicle {index} went {went}");
    }
}

#[test]
fn a_vehicle_off_the_course_is_put_back() {
    let mut world = World::new(1, Tuning::default());
    world.physics.place(0, vec3(-300.0, 0.0, 10.0), Turn3::NONE);
    let mut events = Vec::new();
    for _ in 0..120 {
        world.step(&Input::NONE, &mut events);
    }
    assert!(events.contains(&Event::Returned { vehicle: 0 }), "{events:?}");
    assert!(world.body().pos.x > 0.0 && world.ride().grounded() == 4);
}

#[test]
fn a_tuning_no_vehicle_can_drive_with_is_said() {
    let mut tuning = Tuning::default();
    tuning.bike.top_speed = 0.0;
    let wrong = World::new(1, tuning).check_invariants().unwrap_err();
    assert!(wrong.contains("bike") && wrong.contains("top_speed"), "{wrong}");
}

/// Every tenth frame of a run, and its last.
fn on_the_gpu(tuning: Tuning, script: &str) {
    let script = Script::parse_for::<World>(script).expect("a valid script");
    let run = Run::<World>::new(1, tuning, script);
    let mut runner = run.runner();
    for frame in (0..run.end()).step_by(10).chain([run.end()]) {
        runner.run_to(frame);
        let mut list = DrawList::new();
        runner.state().draw(&mut list);
        if let Err(why) = check_gpu::<World>(&list) {
            panic!("frame {frame}: {why}");
        }
    }
}

#[test]
fn every_frame_with_a_scene_is_drawn_on_the_gpu() {
    for start in Start::COURSE.into_iter().chain(Start::BASIN).chain([Start::Bmx]) {
        let tuning = Tuning { start, ..Tuning::default() };
        on_the_gpu(tuning, "up:90 start up+left:60 b:30");
    }
}

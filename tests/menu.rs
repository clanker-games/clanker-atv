//! The menu Esc opens, the number plate (the engine's A201).

use atv::challenges::{CANS, LEAPS, RUNS, Under};
use atv::{Start, Tuning, World, menu};
use engine::prelude::*;

fn world(start: Start) -> World {
    World::new(1, Tuning { start, ..Tuning::default() })
}

fn drawn(world: &World, seat: u32, view: &MenuView) -> DrawList {
    let mut d = DrawList::new();
    world.draw_menu(seat, view, &mut d);
    d.check_vectors().unwrap();
    d
}

/// The box round all the letters of one place, and how many there are.
fn letters(d: &DrawList, place: u32) -> (Rect, usize) {
    let (mut least, mut most, mut count) = (vec2(f32::MAX, f32::MAX), vec2(f32::MIN, f32::MIN), 0);
    for command in d.tagged("word").filter(|command| command.tag.as_ref().unwrap().id == place) {
        let Op::Polygon { points, .. } = &command.op else { panic!("a letter is a polygon") };
        count += usize::from(!points.is_empty());
        for at in points {
            least = vec2(least.x.min(at.x), least.y.min(at.y));
            most = vec2(most.x.max(at.x), most.y.max(at.y));
        }
    }
    (Rect::new(least.x, least.y, most.x - least.x, most.y - least.y), count)
}

fn count(words: &str) -> usize {
    words.chars().filter(|letter| *letter != ' ').count()
}

#[test]
fn every_word_is_whole_and_in_its_place_with_any_number_of_rows() {
    let world = world(Start::Middle);
    let rows = World::MENU.rows.unwrap();
    for many in 1..=8 {
        for (title, note) in [
            ("Paused", None),
            ("The match goes on", Some(("Unsaved play is lost", true))),
            ("Waiting for Bartholomew the Third, who may have left", Some(("Saved", false))),
        ] {
            let all = (0..many).map(|row| match row {
                1 => ("Effects".to_string(), Some("100%".to_string())),
                _ => ("Quit to title".to_string(), None),
            });
            let said = note.map(|(note, warns)| (note.to_string(), warns));
            let view = menu_view(&rows, title, all.collect(), many - 1, said);
            let d = drawn(&world, 0, &view);

            let (at, seen) = letters(&d, menu::IN_TITLE);
            assert!(menu::TITLE.contains_rect(at), "{many} rows: `{title}` is at {at:?}");
            assert_eq!(seen, count(title));
            for (place, row) in (0..).zip(&view.rows) {
                let [x, y, w, h] = row.at;
                let (at, seen) = letters(&d, place);
                assert!(Rect::new(x, y, w, h).contains_rect(at), "row {place} of {many} is at {at:?}");
                let value = row.value.as_ref().map_or(0, |value| count(value) + 2);
                assert_eq!(seen, count(&row.words) + value);
            }
            let (at, seen) = letters(&d, menu::IN_FOOT);
            assert!(menu::FOOT.contains_rect(at), "{many} rows: the foot's words are at {at:?}");
            if let Some((note, _)) = note {
                assert_eq!(seen, count(note));
            }
        }
    }
}

#[test]
fn the_foot_of_the_plate_is_the_seats_own_cans_leaps_and_time() {
    let mut world = world(Start::Middle);
    let said = |world: &World, seat: usize| {
        let facts = menu::facts(world, seat).into_iter();
        facts.map(|(name, value)| format!("{name} {value}")).collect::<Vec<_>>()
    };
    assert_eq!(said(&world, 0), ["Cans 0/28", "Leaps 0/8", "Ring road --"]);
    assert_eq!((CANS.len(), LEAPS.len()), (28, 8));

    let run = |name: &str| RUNS.iter().position(|run| run.name == name).unwrap();
    let outing = &mut world.challenges.seats[1];
    (outing.cans, outing.leaps) = (0b1011, 0b11);
    outing.bests[run("DUNE DASH")] = 1500;
    assert_eq!(said(&world, 1), ["Cans 3/28", "Leaps 2/8", "Dune dash 0:25.0"]);
    world.challenges.seats[1].bests[run("RING ROAD")] = 3318;
    assert_eq!(said(&world, 1), ["Cans 3/28", "Leaps 2/8", "Ring road 0:55.3"]);
    // Out on another run, it is that one's time.
    let under = Under { run: run("DUNE DASH") as u8, next: 0, steps: 9, since: 9 };
    world.challenges.seats[1].under = Some(under);
    assert_eq!(said(&world, 1)[2], "Dune dash 0:25.0");
    assert_eq!(said(&world, 0), ["Cans 0/28", "Leaps 0/8", "Ring road --"]);
}

/// The track has no cans and no named jumps.
#[test]
fn on_the_bmx_track_it_is_the_longest_jump_and_the_lap() {
    let mut world = world(Start::Bmx);
    world.challenges.seats[0].longest = 21.6;
    let named = |name: &str, value: &str| (name.to_string(), value.to_string());
    assert_eq!(menu::facts(&world, 0), [named("Longest jump", "22 m"), named("BMX lap", "--")]);
}

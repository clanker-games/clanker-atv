//! The game under rollback (the engine's A128), with no window and no network:
//! clients over the engine's packet link in memory, which is late and loses
//! packets by a seed. Each driver changes what they hold often, so guesses of
//! the others are wrong and frames are stepped again. All must settle on the
//! world a straight run of the settled inputs gives.
//!
//! `cargo test --release --test rollback -- --nocapture --ignored` prints what
//! a match costs.

// The one place a clock is read: what the steps cost is the question here.
// The game itself reads none.
#![allow(clippy::disallowed_types)]

use std::time::{Duration, Instant};

use atv::crash::is_part;
use atv::tricks::{BIG_TRICK, TRICK};
use atv::{Event, LEAN_BACK, LEAN_FORWARD, MAP, Map, SEATS, Start, Tuning, World};
use engine::prelude::*;
use net::{DirectRelay, PacketHub, Rollback, RollbackLink};

/// The window the shipped player plays a rollback match with.
const WINDOW: u32 = 12;

/// What a seat holds at a frame: on the gas, weaving into the others, sliding,
/// and changing vehicle now and then.
fn held(seat: u32, frame: u64) -> Input {
    let at = frame + u64::from(seat) * 7;
    let weave = (at / 5) % 4;
    Input {
        up: at % 90 < 60,
        down: at % 90 >= 70,
        left: weave == 1,
        right: weave == 3,
        b: at % 50 > 42,
        start: at % 40 == 5,
        ..Input::NONE
    }
}

/// The same with a lean held for long, so whoever is in the air comes down wrong.
fn reckless(seat: u32, frame: u64) -> Input {
    let lean = if (frame + u64::from(seat) * 11) % 160 < 80 { LEAN_BACK } else { LEAN_FORWARD };
    let input = Input { up: true, down: false, start: false, ..held(seat, frame) }.holding(lean);
    // And tricks, which they hold for too long.
    match (frame + u64::from(seat) * 5) % 60 {
        0..15 => input.holding(TRICK),
        30..50 => input.holding(BIG_TRICK),
        _ => input,
    }
}

/// The same with every seat that picks the other map every two seconds, all but at once.
fn restless(seat: u32, frame: u64) -> Input {
    match (frame + u64::from(seat) * 3) % 120 {
        60..64 => Input::NONE.holding(MAP),
        70..74 => Input { a: true, ..Input::NONE },
        // Nothing between, or a turn of the handlebars picks another.
        64..76 => Input::NONE,
        _ => Input { start: false, ..held(seat, frame) },
    }
}

/// All six in the air over the middle, each turned over another way and with no
/// one strapped in, so every rider is down at once.
fn all_falling() -> World {
    let mut tuning = Tuning { start: Start::Middle, ..Tuning::default() };
    for handling in [&mut tuning.quad, &mut tuning.bike, &mut tuning.buggy, &mut tuning.truck] {
        (handling.land_angle, handling.land_speed) = (0.5, 100.0);
    }
    let mut world = World::new(1, tuning);
    for seat in 0..SEATS {
        let at = world.body_of(seat).pos + vec3(0.0, 0.0, 60.0);
        let turn = Turn3::about(vec3(1.0, seat as f32, 0.3), 1.0 + seat as f32 * 0.4);
        world.physics.place(seat as u32, at, turn);
        world.physics.set_velocity(seat as u32, vec3(90.0, 10.0 * seat as f32, 0.0));
    }
    world
}

struct Client {
    seat: u32,
    /// What its driver holds at a frame.
    held: fn(u32, u64) -> Input,
    link: RollbackLink<World, DirectRelay<net::MemoryPackets>>,
    settled: Vec<Vec<Input>>,
    again: u64,
    deepest: u64,
    /// How long each display frame's steps took.
    took: Vec<Duration>,
}

impl Client {
    fn new(
        hub: &PacketHub,
        players: u32,
        seat: u32,
        start: &World,
        held: fn(u32, u64) -> Input,
    ) -> Client {
        let relay = DirectRelay::new(SEATS as u32, seat, 7, hub.packets(seat));
        let mut rollback = Rollback::new(SEATS as u32, seat, World::ROLLBACK_DELAY, WINDOW);
        for away in players..SEATS as u32 {
            rollback.unseated(away);
        }
        Client {
            seat,
            held,
            link: RollbackLink::new(rollback, relay, start.clone()),
            settled: Vec::new(),
            again: 0,
            deepest: 0,
            took: Vec::new(),
        }
    }

    fn done(&self, end: u64) -> bool {
        self.link.frame() >= end && self.settled.len() as u64 >= end
    }

    /// One display frame, as the player's window does it.
    fn tick(&mut self, end: u64) {
        let began = Instant::now();
        let mut events = Vec::new();
        let again = self.link.poll(&mut events, &mut self.settled).unwrap();
        self.again += again;
        self.deepest = self.deepest.max(again);
        if self.link.frame() < end {
            let local = (self.held)(self.seat, self.link.frame());
            self.link.step(local, &mut events, &mut self.settled);
        }
        self.took.push(began.elapsed());
    }
}

/// `players` clients that play `end` frames, their packets two to
/// six ticks late and a tenth of them lost.
fn played(players: u32, end: u64, start: Start) -> Vec<Client> {
    played_by(players, end, World::new(1, Tuning { start, ..Tuning::default() }), held).0
}

/// The same with drivers who hold what `held` says, and the frames at which a
/// rider was down.
fn played_by(
    players: u32,
    end: u64,
    world: World,
    held: fn(u32, u64) -> Input,
) -> (Vec<Client>, u32) {
    let hub = PacketHub::new(SEATS as u32, 11, (2, 6), 100);
    let mut clients: Vec<Client> =
        (0..players).map(|seat| Client::new(&hub, players, seat, &world, held)).collect();
    for _ in 0..end * 4 {
        if clients.iter().all(|client| client.done(end)) {
            break;
        }
        hub.tick();
        for client in &mut clients {
            client.tick(end);
        }
    }
    assert!(clients.iter().all(|client| client.done(end)), "the match did not end");
    let first = &clients[0].settled;
    assert!(clients.iter().all(|client| client.settled == *first));
    let mut state = world;
    let mut down = 0;
    for inputs in first {
        state.step_players(inputs, &mut Vec::new());
        down += u32::from(state.physics.bodies().any(|body| is_part(body.id)));
    }
    for client in &clients {
        assert_eq!(client.link.rollback().desync(), None);
        assert_eq!(client.link.rollback().settled(), end);
        assert!(client.again > end / 2, "only {} stepped again", client.again);
        assert!(client.deepest <= u64::from(WINDOW));
        assert!(
            *client.link.state() == state,
            "player {} did not end on the world a straight run gives",
            client.seat + 1
        );
    }
    assert_eq!(state.riding().count(), players as usize);
    (clients, down)
}

#[test]
fn two_players_who_guess_wrong_end_on_one_world() {
    played(2, 480, Start::Middle);
}

#[test]
fn six_players_who_guess_wrong_end_on_one_world() {
    played(6, 300, Start::Middle);
}

#[test]
fn six_players_who_crash_end_on_one_world() {
    let (_, down) = played_by(6, 420, all_falling(), reckless);
    assert!(down > 72, "a rider is down in only {down} frames");
}

#[test]
fn players_who_go_from_map_to_map_end_on_one_world() {
    let world = World::new(1, Tuning { start: Start::Bmx, ..Tuning::default() });
    let (clients, _) = played_by(3, 420, world.clone(), restless);
    let mut straight = world;
    let mut went = Vec::new();
    for inputs in &clients[0].settled {
        let mut events = Vec::new();
        straight.step_players(inputs, &mut events);
        went.extend(events.into_iter().filter_map(|event| match event {
            Event::Travelled { map } => Some(map),
            _ => None,
        }));
    }
    assert_eq!(went, [Map::Basin, Map::Bmx, Map::Basin]);
}

#[test]
fn a_world_sent_to_a_player_who_joins_steps_as_the_one_it_was_sent_from() {
    // The newcomer has the state as JSON, sent as they come in.
    let inputs = |frame: u64, played: usize| -> Vec<Input> {
        let seat = |seat: usize| if seat < played { held(seat as u32, frame) } else { Input::AWAY };
        (0..SEATS).map(seat).collect()
    };
    let mut host = World::new(1, Tuning::default());
    for frame in 0..200 {
        host.step_players(&inputs(frame, 2), &mut Vec::new());
    }
    let sent = serde_json::to_string(&host).unwrap();
    let mut guest: World = serde_json::from_str(&sent).unwrap();
    assert!(guest == host);
    for frame in 200..400 {
        for world in [&mut host, &mut guest] {
            world.step_players(&inputs(frame, 3), &mut Vec::new());
        }
        assert!(guest == host, "they differ at frame {frame}");
    }
    assert_eq!(guest.riding().count(), 3);
}

#[test]
#[ignore = "a measure, run in release: cargo test --release --test rollback -- --nocapture --ignored"]
fn what_a_match_costs_for_two_and_for_six() {
    // The link is late and loses by a seed, so every run has the same frames,
    // and the least time of each is what it costs with nothing else running.
    println!("players  again/frame  deepest  mean ms  longest ms");
    let middle = |players| move || played(players, 900, Start::Middle);
    // The last is every rider down at once, most of the time they are in it.
    let crash = || played_by(6, 130, all_falling(), reckless).0;
    let matches: [(u32, &dyn Fn() -> Vec<Client>); 3] = [(2, &middle(2)), (6, &middle(6)), (6, &crash)];
    for (players, play) in matches {
        let mut clients = play();
        for _ in 0..4 {
            for (client, again) in clients.iter_mut().zip(play()) {
                assert_eq!((client.again, client.took.len()), (again.again, again.took.len()));
                for (least, took) in client.took.iter_mut().zip(again.took) {
                    *least = took.min(*least);
                }
            }
        }
        for client in clients {
            let ms = |time: Duration| time.as_secs_f64() * 1000.0;
            let frames = client.took.len() as f64;
            println!(
                "{players:<8} {:<12.1} {:<8} {:<8.2} {:.2}",
                client.again as f64 / frames,
                client.deepest,
                ms(client.took.iter().sum()) / frames,
                ms(client.took.into_iter().max().unwrap_or_default()),
            );
        }
    }
}

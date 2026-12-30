//! Bumps and riders: a small one throws nobody and tips nobody over, straight or in
//! a hard turn, and what should throw a rider still does. `measure` rides over both
//! maps for hours and counts who was thrown, and by what.

use std::collections::{BTreeMap, VecDeque};
use std::sync::atomic::{AtomicUsize, Ordering};

use atv::basin;
use atv::bmx::{self, track};
use atv::crash::Rider;
use atv::ride::{Kind, Landing};
use atv::{Event, Map, SEATS, SLIDE, Start, Tuning, World};
use engine::prelude::*;
use physics::prelude::*;

/// Those whose riders can be thrown.
const OPEN: [Kind; 2] = [Kind::Quad, Kind::Bike];

/// One player's input, and every other seat away.
fn alone(first: Input) -> [Input; SEATS] {
    let mut inputs = [Input::AWAY; SEATS];
    inputs[0] = first;
    inputs
}

/// Runs `count` jobs over the machine's cores, and gives what each gave in order.
fn each<T: Send>(count: usize, run: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let hands = std::thread::available_parallelism().map_or(4, |cores| cores.get());
    let mut all: Vec<(usize, T)> = std::thread::scope(|scope| {
        let work = || {
            let mut mine = Vec::new();
            loop {
                let index = next.fetch_add(1, Ordering::Relaxed);
                if index >= count {
                    return mine;
                }
                mine.push((index, run(index)));
            }
        };
        let hands: Vec<_> = (0..hands).map(|_| scope.spawn(work)).collect();
        hands.into_iter().flat_map(|hand| hand.join().expect("a ride")).collect()
    });
    all.sort_by_key(|one| one.0);
    all.into_iter().map(|one| one.1).collect()
}

/// The flat with one bump across the way, 28 units long as the course's are and this
/// high and wide, its middle `aside` of the vehicle's line. The vehicle comes at it at
/// `speed`.
fn at_a_bump(kind: Kind, speed: f32, high: f32, wide: f32, aside: f32) -> World {
    let mut world = World::new(1, Tuning { vehicle: kind, start: Start::Flat, ..Tuning::default() });
    let mut events = Vec::new();
    world.step_players(&alone(Input::NONE), &mut events);
    let from = vec2(700.0, 700.0);
    let rise = trig::atan2(high, 14.0);
    for (id, way) in [(900, -1.0), (901, 1.0)] {
        let turn = Turn3::about(vec3(0.0, 1.0, 0.0), rise * way);
        let top = vec3(from.x + 60.0 + 7.0 * way, from.y + aside, high / 2.0);
        let size = vec3(14.0 / trig::cos(rise), wide, 6.0);
        let center = top + turn.apply(vec3(0.0, 0.0, -3.0));
        world.physics.add(id, NewBody3::fixed(Shape3::Box { size }, center).turn(turn));
    }
    let World { physics, seats, .. } = &mut world;
    seats[0].as_mut().expect("a player").ride.place(physics, from.at_height(0.0), Turn3::NONE);
    physics.set_velocity(0, vec3(speed, 0.0, 0.0));
    world
}

/// Whether the rider was thrown in so many steps, and the most it tipped.
fn ridden(world: &mut World, steps: u32, input: impl Fn(&World) -> Input) -> (bool, f32) {
    let (mut events, mut most) = (Vec::new(), 0.0_f32);
    for _ in 0..steps {
        let input = input(world);
        world.step_players(&alone(input), &mut events);
        most = most.max(world.body().turn.tilt());
    }
    (events.iter().any(|event| matches!(event, Event::Thrown { .. })), most)
}

/// The gas up to a speed, and the wheel held over.
fn held(world: &World, speed: f32, steer: i32) -> Input {
    let gas = world.body().vel.length() < speed;
    Input { up: gas, left: steer < 0, right: steer > 0, ..Input::NONE }
}

#[test]
fn a_small_bump_throws_no_rider_straight_or_in_a_hard_turn() {
    let mut rides = Vec::new();
    for kind in OPEN {
        for speed in [70.0, 110.0, 150.0, 200.0] {
            for high in [1.0, 1.8, 2.5] {
                // All of its width, then under the wheels of one side.
                for (wide, aside) in [(80.0, 0.0), (8.0, 7.0), (8.0, -7.0)] {
                    for steer in [-1, 0, 1] {
                        rides.push((kind, speed, high, wide, aside, steer));
                    }
                }
            }
        }
    }
    let went = each(rides.len(), |index| {
        let (kind, speed, high, wide, aside, steer) = rides[index];
        let mut world = at_a_bump(kind, speed, high, wide, aside);
        // It begins to turn a little before the bump, and goes on turning after it.
        let near = |world: &World| world.body().pos.x > 760.0 - speed * 0.12;
        let mut turning = false;
        let mut input = move |world: &World| {
            turning |= near(world);
            held(world, speed, if turning { steer } else { 0 })
        };
        let (mut thrown, mut most) = (false, 0.0_f32);
        for _ in 0..150 {
            let input = input(&world);
            let one = ridden(&mut world, 1, |_| input);
            (thrown, most) = (thrown | one.0, most.max(one.1));
        }
        (thrown, most)
    });
    let thrown: Vec<_> = rides.iter().zip(&went).filter(|(_, went)| went.0).collect();
    assert!(thrown.is_empty(), "{} of {}: {thrown:?}", thrown.len(), rides.len());
}

#[test]
fn a_soft_touch_down_may_be_crooked_and_a_hard_one_may_not() {
    let tuning = Tuning::default();
    for kind in OPEN {
        let strain = |fall: f32, angle: f32| {
            // How fast it is after falling this many units.
            let into = (2.0 * tuning.gravity * fall).sqrt();
            let normal = vec3(0.0, 0.0, 1.0);
            let landing = Landing { air: 20, speed: into, into, angle, going: 180.0, normal };
            landing.strain(tuning.handling(kind))
        };
        // From half a meter up nobody is thrown by how it is turned alone, up to where
        // it goes over by itself. From five meters, 45 degrees off is a crash, and level
        // is not.
        assert!(strain(5.0, 0.9) < 1.0, "the {kind:?}: {}", strain(5.0, 0.9));
        assert!(strain(50.0, 0.785) > 1.0, "the {kind:?}: {}", strain(50.0, 0.785));
        assert!(strain(50.0, 0.1) < 1.0, "the {kind:?}: {}", strain(50.0, 0.1));
        assert!(strain(150.0, 0.0) > 1.0, "the {kind:?}: {}", strain(150.0, 0.0));
    }
}

/// How the riders of `measure` ride: the gas held, let go and pressed again, the slide
/// in turns, no faster than half, and the brake between.
const RIDERS: [&str; 5] = ["held", "taps", "slides", "slow", "brakes"];

/// A player who steers at random and looks at nothing, so also into what stands there.
#[derive(Clone)]
struct Hand {
    rng: Rng,
    steer: i32,
    steer_for: u32,
    gas: bool,
    gas_for: u32,
    slide_for: u32,
}

impl Hand {
    fn new(rng: Rng) -> Hand {
        Hand { rng, steer: 0, steer_for: 0, gas: false, gas_for: 0, slide_for: 0 }
    }

    fn input(&mut self, rider: &str, speed: f32) -> Input {
        if self.steer_for == 0 {
            self.steer = [-1, 0, 0, 0, 1][self.rng.range_f32(0.0, 5.0) as usize % 5];
            self.steer_for = self.rng.range_f32(8.0, 50.0) as u32;
        }
        self.steer_for -= 1;
        if self.gas_for == 0 {
            self.gas = !self.gas;
            let (least, most) = if self.gas { (20.0, 90.0) } else { (4.0, 25.0) };
            self.gas_for = self.rng.range_f32(least, most) as u32;
        }
        self.gas_for -= 1;
        if self.slide_for == 0 && self.steer != 0 && self.rng.range_f32(0.0, 60.0) < 1.0 {
            self.slide_for = 40;
        }
        self.slide_for = self.slide_for.saturating_sub(1);
        let input = Input { up: true, left: self.steer < 0, right: self.steer > 0, ..Input::NONE };
        match rider {
            "taps" => Input { up: self.gas, ..input },
            "brakes" => Input { up: self.gas, down: !self.gas, ..input },
            "slow" => Input { up: speed < 110.0, ..input },
            "slides" if self.slide_for > 0 => input.holding(SLIDE),
            _ => input,
        }
    }
}

fn ground(map: Map, at: Vec2) -> f32 {
    if map == Map::Bmx { bmx::ground(at) } else { basin::ground(at) }
}

/// How one was thrown.
struct Thrown {
    /// The highest its wheels were over the ground in the last second and a half.
    high: f32,
    /// Whether the ground there was gentle and it struck nothing on it either.
    gentle: bool,
    /// Whether it would have ridden on with its rider still on it.
    needless: bool,
}

/// Rides for 25 seconds from somewhere on the map. The steps with a rider on, and who
/// was thrown.
fn ride(map: Map, kind: Kind, rider: &str, seed: u64, tuning: &Tuning) -> (u32, Vec<Thrown>) {
    let start = if map == Map::Bmx { Start::Bmx } else { Start::Middle };
    let mut world = World::new(1, Tuning { vehicle: kind, start, ..tuning.clone() });
    let mut events = Vec::new();
    world.step_players(&alone(Input::NONE), &mut events);
    let mut rng = Rng::new(seed);
    let (at, heading) = if map == Map::Bmx {
        track::way(rng.range_f32(0.0, track::length()))
    } else {
        let mut any = || rng.range_f32(400.0, 4400.0);
        (vec2(any(), any()), rng.range_f32(0.0, std::f32::consts::TAU))
    };
    let World { physics, seats, .. } = &mut world;
    let turn = Turn3::about_z(heading);
    seats[0].as_mut().expect("a player").ride.place(physics, at.at_height(ground(map, at) + 1.0), turn);

    let mut hand = Hand::new(rng);
    let mut past: VecDeque<(f32, bool)> = VecDeque::new();
    let (mut rode, mut all) = (0, Vec::new());
    for _ in 0..1500 {
        let on = world.seat(0).is_some_and(|seat| seat.rider == Rider::On);
        let before = on.then(|| (world.clone(), hand.clone()));
        let input = if on { hand.input(rider, world.body().vel.length()) } else { Input::NONE };
        world.step_players(&alone(input), &mut events);
        rode += u32::from(on);
        let at = world.body().pos;
        let g = |x: f32, y: f32| ground(map, at.ground() + vec2(x, y));
        let slope = vec2(g(8.0, 0.0) - g(-8.0, 0.0), g(0.0, 8.0) - g(0.0, -8.0)).length() / 16.0;
        let hit = events.iter().any(|event| matches!(event, Event::Struck { other, .. } if *other != 10));
        past.push_back((at.z - ground(map, at.ground()) - kind.vehicle().stands(), slope > 0.5 || hit));
        if past.len() > 90 {
            past.pop_front();
        }
        if events.iter().any(|event| matches!(event, Event::Thrown { .. }))
            && let Some((before, hand)) = before
        {
            let high = past.iter().fold(0.0_f32, |high, one| high.max(one.0));
            all.push(Thrown {
                high,
                gentle: high < 10.0 && !past.iter().any(|one| one.1),
                needless: rides_on(before, hand, rider),
            });
        }
        events.clear();
    }
    (rode, all)
}

/// The same from there with a rider nothing throws: whether it never goes over.
fn rides_on(mut world: World, mut hand: Hand, rider: &str) -> bool {
    world.tuning.quad.land_angle = 0.0;
    world.tuning.bike.land_angle = 0.0;
    let mut events = Vec::new();
    for _ in 0..90 {
        let input = hand.input(rider, world.body().vel.length());
        world.step_players(&alone(input), &mut events);
        if world.body().turn.tilt() > 1.3 {
            return false;
        }
    }
    world.body().turn.tilt() < 0.8 && !events.iter().any(|event| matches!(event, Event::Righted { .. }))
}

#[test]
#[ignore = "prints who is thrown in hours of riding at random"]
fn measure() {
    const EACH: usize = 60;
    let tuning = Tuning::default();
    let mut rides = Vec::new();
    for map in [Map::Basin, Map::Bmx] {
        for kind in OPEN {
            for rider in RIDERS {
                rides.extend((0..EACH).map(|seed| (map, kind, rider, seed as u64)));
            }
        }
    }
    let went = each(rides.len(), |index| {
        let (map, kind, rider, seed) = rides[index];
        ride(map, kind, rider, seed, &tuning)
    });
    let mut sums: BTreeMap<String, (u32, [u32; 5])> = BTreeMap::new();
    for ((map, kind, _, _), (rode, all)) in rides.iter().zip(&went) {
        let sum = sums.entry(format!("{kind:?} on {map:?}")).or_default();
        sum.0 += rode;
        for one in all {
            let low = one.high < 10.0;
            let counts = [true, one.needless, low, low && one.needless, one.gentle];
            for (sum, counts) in sum.1.iter_mut().zip(counts) {
                *sum += u32::from(counts);
            }
        }
    }
    println!("thrown an hour: all, of them needless, within a meter of the ground, of them needless, and on gentle ground with nothing struck");
    for (who, (rode, counts)) in sums {
        let hours = rode as f32 / 216_000.0;
        println!("{who}: {hours:.1} h, {:.0?}", counts.map(|count| count as f32 / hours));
    }
}

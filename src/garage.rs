//! The vehicles: their sizes, where their wheels hang, and how each is drawn.
//!
//! The numbers here are the one place a vehicle's shape lives. The rules of
//! driving read them, `scripts/models.py` draws to them, and `tests/garage.rs`
//! holds the drawn solids to them.
//!
//! Ten units are a meter. A vehicle faces +x, +y is its right, z is up, and its
//! origin is the middle of its chassis, which is its body's place in the physics.

use engine::prelude::*;

mod body;
mod drawing;
mod poses;

pub use body::{LENGTHS, LIMBS, Limb, RIDER, SIDES, frame_of, held, joints, lies, limbs, turn_of_frame};
pub use drawing::{PAINTS, Stance, draw_rider, draw_vehicle, grips, pose, posed};
pub use poses::{Figure, Posing, Trick};

/// Scene units in a meter.
pub const METER: f32 = 10.0;

/// Every file in `assets/`.
pub const ASSETS: &[AssetFile<'static>] = &[
    AssetFile {
        name: "palette.txt",
        bytes: include_bytes!("../assets/palette.txt"),
    },
    AssetFile {
        name: "quad.mesh",
        bytes: include_bytes!("../assets/quad.mesh"),
    },
    AssetFile {
        name: "bike.mesh",
        bytes: include_bytes!("../assets/bike.mesh"),
    },
    AssetFile {
        name: "buggy.mesh",
        bytes: include_bytes!("../assets/buggy.mesh"),
    },
    AssetFile {
        name: "truck.mesh",
        bytes: include_bytes!("../assets/truck.mesh"),
    },
    AssetFile {
        name: "rider.mesh",
        bytes: include_bytes!("../assets/rider.mesh"),
    },
    AssetFile {
        name: "scenery.mesh",
        bytes: include_bytes!("../assets/scenery.mesh"),
    },
    AssetFile {
        name: "stunts.mesh",
        bytes: include_bytes!("../assets/stunts.mesh"),
    },
    AssetFile {
        name: "places.mesh",
        bytes: include_bytes!("../assets/places.mesh"),
    },
    AssetFile {
        name: "bmx.mesh",
        bytes: include_bytes!("../assets/bmx.mesh"),
    },
    AssetFile {
        name: "basin.land",
        bytes: include_bytes!("../assets/basin.land"),
    },
    AssetFile {
        name: "trim.mesh",
        bytes: include_bytes!("../assets/trim.mesh"),
    },
    AssetFile {
        name: "baked.txt",
        bytes: include_bytes!("../assets/baked.txt"),
    },
    AssetFile {
        name: "engine_quad_low.wav",
        bytes: include_bytes!("../assets/engine_quad_low.wav"),
    },
    AssetFile {
        name: "engine_quad_mid.wav",
        bytes: include_bytes!("../assets/engine_quad_mid.wav"),
    },
    AssetFile {
        name: "engine_quad_high.wav",
        bytes: include_bytes!("../assets/engine_quad_high.wav"),
    },
    AssetFile {
        name: "engine_bike_low.wav",
        bytes: include_bytes!("../assets/engine_bike_low.wav"),
    },
    AssetFile {
        name: "engine_bike_mid.wav",
        bytes: include_bytes!("../assets/engine_bike_mid.wav"),
    },
    AssetFile {
        name: "engine_bike_high.wav",
        bytes: include_bytes!("../assets/engine_bike_high.wav"),
    },
    AssetFile {
        name: "engine_buggy.wav",
        bytes: include_bytes!("../assets/engine_buggy.wav"),
    },
    AssetFile {
        name: "engine_truck_low.wav",
        bytes: include_bytes!("../assets/engine_truck_low.wav"),
    },
    AssetFile {
        name: "engine_truck_high.wav",
        bytes: include_bytes!("../assets/engine_truck_high.wav"),
    },
];

/// One wheel, as it hangs with the vehicle standing at rest on flat ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wheel {
    /// The hub's place from the chassis's origin.
    pub hub: Vec3,
    pub radius: f32,
    pub width: f32,
    pub steers: bool,
    pub drives: bool,
    /// Its solid, whose origin is the hub and whose axle is along y.
    pub solid: &'static str,
}

/// A kind of vehicle.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vehicle {
    pub name: &'static str,
    /// The chassis's box for the physics, centered on the origin.
    pub chassis: Vec3,
    pub wheels: &'static [Wheel],
    /// How far a hub moves up from rest until it stops, and down until it hangs.
    pub bump: f32,
    pub droop: f32,
    /// Where the rider sits, from the origin.
    pub seat: Vec3,
}

impl Vehicle {
    /// The height of the origin over flat ground with the vehicle at rest.
    pub fn stands(&self) -> f32 {
        self.wheels
            .iter()
            .map(|wheel| wheel.radius - wheel.hub.z)
            .fold(0.0, f32::max)
    }
}

/// Where a wheel is now, which the rules of driving work out and `draw` shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WheelPose {
    /// How far the hub is up from rest along the chassis's own z: positive is
    /// the suspension pressed in.
    pub lift: f32,
    /// The steering angle in radians, positive to the right.
    pub steer: f32,
    /// How far it has rolled, in radians, positive going forward.
    pub roll: f32,
}

const fn wheel(
    hub: Vec3,
    radius: f32,
    width: f32,
    steers: bool,
    drives: bool,
    solid: &'static str,
) -> Wheel {
    Wheel {
        hub,
        radius,
        width,
        steers,
        drives,
        solid,
    }
}

/// The ATV: small, quick to turn, and it slides.
pub const QUAD: Vehicle = Vehicle {
    name: "quad",
    chassis: vec3(17.0, 6.0, 4.0),
    wheels: &[
        wheel(vec3(6.4, -4.8, -2.2), 2.8, 2.0, true, true, "quad_front"),
        wheel(vec3(6.4, 4.8, -2.2), 2.8, 2.0, true, true, "quad_front"),
        wheel(vec3(-6.0, -4.6, -2.2), 2.8, 2.8, false, true, "quad_rear"),
        wheel(vec3(-6.0, 4.6, -2.2), 2.8, 2.8, false, true, "quad_rear"),
    ],
    bump: 1.6,
    droop: 1.4,
    seat: vec3(-2.2, 0.0, 3.6),
};

/// The dirt bike: two wheels, the fastest to turn and the easiest to drop.
pub const BIKE: Vehicle = Vehicle {
    name: "bike",
    chassis: vec3(13.0, 2.4, 5.0),
    wheels: &[
        wheel(vec3(7.6, 0.0, -2.8), 3.5, 1.1, true, false, "bike_front"),
        wheel(vec3(-7.0, 0.0, -2.9), 3.4, 1.4, false, true, "bike_rear"),
    ],
    bump: 2.0,
    droop: 1.4,
    seat: vec3(-2.0, 0.0, 4.6),
};

/// The dune buggy: low and wide, the hardest to tip over.
pub const BUGGY: Vehicle = Vehicle {
    name: "buggy",
    chassis: vec3(30.0, 10.0, 6.0),
    wheels: &[
        wheel(vec3(12.0, -8.0, -2.2), 3.8, 2.4, true, false, "buggy_front"),
        wheel(vec3(12.0, 8.0, -2.2), 3.8, 2.4, true, false, "buggy_front"),
        wheel(vec3(-10.5, -8.0, -1.6), 4.4, 3.6, false, true, "buggy_rear"),
        wheel(vec3(-10.5, 8.0, -1.6), 4.4, 3.6, false, true, "buggy_rear"),
    ],
    bump: 2.4,
    droop: 2.0,
    seat: vec3(0.0, 0.0, 0.0),
};

/// The desert truck: heavy, fast in a straight line, and it shoves.
pub const TRUCK: Vehicle = Vehicle {
    name: "truck",
    chassis: vec3(46.0, 17.0, 8.0),
    wheels: &[
        wheel(vec3(15.0, -9.4, -4.0), 4.8, 3.4, true, true, "truck_wheel"),
        wheel(vec3(15.0, 9.4, -4.0), 4.8, 3.4, true, true, "truck_wheel"),
        wheel(
            vec3(-14.0, -9.4, -4.0),
            4.8,
            3.4,
            false,
            true,
            "truck_wheel",
        ),
        wheel(vec3(-14.0, 9.4, -4.0), 4.8, 3.4, false, true, "truck_wheel"),
    ],
    bump: 3.0,
    droop: 2.6,
    seat: vec3(1.0, -3.8, 1.0),
};

pub const VEHICLES: [&Vehicle; 4] = [&QUAD, &BIKE, &BUGGY, &TRUCK];

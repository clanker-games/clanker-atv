//! A rider's tricks as they are drawn: where the hips, the hands and the feet
//! go for each, and the way there and back.
//!
//! A pose is a [`Posture`]: how the trunk is turned and where each hand and foot
//! is. It goes from one to another by the angles of the trunk, which may turn
//! right over, and [`Posture::pose`] is then the engine's pose of a body, whose
//! arms and legs keep their length and bend at their joints. Like the rest of
//! `garage` it knows no rule: `src/tricks.rs` says which trick is on and how far
//! out it is.

use engine::people::Pose;
use engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::ride::cross;

use super::body::RIDER;

/// What a rider does off the seat.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Trick {
    /// Both arms out wide.
    NoHander,
    /// One leg over the tank to the other side.
    CanCan,
    /// Hands on the bars and the body straight out behind.
    Superman,
    /// Flat on the back along the seat, boots up on the bars.
    LazyBoy,
    /// Both legs over the bars outside the arms, and the heels struck together.
    HeelClicker,
    /// One leg over the back to the other side, looking round after it.
    NacNac,
    /// Stood up with the toes under the bars and both arms overhead.
    Cliffhanger,
    /// On the hands, boots to the sky.
    Handstand,
    /// A strapped in driver's hands up off the wheel.
    HandsUp,
}

impl Trick {
    pub const ALL: [Trick; 9] = [
        Trick::NoHander,
        Trick::CanCan,
        Trick::Superman,
        Trick::LazyBoy,
        Trick::HeelClicker,
        Trick::NacNac,
        Trick::Cliffhanger,
        Trick::Handstand,
        Trick::HandsUp,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Trick::NoHander => "NO HANDER",
            Trick::CanCan => "CAN CAN",
            Trick::Superman => "SUPERMAN",
            Trick::LazyBoy => "LAZY BOY",
            Trick::HeelClicker => "HEEL CLICKER",
            Trick::NacNac => "NAC NAC",
            Trick::Cliffhanger => "CLIFFHANGER",
            Trick::Handstand => "HANDSTAND",
            Trick::HandsUp => "HANDS UP",
        }
    }

    /// Whether it is one of the four slow ones.
    pub const fn is_big(self) -> bool {
        matches!(
            self,
            Trick::HeelClicker | Trick::NacNac | Trick::Cliffhanger | Trick::Handstand
        )
    }

    /// Whether the hands stay on the bars.
    pub const fn holds_on(self) -> bool {
        !matches!(
            self,
            Trick::NoHander | Trick::LazyBoy | Trick::Cliffhanger | Trick::HandsUp
        )
    }
}

/// A trick some way out.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Figure {
    pub trick: Trick,
    /// The leg of one with a side to it: the right one, or the left.
    pub right: bool,
    /// How far out, from 0 on the seat to 1.
    pub share: f32,
}

/// What a rider is doing off the seat now.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Posing {
    pub now: Option<Figure>,
    /// The one before it, and how much of it is left: the rider goes from the one
    /// to the other and not by the seat.
    pub from: Option<Figure>,
    /// Steps since the rider left the seat, which its kicks and waves go by.
    pub age: u32,
}

/// How a rider holds themselves, from the chassis's origin.
#[derive(Clone, Copy, Debug)]
pub(super) struct Posture {
    pub hips: Vec3,
    /// How far the trunk is bent forward, over to a side and round, in radians.
    pub pitch: f32,
    pub roll: f32,
    pub twist: f32,
    /// How far the head is bent forward and turned to the right, by itself.
    pub nod: f32,
    pub look: f32,
    pub hands: [Vec3; 2],
    pub feet: [Vec3; 2],
    /// The way each elbow points, and each knee as the trunk is turned: once it
    /// is [`Posture::hinged`], the line the knee bends about.
    pub elbows: [Vec3; 2],
    pub knees: [Vec3; 2],
}

impl Posture {
    pub fn bend(&self) -> Turn3 {
        turned(self.pitch, self.roll, self.twist)
    }

    fn shoulder(&self, index: usize) -> Vec3 {
        self.hips + self.bend().apply(shoulder(side_of(index)))
    }

    fn hip(&self, index: usize) -> Vec3 {
        let turn = turned(0.0, self.roll, self.twist);
        self.hips + turn.apply(vec3(0.0, side_of(index) * RIDER.hip_out, 0.0))
    }

    /// The same, its knees given by the line each bends about, across the body.
    /// That line hardly turns from one posture to another, where the way a knee
    /// points goes right round, so a leg goes between them with no kick.
    fn hinged(self) -> Posture {
        let bend = self.bend();
        let knees = [0, 1].map(|index| {
            let across = cross(self.feet[index] - self.hip(index), bend.apply(self.knees[index]));
            across * (1.0 / across.length().max(1.0e-3))
        });
        let elbows = [0, 1].map(|index| {
            let across = cross(self.hands[index] - self.shoulder(index), self.elbows[index]);
            across * (1.0 / across.length().max(1.0e-3))
        });
        Posture { knees, elbows, ..self }
    }

    fn mixed(&self, to: &Posture, share: f32) -> Posture {
        let line = |a: f32, b: f32| a + (b - a) * share;
        let way = |a: Vec3, b: Vec3| a + (b - a) * share;
        let both = |a: [Vec3; 2], b: [Vec3; 2]| [way(a[0], b[0]), way(a[1], b[1])];
        Posture {
            hips: way(self.hips, to.hips),
            pitch: line(self.pitch, to.pitch),
            roll: line(self.roll, to.roll),
            twist: line(self.twist, to.twist),
            nod: line(self.nod, to.nod),
            look: line(self.look, to.look),
            hands: both(self.hands, to.hands),
            feet: both(self.feet, to.feet),
            elbows: both(self.elbows, to.elbows),
            knees: both(self.knees, to.knees),
        }
    }

    /// The engine's pose of a rider who holds themselves so, and is
    /// [`Posture::hinged`], seen from the chassis.
    pub fn pose(&self) -> Pose {
        let (bend, head) = (self.bend(), turned(self.nod, 0.0, self.look));
        let (ahead, right, up) = (vec3(1.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0), vec3(0.0, 0.0, 1.0));
        // Where a joint points, by the line it bends about.
        let points = |across: Vec3, reach: Vec3| cross(across, reach);
        Pose {
            hips: self.hips,
            neck: self.hips + bend.apply(up * RIDER.spine),
            hip_right: bend.apply(right),
            chest_right: bend.apply(right),
            face: head.apply(ahead),
            crown: head.apply(up),
            hands: self.hands,
            ankles: self.feet,
            elbows: [0, 1].map(|k| points(self.elbows[k], self.hands[k] - self.shoulder(k))),
            knees: [0, 1].map(|k| points(self.knees[k], self.feet[k] - self.hip(k))),
            feet: [ahead; 2],
        }
    }
}

/// A shoulder from the hips, on a trunk that is upright.
fn shoulder(side: f32) -> Vec3 {
    vec3(0.0, side * RIDER.shoulder_out, RIDER.spine - RIDER.shoulder_down)
}

fn turned(pitch: f32, roll: f32, twist: f32) -> Turn3 {
    Turn3::about_z(twist)
        * Turn3::about(vec3(1.0, 0.0, 0.0), roll)
        * Turn3::about(vec3(0.0, 1.0, 0.0), pitch)
}

fn side_of(index: usize) -> f32 {
    if index == 0 { -1.0 } else { 1.0 }
}

/// Where a trick has a rider all the way out, who sits as `sits` with their hands
/// on `grips`, and how far aside each foot swings on the way there.
fn target(
    trick: Trick,
    right: bool,
    sits: &Posture,
    grips: [Vec3; 2],
    age: u32,
) -> (Posture, [Vec3; 2]) {
    // The middle of the bars.
    let bars = (grips[0] + grips[1]) * 0.5;
    // The leg that goes over, and which way that is.
    let (over, side) = if right { (1, 1.0) } else { (0, -1.0) };
    // A beat a rider moves by while they hold it.
    let beat = |times: f32| {
        trig::sin(age as f32 * DT * times * std::f32::consts::TAU % std::f32::consts::TAU)
    };
    let mut to = Posture { hands: grips, roll: 0.0, twist: 0.0, look: 0.0, ..*sits };
    let mut swing = [Vec3::ZERO; 2];
    match trick {
        Trick::NoHander => {
            to.hips = sits.hips + vec3(0.2, 0.0, 1.3);
            to.pitch = -0.15;
            to.nod = -0.25;
            to.hands = shoulders(&to, |side| vec3(-0.9, side * 5.2, 2.0 + 0.7 * beat(2.0)));
            to.elbows = [vec3(-0.4, 0.0, -1.0); 2];
        }
        Trick::CanCan => {
            to.hips = sits.hips + vec3(1.2, 0.0, 1.0);
            to.pitch = 0.45;
            to.roll = side * -0.28;
            to.nod = 0.1;
            to.look = side * -0.5;
            to.feet[over] = to.hips + vec3(5.0, side * -6.4, 0.6 + 0.6 * beat(2.5));
            to.knees[over] = vec3(0.2, side * -0.2, 1.0);
            swing[over] = vec3(1.0, 0.0, 3.4);
        }
        Trick::Superman => {
            to.hips = bars + vec3(-9.1, 0.0, 1.7);
            to.pitch = 1.42;
            to.nod = 0.45;
            to.feet = [-1.0, 1.0].map(|side| {
                to.hips + vec3(-8.2, side * 2.2, 0.7 + 0.8 * side * beat(2.5))
            });
            to.knees = [vec3(1.0, 0.0, 0.0); 2];
            to.elbows = [vec3(-0.2, -1.0, 0.3), vec3(-0.2, 1.0, 0.3)];
            swing = [vec3(0.0, -2.2, -0.5), vec3(0.0, 2.2, -0.5)];
        }
        Trick::LazyBoy => {
            to.hips = sits.hips + vec3(1.0, 0.0, 0.5);
            to.pitch = -1.25;
            to.nod = -0.75;
            let head = to.hips + to.bend().apply(vec3(0.0, 0.0, RIDER.spine + 1.0));
            to.hands = [-1.0, 1.0].map(|side| head + vec3(-0.6, side * 1.5, -0.3));
            to.elbows = [vec3(0.2, -1.0, 0.3), vec3(0.2, 1.0, 0.3)];
            to.feet = [
                bars + vec3(0.7, -1.4, 1.5),
                bars + vec3(0.9, 0.2, 2.1 + 0.5 * beat(2.0).max(0.0)),
            ];
            to.knees = knees(&to, |side| vec3(0.0, side * 0.4, 1.0));
            swing = [vec3(0.0, -2.0, 2.0), vec3(0.0, 2.0, 2.0)];
        }
        Trick::HeelClicker => {
            to.hips = sits.hips + vec3(1.2, 0.0, 2.8);
            to.pitch = 0.95;
            to.nod = 0.3;
            // The heels strike, and strike again.
            let apart = 0.25 + 2.6 * (0.5 - 0.5 * trig::cos(age as f32 * DT * 16.0 % std::f32::consts::TAU));
            to.feet = [-1.0, 1.0].map(|side| bars + vec3(2.7, side * apart, 2.9));
            to.knees = knees(&to, |side| vec3(-0.1, side * 2.0, 0.7));
            to.elbows = [vec3(-0.6, -0.4, -0.6), vec3(-0.6, 0.4, -0.6)];
            swing = [vec3(0.0, -4.4, 1.0), vec3(0.0, 4.4, 1.0)];
        }
        Trick::NacNac => {
            to.hips = sits.hips + vec3(-0.2, side * -1.4, 1.7);
            to.pitch = 0.75;
            to.roll = side * -0.15;
            to.twist = side * -0.35;
            to.look = side * -1.3;
            to.nod = 0.1;
            to.feet[over] = to.hips + vec3(-4.6, side * -5.6, 1.4 + 0.7 * beat(2.5));
            to.knees[over] = vec3(1.0, side * 0.6, -1.0);
            swing[over] = vec3(-3.5, side * 1.0, 3.0);
        }
        Trick::Cliffhanger => {
            to.feet = [-1.0, 1.0].map(|side| bars + vec3(-0.6, side * 1.3, -0.5));
            to.hips = bars + vec3(-3.3, 0.0, 7.2);
            to.pitch = -0.22;
            to.nod = -0.45;
            to.hands = shoulders(&to, |side| vec3(-0.6, side * (1.7 + 0.5 * beat(2.0)), 5.3));
            to.elbows = [vec3(0.0, -1.0, 0.0), vec3(0.0, 1.0, 0.0)];
            to.knees = [vec3(1.0, -0.2, 0.0), vec3(1.0, 0.2, 0.0)];
            swing = [vec3(-1.5, -1.0, 1.0), vec3(-1.5, 1.0, 1.0)];
        }
        Trick::Handstand => {
            to.pitch = 2.99;
            to.hips = bars + vec3(-0.9, 0.0, 5.2) - turned(to.pitch, 0.0, 0.0).apply(shoulder(0.0));
            to.nod = 2.5;
            to.feet = [-1.0, 1.0].map(|side| {
                to.hips + vec3(-0.4 + 2.2 * side * beat(1.2), side * 0.8, 8.2)
            });
            to.knees = [vec3(1.0, 0.0, 0.0); 2];
            to.elbows = [vec3(-0.5, -1.0, 0.0), vec3(-0.5, 1.0, 0.0)];
            swing = [vec3(-5.0, -0.8, 0.0), vec3(-5.0, 0.8, 0.0)];
        }
        Trick::HandsUp => {
            to.nod = -0.2;
            to.hands = shoulders(&to, |side| {
                vec3(0.9, side * 4.2, 3.4 + 0.8 * beat(2.0))
            });
            to.elbows = [vec3(-0.3, -1.0, 0.0), vec3(-0.3, 1.0, 0.0)];
        }
    }
    (to, swing)
}

/// Each hand from its shoulder.
fn shoulders(at: &Posture, hand: impl Fn(f32) -> Vec3) -> [Vec3; 2] {
    let bend = at.bend();
    [-1.0, 1.0].map(|side| at.hips + bend.apply(shoulder(side)) + hand(side))
}

/// Knees that point a way of the vehicle's, as the trunk is turned.
fn knees(at: &Posture, way: impl Fn(f32) -> Vec3) -> [Vec3; 2] {
    let back = at.bend().inverse();
    [-1.0, 1.0].map(|side| back.apply(way(side)))
}

/// How a rider who sits as `sits` holds themselves with a trick on.
pub(super) fn posture(sits: Posture, grips: [Vec3; 2], posing: &Posing) -> Posture {
    let mut at = sits.hinged();
    // The swings of both are whole, so a leg on its way from the one to the other
    // goes round the hips and not through them.
    let mut aside = [Vec3::ZERO; 2];
    for figure in posing.from.iter().chain(&posing.now) {
        let share = figure.share.clamp(0.0, 1.0);
        let share = share * share * (3.0 - 2.0 * share);
        let (to, swing) = target(figure.trick, figure.right, &sits, grips, posing.age);
        at = at.mixed(&to.hinged(), share);
        for (aside, swing) in aside.iter_mut().zip(swing) {
            *aside = *aside + swing * (4.0 * share * (1.0 - share));
        }
    }
    for (foot, aside) in at.feet.iter_mut().zip(aside) {
        *foot = *foot + aside;
    }
    at
}

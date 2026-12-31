//! The menu Esc opens (the engine's A201), as the owner picked it on
//! 2026-12-31: the number plate on the front of a dirt bike, its bars behind it,
//! and on the plate's foot what the player has found and their best time.

use engine::FIGTREE_BOLD;
use engine::prelude::*;

use crate::challenges::{CANS, LEAPS, RUNS, Run, clock};
use crate::travel::Map;
use crate::{CANVAS_SIZE, World};

const RED: Color = Color::hex(0xd8392b);
const RED_DARK: Color = Color::hex(0xa3231b);
const BLACK: Color = Color::hex(0x14151b);
const BLACK_LIGHT: Color = Color::hex(0x22242d);
const PLATE: Color = Color::hex(0xf6f0e2);
const STEEL_DARK: Color = Color::hex(0x4a5058);
const STEEL: Color = Color::hex(0x717983);
const STEEL_MID: Color = Color::hex(0x9aa3ad);
const STEEL_LIGHT: Color = Color::hex(0xc9d0d6);
const YELLOW: Color = Color::hex(0xf2b632);
const MUD: Color = Color::hex(0xa87648);
const SHADOW: Color = Color::rgba(0, 0, 0, 120);

/// The plate's corners, to the right of its middle and from the top down. The
/// left side is the same.
const CORNERS: [(f32, f32); 4] = [(125.0, 30.0), (158.0, 65.0), (150.0, 254.0), (113.0, 338.0)];
/// What the plate is drawn about, its middle.
const MIDDLE: Vec2 = Vec2 { x: CANVAS_SIZE.0 as f32 / 2.0, y: 185.0 };
/// How large the red and the white are of the plate, along x and y.
const RED_PART: (f32, f32) = (0.972, 0.975);
const WHITE_PART: (f32, f32) = (0.935, 0.94);
/// The band behind the title, by its corners as the plate's.
const BAND: [(f32, f32); 3] = [(113.0, 42.0), (144.0, 71.0), (143.0, 84.0)];

/// Where the title is, where what was done is, and the line between that and the rows.
pub const TITLE: Rect = Rect::new(200.0, 42.0, 240.0, 42.0);
pub const FOOT: Rect = Rect::new(210.0, 277.0, 220.0, 43.0);
const LINE: Rect = Rect::new(217.0, 273.0, 206.0, 2.5);

/// How far a letter leans to the right for its height, in the title and in a row.
const TITLE_LEAN: f32 = 0.16;
const ROW_LEAN: f32 = 0.12;
/// The part of a row's height its letters are.
const LETTERS: f32 = 0.795;
/// What each letter is tagged with, `word` and one of these: a row's are its place
/// among the rows.
pub const IN_TITLE: u32 = 100;
pub const IN_FOOT: u32 = 101;
/// The room at each side of a row that its words leave for the mark.
const SIDE: f32 = 34.0;

/// Mud on the plate's foot: each spot's middle and how wide it is.
const SPOTS: [(f32, f32, f32); 14] = [
    (318.0, 332.5, 1.2),
    (436.0, 303.5, 2.2),
    (183.0, 317.0, 3.8),
    (342.5, 320.5, 2.4),
    (450.0, 273.0, 1.1),
    (329.5, 332.5, 2.8),
    (192.0, 245.0, 1.1),
    (411.0, 324.5, 2.2),
    (191.5, 280.5, 3.5),
    (316.0, 329.0, 3.4),
    (192.5, 293.0, 1.6),
    (198.0, 329.0, 1.6),
    (188.0, 250.5, 3.9),
    (319.5, 334.0, 4.5),
];

/// The plate's colors, for the page of the controls, and where the rows are.
pub const LOOK: MenuLook = MenuLook {
    font: MenuFont::Smooth,
    back: 0xf6f0e2,
    row: 0xe8dfca,
    chosen: 0xf6d27c,
    edge: 0xd8392b,
    ink: 0x14151b,
    dim: 0x4d515f,
    warn: 0xa3231b,
    rows: Some(MenuRows { at: (186.0, 92.0), wide: 268.0, pitch: 44.0, gap: 5.0, foot: 270.0 }),
};

/// What the foot of the plate says of a seat: a name and what it is at.
pub fn facts(world: &World, seat: usize) -> Vec<(String, String)> {
    let map = world.start.map();
    let Some(outing) = world.challenges.seats.get(seat) else { return Vec::new() };
    let mut facts = Vec::new();
    // The cans and the named jumps are the basin's alone.
    if map == Map::Basin {
        facts.push(("Cans".to_string(), format!("{}/{}", outing.cans.count_ones(), CANS.len())));
        facts.push(("Leaps".to_string(), format!("{}/{}", outing.leaps.count_ones(), LEAPS.len())));
    } else {
        facts.push(("Longest jump".to_string(), format!("{:.0} m", outing.longest)));
    }
    // The run one is on, or else the lap round the whole map, the last of its
    // runs, or while that has no time, another that has.
    let runs = || (0..RUNS.len()).rev().filter(|&at| RUNS[at].map == map);
    let on = outing.under.map(|under| usize::from(under.run));
    let timed = runs().find(|&at| outing.bests[at] > 0);
    if let Some(at) = on.or(timed).or(runs().next()) {
        let best = outing.bests[at];
        let time = if best > 0 { clock(best) } else { "--".to_string() };
        facts.push((name(&RUNS[at]), time));
    }
    facts
}

/// A run's name as a line of the plate has it: `Ring road`, `BMX lap`.
fn name(run: &Run) -> String {
    let words = run.name.split(' ').enumerate().map(|(at, word)| match at {
        _ if word == "BMX" => word.to_string(),
        0 => format!("{}{}", &word[..1], word[1..].to_lowercase()),
        _ => word.to_lowercase(),
    });
    words.collect::<Vec<_>>().join(" ")
}

/// The points of one side of a shape and of its other, mirrored about the plate's
/// middle, each `part` as far from it.
fn both_sides(right: &[(f32, f32)], part: (f32, f32), moved: Vec2) -> Vec<Vec2> {
    let at = |side: f32, (x, y): (f32, f32)| {
        MIDDLE + moved + vec2(side * x * part.0, (y - MIDDLE.y) * part.1)
    };
    let left = right.iter().rev().map(|&corner| at(-1.0, corner));
    right.iter().map(|&corner| at(1.0, corner)).chain(left).collect()
}

/// Bold letters, the left of the first at `pos` and the top of their line, that lean
/// to the right by `lean` of their height. They are tagged as `place`'s.
struct Letters {
    size: f32,
    lean: f32,
    place: u32,
}

impl Letters {
    fn draw(&self, d: &mut DrawList, pos: Vec2, words: &str, color: Color) {
        let face = &FIGTREE_BOLD;
        let k = self.size / face.em as f32;
        let base = pos.y + self.size / 2.0 + (face.up - face.down) as f32 * k / 2.0;
        let mut x = pos.x;
        for letter in words.chars() {
            let place = if letter.is_ascii_graphic() || letter == ' ' { letter } else { '?' };
            let letter = &face.letters[place as usize - ' ' as usize];
            let outline = (letter.outline.iter())
                .map(|&(px, py)| vec2(x + (px as f32 - self.lean * py as f32) * k, base + py as f32 * k))
                .collect::<Vec<_>>();
            d.polygon(&outline, color).tag("word", self.place);
            x += letter.wide as f32 * k;
        }
    }

    /// The same with the middle of the words at `middle`.
    fn centered(&self, d: &mut DrawList, middle: f32, top: f32, words: &str, color: Color) {
        self.draw(d, vec2(middle - bold_width(words, self.size) / 2.0, top), words, color);
    }
}

/// The largest size up to `size` at which `words` are no wider than `room`.
fn fitted(words: &str, size: f32, room: f32) -> f32 {
    size * (room / bold_width(words, size).max(1.0)).min(1.0)
}

/// `words` in two lines about as long as each other, or in one if they are one word.
fn halves(words: &str) -> Vec<&str> {
    let middle = words.len() / 2;
    let space = (words.match_indices(' ')).min_by_key(|(at, _)| at.abs_diff(middle));
    match space {
        Some((at, _)) => vec![&words[..at], &words[at + 1..]],
        None => vec![words],
    }
}

/// The points of the curve from the first of four to the last, bent toward the two between.
fn curve([from, out, back, to]: [Vec2; 4]) -> Vec<Vec2> {
    let at = |step: u32| {
        let t = step as f32 / 20.0;
        let u = 1.0 - t;
        from * (u * u * u) + out * (3.0 * u * u * t) + back * (3.0 * u * t * t) + to * (t * t * t)
    };
    (0..=20).map(at).collect()
}

/// The bars, their grips, levers and cables, and the fork, all behind the plate.
fn bike(d: &mut DrawList) {
    for side in [-1.0, 1.0] {
        let at = |x: f32, y: f32| vec2(MIDDLE.x + side * x, y);
        d.stroke(&[at(0.0, 46.0), at(125.0, 39.0), at(200.0, 20.0), at(280.0, 26.0)], 12.0, STEEL_DARK);
        d.stroke(&[at(0.0, 44.0), at(125.0, 37.0), at(200.0, 18.0), at(280.0, 24.0)], 4.5, STEEL_MID);
        d.stroke(&[at(225.0, 22.0), at(300.0, 27.0)], 22.0, BLACK);
        for rib in 0..8 {
            let (x, y) = (230.0 + rib as f32 * 9.0, 14.5 + rib as f32 * 0.5);
            d.stroke(&[at(x, y), at(x, y + 17.0)], 2.5, BLACK_LIGHT);
        }
        d.stroke(&[at(210.0, 35.0), at(235.0, 55.0), at(295.0, 58.0)], 5.5, STEEL_LIGHT);
        let cable = curve([at(210.0, 30.0), at(200.0, 90.0), at(165.0, 100.0), at(145.0, 130.0)]);
        d.stroke(&cable, 4.0, BLACK);
        d.stroke(&[at(118.0, 30.0), at(125.0, 360.0)], 22.0, STEEL);
        d.stroke(&[at(114.0, 30.0), at(121.0, 360.0)], 7.0, STEEL_LIGHT);
    }
}

fn plate(d: &mut DrawList) {
    d.polygon(&both_sides(&CORNERS, (1.0, 1.0), vec2(4.0, 6.0)), SHADOW);
    d.polygon(&both_sides(&CORNERS, (1.0, 1.0), Vec2::ZERO), BLACK);
    d.polygon(&both_sides(&CORNERS, RED_PART, Vec2::ZERO), RED);
    d.polygon(&both_sides(&CORNERS, WHITE_PART, Vec2::ZERO), PLATE);
    d.polygon(&both_sides(&BAND, (1.0, 1.0), Vec2::ZERO), RED);
    for side in [-1.0, 1.0] {
        let bolt = vec2(MIDDLE.x + side * 108.0, 38.0);
        d.ellipse(bolt, 4.5, 4.5, STEEL_DARK);
        d.ellipse(bolt - vec2(0.5, 0.5), 3.0, 3.0, STEEL_LIGHT);
    }
    d.rect(LINE, RED);
    for (x, y, wide) in SPOTS {
        d.ellipse(vec2(x, y), wide, wide * 0.8, MUD);
    }
}

/// The title in the middle of its band, in two lines when one would be small.
fn title(d: &mut DrawList, words: &str) {
    let words = words.to_uppercase();
    // A letter that leans is out past its width.
    let room = TITLE.w - 6.0;
    let one = fitted(&words, 38.0, room);
    let (lines, size) = if one >= 20.0 {
        (vec![words.as_str()], one)
    } else {
        let lines = halves(&words);
        let size = lines.iter().map(|line| fitted(line, 19.0, room)).fold(19.0, f32::min);
        (lines, size)
    };
    let top = TITLE.y + (TITLE.h - size * lines.len() as f32) / 2.0;
    for (at, line) in lines.into_iter().enumerate() {
        let letters = Letters { size, lean: TITLE_LEAN, place: IN_TITLE };
        letters.centered(d, MIDDLE.x, top + at as f32 * size, line, PLATE);
    }
}

/// The rows, all in letters of one size.
fn rows(d: &mut DrawList, rows: &[MenuRow]) {
    let line = |row: &MenuRow| match &row.value {
        Some(value) => format!("{} < {value} >", row.words),
        None => row.words.clone(),
    };
    let size = (rows.iter())
        .map(|row| fitted(&line(row), row.at[3] * LETTERS, row.at[2] - SIDE * 2.0))
        .fold(f32::MAX, f32::min);
    for (place, row) in (0..).zip(rows) {
        let [x, y, w, h] = row.at;
        if row.chosen {
            let over = h * 0.18;
            let bar = [vec2(x + over, y), vec2(x + w, y), vec2(x + w - over, y + h), vec2(x, y + h)];
            d.polygon(&bar, BLACK);
            let (tip, half) = (vec2(x + 13.0 + h * 0.36, y + h / 2.0), h * 0.27);
            let back = tip.x - h * 0.36;
            d.polygon(&[vec2(back, tip.y - half), tip, vec2(back, tip.y + half)], YELLOW);
        }
        let letters = Letters { size, lean: ROW_LEAN, place };
        let (ink, turned) = if row.chosen { (PLATE, YELLOW) } else { (BLACK, RED_DARK) };
        // A letter that leans is over to the right of where it stands.
        let left = x + (w - bold_width(&line(row), size)) / 2.0 + size * 0.1;
        let top = y + (h - size) / 2.0;
        letters.draw(d, vec2(left, top), &row.words, ink);
        if let Some(value) = &row.value {
            let from = left + bold_width(&format!("{} ", row.words), size);
            letters.draw(d, vec2(from, top), &format!("< {value} >"), turned);
        }
    }
}

pub fn draw(world: &World, seat: usize, menu: &MenuView, d: &mut DrawList) {
    bike(d);
    plate(d);
    title(d, &menu.title);
    rows(d, &menu.rows);
    let letters = |size: f32| Letters { size, lean: 0.0, place: IN_FOOT };
    if let Some((note, warns)) = &menu.note {
        let size = fitted(note, 19.0, FOOT.w);
        let ink = if *warns { RED_DARK } else { BLACK };
        letters(size).centered(d, MIDDLE.x, FOOT.y + (FOOT.h - size) / 2.0, note, ink);
        return;
    }
    let facts = facts(world, seat);
    let wide = FOOT.w / facts.len().max(1) as f32;
    for (at, (name, value)) in facts.iter().enumerate() {
        let middle = FOOT.x + wide * (at as f32 + 0.5);
        let (small, large) = (fitted(name, 13.0, wide - 6.0), fitted(value, 20.0, wide - 6.0));
        letters(small).centered(d, middle, FOOT.y + 3.0, name, RED_DARK);
        letters(large).centered(d, middle, FOOT.y + 20.0, value, BLACK);
    }
}

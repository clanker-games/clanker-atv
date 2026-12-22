//! The grade over the whole picture (the engine's A194): once a frame, after
//! the scene and before the HUD, and the paints a player tells the vehicles by
//! stay as far apart with it as without, for a player may turn it off.

use atv::garage::PAINTS;
use atv::{CANVAS_SIZE, GRADE, Start, Tuning, World};
use engine::assets::Assets;
use engine::prelude::*;

fn assets() -> &'static Assets {
    Assets::of::<World>().unwrap_or_else(|errors| panic!("{errors}"))
}

fn drawn(start: Start) -> DrawList {
    let mut d = DrawList::new();
    World::new(1, Tuning { start, ..Tuning::default() }).draw(&mut d);
    d
}

#[test]
fn each_frame_is_graded_once_and_the_hud_after_it() {
    for start in Start::COURSE.into_iter().chain(Start::BASIN) {
        let mut d = drawn(start);
        d.check_finish().unwrap_or_else(|why| panic!("{start:?}: {why}"));
        let at = |found: &dyn Fn(&engine::Command) -> bool| d.commands().iter().position(found);
        let finish = at(&|command| matches!(command.op, Op::Finish { .. })).expect("a finish");
        let hud = at(&|command| command.tag.is_some_and(|tag| tag.kind == "hud")).expect("a HUD");
        assert!(finish < hud, "{start:?}: the HUD is graded");
        // It does move the picture.
        let graded = rasterize_at(&d, assets(), CANVAS_SIZE, Overlay::Off);
        d.leave_out_finish();
        let plain = rasterize_at(&d, assets(), CANVAS_SIZE, Overlay::Off);
        let (x, y) = (CANVAS_SIZE.0 / 2, CANVAS_SIZE.1 * 3 / 4);
        assert_eq!(graded.pixel(x, y), GRADE.of(plain.pixel(x, y)), "{start:?}");
    }
}

/// The mean color of what is painted of the quad, graded or not, in white light.
fn mean(name: &'static str, graded: bool) -> [f32; 3] {
    const SIDE: u32 = 72;
    let back = Color::rgb(1, 2, 3);
    let far = assets().mesh(name).expect("a painted solid").reach() * 2.6;
    let mut d = DrawList::new();
    d.clear(back);
    d.scene(Camera3::look(vec3(far, far * 0.4, far * 0.6), Vec3::ZERO)).light(vec3(0.5, 0.35, 1.0)).soft();
    d.solid(name, Vec3::ZERO);
    d.end_scene();
    let picture = rasterize_at(&d, assets(), (SIDE, SIDE), Overlay::Off);
    let (mut sum, mut count) = ([0.0; 3], 0.0);
    for at in 0..SIDE * SIDE {
        let color = picture.pixel(at % SIDE, at / SIDE);
        if color != back {
            let color = if graded { GRADE.of(color) } else { color };
            sum = [sum[0] + f32::from(color.r), sum[1] + f32::from(color.g), sum[2] + f32::from(color.b)];
            count += 1.0;
        }
    }
    assert!(count > 100.0, "{name} is {count} pixels");
    sum.map(|sum| sum / count)
}

fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|k| (a[k] - b[k]) * (a[k] - b[k])).sum::<f32>().sqrt()
}

#[test]
fn the_paints_stay_as_far_apart_as_they_are_without_it() {
    let quads = ["quad_red", "quad_blue", "quad_yellow", "quad_green", "quad_violet", "quad_cyan"];
    assert_eq!(quads.map(|name| &name[5..]), PAINTS);
    for (index, a) in quads.into_iter().enumerate() {
        for b in &quads[..index] {
            let before = apart(mean(a, false), mean(b, false));
            let after = apart(mean(a, true), mean(b, true));
            println!("{a} and {b}: {before:.0} apart, {after:.0} graded");
            assert!(after >= 40.0 && after >= before * 0.95, "{a} and {b}: {before:.0} apart, {after:.0} graded");
        }
    }
}

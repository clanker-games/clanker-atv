//! Draws the whole basin from straight above to `out/map/map.png`, and with a
//! place, `cargo run -q --release --example map -- X,Y,Z X,Y,Z NAME`, the basin
//! as seen from the first toward the second.

use std::path::Path;

use atv::basin::{self, BASIN, MIDDLE};
use atv::{GRADE, LIGHT, TINT, World};
use engine::assets::Assets;
use engine::prelude::*;

const SKY: (Color, Color) = (Color::hex(0x6f_a8_dc), Color::hex(0xe8_d8_bc));

fn place(text: &str) -> Vec3 {
    let parts: Vec<f32> = text.split(',').filter_map(|part| part.parse().ok()).collect();
    let [x, y, z] = parts[..] else { panic!("{text} is not X,Y,Z") };
    vec3(x, y, z)
}

fn main() {
    let assets = Assets::of::<World>().unwrap_or_else(|errors| panic!("{errors}"));
    let asked: Vec<String> = std::env::args().skip(1).collect();
    let (camera, size, name) = match &asked[..] {
        [from, at, name] => (Camera3::look(place(from), place(at)), (1280, 720), name.as_str()),
        _ => {
            // As nearly straight down as a camera that is never rolled can look.
            let from = (MIDDLE + vec2(0.0, 6.0)).at_height(3000.0);
            (Camera3::look(from, MIDDLE.at_height(0.0)).height(BASIN * 0.94), (1440, 1440), "map")
        }
    };
    let mut d = DrawList::new();
    d.clear(SKY.1);
    let scene = d.scene(camera).light(LIGHT).soft().baked(basin::shade::STEPS).tint(TINT.0, TINT.1);
    scene.sky(SKY.0, SKY.1);
    if name == "map" {
        basin::draw_whole(&mut d);
    } else {
        basin::draw(&mut d, camera.from, 0);
    }
    d.end_scene();
    d.finish().graded(GRADE);
    let picture = engine::rasterize_at(&d, assets, size, Overlay::Off);
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("out/map");
    std::fs::create_dir_all(&folder).unwrap_or_else(|error| panic!("{error}"));
    let file = folder.join(format!("{name}.png"));
    picture.write_png(&file, 1).unwrap_or_else(|error| panic!("{error}"));
    println!("{}", file.display());
}

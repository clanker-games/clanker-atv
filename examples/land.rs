//! Writes `assets/basin.land` from `src/basin/shape.rs` and `assets/trim.mesh`
//! and `assets/baked.txt` from `src/basin/shade.rs`, and `assets/bmx.mesh`, the
//! BMX track's ground, from `src/bmx/track.rs`: `cargo run -q --release --example land`. The files
//! are never edited by hand, and `tests/basin.rs` or `tests/bmx.rs` fails when one
//! is not what the code gives.

use std::path::Path;

fn main() {
    write("bmx.mesh", &atv::bmx::track::mesh_file());
    write("basin.land", &atv::basin::shape::land_file());
    match atv::basin::shade::files() {
        Ok(look) => {
            write("trim.mesh", &look.trim);
            write("baked.txt", &look.baked);
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}

fn write(name: &str, text: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets").join(name);
    if let Err(error) = std::fs::write(&path, text) {
        eprintln!("{}: {error}", path.display());
        std::process::exit(1);
    }
    println!("{}: {} bytes", path.display(), text.len());
}

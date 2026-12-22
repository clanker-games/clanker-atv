//! Writes `assets/basin.land` from `src/basin/shape.rs`:
//! `cargo run -q --example land`. The file is never edited by hand, and
//! `tests/basin.rs` fails when it is not what the code gives.

use std::path::Path;

fn main() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/basin.land");
    let text = atv::basin::shape::land_file();
    if let Err(error) = std::fs::write(&path, &text) {
        eprintln!("{}: {error}", path.display());
        std::process::exit(1);
    }
    println!("{}: {} bytes", path.display(), text.len());
}

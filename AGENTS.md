# Clanker ATV

A game on Clanker Engine, a 2D engine in Rust made for AI agents: everything is code or plain data, and every frame can be run, read, drawn and checked headless. The game is tag on off-road vehicles in an open world, the owner's idea: [docs/design.md](docs/design.md) has what they decided and what is only suggested. So far there are the vehicles, in `src/garage.rs`, how they drive, in `src/ride.rs`, and the land they drive on, the basin, in `src/basin.rs`. There is no tag yet.

## Tools

- Clanker Engine, at `../clanker-engine`, used by path. Its guide, `../clanker-engine/docs/guide.md`, is how to make a game with it: read it first. The reference docs it links, and the source of its crates, are there too. Nothing else in that repository is about making a game.
- `cargo sim`, `cargo play` and `cargo ship`, the engine's tools for this game, in `tools/`.
- Rust 1.99.0, pinned by `rust-toolchain.toml`.
- `physics`, the engine's rigid bodies with its `3d` feature. No other crates in the game: a test fails if `[dependencies]` holds anything but `engine`, `physics` and `serde`.

## The project

- The canvas is 640×360, `CANVAS_SIZE`. The frame is a scene in 3D ("Scenes" in the engine's guide) with a HUD in 2D over it. The window draws the scene on the GPU, `GPU_SCENE` (the engine's A192), at the window's size, and `sim` and its screenshots on the CPU at the canvas's. Put a layer, lights or a blend before the scene: one after it sends the frame back to the CPU, and a test in `tests/world.rs` fails.
- In the scene x is right and y is down seen from above, and z is up. Ten units are a meter. A vehicle faces +x and its right is +y.
- The game steps at a fixed 60 Hz. Frame 0 is the state after `new`, frame N the state after N steps.
- `src/lib.rs` is the game, a `World` that implements the engine's `Game`, whose `NAME` is `atv` and `TITLE` `Clanker ATV`. `tuning.toml` holds its tuning: a table a vehicle of how it drives, each number explained above the first. Asset files go in `assets/`, listed in `garage::ASSETS`.
- `src/garage.rs` is each vehicle's chassis, wheels, suspension travel and seat, the one place those numbers live: the driving rules read them and `scripts/models.py` draws to them.
- `src/garage/drawing.rs` is `draw_vehicle(d, vehicle, paint, &Stance, id)`: a vehicle in one of six `PAINTS`, its wheels, wishbones and shocks where each `WheelPose` has them, and its rider, whose hands and feet follow the bars and pegs. It only draws.
- `assets/*.mesh` are written by `python scripts/models.py`, from the shapes in `scripts/solids.py`: change the script, not the files. A solid is at most 256 corners and 512 triangles, and the script writes no file that has one over. The paints are nudges of the palette's one red, whose 32 colors are full. `scenery.mesh` is what stands on the land, with `it_sign`, the word over whoever is tagged.
- `GRADE` in `src/lib.rs` moves the colors of the whole picture after the scene and before the HUD (the engine's A194, `d.finish()`): the gentle one the owner picked on 2026-12-22. It is the look only, and a player may turn it off, so nothing is told by it alone. `tests/grade.rs` checks that the paints stay as far apart under it as without.
- `assets/stunts.mesh`, ramps, a loop and what is driven through, and `assets/places.mesh`, landmarks, buildings, wrecks and plants, are written by `python scripts/world.py`. Each solid's first line in the file says how large it is, which way it is driven and where its moving part goes. `tests/stunts.rs` drives every vehicle at each on its own triangles, `Shape3::mesh_of`, so a change to a ramp's shape is tried, not only looked at.
- `examples/gallery.rs` draws the models to `out/gallery`: `cargo run -q --example gallery`, or with the names of the pictures wanted. It reads the files on disk, so after a change to the script alone run `target/debug/examples/gallery.exe` with no build. `tests/garage.rs` holds the wheels drawn to the sizes and places in `src/garage.rs`.
- `src/basin.rs` is the basin, 4,800 units a side: `THINGS` is everything that stands on it, each drawn, solid and with level ground under it. A thing is `exact`, its own triangles, when it is driven on, through or under, and else `hull`, which costs the state little. `src/basin/shape.rs` is the ground as a function, with its roads, canyon, buttes and heaps. `src/basin/shade.rs` is how that ground looks: a tone for each triangle, and the laid pieces with the road's edges, the ruts and the far cliffs. `src/basin/scatter.rs` is its small plants and stones, which are drawn only: nothing hits them and they are not in the state. After a change to any of the first three, or to the sun in `src/lib.rs`, `cargo run -q --release --example land` writes `assets/basin.land`, `assets/trim.mesh` and `assets/baked.txt`: a test fails until it does. Never merge those three: merge the code and write them again.
- In the basin a slope a vehicle must not climb is sheer, since one at speed runs up any other, and a swell a road goes over is long, or its crest throws a vehicle off. `tests/basin.rs` drives every vehicle round the ring road, up and down the hill, through the canyon and at the walls: run it after a change to the land, and `cargo test --test basin -- --ignored --nocapture measure` to read how each drive went.
- `cargo run -q --release --example time` is how long frames and steps take round the ring road. A frame has 16.7 ms, and half of it goes to shadows.
- `src/ride.rs` is a vehicle's springs, tyres and driving. A `Ride` is one dynamic box in the `Physics3` with rays for wheels: call `ride.step(&mut physics, &controls, handling)` before `physics.step()`. It knows nothing of the course, so any fixed body is ground, a land of heights too. `Ride::poses` gives the `WheelPose`s to draw.
- `vehicle` and `start` in the tuning pick who drives and where: `cargo sim run --set vehicle=bike --set start=jump --input "up:480"`. `src/start.rs` has the starts: in the basin `middle`, `stunts`, `loop`, `canyon`, `town`, `wreck` and `mine`, and on the test course, `src/course.rs`, `flat`, `bumps`, `jump` and `slope`.
- Up or `a` is the gas, down brakes and then goes backward, `b` locks the rear wheels or asks to be righted, up and down tip the nose in the air, and `start` is the next vehicle.
- `cargo test --test ride -- --ignored --nocapture measure` prints each vehicle's speeds, stops, circles, jump and bumps: run it before and after a change to the handling.
- The buttons are `left`, `right`, `up`, `down`, `a`, `b` and `start`. In the window: arrows or WASD, Space or Z for `a`, X for `b`, Enter for `start`. Game code reads `Input`, never keys. Name a button in the game's text as `{a}`, `{b}` or `{start}`, never as a key, so a player on a gamepad reads its own buttons; a line of what the buttons do is the engine's `HintBar` ("Teaching the controls" in the engine's docs/guide.md). A tutorial is the engine's `Lesson` steps and `Lessons` in the state ("Lessons" there), never hand-made flags.
- The mouse is read only by a game that sets `Game::POINTER`: then `Input` has the left, right and middle buttons and the pointer in canvas pixels, and scripts write it as `mouse_left@120,40`. A game that turns its view with the mouse sets `Game::LOOK` instead, never both: the window holds the mouse, `input.look` is how far it moved in the step, there is no pointer, and scripts write a move as `~dx,dy`. The guide has the rest.
- Any other key, a letter say, and a gamepad's shoulders, triggers and right stick reach the game only as actions of its own, `Game::ACTIONS`: `Action::new("ult", "Ultimate").key(Bind::Q).pad(Bind::PadRB)`, read with `input.held(ULT)` and named in text as `{ult}`. The player rebinds them in the menu's `Controls`, so never write a key's name in the game's text. Scripts hold one by its name, `ult:10`. "Actions" in the guide has the rest.
- `tests/dependencies.rs` checks the dependencies, `tests/ride.rs` the driving, and `tests/world.rs` the assets folder and that the driven vehicle shows.
- `Cargo.toml` pins the engine's commit in `[workspace.metadata.engine] rev`, and `.github/workflows/ship.yml` builds the game on GitHub for Windows, Linux and the browser from it.
- `NOTES.md` is what changed for the players, which each release carries and the launcher and the games page show: a draft under `# Next`, then each release's notes, newest first. The guide's "Release notes" has its shape.

## Working rules

- Change only this folder. The engine is read-only.
- Check the engine's API against its guide and source, not memory.
- Ground drawn by `ground` lines starts from one main tone that covers about three quarters of each kind, as the guide's "Ground" shows: `JOO` or `JOa`, not `JO`, which splits it half and half and reads as camouflage.
- Write tests with the code. A feature without a headless test is not finished.
- Keep tool output short by default, because it lands in an agent's context. Write full dumps to files.
- `cargo test` and `cargo lint` both pass when the work is done.
- Stage files by name and never throw away changes that are not yours: another session may be working here. `.claude/settings.json` denies the commands that would, `git add -A` and `git reset --hard` among them, and the reads of the owner's sign-in tokens.
- A change a player would notice adds its line under `# Next` in `NOTES.md`, in the player's words, in the commit that makes it. Before a release is tagged, `cargo ship notes TAG` makes the draft that tag's notes: commit it, then tag.

## Environment

- Windows 11. The default shell is PowerShell.
- The folder is a git repository on branch `main`.

## Commands

- `cargo test`: every test of the game.
- `cargo lint`: clippy on the game and its tools with warnings as errors. It enforces the bans that keep game code deterministic.
- `cargo sim run --input "right:40 right+a:20"`: run a script headless. It prints the frames and the hash, and writes the state, the events and the replay in `out/sim`. `--get PATH` prints one field of the end state, `--events all` the events.
- `cargo sim run --input "right:40" --shot end`: the same with a ×2 PNG of the end frame in `out/sim`. `--sheet every:10` puts up to 16 frames on one sheet, and `--pick X,Y` names every draw command that wrote that pixel.
- `cargo play`: the window, to play. R resets, F12 bookmarks the frame on screen, Esc quits. It applies edits to `tuning.toml` and the asset files as they are saved. An agent that opens it gives it `--out out/test/NAME`.
- Saving: when the game first saves, set `const SLOTS: u32 = 3;` and give `fn summary`, so the shipped player opens on a title screen with `Continue`, `New game`, `Load` and `Delete` (the engine's A147, "Save slots and the title screen" in its guide); a signed-in player's slots 1 to 3 are then kept in the cloud too, with no code of the game's (A188, "Saves in the cloud").
- `cargo sim assets` draws every sprite and map on one sheet, `cargo sim sound NAME` writes a sound as a WAV and a picture, `cargo sim check` and `cargo sim fuzz` check runs, and `cargo sim search` finds input that reaches a goal. `cargo sim run --help` lists every flag, and the guide has the rest.
- `cargo ship`: the game for people without Rust, in `out/ship`: a zip for this machine and a zip of the web page for itch.io. `cargo ship serve` plays the web page on localhost, and `cargo ship pin` pins the engine's commit for CI. The guide's "Shipping" has the rest.
- `python ../clanker-engine/scripts/sound_pick.py "a big dog barking once" --animal dog`: an animal's sound, cut from the engine's library of recordings that are free to use and ordered by the ear; `open` gives the owner a page to click each clip and pick one; `take CLIP ASSET` puts one in the game with its credit in `CREDITS.txt`, which `cargo ship` ships. An animal is a recording, never layers or sfxr. The guide's "Sound" has the rest.

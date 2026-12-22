# Clanker ATV: design

A game of tag on off-road vehicles in one open world, with friends. It is the owner's idea, from 2026-12-21: the free-roaming multiplayer of an off-road racing game of the PlayStation 2 years, and the tag they made up to play in it. The vehicles, land and names here are our own; none are taken from that game.

What the owner has said is under "Decided". All else is a suggestion until the owner rules on it.

## Decided

- Vehicles: ATVs, and other different vehicles.
- The game is tag, in an open world, with other players.
- Any touch passes "it" on, however light: no ram is needed (2026-12-21).
- Later, not now: many variations of tag, and things like a missile that flies straight (2026-12-21).
- Flips and other tricks are in for the fun of them, and need give no advantage (2026-12-21).
- The engine's open world (A190) and shared worlds (A191) are being built now, so the game starts with its assets and its suspension, which wait for neither.

## Suggested

- Players: two to six in a rollback match, as Land Ho! has. No lockstep.
- Vehicles: a quad, a dirt bike, a dune buggy and a desert truck, each good at something: the bike turns, the buggy stays upright, the truck shoves, the quad does a little of all.
- Tag: the one tagged cannot tag back for a few seconds. The least time as "it" wins.
- "It" is seen from far off: a beam of light over the vehicle.
- Other modes to try after it: everyone tagged joins "it" until one is left; and keep-away, where everyone wants to hold the thing.
- The missile: fired by whoever is "it", straight ahead with no homing, and a hit counts as a touch. One at a time, with a wait, so a chase is still won by driving.
- Tricks: the game names a flip, a barrel roll, a spin and a long jump as they land, and keeps each player's best, with no effect on tag. `stunts.mesh` has the ramps and the loop for them.
- A crash throws the rider, who is back on after a moment. Falling off costs time, never the round.

## Units

- Ten units are a meter. x is right and y is down seen from above, z is up. A vehicle faces +x.
- `src/garage.rs` holds each vehicle's sizes and wheels. The driving rules read it and the solids are drawn to it.

## Built

- Driving, in `src/ride.rs`, on a test course: springs, sliding, a bike that leans, tipping the nose in the air, and a vehicle on its back put back on its wheels after a second and a half, or sooner when asked. A crash throws no rider yet, and there is no tag and no land.
- The models of the world, not yet placed on any land. The quad goes round the loop from 170 units a second and the buggy from 150 to 210. The truck bottoms out in it, and the bike falls, since `src/ride.rs` balances it from the ground and not from the wall it is on. `berm` has not been driven.

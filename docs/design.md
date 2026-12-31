# Clanker ATV: design

A game of tag on off-road vehicles in one open world, with friends. It is the owner's idea, from 2026-12-21: the free-roaming multiplayer of an off-road racing game of the PlayStation 2 years, and the tag they made up to play in it. The vehicles, land and names here are our own; none are taken from that game.

What the owner has said is under "Decided". All else is a suggestion until the owner rules on it.

## Decided

- Vehicles: ATVs, and other different vehicles.
- The game is tag, in an open world, with other players.
- Any touch passes "it" on, however light: no ram is needed (2026-12-21).
- Later, not now: many variations of tag, and things like a missile that flies straight (2026-12-21).
- Flips and other tricks are in for the fun of them, and need give no advantage (2026-12-21).
- The first level is one desert basin of 480 by 480 meters, built in two passes: the land, roads and landmarks first, then cover, plants and small props (2026-12-21).
- A second map, much smaller, like a BMX track of sorts (2026-12-23).
- The engine's open world (A190) and shared worlds (A191) are being built now, so the game starts with its assets and its suspension, which wait for neither.

## Suggested

- Choices made in the multiplayer for the owner to rule on: six players at most; a friend may join a match that is on; a player changes vehicle where they stand, and only when nearly still, so in tag it is no way out of a chase; alone, the five other vehicles stand parked, and Enter changes yours where it once went to a parked one.
- Vehicles: a quad, a dirt bike, a dune buggy and a desert truck, each good at something: the bike turns, the buggy stays upright, the truck shoves, the quad does a little of all.
- Tag: the one tagged cannot tag back for a few seconds. The least time as "it" wins.
- "It" is seen from far off: a beam of light over the vehicle.
- Other modes to try after it: everyone tagged joins "it" until one is left; and keep-away, where everyone wants to hold the thing.
- The missile: fired by whoever is "it", straight ahead with no homing, and a hit counts as a touch. One at a time, with a wait, so a chase is still won by driving.
- Tricks in tag: none of their points count there. `stunts.mesh` has the ramps and the loop for them.
- Tricks and combos, for the owner to rule on, all in `[tricks]` of `tuning.toml`: a combo's points are times its different tricks, a repeat is worth half each time, it stays open for 1.5 seconds on the ground and through a slide, and it is banked then; whoever is still half out in a trick as they land is thrown; the best is kept until the game is closed; the view swings to a side for a trick, `camera_trick`, and a flip goes quicker past 60 degrees, `flip_turn`.
- Falling off costs time, never the round, when there is tag.
- Crashes, for the owner to rule on, all in `tuning.toml`: only the quad and the bike throw their riders, since the buggy's and the truck's are strapped in; driving into a wall or another vehicle on the ground throws no one, only coming down badly; a rider is down for 1.2 to 3 seconds. Since 2026-12-30, on the owner's word that a bare bump threw them, how crooked a landing is counts for less the softer it is, `land_firm`, and the quad's rider leans against a tip, `catch`: a vehicle that goes over all the same still throws them.

- Choices of the basin's second pass for the owner to rule on: the times for gold; that cans, times and jumps last only until the game is closed, as it has no saves; that they are not shared in a match; the names; and that plants stop a vehicle dead.

- Choices of the BMX track for the owner to rule on: its size and its order of jumps; the grass and the dark banks; that a map is picked with M or in the menu while playing, and that a match goes when more than half of its riders want to; and that there is no race with a start for all, only each player's own laps.

- Choices of the engines' sound for the owner to rule on: how loud one's own is beside the others'; that another's is heard from 120 meters; that a parked vehicle no one has sat on is silent; and four gears for every kind.

## Units

- Ten units are a meter. x is right and y is down seen from above, z is up. A vehicle faces +x.
- `src/garage.rs` holds each vehicle's sizes and wheels. The driving rules read it and the solids are drawn to it.

## Built

- Driving, in `src/ride.rs`: springs, sliding, a bike that leans, tipping the nose in the air, and a vehicle on its back put back on its wheels after a second and a half, or sooner when asked. There is no tag.
- Crashes, in `src/crash.rs`, the owner's ask of 2026-12-23: a landing too hard, too far off the slope, or not on the wheels throws the rider as a ragdoll, who then gets back on. With it the rider leans, on buttons and a stick of its own and with up and down pressed in the air: the nose turns as long as they do, all the way round for a flip, and stays where they let go. It levels itself less than it did, so a slope is landed by leaning with it.
- Tricks, in `src/tricks.rs`, the owner's ask of 2026-12-23: eight for the riders of the quad and the bike, on two buttons with a way each, drawn from `src/garage/poses.rs`; flips by the lean, spins, and barrel rolls for the buggy and the truck. What is done in the air chains into a combo that a clean landing banks and a crash loses. It gives nothing in tag.
- Matches of up to six, in `src/seat.rs`: a rollback match, as Land Ho! has, found through the engine's hub, which a friend may join while it is on. There are six paints. Each player has a vehicle in their own paint, changes it where it stands, and sees the others named with how far off they are. There is no tag in it yet.
- The basin's first pass, in `src/basin.rs`: walls of rock round it, a hill with the radio tower in the middle and four ways up, and a ring road past the stunt park in the north-west, the canyon under its bridge in the north-east, the town in the south-east, the mine in the south and the wreck in the south-west. No place has one way out. The look of its ground is in `src/basin/shade.rs` and `src/basin/scatter.rs`. Its second pass is under it.
- The basin's second pass (2026-12-23), after the owner found it flat plains with little to do: in `src/basin/hills.rs` jumps, humps, a bowl, a snake of a ridge, a great hill, dunes and a banked dirt track, in every stretch that was empty; in `src/basin/cover.rs` cacti, trees and boulders; and the pumpjacks rock. The stunt park's run, the town and the wreck keep level ground.
- Things to do there, in `src/challenges.rs`: six timed runs with medals, eight named jumps and 28 cans, each player's own. None gives anything in tag, and the hills and the ridge are to be chased over.
- The models of the world. The quad goes round the loop from 170 units a second and the buggy from 150 to 210. The truck bottoms out in it, and the bike falls, since `src/ride.rs` balances it from the ground and not from the wall it is on. `berm` has not been driven.
- Engines, in `src/motor.rs` (2026-12-24), the first sound of the game: recordings of a quad, a motocross bike, a Beetle and a V8 hot rod, cut to go round. The owner heard 21 cuts and called bad the other quad driving, two of the bike's, and the truck's idle and roar bent to meet each other, though each alone was good. So the truck's gears hold it in the roar, and it passes between the two in a quarter of a second as it pulls away and as it stops. The buggy is the weakest: one Beetle at idle, bent up.
- The BMX track, in `src/bmx.rs` (2026-12-23): 152 by 101 meters inside a fence, a fifteenth of the basin's ground. One closed lap of 550 meters: down a start hill of four and a half meters, a double and a table, a bank, rollers and a step up, a bank the other way, a triple and two tables, a bank, seven whoops and the big table, and back up. It is laps against the clock, `BMX LAP` in `src/challenges.rs`. `src/travel.rs` is how players pick a map and go there together.
- The menu's own look, in `src/menu.rs` (2026-12-31): the owner picked the number plate from two mockups. Not seen in a real window yet.

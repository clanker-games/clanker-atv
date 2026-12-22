"""Writes the solids of `assets/`: `python scripts/models.py`, from the game's
folder. Change this script, not the files it writes.

The places of wheels, seats and grips are those of `src/garage.rs`, which
`tests/garage.rs` checks. Units are a tenth of a meter.
"""

import math
import os

from solids import Solid, add, flip

ASSETS = os.path.join(os.path.dirname(__file__), "..", "assets")

# The six players' paints, as nudges of the palette's red: hue, lightness.
PAINTS = [("red", (0, 0)), ("blue", (-141, 4)), ("yellow", (42, 6)), ("green", (118, -4)), ("violet", (-92, 4)), ("cyan", (176, 6))]

CLOTH = ("3", (0, -4))
GRIP = "2"


# ---- Wheels -----------------------------------------------------------------

def tire(name, note, radius, width, rim, lugs, deep, spokes=5):
    """A knobbly tire: `lugs` blocks round each shoulder, the two rows set off
    by half a block, and a rim whose spokes are on its +y face, the outer one of
    a right wheel: a left one is drawn turned about. Its axle is y."""
    s = Solid(name, note)
    sides = lugs * 2
    half = width / 2

    def row(off):
        return lambda side: radius if (side + off) % 2 == 0 else radius - deep

    low = radius - deep
    rings = [
        (-half * 0.72, rim), (-half, (rim + low) / 2), (-half * 0.92, row(0)), (-half * 0.12, row(0)),
        (half * 0.12, row(1)), (half * 0.92, row(1)), (half, (rim + low) / 2), (half * 0.72, rim),
    ]
    s.lathe(rings, sides, lambda span, side: "3" if span in (2, 4) and side % 2 else "2", axis="y")
    for face in (-1, 1):
        s.lathe([(face * half * 0.3, rim * 0.98), (face * half * 0.76, rim * 0.98)], 10, "5", axis="y")
        if face < 0:
            continue
        for k in range(spokes):
            a = math.tau * k / spokes
            c, n = math.cos(a), math.sin(a)
            w = rim * 0.2
            y0, y1 = face * half * 0.7, face * half * 0.95
            tip, root = rim * 0.98, rim * 0.1
            ring = [(root * c - w * n, y0, root * n + w * c), (tip * c - w * n, y0, tip * n + w * c),
                    (tip * c + w * n, y0, tip * n - w * c), (root * c + w * n, y0, root * n - w * c)]
            s.prism(ring, (0, y1 - y0, 0), "7")
        s.lathe([(face * half * 0.7, rim * 0.34), (face * half * 1.06, rim * 0.26)], 6, "8", axis="y")
    return s


def bike_wheel(name, note, radius, width):
    """A spoked wheel: a thin rim, crossed spokes and a brake disc."""
    s = Solid(name, note)
    half, lugs = width / 2, 14
    row = lambda side: radius if side % 2 == 0 else radius - 0.28
    inner = radius * 0.78
    n = lugs * 2
    # A ring with a hole: out along one face, back along the other.
    rings = [(-half * 0.7, inner), (-half, radius * 0.9), (-half * 0.6, row), (half * 0.6, row), (half, radius * 0.9), (half * 0.7, inner)]
    ringed = []
    for t, r in rings:
        ringed.append([((r(k) if callable(r) else r) * math.sin(math.tau * k / n), t, (r(k) if callable(r) else r) * math.cos(math.tau * k / n)) for k in range(n)])
    for i in range(len(ringed)):
        near, far = ringed[i], ringed[(i + 1) % len(ringed)]
        for k in range(n):
            j = (k + 1) % n
            key = "7" if i == len(ringed) - 1 else ("3" if i == 2 and k % 2 else "2")
            s.quad(near[k], near[j], far[j], far[k], key)
    s.lathe([(-half * 1.1, 0.42), (half * 1.1, 0.42)], 6, "6", axis="y")
    for k in range(8):
        a = math.tau * k / 8
        side = -1 if k % 2 else 1
        s.tube((0.3 * math.sin(a), side * half * 0.8, 0.3 * math.cos(a)), (inner * 1.02 * math.sin(a + 0.25), 0, inner * 1.02 * math.cos(a + 0.25)), 0.09, "8", 3)
    s.lathe([(half * 0.95, 1.2), (half * 1.15, 1.2)], 10, "7", axis="y")
    return s


# ---- The quad ---------------------------------------------------------------

def quad_frame():
    s = Solid("quad_frame", "The quad's frame, engine, seat and bumpers: what no paint covers.")
    s.hull([(7.6, 1.2, -1.9, -0.6), (5.0, 1.7, -2.6, 0.4), (-4.0, 1.7, -2.6, 0.2), (-6.4, 1.1, -1.8, -0.4)], "2")
    s.box((-2.4, -1.9, -1.2), (2.6, 1.9, 1.5), "6", 0.85)
    for i in range(2):
        s.box((-1.8, -2.15, -0.5 + i * 0.95), (2.0, 2.15, -0.1 + i * 0.95), "7")
    s.hull([(1.3, 0.9, 2.6, 4.1, 0.6), (-0.6, 1.3, 2.4, 3.5, 1.0), (-4.2, 1.6, 2.4, 3.5, 1.3), (-7.6, 1.6, 2.6, 4.1, 1.2), (-8.6, 1.2, 2.8, 3.8, 0.9)], CLOTH)
    # Bull bar, with a skid plate under it, and a grab bar behind.
    for side in (-1, 1):
        s.pipe([(6.8, side * 1.4, -1.8), (9.9, side * 1.5, -1.2), (10.7, side * 1.5, 1.1), (8.6, side * 1.3, 2.0)], 0.28, "7")
        s.pipe([(-5.5, side * 1.2, 1.6), (-9.6, side * 1.4, 1.9), (-10.6, side * 1.4, 3.0)], 0.25, "6")
        s.box((-2.6, min(side * 1.8, side * 4.4), -2.7), (2.8, max(side * 1.8, side * 4.4), -2.3), "3")
    s.tube((10.0, -1.7, -1.1), (10.0, 1.7, -1.1), 0.28, "7")
    s.tube((10.7, -1.7, 1.1), (10.7, 1.7, 1.1), 0.28, "7")
    s.tube((-10.6, -1.6, 3.0), (-10.6, 1.6, 3.0), 0.25, "6")
    s.pipe([(1.8, 2.0, 0.6), (0.2, 2.7, 0.9), (-4.6, 2.5, 1.5)], 0.38, "6")
    s.tube((-4.4, 2.5, 1.5), (-9.8, 2.2, 2.3), 0.75, "7", 7, 0.62)
    s.tube((-9.7, 2.2, 2.28), (-10.1, 2.2, 2.34), 0.4, "1", 6)
    return s


def quad_paint(name, nudge):
    s = Solid(f"quad_{name}", f"The quad's bodywork in {name}: nose, tank and fenders.", nudge)
    s.hull([(9.7, 1.1, 1.2, 2.0, 0.8), (7.6, 1.9, 1.0, 3.3, 1.2), (4.6, 1.7, 1.5, 4.3, 1.0), (1.2, 1.4, 2.0, 4.5, 0.8), (0.2, 1.0, 2.2, 3.7, 0.7)], lambda span, side: "s" if side == 2 else "r")
    for side in (-1, 1):
        s.fender([(10.2, 1.5, side * 5.0), (8.4, 3.0, side * 6.0), (5.6, 3.4, side * 6.2), (3.2, 2.6, side * 5.6), (1.8, 0.4, side * 4.6), (1.4, -1.9, side * 4.2)], side * 1.5, side * 6, 0.45, lambda span, face: "s" if span == 1 else "r")
        s.fender([(-1.6, 0.8, side * 4.6), (-3.2, 2.8, side * 5.8), (-6.4, 3.5, side * 6.4), (-9.2, 3.1, side * 6.0), (-10.4, 2.2, side * 4.8)], side * 1.3, side * 6, 0.45, lambda span, face: "s" if span == 1 else "r")
        s.prism([(10.15, side * 2.6, 1.35), (10.15, side * 4.3, 1.35), (9.5, side * 4.4, 2.15), (9.5, side * 2.5, 2.15)], (0.25, 0, 0.3), "W")
        s.prism([(-10.25, side * 2.2, 2.45), (-10.25, side * 3.8, 2.45), (-9.75, side * 3.8, 3.05), (-9.75, side * 2.2, 3.05)], (-0.35, 0, 0.15), "R")
    # A white blaze on the nose, for a number later.
    s.prism([(7.5, -0.8, 3.35), (4.8, -0.7, 4.3), (4.8, 0.7, 4.3), (7.5, 0.8, 3.35)], (0.1, 0, 0.16), "B")
    return s


def bars(name, note, half, rise):
    """Handlebars, turning about z at the head of the stem."""
    s = Solid(name, note)
    s.tube((0.9, 0, -2.2), (0, 0, 0.2), 0.32, "6")
    s.pipe([(0, 0, 0.2), (0, -half * 0.4, rise * 0.7), (-0.7, -half, rise)], 0.2, "7")
    s.pipe([(0, 0, 0.2), (0, half * 0.4, rise * 0.7), (-0.7, half, rise)], 0.2, "7")
    s.tube((0, -half * 0.42, rise * 0.72), (0, half * 0.42, rise * 0.72), 0.34, "3")
    for side in (-1, 1):
        a, b = (-0.42, side * half * 0.72, rise * 0.85), (-0.82, side * half * 1.12, rise * 1.03)
        s.tube(a, b, 0.32, "2")
        s.prism([(0.2, side * half * 0.62, rise * 0.8 - 0.4), (0.5, side * half * 0.95, rise - 0.6), (0.5, side * half * 0.95, rise + 0.5), (0.2, side * half * 0.62, rise * 0.8 + 0.5)], (0.2, 0, 0), "3")
    return s


# ---- The bike ---------------------------------------------------------------

def bike_frame():
    s = Solid("bike_frame", "The dirt bike's frame, engine, seat and pipe.")
    s.tube((4.6, 0, 3.6), (4.2, 0, 1.8), 0.5, "6", 6)
    s.pipe([(4.4, 0, 3.2), (0.4, 0, 2.8), (-2.2, 0, 0.6), (-2.0, 0, -2.2)], 0.38, "6")
    s.pipe([(4.3, 0, 2.0), (2.9, 0, -2.4), (-2.0, 0, -2.5)], 0.38, "6")
    s.box((-1.6, -1.0, -2.2), (2.2, 1.0, -0.2), "5", 0.92)
    s.lathe([(-1.15, 1.1), (1.15, 1.1)], 8, "7", axis="y", at=(-0.4, 0, -1.2))
    s.hull([(2.3, 0.75, -0.3, 0.9), (0.4, 0.75, -0.3, 1.5)], "7")
    for i in range(3):
        s.box((0.2, -1.0, 0.0 + i * 0.5), (2.5, 1.0, 0.2 + i * 0.5), "6")
    s.hull([(2.6, 0.5, 3.0, 4.1, 0.35), (0.4, 0.7, 2.9, 3.9, 0.5), (-4.0, 0.75, 3.0, 3.9, 0.55), (-7.4, 0.6, 3.4, 4.2, 0.4)], CLOTH)
    s.pipe([(2.4, 0.5, 0.4), (3.4, 0.9, -0.8), (2.4, 1.2, -1.7), (-1.6, 1.2, 0.5)], 0.32, "6")
    s.tube((-1.6, 1.2, 0.5), (-6.6, 1.3, 2.4), 0.62, "7", 7, 0.5)
    s.tube((-6.5, 1.3, 2.36), (-7.0, 1.3, 2.55), 0.3, "1", 5)
    s.pipe([(-1.2, -0.5, 2.6), (-6.2, -0.5, 2.9)], 0.22, "6")
    s.tube((-1.3, -2.0, -2.2), (-1.3, 2.0, -2.2), 0.25, "7")
    return s


def bike_paint(name, nudge):
    s = Solid(f"bike_{name}", f"The dirt bike's bodywork in {name}: shrouds, side panels and tail.", nudge)
    s.hull([(4.0, 0.6, 2.4, 3.8, 0.4), (2.2, 0.95, 1.9, 4.2, 0.55), (0.0, 0.8, 2.2, 3.7, 0.5)], "r")
    for side in (-1, 1):
        s.prism([(4.6, side * 1.0, 3.4), (1.2, side * 0.9, 3.3), (0.6, side * 0.9, 1.6), (3.4, side * 1.1, -0.1), (4.5, side * 1.25, 1.2)], (0, side * 0.35, 0), "r")
        s.prism([(4.1, side * 1.4, 2.7), (2.2, side * 1.3, 2.7), (3.3, side * 1.45, 0.9)], (0, side * 0.15, 0), "B")
        s.prism([(-1.6, side * 0.75, 2.9), (-6.0, side * 0.65, 3.3), (-5.0, side * 0.75, 1.8), (-2.0, side * 0.85, 0.7)], (0, side * 0.3, 0), "r")
    s.loft([[(x, -w, z), (x, w, z), (x, w * 0.7, z + 0.3), (x, -w * 0.7, z + 0.3)] for x, w, z in ((-4.4, 0.9, 3.4), (-7.6, 0.9, 3.9), (-10.4, 0.6, 4.6))], "s")
    return s


FORK = (3.0, 0, -6.4)  # from the head of the fork to the front hub


def bike_fork():
    s = Solid("bike_fork", "The bike's upper fork and clamps, turning about the head.")
    s.box((-0.9, -1.0, 0.1), (0.7, 1.0, 0.45), "6")
    s.box((-0.4, -1.0, -1.6), (1.2, 1.0, -1.3), "6")
    for side in (-1, 1):
        s.tube((0, side * 0.85, 0.5), (1.9, side * 0.85, -4.0), 0.32, "3", 6)
    return s


def bike_legs():
    s = Solid("bike_legs", "The bike's lower fork, whose origin is the front hub.")
    for side in (-1, 1):
        s.tube((0, side * 0.85, 0), (-1.8, side * 0.85, 3.84), 0.24, "8", 6)
        s.tube((0.1, side * 0.85, -0.3), (-0.55, side * 0.85, 1.2), 0.42, "7", 6)
    s.tube((0, -1.05, 0), (0, 1.05, 0), 0.22, "6")
    return s


def bike_nose(name, nudge):
    s = Solid(f"bike_nose_{name}", f"The bike's front fender and number board in {name}, which turn with the fork.", nudge)
    s.loft([[(x, -w, z), (x, w, z), (x, w * 0.5, z + 0.35), (x, -w * 0.5, z + 0.35)] for x, w, z in ((-1.4, 0.7, -1.6), (1.6, 0.9, -1.3), (4.6, 0.85, -1.5), (6.6, 0.5, -2.2))], lambda span, side: "s" if side == 2 else "r")
    s.prism([(1.15, -0.9, 1.7), (1.15, 0.9, 1.7), (1.8, 0.75, -0.7), (1.8, -0.75, -0.7)], (0.3, 0, 0.08), "r")
    s.prism([(1.47, -0.6, 1.5), (1.47, 0.6, 1.5), (1.72, 0.55, 0.6), (1.72, -0.55, 0.6)], (0.12, 0, 0.03), "W")
    return s


def bike_swing():
    s = Solid("bike_swing", "The bike's swingarm, from its pivot back to the rear hub.")
    for side in (-1, 1):
        s.loft([[(x, side * y - 0.2, z), (x, side * y + 0.2, z), (x, side * y + 0.2, z + h), (x, side * y - 0.2, z + h)] for x, y, z, h in ((0.5, 0.75, -0.45, 0.9), (-2.4, 0.95, -0.3, 0.8), (-5.6, 0.95, -0.25, 0.5))], "7")
    s.box((-1.5, -0.9, -0.35), (-0.5, 0.9, 0.4), "6")
    s.tube((-5.2, -1.1, 0), (-5.2, 1.1, 0), 0.22, "6")
    return s


# ---- The buggy --------------------------------------------------------------

def buggy_cage():
    s = Solid("buggy_cage", "The dune buggy's cage of pipe.")
    cage = "6"
    for side in (-1, 1):
        s.pipe([(14.2, side * 2.0, -1.4), (7.0, side * 4.2, 1.5), (0.8, side * 3.4, 8.2), (-4.8, side * 3.4, 8.2), (-13.6, side * 3.0, 1.4)], 0.36, cage, 4)
        s.pipe([(8.0, side * 4.2, -2.4), (-0.5, side * 5.0, -2.0), (-6.4, side * 4.6, 1.2), (-4.8, side * 3.4, 8.2)], 0.34, cage, 4)
        s.tube((7.0, side * 4.2, 1.5), (-6.4, side * 4.6, 1.2), 0.32, cage, 4)
        s.tube((-13.6, side * 3.0, 1.4), (-13.4, side * 2.6, -1.8), 0.32, cage, 4)
        s.tube((-6.4, side * 4.6, 1.2), (-13.6, side * 3.0, 1.4), 0.3, cage, 4)
    # The front shocks hang from a hoop over the nose.
    for side in (-1, 1):
        s.pipe([(8.6, side * 3.7, 0.9), (12.0, side * 3.3, 3.7)], 0.32, cage, 4)
    for x, y, z in ((12.0, 3.4, 3.7), (0.8, 3.4, 8.2), (-4.8, 3.4, 8.2), (-13.6, 3.0, 1.4), (7.0, 4.2, 1.5)):
        s.tube((x, -y, z), (x, y, z), 0.32, cage, 4)
    s.tube((-4.8, -3.4, 8.2), (-6.4, 4.6, 1.2), 0.28, cage, 4)
    return s


def buggy_frame():
    s = Solid("buggy_frame", "The dune buggy's floor, seat, engine and roof lamps.")
    s.hull([(13.0, 2.2, -2.4, -1.7), (8.0, 4.2, -3.0, -2.3), (-6.0, 4.6, -3.0, -2.3), (-13.0, 2.8, -2.2, -1.5)], "2")
    # The seat, its back and the wheel's column.
    s.hull([(3.0, 2.0, -2.0, -0.6, 1.8), (-1.6, 2.0, -2.0, -1.0, 1.8)], CLOTH)
    s.loft([[(-1.2, -1.9, -1.4), (-1.2, 1.9, -1.4), (-2.4, 1.9, -1.4), (-2.4, -1.9, -1.4)], [(-2.6, -1.6, 4.0), (-2.6, 1.6, 4.0), (-3.5, 1.6, 4.0), (-3.5, -1.6, 4.0)]], CLOTH)
    s.box((-3.7, -0.8, 4.0), (-2.7, 0.8, 5.4), CLOTH, 0.8)
    s.tube((7.2, 0, 0.0), (4.6, 0, 2.6), 0.25, "3")
    # The engine, out in the open behind, with two pipes up.
    s.box((-12.4, -1.8, -1.6), (-7.2, 1.8, 1.0), "5", 0.9)
    for side in (-1, 1):
        s.loft([[(-11.8, side * y, z), (-7.8, side * y, z), (-7.8, side * (y + 1.1), z + 0.5), (-11.8, side * (y + 1.1), z + 0.5)] for y, z in ((0.8, 0.6), (1.7, 2.3))], "7")
        s.pipe([(-11.4, side * 2.4, 0.6), (-13.4, side * 2.2, 1.0), (-15.0, side * 1.8, 3.8)], 0.42, "8", 6)
    s.lathe([(1.0, 0.9), (3.4, 0.9), (3.7, 0.5)], 8, "3", at=(-9.6, 0, 0))
    # Lamps on the roof.
    for y in (-2.1, -0.7, 0.7, 2.1):
        s.lathe([(0.9, 0.5), (1.5, 0.62)], 6, "2", axis="x", at=(0.2, y, 8.9))
        s.lathe([(1.48, 0.5), (1.62, 0.5)], 6, "W", axis="x", at=(0.2, y, 8.9))
    return s


def buggy_paint(name, nudge):
    s = Solid(f"buggy_{name}", f"The dune buggy's panels in {name}: nose, sides, roof and tail.", nudge)
    s.hull([(15.4, 1.3, -1.8, -0.9, 0.9), (12.5, 2.4, -2.2, 0.5, 1.7), (7.4, 3.9, -2.2, 1.9, 2.9), (6.4, 3.9, -1.2, 1.7, 2.9)], lambda span, side: "s" if side == 2 else "r")
    for side in (-1, 1):
        s.prism([(6.2, side * 4.45, 1.1), (6.8, side * 4.3, -2.2), (-0.4, side * 5.1, -2.0), (-5.4, side * 4.8, 0.8)], (0, side * 0.3, 0), "r")
        s.prism([(3.6, side * 4.95, 0.3), (3.9, side * 4.92, -1.2), (0.4, side * 5.32, -1.2), (-1.0, side * 5.35, 0.3)], (0, side * 0.12, 0), "B")
        s.fender([(-6.6, 3.1), (-8.6, 4.5), (-12.6, 4.4), (-14.8, 3.0)], side * 5.4, side * 9.8, 0.4, "r")
        s.tube((-10.6, side * 5.6, 4.1), (-10.6, side * 3.4, 1.4), 0.26, "6")
    s.prism([(0.9, -3.5, 8.65), (0.9, 3.5, 8.65), (-5.0, 3.5, 8.65), (-5.0, -3.5, 8.65)], (0, 0, 0.35), "s")
    s.prism([(-0.4, -0.9, 9.02), (-0.4, 0.9, 9.02), (-4.6, 0.9, 9.02), (-4.6, -0.9, 9.02)], (0, 0, 0.1), "B")
    return s


def wheel_in_hand():
    s = Solid("steering_wheel", "A steering wheel of eight sides, turning about x at its middle.")
    n, r = 8, 1.5
    spots = [(0, r * math.cos(math.tau * k / n), r * math.sin(math.tau * k / n)) for k in range(n)]
    for k in range(n):
        s.tube(spots[k], spots[(k + 1) % n], 0.2, "2", 4)
    for k in (0, 3, 5):
        s.tube((0, 0, 0), spots[k], 0.18, "6", 3)
    s.lathe([(-0.25, 0.4), (0.25, 0.4)], 6, "3", axis="x")
    return s


# ---- The truck --------------------------------------------------------------

def truck_frame():
    s = Solid("truck_frame", "The desert truck's frame, glass and the spare in its bed.")
    s.hull([(22.0, 4.0, -3.6, -1.6), (12.0, 5.6, -4.4, -1.8), (-14.0, 5.6, -4.4, -1.8), (-22.0, 4.6, -3.2, -1.4)], "2")
    # Glass: the cabin, darker than any paint, whose posts and roof are painted.
    s.loft([[(9.6, -6.7, 4.6), (9.6, 6.7, 4.6), (-5.2, 6.7, 4.6), (-5.2, -6.7, 4.6)], [(4.4, -5.5, 9.6), (4.4, 5.5, 9.6), (-4.4, 5.5, 9.6), (-4.4, -5.5, 9.6)]], ("1", (210 - 180, 6)))
    for side in (-1, 1):
        s.tube((5.0, side * 8.1, -3.2), (-5.0, side * 8.1, -3.2), 0.5, "6", 6)
    # The spare, lying in the bed.
    s.lathe([(1.4, 2.4), (1.6, 4.4), (4.2, 4.4), (4.4, 2.4)], 12, "2", at=(-14.6, 0, 0))
    s.lathe([(1.5, 2.3), (4.6, 2.0)], 8, "7", at=(-14.6, 0, 0))
    return s


def truck_rig():
    s = Solid("truck_rig", "The desert truck's bumpers of pipe, skid plate, roll bar and lamps.")
    for side in (-1, 1):
        s.pipe([(20.0, side * 4.0, -2.4), (24.6, side * 4.2, -1.8), (25.4, side * 4.2, 2.4), (22.6, side * 4.0, 3.4)], 0.5, "7", 5)
        s.pipe([(-20.0, side * 5.4, -1.8), (-24.4, side * 5.4, -1.0)], 0.5, "6", 5)
        s.pipe([(-5.0, side * 5.2, 9.8), (-7.6, side * 6.2, 10.4), (-16.5, side * 6.6, 4.4)], 0.45, "6", 5)
    s.tube((24.7, -7.0, -1.6), (24.7, 7.0, -1.6), 0.55, "7", 5)
    s.tube((25.4, -4.6, 2.4), (25.4, 4.6, 2.4), 0.45, "7", 5)
    s.tube((-24.5, -7.4, -1.0), (-24.5, 7.4, -1.0), 0.6, "7", 5)
    s.tube((-7.6, -6.2, 10.4), (-7.6, 6.2, 10.4), 0.45, "6", 5)
    s.prism([(24.0, -3.6, -1.9), (24.0, 3.6, -1.9), (19.0, 4.2, -4.4), (19.0, -4.2, -4.4)], (-0.4, 0, -0.4), "6")
    for y in (-4.2, -1.4, 1.4, 4.2):
        s.lathe([(-0.6, 0.85), (0.4, 1.05)], 5, "2", axis="x", at=(-7.2, y, 11.6))
        s.lathe([(0.38, 0.86), (0.55, 0.86)], 5, "W", axis="x", at=(-7.2, y, 11.6))
    return s


def truck_paint(name, nudge):
    s = Solid(f"truck_{name}", f"The desert truck's bodywork in {name}.", nudge)
    top = lambda span, side: "s" if side == 2 else "r"
    s.hull([(23.0, 6.0, -0.6, 2.6, 5.2), (21.0, 6.6, -1.4, 4.0, 6.0), (10.0, 7.0, -1.2, 5.0, 6.4), (9.4, 7.0, -1.2, 5.0, 6.4)], top)
    s.hull([(10.0, 7.6, -2.6, 4.7, 7.0), (-6.0, 7.6, -2.6, 4.7, 7.0)], top)
    # The bed: a floor and three walls, so its load shows.
    s.box((-22.5, -7.0, -1.4), (-6.0, 7.0, 1.0), "q")
    for side in (-1, 1):
        s.prism([(-6.0, side * 7.6, 4.7), (-6.0, side * 7.6, -1.6), (-22.5, side * 7.4, -0.2), (-23.0, side * 7.4, 4.9)], (0, side * -0.8, 0), "r")
        s.fender([(21.6, 0.4, side * 9.6), (19.6, 3.2, side * 11.2), (15.0, 4.2, side * 11.6), (10.6, 3.2, side * 11.2), (8.4, -0.8, side * 9.2)], side * 6.2, side * 11, 0.7, lambda span, face: "s" if span == 1 else "r")
        s.fender([(-7.6, -0.6, side * 9.2), (-9.6, 3.2, side * 11.2), (-14.0, 4.2, side * 11.6), (-18.6, 3.4, side * 11.2), (-21.4, 1.0, side * 9.6)], side * 6.8, side * 11, 0.7, lambda span, face: "s" if span == 1 else "r")
        s.prism([(9.0, side * 7.62, 2.6), (9.0, side * 7.62, 0.8), (-6.0, side * 7.62, 0.8), (-6.0, side * 7.62, 2.6)], (0, side * 0.12, 0), "B")
        # Posts of the cabin.
        s.tube((9.8, side * 6.7, 4.6), (4.6, side * 5.5, 9.7), 0.5, "r", 4)
        s.tube((-5.3, side * 6.8, 4.6), (-4.5, side * 5.6, 9.7), 0.8, "r", 4)
        s.prism([(22.9, side * 3.2, 0.5), (22.9, side * 5.4, 0.5), (22.75, side * 5.0, 2.0), (22.75, side * 3.2, 2.0)], (0.4, 0, 0), "W")
        s.prism([(-22.75, side * 5.6, 1.8), (-22.75, side * 7.2, 1.8), (-22.95, side * 7.2, 4.2), (-22.95, side * 5.6, 4.2)], (-0.35, 0, 0), "R")
    s.prism([(-22.4, -6.8, 0.0), (-22.4, 6.8, 0.0), (-22.9, 6.8, 4.7), (-22.9, -6.8, 4.7)], (0.7, 0, 0), "r")
    s.hull([(5.2, 5.7, 9.4, 9.8, 5.0), (3.8, 5.8, 9.4, 10.2, 5.2), (-4.0, 5.8, 9.4, 10.2, 5.2), (-4.9, 5.7, 9.4, 9.8, 5.0)], top)
    s.hull([(18.0, 2.4, 4.0, 4.4, 2.0), (12.6, 2.6, 4.4, 5.7, 2.0), (10.6, 2.6, 4.4, 5.5, 2.0)], "q")
    return s


# ---- Suspension -------------------------------------------------------------

def arm(name, note, length, spread, r):
    """A wishbone from its pivots, at y 0, out to the hub at y `length`."""
    s = Solid(name, note)
    s.tube((spread, 0, 0), (0, length, 0), r, "6", 5)
    s.tube((-spread, 0, 0), (0, length, 0), r, "6", 5)
    s.tube((spread + r, 0, 0), (-spread - r, 0, 0), r * 1.1, "5", 5)
    s.tube((0, length - r, 0), (0, length + r * 2, 0), r * 1.7, "7", 6)
    return s


def shock_spring():
    s = Solid("shock_spring", "A shock's upper half and its spring, from its top mount down along +x, 4 long.")
    s.lathe([(0, 0.35), (0.5, 0.35)], 6, "7", axis="x")
    s.lathe([(0.3, 0.34), (3.0, 0.34)], 6, "5", axis="x")
    for k in range(5):
        x = 0.5 + k * 0.62
        s.lathe([(x, 0.62), (x + 0.26, 0.62)], 7, ("r", (42, 6)), axis="x")
    return s


def shock_rod():
    s = Solid("shock_rod", "A shock's rod, from its lower mount up along +x, 4 long.")
    s.lathe([(-0.2, 0.32), (0.5, 0.32)], 6, "6", axis="x")
    s.lathe([(0.3, 0.17), (4.0, 0.17)], 5, "8", axis="x")
    return s


# ---- The rider --------------------------------------------------------------

LIMBS = {"thigh": 4.3, "shin": 4.4, "upper": 3.0, "fore": 2.9}


def rider_torso(name, nudge):
    s = Solid(f"rider_{name}", f"A rider's hips, chest and shoulders in {name}, standing up from the hips.", nudge)
    s.loft([[(-0.9, -1.5, -0.7), (0.9, -1.4, -0.7), (0.9, 1.4, -0.7), (-0.9, 1.5, -0.7)],
            [(-0.9, -1.5, 1.0), (1.0, -1.4, 1.0), (1.0, 1.4, 1.0), (-0.9, 1.5, 1.0)]], "3")
    s.loft([[(-0.9, -1.4, 1.0), (0.9, -1.3, 1.0), (0.9, 1.3, 1.0), (-0.9, 1.4, 1.0)],
            [(-1.2, -2.0, 3.6), (1.2, -1.8, 3.4), (1.2, 1.8, 3.4), (-1.2, 2.0, 3.6)],
            [(-0.9, -1.7, 4.8), (0.7, -1.5, 4.7), (0.7, 1.5, 4.7), (-0.9, 1.7, 4.8)],
            [(-0.5, -0.7, 5.3), (0.5, -0.6, 5.3), (0.5, 0.6, 5.3), (-0.5, 0.7, 5.3)]], lambda span, side: "s" if span == 1 else "r")
    s.prism([(1.05, -1.0, 2.1), (1.05, 1.0, 2.1), (1.2, 1.2, 3.3), (1.2, -1.2, 3.3)], (0.25, 0, 0), "B")
    s.prism([(-1.15, -1.1, 2.0), (-1.15, 1.1, 2.0), (-1.25, 1.2, 3.8), (-1.25, -1.2, 3.8)], (-0.3, 0, 0), "B")
    return s


def rider_head(name, nudge):
    s = Solid(f"helmet_{name}", f"A rider's helmet in {name}, with goggles, a chin and a peak, from the neck up.", nudge)
    s.lathe([(-0.3, 0.6), (0.3, 1.15), (1.3, 1.45), (2.2, 1.25), (2.75, 0.7), (2.9, 0.2)], 8, lambda span, side: "s" if side % 4 == 0 and span > 1 else "r", phase=math.pi / 8)
    s.hull([(2.1, 0.45, 0.1, 0.8, 0.4), (1.0, 1.05, -0.2, 1.0)], "r")
    s.prism([(1.25, -1.0, 1.05), (1.25, 1.0, 1.05), (1.2, 0.95, 1.9), (1.2, -0.95, 1.9)], (0.28, 0, 0), "1")
    s.loft([[(1.0, -0.9, 2.1), (1.0, 0.9, 2.1), (0.8, 0.8, 2.45), (0.8, -0.8, 2.45)], [(2.6, -0.65, 2.45), (2.6, 0.65, 2.45), (2.6, 0.6, 2.62), (2.6, -0.6, 2.62)]], "B")
    return s


def limb(name, note, length, r0, r1, key, end=None):
    """A limb from its joint out along +x."""
    s = Solid(name, note)
    s.lathe([(-r0 * 0.6, r0 * 0.7), (0.2, r0), (length * 0.75, r1), (length + r1 * 0.5, r1 * 0.8)], 6, key, axis="x")
    if end:
        end(s, length)
    return s


def boot(s, length):
    s.lathe([(length * 0.35, 0.78), (length * 0.9, 0.72)], 6, "2", axis="x")
    # The foot points up from the shin's end, toward its +z.
    s.box((length - 0.6, -0.6, -0.8), (length + 0.35, 0.6, 1.9), "2", 0.85)


def glove(s, length):
    s.box((length - 0.5, -0.5, -0.5), (length + 0.6, 0.5, 0.5), "2", 0.9)


# ---- What stands on the land ------------------------------------------------

def rock(name, note, rings, sides, seed, key):
    """A lump: rings of (height, radius) pushed in and out by a fixed rule."""
    s = Solid(name, note)

    def rough(t):
        return lambda side: t * (1 + 0.13 * math.sin(side * 1.7 + seed + t * 0.3) + 0.09 * math.cos(side * 2.9 + seed * 1.7))

    s.lathe([(z, rough(r)) for z, r in rings], sides, key)
    return s


def cactus():
    s = Solid("saguaro", "A tall cactus with two arms, about four meters.")
    body = lambda r: (lambda side: r if side % 2 == 0 else r * 0.8)
    pick = lambda span, side: "h" if side % 2 else "g"
    s.lathe([(-1, body(2.3)), (14, body(2.6)), (32, body(2.4)), (37, body(1.7)), (38.6, body(0.6))], 10, pick)

    def branch(side, z, out, top):
        s.tube((0, side * 1.6, z), (0, side * out, z + 1.6), 1.7, "g", 6)
        s.lathe([(z - 0.4, 1.0), (z + 1.2, 1.9), (top - 2.4, 1.8), (top - 0.6, 1.1), (top, 0.4)], 8, pick, at=(0, side * out, 0))

    branch(1, 15, 6.6, 30)
    branch(-1, 20, 6.0, 29)
    for k in range(3):
        a = math.tau * k / 3
        s.lathe([(38.0, 0.5), (39.4, 0.9)], 5, "B", at=(0.8 * math.cos(a), 0.8 * math.sin(a), 0))
    return s


def barrel_cactus():
    s = Solid("barrel_cactus", "A round cactus with a flower.")
    body = lambda r: (lambda side: r if side % 2 == 0 else r * 0.8)
    s.lathe([(-0.5, body(2.2)), (2.0, body(3.3)), (4.6, body(2.8)), (6.0, body(1.2))], 14, lambda span, side: "h" if side % 2 else "g")
    s.lathe([(5.6, 0.7), (7.0, 1.3)], 6, ("s", (-50, 0)))
    return s


def shrub():
    s = Solid("shrub", "A dry bush of three lumps.")
    for x, y, r, h, key in ((0, 0, 4.2, 6.2, "h"), (3.6, 2.2, 2.8, 4.2, "i"), (-3.2, 2.4, 3.0, 4.6, "g")):
        s.lathe([(-0.4, r * 0.55), (h * 0.35, lambda side, r=r: r * (1.05 if side % 2 else 0.85)), (h * 0.8, r * 0.6), (h, r * 0.1)], 7, (key, (-22, 4)), at=(x, y, 0))
    return s


def joshua():
    s = Solid("joshua", "A desert tree with spiked heads.")
    heads = [((0, 0, 0), (0.6, 0, 15), 1.7, 1.4), ((0.6, 0, 15), (6.5, 3, 23), 1.3, 1.0), ((0.6, 0, 15), (-5.5, 4, 25), 1.3, 1.0), ((0.4, 0, 11), (-3, -7, 19), 1.2, 0.9), ((0.6, 0, 15), (2.5, -3.5, 28), 1.2, 0.9)]
    for p, q, r0, r1 in heads:
        s.tube(p, q, r0, "v", 6, r1)
    for _, (x, y, z), _, _ in heads[1:]:
        s.lathe([(-1.6, lambda k: 3.7 if k % 2 else 1.4), (0.8, lambda k: 3.0 if k % 2 == 0 else 1.6), (4.4, 0.3)], 10, lambda span, side: "i" if side % 2 else "h", at=(x, y, z))
    return s


def dead_tree():
    s = Solid("dead_tree", "A bare tree, bleached by the sun.")
    for p, q, r0, r1 in (((0, 0, -1), (1, 0.5, 14), 1.8, 1.1), ((1, 0.5, 14), (-2, 2, 25), 1.0, 0.3), ((1, 0.5, 13), (8, -1, 21), 0.9, 0.3), ((5, -0.3, 17.6), (7, 3.5, 24), 0.5, 0.2), ((0.6, 0.2, 9), (-5, -4, 16), 0.8, 0.25)):
        s.tube(p, q, r0, "x", 5, r1)
    return s


def mesa():
    s = Solid("mesa", "A flat-topped butte in bands, fifty meters across: a landmark.")
    rough = lambda r, f: (lambda side: r * (1 + 0.1 * math.sin(side * 1.9 + f) + 0.07 * math.cos(side * 3.7 + f)))
    keys = ["c", "L", "M", "N", "M", "L", "N"]
    s.lathe([(-10, rough(330, 0)), (90, rough(215, 0)), (120, rough(200, 1)), (190, rough(188, 1)), (215, rough(196, 1)), (290, rough(180, 1)), (320, rough(186, 1)), (345, rough(150, 1))], 14, lambda span, side: keys[span])
    return s


def tyres():
    s = Solid("tyre_stack", "A stack of old tyres, a corner's marker.")
    for i in range(4):
        x, y = 0.35 * math.sin(i * 2.4), 0.35 * math.cos(i * 1.7)
        z = i * 2.1
        s.lathe([(z, 2.4), (z + 0.35, 3.3), (z + 1.7, 3.3), (z + 2.05, 2.4)], 10, "B" if i == 3 else ("3" if i % 2 else "2"), at=(x, y, 0))
    s.lathe([(8.42, 1.7), (8.5, 1.7)], 8, "1", at=(0.35 * math.sin(7.2), 0.35 * math.cos(5.1), 0))
    return s


def drum():
    s = Solid("drum", "An oil drum.")
    s.lathe([(0, 2.9), (2.8, 2.9), (3.0, 3.1), (3.3, 3.1), (3.5, 2.9), (5.9, 2.9), (6.1, 3.1), (6.4, 3.1), (6.6, 2.9), (9.0, 2.9)], 10, lambda span, side: ("r", (-150, -4)) if span not in (4,) else "B")
    return s


def cone():
    s = Solid("cone", "A traffic cone.")
    s.box((-2.0, -2.0, 0), (2.0, 2.0, 0.5), ("r", (14, 4)))
    s.lathe([(0.5, 1.5), (2.4, 1.05), (4.2, 0.65), (6.2, 0.25)], 8, lambda span, side: "B" if span == 1 else ("r", (14, 4)))
    return s


def hay():
    s = Solid("hay", "A round bale of hay on its side.")
    s.lathe([(-5.5, 5.6), (-5.2, 6.2), (5.2, 6.2), (5.5, 5.6)], 12, lambda span, side: ("d", (6, -6)) if span == 1 and side % 2 else ("d", (6, 0)), axis="y", at=(0, 0, 6.0))
    for y in (-2.4, 2.4):
        s.lathe([(y - 0.2, 6.28), (y + 0.2, 6.28)], 12, "b", axis="y", at=(0, 0, 6.0))
    return s


def kicker():
    s = Solid("kicker", "A jump of planks, 10 meters long and 2.4 high: drive up it toward +x.")
    n, length, high, wide = 6, 100.0, 24.0, 28.0
    line = [(-length / 2 + length * i / n, high * (i / n) ** 1.6) for i in range(n + 1)]
    for i, ((x0, z0), (x1, z1)) in enumerate(zip(line, line[1:])):
        s.loft([[(x0, -wide, z0), (x0, wide, z0), (x0, wide, z0 + 1.2), (x0, -wide, z0 + 1.2)], [(x1 - 0.5, -wide, z1), (x1 - 0.5, wide, z1), (x1 - 0.5, wide, z1 + 1.2), (x1 - 0.5, -wide, z1 + 1.2)]], "w" if i % 2 else "x")
        if i:
            for side in (-1, 1):
                s.box((x1 - 2.5, side * (wide - 3) - 1, 0), (x1 - 0.5, side * (wide - 3) + 1, z1 + 0.3), "v")
    for side in (-1, 1):
        s.tube((line[2][0], side * (wide - 3), 0.8), (line[6][0] - 2, side * (wide - 3), high - 2), 0.8, "u", 4)
        s.prism([(line[6][0] - 0.3, side * 27 - 1, 0), (line[6][0] - 0.3, side * 27 + 1, 0), (line[6][0] - 0.3, side * 27 + 1, 34), (line[6][0] - 0.3, side * 27 - 1, 34)], (1, 0, 0), "v")
        s.prism([(line[6][0], side * 27, 33), (line[6][0], side * 27, 27), (line[6][0] - 9, side * 27, 30)], (0, side * 0.5, 0), "r")
    return s


def fence():
    s = Solid("fence", "Four meters of rail fence along x.")
    for x in (-20, 0, 20):
        s.box((x - 1, -1, -2), (x + 1, 1, 12), "v", 0.9)
    for z, lean in ((4, 0.6), (9, -0.5)):
        s.loft([[(-21, -1.6, z), (-21, -0.9, z), (-21, -0.9, z + 1.8), (-21, -1.6, z + 1.8)], [(21, -1.6, z + lean), (21, -0.9, z + lean), (21, -0.9, z + lean + 1.8), (21, -1.6, z + lean + 1.8)]], "w")
    return s


def shack():
    s = Solid("shack", "A garage of boards with a tin roof and its door open to +x.")
    s.box((-40, -30, -2), (-37, 30, 30), "w")
    for side in (-1, 1):
        a, b = sorted((side * 30, side * 27))
        s.box((-37, a, -2), (40, b, 30), "w")
        for x in range(-30, 40, 14):
            c, d = sorted((side * 30, side * 30.6))
            s.box((x - 1, c, 0), (x + 1, d, 29), "v")
    s.prism([(-40.5, -30, 30), (-40.5, 30, 30), (-40.5, 0, 46)], (2.5, 0, 0), "w")
    s.prism([(38, -30, 30), (38, 30, 30), (38, 0, 46)], (2.5, 0, 0), "w")
    for side in (-1, 1):
        for i in range(6):
            x0, x1 = -46 + i * 15.6, -46 + (i + 1) * 15.6
            s.prism([(x0, side * 36, 27.4), (x1, side * 36, 27.4), (x1, 0, 47.4), (x0, 0, 47.4)], (0, 0, 1.2), "7" if i % 2 else ("6", (0, 4)))
    s.box((40.2, -14, 32), (41.2, 14, 40), "B")
    s.box((41.2, -12, 33.4), (41.6, 12, 38.6), "r")
    s.box((-37, -27, -2), (40, 27, 0.4), "a")
    return s


def water_tower():
    s = Solid("water_tower", "A water tower of 14 meters, a landmark.")
    for x in (-1, 1):
        for y in (-1, 1):
            s.tube((x * 22, y * 22, -2), (x * 14, y * 14, 84), 1.8, "v", 5)
        s.tube((x * 20, -20, 24), (x * 16, 16, 62), 0.8, "u", 4)
        s.tube((-20, x * 20, 24), (16, x * 16, 62), 0.8, "u", 4)
    s.box((-22, -22, 82), (22, 22, 85), "w")
    s.lathe([(85, 20), (120, 19)], 12, lambda span, side: "w" if side % 2 else "x")
    for z in (90, 102, 114):
        s.lathe([(z, 20.4), (z + 1.6, 20.3)], 12, "5")
    s.lathe([(120, 22), (134, 1.5)], 12, lambda span, side: "7" if side % 2 else "6")
    s.tube((0, 0, 20), (0, 0, 84), 1.6, "6", 6)
    return s


def windmill():
    s = Solid("windmill", "A wind pump's tower of 10 meters; its wheel is `windmill_wheel`, at (4, 0, 100).")
    for x in (-1, 1):
        for y in (-1, 1):
            s.tube((x * 11, y * 11, -2), (x * 1.6, y * 1.6, 98), 0.8, "6", 4)
    for z in (20, 44, 66):
        w = 11 - (z + 2) * 9.4 / 100
        for p, q in (((-w, -w, z), (w, -w, z)), ((w, -w, z), (w, w, z)), ((w, w, z), (-w, w, z)), ((-w, w, z), (-w, -w, z))):
            s.tube(p, q, 0.5, "7", 4)
    s.box((-3, -1.8, 97), (3.4, 1.8, 101.6), "5")
    s.tube((-3, 0, 100), (-15, 0, 101), 0.5, "6", 4)
    s.prism([(-13, -0.3, 101), (-24, -0.3, 106), (-24, -0.3, 96)], (0, 0.6, 0), "r")
    return s


def windmill_wheel():
    s = Solid("windmill_wheel", "The wind pump's wheel, turning about x.")
    n = 12
    s.lathe([(-0.8, 1.6), (1.0, 1.2)], 6, "5", axis="x")
    for k in range(n):
        a = math.tau * k / n
        d = 0.17
        spot = lambda r, b, x: (x, r * math.cos(b), r * math.sin(b))
        s.prism([spot(4, a - d * 0.6, -0.6), spot(15, a - d, -1.0), spot(15, a + d, 1.0), spot(4, a + d * 0.6, 0.6)], (0.35, 0, 0), "8" if k % 2 else "7")
        s.tube((0, 0, 0), spot(5, a, 0), 0.25, "6", 3)
    return s


def it_sign():
    s = Solid("it_sign", "The word IT over an arrow that points down, over whoever is tagged. It reads right to an eye that looks along its +x: turn it by the camera's heading.")
    gold = ("r", (40, 8))
    t = 1.1
    for (y0, z0, y1, z1) in ((-7.5, 21, -1.5, 23.4), (-5.7, 12.4, -3.3, 21), (-7.5, 10, -1.5, 12.4), (0, 21, 8.4, 23.4), (3.0, 10, 5.4, 21)):
        s.box((-t, y0, z0), (t, y1, z1), gold)
    s.prism([(-t, -5, 7.5), (-t, 5, 7.5), (-t, 0, 0)], (2 * t, 0, 0), gold)
    return s


# ---- Files ------------------------------------------------------------------

def write(name, title, solids, script="models.py"):
    problems = [problem for problem in (solid.too_big() for solid in solids) if problem]
    if problems:
        raise SystemExit("too big, not written: " + "; ".join(problems))
    with open(os.path.join(ASSETS, name), "w", encoding="utf-8", newline="\n") as file:
        file.write(f"# {title}, written by `python scripts/{script}`.\n# Change that script, not this file.\n\n")
        file.write("\n".join(solid.text() for solid in solids))
    count = max(solids, key=lambda s: len(s.triangles))
    print(f"{name}: {len(solids)} solids, {sum(len(s.triangles) for s in solids)} triangles, the most {count.name} {len(count.triangles)}/{len(count.corners)}")


def painted(make):
    return [make(name, nudge) for name, nudge in PAINTS]


def main():
    write("quad.mesh", "The quad", [
        quad_frame(), *painted(quad_paint), bars("quad_bars", "The quad's handlebars.", 3.7, 1.5),
        tire("quad_front", "The quad's front wheel.", 2.8, 2.0, 1.3, 10, 0.28),
        tire("quad_rear", "The quad's rear wheel, wider.", 2.8, 2.8, 1.25, 10, 0.32),
        arm("quad_arm", "A front wishbone of the quad.", 3.2, 1.3, 0.24),
    ])
    write("bike.mesh", "The dirt bike", [
        bike_frame(), *painted(bike_paint), bike_fork(), bike_legs(), *painted(bike_nose), bike_swing(),
        bars("bike_bars", "The bike's handlebars.", 3.4, 1.3),
        bike_wheel("bike_front", "The bike's front wheel.", 3.5, 1.1), bike_wheel("bike_rear", "The bike's rear wheel.", 3.4, 1.4),
    ])
    write("buggy.mesh", "The dune buggy", [
        buggy_cage(), buggy_frame(), *painted(buggy_paint), wheel_in_hand(),
        tire("buggy_front", "The buggy's front wheel.", 3.8, 2.4, 2.0, 10, 0.34),
        tire("buggy_rear", "The buggy's rear wheel, a paddle for sand.", 4.4, 3.6, 2.1, 10, 0.45),
        arm("buggy_arm", "A wishbone of the buggy.", 5.0, 2.0, 0.32),
    ])
    write("truck.mesh", "The desert truck", [
        truck_frame(), truck_rig(), *painted(truck_paint), tire("truck_wheel", "The truck's wheel.", 4.8, 3.4, 2.4, 10, 0.42),
        arm("truck_arm", "A wishbone of the truck.", 4.6, 2.4, 0.42),
    ])
    write("rider.mesh", "The rider and the shocks", [
        *painted(rider_torso), *painted(rider_head),
        limb("rider_thigh", "A thigh, 4.3 long.", LIMBS["thigh"], 0.95, 0.75, "3"),
        limb("rider_shin", "A shin and its boot, 4.4 long.", LIMBS["shin"], 0.75, 0.6, "3", boot),
        limb("rider_upper", "An upper arm, 3 long.", LIMBS["upper"], 0.72, 0.58, "B"),
        limb("rider_fore", "A forearm and its glove, 2.9 long.", LIMBS["fore"], 0.58, 0.45, "B", glove),
        shock_spring(), shock_rod(),
    ])
    write("scenery.mesh", "What stands on the land", [
        cactus(), barrel_cactus(), shrub(), joshua(), dead_tree(),
        rock("rock_small", "A rock to swerve round.", [(-1, 5), (2, 6), (5.5, 4), (7.5, 1.6)], 7, 0.4, "M"),
        rock("rock_flat", "A flat rock, two meters across.", [(-1, 11), (2.5, 12), (6, 8.5), (7, 4)], 8, 2.1, "N"),
        rock("boulder", "A boulder taller than the truck.", [(-3, 15), (6, 20), (18, 17), (27, 10), (31, 3)], 9, 4.0, "M"),
        mesa(), tyres(), drum(), cone(), hay(), kicker(), fence(), shack(), water_tower(), windmill(), windmill_wheel(), it_sign(),
    ])


if __name__ == "__main__":
    main()

"""Writes `assets/stunts.mesh` and `assets/places.mesh`: `python scripts/world.py`,
from the game's folder. Change this script, not the files it writes.

Units are a tenth of a meter. What is driven on rises toward +x, starts level
with the ground at z 0, and has its origin at the middle of its foot unless its
note says otherwise.
"""

import math

from models import write
from solids import Solid

STEEL, DARK, WOOD, PLANK, DIRT, STONE = "6", "5", "w", "x", "b", "M"
CONCRETE = ("8", (0, -8))
STAIN = ("7", (0, -4))
ORANGE = ("r", (16, 4))
YELLOW = ("r", (42, 6))
TEAL = ("r", (172, 0))
BLUE = ("r", (-141, 0))
CREAM = "B"


def ring(n, ry, rz, y=0.0, z=0.0, phase=0.0):
    return [(y + ry * math.cos(phase + math.tau * k / n), z + rz * math.sin(phase + math.tau * k / n)) for k in range(n)]


def slab(s, line, half, thick, key):
    """A way to drive on: a line of (x, z) of its top, `half` wide each way."""
    s.loft([[(x, -half, z - thick), (x, half, z - thick), (x, half, z), (x, -half, z)] for x, z in line], key)


def solid_ramp(s, line, half, key, flare=0.0):
    """Dirt: a line of (x, z) of its top, filled to under the ground."""
    s.loft([[(x, -half - z * flare - 1, -3), (x, half + z * flare + 1, -3), (x, half, max(z, 0.0)), (x, -half, max(z, 0.0))] for x, z in line], key)


def curve(run, high, n, power):
    return [(run * i / n, high * (i / n) ** power) for i in range(n + 1)]


# ---- Stunts -----------------------------------------------------------------

def big_ramp():
    s = Solid("big_ramp", "The biggest jump, for flips: 40 meters long, 13 high, steel and planks, its foot at the origin.")
    line = [(x, z + 0.6) for x, z in curve(400, 130, 12, 2.1)]
    slab(s, [(-6, 0.1)] + line, 40, 2.4, lambda span, side: PLANK if span % 2 else WOOD)
    for i in (5, 7, 9, 10, 11, 12):
        x, z = line[i]
        for side in (-1, 1):
            s.tube((x - 3, side * 36, -2), (x - 3, side * 36, z - 1), 1.6, STEEL, 4)
    for a, b in ((7, 9), (9, 11)):
        for side in (-1, 1):
            s.tube((line[a][0] - 3, side * 36, 2), (line[b][0] - 3, side * 36, line[b][1] - 6), 1.1, DARK, 4)
    s.tube((line[12][0] - 3, -36, 40), (line[12][0] - 3, 36, 110), 1.1, DARK, 4)
    s.tube((line[12][0] - 3, 36, 40), (line[12][0] - 3, -36, 110), 1.1, DARK, 4)
    for side in (-1, 1):
        y = side * 40.6
        s.loft([[(x, y - 0.6, z - 3), (x, y + 0.6, z - 3), (x, y + 0.6, z + 1.2), (x, y - 0.6, z + 1.2)] for x, z in line[4::2]], "r")
    return s


def landing():
    s = Solid("landing", "A long landing of dirt for `big_ramp`: up 9 meters over 23, then 40 meters down toward +x.")
    solid_ramp(s, [(-230, 0), (-195, 5), (-155, 19), (-115, 41), (-75, 65), (-40, 82), (0, 90), (35, 87), (120, 66), (240, 34), (340, 11), (400, 0)], 55, lambda span, side: "c" if side == 2 else DIRT, 0.7)
    return s


def tabletop():
    s = Solid("tabletop", "A tabletop jump of dirt, 30 meters long and 2.6 high, the same from both ends.")
    solid_ramp(s, [(-150, 0), (-125, 3), (-100, 10), (-78, 19), (-62, 26), (62, 26), (78, 19), (100, 10), (125, 3), (150, 0)], 36, lambda span, side: "c" if side == 2 else DIRT, 0.8)
    return s


def roller():
    s = Solid("roller", "One bump of a row of them, 8 meters long and half a meter high: set them 80 apart.")
    solid_ramp(s, [(-40 + 8 * i, 2.5 * (1 - math.cos(math.tau * i / 10))) for i in range(11)], 36, lambda span, side: "c" if side == 2 else DIRT, 0.6)
    return s


def berm():
    s = Solid("berm", "A banked quarter turn of dirt, from heading +x to heading +y. Its origin is the turn's middle; it is 110 to 170 out.")
    rings = []
    for i in range(13):
        t = i / 12
        a = -math.pi / 2 + math.pi / 2 * t
        lift = min(1.0, 4 * t, 4 * (1 - t))
        spot = lambda r, z: (r * math.cos(a), r * math.sin(a), z)
        rings.append([spot(108, -3), spot(110, 0), spot(135, 5 * lift), spot(156, 17 * lift), spot(168, 32 * lift), spot(174, 32 * lift), spot(174 + 18 * lift, -3)])
    s.loft(rings, lambda span, side: "c" if side in (1, 2, 3) else DIRT)
    return s


def quarter_pipe():
    s = Solid("quarter_pipe", "A quarter pipe 8 meters high with a deck behind it, 11 meters wide.")
    n, r = 14, 140
    line = [(r * math.sin(a), 0.4 + r * (1 - math.cos(a))) for a in (math.radians(66) * i / n for i in range(n + 1))]
    slab(s, line, 55, 2.0, lambda span, side: "7" if span % 2 else "8")
    x, z = line[-1]
    s.box((x + 0.2, -55, z - 2), (x + 34, 55, z), WOOD)
    s.tube((x, -55, z), (x, 55, z), 0.9, YELLOW, 6)
    for y in (-52, 0, 52):
        s.box((x + 30, y - 1.5, -2), (x + 33, y + 1.5, z - 2), "v")
        s.box((x + 3, y - 1.5, -2), (x + 6, y + 1.5, z - 2), "v")
        s.tube((x + 32, y, z), (x + 32, y, z + 11), 0.6, STEEL, 4)
    s.tube((x + 32, -52, z + 11), (x + 32, 52, z + 11), 0.6, STEEL, 4)
    return s


LOOP_SHIFT, LOOP_HALF, LOOP_RUN = 66.0, 26.0, 90.0


def loop_path(n=30):
    """The loop's line: (x, z, along, angle) at each step, wide at the bottom and
    tight at the top as a coaster's is, so it presses a vehicle less."""
    fine = 40
    x = z = along = 0.0
    out = [(x, z, along, 0.0)]
    for i in range(n * fine):
        a = math.tau * (i + 0.5) / (n * fine)
        step = (LOOP_WIDE + LOOP_TIGHT * math.cos(a)) * math.tau / (n * fine)
        x, z, along = x + step * math.cos(a), z + step * math.sin(a), along + step
        if (i + 1) % fine == 0:
            out.append((x, z, along, math.tau * (i + 1) / (n * fine)))
    return out


LOOP_WIDE, LOOP_TIGHT = 82.0, 42.0


def loop():
    path = loop_path()
    whole = path[-1][2]
    slope = LOOP_SHIFT / whole
    s = Solid("loop", f"A loop 16 meters high, its middle at the origin. Its line in is at y {-LOOP_SHIFT / 2:.0f} where x is {-path[-1][0] / 2:.0f}, and leans {math.degrees(math.atan(slope)):.1f} degrees toward +y: go straight along it.")
    rows, thick, mid = [], 2.4, path[-1][0] / 2

    def row(x, z, along, a, lift=1.0):
        y = LOOP_SHIFT * (along / whole - 0.5)
        nx, nz = -math.sin(a), math.cos(a)
        x, z = x - mid, z + lift
        rows.append([(x - nx * thick, y - LOOP_HALF, z - nz * thick), (x - nx * thick, y + LOOP_HALF, z - nz * thick), (x, y + LOOP_HALF, z), (x, y - LOOP_HALF, z)])

    row(-LOOP_RUN, 0, -LOOP_RUN, 0, 0.05)
    for at in path:
        row(*at)
    row(path[-1][0] + LOOP_RUN, 0, whole + LOOP_RUN, 0, 0.05)
    s.loft(rows, lambda span, side: (YELLOW if span % 4 < 2 else "3") if side in (1, 3) else ("7" if span % 2 else "8"))
    top = max(z for _, z, _, _ in path) + 6
    for side in (-1, 1):
        y = side * (LOOP_HALF + 16)
        for x in (-1, 1):
            s.tube((x * 74, side * 72, -2), (x * 6, y, top), 2.0, STEEL, 5)
        s.tube((-40, side * 57, 80), (40, side * 57, 80), 1.4, DARK, 4)
    s.tube((0, -42, top), (0, 42, top), 1.8, STEEL, 5)
    return s


def hoop():
    s = Solid("hoop", "A ring to jump through, 7 meters across inside, its middle 11 meters up.")
    n = 20
    out, within = ring(n, 41, 41, 0, 110), ring(n, 35, 35, 0, 110)
    s.tunnel(out, within, [(-3, 1), (3, 1)], lambda span, side: "r" if span % 4 < 2 else CREAM)
    for side in (-1, 1):
        s.tube((0, side * 52, -2), (0, side * 38, 108), 1.8, STEEL, 5)
        for x in (-22, 22):
            s.tube((x, side * 54, -2), (0, side * 46, 48), 1.2, DARK, 4)
    return s


def culvert():
    s = Solid("culvert", "A concrete pipe to drive through, 12 meters long and 5 across inside, half sunk.")
    n = 14
    outer, inner = ring(n, 30, 30, 0, 17, 0.22), ring(n, 25, 25, 0, 17, 0.22)
    s.tunnel(outer, inner, [(-60, 1), (-55, 1), (55, 1), (60, 1)], lambda span, side: STAIN if side == 5 and span in (9, 10, 11) else CONCRETE)
    return s


def container():
    s = Solid("container", "A shipping container open at both ends, 12 meters long, to drive through or over.")
    outer = [(-14, 0), (14, 0), (14, 29), (-14, 29)]
    inner = [(-13, 1), (13, 1), (13, 28), (-13, 28)]
    s.tunnel(outer, inner, [(-61, 1), (61, 1)], lambda span, side: "v" if span == 0 and side == 2 else BLUE)
    for side in (-1, 1):
        for k in range(12):
            x = -55 + k * 10
            a, b = sorted((side * 13.8, side * 14.7))
            s.box((x - 2.5, a, 2.5), (x + 2.5, b, 26.5), ("r", (-141, -5)))
        for x in (-59.5, 59.5):
            a, b = sorted((side * 13, side * 15))
            s.box((x - 2, a, 0), (x + 2, b, 29.6), ("r", (-141, -10)))
        s.prism([(-20, side * 14.8, 11), (20, side * 14.8, 11), (20, side * 14.8, 19), (-20, side * 14.8, 19)], (0, side * 0.25, 0), CREAM)
    return s


def gate():
    s = Solid("gate", "An arch over the start of a track, 12 meters wide, with a checkered board.")
    for side in (-1, 1):
        for x in (-5, 5):
            s.tube((x, side * 60, -2), (x, side * 60, 66), 1.2, STEEL, 4)
        for z in (12, 34, 56):
            s.tube((-5, side * 60, z - 8), (5, side * 60, z + 8), 0.8, DARK, 4)
        s.box((-9, side * 60 - 9, -2), (9, side * 60 + 9, 5), CONCRETE)
    s.box((-4, -64, 50), (4, 64, 70), "2")
    for face in (-1, 1):
        for i in range(12):
            for j in range(2):
                if (i + j) % 2 == 0:
                    y0, z0 = -60 + i * 10, 51.5 + j * 8.5
                    a, b = sorted((face * 4.0, face * 4.4))
                    s.box((a, y0, z0), (b, y0 + 10, z0 + 8.5), CREAM)
    return s


def start_gate():
    s = Solid("start_gate", "The gate at the start of a run, 12 meters wide, with a checkered board and two flags 15 meters up, to be seen from far off.")
    for side in (-1, 1):
        y = side * 62
        s.box((-5, y - 5, -3), (5, y + 5, 4), CONCRETE)
        s.tube((0, y, 0), (0, y, 150), 1.5, STEEL, 5, 0.8)
        # Pointed flags, blown toward -x.
        for z, key in ((150, ORANGE), (112, YELLOW)):
            s.prism([(0, y - 0.4, z), (0, y - 0.4, z - 26), (-44, y - 0.4, z - 17)], (0, 0.8, 0), key)
    s.box((-2, -61, 56), (2, 61, 72), "2")
    for face in (-1, 1):
        for i in range(10):
            y0, z0 = -60 + i * 12, 56.5 + (i % 2) * 7.5
            a, b = sorted((face * 2.0, face * 2.4))
            s.box((a, y0, z0), (b, y0 + 12, z0 + 7.5), CREAM)
    return s


def checkpoint():
    s = Solid("checkpoint", "What marks the next place of a run: two posts with a board of arrows over the way, 12 meters wide, toward +x. It is drawn alone, and nothing hits it.")
    for side in (-1, 1):
        s.tube((0, side * 60, -30), (0, side * 60, 74), 1.8, ORANGE, 5)
        s.prism([(-1, side * 60 - 8, 40), (-1, side * 60 + 8, 40), (-1, side * 60 + 8, 74), (-1, side * 60 - 8, 74)], (2, 0, 0), YELLOW)
    s.box((-1, -52, 76), (1, 52, 80), ORANGE)
    s.tube((0, -60, 78), (0, 60, 78), 1.4, YELLOW, 5)
    return s


def fuel_can():
    s = Solid("fuel_can", "A can of fuel to find, 1.4 meters high, its middle at the origin. It floats and turns, and nothing hits it.")
    s.box((-5, -2.4, -7), (5, 2.4, 5), YELLOW, 0.94)
    for face in (-1, 1):
        s.prism([(-3.4, face * 2.4, -5), (3.4, face * 2.4, -5), (3.4, face * 2.3, 2.6), (-3.4, face * 2.3, 2.6)], (0, face * 0.5, 0), ORANGE)
    s.tube((3.2, 0, 4.6), (5.4, 0, 8.4), 1.0, DARK, 6)
    s.tube((-3.6, 0, 4.6), (-3.2, 0, 7.4), 0.6, DARK, 4)
    s.tube((-3.4, 0, 7.4), (1.4, 0, 7.4), 0.6, DARK, 4)
    s.tube((1.4, 0, 7.4), (1.8, 0, 4.6), 0.6, DARK, 4)
    return s


def barrier():
    s = Solid("barrier", "A concrete barrier 4 meters long, along x.")
    outline = [(-3.6, -1), (3.6, -1), (3.4, 1.5), (1.4, 4), (0.9, 9.5), (-0.9, 9.5), (-1.4, 4), (-3.4, 1.5)]
    s.loft([[(x, y, z) for y, z in outline] for x in (-20, -6.6, 6.6, 20)], lambda span, side: ("r" if span == 1 else CONCRETE) if side in (3, 4, 5) else CONCRETE)
    return s


# ---- The BMX track ----------------------------------------------------------

def fence(name, banner, stripe):
    s = Solid(name, "Eight meters of the fence round the BMX track, along x: mesh between posts over a board, 4.4 meters high.")
    for x in (-39, -13, 13, 39):
        s.tube((x, 0, -3), (x, 0, 44), 0.9, STEEL, 4)
    for z in (22, 33, 43.4):
        s.tube((-40, 0, z), (40, 0, z), 0.5, STEEL, 4)
    for i in range(5):
        x = -40 + i * 16
        low, high = (17, 43) if i % 2 else (43, 17)
        s.tube((x, 0, low), (x + 16, 0, high), 0.3, DARK, 3)
    s.box((-40, -0.7, 0.5), (40, 0.7, 17), banner)
    for side in (-1, 1):
        for x in (-34, -14, 6, 26):
            s.prism([(x, side * 0.7, 3), (x + 5, side * 0.7, 3), (x + 11, side * 0.7, 14.5), (x + 6, side * 0.7, 14.5)], (0, side * 0.3, 0), stripe)
    return s


def turn_board():
    s = Solid("turn_board", "A board for the outside of a banked turn, 4.4 meters long, with chevrons that point along x.")
    s.box((-22, -1, -16), (22, 1, 13), "2", 0.999)
    for side in (-1, 1):
        for x in (-19, -6, 7):
            for (z0, z1) in ((-1, 5.5), (12, 5.5)):
                s.prism([(x, side, z0), (x + 6, side, z0), (x + 12, side, z1), (x + 6, side, z1)], (0, side * 0.35, 0), YELLOW)
    return s


def bleachers():
    s = Solid("bleachers", "A stand of five rows of seats under a roof, 14 meters wide, looking toward +x.")
    for i in range(5):
        x, z = 24 - i * 10, 4 + i * 7
        s.box((x - 10, -70, z - 1.6), (x, 70, z), "8")
        s.box((x - 5, -69, z), (x - 1, 69, z + 3), (BLUE, "r", BLUE, "r", BLUE)[i])
    for y in (-66, -22, 22, 66):
        s.tube((23, y, -3), (23, y, 3), 1, STEEL, 4)
        s.tube((-24, y, -3), (-24, y, 66), 1.3, STEEL, 4)
        s.tube((-24, y, 64), (22, y, 70), 1, DARK, 4)
    s.prism([(-30, -74, 65), (28, -74, 72.5), (28, 74, 72.5), (-30, 74, 65)], (0, 0, 1.6), CREAM)
    s.box((-27, -70, -2), (-25.5, 70, 34), "6")
    return s


def floodlight():
    s = Solid("floodlight", "A mast of 17 meters with six lamps that look toward +x.")
    s.box((-7, -7, -3), (7, 7, 4), CONCRETE)
    s.tube((0, 0, 0), (0, 0, 165), 2.4, STEEL, 6, 1.5)
    for z in (150, 164):
        s.tube((0, -20, z), (0, 20, z), 1, DARK, 4)
        for y in (-15, 0, 15):
            s.box((0.5, y - 5.8, z - 6), (5.2, y + 5.8, z + 4), "3")
            s.box((5.2, y - 4.8, z - 5), (5.7, y + 4.8, z + 3), "W")
    return s


# ---- Landmarks --------------------------------------------------------------

def rough(k, seed):
    return 1 + 0.12 * math.sin(k * 1.9 + seed) + 0.08 * math.cos(k * 3.1 + seed * 2.3)


def rock_arch():
    s = Solid("rock_arch", "An arch of red rock to drive under, 26 meters across and 15 high.")
    rows, n = [], 13
    for i in range(n):
        t = i / (n - 1)
        a = math.pi * (1.04 - 1.08 * t)
        thick = 27 - 13 * math.sin(math.pi * t)
        deep = 40 - 14 * math.sin(math.pi * t)
        cy, cz = 100 * math.cos(a), 124 * math.sin(a)
        ny, nz = math.cos(a), math.sin(a)
        row = []
        for k in range(8):
            b = math.tau * k / 8
            f = rough(k + i * 0.8, 1.3 + i * 0.5)
            out = thick * math.cos(b) * f
            row.append((deep * math.sin(b) * f, cy + ny * out, cz + nz * out))
        rows.append(row)
    s.loft(rows, lambda span, side: ("L", "M", "N", "M")[(min(span, n - 2 - span)) % 4])
    return s


def hoodoo():
    s = Solid("hoodoo", "A tall finger of banded rock with a cap balanced on it, 11 meters high.")
    rings = [(-4, 30), (10, 23), (28, 16), (44, 18), (56, 13), (72, 14), (82, 10), (86, 20), (96, 23), (106, 17), (111, 6)]
    keys = ["L", "M", "N", "M", "L", "M", "N", "K", "L", "M"]
    s.lathe([(z, (lambda side, r=r, z=z: r * rough(side, z * 0.05))) for z, r in rings], 9, lambda span, side: keys[span])
    return s


def ribs():
    s = Solid("ribs", "The bones of something huge, half buried: four pairs of ribs to drive between, along x, and a spine over them.")
    spine = []
    for i in range(4):
        x, size = -66 + i * 44, 1 - 0.1 * abs(i - 1.2)
        top = 84 * size
        spine.append((x, 0, top))
        for side in (-1, 1):
            line = [(x, 0, top), (x + 6, side * 40 * size, top * 0.86), (x + 9, side * 46 * size, top * 0.4), (x, side * 33 * size, -4)]
            for k, (p, q) in enumerate(zip(line, line[1:])):
                s.tube(p, q, (5.0, 4.6, 3.8)[k], CREAM, 4, (4.6, 3.8, 1.8)[k])
    for p, q in zip(spine, spine[1:]):
        s.tube(p, q, 5.5, ("B", (0, -6)), 6)
    return s


def skull():
    s = Solid("skull", "The skull that goes with `ribs`, 7 meters long, its jaw in the sand toward +x.")
    s.hull([(36, 7, 0, 9, 5), (20, 10, -4, 17, 7), (2, 14, -6, 27, 10), (-16, 20, -8, 38, 13), (-32, 15, 4, 34, 10), (-36, 9, 10, 26, 7)], CREAM)
    for side in (-1, 1):
        s.prism([(-4, side * 15.8, 22), (-17, side * 18.2, 22), (-15, side * 16.6, 31), (-6, side * 14.2, 29)], (0, side * 1.6, 0.6), "2")
        s.prism([(29, side * 6.4, 10), (22, side * 8.4, 10), (22, side * 7.4, 14.5)], (0, side * 1.4, 0.4), "2")
        s.tube((-26, side * 12, 32), (-36, side * 32, 46), 4.4, ("B", (0, -6)), 5, 3)
        s.tube((-36, side * 32, 46), (-24, side * 46, 64), 3, ("B", (0, -6)), 5, 0.8)
        for k in range(4):
            x = 33 - k * 7
            s.tube((x, side * (6.6 + k * 1.2), 2), (x + 0.6, side * (6.8 + k * 1.2), -5), 1.3, CREAM, 4, 0.4)
    return s


def dinosaur():
    s = Solid("dinosaur", "A roadside statue of a long-necked dinosaur, 19 meters high, to drive between the legs of.")
    skin, belly = ("h", (-6, 2)), ("i", (-10, 6))
    body = [(-150, 3, 26), (-110, 8, 40), (-72, 17, 60), (-36, 27, 76), (4, 30, 80), (36, 24, 84), (54, 16, 96), (72, 11.5, 122), (84, 9.5, 152), (92, 8.5, 176)]
    rows = []
    for i, (x, r, z) in enumerate(body):
        a = body[max(i - 1, 0)]
        b = body[min(i + 1, len(body) - 1)]
        dx, dz = b[0] - a[0], b[2] - a[2]
        length = math.hypot(dx, dz)
        nx, nz = -dz / length, dx / length
        rows.append([(x + nx * r * math.sin(math.tau * k / 8 + 0.39), r * 0.86 * math.cos(math.tau * k / 8 + 0.39), z + nz * r * math.sin(math.tau * k / 8 + 0.39)) for k in range(8)])
    s.loft(rows, lambda span, side: belly if side in (4, 5, 6) else skin)
    s.hull([(118, 5, 177, 183, 3.5), (106, 7, 175, 189, 5), (92, 9, 172, 194, 6), (82, 6, 174, 190, 4)], skin)
    for side in (-1, 1):
        s.box((98, side * 7.2 - 1.2, 185), (102, side * 7.2 + 1.2, 189), "1")
        for x, lean in ((-34, -6), (30, 5)):
            s.lathe([(-3, 13), (6, 10.5), (40, 10), (72, 14)], 7, lambda span, face: "g" if span == 0 else skin, at=(x, side * 25, 0))
    for x, z in ((-58, 86), (-34, 101), (-10, 107), (14, 109), (36, 108)):
        s.prism([(x - 9, -1, z - 5), (x + 9, -1, z - 3), (x - 1, -1, z + 13)], (0, 2, 0), "r")
    return s


def radio_tower():
    s = Solid("radio_tower", "A radio mast of 45 meters in red and white, seen from anywhere on the map.")
    levels = [(-2, 26), (60, 21), (120, 17), (180, 13), (240, 10), (300, 7), (360, 5), (410, 3)]
    for i, ((z0, w0), (z1, w1)) in enumerate(zip(levels, levels[1:])):
        key = "r" if i % 2 == 0 else CREAM
        spots = lambda z, w: [(w * math.cos(math.tau * k / 3), w * math.sin(math.tau * k / 3), z) for k in range(3)]
        low, high = spots(z0, w0), spots(z1, w1)
        for k in range(3):
            s.tube(low[k], high[k], 1.5, key, 3)
            if i < 5:
                s.tube(low[k], high[(k + 1) % 3], 0.9, key, 3)
    s.tube((0, 0, 408), (0, 0, 450), 1.2, "r", 4, 0.5)
    for z, a in ((300, 0.4), (330, 2.6)):
        s.lathe([(2, 2), (5, 11), (6, 11)], 8, CREAM, axis="x", at=(6 * math.cos(a), 6 * math.sin(a), z))
    return s


# ---- Places -----------------------------------------------------------------

def canopy():
    s = Solid("gas_canopy", "The roof over a gas station's pumps, 6 meters high: drive under it.")
    s.box((-60, -45, 56), (60, 45, 66), CREAM)
    s.box((-60.5, -45.5, 58), (60.5, 45.5, 62), "r")
    for x in (-36, 36):
        s.box((x - 3, -3, -2), (x + 3, 3, 56), "7")
        s.box((x - 12, -9, -1), (x + 12, 9, 1.5), CONCRETE)
    for x in (-30, 0, 30):
        for y in (-24, 24):
            s.box((x - 6, y - 4, 55.4), (x + 6, y + 4, 56), "W")
    return s


def pump():
    s = Solid("gas_pump", "An old gas pump with a round head.")
    s.box((-2.6, -3.4, 0), (2.6, 3.4, 13), "r", 0.92)
    s.box((2.4, -2.4, 6.5), (2.75, 2.4, 11.5), CREAM)
    s.lathe([(-1.3, 2.9), (1.3, 2.9)], 10, CREAM, axis="x", at=(0, 0, 16.4))
    s.lathe([(1.2, 1.9), (1.6, 1.9)], 10, "r", axis="x", at=(0, 0, 16.4))
    s.pipe([(0, 3.4, 10), (0.4, 5.4, 6), (0.4, 4.6, 2.5), (1.4, 3.6, 7)], 0.35, "2", 4)
    return s


def diner():
    s = Solid("diner", "A roadside diner 18 meters long, its front to +x, with a sign on its roof.")
    s.box((-35, -90, -2), (35, 90, 34), CREAM)
    s.box((-36, -91, 8), (36, 91, 11), "r")
    s.box((-38, -93, 34), (40, 93, 38), TEAL)
    s.box((-30, -80, 38), (30, 80, 41), "7")
    for y in (-74, -50, -26, 26, 50, 74):
        s.box((35, y - 10, 13), (35.8, y + 10, 29), ("1", (30, 8)))
        s.box((35.6, y - 10.6, 11.6), (36.6, y + 10.6, 13), "8")
    s.box((35, -8, 0), (35.8, 8, 26), "3")
    s.prism([(35, -14, 27), (35, 14, 27), (48, 14, 30), (48, -14, 30)], (0, 0, 1.6), "r")
    for y in (-26, 26):
        s.tube((20, y, 38), (20, y, 52), 1.2, STEEL, 4)
    s.box((18, -44, 50), (22, 44, 72), "2")
    # EAT, in blocks.
    for y0, z0, y1, z1 in ((-36, 53, -31, 69), (-31, 53, -20, 57), (-31, 59.5, -22, 62.5), (-31, 65, -20, 69), (-12, 53, -7, 69), (5, 53, 10, 69), (-7, 65, 5, 69), (-7, 58, 5, 61), (26, 53, 31, 65), (18, 65, 39, 69)):
        # From +x, a reader's right is -y.
        s.box((22, -y1, z0), (23.2, -y0, z1), YELLOW)
    return s


def billboard():
    s = Solid("billboard", "A billboard facing +x, its boards worn, 14 meters wide.")
    for y in (-50, 0, 50):
        s.box((-3, y - 1.8, -2), (0, y + 1.8, 74), "v")
        s.tube((-2, y, 58), (-26, y, -2), 1.3, "u", 4)
    s.box((0, -70, 34), (2.4, 70, 84), CREAM)
    s.box((2.4, -70, 34), (3.4, 70, 38), "v")
    s.box((2.4, -70, 80), (3.4, 70, 84), "v")
    s.prism([(2.5, -70, 38), (2.5, 70, 38), (2.5, 70, 50), (2.5, 20, 58), (2.5, -26, 47), (2.5, -70, 60)], (0.5, 0, 0), ORANGE)
    sun = [(2.5, 34 + 11 * math.cos(math.tau * k / 10), 66 + 11 * math.sin(math.tau * k / 10)) for k in range(10)]
    s.prism(sun, (0.6, 0, 0), YELLOW)
    s.box((0, -74, 30), (9, 74, 31.4), "v")
    return s


def bus():
    s = Solid("bus", "An old school bus with no glass, its ends out: drive through it. It has sunk to its floor in the sand. The truck is too tall for it.")
    y, key = ("r", (38, 0)), None
    outer = [(-13, -0.5), (13, -0.5), (13, 22), (9, 27), (-9, 27), (-13, 22)]
    inner = [(-12, 1), (12, 1), (12, 21.5), (8.4, 25.8), (-8.4, 25.8), (-12, 21.5)]
    s.tunnel(outer, inner, [(-58, 1), (44, 1)], lambda span, side: "3" if span == 0 else (y if side != 2 else "6"))
    for side in (-1, 1):
        for k in range(5):
            x = -52 + k * 18.6
            s.prism([(x, side * 13.05, 13), (x + 15, side * 13.05, 13), (x + 15, side * 13.05, 21), (x, side * 13.05, 21)], (0, side * 0.3, 0), "1")
        for z in (4.5, 9.5):
            s.prism([(-58, side * 13.05, z), (44, side * 13.05, z), (44, side * 13.05, z + 1.2), (-58, side * 13.05, z + 1.2)], (0, side * 0.4, 0), "2")
        for x in (-38, 30):
            s.lathe([(side * 9.0, 5.4), (side * 13.4, 5.4)], 8, "2", axis="y", at=(x, 0, -1))
            s.lathe([(side * 13.3, 2.4), (side * 13.8, 2.4)], 6, "b", axis="y", at=(x, 0, -1))
    return s


def plane_wreck():
    s = Solid("plane_wreck", "The body of a crashed cargo plane, 26 meters long, broken at both ends: drive through it along x.")
    n = 12
    outer, inner = ring(n, 25, 25, 0, 15, 0.26), ring(n, 23, 23, 0, 15, 0.26)
    rows = [(-130, 0.86), (-90, 0.95), (-30, 1.0), (60, 1.0), (128, 0.97)]
    s.tunnel(outer, inner, rows, lambda span, side: ("5" if side >= len(rows) - 1 and side != 2 * len(rows) - 1 else ("r" if span in (5, 11) else ("8" if (span + side) % 2 else "7"))))
    for side in (-1, 1):
        for k in range(7):
            x = -70 + k * 22
            s.prism([(x, side * 24.6, 19), (x + 7, side * 24.6, 19), (x + 7, side * 23.8, 25), (x, side * 23.8, 25)], (0, side * 1.2, 0), "1")
    return s


def plane_tail():
    s = Solid("plane_tail", "The tail of `plane_wreck`, lying apart from it, 13 meters high.")
    s.lathe([(-60, 5), (-20, 14), (24, 20), (30, 19)], 10, lambda span, side: "7" if side % 2 else "8", axis="x", at=(0, 0, 14))
    s.prism([(-62, -1.6, 20), (-14, -1.6, 32), (-40, -1.6, 96), (-66, -1.6, 98)], (0, 3.2, 0), "r")
    s.prism([(-62, -1.9, 58), (-32, -1.9, 58), (-36, -1.9, 70), (-63, -1.9, 70)], (0, 3.8, 0), CREAM)
    s.prism([(-60, -8, 18), (-24, -10, 18), (-46, -62, 24), (-62, -62, 24)], (0, 0, 2.4), "7")
    s.prism([(-60, 8, 18), (-24, 10, 18), (-40, 44, 4), (-58, 46, 4)], (0, 0, 2.4), "7")
    return s


def plane_wing():
    s = Solid("plane_wing", "A wing of `plane_wreck` with its engine, one end up out of the sand: a ramp 20 meters long toward +x.")
    s.loft([[(x, y0, z - t), (x, y1, z - t), (x, y1, z), (x, y0, z)] for x, y0, y1, z, t in ((-100, -16, 22, 0.2, 4), (-40, -22, 24, 11, 5), (30, -30, 26, 26, 6), (100, -38, 28, 44, 7))], lambda span, side: "8" if span % 2 else "7")
    s.lathe([(-24, 5), (-18, 9), (14, 10), (20, 8)], 9, lambda span, side: "r" if span == 2 else "6", axis="y", at=(40, -46, 16))
    for k in range(3):
        a = math.tau * k / 3 + 0.5
        c, n = math.cos(a), math.sin(a)
        s.prism([(40 + 3 * n, -67, 16 - 3 * c), (40 - 3 * n, -67, 16 + 3 * c), (40 + 26 * c - 2 * n, -67, 16 + 26 * n + 2 * c), (40 + 26 * c + 2 * n, -67, 16 + 26 * n - 2 * c)], (0, 1.6, 0), "3")
    return s


def bridge():
    s = Solid("bridge", "A trestle bridge of planks, 24 meters long, level with the ground at both ends, its legs 9 meters down.")
    for i in range(8):
        x0, x1 = -120 + i * 30, -90 + i * 30
        s.box((x0, -30, -3), (x1 - 0.8, 30, 0.6 if i % 2 else 0.4), WOOD if i % 2 else PLANK)
    for x in (-66, 0, 66):
        for side in (-1, 1):
            s.tube((x, side * 24, -3), (x, side * 34, -92), 2.2, "v", 4)
        s.tube((x, -26, -20), (x, 32, -76), 1.3, "u", 4)
        s.tube((x, 26, -20), (x, -32, -76), 1.3, "u", 4)
    for side in (-1, 1):
        s.box((-120, side * 26 - 1.5, -7), (120, side * 26 + 1.5, -3), "u")
        for x in (-118, 0, 118):
            s.box((x - 1.2, side * 29 - 1.2, 0), (x + 1.2, side * 29 + 1.2, 12), "v")
        s.box((-120, side * 29 - 0.7, 9), (120, side * 29 + 0.7, 11), WOOD)
    return s


def mine():
    s = Solid("mine_tower", "The headframe over an old mine, 17 meters high, with a wheel at its top.")
    for side in (-1, 1):
        for x0, x1 in ((-26, -9), (22, 9)):
            s.tube((x0, side * 22, -2), (x1, side * 12, 150), 2.6, "v", 4)
        s.tube((64, side * 22, -2), (8, side * 12, 140), 2.4, "v", 4)
        for z in (40, 86, 126):
            k = z / 150
            s.tube((-26 + 17 * k, side * (22 - 10 * k), z), (22 - 13 * k, side * (22 - 10 * k), z), 1.6, "u", 4)
        s.tube((-23, side * 21, 10), (10, side * 14, 112), 1.2, "u", 4)
    for z in (40, 86, 126):
        k = z / 150
        w = 22 - 10 * k
        s.tube((-26 + 17 * k, -w, z), (-26 + 17 * k, w, z), 1.6, "u", 4)
        s.tube((22 - 13 * k, -w, z), (22 - 13 * k, w, z), 1.6, "u", 4)
    s.box((-14, -16, 148), (14, 16, 152), WOOD)
    n = 12
    rim = lambda r, y: [(r * math.cos(math.tau * k / n), y, 166 + r * math.sin(math.tau * k / n)) for k in range(n)]
    a, b, c, d = rim(16, -1.6), rim(16, 1.6), rim(13.4, 1.6), rim(13.4, -1.6)
    s.loop([[a[k], b[k], c[k], d[k]] for k in range(n)], DARK)
    for k in range(3):
        t = math.pi * k / 3
        s.tube((14 * math.cos(t), 0, 166 + 14 * math.sin(t)), (-14 * math.cos(t), 0, 166 - 14 * math.sin(t)), 0.7, STEEL, 4)
    for side in (-1, 1):
        s.tube((0, side * 6, 150), (0, side * 3, 168), 1.6, "v", 4)
    return s


def cart():
    s = Solid("mine_cart", "A mine cart with ore in it.")
    s.loft([[(-9, -6, 4), (9, -6, 4), (9, 6, 4), (-9, 6, 4)], [(-12, -8, 14), (12, -8, 14), (12, 8, 14), (-12, 8, 14)]], ("6", (0, -6)))
    s.box((-12.6, -8.6, 13), (12.6, 8.6, 14.6), DARK)
    s.lathe([(14.2, lambda k: 7.6 * rough(k, 1)), (17, lambda k: 5.4 * rough(k, 2)), (18.4, 1.6)], 7, YELLOW, at=(0, 0, 0))
    for x in (-6, 6):
        for side in (-1, 1):
            s.lathe([(side * 5.4, 2.8), (side * 6.8, 2.8)], 8, "3", axis="y", at=(x, 0, 2.8))
    return s


def pumpjack():
    s = Solid("pumpjack", "An oil pump's frame, 8 meters high. Its beam is `pumpjack_beam`, turning about y at (0, 0, 70).")
    s.box((-52, -14, -1), (40, 14, 3), CONCRETE)
    for side in (-1, 1):
        s.tube((14, side * 11, 2), (0, side * 4, 70), 2.0, YELLOW, 4)
        s.tube((-14, side * 11, 2), (0, side * 4, 70), 2.0, YELLOW, 4)
        s.tube((-9, side * 9, 26), (9, side * 9, 26), 1.4, YELLOW, 4)
        s.lathe([(side * 8, 13), (side * 11, 13)], 10, "3", axis="y", at=(-40, 0, 20))
    s.box((-48, -8, 3), (-32, 8, 24), "6")
    s.tube((0, -6, 70), (0, 6, 70), 2.4, DARK, 6)
    s.tube((44, 0, -2), (44, 0, 14), 2.2, DARK, 6)
    s.tube((44, 0, 14), (44, 0, 58), 0.6, "8", 4)
    return s


def pumpjack_beam():
    s = Solid("pumpjack_beam", "The rocking beam of `pumpjack`, its horse head toward +x.")
    s.box((-44, -2.4, -2), (38, 2.4, 3.6), YELLOW)
    s.prism([(36, -3, 8), (44, -3, 6), (47, -3, -4), (44, -3, -14), (36, -3, -10)], (0, 6, 0), "r")
    s.box((-48, -6, -8), (-38, 6, 6), "3")
    return s


def silo():
    s = Solid("silo", "A grain silo of 20 meters with a tin dome.")
    s.lathe([(-2, 32), (160, 32)], 12, lambda span, side: "7" if side % 2 else "8")
    for z in (22, 58, 94, 130):
        s.lathe([(z, 32.8), (z + 2.4, 32.8)], 12, STEEL)
    s.lathe([(160, 33.4), (176, 28), (190, 15), (196, 3)], 12, lambda span, side: "r" if side % 2 else CREAM)
    for y in (-2.6, 2.6):
        s.tube((33.6, y, 0), (33.6, y, 164), 0.5, DARK, 3)
    return s


def camper():
    s = Solid("camper", "A small round trailer in cream and teal, its hitch toward +x.")
    outline = [(-24, 7), (22, 7), (25, 14), (23, 26), (14, 31), (-14, 31), (-24, 25), (-26, 14)]
    s.loft([[(x, y, z) for x, z in outline] for y in (-10, 10)], CREAM)
    for side in (-1, 1):
        s.prism([(-25.6, side * 10.05, 12.6), (24.6, side * 10.05, 12.6), (24.8, side * 10.05, 16), (-25.8, side * 10.05, 16)], (0, side * 0.35, 0), TEAL)
        s.prism([(-18, side * 10.05, 19), (-4, side * 10.05, 19), (-4, side * 10.05, 26), (-18, side * 10.05, 26)], (0, side * 0.4, 0), ("1", (30, 8)))
        s.lathe([(side * 7.6, 5), (side * 10.6, 5)], 10, "2", axis="y", at=(-2, 0, 5))
    s.prism([(6, 10.05, 8), (15, 10.05, 8), (15, 10.05, 27), (6, 10.05, 27)], (0, 0.45, 0), "8")
    s.tube((22, 0, 7.4), (38, 0, 7), 1.0, DARK, 4)
    s.tube((36, 0, 7), (36, 0, -0.5), 0.8, STEEL, 4)
    s.prism([(-20, -10, 30), (12, -10, 30), (12, -34, 25), (-20, -34, 25)], (0, 0, 0.7), ORANGE)
    for x in (-19, 11):
        s.tube((x, -33.4, 25), (x, -33.4, -1), 0.5, STEEL, 4)
    return s


def pole():
    s = Solid("power_pole", "A pole for wires, 9 meters high: the wires leave it at (0, -14, 85), (0, 0, 92) and (0, 14, 85).")
    s.tube((0, 0, -3), (0, 0, 91), 1.7, "v", 6, 1.2)
    s.box((-1.4, -17, 80), (1.4, 17, 83), "u")
    for side in (-1, 1):
        s.tube((0, side * 1, 70), (0, side * 11, 80.4), 0.7, "u", 4)
        s.lathe([(83, 0.9), (85.4, 1.2), (86, 0.6)], 6, "8", at=(0, side * 14, 0))
    s.lathe([(91, 0.9), (93, 1.2), (93.6, 0.6)], 6, "8")
    s.lathe([(62, 3.2), (72, 3.2)], 8, "7", at=(0, 4.6, 0))
    return s


def sign():
    s = Solid("arrow_sign", "A yellow sign with an arrow that points to +y, facing +x.")
    s.box((-0.6, -0.9, -2), (0.6, 0.9, 26), "v")
    s.box((0.6, -11, 14), (1.4, 11, 25), YELLOW)
    s.prism([(1.4, 9, 19.5), (1.4, 2.4, 23.6), (1.4, 2.4, 21), (1.4, -8.6, 21), (1.4, -8.6, 18), (1.4, 2.4, 18), (1.4, 2.4, 15.4)][::1], (0.3, 0, 0), "2")
    return s


def crate():
    s = Solid("crate", "A wooden crate, 1.4 meters a side.")
    s.box((-6.6, -6.6, 0.4), (6.6, 6.6, 13.6), PLANK)
    for x in (-1, 1):
        for y in (-1, 1):
            s.box((x * 6.2 - 0.9, y * 6.2 - 0.9, 0), (x * 6.2 + 0.9, y * 6.2 + 0.9, 14), "v")
        for z in (0, 12.4):
            s.box((-5.3, x * 6.2 - 0.8, z), (5.3, x * 6.2 + 0.8, z + 1.6), "v")
            s.box((x * 6.2 - 0.8, -5.3, z), (x * 6.2 + 0.8, 5.3, z + 1.6), "v")
    return s


# ---- Plants -----------------------------------------------------------------

def palm():
    s = Solid("palm", "A palm for an oasis, 10 meters high, leaning.")
    line = [(0, 0, -2), (4, 0, 28), (9, 1, 56), (17, 2, 84)]
    for (p, q), r in zip(zip(line, line[1:]), (3.4, 2.7, 2.2)):
        s.tube(p, q, r, WOOD, 6, r * 0.8)
    x, y, z = line[-1]
    for k in range(8):
        a = math.tau * k / 8 + 0.2
        c, n = math.cos(a), math.sin(a)
        far, drop = (36, 22) if k % 2 else (32, 8)
        spot = lambda r, w, h: (x + c * r - n * w, y + n * r + c * w, z + h)
        key = "h" if k % 2 else "i"
        s.loft([[spot(1, -1.4, 0), spot(1, 1.4, 0), spot(1, 0, 1.6)], [spot(far * 0.5, -5, 5 - drop * 0.1), spot(far * 0.5, 5, 5 - drop * 0.1), spot(far * 0.5, 0, 9 - drop * 0.1)], [spot(far, -0.6, -drop), spot(far, 0.6, -drop), spot(far, 0, 0.7 - drop)]], key)
    for k in range(3):
        a = math.tau * k / 3
        s.lathe([(-3.6, 0.5), (-1.8, 2.1), (0.2, 0.6)], 6, "v", at=(x + 2.6 * math.cos(a), y + 2.6 * math.sin(a), z - 0.6))
    return s


def prickly_pear():
    s = Solid("prickly_pear", "A cactus of flat pads with red fruit.")

    def pad(at, size, turn, lean, key):
        c, n = math.cos(turn), math.sin(turn)
        front, back = [], []
        for k in range(8):
            b = math.tau * k / 8
            u, h = size * 0.72 * math.sin(b), size * (1 - math.cos(b))
            for side, t in ((front, 0.9), (back, -0.9)):
                side.append((at[0] + c * u - n * (t + h * lean), at[1] + n * u + c * (t + h * lean), at[2] + h))
        s.loft([front, back], key)
        top = 2 * size
        s.lathe([(0, 0.5), (1.6, 0.8), (2.1, 0.4)], 5, "r", at=(at[0] - n * top * lean, at[1] + c * top * lean, at[2] + top - 0.4))

    pad((0, 0, -1), 5, 0.2, 0.05, "g")
    pad((1.5, 0.4, 7.2), 4, 0.7, 0.2, "h")
    pad((-3, -0.6, 6), 3.8, -0.4, -0.25, "h")
    pad((4.8, 1.6, 1), 3.6, 1.2, 0.3, "g")
    pad((2.4, 1.8, 13.6), 2.8, 0.2, 0.1, "i")
    return s


def agave():
    s = Solid("agave", "A rosette of thick pointed leaves.")
    for row, (count, far, high) in enumerate(((9, 8, 3.4), (6, 5, 7.4))):
        for k in range(count):
            a = math.tau * k / count + row * 0.3
            c, n = math.cos(a), math.sin(a)
            spot = lambda r, w, h: (c * r - n * w, n * r + c * w, h)
            s.loft([[spot(0.5, -1, -0.5), spot(0.5, 1, -0.5), spot(0.5, 0, 0.9)], [spot(far * 0.5, -1.2, high * 0.45), spot(far * 0.5, 1.2, high * 0.45), spot(far * 0.5, 0, high * 0.45 + 0.6)], [spot(far, -0.1, high), spot(far, 0.1, high), spot(far, 0, high + 0.15)]], ("h", (24, 2)) if row else ("g", (24, 4)))
    return s


def grass():
    s = Solid("dry_grass", "A tuft of dry grass.")
    for k in range(9):
        a = k * 2.4
        r = 0.4 + 0.22 * k
        c, n = math.cos(a), math.sin(a)
        x, y, high, lean = c * r, n * r, 7.4 - 0.4 * k, 0.8 + 0.35 * k
        s.loft([[(x - n * 0.6, y + c * 0.6, -0.4), (x + n * 0.6, y - c * 0.6, -0.4), (x + c * 0.5, y + n * 0.5, -0.4)], [(x + c * lean - n * 0.08, y + n * lean + c * 0.08, high), (x + c * lean + n * 0.08, y + n * lean - c * 0.08, high), (x + c * lean + c * 0.1, y + n * lean + n * 0.1, high)]], ("d", (8, -8)) if k % 2 else ("c", (8, -2)))
    return s


def tumbleweed():
    s = Solid("tumbleweed", "A tumbleweed 1.4 meters across, its middle at the origin, to roll in the wind.")
    n, r = 7, 6.4
    for axis in range(5):
        a, b = axis * 1.257, 0.5 + 0.55 * axis
        u = (math.cos(a), math.sin(a), 0)
        v = (-math.sin(a) * math.cos(b), math.cos(a) * math.cos(b), math.sin(b))
        spots = [tuple(r * (0.82 + 0.18 * ((k + axis) % 2)) * (math.cos(math.tau * k / n) * u[i] + math.sin(math.tau * k / n) * v[i]) for i in range(3)) for k in range(n)]
        for k in range(n):
            s.tube(spots[k], spots[(k + 1) % n], 0.5, "x" if axis % 2 else WOOD, 3)
    return s


def main():
    write("stunts.mesh", "What stunts are done on", [
        big_ramp(), landing(), tabletop(), roller(), berm(), quarter_pipe(), loop(), hoop(), culvert(), container(), gate(), start_gate(), checkpoint(), fuel_can(), barrier(),
        fence("fence_a", BLUE, CREAM), fence("fence_b", "r", YELLOW), turn_board(), bleachers(), floodlight(),
    ], "world.py")
    write("places.mesh", "Landmarks, places and plants", [
        rock_arch(), hoodoo(), ribs(), skull(), dinosaur(), radio_tower(),
        canopy(), pump(), diner(), billboard(), bus(), plane_wreck(), plane_tail(), plane_wing(), bridge(), mine(), cart(),
        pumpjack(), pumpjack_beam(), silo(), camper(), pole(), sign(), crate(),
        palm(), prickly_pear(), agave(), grass(), tumbleweed(),
    ], "world.py")


if __name__ == "__main__":
    main()

"""The shapes `scripts/models.py` builds its solids from.

A solid faces +x, its right is +y and z is up, with its origin where it turns.
Every shape here is closed, so no side of a solid shows its inside. A key is the
palette's, or a key and a nudge, `("r", (48, 8))`. `R` is a red that stays red in
every paint, for a tail lamp.
"""

import math

MAX_CORNERS = 256
MAX_TRIANGLES = 512


def num(v):
    text = f"{v:.2f}".rstrip("0").rstrip(".")
    return "0" if text in ("-0", "") else text


def add(p, q, s=1.0):
    return tuple(a + b * s for a, b in zip(p, q))


def sub(p, q):
    return tuple(a - b for a, b in zip(p, q))


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def unit(v):
    length = math.sqrt(sum(c * c for c in v))
    return tuple(c / length for c in v)


def flip(p):
    return (p[0], -p[1], p[2])


class Solid:
    def __init__(self, name, note, nudge=None):
        self.name, self.note, self.nudge = name, note, nudge
        self.corners, self.index, self.triangles = [], {}, []

    def corner(self, p):
        at = tuple(num(v) for v in p)
        if at not in self.index:
            self.index[at] = len(self.corners)
            self.corners.append(at)
        return self.index[at]

    def tri(self, p, q, r, key):
        a, b, c = self.corner(p), self.corner(q), self.corner(r)
        n = cross(sub(q, p), sub(r, p))
        if len({a, b, c}) < 3 or max(map(abs, n)) < 1e-3:
            return
        key, nudge = key if isinstance(key, tuple) else (key, None)
        self.triangles.append((a, b, c, key, nudge))

    def quad(self, p, q, r, s, key):
        self.tri(p, q, r, key)
        self.tri(p, r, s, key)

    def loft(self, sections, key, caps=None):
        """Outlines of the same count of points, one after another, joined and
        closed at both ends. `key` may be a function of the span and the side."""
        pick = key if callable(key) else lambda span, side: key
        n = len(sections[0])
        for span in range(len(sections) - 1):
            near, far = sections[span], sections[span + 1]
            for side in range(n):
                after = (side + 1) % n
                self.quad(near[side], near[after], far[after], far[side], pick(span, side))
        for end, ring in ((0, sections[0]), (-1, sections[-1])):
            cap = caps or pick(0 if end == 0 else len(sections) - 2, 0)
            for i in range(1, n - 1):
                self.tri(ring[0], ring[i], ring[i + 1], cap)

    def loop(self, sections, key):
        """As `loft`, but the last outline joins the first and nothing is capped:
        a ring, a tunnel."""
        pick = key if callable(key) else lambda span, side: key
        n = len(sections[0])
        for span in range(len(sections)):
            near, far = sections[span], sections[(span + 1) % len(sections)]
            for side in range(n):
                after = (side + 1) % n
                self.quad(near[side], near[after], far[after], far[side], pick(span, side))

    def tunnel(self, outer, inner, rows, key):
        """A hollow thing along x, open at both ends, with walls that have a
        thickness: `outer` and `inner` are outlines (y, z) of one count of
        points, and `rows` the (x, scale) they are drawn at."""
        sections = []
        for (oy, oz), (iy, iz) in zip(outer, inner):
            sections.append([(x, oy * k, oz * k) for x, k in rows] + [(x, iy * k, iz * k) for x, k in reversed(rows)])
        self.loop(sections, key)

    def box(self, low, high, key, top=1.0):
        """A box between two corners, its top narrowed to `top` of its bottom."""
        (x0, y0, z0), (x1, y1, z1) = low, high
        mx, my = (x0 + x1) / 2, (y0 + y1) / 2

        def ring(z, s):
            return [(mx + (x - mx) * s, my + (y - my) * s, z) for x, y in ((x0, y0), (x1, y0), (x1, y1), (x0, y1))]

        self.loft([ring(z0, 1.0), ring(z1, top)], key)

    def hull(self, rows, key, caps=None):
        """Along x, rows of (x, half width, bottom, top) or with a fifth, the
        half width at the top: a nose, a hood, a seat."""
        self.loft([self.row(*r) for r in rows], key, caps)

    @staticmethod
    def row(x, w, z0, z1, wt=None):
        wt = w if wt is None else wt
        return [(x, -w, z0), (x, w, z0), (x, wt, z1), (x, -wt, z1)]

    def tube(self, p, q, r, key, sides=5, r2=None):
        r2 = r if r2 is None else r2
        along = unit(sub(q, p))
        side = unit(cross(along, (0, 0, 1) if abs(along[2]) < 0.9 else (1, 0, 0)))
        up = cross(side, along)

        def ring(at, radius):
            out = []
            for i in range(sides):
                a = math.tau * (i + 0.5) / sides
                out.append(add(add(at, side, radius * math.cos(a)), up, radius * math.sin(a)))
            return out

        self.loft([ring(p, r), ring(q, r2)], key)

    def pipe(self, points, r, key, sides=5):
        for p, q in zip(points, points[1:]):
            self.tube(p, q, r, key, sides)

    def both(self, shape, *points, **more):
        """A shape of this solid and its mirror across the middle."""
        shape(*points, **more)
        flipped = [flip(p) if isinstance(p, tuple) and len(p) == 3 and not isinstance(p[0], str) else p for p in points]
        shape(*flipped, **more)

    def prism(self, points, off, key, edge=None):
        """A flat outline and the same moved by `off`, joined: a panel."""
        far = [add(p, off) for p in points]
        for i in range(1, len(points) - 1):
            self.tri(points[0], points[i], points[i + 1], key)
            self.tri(far[0], far[i], far[i + 1], key)
        for i in range(len(points)):
            j = (i + 1) % len(points)
            self.quad(points[i], points[j], far[j], far[i], edge or key)

    def fender(self, line, y0, y1, thick, key):
        """A strip over a wheel: (x, z) or (x, z, y1) from front to back,
        between two ys."""
        rings = []
        for p in line:
            x, z, out = p[0], p[1], p[2] if len(p) > 2 else y1
            rings.append([(x, y0, z), (x, out, z - thick * 0.4), (x, out, z - thick * 1.4), (x, y0, z - thick)])
        self.loft(rings, key)

    def lathe(self, rings, sides, key, axis="z", at=(0, 0, 0), phase=0.0):
        """Rings (t, r) along an axis; a radius of 0 is a point. `key` may be a
        function of the span and the side, and a radius one of the side."""

        def place(t, a, b):
            v = {"x": (t, a, b), "y": (b, t, a), "z": (a, b, t)}[axis]
            return add(at, v)

        made = []
        for t, r in rings:
            ring = []
            for side in range(sides):
                a = phase + math.tau * side / sides
                radius = r(side) if callable(r) else r
                ring.append(place(t, radius * math.cos(a), radius * math.sin(a)))
            made.append(ring)
        pick = key if callable(key) else lambda span, side: key
        for span in range(len(made) - 1):
            for side in range(sides):
                after = (side + 1) % sides
                self.quad(made[span][side], made[span][after], made[span + 1][after], made[span + 1][side], pick(span, side))
        for end, span in ((0, 0), (-1, len(made) - 2)):
            for i in range(1, sides - 1):
                self.tri(made[end][0], made[end][i], made[end][i + 1], pick(span, i))

    def too_big(self):
        """What is over the engine's limits, or None."""
        if len(self.corners) > MAX_CORNERS or len(self.triangles) > MAX_TRIANGLES:
            return f"{self.name}: {len(self.corners)} corners of {MAX_CORNERS}, {len(self.triangles)} triangles of {MAX_TRIANGLES}"

    def text(self):
        used = {i for t in self.triangles for i in t[:3]}
        lines = [f"# {self.note}", f"solid {self.name}"]
        lines += [f"corner c{i} {x} {y} {z}" for i, (x, y, z) in enumerate(self.corners) if i in used]
        for a, b, c, key, nudge in self.triangles:
            if key == "R":
                key = "q"
            elif self.nudge and key in "pqrst":
                nudge = tuple(m + n for m, n in zip(self.nudge, nudge or (0, 0)))
            lines.append(f"triangle c{a} c{b} c{c} {key}" + (f" nudge {nudge[0]} {nudge[1]}" if nudge else ""))
        return "\n".join(lines) + "\n"

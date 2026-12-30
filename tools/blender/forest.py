"""The old northern forest: spruces, dead trunks, boulders, lupines and dry grass.
`blender --background --python-exit-code 1 --python tools/blender/forest.py -- [name ...]`

Names are those of the pictures (`spruce`, `spruce_hang`, `lupine`, `dry_grass`, `spruce_far`) and
of the plants below. Without names it makes everything that does not exist yet. A file that exists
is only replaced when it is named, so what was edited by hand stays. Writes FBX files and pictures
to art/; `cook.py -- foliage plants` turns them into what the game reads.

Everything here is in metres, unlike the older trees of flora.py.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bmesh
import bpy
import numpy as np

import art
import foliage
import kit
from flora import BARK, CUT, PLAIN, RINGS, ROCK, UP, Out, Sculpture, arrays, bend, strip
from foliage import Sheet
from kit import F, Stone, fbm, mix, noise, step, unit

_reset = kit.reset


def _on_processor():
    """Old graphics cards take forever to prepare for so many needles, if they manage at all."""
    scene = _reset()
    scene.cycles.device = "CPU"
    return scene


kit.reset = _on_processor

HANG, LUPINE, DRY, FAR = (art.FOLIAGE.index(n) for n in ("spruce_hang", "lupine", "dry_grass", "spruce_far"))
BOUGH = art.FOLIAGE.index("spruce")

# ---------------------------------------------------------------- pictures


class Needles(Sheet):
    """Twigs that are covered with needles."""

    def twig(self, path, thick, long, tone, *, every=0.0030, bark=(0.085, 0.052, 0.030), thin=1.0, rows=4):
        """`tone` is the color at the root and at the tip."""
        path = np.asarray(path, F)
        rng = self.rng
        self.stem(path, np.linspace(thick, thick * 0.45, len(path)), bark, 6)
        piece = np.linalg.norm(np.diff(path, axis=0), axis=1)
        along = np.concatenate([[0], np.cumsum(piece)])
        n = int(along[-1] / every) * rows
        if n < 4:
            return
        s = np.sort(rng.uniform(0.0, along[-1], n))
        if thin < 1.0:
            # Old twigs have lost some, most of all near the trunk.
            s = s[rng.uniform(0, 1, n) < thin + (1 - thin) * s / along[-1]]
            n = len(s)
        root = np.stack([np.interp(s, along, path[:, k]) for k in range(3)], -1)
        ahead = np.stack([np.interp(s, along, np.gradient(path[:, k])) for k in range(3)], -1)
        way = np.arctan2(ahead[:, 1], ahead[:, 0])
        # All around the twig: the ones at the side stand off the most.
        around = rng.uniform(-1, 1, n)
        off = around * rng.uniform(0.55, 1.10, n)
        share = s / along[-1]
        size = long * rng.uniform(0.75, 1.15, n) * (1 - 0.30 * share**3)
        a = way + off
        up = np.sqrt(1 - around**2) * size * 0.55
        tip = root + np.stack([np.cos(a) * size, np.sin(a) * size, up], -1)
        side = np.stack([-np.sin(a), np.cos(a), rng.uniform(-0.5, 0.5, n)], -1) * (long * 0.062)
        middle = root + (tip - root) * 0.55
        corners = np.stack([root - side * 0.7, root + side * 0.7, middle + side, middle - side, tip + side * 0.35, tip - side * 0.35], 1)
        c = mix(tone[0], tone[1], np.clip(share * rng.uniform(0.6, 1.25, n), 0, 1)) * rng.uniform(0.62, 1.38, n)[:, None]
        c = mix(c, (0.105, 0.062, 0.026), (rng.uniform(0, 1, n) < 0.055) * 0.85)
        shade = np.stack([c * 0.55, c * 0.55, c, c, c * 1.28, c * 1.28], 1)
        i = np.arange(n)[:, None] * 6 + self.count
        self.points.append(corners.reshape(-1, 3).astype(F))
        self.colors.append(np.clip(shade, 0, 1).reshape(-1, 3).astype(F))
        self.faces.append(np.concatenate([i + [0, 1, 2, 3], i + [3, 2, 4, 5]]))
        self.count += n * 6


OLD, YOUNG = (0.020, 0.040, 0.016), (0.062, 0.100, 0.030)


def curve(start, angle, length, turn, n=12, z=0.0, rise=0.0):
    """A bent line on the sheet that starts out at an angle."""
    t = np.linspace(0, 1, n)
    a = angle + turn * t
    step_ = length / (n - 1)
    x = start[0] + np.concatenate([[0], np.cumsum(np.cos(a[:-1]) * step_)])
    y = start[1] + np.concatenate([[0], np.cumsum(np.sin(a[:-1]) * step_)])
    return np.stack([x, y, z + rise * t], -1)


def spruce():
    """A branch from above: it comes in at the left edge, and twigs with needles leave it on both
    sides."""
    s = Needles(101)
    rng = s.rng
    t = np.linspace(0, 1, 40)
    main = np.stack([t * 0.965, 0.5 + 0.012 * np.sin(t * 7) * t, 0.03 * t], -1)
    s.twig(main, 0.0080, 0.019, (OLD, YOUNG), thin=0.35)
    count = 27
    for i in range(count):
        u = 0.055 + 0.895 * (i + rng.uniform(-0.2, 0.2)) / count
        # Widest in the first third, and never quite even.
        reach = 0.52 * min(1.0, (u + 0.16) / 0.38) ** 0.7 * (1 - u) ** 0.62
        for side in (-1, 1):
            if rng.uniform() < 0.07:
                continue
            size = reach * rng.uniform(0.62, 1.06)
            lean = side * (1.24 - 0.50 * u + rng.uniform(-0.12, 0.12))
            # Bends forward.
            path = curve((u, 0.5), lean, size, -side * 0.42, 16, 0.02 * rng.uniform(-1, 1), -0.05 * size)
            path[:, 1] = np.clip(path[:, 1], 0.012, 0.988)
            path[:, 0] = np.minimum(path[:, 0], 0.985)
            tone = np.array([OLD, YOUNG]) * rng.uniform(0.78, 1.2)
            s.twig(path, 0.0036, 0.0185, tone, thin=0.55)
            for k in range(int(size / 0.036)):
                j = 2 + int(k * 12 / max(size / 0.036, 1))
                way = path[j + 1] - path[j]
                for hand in (-1, 1):
                    if rng.uniform() < 0.16:
                        continue
                    short = size * rng.uniform(0.17, 0.33) * (1 - 0.55 * j / 15)
                    fine = curve(path[j], math.atan2(way[1], way[0]) + hand * rng.uniform(0.55, 0.85), short, -hand * 0.3, 6, path[j, 2] - 0.012)
                    fine[:, 1] = np.clip(fine[:, 1], 0.012, 0.988)
                    s.twig(fine, 0.0020, 0.0170, tone * 1.06)
    return s.render("spruce", (32, 12))


def spruce_hang():
    """What hangs down from a branch: it runs along the left edge, and down is to the right."""
    s = Needles(102)
    rng = s.rng
    count = 34
    for i in range(count):
        y = 0.03 + 0.94 * (i + rng.uniform(-0.35, 0.35)) / (count - 1)
        y = float(np.clip(y, 0.025, 0.975))
        # Uneven, so that the lower edge is ragged.
        size = (0.30 + 0.62 * rng.uniform() ** 1.3) * (0.62 + 0.38 * math.sin(math.pi * y))
        path = curve((-0.01, y), rng.uniform(-0.10, 0.10), size, rng.uniform(-0.12, 0.12), 18, rng.uniform(-0.03, 0.03))
        path[:, 1] = np.clip(path[:, 1], 0.015, 0.985)
        tone = np.array([OLD, YOUNG]) * rng.uniform(0.70, 1.15) * [[1.0], [0.85]]
        s.twig(path, 0.0036, 0.0185, tone, thin=0.7)
        for k in range(int(size / 0.050)):
            j = 1 + int(k * 14 / max(size / 0.050, 1))
            for hand in (-1, 1):
                if rng.uniform() < 0.25:
                    continue
                fine = curve(path[j], hand * rng.uniform(0.35, 0.75), rng.uniform(0.05, 0.12), -hand * 0.4, 6, path[j, 2])
                fine[:, 1] = np.clip(fine[:, 1], 0.015, 0.985)
                s.twig(fine, 0.0020, 0.0170, tone * 1.05)
    return s.render("spruce_hang", (32, 12))


def blade(s, start, angle, length, turn, width, colors, z, n=16):
    """A thin blade that bends over."""
    path = curve(start, angle, length, turn, n, z)
    path[:, 1] = np.clip(path[:, 1], 0.01, 0.99)
    t = np.linspace(0, 1, n)
    way = np.gradient(path[:, :2], axis=0)
    way /= np.maximum(np.linalg.norm(way, axis=1, keepdims=True), 1e-9)
    side = np.stack([-way[:, 1], way[:, 0]], -1) * (width / 2 * (1 - t**2.2 * 0.92))[:, None]
    points = np.zeros((n, 3, 3), F)
    for k, across in enumerate((-1, 0, 1)):
        points[:, k, :2] = path[:, :2] + side * across
        points[:, k, 2] = path[:, 2] - (across == 0) * width * 0.4
    shade = np.repeat(mix(colors[0], colors[1], t)[:, None], 3, 1) * s.rng.uniform(0.75, 1.25)
    s.grid(points, np.clip(shade, 0, 1).astype(F), n, 3)
    return path


def dry_grass():
    """High grass at the end of the summer, half of it straw."""
    s = Sheet(103)
    rng = s.rng
    for i in range(230):
        y = 0.5 + rng.normal(0, 0.105)
        lean = (y - 0.5) * 1.5 + rng.normal(0, 0.16)
        size = rng.uniform(0.35, 0.97) * (1 - 0.35 * abs(lean))
        dry = rng.uniform() < 0.46
        colors = [(0.150, 0.125, 0.055), (0.330, 0.270, 0.125)] if dry else [(0.050, 0.065, 0.020), (0.165, 0.180, 0.060)]
        blade(s, (-0.01, y), lean, size, rng.normal(0, 0.55), rng.uniform(0.0055, 0.0105), colors, rng.uniform(-0.05, 0.05))
    for i in range(16):
        y = 0.5 + rng.normal(0, 0.09)
        lean = (y - 0.5) * 1.6 + rng.normal(0, 0.12)
        path = blade(s, (-0.01, y), lean, rng.uniform(0.72, 0.96), rng.normal(0, 0.35), 0.0048, [(0.17, 0.15, 0.06), (0.36, 0.29, 0.14)], 0.06, 24)
        for k in range(44):
            at = path[min(16 + k // 6, 23)] + rng.normal(0, 0.005, 3)
            blade(s, at, lean + rng.uniform(-0.7, 0.7), rng.uniform(0.018, 0.042), 0.2, 0.0060, [(0.30, 0.22, 0.12), (0.42, 0.33, 0.19)], 0.07, 4)
    return s.render("dry_grass", (32, 12))


def lupine():
    """Spikes of blossoms over leaves with many fingers."""
    s = Sheet(104)
    rng = s.rng
    for i in range(30):
        # Leaves on stalks of their own.
        y = 0.5 + rng.normal(0, 0.12)
        size = rng.uniform(0.12, 0.44)
        lean = float(np.clip((y - 0.5) * 2.4 + rng.normal(0, 0.35), -1.0, 1.0))
        path = curve((-0.01, y), lean, size, -lean * 0.4, 10, rng.uniform(-0.03, 0.0))
        path[:, 1] = np.clip(path[:, 1], 0.09, 0.91)
        s.stem(path, np.linspace(0.0040, 0.0025, 10), (0.055, 0.085, 0.026), 6)
        fingers, turn = int(rng.integers(8, 11)), rng.uniform(0, 6)
        for k in range(fingers):
            a = turn + k * 2 * math.pi / fingers
            s.leaf(path[-1, :2], a, rng.uniform(0.065, 0.090), 0.019, (0.040, 0.082, 0.026), curl=0.15, fold=0.35, veins=0.01, tip=0.85, height=path[-1, 2] + 0.01, rows=14, columns=5, wear=0.2)
    for i in range(8):
        white = i in (2, 6)
        far = 0.11 + 0.78 * (i + 0.5) / 8
        end = (rng.uniform(0.74, 0.965), far)
        t = np.linspace(0, 1, 30)
        y0 = 0.5 + (far - 0.5) * 0.35
        path = np.stack([end[0] * t, y0 + (far - y0) * t**1.3, np.full(30, 0.05)], -1)
        s.stem(path, 0.0048 * (1 - 0.5 * t), (0.075, 0.080, 0.045), 7)
        rows = 25
        for k in range(rows):
            u = k / (rows - 1)
            j = int((0.46 + 0.54 * u) * 29)
            at = path[j, :2]
            # Open below, buds at the point.
            size = 0.036 * (1 - 0.72 * u**1.6)
            base = np.array((0.74, 0.74, 0.70)) if white else mix((0.115, 0.125, 0.50), (0.070, 0.075, 0.34), np.float32(u))
            for side in range(6):
                a = side * 1.0472 + k * 0.5
                across = math.cos(a)
                tone = base * rng.uniform(0.70, 1.30)
                if not white and rng.uniform() < 0.20:
                    tone = np.array((0.40, 0.36, 0.62)) * rng.uniform(0.8, 1.1)
                angle = math.atan2(across, 0.62)
                s.leaf(at + np.array([0.0, across * 0.004]), angle, size * (0.45 + 0.55 * abs(across)), size * 0.52, tone, curl=-0.2, fold=0.5, veins=0.01, tip=0.8, height=0.06 + 0.02 * math.sin(a), rows=8, columns=5, wear=0.0)
    return s.render("lupine", (32, 12))


# ---------------------------------------------------------------- trees


def trunk_rings(out, path, radius, heights, sides, seed, sway, color, notch, roots=0.0, layer=BARK):
    """Rings around a middle line. `radius` and `path` take a height."""
    rows = []
    turn = np.linspace(0, 2 * math.pi, sides, endpoint=False)
    for z in heights:
        r = radius(z)
        q = np.stack([np.cos(turn) * 1.3, np.sin(turn) * 1.3, np.full(sides, z * 0.35)], -1).astype(F)
        bumps = 1 + 0.07 * noise(q, 1.0, seed)
        if roots:
            # Runs out into roots.
            low = float(np.clip(1 - z / 0.75, 0, 1.6)) ** 1.8
            bumps = bumps + roots * low * (0.55 + 0.75 * np.abs(np.sin(turn * 2.5 + seed)))
        middle = path(z)
        rows.append(np.stack([middle[0] + np.cos(turn) * r * bumps, middle[1] + np.sin(turn) * r * bumps, np.full(sides, z)], -1))
    at = np.array(rows, F)
    normal = np.stack([np.cos(turn), np.sin(turn), np.full(sides, 0.05)], -1)
    normal = np.broadcast_to(normal, at.shape).reshape(-1, 3)
    n = len(heights)
    i, j = np.meshgrid(np.arange(n - 1), np.arange(sides), indexing="ij")
    a, b, c, d = i * sides + j, i * sides + (j + 1) % sides, (i + 1) * sides + (j + 1) % sides, (i + 1) * sides + j
    tris = np.concatenate([np.stack([a, b, c], -1).reshape(-1, 3), np.stack([a, c, d], -1).reshape(-1, 3)])
    p = at.reshape(-1, 3)
    out.add(p, normal, color(p, normal), tris, uv=[notch, 0.0], layer=layer, sway=sway(p))
    return at


def bark_color(seed, moss):
    """Dark and grey-brown, green on the foot and on one side."""
    def color(p, n):
        tone = fbm(p * np.array([1, 1, 0.4], F), 2.6, 3, seed)
        c = mix((0.080, 0.060, 0.045), (0.170, 0.135, 0.105), step(-0.5, 0.6, tone))
        c = mix(c, (0.175, 0.180, 0.155), step(0.2, 0.6, noise(p, 1.7, seed + 5)) * 0.45)
        green = step(moss, 0.0, p[:, 2] + 0.9 * tone) * step(-0.5, 0.6, n[:, 1] + tone)
        c = mix(c, (0.058, 0.080, 0.022), green * 0.85)
        return c * (0.55 + 0.45 * step(-0.1, 0.7, p[:, 2]))[:, None]

    return color


def disc(out, middle, ring, way):
    """The cut through a trunk, seen from one side."""
    at = np.concatenate([[middle], ring])
    r = np.linalg.norm(ring[:, :2] - middle[:2], axis=-1).max()
    uv = (at[:, :2] - middle[:2]) / (2.1 * r) + 0.5
    n = len(ring)
    fan = np.array([[0, 1 + i, 1 + (i + 1) % n] for i in range(n)])
    shade = np.full((n + 1, 3), 0.5, F)
    shade[1:] *= 0.8
    out.add(at, UP * way, shade, fan if way > 0 else fan[:, ::-1], uv=uv, layer=RINGS)


def stump(path, radius, seed, moss, roots):
    """What stays when the trunk is cut, with splinters where it tore."""
    still = lambda p: np.zeros((len(p), 1), F)
    meshes = []
    for sides, heights in [(18, [-0.5, -0.1, 0.05, 0.2, 0.4, 0.6, CUT]), (10, [-0.4, 0.0, 0.3, CUT]), (6, [-0.3, 0.1, CUT])]:
        out = Out()
        at = trunk_rings(out, path, radius, heights, sides, seed, still, bark_color(seed, moss), 0.0, roots)
        disc(out, np.array([*path(CUT), CUT + 0.01], F), at[-1] + UP * 0.004, 1)
        rng = np.random.default_rng(seed)
        r = radius(CUT)
        for i in range(11):
            across = (i / 10 * 2 - 1) * 0.80
            root = np.array([*path(CUT), CUT], F) + np.array([across * r, 0.32 * r * math.sqrt(max(1 - across**2, 0)), -0.03], F)
            tall, thick = rng.uniform(0.05, 0.24), rng.uniform(0.02, 0.045)
            tip = root + np.array([rng.uniform(-0.02, 0.02), rng.uniform(-0.02, 0.02), tall], F)
            corners = [root + thick * np.array([math.cos(a) * 1.5, math.sin(a) * 0.7, 0], F) for a in np.arange(3) * 2.0944 + rng.uniform(0, 1)]
            for k in range(3):
                a, b = corners[k], corners[(k + 1) % 3]
                tone = np.array([(0.25, 0.16, 0.08)] * 2 + [(0.46, 0.33, 0.18)]) * rng.uniform(0.75, 1.1)
                out.add([a, b, tip], np.cross(b - a, tip - a), tone, [[0, 1, 2]])
        meshes.append(out)
    return meshes


def stick(out, a, b, thick, color, sway=0.0):
    """A bare twig with three sides."""
    way = unit(b - a)
    one = unit(np.cross(way, [0.3, 0.2, 0.9]))
    two = np.cross(way, one)
    ring = np.array([one * math.cos(k) + two * math.sin(k) for k in np.arange(3) * 2.0944], F)
    at = np.concatenate([a + ring * thick, [b]])
    out.add(at, np.concatenate([ring, [way]]), color, [[0, 1, 3], [1, 2, 3], [2, 0, 3]], sway=sway)


def branch(way, reach, high, root):
    """The line of a branch: `high` is 1 at the top of the tree, where they point up, and 0 below,
    where they hang and only their tips rise."""
    t = np.linspace(0, 1, 9)[:, None]
    slope = 0.75 * high**1.5 - 0.42 * (1 - high) - 0.05
    lift = slope * t + (0.20 * (1 - high) + 0.05) * t**3 - 0.16 * np.sin(math.pi * t) * high
    return root + (way * t * (1 - 0.08 * abs(slope)) + UP * lift) * reach


def at_share(path, t):
    i = np.clip(np.asarray(t) * (len(path) - 1), 0, len(path) - 1.001)
    k = i.astype(int)
    return path[k] + (path[k + 1] - path[k]) * (i - k)[:, None]


def curtain(out, path, columns, drop, tone, normal, sway, span=(0.10, 0.94)):
    """The twigs that hang below a branch."""
    t = np.linspace(*span, columns)
    top = at_share(path, t) + UP * 0.02
    lean = unit(path[-1] - path[0]) * 0.12
    low = top - UP * drop * (0.55 + 0.45 * np.sin(math.pi * np.linspace(0.12, 0.9, columns)))[:, None] + lean * drop
    at = np.concatenate([top, low])
    v = np.linspace(0, 1, columns)
    uv = np.concatenate([np.stack([np.zeros(columns), v], -1), np.stack([np.ones(columns), v], -1)])
    n = columns
    tris = [t_ for i in range(n - 1) for t_ in ([i, i + 1, n + i + 1], [i, n + i + 1, n + i])]
    shade = np.concatenate([np.outer(0.55 + 0.35 * t, tone), np.outer(0.42 + 0.38 * t, tone)])
    move = np.concatenate([sway(t), sway(t) + 0.05])[:, None]
    out.add(at, normal, np.clip(shade, 0, 1), tris, uv=uv, layer=HANG, sway=move, leaf=0.80)


class Spruce:
    def __init__(self, seed, height, bare, wide, thick, *, whorl=0.62, ragged=0.25, dead=14, roots=0.65, moss=1.6, tint=(0.55, 0.55, 0.52)):
        """`bare` is where the living branches begin."""
        self.seed, self.height, self.bare, self.wide, self.thick = seed, height, bare, wide, thick
        self.whorl, self.ragged, self.dead, self.roots, self.moss, self.tint = whorl, ragged, dead, roots, moss, np.array(tint)

    def path(self, z):
        t = z / self.height
        return np.array([0.30 * math.sin(t * 3.0 + self.seed) - 0.30 * math.sin(self.seed), 0.24 * math.sin(t * 4.1)], F) * t

    def radius(self, z):
        t = np.clip(z / self.height, 0, 1)
        return self.thick * (0.05 + 0.95 * (1 - t) ** 0.92) * (1 + 0.32 * float(np.clip(1 - z / 1.1, 0, 1)) ** 2)

    def boughs(self):
        """Every branch as (root, way, reach, share of the crown)."""
        rng = np.random.default_rng(self.seed)
        found, z, turn = [], self.bare, 0.0
        crown = self.height - self.bare
        while z < self.height - 0.25:
            high = (z - self.bare) / crown
            count = 6 if high < 0.7 else 5
            turn += rng.uniform(0.3, 1.0)
            # A wind has torn some of them off.
            for k in range(count):
                a = turn + k * 2 * math.pi / count + rng.uniform(-0.28, 0.28)
                form = min(1.0, 0.50 + high * 3.4) * (1 - high) ** 0.80
                reach = self.wide * form * rng.uniform(1 - self.ragged * 1.4, 1 + self.ragged * 0.45) + 0.16
                if rng.uniform() < self.ragged * 0.55 * (1 - high) ** 0.5:
                    continue
                at = z + rng.uniform(-0.3, 0.3) * self.whorl
                root = np.array([*self.path(at), at], F)
                found.append((root, np.array([math.cos(a), math.sin(a), 0], F), reach, high))
            z += self.whorl * (1 - 0.48 * high) * rng.uniform(0.85, 1.15)
        return found

    def leaves(self, out, detail, rng):
        every, wide, hang = [(1, 0.66, 1), (3, 1.22, 2), (1, 0, 1)][detail]
        chosen = self.boughs()[::every]
        for i, (root, way, reach, high) in enumerate(chosen):
            side = np.array([-way[1], way[0], 0], F)
            path = branch(way, reach, high, root)
            # Darkest inside and low down, where no light gets to.
            tone = self.tint * rng.uniform(0.78, 1.22) * (0.62 + 0.42 * high)
            warm = np.array((1.16, 1.02, 0.80)) if rng.uniform() < 0.3 else np.array((1.0, 1.0, 1.0))
            t = np.linspace(0, 1, [4, 3][detail])
            sway = lambda s, z=root[2]: 0.05 * (z / self.height) ** 2 + 0.07 * np.asarray(s) ** 2 * min(reach / 2, 1)
            strip(
                out, at_share(path, t), unit(side + UP * rng.uniform(-0.22, 0.22)), reach * wide + 0.12, BOUGH,
                color=lambda s: np.clip(tone * warm * (0.36 + 0.74 * s), 0, 1),
                normal=lambda p, up, o: unit(way * 0.55 + up * 0.60 + UP * 0.35 + o * 0.30),
                sway=sway, leaf=0.80, fold=[0.36, 0.0][detail],
            )
            if i % hang == 0 and reach > 0.8:
                drop = min(0.32 * reach + 0.12, 1.15) * rng.uniform(0.75, 1.3) * [1.0, 1.35][detail]
                curtain(out, path, [4, 3][detail], drop, tone, unit(way * 0.8 + UP * 0.35), sway)

    def wood(self, out, detail, rng):
        near = [np.array([-0.5, -0.12, 0.05, 0.22, 0.36]), np.linspace(CUT - 0.36, CUT + 0.36, 11), np.array([1.4, 2.0, 3.0, 4.6])]
        far = np.linspace(6.5, self.height * 0.985, 10)
        heights, sides = [
            (np.concatenate([*near, far]), 14),
            (np.concatenate([[-0.4, 0.05, 0.5, 1.2, 3.2], np.linspace(7, self.height * 0.98, 5)]), 7),
        ][detail]
        if self.height < 8:
            heights, sides = [(np.linspace(-0.2, self.height * 0.98, 7), 6), (np.linspace(-0.2, self.height * 0.98, 4), 4)][detail]
        sway = lambda p: 0.05 * np.clip(p[:, 2:] / self.height, 0, 1) ** 2
        at = trunk_rings(out, self.path, self.radius, heights, sides, self.seed, sway, bark_color(self.seed, self.moss), self.thick if detail == 0 else 0.0, self.roots)
        if detail == 0 and self.height > 8:
            k = int(np.argmin(np.abs(heights - CUT)))
            disc(out, np.array([*self.path(CUT), CUT], F), at[k], -1)
        for i in range(self.dead if detail == 0 else self.dead // 3):
            # Dead branches below the living ones.
            z = 2.1 + (self.bare + 1.0 - 2.1) * (i + rng.uniform(0, 1)) / max(self.dead, 1) * [1, 3][detail]
            a = i * 2.39996 + rng.uniform(-0.4, 0.4)
            way = np.array([math.cos(a), math.sin(a), 0], F)
            root = np.array([*self.path(z), z], F) + way * self.radius(z) * 0.7
            reach = rng.uniform(0.35, 1.9)
            tip = root + way * reach - UP * reach * rng.uniform(0.0, 0.35)
            grey = np.array((0.105, 0.092, 0.078)) * rng.uniform(0.7, 1.2)
            stick(out, root, tip, 0.012 + 0.010 * reach, grey, 0.01)
            if detail == 0 and reach > 0.8:
                for k in range(3):
                    s = rng.uniform(0.35, 0.9)
                    start = root + (tip - root) * s
                    other = unit(way + np.array([-way[1], way[0], 0]) * rng.choice([-1, 1]) * 0.9 + UP * rng.uniform(-0.5, 0.1))
                    stick(out, start, start + other * reach * 0.35, 0.008, grey, 0.02)
                if rng.uniform() < 0.55:
                    # Lichen and the last dry needles.
                    curtain(out, np.stack([root, (root + tip) / 2, tip]), 2, reach * 0.35, np.array((0.95, 0.85, 0.70)) * rng.uniform(0.5, 0.8), unit(way + UP * 0.3), lambda t: 0.03 * np.asarray(t))

    def near(self, detail):
        out = Out()
        self.wood(out, detail, np.random.default_rng(self.seed * 7))
        self.leaves(out, detail, np.random.default_rng(self.seed * 11 + detail))
        return out


SPRUCE = Spruce(3, 31.0, 8.5, 3.7, 0.40)
# An older one that has kept its branches almost down to the ground.
OLD_SPRUCE = Spruce(8, 27.0, 3.4, 4.1, 0.43, whorl=0.60, ragged=0.42, dead=9, tint=(0.52, 0.53, 0.52))
SAPLING = Spruce(5, 3.2, 0.12, 0.98, 0.040, whorl=0.27, ragged=0.22, dead=0, roots=0.0, moss=0.4, tint=(0.62, 0.64, 0.55))

# Metres that a picture of a whole tree is high and wide.
TALL, WIDE = 32.0, 8.6


def far_look():
    """Shows a tree with the pictures of its leaves but without any light."""
    looks = {}
    for layer in (BOUGH, HANG, BARK, PLAIN, RINGS):
        m = bpy.data.materials.new(f"far.{layer}")
        m.use_nodes = True
        nodes, links = m.node_tree.nodes, m.node_tree.links
        nodes.clear()
        end, shine, tint = nodes.new("ShaderNodeOutputMaterial"), nodes.new("ShaderNodeEmission"), nodes.new("ShaderNodeAttribute")
        tint.name = "tint"
        if layer < 0:
            links.new(tint.outputs[0], shine.inputs[0])
            links.new(shine.outputs[0], end.inputs[0])
        else:
            image, both, scale = nodes.new("ShaderNodeTexImage"), nodes.new("ShaderNodeVectorMath"), nodes.new("ShaderNodeVectorMath")
            image.image = bpy.data.images.load(os.path.join(art.TEXTURES, "foliage", f"{art.FOLIAGE[layer]}_color.png"), check_existing=True)
            both.operation, both.name = "MULTIPLY_ADD", "both"
            both.inputs[2].default_value = (0, 0, 0)
            scale.operation = "SCALE"
            scale.inputs["Scale"].default_value = 2.0
            links.new(image.outputs[0], scale.inputs[0])
            links.new(scale.outputs[0], both.inputs[0])
            links.new(tint.outputs[0], both.inputs[1])
            links.new(both.outputs[0], shine.inputs[0])
            cut, clear, pick = nodes.new("ShaderNodeMath"), nodes.new("ShaderNodeBsdfTransparent"), nodes.new("ShaderNodeMixShader")
            cut.operation = "GREATER_THAN"
            links.new(image.outputs[1], cut.inputs[0])
            links.new(cut.outputs[0], pick.inputs[0])
            links.new(clear.outputs[0], pick.inputs[1])
            links.new(shine.outputs[0], pick.inputs[2])
            links.new(pick.outputs[0], end.inputs[0])
        looks[layer] = m
    return looks


def spruce_far():
    """Both trees from two sides, next to each other in one picture."""
    size = foliage.SIZE
    kit.reset()
    scene = bpy.context.scene
    looks = far_look()
    objects = []
    for tree in (SPRUCE, OLD_SPRUCE):
        data, tris = tree.near(0).done()
        ob = kit.make_object("tree", data[:, :3], tris.astype(np.int32))
        inside = 1 - 0.45 * step(2.2, 0.3, np.linalg.norm(data[:, :2], axis=1)) * (data[:, 14] >= 0)
        # Needles hide the trunk better than these few cards do.
        inside = np.where((data[:, 14] < 0) & (data[:, 2] > tree.bare), 0.38, inside)
        kit.paint(ob, "tint", data[:, 8:11] * inside[:, None])
        kit.paint(ob, "lean", data[:, 4:7] * 0.5 + 0.5)
        uv = ob.data.uv_layers.new(name="uv")
        corner = np.empty(len(ob.data.loops), np.int32)
        ob.data.loops.foreach_get("vertex_index", corner)
        uv.data.foreach_set("uv", (data[corner, 12:14] * np.array([1, -1]) + np.array([0, 1])).astype(F).ravel())
        used = sorted({int(k) for k in data[:, 14]})
        for k in used:
            ob.data.materials.append(looks[k])
        first = np.empty(len(ob.data.polygons), np.int32)
        ob.data.polygons.foreach_get("loop_start", first)
        ob.data.polygons.foreach_set("material_index", np.array([used.index(int(k)) for k in data[corner[first], 14]], np.int32))
        objects.append(ob)
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    camera.data.type, camera.data.ortho_scale = "ORTHO", TALL
    scene.collection.objects.link(camera)
    scene.camera = camera
    scene.render.resolution_x, scene.render.resolution_y = size // 4, size
    scene.render.film_transparent = True
    scene.render.image_settings.file_format = "OPEN_EXR"
    scene.render.image_settings.color_depth = "32"
    scene.render.image_settings.color_mode = "RGBA"
    scene.cycles.use_denoising = False
    scene.cycles.transparent_max_bounces = 128
    scene.cycles.samples = 48
    out = {}
    for what in ("tint", "lean"):
        for m in looks.values():
            m.node_tree.nodes["tint"].attribute_name = "paint." + what
            both = m.node_tree.nodes.get("both")
            if both:
                for link in list(both.inputs[0].links):
                    if what == "lean":
                        m.node_tree.links.remove(link)
                if what == "lean":
                    both.inputs[0].default_value = (1, 1, 1)
        columns = []
        for tree in objects:
            for other in objects:
                other.hide_render = other is not tree
            for view in range(2):
                middle = TALL / 2 - 0.02 * TALL
                camera.location = (0, -40, middle) if view == 0 else (40, 0, middle)
                camera.rotation_euler = (math.pi / 2, 0, 0 if view == 0 else math.pi / 2)
                path = os.path.join(foliage.WORK, "far.exr")
                scene.render.filepath = path
                bpy.ops.render.render(write_still=True)
                image = bpy.data.images.load(path)
                pixels = np.empty(size // 4 * size * 4, F)
                image.pixels.foreach_get(pixels)
                bpy.data.images.remove(image)
                os.remove(path)
                pixels = pixels.reshape(size, size // 4, 4)[::-1].copy()
                # Nothing of a neighbour may show at the edge.
                pixels[:, :3], pixels[:, -3:], pixels[:2] = 0, 0, 0
                if what == "lean":
                    n = pixels[..., :3] / np.maximum(pixels[..., 3:], 1e-6) * 2 - 1
                    x, y, z = np.moveaxis(n, -1, 0)
                    turned = np.stack([x, z, -y] if view == 0 else [y, z, x], -1) * [0.8, 0.8, 1]
                    pixels[..., :3] = (turned * 0.5 + 0.5) * pixels[..., 3:]
                columns.append(pixels)
        out[what] = np.concatenate(columns, 1)
    alpha = out["tint"][..., 3:]
    print(f"  spruce_far: {alpha.mean() * 100:.0f} % covered")
    return dict(color=foliage.spread(out["tint"][..., :3], alpha), rough=alpha.copy(), normal=foliage.spread(out["lean"][..., :3], alpha))


def far_cards(out, column, height, wide, cards, u=(0.0, 1.0), top=0.0, tint=1.0, share=1.0):
    """Upright pictures of a whole tree that cross each other. `share` is how much of the picture
    is used, from the top."""
    for i in range(cards):
        a = i * math.pi / cards
        side = np.array([math.cos(a), math.sin(a), 0], F)
        view = i % 2 if cards == 2 else [0, 1, 1][i]
        left, right = ((column * 2 + view + s) / 4 for s in u)
        rows = [0.0, 0.35, 1.0]
        at, uv, normal, move = [], [], [], []
        for t in rows:
            for s in (-1, 1):
                at.append(side * s * wide / 2 + UP * (height * (1 - t) - (0.02 * TALL if share == 1.0 else 0.03) * t))
                uv.append(((left if s < 0 else right), top + t * share))
                normal.append(unit(side * s * 0.55 + UP * 0.62))
                move.append(0.05 * (1 - t) ** 2)
        out.add(at, normal, np.full((6, 3), 0.5 * tint, F), [[0, 1, 3], [0, 3, 2], [2, 3, 5], [2, 5, 4]], uv=uv, layer=FAR, sway=np.array(move)[:, None], leaf=0.70)


def far_tree(column):
    out = Out()
    # The picture ends 2 % below the ground.
    far_cards(out, column, TALL * 0.98, TALL / 4, 3)
    return out


def saplings():
    far = Out()
    # The top of a tall tree looks like a young one.
    far_cards(far, 0, 3.3, 2.3, 2, u=(0.17, 0.83), share=0.27, tint=1.15)
    return [SAPLING.near(0), SAPLING.near(1), far]


def snag(seed=23, height=6.4):
    """A dead trunk that a storm has broken, with moss on its foot."""
    path = lambda z: np.array([0.10 * math.sin(z * 0.6), 0.07 * math.sin(z * 0.9 + 1)], F) * min(max(z, 0) / 2, 1)
    radius = lambda z: 0.235 * (1 - 0.045 * z) * (1 + 0.45 * float(np.clip(1 - z / 0.8, 0, 1)) ** 2)
    color = lambda p, n: mix(bark_color(seed, 2.6)(p, n), (0.200, 0.175, 0.145), step(2.0, 4.5, p[:, 2] + noise(p, 1.6, 3)) * 0.65)
    still = lambda p: 0.02 * np.clip(p[:, 2:] / height, 0, 1) ** 2
    meshes = []
    for detail in range(3):
        rng = np.random.default_rng(seed)
        out = Out()
        heights = [np.concatenate([[-0.5, -0.1, 0.1, 0.28], np.linspace(CUT - 0.36, CUT + 0.36, 9), np.linspace(1.6, height, 7)]), np.linspace(-0.3, height, 7), np.linspace(-0.3, height, 4)][detail]
        sides = [13, 8, 5][detail]
        at = trunk_rings(out, path, radius, heights, sides, seed, still, color, 0.235 if detail == 0 else 0.0, 0.7)
        if detail == 0:
            disc(out, np.array([*path(CUT), CUT], F), at[int(np.argmin(np.abs(heights - CUT)))], -1)
        # Torn wood at the break.
        ring, middle = at[-1], np.array([*path(height), height], F)
        for k in range(sides):
            a, b = ring[k], ring[(k + 1) % sides]
            tip = (a + b) / 2 * 0.8 + middle * 0.2 + UP * rng.uniform(0.1, 1.15) * (1 + math.sin(k * 6.28 / sides)) * 0.8
            tone = np.array([(0.16, 0.115, 0.075)] * 2 + [(0.34, 0.255, 0.17)]) * rng.uniform(0.7, 1.15)
            out.add([a, b, tip], (a + b) / 2 - middle, tone, [[0, 1, 2]])
            out.add([a, b, middle - UP * 0.3], UP, np.array([(0.10, 0.07, 0.045)] * 2 + [(0.02, 0.015, 0.01)]), [[0, 1, 2]])
        for i in range([13, 6, 3][detail]):
            z = rng.uniform(1.9, height - 0.3)
            a = i * 2.39996
            way = np.array([math.cos(a), math.sin(a), 0], F)
            root = np.array([*path(z), z], F) + way * radius(z) * 0.7
            reach = rng.uniform(0.25, 1.35)
            stick(out, root, root + way * reach + UP * reach * rng.uniform(-0.25, 0.4), 0.035, np.array((0.15, 0.13, 0.11)) * rng.uniform(0.7, 1.2))
        meshes.append(out)
    return meshes, stump(path, radius, seed, 2.6, 0.7)


def log(seed=29):
    """An old trunk that has sunk into the ground, overgrown with moss."""
    meshes = []
    for detail in range(3):
        rng = np.random.default_rng(seed)
        out = Out()
        n, sides = [(16, 12), (9, 8), (5, 6)][detail]
        long = np.linspace(-3.1, 3.1, n)
        turn = np.linspace(0, 2 * math.pi, sides, endpoint=False)
        at = []
        for x in long:
            r = 0.255 - 0.020 * x
            q = np.stack([np.full(sides, x), np.cos(turn), np.sin(turn)], -1).astype(F)
            r = r * (1 + 0.16 * noise(q, 1.3, seed))
            at.append(np.stack([np.full(sides, x), np.cos(turn) * r + 0.10 * math.sin(x * 0.8), np.sin(turn) * r * 0.92 + 0.085], -1))
        at = np.array(at, F)
        normal = np.broadcast_to(np.stack([np.zeros(sides), np.cos(turn), np.sin(turn)], -1), at.shape).reshape(-1, 3)
        i, j = np.meshgrid(np.arange(n - 1), np.arange(sides), indexing="ij")
        a, b, c, d = i * sides + j, i * sides + (j + 1) % sides, (i + 1) * sides + (j + 1) % sides, (i + 1) * sides + j
        tris = np.concatenate([np.stack([a, b, c], -1).reshape(-1, 3), np.stack([a, c, d], -1).reshape(-1, 3)])
        p = at.reshape(-1, 3)
        tone = fbm(p, 1.8, 3, seed)
        color = mix((0.050, 0.036, 0.026), (0.120, 0.088, 0.062), step(-0.5, 0.5, tone))
        color = mix(color, mix((0.050, 0.075, 0.018), (0.105, 0.130, 0.032), step(-0.4, 0.5, fbm(p, 4, 2, 5))), step(-0.05, 0.45, normal[:, 2] + 0.6 * tone))
        out.add(p, normal, color, tris, layer=BARK, uv=[0.0, 0.0])
        for end in (0, -1):
            ring = at[end]
            middle = ring.mean(0)
            fan = [[0, 1 + k, 1 + (k + 1) % sides] for k in range(sides)]
            out.add(np.concatenate([[middle], ring]), [math.copysign(1, long[end]), 0, 0], np.concatenate([[(0.03, 0.02, 0.012)], np.full((sides, 3), (0.13, 0.085, 0.05))]), fan)
        for k in range([7, 3, 0][detail]):
            x, a = rng.uniform(-2.6, 2.6), rng.uniform(0.3, 2.8)
            way = np.array([rng.uniform(-0.3, 0.3), math.cos(a), math.sin(a)], F)
            stick(out, np.array([x, 0, 0.09], F) + way * 0.18, np.array([x, 0, 0.09], F) + way * rng.uniform(0.35, 0.60), 0.035, (0.095, 0.075, 0.058))
        meshes.append(out)
    return meshes


# ---------------------------------------------------------------- stone


def granite(seed, size, moss):
    """Displacement and color of dark rock in thick, rounded layers. `size` is about its height."""
    def displace(p, n):
        layer = (p[:, 2] + 0.10 * p[:, 0] + 0.10 * size * fbm(p, 0.9 / size, 2, seed + 3)) * 4.4 / size
        # Deep gaps between the layers.
        inside = np.abs(layer % 1 - 0.5) * 2
        gap = step(0.80, 1.0, inside)
        crack = np.abs(noise(p + 0.2 * size * fbm(p, 1.4 / size, 2, seed)[:, None], 1.0 / size, seed + 1))
        steep = step(0.95, 0.55, np.abs(n[:, 2]))
        return size * (0.022 * fbm(p, 2.4 / size, 4, seed) - 0.055 * gap * steep - 0.030 * step(0.045, 0.0, crack)) + 0.010 * fbm(p, 9, 3, seed + 2)

    def color(p, n, deep):
        tone = fbm(p, 2.4 / size, 4, seed)
        side = mix((0.026, 0.026, 0.025), (0.080, 0.078, 0.072), step(-0.4, 0.6, tone))
        top = mix((0.150, 0.147, 0.135), (0.270, 0.262, 0.238), step(-0.5, 0.5, tone))
        c = mix(side, top, step(0.10, 0.75, n[:, 2] + 0.25 * tone))
        # Water has left dark streaks.
        streak = noise(p * np.array([1, 1, 0.12], F), 5.5 / size, seed + 6)
        c = c * (1 - 0.55 * step(0.0, 0.5, streak) * step(0.7, 0.3, n[:, 2]))[:, None]
        c = mix(c, (0.012, 0.011, 0.010), step(0.05, 1.0, deep) * 0.80)
        lichen = step(0.35, 0.55, noise(p, 4.2, seed + 9)) * step(-0.1, 0.5, n[:, 2])
        c = mix(c, (0.240, 0.250, 0.205), lichen * 0.40)
        green = step(0.42, 0.80, n[:, 2] + 0.35 * noise(p, 2.2 / size, seed + 7)) * step(-0.30 * moss, 0.25, noise(p, 1.5 / size, seed + 8) + 0.45 * moss - 0.30)
        c = mix(c, mix((0.040, 0.062, 0.014), (0.105, 0.125, 0.032), step(-0.4, 0.5, fbm(p, 5, 2, seed + 4))), green * 0.92)
        return c * (0.55 + 0.45 * step(-0.1 * size, 0.25 * size, p[:, 2]))[:, None], np.zeros(len(p), F)

    return displace, color


def stones(name, seed, shapes, size, voxel, triangles, moss=1.0, below=-0.30):
    displace, color = granite(seed, size, moss)
    make = Sculpture.steps(name, shapes, voxel, displace, color)
    while True:
        try:
            next(make)
        except StopIteration as end:
            body = end.value
            break
    meshes = []
    for detail in range(3):
        out = Out()
        bm = body.lighter(triangles[detail])
        at, tris = arrays(bm)
        bm.free()
        keep = (at[tris][:, :, 2] > below).any(-1)
        # The same corners twice are one face to Blender.
        single = np.zeros(len(tris), bool)
        single[np.unique(np.sort(tris, 1), axis=0, return_index=True)[1]] = True
        keep &= single
        normal, c, _ = body.look(at, [4, 18, 60][detail])
        used, new = np.unique(tris[keep], return_inverse=True)
        out.add(at[used], normal[used], c[used], new.reshape(-1, 3), layer=ROCK)
        meshes.append(out)
    return meshes


def slab(at, radii, seed, faces=17):
    return Stone(at, radii, seed, faces, 0.075, k=0.05)


# Low enough to stand at: both keep to the 0.85 m that block the way.
BOULDER = [slab((0, 0, 0.42), (1.22, 1.08, 1.02), 111), slab((0.42, -0.30, 0.95), (0.78, 0.74, 0.62), 112), slab((-0.55, 0.35, 0.10), (0.72, 0.70, 0.55), 113)]
TALL_ROCK = [
    slab((0.00, 0.00, 0.45), (1.26, 1.18, 0.95), 121), slab((0.08, -0.06, 1.35), (1.16, 1.10, 0.78), 122),
    slab((-0.10, 0.08, 2.15), (1.24, 1.02, 0.72), 123), slab((0.10, 0.02, 2.90), (1.02, 0.92, 0.66), 124),
    slab((-0.05, -0.05, 3.45), (0.72, 0.74, 0.46), 125),
]
# About 15 m wide, for ground that is too steep to walk on. Split along straight joints.
block = lambda at, radii, seed, faces=13: Stone(at, radii, seed, faces, 0.03, k=0.02)
OUTCROP = [
    slab((0.0, 0.0, -2.6), (6.8, 4.2, 2.7), 130, 21),
    block((-2.8, 0.2, 0.4), (4.3, 3.5, 1.8), 131), block((2.6, -0.1, 0.2), (4.4, 3.2, 1.7), 132),
    block((-2.0, 0.4, 2.0), (3.8, 2.9, 1.25), 133), block((2.2, 0.6, 1.7), (3.3, 2.6, 1.20), 134),
    block((-0.7, 0.8, 3.3), (3.2, 2.3, 1.10), 135), block((-1.5, 1.0, 4.4), (2.1, 1.8, 0.85), 136),
    block((5.7, -1.0, 0.0), (2.0, 1.7, 1.3), 137), block((-6.3, -0.8, 0.0), (1.7, 1.6, 1.1), 138),
    block((0.4, -2.7, 0.6), (1.7, 1.2, 1.5), 139), block((3.6, -2.4, 1.4), (1.3, 1.0, 0.9), 144),
    block((-3.9, -2.5, 1.3), (1.5, 1.1, 0.9), 145), block((1.6, 0.2, 3.1), (1.1, 1.2, 0.7), 146),
    block((4.4, 0.9, 2.6), (1.0, 1.1, 0.6), 147), block((-5.0, 0.6, 2.3), (1.2, 1.3, 0.7), 148),
]
SMALL_STONES = [slab((0, 0, 0.06), (0.46, 0.38, 0.30), 141), slab((0.62, 0.22, 0.02), (0.27, 0.24, 0.19), 142), slab((-0.38, 0.50, 0.01), (0.22, 0.20, 0.16), 143)]
bite = lambda shapes, seed, at, wide: shapes + [Stone(at, wide, seed, 9, 0.05, k=0.02, cut=True)]


# ---------------------------------------------------------------- low plants


def tuft(seed, layer, cards, tall, wide, tint, spread, bow=0.30):
    """Pictures that stand up around a middle and bow outwards."""
    meshes = []
    for detail in range(3):
        out, rng = Out(), np.random.default_rng(seed)
        for i in range(cards[detail]):
            a = i * 2.39996 + rng.uniform(-0.3, 0.3)
            way, side = np.array([math.cos(a), math.sin(a), 0], F), np.array([-math.sin(a), math.cos(a), 0], F)
            high = rng.uniform(*tall)
            t = np.linspace(0, 1, [4, 3, 2][detail])[:, None]
            path = way * rng.uniform(0.0, spread) - UP * 0.04 + (way * bow * t * t + UP * (t - 0.12 * t * t)) * high
            tone = np.array(tint) * rng.uniform(0.80, 1.20)
            strip(out, path, unit(side + way * rng.uniform(-0.35, 0.35)), high * wide * [1.0, 1.12, 1.45][detail], layer, color=lambda s: np.clip(tone * (0.30 + 0.80 * s), 0, 1), normal=lambda p, up, o: unit(UP + way * 0.30 + o * 0.25), sway=lambda s: 0.11 * s * s, leaf=0.65)
        meshes.append(out)
    return meshes


# ---------------------------------------------------------------- files


def pair(name, tree, column):
    return {name: lambda: [tree.near(0), tree.near(1), far_tree(column)], name + "_stump": lambda: stump(tree.path, tree.radius, tree.seed, tree.moss, tree.roots)}


COUNTS = [2600, 520, 110]
PLANTS = {
    **pair("spruce", SPRUCE, 0),
    **pair("old_spruce", OLD_SPRUCE, 1),
    "snag": lambda: snag()[0],
    "snag_stump": lambda: snag()[1],
    "mossy_boulder": lambda: stones("mossy_boulder", 211, BOULDER, 1.5, 0.028, COUNTS),
    "tall_rock": lambda: stones("tall_rock", 221, TALL_ROCK, 3.6, 0.045, [3200, 640, 130]),
    "broken_mossy_boulder": lambda: stones("broken_mossy_boulder", 211, bite(BOULDER, 114, (0.75, -0.6, 1.35), (1.15, 1.0, 0.95)), 1.5, 0.028, COUNTS),
    "broken_tall_rock": lambda: stones("broken_tall_rock", 221, bite(TALL_ROCK, 126, (0.3, -0.3, 3.6), (1.9, 1.8, 1.7)), 3.6, 0.045, [3000, 600, 120]),
    "outcrop": lambda: stones("outcrop", 231, OUTCROP, 5.0, 0.085, [11000, 2600, 420], 1.40, -5.0),
    "sapling": saplings,
    "dry_grass": lambda: tuft(251, DRY, [7, 4, 2], (0.55, 0.95), 0.90, (0.56, 0.56, 0.50), 0.22),
    "lupine": lambda: tuft(261, LUPINE, [4, 3, 2], (0.62, 0.88), 0.80, (0.60, 0.60, 0.60), 0.16, 0.18),
    "log": lambda: log(),
    "mossy_stones": lambda: stones("mossy_stones", 241, SMALL_STONES, 0.6, 0.014, [620, 160, 44]),
}
PICTURES = {"spruce": spruce, "spruce_hang": spruce_hang, "lupine": lupine, "dry_grass": dry_grass, "spruce_far": spruce_far}


def save_picture(name, layer):
    base = os.path.join(art.TEXTURES, "foliage", name)
    art.write_png(base + "_color.png", np.concatenate([kit.to_srgb(layer["color"]), layer["rough"]], -1))
    n = layer["normal"] * 2 - 1
    n /= np.maximum(np.linalg.norm(n, axis=-1, keepdims=True), 1e-6)
    art.write_png(base + "_normal.png", n * 0.5 + 0.5)


def save_plant(name, meshes):
    """Like `plants` in unpack.py, but from what was just made."""
    title = {v: k for k, v in art.SURFACES.items()}
    kit.reset()
    objects, counts = [], []
    for detail, made in enumerate(meshes):
        rows, index = made.done()
        ob = kit.make_object(f"{name}_LOD{detail}", rows[:, :3], index.astype(np.int32))
        assert len(ob.data.loops) == index.size, f"{name}: {len(ob.data.loops)} of {index.size}"
        corners = index.ravel()
        place = np.stack([rows[:, 12], 1 - rows[:, 13]], -1)
        ob.data.uv_layers.new(name="uv").data.foreach_set("uv", place[corners].astype(F).ravel())
        wind = np.ones((len(rows), 4), F)
        wind[:, 0], wind[:, 1], wind[:, 2] = rows[:, 3], rows[:, 7], 0
        for layer, values in (("tint", np.clip(rows[:, 8:12], 0, 1)), ("wind", wind)):
            colors = ob.data.color_attributes.new(layer, "FLOAT_COLOR", "CORNER")
            colors.data.foreach_set("color", values[corners].astype(F).ravel())
        ob.data.normals_split_custom_set([tuple(n) for n in rows[corners, 4:7].tolist()])
        layers = rows[index[:, 0], 14].astype(int)
        used = sorted(set(layers.tolist()))
        for layer in used:
            material = bpy.data.materials.get(title[layer])
            if not material:
                material = art.look(title[layer].removeprefix("leaf_"), "foliage", True) if layer >= 0 else bpy.data.materials.new(title[layer])
                material.name = title[layer]
            ob.data.materials.append(material)
        ob.data.polygons.foreach_set("material_index", np.array([used.index(k) for k in layers], np.int32))
        objects.append(ob)
        counts.append(len(index))
    art.save_fbx(os.path.join(art.MODELS, "plants", name + ".fbx"), objects)
    print(f"  {name}: {counts} triangles", flush=True)


if __name__ == "__main__":
    os.makedirs(foliage.WORK, exist_ok=True)
    asked = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    # `spruce` and `dry_grass` name both a picture and a plant; `pictures` and `plants` choose.
    kinds = [k for k in asked if k in ("pictures", "plants")] or ["pictures", "plants"]
    names = [n for n in asked if n not in ("pictures", "plants")]
    unknown = [n for n in names if n not in PICTURES and n not in PLANTS]
    assert not unknown, f"nothing called {unknown}"
    missing = lambda *path: not os.path.exists(os.path.join(*path))
    if "pictures" in kinds:
        for name, make in PICTURES.items():
            if name in names or (not names and missing(art.TEXTURES, "foliage", name + "_color.png")):
                save_picture(name, make())
    if "plants" in kinds:
        for name, make in PLANTS.items():
            if name in names or (not names and missing(art.MODELS, "plants", name + ".fbx")):
                save_plant(name, make())

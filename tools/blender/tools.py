"""Axes, pickaxes, spears and hammers of wood, stone and iron.

Laid out as in the game: the handle runs along +Z here and is gripped at the origin. In the game
the player looks along +Y, and blades point to -X.
"""

import math

import numpy as np

import kit
from kit import Ball, Box, Cone, F, Shape, Stone, cells, fbm, mix, noise, ridged, step

V = lambda *a: np.array(a, float)
TIERS = ["wooden", "stone", "iron"]


class Plate(Shape):
    """A flat piece cut out along a line in the XZ plane, thinner towards an edge."""

    def __init__(self, line, thick, edge, part, k=0.002, round=0.001):
        self.line, self.thick, self.edge, self.round = np.array(line, F), thick, edge, round
        low, high = self.line.min(0), self.line.max(0)
        t = max(thick, 0.004)
        super().__init__("", part, k, False, (low[0], -t, low[1]), (high[0], t, high[1]))

    def distance(self, p):
        q = p[:, [0, 2]]
        a, b = self.line, np.roll(self.line, -1, 0)
        best, sign = np.full(len(q), 1e9, F), np.ones(len(q), F)
        for i in range(len(a)):
            e, w = b[i] - a[i], q - a[i]
            t = np.clip((w @ e) / max(float(e @ e), 1e-12), 0, 1)
            d = w - t[:, None] * e
            best = np.minimum(best, (d * d).sum(-1))
            c = np.stack([q[:, 1] >= a[i][1], q[:, 1] < b[i][1], e[0] * w[:, 1] > e[1] * w[:, 0]])
            sign = np.where(c.all(0) | (~c).all(0), -sign, sign)
        flat = sign * np.sqrt(best)
        half = np.maximum(self.thick * self.edge(q), 0.0006)
        side = np.abs(p[:, 1]) - half
        return np.maximum(flat, side * 0.96) - self.round


def curve(points, n=24):
    """A closed line through some points, without corners."""
    p = np.array(points, float)
    out = []
    for i in range(len(p)):
        a, b, c, d = p[i - 1], p[i], p[(i + 1) % len(p)], p[(i + 2) % len(p)]
        for t in np.linspace(0, 1, n, endpoint=False):
            out.append(0.5 * (2 * b + (c - a) * t + (2 * a - 5 * b + 4 * c - d) * t * t + (3 * b - a - 3 * c + d) * t**3))
    return out


def rod(path, radii, part, k=0.004):
    radii = np.interp(np.linspace(0, 1, len(path)), np.linspace(0, 1, len(radii)), radii)
    return [Cone("", path[i], path[i + 1], radii[i], radii[i + 1], part=part, k=k if i == 0 else 0.0006) for i in range(len(path) - 1)]


def handle(low, high, tier, thick):
    """A branch, a stave that was scraped smooth, or one that was turned."""
    n = 14
    z = np.linspace(low, high, n)
    crooked = [0.006, 0.0035, 0.0018][tier]
    # Straight in the hand.
    bow = crooked * np.minimum(np.abs(z) * 9, 1.0)
    path = np.stack([bow * np.sin(z * 11 + 1), bow * np.cos(z * 8), z], -1)
    path[np.abs(z) < 0.05, :2] = 0
    swell = [1.12, 1.0, 0.98, 1.0, 0.97, 0.95]
    shapes = rod(path, [thick * s for s in swell], "wood")
    shapes.append(Ball("", path[0] + V(0, 0, 0.004), V(1.32, 1.32, 1.0) * thick * [1.0, 1.05, 1.12][tier], part="wood", k=0.012))
    if tier == 0:
        # Where twigs were cut off.
        for at, a in [(0.62, 0.6), (0.36, 2.9), (0.80, 4.4)]:
            p = path[0] + (path[-1] - path[0]) * at
            way = V(math.cos(a), math.sin(a), 0.5)
            shapes.append(Cone("", p, p + way * thick * 1.25, thick * 0.55, thick * 0.42, part="wood", k=0.006))
    return shapes


def coil(low, high, radius, turns, thick=0.0040, squash=(1.0, 1.0)):
    """Cord wound around the handle."""
    n = int(turns * 14)
    t = np.linspace(0, 1, n)
    a = t * turns * 2 * math.pi
    path = np.stack([np.cos(a) * radius * squash[0], np.sin(a) * radius * squash[1], low + (high - low) * t], -1)
    return rod(path, [thick, thick], "rope", 0.0008)


def lashing(z, wide, tall, deep):
    """Cord laid crosswise over a head and its handle."""
    shapes = []
    for side in (-1, 1):
        for k in range(3):
            o = (k - 1) * 0.0072
            for y in (-deep, deep):
                shapes += rod(np.array([(-wide * side + o, y * 0.92, z - tall), (o, y * 1.12, z), (wide * side + o, y * 0.92, z + tall)]), [0.0038, 0.0038], "rope", 0.0008)
    return shapes


def ramp(low, high):
    """Full thickness at `high`, sharp at `low`, both along X."""
    return lambda q: np.clip((q[:, 0] - low) / (high - low), 0, 1) ** 0.8


def axe(tier):
    z = 0.235
    shapes = handle(-0.20, 0.30, tier, 0.0185)
    if tier == 2:
        blade = curve([(0.030, z + 0.026), (-0.035, z + 0.030), (-0.098, z + 0.066), (-0.128, z + 0.030), (-0.136, z - 0.018), (-0.118, z - 0.078), (-0.080, z - 0.052), (-0.035, z - 0.028), (0.030, z - 0.026)], 10)
        shapes += [
            Plate(blade, 0.0155, ramp(-0.139, -0.030), "metal", k=0.006),
            Box("", V(0.006, 0, z), V(0.030, 0.0265, 0.030), round=0.010, part="metal", k=0.008),
            Box("", V(0.050, 0, z), V(0.020, 0.0185, 0.0235), round=0.004, part="metal", k=0.008),
            Cone("", V(0.0, 0.0, z + 0.05), V(0.0, 0.0, z + 0.068), 0.0165, 0.0150, part="wood"),
        ]
        shapes += coil(-0.075, 0.050, 0.0195, 11, 0.0042)
    else:
        part = ["plank", "rock"][tier]
        if tier == 1:
            shapes += [
                Stone((-0.072, 0, z), (0.082, 0.0225, 0.078), 7, 26, 0.05, k=0.004, part=part),
                Stone((-0.010, 0, z), (0.070, 0.0300, 0.045), 9, 18, 0.06, k=0.010, part=part),
                Stone((0.048, 0, z), (0.034, 0.0260, 0.036), 5, 14, 0.06, k=0.010, part=part),
            ]
        else:
            blade = curve([(0.052, z + 0.028), (-0.030, z + 0.032), (-0.112, z + 0.058), (-0.126, z), (-0.108, z - 0.062), (-0.030, z - 0.030), (0.052, z - 0.028)], 8)
            shapes.append(Plate(blade, 0.024, ramp(-0.132, -0.005), part, k=0.006, round=0.002))
        shapes += lashing(z, 0.031, 0.047, 0.029)
        shapes += coil(z - 0.095, z - 0.050, 0.0215, 6)
    return shapes


def pickaxe(tier):
    z = 0.250
    shapes = handle(-0.20, 0.31, tier, 0.0180)
    part = ["plank", "rock", "metal"][tier]
    for side in (-1, 1):
        long = 0.215 if side < 0 else 0.185
        path = np.array([(side * long * t, 0, z + 0.010 - 0.060 * t**1.8) for t in np.linspace(0.05, 1, 18)])
        if tier == 2:
            tall = 0.0215 * (1 - np.linspace(0, 1, 18) ** 1.3) + 0.0022
            line = [(q[0], q[2] + h) for q, h in zip(path, tall)] + [(q[0], q[2] - h) for q, h in zip(path[::-1], tall[::-1])]
            shapes.append(Plate(line, 0.0175, lambda q, long=long: np.clip(1.04 - np.abs(q[:, 0]) / long, 0.10, 1) ** 0.8, part, k=0.010, round=0.0016))
        else:
            shapes += rod(path, [[0.024, 0.021, 0.014, 0.004], [0.029, 0.026, 0.018, 0.005]][tier], part, 0.008)
    if tier == 2:
        shapes += [Box("", V(0, 0, z), V(0.029, 0.0265, 0.029), round=0.007, part=part, k=0.008)]
        shapes += [Box("", V(0, 0, z - 0.040), V(0.0225, 0.0225, 0.016), round=0.005, part=part, k=0.006)]
        shapes += coil(-0.075, 0.050, 0.0190, 11, 0.0042)
    else:
        shapes += [Ball("", V(0, 0, z), V(0.050, 0.030, 0.032), part=part, k=0.012)]
        shapes += lashing(z, 0.028, 0.042, 0.032)
        shapes += coil(z - 0.090, z - 0.047, 0.0210, 6)
    return shapes


def hammer(tier):
    z = 0.225
    shapes = handle(-0.18, 0.27, tier, 0.0170)
    if tier == 2:
        shapes += [
            Box("", V(0, 0, z), V(0.029, 0.0245, 0.0245), round=0.006, part="metal", k=0.008),
            Cone("", V(-0.025, 0, z), V(-0.070, 0, z), 0.0190, 0.0175, part="metal", k=0.008),
            Cone("", V(-0.072, 0, z), V(-0.090, 0, z), 0.0240, 0.0240, part="metal", k=0.004),
            Box("", V(-0.122, 0, z), V(0.012, 0.05, 0.05), round=0.001, part="metal", k=0.001, cut=True),
        ]
        for y in (-1, 1):
            path = np.array([(0.025 + 0.088 * t, y * (0.008 + 0.010 * t), z + 0.008 - 0.052 * t * t) for t in np.linspace(0, 1, 8)])
            shapes += rod(path, [0.0150, 0.0110, 0.0045], "metal", 0.006)
        shapes += coil(-0.070, 0.045, 0.0180, 10, 0.0042)
    elif tier == 1:
        shapes += [Stone((-0.012, 0, z), (0.100, 0.0430, 0.046), 15, 22, 0.05, k=0.004, part="rock")]
        shapes += lashing(z, 0.040, 0.050, 0.041)
        shapes += coil(z - 0.100, z - 0.055, 0.0200, 6)
    else:
        shapes += [Cone("", V(-0.062, 0, z), V(0.062, 0, z), 0.040, 0.040, part="plank", k=0.004)]
        for x in (-0.115, 0.115):
            shapes.append(Box("", V(x, 0, z), V(0.030, 0.06, 0.06), round=0.001, part="plank", k=0.006, cut=True))
        for x in (-0.048, 0.044):
            a = np.linspace(0, 2 * math.pi, 26)
            shapes += rod(np.stack([np.full(26, x), np.cos(a) * 0.041, z + np.sin(a) * 0.041], -1), [0.0045, 0.0045], "rope", 0.0008)
    return shapes


def spear(tier):
    shapes = handle(-0.75, 0.72 if tier else 0.80, tier, 0.0158)
    if tier == 0:
        # The end of the shaft itself, hardened in the fire.
        shapes.append(Cone("", V(0, 0, 0.78), V(0, 0, 0.965), 0.0155, 0.0018, part="plank", k=0.006))
    elif tier == 1:
        shapes += [
            Stone((0, 0, 0.850), (0.041, 0.0125, 0.135), 25, 26, 0.045, k=0.003, part="rock"),
            Stone((0, 0, 0.735), (0.022, 0.0140, 0.050), 26, 12, 0.05, k=0.006, part="rock"),
        ]
    else:
        line = curve([(0.012, 0.735), (0.036, 0.800), (0.027, 0.890), (0.0, 0.985), (-0.027, 0.890), (-0.036, 0.800), (-0.012, 0.735)], 10)
        shapes += [
            Plate(line, 0.0075, lambda q: np.clip(1 - np.abs(q[:, 0]) / 0.040, 0.05, 1), "metal", k=0.004),
            Cone("", V(0, 0, 0.66), V(0, 0, 0.760), 0.0185, 0.0105, part="metal", k=0.008),
            Cone("", V(0, 0, 0.740), V(0, 0, 0.930), 0.0068, 0.0022, part="metal", k=0.006),
        ]
    shapes += coil(0.590, 0.690 if tier < 2 else 0.655, 0.0178, 13 if tier < 2 else 8, 0.0040)
    shapes += coil(-0.09, 0.07, 0.0166, 16, 0.0036)
    return shapes


def tool(kind, tier):
    shapes = kind(tier)
    name = f"{TIERS[tier]}_{kind.__name__}"
    seed = tier * 10 + len(name)

    def sculpt(p, n, part):
        wood, plank, rock, metal, rope = (part[k] for k in ("wood", "plank", "rock", "metal", "rope"))
        long = p * np.array([1, 1, 0.12], F)
        grain = ridged(long, 160, 2, 3) - 0.5
        bark = fbm(long, 55, 3, seed)
        carved = np.abs(noise(p * np.array([1, 1, 0.4], F), 42, seed + 2))
        # Flakes struck off the edge of a stone, one next to the other.
        near, second = cells(p * np.array([1, 0.5, 1], F), 62, seed + 3)
        flake = np.minimum(near, 0.7) ** 2
        hammered = noise(p, 95, seed + 5) + 0.5 * noise(p, 190, seed + 6)
        turn = np.arctan2(p[:, 1], p[:, 0])
        strands = np.sin(turn * 9 + p[:, 2] * 1500)
        return (
            wood * (0.0005 * grain + [0.0016, 0.0007, 0.0003][tier] * bark - [0.0010, 0.0008, 0.0002][tier] * carved)
            + plank * (0.0006 * grain - 0.0016 * carved)
            + rock * (0.0030 * flake - 0.0007 + 0.0005 * fbm(p, 120, 2, seed + 7))
            + metal * 0.00042 * hammered
            + rope * 0.0005 * strands
        )

    def color(p, n, deep, part):
        long = p * np.array([1, 1, 0.10], F)
        fibre = fbm(long, 60, 4, seed + 11)
        fine = noise(long, 240, seed + 12)
        dark, pale = [((0.150, 0.085, 0.042), (0.36, 0.225, 0.120)), ((0.21, 0.120, 0.058), (0.46, 0.295, 0.150)), ((0.150, 0.070, 0.032), (0.34, 0.175, 0.080))][tier]
        wood = mix(dark, pale, step(-0.5, 0.6, fibre + 0.35 * fine))
        # Dark from sweat where it is held.
        held = step(0.13, 0.02, np.abs(p[:, 2]))
        wood = mix(wood, wood * np.array([0.52, 0.46, 0.42]), held * 0.8)
        wood = mix(wood, (0.028, 0.017, 0.010), step(0.1, 0.9, deep) * 0.85)
        plank = mix((0.34, 0.200, 0.095), (0.60, 0.42, 0.22), step(-0.5, 0.6, fibre + 0.3 * fine))
        # Charred towards the edge, which makes it hard.
        edge = step(-0.070, -0.125, p[:, 0]) if kind is axe else step(0.13, 0.20, np.abs(p[:, 0])) if kind is pickaxe else step(0.80, 0.95, p[:, 2]) if kind is spear else np.zeros(len(p), F)
        plank = mix(plank, (0.030, 0.022, 0.017), edge * step(-0.6, 0.3, fbm(p, 40, 3, seed + 13) + edge - 0.3) * 0.92)
        plank = mix(plank, (0.035, 0.020, 0.010), step(0.1, 0.9, deep) * 0.8)
        tone = fbm(p, 20, 4, seed + 14)
        rock = mix((0.105, 0.110, 0.118), (0.31, 0.315, 0.31), step(-0.5, 0.55, tone))
        rock = mix(rock, (0.40, 0.30, 0.19), step(0.25, 0.6, noise(p, 14, seed + 15)) * 0.45)
        rock = mix(rock, (0.68, 0.68, 0.65), step(0.12, 1.0, -deep) * 0.75)
        rock = mix(rock, (0.035, 0.035, 0.038), step(0.1, 1.0, deep) * 0.7)
        scratch = np.abs(noise(p * np.array([0.10, 1, 1.0], F), 420, seed + 16))
        steel = mix((0.27, 0.275, 0.29), (0.50, 0.51, 0.53), step(-0.5, 0.6, fbm(p, 32, 3, seed + 17)))
        # Black from the forge, and bright where it was ground.
        blade = step(-0.080, -0.112, p[:, 0]) if kind is axe else step(0.10, 0.19, np.abs(p[:, 0])) if kind is pickaxe else step(0.012, 0.030, np.abs(p[:, 0])) * step(0.74, 0.79, p[:, 2]) if kind is spear else step(-0.082, -0.090, p[:, 0])
        forged = step(-0.45, 0.35, fbm(p, 26, 4, seed + 18)) * (1 - blade)
        steel = mix(steel, (0.075, 0.072, 0.074), forged * 0.80)
        steel = mix(steel, (0.72, 0.73, 0.75), blade * (0.55 + 0.35 * step(0.15, 0.0, scratch)))
        rust = step(0.32, 0.62, fbm(p, 38, 4, seed + 19) + 0.25 * np.clip(deep, 0, 1)) * (1 - 0.85 * blade)
        steel = mix(steel, (0.215, 0.080, 0.030), rust * 0.85)
        steel = mix(steel, (0.62, 0.63, 0.65), step(0.25, 1.1, -deep) * 0.6)
        cord = mix((0.175, 0.115, 0.055), (0.46, 0.34, 0.19), step(-0.5, 0.6, fbm(p, 90, 3, seed + 20)))
        if tier == 2:
            # Leather instead of cord.
            cord = mix((0.050, 0.026, 0.014), (0.145, 0.075, 0.038), step(-0.5, 0.6, fbm(p, 60, 3, seed + 20)))
        cord = mix(cord, (0.030, 0.018, 0.010), step(0.0, 0.9, deep) * 0.9)
        out = np.zeros((len(p), 3), F)
        for name_, c in [("wood", wood), ("plank", plank), ("rock", rock), ("metal", steel), ("rope", cord)]:
            out = out + c * part[name_][:, None]
        # The game takes anything smoother than this for bare metal; see figure.wgsl.
        shiny = np.clip(0.24 + 0.16 * step(0.0, 0.25, scratch) + 0.20 * forged + 0.45 * rust, 0.16, 0.95)
        rough = part["wood"] * (0.74 - 0.12 * held) + part["plank"] * 0.80 + part["rock"] * 0.62 + part["metal"] * shiny + part["rope"] * [0.9, 0.9, 0.62][tier]
        return out, rough

    return dict(name=name, shapes=shapes, voxel=0.0013 if kind is spear else 0.0010, sculpt=sculpt, color=color, triangles=2600, reach=0.004, eye=((0, 0, 0), 0.0))


# In the order of the variants in figures.rs.
ALL = [(kind, tier) for kind in (axe, pickaxe, spear, hammer) for tier in range(3)]

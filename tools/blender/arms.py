"""The weapons that come in one kind only, and what lies in the wreckage of the ship:
`blender --background --python tools/blender/arms.py -- name ...`.

Writes FBX and PNG files to art/, over whatever was changed there by hand, so it does nothing
without names. `cook.py -- skins name ...` brings them into the game.

The game now has models from sketchfab.py in their place; these are kept as the way back.

Laid out like tools.py: the handle runs along +Z and is gripped at the origin, blades point to -X,
and the player looks along +Y.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

import art
import build
import kit
from kit import Ball, Box, Cone, F, Shape, Stone, fbm, mix, noise, ridged, step
from tools import Plate, coil, curve, rod

V = lambda *a: np.array(a, float)


class Turned(Shape):
    """Something round around the Z axis, as thick as `radii` at the heights `at`."""

    def __init__(self, at, radii, part, k=0.002, round=0.004):
        self.at, self.radii, self.round = np.array(at, F), np.array(radii, F), round
        r = float(max(radii))
        super().__init__("", part, k, False, (-r, -r, at[0]), (r, r, at[-1]))

    def distance(self, p):
        r = np.interp(p[:, 2], self.at, self.radii) - self.round
        side = np.hypot(p[:, 0], p[:, 1]) - r
        middle, half = (self.at[0] + self.at[-1]) / 2, (self.at[-1] - self.at[0]) / 2 - self.round
        over = np.abs(p[:, 2] - middle) - half
        outside = np.hypot(np.maximum(side, 0), np.maximum(over, 0))
        return outside + np.minimum(np.maximum(side, over), 0) - self.round


def single_edge(blunt, sharp):
    """Full thickness at the back, and sharp towards -X."""
    return lambda q: np.clip((q[:, 0] - sharp(q[:, 1])) / (blunt - sharp(q[:, 1])), 0.02, 1) ** 0.9


def knife():
    edge = lambda z: -0.021 + 0.030 * np.clip((z - 0.15) / 0.09, 0, 1) ** 2
    back = [(0.012, 0.055), (0.013, 0.150), (0.011, 0.195), (0.004, 0.225), (-0.002, 0.238)]
    belly = [(-0.010, 0.222), (-0.018, 0.190), (-0.021, 0.150), (-0.021, 0.075), (-0.012, 0.055)]
    shapes = [
        Plate(back + belly, 0.0036, single_edge(0.012, edge), "metal", k=0.001),
        Box("", V(-0.002, 0, 0.060), V(0.030, 0.0085, 0.0055), round=0.004, part="metal", k=0.003),
        Ball("", V(0, 0, -0.064), V(0.019, 0.015, 0.011), part="metal", k=0.003),
    ]
    shapes += rod(np.array([(0, 0, -0.060), (0.002, 0, -0.03), (0, 0, 0.01), (0, 0, 0.056)]), [0.0135, 0.0160, 0.0150, 0.0135], "wood", 0.003)
    shapes += coil(-0.050, 0.048, 0.0155, 12, 0.0036)
    return dict(shapes=shapes, voxel=0.0008, triangles=2400, bright=lambda p: step(-0.006, -0.018, p[:, 0]) * step(0.066, 0.078, p[:, 2]))


def club():
    n = 16
    z = np.linspace(-0.20, 0.46, n)
    path = np.stack([0.004 * np.sin(z * 9), 0.004 * np.cos(z * 7), z], -1)
    path[np.abs(z) < 0.06, :2] = 0
    shapes = rod(path, [0.0175, 0.0165, 0.0165, 0.019, 0.026, 0.034, 0.040, 0.042, 0.037], "wood")
    shapes.append(Ball("", V(0, 0, -0.205), V(0.024, 0.024, 0.016), part="wood", k=0.010))
    # Ship's nails, driven through from every side.
    for i in range(13):
        high, a = 0.275 + 0.0145 * i, i * 2.4
        r = np.interp(high, z, np.interp(np.linspace(0, 1, n), np.linspace(0, 1, 9), [0.0175, 0.0165, 0.0165, 0.019, 0.026, 0.034, 0.040, 0.042, 0.037]))
        way = V(math.cos(a), math.sin(a), 0.14 * math.sin(i * 1.7))
        foot = V(0, 0, high)
        shapes.append(Cone("", foot + way * r * 0.7, foot + way * (r + 0.036), 0.0052, 0.0016, part="metal", k=0.001))
    for high in (0.262, 0.462):
        r = 0.0395 if high < 0.3 else 0.0400
        shapes.append(Turned([high - 0.009, high + 0.009], [r, r], "metal", round=0.002))
    shapes += coil(-0.085, 0.085, 0.0178, 17, 0.0040)
    return dict(shapes=shapes, voxel=0.0011, triangles=3000, bright=lambda p: step(0.050, 0.066, np.hypot(p[:, 0], p[:, 1])))


def machete():
    edge = lambda z: np.interp(z, [0.07, 0.20, 0.36, 0.45, 0.50], [-0.020, -0.026, -0.043, -0.040, -0.010])
    line = [(0.016, 0.062), (0.018, 0.20), (0.020, 0.36), (0.021, 0.470), (0.014, 0.498)]
    line += [(-0.010, 0.500), (-0.032, 0.475), (-0.042, 0.430), (-0.043, 0.360), (-0.034, 0.270), (-0.026, 0.190), (-0.020, 0.090), (-0.014, 0.062)]
    shapes = [Plate(line, 0.0034, single_edge(0.016, edge), "metal", k=0.001)]
    shapes += rod(np.array([(0.004, 0, -0.070), (0.001, 0, -0.035), (0.0, 0, 0.0), (-0.001, 0, 0.035), (0, 0, 0.070)]), [0.0190, 0.0155, 0.0172, 0.0150, 0.0165], "wood", 0.006)
    shapes.append(Ball("", V(-0.008, 0, -0.072), V(0.021, 0.0145, 0.014), part="wood", k=0.010))
    for high in (-0.040, 0.005, 0.046):
        shapes.append(Cone("", V(0, -0.0180, high), V(0, 0.0180, high), 0.0042, 0.0042, part="gold", k=0.0006))
    return dict(shapes=shapes, voxel=0.0010, triangles=2400, bright=lambda p: step(0.012, 0.0, p[:, 0] - edge(p[:, 2])) * step(0.075, 0.09, p[:, 2]))


def cutlass():
    bend = lambda z: 0.055 * (np.maximum(z - 0.06, 0) / 0.60) ** 2
    z = np.linspace(0.055, 0.60, 14)
    back = [(0.016 + bend(h), h) for h in z] + [(0.016 + bend(0.64), 0.640), (0.066, 0.682)]
    belly = [(-0.017 + bend(h) - 0.008 * math.sin((h - 0.055) / 0.545 * math.pi), h) for h in z[::-1]]
    edge = lambda h: -0.018 + bend(h) - 0.007
    shapes = [
        Plate(back + belly, 0.0046, single_edge(0.016, edge), "metal", k=0.001),
        # The shell over the hand, and the bow in front of the knuckles.
        Ball("", V(-0.006, 0, 0.052), V(0.058, 0.046, 0.015), part="gold", k=0.002),
        Ball("", V(-0.006, 0, 0.036), V(0.053, 0.041, 0.017), part="gold", k=0.002, cut=True),
        Ball("", V(0.0, 0, -0.072), V(0.021, 0.021, 0.018), part="gold", k=0.004),
    ]
    guard = curve([(-0.052, 0.046), (-0.066, 0.005), (-0.052, -0.050), (-0.010, -0.074)], 10)[:30]
    shapes += rod(np.array([(x, 0, h) for x, h in guard]), [0.0060, 0.0070, 0.0050], "gold", 0.003)
    shapes += rod(np.array([(0.002, 0, -0.062), (0.0, 0, -0.02), (0, 0, 0.045)]), [0.0140, 0.0165, 0.0140], "wood", 0.003)
    shapes += coil(-0.056, 0.036, 0.0160, 11, 0.0038)
    return dict(shapes=shapes, voxel=0.0012, triangles=3200, bright=lambda p: step(0.016, 0.003, p[:, 0] - edge(p[:, 2])) * step(0.07, 0.085, p[:, 2]))


def bow():
    n = 33
    z = np.linspace(-0.70, 0.70, n)
    # Bent towards the player, and the tips away again.
    t = np.abs(z) / 0.70
    y = -0.185 * t**1.9 + 0.030 * np.clip((t - 0.82) / 0.18, 0, 1) ** 2
    path = np.stack([0.003 * np.sin(z * 6), y, z], -1)
    path[np.abs(z) < 0.08, 0] = 0
    shapes = rod(path, [0.0062, 0.0090, 0.0118, 0.0135, 0.0165, 0.0135, 0.0118, 0.0090, 0.0062], "wood")
    # The game draws the string, because it moves; see `string` in shapes/hands.rs.
    shapes += coil(-0.075, 0.065, 0.0165, 15, 0.0036)
    for side in (-1, 1):
        for high in (0.30, 0.62):
            at = V(0, np.interp(high, z, y), side * high)
            shapes += [Cone("", at + V(0, 0, -0.012), at + V(0, 0, 0.012), 0.0130 - 0.007 * (high > 0.5), 0.0130 - 0.007 * (high > 0.5), part="rope", k=0.001)]
    return dict(shapes=shapes, voxel=0.0016, triangles=3000, bright=lambda p: np.zeros(len(p), F))


def arrow():
    path = np.array([(0, h, 0) for h in np.linspace(0, 0.70, 12)], float)
    shapes = rod(path, [0.0050, 0.0046, 0.0046], "wood", 0.001)
    shapes.append(Stone((0, 0.735, 0), (0.0055, 0.045, 0.0165), 12, 18, 0.05, k=0.002, part="rock"))
    shapes += [Cone("", V(0, 0.672, 0), V(0, 0.705, 0), 0.0070, 0.0062, part="rope", k=0.001), Cone("", V(0, 0.020, 0), V(0, 0.030, 0), 0.0060, 0.0060, part="rope", k=0.001)]

    class Feather(Shape):
        def __init__(self, a):
            self.way = V(math.cos(a), 0, math.sin(a)).astype(F)
            self.flat = V(-math.sin(a), 0, math.cos(a)).astype(F)
            super().__init__("", "cloth", 0.0008, False, (-0.022, 0.025, -0.022), (0.022, 0.150, 0.022))

        def distance(self, p):
            out, side = p @ self.way, np.abs(p @ self.flat) - 0.0012
            t = np.clip((p[:, 1] - 0.030) / 0.115, 0, 1)
            tall = 0.005 + 0.0155 * np.clip(t * 7, 0, 1) * (1 - t) ** 0.45
            along = np.maximum(0.030 - p[:, 1], p[:, 1] - 0.145)
            return np.maximum.reduce([out - tall, -out, side, along])

    shapes += [Feather(math.pi / 2 + i * 2 * math.pi / 3) for i in range(3)]
    return dict(shapes=shapes, voxel=0.0009, triangles=1400, bright=lambda p: np.zeros(len(p), F))


def barrel():
    high = np.linspace(0, 0.62, 15)
    round_ = lambda h: 0.196 + 0.052 * np.sin(np.clip(h / 0.62, 0, 1) * math.pi) ** 0.9
    shapes = [Turned(high, round_(high), "plank", k=0.004, round=0.006)]
    for h, tall in [(0.045, 0.019), (0.165, 0.016), (0.455, 0.016), (0.575, 0.019)]:
        shapes.append(Turned([h - tall, h + tall], [round_(h - tall) + 0.005, round_(h + tall) + 0.005], "metal", k=0.0015, round=0.002))
    for h in (-0.002, 0.622):
        # The heads lie deeper than the ends of the staves.
        shapes.append(Cut([h - 0.020, h + 0.020], 0.178))
    shapes.append(Cone("", V(0, -0.244, 0.31), V(0, -0.268, 0.31), 0.021, 0.018, part="wood", k=0.002))
    return dict(shapes=shapes, voxel=0.0042, triangles=2200, staves=18, bright=lambda p: np.zeros(len(p), F))


class Cut(Turned):
    def __init__(self, at, radius):
        super().__init__(at, [radius, radius], "plank", k=0.004, round=0.003)
        self.cut = True


class Lid(Shape):
    """Half a round along X on top of the chest."""

    def __init__(self, half, radius, part, grow=0.0, wide=None, at=0.0):
        self.half, self.radius, self.at = (wide or half) , radius + grow, at
        super().__init__("", part, 0.002, False, (at - self.half, -self.radius, 0.262), (at + self.half, self.radius, 0.27 + self.radius))

    def distance(self, p):
        squash = np.hypot(p[:, 1], (p[:, 2] - 0.272) * 1.45) - self.radius
        return np.maximum.reduce([squash * 0.8, np.abs(p[:, 0] - self.at) - self.half, 0.268 - p[:, 2]]) - 0.002


def chest():
    shapes = [Box("", V(0, 0, 0.130), V(0.330, 0.205, 0.130), round=0.008, part="plank", k=0.003), Lid(0.330, 0.203, "plank")]
    for x in (-0.300, -0.110, 0.110, 0.300):
        shapes.append(Box("", V(x, 0, 0.130), V(0.022, 0.2105, 0.1335), round=0.003, part="metal", k=0.001))
        shapes.append(Lid(0.022, 0.203, "metal", 0.0075, 0.022, x))
    for h in (0.016, 0.248):
        shapes.append(Box("", V(0, 0, h), V(0.336, 0.2110, 0.014), round=0.003, part="metal", k=0.001))
    shapes += [
        Box("", V(0, -0.216, 0.235), V(0.042, 0.010, 0.046), round=0.005, part="gold", k=0.001),
        Ball("", V(0, -0.228, 0.228), V(0.009, 0.012, 0.012), part="gold", k=0.001, cut=True),
    ]
    for side in (-1, 1):
        a = np.linspace(0, math.pi, 12)
        ring = np.stack([np.full(12, side * 0.352), np.cos(a) * 0.055, 0.170 - np.sin(a) * 0.050], -1)
        shapes += rod(ring, [0.0085, 0.0085], "metal", 0.002)
    return dict(shapes=shapes, voxel=0.0044, triangles=3200, boards=0.087, bright=lambda p: np.zeros(len(p), F))


DARK = {"knife": (0.10, 0.05, 0.025), "club": (0.16, 0.095, 0.05), "machete": (0.13, 0.06, 0.028), "cutlass": (0.05, 0.028, 0.018), "bow": (0.17, 0.085, 0.035), "arrow": (0.26, 0.17, 0.09), "barrel": (0.10, 0.055, 0.026), "chest": (0.085, 0.045, 0.022)}


def whole(make):
    """What `build.sculpt` needs: the shapes with their relief and colors."""
    name, c = make.__name__, make()
    seed = 60 + len(name) * 3
    large = name in ("barrel", "chest")

    def seams(p):
        """Gaps between boards: 1 in the middle of one."""
        if name == "barrel":
            a = np.arctan2(p[:, 1], p[:, 0]) / (2 * math.pi) * c["staves"]
            end = step(0.170, 0.160, np.hypot(p[:, 0], p[:, 1]))
            side = np.abs(a - np.round(a)) * 2 * math.pi * 0.23 / c["staves"]
            flat = p[:, 0] / 0.075
            lid = np.abs(flat - np.round(flat)) * 0.075
            return np.where(end > 0.5, step(0.0050, 0.0018, lid), step(0.0052, 0.0018, side)), np.where(end > 0.5, np.round(flat) + 40, np.round(a + 100))
        if name == "chest":
            up = np.where(p[:, 2] < 0.262, p[:, 2], 0.262 + np.arctan2(p[:, 1], p[:, 2] - 0.19) * 0.2 + 1)
            row = up / c["boards"]
            return step(0.0048, 0.0016, np.abs(row - np.round(row)) * c["boards"]), np.floor(row)
        return np.zeros(len(p), F), np.zeros(len(p), F)

    along = np.array([1, 1, 0.10], F) if name not in ("arrow", "chest") else np.array([1, 0.10, 1], F) if name == "arrow" else np.array([0.10, 1, 1], F)
    size = 0.16 if large else 1.0

    def sculpt(p, n, part):
        g = ridged(p * along, 160 * size, 2, 3) - 0.5
        rough = fbm(p * along, 55 * size, 3, seed)
        hammered = noise(p, 95 * (0.4 if large else 1), seed + 5) + 0.5 * noise(p, 190 * (0.4 if large else 1), seed + 6)
        turned = np.sin(np.arctan2(p[:, 1], p[:, 0]) * 9 + p[:, 2] * 1500)
        scale = 3.0 if large else 1.0
        return (
            (part["wood"] + part["plank"]) * scale * (0.0005 * g + 0.0007 * rough)
            - part["plank"] * seams(p)[0] * 0.007
            + part["metal"] * scale * 0.00036 * hammered
            + part["gold"] * 0.0003 * hammered
            + part["rope"] * 0.0005 * turned
            + part["rock"] * 0.0012 * fbm(p, 120, 2, seed + 7)
        )

    def color(p, n, deep, part):
        gap, board = seams(p)
        fibre = fbm(p * along, 60 * size, 4, seed + 11) + 0.35 * noise(p * along, 240 * size, seed + 12)
        dark = np.array(DARK[name], F)
        wood = mix(dark, dark * 2.7, step(-0.55, 0.65, fibre))
        # Every board comes from another tree.
        tone = np.sin(board * 12.9898) * 43758.5453
        wood = wood * (0.78 + 0.42 * (tone - np.floor(tone)))[:, None]
        wood = mix(wood, (0.20, 0.185, 0.165), step(0.0, 0.7, fbm(p * along, 9 if large else 30, 3, seed + 4)) * (0.45 if large else 0.15))
        wood = mix(wood, (0.016, 0.010, 0.007), np.maximum(step(0.1, 0.9, deep) * 0.85, gap * 0.9))
        bright = c["bright"](p).astype(F)
        scratch = np.abs(noise(p * np.array([1, 1, 0.12], F), 420, seed + 16))
        steel = mix((0.20, 0.20, 0.21), (0.44, 0.45, 0.47), step(-0.5, 0.6, fbm(p, 12 if large else 32, 3, seed + 17)))
        if large or name == "club":
            steel = steel * 0.42
        steel = mix(steel, (0.74, 0.75, 0.77), bright * (0.60 + 0.35 * step(0.15, 0.0, scratch)))
        rust = step(0.18, 0.60, fbm(p, 10 if large else 38, 4, seed + 19) + 0.25 * np.clip(deep, 0, 1)) * (1 - 0.85 * bright)
        steel = mix(steel, (0.205, 0.078, 0.030), rust * 0.85)
        steel = mix(steel, (0.60, 0.61, 0.63), step(0.25, 1.1, -deep) * 0.5)
        brass = mix((0.34, 0.20, 0.060), (0.72, 0.50, 0.19), step(-0.5, 0.5, fbm(p, 36, 3, seed + 21)))
        brass = mix(brass, (0.085, 0.085, 0.050), step(0.0, 0.8, deep) * 0.8)
        leather = mix((0.055, 0.028, 0.015), (0.165, 0.085, 0.042), step(-0.5, 0.6, fbm(p, 60, 3, seed + 20)))
        leather = mix(leather, (0.016, 0.010, 0.007), step(0.0, 0.9, deep) * 0.9)
        pale = mix((0.38, 0.35, 0.29), (0.74, 0.71, 0.64), step(-0.4, 0.6, noise(p * np.array([1, 3, 1], F), 90, seed + 22)))
        if name == "arrow":
            pale = mix(pale, (0.10, 0.085, 0.075), step(0.105, 0.120, p[:, 1]))
        rock = mix((0.055, 0.058, 0.065), (0.23, 0.235, 0.24), step(-0.5, 0.55, fbm(p, 60, 4, seed + 14)))
        out = np.zeros((len(p), 3), F)
        for key, paint in [("wood", wood), ("plank", wood), ("metal", steel), ("gold", brass), ("rope", leather), ("cloth", pale), ("rock", rock)]:
            out = out + paint * part[key][:, None]
        shiny = np.clip(0.30 + 0.45 * rust - 0.08 * bright + 0.14 * step(0.0, 0.25, scratch), 0.17, 0.95)
        rough = part["wood"] * (0.52 if name in ("machete", "bow") else 0.72) + part["plank"] * 0.82 + part["metal"] * shiny + part["gold"] * 0.34
        return out, rough + part["rope"] * 0.62 + part["cloth"] * 0.85 + part["rock"] * 0.45

    return dict(name=name, sculpt=sculpt, color=color, reach=0.014 if large else 0.004, eye=((0, 0, 0), 0.0), **{k: c[k] for k in ("shapes", "voxel", "triangles")})


ALL = [knife, club, machete, cutlass, bow, arrow, barrel, chest]

if __name__ == "__main__":
    asked = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    for make in ALL:
        name = make.__name__
        if name not in asked:
            continue
        kit.reset()
        c = whole(make)
        high = build.sculpt(c)
        low = kit.lighter(high, c["triangles"])
        baked = build.shaded(kit.bake(high, low, build.SIZE // 2, c["reach"]))
        path = os.path.join(art.TEXTURES, "skins", name)
        for key in ("color", "rough", "normal"):
            pixels = np.asarray(baked[key], np.float32)
            art.write_png(f"{path}_{key}.png", kit.to_srgb(pixels[..., :3]) if key == "color" else pixels[..., :1] if key == "rough" else pixels[..., :3])
        low.name = low.data.name = name
        low.data.materials.clear()
        low.data.materials.append(art.look(name, "skins"))
        art.save_fbx(os.path.join(art.folder(name), name + ".fbx"), [low])
        print(f"  {name}: {len(low.data.polygons)} polygons", flush=True)

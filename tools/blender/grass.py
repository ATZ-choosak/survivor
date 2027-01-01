"""Grass as real blades instead of pictures of some:
`blender --background --python-exit-code 1 --python tools/blender/grass.py -- name ...`

Names are `turf`, `grass` and `dry_grass`. Writes their FBX files in art/models/plants over the
ones that are there, so it does nothing without names. `cook.py -- plants` brings them into the
game.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

from flora import PLAIN, TURF, UP, Out
from forest import save_plant
from kit import F, mix, unit


def blade(out, foot, turn, tall, half, lean, paint, rows, *, layer, sway, leaf=0.6, twist=0.0):
    """One leaf that leans over under its own weight. `rows` are the heights at which it has two
    edges, and it ends in a point. Its edges look away from each other, so that it seems folded
    along the middle."""
    way, side = np.array([math.cos(turn), math.sin(turn), 0], F), np.array([-math.sin(turn), math.cos(turn), 0], F)
    points, normals, tones, lift = [], [], [], []
    for t in [*rows, 1.0]:
        at = foot + (UP * (t - 0.42 * lean * t * t) + way * lean * (0.25 * t + 0.75 * t * t)) * tall
        across = unit(side * math.cos(twist * t) + way * math.sin(twist * t))
        # Widest a little above the ground.
        wide = half * (0.72 + 0.9 * t - 1.55 * t * t) if t < 1 else 0.0
        for s in (-1, 1) if t < 1 else (0,):
            points.append(at + across * s * wide)
            normals.append(unit(UP * 0.85 + way * (0.15 - 0.35 * t) + across * s * 0.55))
            tones.append(paint(t))
            lift.append(sway * t * t)
    n = len(rows)
    tris = [q for i in range(n - 1) for q in ([2 * i, 2 * i + 1, 2 * i + 3], [2 * i, 2 * i + 3, 2 * i + 2])] + [[2 * n - 2, 2 * n - 1, 2 * n]]
    out.add(np.array(points), np.array(normals), np.clip(np.array(tones), 0, 1), tris, layer=layer, sway=np.array(lift, F)[:, None], leaf=leaf)


def ear(out, foot, turn, tall, lean, paint, *, sway, fine):
    """A stalk with an ear of seeds at its end."""
    way, side = np.array([math.cos(turn), math.sin(turn), 0], F), np.array([-math.sin(turn), math.cos(turn), 0], F)
    at = lambda t: foot + (UP * (t - 0.20 * lean * t * t) + way * lean * t * t) * tall
    blade(out, foot, turn, tall, 0.0021, lean * 0.95, lambda t: paint(t) * 0.9, [0.0, 0.6], layer=PLAIN, sway=sway)
    for k in range(5 if fine else 2):
        # Spindles that stand off to both sides, the smaller the higher.
        t = 0.74 + 0.055 * k if fine else 0.76 + 0.11 * k
        s = -1 if k % 2 else 1
        size = (0.030 - 0.0036 * k) * tall / 0.8 * (1.0 if fine else 1.6)
        root, tip = at(t), at(t + 0.075) + (side * s + way * 0.3) * size * 0.75
        flank = unit(np.cross(tip - root, UP * 0.3 + side)) * size * 0.23
        middle = (root + tip) / 2
        tones = [paint(0.8), paint(1.0), paint(1.0), paint(1.0) * 1.15]
        out.add(np.array([root, middle + flank, middle - flank, tip]), np.array([unit(UP * 0.7 + side * s)] * 4), np.clip(tones, 0, 1), [[0, 1, 2], [1, 3, 2]], layer=PLAIN, sway=sway, leaf=0.6)


def turf():
    """Short blades in three bunches. The game sets them close together around the player, in the
    color of the ground: theirs is only a factor, with one half for no change."""
    meshes = []
    for detail in range(3):
        out, rng = Out(), np.random.default_rng(91)
        count = [24, 13, 7][detail]
        bunches = [(0.13, 0.4), (0.15, 2.6), (0.14, 4.7)]
        for i in range(count):
            r, a = bunches[i % 3]
            near, b = 0.10 * math.sqrt(rng.uniform()), rng.uniform(0, 2 * math.pi)
            foot = np.array([math.cos(a) * r + math.cos(b) * near, math.sin(a) * r + math.sin(b) * near, -0.02], F)
            tall = rng.uniform(0.11, 0.27) * (1.25 if i % 7 == 0 else 1.0)
            half = rng.uniform(0.0036, 0.0056) * [1.0, 1.7, 3.2][detail]
            lean = rng.uniform(0.25, 0.95)
            hue = np.array((1.0, 1.0, 1.0)) * rng.uniform(0.80, 1.20)
            if rng.uniform() < 0.16:
                # Last year's.
                hue = hue * (1.55, 1.15, 0.85)
            paint = lambda t, hue=hue: hue * (0.20 + 0.72 * t**0.8)
            blade(out, foot, b, tall, half, lean, paint, [[0.0, 0.36, 0.70], [0.0, 0.5], [0.0]][detail], layer=TURF, sway=0.045, leaf=0.55, twist=rng.uniform(-0.9, 0.9))
        meshes.append(out)
    return meshes


def tussock(seed, counts, ears, tall, wide, spread, colors, sway):
    """Long blades that grow from one foot and hang over to all sides."""
    meshes = []
    low, high, old = (np.array(c, F) for c in colors)
    for detail in range(3):
        out, rng = Out(), np.random.default_rng(seed)
        count = counts[detail]
        for i in range(count):
            a, out_there = i * 2.39996 + rng.uniform(-0.4, 0.4), math.sqrt((i + 0.5) / count)
            foot = np.array([math.cos(a), math.sin(a), 0], F) * spread * out_there * rng.uniform(0.5, 1.0) - UP * 0.03
            # The outer ones are shorter and lie flatter.
            long = rng.uniform(*tall) * (1.08 - 0.30 * out_there)
            lean = 0.10 + 0.75 * out_there * rng.uniform(0.5, 1.15)
            tip = mix(high, old, np.array(rng.uniform() ** 2)) * rng.uniform(0.75, 1.20)
            paint = lambda t, tip=tip: mix(low, tip, np.array(min(1.0, 0.05 + 1.15 * t)))
            half = rng.uniform(*wide) * [1.0, 1.9, 3.8][detail]
            blade(out, foot, a + rng.uniform(-0.5, 0.5), long, half, lean, paint, [[0.0, 0.34, 0.68], [0.0, 0.5], [0.0, 0.5]][detail], layer=PLAIN, sway=sway, twist=rng.uniform(-1.1, 1.1))
        for i in range(ears[detail]):
            a = i * 2.39996 + 0.7
            foot = np.array([math.cos(a), math.sin(a), 0], F) * spread * 0.45 - UP * 0.03
            paint = lambda t: mix(low, old, np.array(0.25 + 0.75 * t))
            ear(out, foot, a + rng.uniform(-0.6, 0.6), tall[1] * rng.uniform(1.05, 1.30), rng.uniform(0.15, 0.45), paint, sway=sway, fine=detail == 0)
        meshes.append(out)
    return meshes


GREEN = ((0.022, 0.034, 0.009), (0.130, 0.180, 0.045), (0.270, 0.240, 0.090))
STRAW = ((0.060, 0.050, 0.020), (0.260, 0.215, 0.090), (0.480, 0.375, 0.190))
PLANTS = {
    "turf": turf,
    "grass": lambda: tussock(71, [64, 26, 11], [4, 2, 0], (0.34, 0.66), (0.0042, 0.0068), 0.15, GREEN, 0.10),
    "dry_grass": lambda: tussock(251, [84, 34, 12], [7, 3, 0], (0.48, 0.88), (0.0042, 0.0064), 0.19, STRAW, 0.11),
}

if __name__ == "__main__":
    for name in sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []:
        save_plant(name, PLANTS[name]())

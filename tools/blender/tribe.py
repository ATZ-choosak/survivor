"""Sculpts the masked people of the island and the frozen ones on its peak:
`blender --background --python tools/blender/tribe.py -- [masked] [shaman] [chief] [frozen]`.

Writes their FBX files and skins to art/, over whatever was changed there by hand. Follow with
`cook.py -- skins masked shaman chief frozen`.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

import art
import build
import motion
import unpack
from creatures import V, body, claws, ribs, standard_clips, teeth, toward
from kit import Ball, Box, Cone, both, cells, fbm, mix, noise, ridged, step

NAMES = ["masked", "shaman", "chief", "frozen"]


def frame(s=1.0, hunch=0.0, wide=1.0):
    """The joints of somebody about 1.75 m tall, times `s`."""
    p = lambda x, y, z: (x * s * (wide if x > 0.15 else 1), y * s, z * s)
    h = hunch
    return dict(
        pelvis=p(0, -0.03, 0.95), spine=p(0, -0.03, 1.07), chest=p(0, 0.01 + h * 0.3, 1.26), neck=p(0, 0.03 + h, 1.47 - h * 0.3),
        head=p(0, 0.06 + h * 1.3, 1.55 - h * 0.4), jaw=p(0, 0.08 + h * 1.3, 1.53 - h * 0.4), muzzle=p(0, 0.20 + h * 1.3, 1.52 - h * 0.4),
        arm=p(0.190, 0.01 + h * 0.7, 1.41 - h * 0.2), forearm=p(0.265, -0.02 + h * 0.7, 1.13), hand=p(0.285, 0.10 + h * 0.7, 0.89),
        fingers=p(0.287, 0.13 + h * 0.7, 0.81), fingertip=p(0.28, 0.16 + h * 0.7, 0.72),
        thigh=p(0.095, -0.03, 0.92), shin=p(0.115, 0.03, 0.50), foot=p(0.12, -0.05, 0.095), toe=p(0.13, 0.09, 0.03),
    )


def thick(s=1.0, m=1.0):
    r = dict(thigh=0.082, knee=0.052, ankle=0.037, toe=0.026, hips=0.118, waist=0.105, chest=0.165, neck=0.052,
             shoulder=0.066, arm=0.048, elbow=0.039, wrist=0.027, palm=0.034, finger=0.0125)
    return {k: v * s * (m if k not in ("finger", "toe") else 1) for k, v in r.items()}


def trunk(s, h, m=1.0):
    """Chest and shoulders with muscles on them."""
    a = lambda *p: V(*p) * s
    return [
        Ball("chest", a(0, 0.005 + h * 0.5, 1.30), a(0.150 * m, 0.105 * m, 0.165), turn=(-8 - h * 120, 0, 0), k=0.06 * s),
        Cone("chest", a(-0.13, 0.0 + h * 0.8, 1.43 - h * 0.25), a(0.13, 0.0 + h * 0.8, 1.43 - h * 0.25), 0.050 * s * m, k=0.05 * s),
    ] + both([
        Ball("chest", a(0.070, 0.085 + h * 0.55, 1.335), a(0.075 * m, 0.035, 0.055), k=0.03 * s),
        Ball("chest", a(0.085, -0.085 + h * 0.5, 1.33), a(0.065, 0.030, 0.095), k=0.03 * s),
        *[Ball("spine", a(0.034, 0.078, 1.175 - 0.055 * i), a(0.032, 0.018, 0.026), k=0.014 * s) for i in range(3)],
    ])


def skirt(s, rng, bone, z, radius, deep, count, long, part="cloth", size=0.014, rows=2):
    """Strips of bark and fibre that hang around a ring."""
    out = [Cone(bone, V(math.sin(a) * radius, math.cos(a) * radius * deep - 0.03, z) * s,
                V(math.sin(a + 0.5) * radius, math.cos(a + 0.5) * radius * deep - 0.03, z) * s, 0.020 * s, part="rope", k=0.004)
           for a in np.arange(0, 2 * math.pi, 0.5)]
    for row in range(rows):
        for i in range(count):
            a = (i + 0.5 * row) / count * 2 * math.pi
            r = radius * (1.0 + 0.05 * row)
            top = V(math.sin(a) * r, math.cos(a) * r * deep - 0.03, z) * s
            drop = long * rng.uniform(0.7, 1.15)
            flare = 1.18 + 0.10 * rng.random()
            end = V(math.sin(a + rng.uniform(-0.08, 0.08)) * r * flare, math.cos(a) * r * deep * flare - 0.03, z - drop) * s
            out.append(Cone(bone, top, end, size * s * 1.25, size * s * 0.55, part=part, k=0.006))
    return out


def mask(head, s, tall, wide, tusks=True, horns=0.0, plume=0, rng=None):
    """A carved face of wood in front of the head, with holes through which something shines."""
    x, y, z = np.asarray(head, float)
    at = lambda dx, dy, dz: V(x + dx * s, y + dy * s, z + dz * s)
    half = tall / 2
    out = [
        Ball("head", at(0, 0.00, 0.085), V(0.082, 0.100, 0.108) * s, k=0.03 * s),
        Ball("head", at(0, 0.085, 0.07), V(wide, 0.045, half) * s, turn=(-4, 0, 0), part="wood", k=0.006),
        # The brow and a long nose.
        Cone("head", at(0, 0.122, 0.115), at(0, 0.150, 0.005), 0.012 * s, 0.020 * s, part="wood", k=0.008),
        # An open mouth.
        Ball("head", at(0, 0.140, -0.055), V(0.036, 0.035, 0.020) * s, k=0.004, cut=True, part="mouth"),
    ]
    out += both([
        Cone("head", at(0.008, 0.130, 0.128), at(wide * 0.82, 0.098, 0.150), 0.013 * s, 0.010 * s, part="wood", k=0.008),
        Ball("head", at(0.040, 0.125, 0.095), V(0.022, 0.030, 0.013) * s, turn=(0, -14, 0), k=0.003, cut=True, part="socket"),
        Ball("head", at(0.040, 0.100, 0.095), V(0.018, 0.012, 0.012) * s, part="eye", k=0.001),
        # Carved rings on the cheeks.
        *[Cone("head", at(wide * 0.66 + 0.014 * math.cos(a), 0.112, 0.02 + 0.014 * math.sin(a)),
               at(wide * 0.66 + 0.014 * math.cos(a + 0.9), 0.112, 0.02 + 0.014 * math.sin(a + 0.9)), 0.0045 * s, part="wood", k=0.002) for a in np.arange(0, 6.3, 0.9)],
    ])
    out += teeth([at(d, 0.126, -0.040) for d in np.linspace(-0.028, 0.028, 6)], (0, 0.15, -1), 0.018 * s, 0.0045 * s, "head")
    if tusks:
        out += both([Cone("head", at(0.042, 0.125, -0.060), at(0.062, 0.165, 0.000), 0.010 * s, 0.002 * s, part="bone", k=0.004)])
    if horns:
        out += both([
            Cone("head", at(wide * 0.75, 0.06, half * 0.85), at(wide * 1.5, 0.02, half + horns * 0.45), 0.021 * s, 0.015 * s, part="bone", k=0.010),
            Cone("head", at(wide * 1.5, 0.02, half + horns * 0.45), at(wide * 1.35, 0.06, half + horns), 0.015 * s, 0.003 * s, part="bone", k=0.006),
            Cone("head", at(wide * 1.3, 0.03, half + horns * 0.30), at(wide * 2.1, 0.05, half + horns * 0.62), 0.011 * s, 0.002 * s, part="bone", k=0.006),
        ])
    for i in range(plume):
        u = (i + 0.5) / plume * 2 - 1
        long = (0.25 - 0.08 * u * u) * (0.85 + 0.3 * rng.random())
        root = at(u * wide * 0.9, 0.055, half * (0.95 - 0.35 * u * u))
        tip = root + V(u * 0.16, -0.05, 1.0 - 0.35 * abs(u)) * long * s
        out += [Cone("head", root, tip, 0.006 * s, 0.003 * s, part="rope", k=0.003),
                Cone("head", toward(root, tip, 0.35), tip, 0.013 * s, 0.006 * s, part="metal", k=0.003, flat=1.0)]
    # Hair of moss and fibre down the back.
    for i in range(11):
        u = i / 10 * 2 - 1
        root = at(u * 0.075, -0.045 + 0.02 * abs(u), 0.15 - 0.05 * abs(u))
        out.append(Cone("head", root, root + V(u * 0.06, -0.06, -0.26 - 0.06 * math.sin(i * 2.3)) * s, 0.017 * s, 0.006 * s, part="cloth", k=0.008))
    return out


def wraps(j, s, bones=("shin.R", "forearm.R")):
    """Cords wound around arms and legs."""
    out = []
    for bone, a, b, r in [("shin.R", "shin", "foot", 0.048), ("forearm.R", "forearm", "hand", 0.040)]:
        if bone not in bones:
            continue
        a, b = V(*j[a]), V(*j[b])
        for i in range(5):
            at = toward(a, b, 0.45 + 0.10 * i)
            rad = r * s * (1.0 - 0.06 * i)
            ring = [at + V(math.cos(t) * rad, math.sin(t) * rad, 0.006 * s * math.sin(t * 2 + i)) for t in np.arange(0, 6.3, 0.9)]
            out += [Cone(bone, p, q, 0.0075 * s, part="rope", k=0.003) for p, q in zip(ring, ring[1:] + ring[:1])]
    return both(out)


def painted(skin, pale, marks, cloth, feather, frost=False):
    """How all of them are sculpted and painted; only the colors differ."""

    def sculpt(p, n, part):
        soft = part["skin"]
        grain = ridged((p + 0.02 * noise(p, 6, 3)[:, None]) * [1, 1, 0.12], 46, 3, 6)
        wrinkle = ridged(p * [1, 1, 2.0], 22, 3, 3) - 0.45
        d = 0.0020 * soft * wrinkle + 0.0045 * part["wood"] * (grain - 0.5) + 0.003 * part["cloth"] * (ridged(p * [1, 1, 0.15], 60, 2, 4) - 0.5)
        if frost:
            ice = step(-0.1, 0.5, fbm(p, 7, 3, 12) + 0.4 * n[:, 2])
            d = d + soft * ice * (0.010 * ridged(p * [1, 1, 0.5], 22, 3, 9) - 0.002)
        return d + part["bone"] * 0.0015 * ridged(p * [1, 1, 0.4], 60, 2, 3)

    def color(p, n, deep, part):
        base = mix(skin, pale, step(-0.4, 0.6, fbm(p, 6, 4, 11)))
        # Bands of ash and clay over the body.
        bands = step(0.55, 0.75, np.sin(p[:, 2] * 46 + 2.5 * noise(p, 5, 2))) * step(-0.25, 0.25, noise(p, 7, 5))
        base = mix(base, marks, 0.75 * bands * part["skin"])
        base = mix(base, (0.018, 0.013, 0.011), step(0.15, 1.2, deep))
        base = mix(base, base * 1.6, step(0.1, 0.9, -deep) * 0.5)
        grain = ridged((p + 0.02 * noise(p, 6, 3)[:, None]) * [1, 1, 0.12], 46, 3, 6)
        wood = mix((0.060, 0.034, 0.019), (0.19, 0.115, 0.062), grain)
        # Old paint: a pale stripe down the middle and red around the eyes.
        face = step(0.0, 0.05, n[:, 1]) * step(-0.25, 0.15, noise(p, 24, 8) + 0.25)
        wood = mix(wood, (0.42, 0.38, 0.30), 0.85 * face * step(0.030, 0.018, np.abs(p[:, 0])))
        wood = mix(wood, marks, 0.8 * face * step(0.045, 0.055, np.abs(p[:, 0])))
        wood = mix(wood, (0.015, 0.010, 0.008), step(0.1, 1.0, deep))
        base = mix(base, wood, part["wood"] + part["plank"])
        strips = mix(np.array(cloth) * 0.45, cloth, step(-0.5, 0.6, fbm(p * [1, 1, 0.2], 30, 3, 9)))
        base = mix(base, strips, part["cloth"])
        base = mix(base, mix((0.10, 0.070, 0.040), (0.25, 0.185, 0.110), noise(p, 90, 2) * 0.5 + 0.5), part["rope"])
        base = mix(base, mix(np.array(feather) * 0.5, feather, step(-0.5, 0.5, noise(p, 40, 4))), part["metal"])
        stone = mix((0.060, 0.062, 0.068), (0.17, 0.17, 0.175), step(-0.5, 0.6, fbm(p, 20, 3, 5)))
        base = mix(base, stone, part["rock"])
        rough = 0.62 + 0.18 * fbm(p, 20, 3, 4) + 0.12 * (part["cloth"] + part["rope"]) - 0.2 * part["rock"]
        if frost:
            ice = step(-0.05, 0.45, fbm(p, 7, 3, 12) + 0.5 * n[:, 2] + 0.15 * noise(p, 40, 2))
            base = mix(base, mix((0.20, 0.30, 0.38), (0.66, 0.76, 0.82), step(-0.3, 0.7, noise(p, 18, 6) - deep)), 0.9 * ice * (1 - part["eye"]))
            rough = rough - 0.38 * ice
        return base, rough

    return sculpt, color


def figure(name, j, r, shapes, paint, clips_size, eye, soft=0.024, triangles=9500, voxel=0.0046, pose=None, run=None, walk=None):
    sculpt, color = paint
    sk = motion.Skeleton(j)
    clips = standard_clips(
        sk, clips_size,
        run=run or dict(stride=2.6, duty=0.40, lift=0.22, sink=0.06, sway=1.0, arms=42, twist=11, bend=46, lean=13),
        walk=walk or dict(stride=1.35, duty=0.62, lift=0.10, sink=0.025, sway=1.0, arms=18, twist=6, bend=20, lean=3),
        sink=0.02, idle_pose=pose or {"arm.R": (4, -4, 0), "arm.L": (0, 4, 0)},
    )
    return dict(name=name, joints=j, shapes=shapes, voxel=voxel, sculpt=sculpt, color=color, clips=clips,
                skeleton=sk, triangles=triangles, reach=0.02, eye=eye, soft=soft)


def club(j, s, long, head):
    """Held forwards in the right hand, so that it comes down from above in a blow."""
    hand = toward(j["hand"], j["fingers"], 0.75)
    way = V(0.02, 1.0, 0.16) / np.linalg.norm(V(0.02, 1.0, 0.16))
    out = [Cone("hand.R", hand - way * 0.20 * s, hand + way * long * s, 0.015 * s, 0.019 * s, part="wood", k=0.006)]
    tip = hand + way * (long - 0.07) * s
    out += [
        # A head of stone, lashed on with cord.
        Ball("hand.R", tip + V(0, 0, 0.02) * s, V(0.036, 0.055, 0.105) * head * s, turn=(8, 0, 0), part="rock", k=0.008),
        Cone("hand.R", tip - V(0, 0, 0.13) * head * s, tip - V(0, 0, 0.05) * s, 0.008 * s, 0.040 * head * s, part="rock", k=0.006),
    ]
    for i in range(5):
        at = tip - way * (0.055 + 0.018 * i) * s
        out.append(Cone("hand.R", at - V(0.02, 0, 0.012) * s, at + V(0.02, 0, 0.012) * s, 0.021 * s, part="rope", k=0.003))
    return out


def masked():
    s, h = 1.0, 0.05
    rng = np.random.default_rng(3)
    j, r = frame(s, h), thick(s)
    shapes = body(j, r) + trunk(s, h)
    shapes += skirt(s, rng, "pelvis", 1.0, 0.135, 0.85, 20, 0.34)
    # Teeth on a cord around the neck.
    for a in np.linspace(-1.5, 1.5, 11):
        at = V(math.sin(a) * 0.085, 0.045 + math.cos(a) * 0.070 + h * 0.6, 1.415 - 0.05 * math.cos(a)) * s
        shapes += [Ball("chest", at, 0.009, part="rope", k=0.004), Cone("chest", at, at + V(math.sin(a) * 0.01, 0.015, -0.04) * s, 0.008, 0.002, part="bone", k=0.004)]
    shapes += mask(j["head"], s, 0.33, 0.098, plume=7, rng=rng) + wraps(j, s)
    shapes += claws(j, r, 4, 0.020, 0.012) + club(j, s, 0.62, 1.0)
    paint = painted((0.085, 0.062, 0.050), (0.175, 0.130, 0.100), (0.43, 0.40, 0.34), (0.085, 0.080, 0.035), (0.34, 0.055, 0.030))
    return figure("masked", j, r, shapes, paint, 0.80, ((1.0, 0.62, 0.18), 0.55))


def shaman():
    s, h = 0.98, 0.13
    rng = np.random.default_rng(8)
    j, r = frame(s, h, 0.96), thick(s, 0.86)
    shapes = body(j, r) + trunk(s, h, 0.9)
    shapes += ribs(shapes, j, r, 5, 0.008, low=0.05)
    shapes += skirt(s, rng, "pelvis", 1.0, 0.130, 0.9, 20, 0.66, size=0.017)
    # A cloak of moss and feathers over the back.
    for row in range(4):
        for i in range(9):
            u = i / 8 * 2 - 1
            top = V(u * (0.17 + 0.02 * row), -0.07 + 0.09 * u * u + h * 0.5, 1.44 - 0.15 * row) * s
            shapes.append(Cone("chest" if row < 2 else "spine", top, top + V(u * 0.05, -0.05, -0.24 + 0.03 * rng.random()) * s,
                               0.026 * s, 0.009 * s, part="metal" if (row + i) % 3 == 0 else "cloth", k=0.008))
    shapes += mask(j["head"], s, 0.50, 0.105, tusks=False, horns=0.30, plume=5, rng=rng) + wraps(j, s, ("forearm.R",))
    shapes += claws(j, r, 4, 0.045, 0.02)
    # The staff in the left hand, with a skull on top.
    hand = toward(j["hand"], j["fingers"], 0.75) * V(-1, 1, 1)
    top = hand + V(0.0, 0.05, 0.98) * s
    shapes += [
        Cone("hand.L", hand + V(0, -0.03, -0.72) * s, hand, 0.014 * s, 0.016 * s, part="wood", k=0.005),
        Cone("hand.L", hand, top, 0.016 * s, 0.019 * s, part="wood", k=0.005),
        Ball("hand.L", top + V(0, 0.02, 0.05) * s, V(0.052, 0.072, 0.058) * s, part="bone", k=0.01),
        Cone("hand.L", top + V(0, 0.06, 0.03) * s, top + V(0, 0.13, 0.00) * s, 0.032 * s, 0.022 * s, part="bone", k=0.012),
    ]
    for side in (-1, 1):
        shapes += [
            Ball("hand.L", top + V(side * 0.026, 0.085, 0.062) * s, 0.016 * s, k=0.003, cut=True, part="socket"),
            Cone("hand.L", top + V(side * 0.04, 0.0, 0.09) * s, top + V(side * 0.13, -0.03, 0.22) * s, 0.013 * s, 0.003 * s, part="bone", k=0.006),
        ]
        for i in range(3):
            shapes.append(Cone("hand.L", top + V(side * 0.03, 0, -0.03) * s, top + V(side * (0.05 + 0.02 * i), 0.02 * i, -0.24 - 0.04 * i) * s, 0.008 * s, 0.010 * s, part="metal", k=0.003))
    paint = painted((0.110, 0.100, 0.090), (0.24, 0.22, 0.195), (0.30, 0.050, 0.030), (0.055, 0.075, 0.030), (0.055, 0.075, 0.105))
    return figure("shaman", j, r, shapes, paint, 0.78, ((0.45, 1.0, 0.25), 0.8),
                  pose={"arm.R": (6, -4, 0), "arm.L": (14, 6, 0)},
                  walk=dict(stride=1.15, duty=0.64, lift=0.08, sink=0.03, sway=1.2, arms=7, twist=4, bend=16, lean=5),
                  run=dict(stride=2.2, duty=0.44, lift=0.18, sink=0.07, sway=1.2, arms=14, twist=7, bend=30, lean=12))


def chief():
    s, h = 1.20, 0.07
    rng = np.random.default_rng(13)
    j, r = frame(s, h, 1.18), thick(s, 1.32)
    shapes = body(j, r) + trunk(s, h, 1.28)
    shapes += skirt(s, rng, "pelvis", 1.0, 0.175, 0.9, 24, 0.44, size=0.018)
    shapes += mask(j["head"], s, 0.44, 0.125, horns=0.26, plume=11, rng=rng) + wraps(j, s)
    # Skulls and boards on the shoulders, and teeth around the neck.
    shapes += both([
        Ball("chest", V(0.245, 0.03, 1.47) * s, V(0.085, 0.100, 0.055) * s, turn=(0, 24, 0), part="wood", k=0.012),
        *[Cone("chest", V(0.20 + 0.04 * i, 0.02, 1.51 - 0.015 * i) * s, V(0.23 + 0.075 * i, -0.02, 1.66 - 0.05 * i) * s, 0.017 * s, 0.003 * s, part="bone", k=0.008) for i in range(3)],
    ])
    for a in np.linspace(-1.4, 1.4, 13):
        at = V(math.sin(a) * 0.115, 0.06 + math.cos(a) * 0.085 + h * 0.6, 1.405 - 0.055 * math.cos(a)) * s
        shapes.append(Cone("chest", at, at + V(math.sin(a) * 0.015, 0.02, -0.055) * s, 0.010 * s, 0.002 * s, part="bone", k=0.004))
    shapes += claws(j, r, 4, 0.026, 0.016) + club(j, s, 0.78, 1.55)
    paint = painted((0.070, 0.046, 0.038), (0.150, 0.100, 0.076), (0.33, 0.045, 0.028), (0.110, 0.030, 0.020), (0.42, 0.22, 0.035))
    return figure("chief", j, r, shapes, paint, 0.95, ((1.0, 0.28, 0.06), 0.85), soft=0.032, triangles=10500, voxel=0.0054,
                  walk=dict(stride=1.55, duty=0.64, lift=0.12, sink=0.04, sway=1.9, arms=15, twist=8, bend=20, lean=4))


def frozen():
    """One of an old crew, who went up to light the fire and never came down."""
    s, h = 1.04, 0.10
    rng = np.random.default_rng(21)
    j, r = frame(s, h), thick(s, 0.92)
    shapes = body(j, r) + trunk(s, h, 0.95)
    shapes += ribs(shapes, j, r, 5, 0.008, low=0.05)
    shapes += skirt(s, rng, "pelvis", 1.02, 0.135, 0.9, 18, 0.40, size=0.022)
    x, y, z = V(*j["head"])
    at = lambda dx, dy, dz: V(x + dx * s, y + dy * s, z + dz * s)
    # A dead face under a hood, and a beard of ice.
    shapes += [
        Ball("head", at(0, 0.015, 0.085), V(0.076, 0.096, 0.100) * s, k=0.03),
        Ball("head", at(0, -0.015, 0.100), V(0.100, 0.105, 0.125) * s, part="cloth", k=0.012),
        Ball("head", at(0, 0.110, 0.070), V(0.072, 0.075, 0.095) * s, k=0.012, cut=True, part="socket"),
        Ball("head", at(0, 0.040, 0.075), V(0.062, 0.062, 0.088) * s, k=0.012),
        Cone("head", at(0, 0.095, 0.090), at(0, 0.112, 0.055), 0.009 * s, 0.012 * s, k=0.010),
        Cone("jaw", at(0, 0.030, -0.005), at(0, 0.085, -0.015), 0.045 * s, 0.030 * s, k=0.014),
        Ball("head", at(0, 0.098, 0.018), V(0.028, 0.022, 0.013) * s, k=0.004, cut=True, part="mouth"),
    ]
    shapes += both([
        Ball("head", at(0.027, 0.094, 0.092), V(0.018, 0.018, 0.013) * s, k=0.004, cut=True, part="socket"),
        Ball("head", at(0.027, 0.082, 0.092), 0.011 * s, part="eye", k=0.001),
    ])
    for i in range(9):
        u = i / 8 * 2 - 1
        root = at(u * 0.045, 0.085 - 0.02 * abs(u), -0.015)
        shapes.append(Cone("jaw", root, root + V(u * 0.02, 0.02, -0.11 - 0.05 * rng.random()) * s, 0.011 * s, 0.002 * s, k=0.006))
    # Ice has grown out of back, shoulders and arms.
    for i in range(16):
        u = rng.uniform(-1, 1)
        root = V(u * 0.16, -0.06 + 0.04 * abs(u) + h * 0.5, rng.uniform(1.15, 1.47)) * s
        way = V(u * 0.8, -0.8, rng.uniform(0.3, 1.1))
        shapes.append(Cone("chest" if root[2] > 1.2 * s else "spine", root, root + way / np.linalg.norm(way) * rng.uniform(0.12, 0.30) * s, 0.024 * s, 0.002, k=0.010))
    for bone, a, b in [("arm.R", "arm", "forearm"), ("forearm.R", "forearm", "hand")]:
        for i in range(3):
            root = toward(j[a], j[b], 0.15 + 0.3 * i)
            shapes += both([Cone(bone, root, root + V(0.10, -0.07, 0.07 * (i - 0.5)) * s, 0.017 * s, 0.002, k=0.010)])
    # Icicles hang from the forearms, and the hands have become claws of ice.
    for i in range(5):
        root = toward(j["forearm"], j["hand"], 0.15 + 0.2 * i)
        shapes += both([Cone("forearm.R", root, root + V(0, -0.02, -0.10 - 0.05 * (i % 2)) * s, 0.012 * s, 0.002, k=0.008)])
    shapes += claws(j, r, 4, 0.14, 0.03, part="bone")
    paint = painted((0.060, 0.070, 0.085), (0.135, 0.155, 0.175), (0.10, 0.12, 0.15), (0.050, 0.055, 0.068), (0.1, 0.1, 0.1), frost=True)
    return figure("frozen", j, r, shapes, paint, 0.82, ((0.25, 0.75, 1.0), 0.95),
                  pose={"arm.R": (14, -6, 0), "arm.L": (8, 8, 0), "head": (-8, 6, 0)},
                  walk=dict(stride=0.95, duty=0.68, lift=0.06, sink=0.03, sway=2.0, arms=8, twist=7, bend=26, lean=7),
                  run=dict(stride=1.9, duty=0.50, lift=0.14, sink=0.06, sway=2.2, arms=18, twist=9, bend=60, lean=15))


if __name__ == "__main__":
    os.makedirs(build.WORK, exist_ok=True)
    for name in art.wanted(NAMES):
        make = globals()[name]
        build.make_creature(make, art.QUARTERS.index(name) % 4)
        baked = np.load(os.path.join(build.WORK, name + ".npz"))
        linear = np.clip(baked["color"].astype(np.float32), 0, 1)
        stored = np.where(linear <= 0.0031308, linear * 12.92, 1.055 * linear ** (1 / 2.4) - 0.055)
        rough = baked["rough"].astype(np.float32)
        unpack.pictures("skins", name, np.concatenate([stored, rough.reshape(*stored.shape[:2], -1)[..., :1]], -1), baked["normal"].astype(np.float32))
        unpack.figure(name)

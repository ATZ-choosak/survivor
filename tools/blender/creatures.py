"""The five creatures: their joints, their flesh, how they are painted and how they move."""

import math

import numpy as np

import motion
from kit import (
    Ball, Box, Cone, both, cells, fbm, mirrored, mix, noise, ridged, settle, step,
)

V = lambda *a: np.array(a, float)


def toward(a, b, t):
    return np.asarray(a, float) + (np.asarray(b, float) - np.asarray(a, float)) * t


def body(j, r):
    """Bones with muscles on them. `j` are the joints and `r` the thickness of everything."""
    right = [
        # Leg: hip, thigh in front and behind, knee cap, calf, shin, heel and foot.
        Ball("thigh.R", toward(j["thigh"], j["shin"], 0.08), r["thigh"] * V(1.05, 1.15, 1.2), k=0.05),
        Cone("thigh.R", j["thigh"], toward(j["thigh"], j["shin"], 0.95), r["thigh"], r["knee"] * 0.9, k=0.05),
        Cone("thigh.R", toward(j["thigh"], j["shin"], 0.12) + V(0.1, 0.45, 0) * r["thigh"],
             toward(j["thigh"], j["shin"], 0.8) + V(0, 0.35, 0) * r["knee"], r["thigh"] * 0.62, r["knee"] * 0.5, k=0.03),
        Ball("shin.R", np.asarray(j["shin"]) + V(0, 0.35, 0.05) * r["knee"], r["knee"] * V(0.8, 0.75, 0.95), k=0.02),
        Cone("shin.R", j["shin"], toward(j["shin"], j["foot"], 0.95), r["knee"] * 0.82, r["ankle"], k=0.03),
        Cone("shin.R", toward(j["shin"], j["foot"], 0.14) - V(0, 0.45, 0) * r["knee"],
             toward(j["shin"], j["foot"], 0.55) - V(0, 0.25, 0) * r["knee"], r["knee"] * 0.62, r["ankle"] * 0.7, k=0.03),
        Ball("foot.R", np.asarray(j["foot"]) - V(0, 0.4, 0.35) * r["ankle"], r["ankle"] * V(0.95, 1.2, 1.0), k=0.03),
        Cone("foot.R", np.asarray(j["foot"]) - V(0, 0, 0.35) * r["ankle"], j["toe"], r["ankle"] * 0.95, r["toe"], k=0.03),
        # Arm: shoulder cap, upper arm with both muscles, elbow, forearm, wrist and palm.
        Ball("arm.R", toward(j["arm"], j["forearm"], 0.06), r["shoulder"] * V(1, 1.05, 1.05), k=0.06),
        Cone("arm.R", j["arm"], j["forearm"], r["arm"] * 0.95, r["elbow"] * 0.85, k=0.04),
        Cone("arm.R", toward(j["arm"], j["forearm"], 0.25) + V(0, 0.45, 0) * r["arm"],
             toward(j["arm"], j["forearm"], 0.7) + V(0, 0.4, 0) * r["arm"], r["arm"] * 0.62, r["arm"] * 0.5, k=0.03),
        Cone("arm.R", toward(j["arm"], j["forearm"], 0.2) - V(0, 0.45, 0) * r["arm"],
             toward(j["arm"], j["forearm"], 0.75) - V(0, 0.4, 0) * r["arm"], r["arm"] * 0.6, r["arm"] * 0.45, k=0.03),
        Ball("forearm.R", np.asarray(j["forearm"]) - V(0, 0.3, 0) * r["elbow"], r["elbow"] * 0.95, k=0.02),
        Cone("forearm.R", toward(j["forearm"], j["hand"], 0.05), j["hand"], r["elbow"], r["wrist"], k=0.03),
        Cone("forearm.R", toward(j["forearm"], j["hand"], 0.12) + V(0.35, 0, 0) * r["elbow"],
             toward(j["forearm"], j["hand"], 0.5), r["elbow"] * 0.85, r["wrist"] * 0.9, k=0.03),
        Cone("hand.R", j["hand"], j["fingers"], r["wrist"] * 0.95, r["palm"], k=0.02),
    ]
    middle = [
        Ball("pelvis", j["pelvis"], r["hips"] * V(1.15, 0.85, 0.85), k=0.06),
        Cone("spine", j["pelvis"], j["spine"], r["waist"] * 1.02, r["waist"], k=0.07),
        Cone("spine", j["spine"], toward(j["spine"], j["chest"], 0.8), r["waist"], r["waist"] * 1.1, k=0.08),
        Cone("neck", j["neck"], j["head"], r["neck"] * 1.15, r["neck"], k=0.06),
    ]
    return middle + both(right)


def claws(j, r, count, length, spread, part="claw", feet=True):
    """Fingers with knuckles and claws, and toes."""
    out = []
    hand, knuckle, tip = (np.asarray(j[k], float) for k in ("hand", "fingers", "fingertip"))
    way = tip - knuckle
    across = np.cross(way, V(1, 0, 0))
    across /= np.linalg.norm(across)
    for i in range(count):
        u = (i / (count - 1) - 0.5) * 2 if count > 1 else 0
        base = knuckle + across * u * r["palm"] * 0.95
        long = 1.0 - 0.18 * abs(u + 0.15)
        middle = base + way * 0.52 * long + across * u * spread * 0.6 + V(0.10, 0, 0) * np.linalg.norm(way)
        end = base + way * long + across * u * spread
        out += [
            Cone("hand.R", toward(hand, base, 0.35), base, r["finger"] * 1.05, r["finger"] * 1.15, k=0.015),
            Cone("fingers.R", base, middle, r["finger"], r["finger"] * 0.85, k=0.008),
            Ball("fingers.R", middle, r["finger"] * 1.08, k=0.006),
            Cone("fingers.R", middle, end, r["finger"] * 0.85, r["finger"] * 0.7, k=0.008),
            Cone("fingers.R", end, end + (end - middle) / np.linalg.norm(end - middle) * length * 0.55 + V(-0.03, 0.05, -0.02) * length * 4,
                 r["finger"] * 0.62, r["finger"] * 0.10, part=part, k=0.004),
        ]
    thumb = hand + (knuckle - hand) * 0.4 + V(-0.6, 0.6, 0) * r["palm"]
    out += [
        Cone("hand.R", hand, thumb, r["finger"], r["finger"], k=0.015),
        Cone("hand.R", thumb, thumb + way * 0.55 + V(-0.4, 0.5, 0) * r["palm"], r["finger"] * 0.95, r["finger"] * 0.7, k=0.01),
        Cone("hand.R", thumb + way * 0.55 + V(-0.4, 0.5, 0) * r["palm"], thumb + way * 0.85 + V(-0.3, 0.9, 0) * r["palm"],
             r["finger"] * 0.55, r["finger"] * 0.10, part=part, k=0.004),
    ]
    if feet:
        toe = np.asarray(j["toe"], float)
        for i in range(3):
            u = i - 1
            end = toe + V(u * r["toe"] * 1.5, r["toe"] * (2.0 - 0.4 * abs(u)), -r["toe"] * 0.15)
            out += [
                Cone("foot.R", toe + V(u * r["toe"] * 0.8, -r["toe"], r["toe"] * 0.2), end, r["toe"] * 0.62, r["toe"] * 0.5, k=0.012),
                Cone("foot.R", end, end + V(u * 0.2, 1, -0.35) * r["toe"] * 1.6, r["toe"] * 0.42, r["toe"] * 0.08, part=part, k=0.004),
            ]
    return both(out)


def ribs(flesh, j, r, count, thick, low=0.0):
    """Ribs under the skin, from the spine around to the front."""
    out = []
    chest, neck = np.asarray(j["chest"], float), np.asarray(j["neck"], float)
    up = (neck - chest) / np.linalg.norm(neck - chest)
    out_way = np.cross(up, V(1, 0, 0))
    for i in range(count):
        at = chest + up * (0.55 - i * 1.55 / count - low) * r["chest"]
        wide = r["chest"] * (1.02 - 0.05 * i)
        back = at + out_way * r["chest"] * 0.86 * (1 if out_way[1] < 0 else -1)
        side = at + V(wide * 1.0, 0, 0) - up * 0.10 * r["chest"]
        front = at - (back - at) * 0.95 + V(wide * 0.28, 0, 0) - up * 0.30 * r["chest"]
        middle_back = toward(back, side, 0.5) + V(0.17, 0, 0) * wide + (back - at) * 0.24
        middle_front = toward(side, front, 0.5) + V(0.14, 0, 0) * wide - (back - at) * 0.22
        way = settle(flesh, [back, middle_back, side, middle_front, front])
        for a, b in zip(way, way[1:]):
            out.append(Cone("chest", a, b, thick, thick, k=0.022))
    return both(out)


def vertebrae(flesh, points, bones, size, high, part="skin", k=0.02):
    """Knobs along the back."""
    out = []
    for at, bone in zip(settle(flesh, points), bones):
        out.append(Ball(bone, at, size * V(0.75, 0.9, 1.0) + V(0, high, 0), turn=(0, 0, 0), part=part, k=k))
    return out


def teeth(points, way, long, thick, bone, part="bone"):
    return [
        Cone(bone, p, p + np.asarray(way) * long * (0.75 + 0.5 * ((i * 7) % 5) / 5), thick, thick * 0.12, part=part, k=0.002)
        for i, p in enumerate(points)
    ]


def standard_clips(sk, size, run, walk, sink, idle_pose, lope=None):
    """All clips as `(name, seconds, loops, metres per cycle, pose at 0 to 1)`."""
    base = lambda t: motion.add(motion.stand(t, sink), idle_pose)
    over = lambda f: (lambda t: motion.add(f(t), idle_pose))
    scale = lambda f: (lambda t: scaled(f(t), size))

    def scaled(pose, s):
        out = {}
        for name, value in pose.items():
            value = np.array(value, float)
            if name == "root":
                value = value * s
            elif name.startswith(("step", "reach")):
                value = value * np.array([s, s, s, 1])
            out[name] = value
        return out

    # How far the hips may sink before the floor.
    fall = sk.head[0][2] / size / 0.95
    up = sk.head[3] - sk.head[0]
    lie = 86 - math.degrees(math.atan2(up[1], up[2]))
    return [
        ("idle", 4.0, True, 0.0, base),
        ("search", 5.0, True, 0.0, lambda t: motion.search(t, base)),
        ("walk", 1.0, True, walk["stride"], over(lambda t: motion.gait(t, **walk))),
        ("run", 0.6, True, run["stride"], over(lambda t: motion.gait(t, **run))),
        ("swipe", 1.0, False, 0.0, over(scale(motion.swipe))),
        ("charge", 0.7, False, 0.0, over(scale(motion.crouch_to_charge))),
        ("slam", 1.2, False, 0.0, over(scale(motion.slam))),
        ("stagger", 2.4, True, 0.0, over(scale(motion.stagger))),
        ("struggle", 1.0, True, 0.0, over(scale(motion.struggle))),
        ("die", 1.8, False, 0.0, over(scale(lambda t: motion.die(t, fall, lie)))),
    ]


# ---------------------------------------------------------------- crawler


def crawler():
    j = dict(
        pelvis=(0, -0.13, 0.66), spine=(0, -0.10, 0.80), chest=(0, 0.08, 0.98), neck=(0, 0.27, 1.09),
        head=(0, 0.40, 1.13), jaw=(0, 0.42, 1.09), muzzle=(0, 0.66, 1.06),
        arm=(0.185, 0.17, 1.04), forearm=(0.35, 0.10, 0.76), hand=(0.38, 0.30, 0.50),
        fingers=(0.385, 0.35, 0.41), fingertip=(0.38, 0.41, 0.27),
        thigh=(0.095, -0.13, 0.64), shin=(0.15, 0.10, 0.40), foot=(0.15, -0.10, 0.11), toe=(0.155, 0.03, 0.035),
    )
    r = dict(thigh=0.070, knee=0.042, ankle=0.029, toe=0.020, hips=0.088, waist=0.062, chest=0.150, neck=0.050,
             shoulder=0.058, arm=0.041, elbow=0.033, wrist=0.022, palm=0.030, finger=0.0125)
    shapes = body(j, r)
    shapes += [
        Ball("chest", (0, 0.07, 0.97), (0.140, 0.125, 0.165), turn=(-42, 0, 0), k=0.06),
        Ball("chest", (0, 0.18, 1.045), (0.155, 0.075, 0.080), turn=(-35, 0, 0), k=0.06),
        # Sunken belly.
        Ball("spine", (0, 0.055, 0.80), (0.085, 0.060, 0.090), k=0.05, cut=True),
    ]
    shapes += ribs(shapes, j, r, 6, 0.0095, low=0.05)
    shapes += both([
        Cone("chest", (0.02, 0.245, 1.065), (0.17, 0.19, 1.085), 0.013, 0.012, k=0.02),
        # Shoulder blades and the hip bones.
        Ball("chest", (0.085, 0.02, 1.085), (0.052, 0.022, 0.075), turn=(-48, 12, 0), k=0.022),
        Ball("pelvis", (0.085, -0.075, 0.725), (0.030, 0.035, 0.045), k=0.02),
        # Cords in the neck.
        Cone("neck", (0.045, 0.23, 1.10), (0.035, 0.40, 1.15), 0.012, 0.011, k=0.012),
    ])
    back = [(0, -0.205, 0.70), (0, -0.185, 0.765), (0, -0.155, 0.83), (0, -0.115, 0.89), (0, -0.075, 0.95),
            (0, -0.035, 1.01), (0, 0.02, 1.065), (0, 0.085, 1.11), (0, 0.155, 1.145), (0, 0.225, 1.165), (0, 0.29, 1.18)]
    bones = ["pelvis", "spine", "spine", "spine", "chest", "chest", "chest", "chest", "chest", "neck", "neck"]
    shapes += vertebrae(shapes, back, bones, 0.019, 0.004, k=0.014)
    # A long skull with deep sockets and a wide jaw.
    shapes += [
        Ball("head", (0, 0.425, 1.195), (0.078, 0.120, 0.074), turn=(-8, 0, 0), k=0.03),
        Ball("head", (0, 0.545, 1.150), (0.056, 0.080, 0.042), turn=(-14, 0, 0), k=0.03),
        Cone("head", (0, 0.545, 1.180), (0, 0.615, 1.148), 0.013, 0.010, k=0.012),
        Cone("jaw", (0, 0.45, 1.085), (0, 0.595, 1.060), 0.042, 0.026, k=0.012, part="skin"),
        # The open mouth.
        Ball("head", (0, 0.575, 1.103), (0.046, 0.075, 0.017), turn=(-9, 0, 0), k=0.008, cut=True, part="mouth"),
    ]
    shapes += both([
        Cone("head", (0.012, 0.545, 1.205), (0.066, 0.495, 1.215), 0.017, 0.015, k=0.012),
        Cone("head", (0.060, 0.515, 1.150), (0.072, 0.435, 1.140), 0.014, 0.012, k=0.016),
        Ball("head", (0.036, 0.553, 1.186), (0.023, 0.027, 0.017), k=0.008, cut=True, part="socket"),
        Ball("head", (0.034, 0.538, 1.185), 0.0155, part="eye", k=0.001),
        Ball("head", (0.010, 0.622, 1.150), (0.005, 0.010, 0.005), turn=(-20, 0, 0), k=0.003, cut=True, part="socket"),
        # Ragged ears, laid back.
        Cone("head", (0.070, 0.41, 1.215), (0.105, 0.33, 1.275), 0.018, 0.004, k=0.012),
    ])
    arc = [(math.sin(a) * 0.043, 0.555 + math.cos(a) * 0.066, 0) for a in np.linspace(-1.35, 1.35, 14)]
    shapes += teeth([V(x, y, 1.119 - 0.10 * (y - 0.56)) for x, y, _ in arc], (0, 0.12, -1), 0.024, 0.0048, "head")
    shapes += teeth([V(x * 0.92, y - 0.006, 1.086 - 0.10 * (y - 0.56)) for x, y, _ in arc], (0, 0.18, 1), 0.021, 0.0045, "jaw")
    shapes += claws(j, r, 4, 0.075, 0.050)

    def sculpt(p, n, part):
        soft = 1 - part["bone"] - part["claw"] - part["eye"]
        wrinkle = ridged(p * [1, 1, 2.2], 26, 3, 3) - 0.45
        veins = step(0.90, 0.985, 1 - np.abs(noise(p + 0.02 * np.stack([noise(p, 14, 5), noise(p, 14, 6), noise(p, 14, 7)], -1), 11, 8)))
        warts = step(0.36, 0.16, cells(p, 42, 4)[0]) * step(0.0, 0.35, noise(p, 5, 9))
        return soft * (0.0032 * wrinkle + 0.0024 * veins + 0.0030 * warts + 0.0010 * noise(p, 120, 2)) + part["claw"] * 0.0008 * noise(p * [1, 1, 0.3], 160, 1)

    def color(p, n, deep, part):
        base = mix((0.105, 0.088, 0.092), (0.215, 0.175, 0.160), step(-0.5, 0.7, fbm(p, 6, 4, 11)))
        # Darker on the back, pale and bruised below.
        base = mix(base, (0.040, 0.036, 0.042), 0.75 * step(0.0, 0.9, n[:, 2] - 0.4 * n[:, 1]))
        base = mix(base, (0.16, 0.055, 0.060), 0.55 * step(0.25, 0.8, fbm(p, 9, 3, 21)))
        base = mix(base, (0.085, 0.030, 0.045), 0.5 * step(0.92, 0.99, 1 - np.abs(noise(p, 11, 8))))
        base = mix(base, (0.020, 0.012, 0.014), step(0.15, 1.2, deep))
        base = mix(base, base * 1.7, step(0.1, 0.9, -deep) * 0.7)
        # Mud and blood on hands and feet.
        low = np.maximum(step(0.24, 0.02, p[:, 2]), step(0.50, 0.30, p[:, 2]) * step(0.25, 0.32, np.abs(p[:, 0])))
        base = mix(base, (0.045, 0.026, 0.018), 0.85 * low * step(-0.4, 0.3, noise(p, 16, 5)))
        rough = 0.52 + 0.20 * fbm(p, 20, 3, 4) - 0.12 * step(0.1, 0.8, -deep)
        return base, rough

    sk = motion.Skeleton(j)
    pose = {"arm.R": (-4, 4, 0), "arm.L": (-4, -4, 0)}
    clips = standard_clips(
        sk, 0.52,
        run=dict(stride=2.5, duty=0.36, lift=0.24, sink=0.06, sway=1.0, arms=52, twist=13, bend=38, lean=20),
        walk=dict(stride=1.15, duty=0.62, lift=0.10, sink=0.04, sway=0.9, arms=20, twist=8, bend=22, lean=5),
        sink=0.035, idle_pose=pose,
    )
    return dict(name="crawler", joints=j, shapes=shapes, voxel=0.0036, sculpt=sculpt, color=color, clips=clips,
                skeleton=sk, triangles=9000, reach=0.018, eye=((1.0, 0.55, 0.06), 0.9), soft=0.022)


# ---------------------------------------------------------------- brute


def brute():
    j = dict(
        pelvis=(0, -0.10, 0.98), spine=(0, -0.08, 1.16), chest=(0, 0.06, 1.44), neck=(0, 0.26, 1.67),
        head=(0, 0.40, 1.70), jaw=(0, 0.43, 1.66), muzzle=(0, 0.66, 1.62),
        arm=(0.40, 0.12, 1.60), forearm=(0.62, 0.06, 1.17), hand=(0.66, 0.27, 0.78),
        fingers=(0.665, 0.33, 0.64), fingertip=(0.64, 0.42, 0.46),
        thigh=(0.19, -0.10, 0.94), shin=(0.26, 0.10, 0.54), foot=(0.27, -0.09, 0.14), toe=(0.28, 0.12, 0.05),
    )
    r = dict(thigh=0.155, knee=0.098, ankle=0.066, toe=0.042, hips=0.19, waist=0.185, chest=0.32, neck=0.155,
             shoulder=0.165, arm=0.118, elbow=0.098, wrist=0.068, palm=0.080, finger=0.032)
    shapes = body(j, r)
    shapes += [
        Ball("chest", (0, 0.03, 1.42), (0.34, 0.255, 0.31), turn=(-30, 0, 0), k=0.12),
        Ball("spine", (0, 0.045, 1.13), (0.235, 0.215, 0.215), k=0.10),
        # The hump behind the neck.
        Ball("chest", (0, 0.03, 1.675), (0.30, 0.19, 0.155), turn=(-28, 0, 0), k=0.10),
    ]
    shapes += both([
        Ball("chest", (0.145, 0.235, 1.475), (0.165, 0.085, 0.120), turn=(-20, 0, -14), k=0.045),
        Cone("chest", (0.06, 0.25, 1.70), (0.36, 0.10, 1.68), 0.105, 0.085, k=0.07),
        Ball("chest", (0.235, -0.09, 1.42), (0.115, 0.085, 0.215), turn=(-14, 10, 0), k=0.06),
        *[Ball("spine", (0.070, 0.235, 1.265 - 0.085 * i), (0.062, 0.035, 0.040), k=0.022) for i in range(3)],
        Ball("pelvis", (0.10, -0.23, 0.98), (0.115, 0.10, 0.125), k=0.05),
    ])
    # A small heavy head with an underbite, sunk between the shoulders.
    shapes += [
        Ball("head", (0, 0.435, 1.775), (0.125, 0.145, 0.115), k=0.05),
        Ball("head", (0, 0.545, 1.725), (0.098, 0.085, 0.062), k=0.04),
        Cone("jaw", (0, 0.45, 1.650), (0, 0.615, 1.625), 0.092, 0.066, k=0.02),
        Ball("head", (0, 0.602, 1.680), (0.082, 0.065, 0.016), k=0.010, cut=True, part="mouth"),
        Cone("head", (0, 0.585, 1.785), (0, 0.635, 1.735), 0.024, 0.026, k=0.02),
    ]
    shapes += both([
        Cone("head", (0.010, 0.565, 1.812), (0.105, 0.500, 1.820), 0.032, 0.028, k=0.02),
        Cone("head", (0.095, 0.53, 1.735), (0.118, 0.42, 1.725), 0.026, 0.022, k=0.025),
        Ball("head", (0.053, 0.585, 1.777), (0.028, 0.030, 0.019), k=0.010, cut=True, part="socket"),
        Ball("head", (0.052, 0.565, 1.776), 0.0195, part="eye", k=0.001),
        Cone("jaw", (0.058, 0.640, 1.655), (0.070, 0.662, 1.735), 0.0135, 0.0025, part="bone", k=0.004),
        Cone("jaw", (0.030, 0.660, 1.655), (0.034, 0.672, 1.700), 0.0095, 0.002, part="bone", k=0.004),
        Cone("head", (0.075, 0.625, 1.700), (0.080, 0.632, 1.655), 0.010, 0.002, part="bone", k=0.004),
        # Broken horns.
        Cone("head", (0.095, 0.40, 1.850), (0.165, 0.35, 1.925), 0.032, 0.022, part="bone", k=0.012),
        Cone("head", (0.165, 0.35, 1.925), (0.180, 0.39, 2.000), 0.022, 0.006, part="bone", k=0.008),
    ])
    spines = [(0, -0.20, 1.30, 0.13), (0, -0.215, 1.43, 0.20), (0, -0.175, 1.57, 0.27), (0, -0.105, 1.70, 0.29), (0, -0.01, 1.795, 0.24), (0, 0.10, 1.83, 0.16)]
    for i, (x, y, z, long) in enumerate(spines):
        way = V(0, -0.72 + 0.10 * i, 0.70 + 0.05 * i)
        shapes.append(Cone("chest", (x, y, z), V(x, y, z) + way * long, 0.034, 0.005, part="bone", k=0.022))
        if 0 < i < 5:
            side = V(0.17, 0.02, -0.035)
            shapes += both([Cone("chest", V(x, y, z) + side, V(x, y, z) + side + (way + V(0.35, 0, 0)) * long * 0.62, 0.027, 0.004, part="bone", k=0.020)])
    shapes += claws(j, r, 4, 0.13, 0.075)

    def sculpt(p, n, part):
        soft = 1 - part["bone"] - part["claw"] - part["eye"]
        a, b = cells(p + 0.012 * np.stack([noise(p, 9, 1), noise(p, 9, 2), noise(p, 9, 3)], -1), 24, 4)
        plates = step(0.03, 0.22, b - a) * step(-0.3, 0.6, n[:, 2] - n[:, 1])
        folds = ridged(p * [1, 1, 2.0], 9, 4, 6) - 0.45
        scars = step(0.955, 0.995, 1 - np.abs(noise(p * [1, 1, 0.45], 7, 18)))
        return soft * (0.0075 * plates + 0.0085 * folds - 0.007 * scars + 0.0022 * noise(p, 70, 2)) + (part["bone"] + part["claw"]) * 0.004 * ridged(p * [1, 1, 0.5], 40, 2, 3)

    def color(p, n, deep, part):
        base = mix((0.105, 0.052, 0.040), (0.215, 0.115, 0.085), step(-0.5, 0.6, fbm(p, 4, 4, 11)))
        base = mix(base, (0.034, 0.027, 0.028), 0.85 * step(-0.1, 0.8, n[:, 2] - 0.6 * n[:, 1]))
        base = mix(base, (0.26, 0.10, 0.075), 0.5 * step(0.955, 0.995, 1 - np.abs(noise(p * [1, 1, 0.45], 7, 18))))
        base = mix(base, (0.018, 0.012, 0.012), step(0.1, 1.1, deep))
        base = mix(base, base * 1.8, step(0.1, 0.9, -deep) * 0.6)
        base = mix(base, (0.050, 0.032, 0.020), 0.8 * step(0.45, 0.05, p[:, 2]) * step(-0.4, 0.3, noise(p, 9, 5)))
        return base, 0.60 + 0.20 * fbm(p, 14, 3, 4) - 0.10 * step(0.1, 0.8, -deep)

    sk = motion.Skeleton(j)
    pose = {"arm.R": (0, -5, 0), "arm.L": (0, 5, 0)}
    clips = standard_clips(
        sk, 0.85,
        run=dict(stride=2.5, duty=0.46, lift=0.24, width=0.0, sink=0.09, sway=2.2, arms=30, twist=12, bend=34, lean=16),
        walk=dict(stride=1.45, duty=0.64, lift=0.14, sink=0.06, sway=2.2, arms=16, twist=9, bend=22, lean=6),
        sink=0.05, idle_pose=pose,
    )
    return dict(name="brute", joints=j, shapes=shapes, voxel=0.0062, sculpt=sculpt, color=color, clips=clips,
                skeleton=sk, triangles=9000, reach=0.03, eye=((1.0, 0.22, 0.04), 0.9), soft=0.045)


# ---------------------------------------------------------------- bosses


def giant(high=1.0):
    return dict(
        pelvis=(0, -0.10, 1.32), spine=(0, -0.09, 1.55), chest=(0, 0.03, 1.98), neck=(0, 0.20, 2.42),
        head=(0, 0.32, 2.56), jaw=(0, 0.36, 2.50), muzzle=(0, 0.62, 2.48),
        arm=(0.64, 0.05, 2.34), forearm=(0.95, -0.02, 1.68), hand=(1.00, 0.24, 1.10),
        fingers=(1.00, 0.31, 0.88), fingertip=(0.96, 0.44, 0.62),
        thigh=(0.29, -0.10, 1.26), shin=(0.38, 0.12, 0.72), foot=(0.39, -0.08, 0.18), toe=(0.40, 0.20, 0.07),
    )


GIANT = dict(thigh=0.215, knee=0.145, ankle=0.105, toe=0.065, hips=0.27, waist=0.24, chest=0.46, neck=0.19,
             shoulder=0.235, arm=0.170, elbow=0.145, wrist=0.105, palm=0.125, finger=0.050)


def giant_clips(sk, pose, fast=1.0):
    return standard_clips(
        sk, 1.12,
        run=dict(stride=3.0 * fast, duty=0.48, lift=0.30, sink=0.13, sway=2.8, arms=30, twist=13, bend=32, lean=14),
        walk=dict(stride=1.9, duty=0.66, lift=0.18, sink=0.08, sway=2.8, arms=14, twist=9, bend=20, lean=5),
        sink=0.07, idle_pose=pose,
    )


def warden():
    """Grown together from the timbers of a wreck."""
    j, r = giant(), dict(GIANT, thigh=0.185, knee=0.125, waist=0.19, arm=0.140, elbow=0.120)
    shapes = body(j, r)
    for s in shapes:
        s.part = "wood"
    rng = np.random.default_rng(5)
    shapes += [
        Ball("chest", (0, 0.0, 1.98), (0.40, 0.29, 0.40), turn=(-16, 0, 0), part="wood", k=0.10),
        Ball("spine", (0, -0.02, 1.62), (0.22, 0.18, 0.24), part="wood", k=0.08),
        # A hollow in the chest, where something glows.
        Ball("chest", (0, 0.30, 1.98), (0.20, 0.17, 0.27), k=0.03, cut=True, part="socket"),
        Ball("chest", (0, 0.13, 1.96), (0.085, 0.070, 0.105), part="eye", k=0.01),
    ]
    # Ribs of a ship around the chest.
    for i in range(5):
        z = 2.30 - i * 0.155
        wide = 0.47 - 0.028 * abs(i - 1)
        ring = [V(math.sin(a) * wide, math.cos(a) * wide * 0.86 + 0.02, z - 0.05 * math.cos(a)) for a in np.linspace(0.20, 2.75, 8)]
        for a, b in zip(ring, ring[1:]):
            shapes += both([Box("chest", (a + b) / 2, (np.linalg.norm(b - a) / 2 + 0.012, 0.024, 0.046),
                                turn=(0, 0, math.degrees(math.atan2(b[1] - a[1], b[0] - a[0]))), round=0.010, part="plank", k=0.006)])
    # Planks nailed and grown over shoulders, arms and legs.
    for bone, a, b, out, count, size in [
        ("arm.R", "arm", "forearm", 0.16, 6, 0.22), ("forearm.R", "forearm", "hand", 0.135, 6, 0.21),
        ("thigh.R", "thigh", "shin", 0.18, 5, 0.19), ("shin.R", "shin", "foot", 0.125, 5, 0.18),
    ]:
        a, b = V(*j[a]), V(*j[b])
        way = (b - a) / np.linalg.norm(b - a)
        side = np.cross(way, V(0, 1, 0))
        side /= np.linalg.norm(side)
        front = np.cross(side, way)
        for i in range(count):
            angle = i / count * 2 * math.pi + 0.4
            normal = side * math.cos(angle) + front * math.sin(angle)
            at = toward(a, b, 0.30 + 0.45 * rng.random()) + normal * out
            across = np.cross(way, normal)
            tilt = way + across * rng.uniform(-0.18, 0.18)
            tilt /= np.linalg.norm(tilt)
            m = np.stack([np.cross(tilt, normal), normal, tilt], 1)
            box = Box(bone, at, (0.050 + 0.025 * rng.random(), 0.019, size * rng.uniform(0.75, 1.15)), round=0.006, part="plank", k=0.006)
            box.turn = m.astype(np.float32)
            # Both sides differ, as things do that grew.
            shapes.append(box)
            other = mirrored(box)
            other.at = other.at + V(0, rng.uniform(-0.02, 0.02), rng.uniform(-0.08, 0.08)).astype(np.float32)
            shapes.append(other)
    shapes += both([
        Box("chest", (0.50, 0.00, 2.56), (0.24, 0.16, 0.030), turn=(6, 24, 8), round=0.008, part="plank", k=0.008),
        Box("chest", (0.56, 0.04, 2.49), (0.23, 0.19, 0.028), turn=(-5, 34, -6), round=0.008, part="plank", k=0.008),
    ])
    # The stump of a mast and torn stays on its back.
    shapes += [
        Cone("chest", (0.20, -0.30, 1.75), (0.42, -0.46, 3.02), 0.088, 0.070, part="plank", k=0.03),
        Cone("chest", (0.42, -0.46, 3.02), (0.47, -0.45, 3.20), 0.055, 0.010, part="plank", k=0.01),
        Cone("chest", (0.12, -0.44, 2.72), (0.70, -0.42, 2.84), 0.036, 0.024, part="plank", k=0.01),
        Cone("chest", (-0.25, -0.26, 2.0), (-0.52, -0.52, 2.86), 0.058, 0.014, part="plank", k=0.02),
        Cone("chest", (-0.05, -0.28, 1.7), (-0.20, -0.66, 2.46), 0.046, 0.010, part="plank", k=0.02),
    ]
    rope = [V(math.cos(t * 5) * 0.40, math.sin(t * 5) * 0.31, 1.70 + 0.13 * t) for t in np.linspace(0, 2.5, 34)]
    shapes += [Cone("spine" if a[2] < 1.85 else "chest", a, b, 0.021, 0.021, part="rope", k=0.004) for a, b in zip(rope, rope[1:])]
    # A figurehead's face: cracked wood with burning eyes and a jaw of splinters.
    shapes += [
        Ball("head", (0, 0.36, 2.70), (0.165, 0.195, 0.195), part="wood", k=0.05),
        Cone("head", (0, 0.50, 2.74), (0, 0.585, 2.63), 0.034, 0.038, part="wood", k=0.02),
        Cone("jaw", (0, 0.38, 2.49), (0, 0.555, 2.475), 0.105, 0.068, part="wood", k=0.015),
        Ball("head", (0, 0.535, 2.560), (0.105, 0.09, 0.030), k=0.012, cut=True, part="mouth"),
    ]
    shapes += both([
        Cone("head", (0.015, 0.530, 2.815), (0.150, 0.455, 2.855), 0.034, 0.026, part="wood", k=0.02),
        Ball("head", (0.078, 0.525, 2.752), (0.046, 0.050, 0.034), k=0.012, cut=True, part="socket"),
        Ball("head", (0.076, 0.490, 2.750), 0.031, part="eye", k=0.001),
        Cone("head", (0.13, 0.32, 2.84), (0.29, 0.20, 3.02), 0.034, 0.018, part="wood", k=0.02),
        Cone("head", (0.29, 0.20, 3.02), (0.27, 0.13, 3.20), 0.018, 0.004, part="wood", k=0.008),
        Cone("head", (0.22, 0.25, 2.94), (0.36, 0.27, 3.06), 0.017, 0.004, part="wood", k=0.008),
    ])
    arc = [V(math.sin(a) * 0.092, 0.475 + math.cos(a) * 0.115, 0) for a in np.linspace(-1.2, 1.2, 9)]
    shapes += teeth([p + V(0, 0, 2.592) for p in arc], (0, 0.1, -1), 0.050, 0.013, "head", part="plank")
    shapes += teeth([p + V(0, -0.01, 2.520) for p in arc], (0, 0.15, 1), 0.046, 0.012, "jaw", part="plank")
    shapes += claws(j, r, 4, 0.20, 0.10, part="plank")

    def fibres(p):
        # Grain runs along the limbs, which mostly stand upright.
        bend = 0.05 * np.stack([noise(p, 3, 1), noise(p, 3, 2), 0 * p[:, 0]], -1)
        q = (p + bend) * [1, 1, 0.09]
        return ridged(q, 26, 3, 6), noise(q, 60, 7)

    def sculpt(p, n, part):
        wood = part["wood"] + part["skin"] + part["plank"]
        grain, fine = fibres(p)
        cracks = step(0.93, 0.99, 1 - np.abs(noise((p + 0.03 * noise(p, 5, 3)[:, None]) * [1, 1, 0.14], 17, 9)))
        d = cells(p, 26, 14)[0]
        shells = step(0.42, 0.20, d) * (1 - 0.8 * step(0.17, 0.06, d)) * step(0.15, 0.4, noise(p, 2.4, 19)) * step(2.4, 1.2, p[:, 2])
        twist = np.sin((p[:, 2] * 3 + np.arctan2(p[:, 1], p[:, 0]) * 0.35) * 90)
        return wood * (0.011 * (grain - 0.5) + 0.003 * fine - 0.016 * cracks) + 0.016 * shells + part["rope"] * 0.004 * twist

    def color(p, n, deep, part):
        grain, fine = fibres(p)
        base = mix((0.055, 0.044, 0.033), (0.175, 0.140, 0.100), step(0.15, 0.95, grain + 0.25 * fbm(p, 3, 3, 4)))
        base = mix(base, mix((0.10, 0.085, 0.065), (0.27, 0.225, 0.165), grain), part["plank"])
        moss = step(0.05, 0.5, fbm(p, 4, 4, 31) + 0.45 * n[:, 2] - 0.1)
        base = mix(base, (0.040, 0.070, 0.020), 0.75 * moss)
        d = cells(p, 26, 14)[0]
        shells = step(0.42, 0.30, d) * step(0.15, 0.4, noise(p, 2.4, 19)) * step(2.4, 1.2, p[:, 2])
        base = mix(base, (0.36, 0.34, 0.29), 0.8 * shells)
        base = mix(base, (0.23, 0.17, 0.10), part["rope"])
        base = mix(base, (0.010, 0.008, 0.007), step(0.1, 1.2, deep))
        base = mix(base, base * 1.7, step(0.15, 0.9, -deep) * 0.6)
        return base, 0.78 + 0.15 * fine - 0.35 * step(0.3, 0.7, fbm(p, 3, 3, 40)) * step(1.6, 0.3, p[:, 2])

    sk = motion.Skeleton(j)
    return dict(name="warden", joints=j, shapes=shapes, voxel=0.0085, sculpt=sculpt, color=color,
                clips=giant_clips(sk, {"arm.R": (0, -4, 0), "arm.L": (0, 4, 0)}), skeleton=sk, triangles=15000,
                reach=0.045, eye=((1.0, 0.34, 0.05), 1.0), soft=0.05)


def golem():
    """Rock from the sea floor, overgrown with coral."""
    j, r = giant(), dict(GIANT, thigh=0.24, shoulder=0.29, arm=0.205, elbow=0.185, wrist=0.145, waist=0.30, neck=0.21)
    shapes = body(j, r)
    for s in shapes:
        s.part = "rock"
    rng = np.random.default_rng(11)
    shapes += [
        Ball("chest", (0, -0.02, 2.02), (0.56, 0.42, 0.48), turn=(-14, 0, 0), part="rock", k=0.12),
        Ball("spine", (0, -0.02, 1.58), (0.38, 0.31, 0.29), part="rock", k=0.10),
        Ball("chest", (0, -0.12, 2.38), (0.47, 0.30, 0.22), part="rock", k=0.10),
    ]
    # Boulders pressed into the body.
    lumps = []
    for bone, at, size in [
        ("arm.R", (0.70, 0.05, 2.44), 0.27), ("arm.R", (0.84, 0.08, 2.12), 0.20), ("forearm.R", (1.00, 0.02, 1.62), 0.215),
        ("forearm.R", (1.03, 0.16, 1.32), 0.205), ("chest", (0.30, 0.30, 2.18), 0.24), ("chest", (0.34, 0.24, 1.86), 0.20),
        ("spine", (0.20, 0.24, 1.58), 0.17), ("chest", (0.34, -0.32, 2.12), 0.25), ("thigh.R", (0.40, 0.02, 1.10), 0.21),
        ("shin.R", (0.42, 0.13, 0.62), 0.165), ("shin.R", (0.42, 0.02, 0.34), 0.155), ("hand.R", (1.02, 0.27, 0.98), 0.165),
    ]:
        lumps.append(Box(bone, at, size * V(0.62, 0.56, 0.60) * (0.85 + 0.3 * rng.random()), turn=rng.uniform(-40, 40, 3),
                         round=size * 0.30, part="rock", k=0.035))
    shapes += both(lumps)
    # The face: a brow of stone over a deep slit.
    shapes += [
        Ball("head", (0, 0.36, 2.66), (0.215, 0.215, 0.205), part="rock", k=0.07),
        Box("head", (0, 0.49, 2.775), (0.185, 0.080, 0.050), turn=(-14, 0, 0), round=0.030, part="rock", k=0.03),
        Cone("jaw", (0, 0.38, 2.47), (0, 0.54, 2.455), 0.145, 0.115, part="rock", k=0.02),
        Ball("head", (0, 0.575, 2.555), (0.135, 0.09, 0.024), k=0.012, cut=True, part="mouth"),
    ]
    shapes += both([
        Ball("head", (0.085, 0.560, 2.705), (0.056, 0.060, 0.034), k=0.012, cut=True, part="socket"),
        Ball("head", (0.082, 0.520, 2.702), 0.036, part="eye", k=0.001),
    ])

    def grow(bone, at, way, long, thick, depth):
        at, way = V(*at) if not isinstance(at, np.ndarray) else at, np.asarray(way, float)
        way = way / np.linalg.norm(way)
        end = at + way * long
        out = [Cone(bone, at, end, thick, thick * 0.78, part="coral", k=0.022)]
        if depth == 0:
            return out + [Ball(bone, end, thick * 1.05, part="coral", k=0.01)]
        for i in range(2 if depth < 3 else 3):
            turn = rng.normal(0, 0.55, 3)
            out += grow(bone, end, way + turn + V(0, 0, 0.18), long * rng.uniform(0.6, 0.85), thick * 0.74, depth - 1)
        return out

    for bone, at, way, long, thick in [
        ("chest", (0.42, -0.22, 2.42), (0.4, -0.4, 1), 0.22, 0.052), ("chest", (-0.30, -0.32, 2.45), (-0.3, -0.5, 1), 0.27, 0.058),
        ("chest", (0.05, -0.38, 2.40), (0.1, -0.6, 1), 0.25, 0.055), ("arm.L", (-0.78, 0.0, 2.50), (-0.5, 0, 1), 0.18, 0.046),
        ("arm.R", (0.88, -0.05, 2.42), (0.9, -0.2, 0.7), 0.15, 0.040), ("forearm.L", (-1.10, -0.08, 1.55), (-1, -0.6, 0.2), 0.14, 0.036),
        ("head", (0.12, 0.30, 2.82), (0.4, -0.2, 1), 0.12, 0.030), ("head", (-0.10, 0.28, 2.84), (-0.4, -0.3, 1), 0.14, 0.032),
    ]:
        shapes += grow(bone, at, way, long, thick, 3 if thick > 0.05 else 2)
    shapes += claws(j, dict(r, finger=0.072, palm=0.150), 3, 0.17, 0.12, part="rock")

    def sculpt(p, n, part):
        rock = part["rock"] + part["skin"]
        a, b = cells(p + 0.03 * noise(p, 4, 2)[:, None], 6.5, 3)
        split = step(0.10, 0.0, b - a)
        d = cells(p, 34, 8)[0]
        pits = step(0.36, 0.12, d) * step(-0.2, 0.4, noise(p, 3, 6))
        bumps = step(0.45, 0.05, cells(p, 55, 9)[0])
        return rock * (0.020 * fbm(p, 9, 5, 1) - 0.022 * split - 0.010 * pits) + part["coral"] * (0.0085 * bumps + 0.004 * noise(p, 40, 3))

    def color(p, n, deep, part):
        base = mix((0.070, 0.074, 0.076), (0.205, 0.190, 0.175), step(-0.5, 0.6, fbm(p, 5, 5, 11)))
        crust = step(0.05, 0.45, fbm(p, 3.2, 4, 21))
        base = mix(base, mix((0.36, 0.10, 0.115), (0.46, 0.20, 0.10), step(-0.3, 0.3, noise(p, 5, 9))), 0.75 * crust)
        base = mix(base, (0.035, 0.075, 0.045), 0.75 * step(0.1, 0.5, fbm(p, 4, 4, 33) + 0.35 * n[:, 2] - 0.1))
        coral = mix((0.52, 0.075, 0.055), (0.78, 0.30, 0.16), step(0.45, 0.05, cells(p, 55, 9)[0]))
        base = mix(base, coral, part["coral"])
        base = mix(base, (0.010, 0.012, 0.013), step(0.1, 1.2, deep) * (1 - 0.5 * part["coral"]))
        base = mix(base, base * 1.6, step(0.15, 0.9, -deep) * 0.6)
        return base, 0.55 + 0.25 * fbm(p, 11, 3, 4)

    sk = motion.Skeleton(j)
    return dict(name="golem", joints=j, shapes=shapes, voxel=0.0090, sculpt=sculpt, color=color,
                clips=giant_clips(sk, {"arm.R": (0, -8, 0), "arm.L": (0, 8, 0)}, 0.9), skeleton=sk, triangles=15000,
                reach=0.05, eye=((0.12, 0.85, 1.0), 1.0), soft=0.05)


def lord():
    """An ancient king in stone and gold."""
    j, r = giant(), dict(GIANT, waist=0.215, thigh=0.205)
    shapes = body(j, r)
    for s in shapes:
        s.part = "flesh"
    shapes += [
        Ball("chest", (0, 0.0, 2.02), (0.45, 0.31, 0.40), turn=(-12, 0, 0), part="flesh", k=0.10),
        Ball("spine", (0, 0.0, 1.62), (0.25, 0.21, 0.25), part="flesh", k=0.08),
        # Collar, belt and the plate on the chest.
        Box("chest", (0, 0.305, 2.04), (0.155, 0.030, 0.155), turn=(-10, 45, 0), round=0.014, part="gold", k=0.008),
        Ball("chest", (0, 0.350, 2.045), (0.068, 0.036, 0.068), part="eye", k=0.004),
        Cone("pelvis", (0, 0.20, 1.36), (0, 0.215, 1.02), 0.060, 0.105, part="cloth", k=0.02),
        Box("pelvis", (0, 0.245, 1.38), (0.115, 0.032, 0.085), round=0.02, part="gold", k=0.008),
    ]
    for i in range(20):
        a, b = (2 * math.pi * k / 20 for k in (i, i + 1))
        shapes.append(Cone("pelvis", (math.sin(a) * 0.315, math.cos(a) * 0.235 - 0.07, 1.385), (math.sin(b) * 0.315, math.cos(b) * 0.235 - 0.07, 1.385), 0.046, part="gold", k=0.006))
        shapes.append(Cone("chest", (math.sin(a) * 0.330, math.cos(a) * 0.285 + 0.06, 2.375 - 0.07 * math.cos(a)), (math.sin(b) * 0.330, math.cos(b) * 0.285 + 0.06, 2.375 - 0.07 * math.cos(b)), 0.050, part="gold", k=0.006))
    right = [
        Ball("chest", (0.205, 0.225, 2.10), (0.205, 0.105, 0.160), turn=(-10, 0, -12), part="flesh", k=0.04),
        *[Ball("spine", (0.085, 0.200, 1.76 - 0.105 * i), (0.076, 0.045, 0.050), part="flesh", k=0.022) for i in range(3)],
        # Layered shoulder plates with a spike.
        Ball("arm.R", (0.70, 0.04, 2.45), (0.300, 0.265, 0.155), turn=(0, 22, 0), part="gold", k=0.006),
        Ball("arm.R", (0.76, 0.04, 2.33), (0.275, 0.245, 0.140), turn=(0, 32, 0), part="gold", k=0.006),
        Ball("arm.R", (0.80, 0.03, 2.21), (0.245, 0.220, 0.120), turn=(0, 40, 0), part="gold", k=0.006),
        Cone("arm.R", (0.78, 0.03, 2.56), (0.96, 0.0, 2.86), 0.056, 0.008, part="gold", k=0.012),
        # Bracers and greaves.
        Cone("forearm.R", toward(j["forearm"], j["hand"], 0.35), toward(j["forearm"], j["hand"], 0.88), 0.180, 0.142, part="gold", k=0.006),
        Cone("shin.R", toward(j["shin"], j["foot"], 0.18) + V(0, 0.02, 0), toward(j["shin"], j["foot"], 0.82) + V(0, 0.02, 0), 0.172, 0.138, part="gold", k=0.006),
        Ball("shin.R", (0.38, 0.225, 0.74), (0.105, 0.070, 0.125), part="gold", k=0.008),
        Cone("pelvis", (0.21, 0.07, 1.36), (0.30, 0.13, 0.98), 0.115, 0.155, part="cloth", k=0.03),
        Cone("pelvis", (0.17, -0.22, 1.36), (0.24, -0.27, 0.92), 0.120, 0.165, part="cloth", k=0.03),
    ]
    shapes += both(right)
    # A golden mask without a mouth, and a crown of horns.
    shapes += [
        Ball("head", (0, 0.32, 2.72), (0.170, 0.190, 0.205), part="flesh", k=0.05),
        Ball("head", (0, 0.40, 2.705), (0.160, 0.155, 0.225), part="gold", k=0.006),
        Cone("jaw", (0, 0.40, 2.52), (0, 0.515, 2.485), 0.090, 0.045, part="gold", k=0.02),
        Cone("head", (0, 0.545, 2.785), (0, 0.585, 2.645), 0.021, 0.028, part="gold", k=0.014),
        *[Box("head", (0.030 * (i - 2), 0.565 - 0.010 * abs(i - 2), 2.535), (0.0065, 0.05, 0.040), round=0.003, k=0.003, cut=True, part="mouth") for i in range(5)],
    ]
    shapes += both([
        Cone("head", (0.012, 0.555, 2.815), (0.135, 0.485, 2.850), 0.021, 0.016, part="gold", k=0.010),
        Ball("head", (0.070, 0.560, 2.760), (0.046, 0.055, 0.021), turn=(0, -14, 0), k=0.008, cut=True, part="socket"),
        Ball("head", (0.068, 0.515, 2.757), 0.032, part="eye", k=0.001),
        *[Cone("head", a, b, ra, rb, part="gold", k=0.010) for a, b, ra, rb in [
            ((0.13, 0.30, 2.88), (0.31, 0.22, 3.02), 0.058, 0.046), ((0.31, 0.22, 3.02), (0.42, 0.24, 3.21), 0.046, 0.032),
            ((0.42, 0.24, 3.21), (0.40, 0.34, 3.42), 0.032, 0.005), ((0.075, 0.33, 2.92), (0.125, 0.28, 3.17), 0.032, 0.005)]],
    ])
    shapes.append(Cone("head", (0, 0.36, 2.93), (0, 0.33, 3.24), 0.036, 0.005, part="gold", k=0.010))
    shapes += claws(j, r, 4, 0.16, 0.085, part="gold")

    def ornament(p):
        """Bands and small squares, worked into the metal."""
        bands = np.abs((p[:, 2] * 9) % 1 - 0.5) * 2
        steps_ = np.sign(np.sin(np.arctan2(p[:, 0], p[:, 1] - 0.05) * 22)) * np.sign(np.sin(p[:, 2] * 9 * 2 * math.pi))
        return step(0.86, 0.94, bands), step(-0.2, 0.2, steps_) * step(0.72, 0.62, bands)

    def sculpt(p, n, part):
        flesh, gold = part["flesh"] + part["skin"], part["gold"]
        a, b = cells(p + 0.025 * noise(p, 5, 2)[:, None], 9, 3)
        cracks = step(0.055, 0.0, b - a) * step(-0.3, 0.2, noise(p, 2.5, 8))
        line, square = ornament(p)
        dents = cells(p, 13, 5)[0]
        folds = np.sin(np.arctan2(p[:, 0], p[:, 1] + 0.05) * 26 + 3 * noise(p, 3, 4))
        return (flesh * (0.007 * fbm(p, 14, 4, 1) - 0.016 * cracks)
                + gold * (0.006 * line + 0.0035 * square - 0.006 * step(0.35, 0.0, dents) + 0.001 * noise(p, 60, 4))
                + part["cloth"] * (0.018 * folds * step(1.45, 1.15, p[:, 2]) + 0.004 * noise(p, 30, 3)))

    def color(p, n, deep, part):
        base = mix((0.070, 0.068, 0.078), (0.165, 0.155, 0.165), step(-0.5, 0.6, fbm(p, 5, 5, 11)))
        a, b = cells(p + 0.025 * noise(p, 5, 2)[:, None], 9, 3)
        gold = mix((0.62, 0.36, 0.085), (0.90, 0.60, 0.21), step(-0.4, 0.5, fbm(p, 8, 4, 5)))
        dirt = np.clip(step(0.0, 0.9, deep) + 0.8 * step(0.12, 0.5, fbm(p, 5, 4, 15)), 0, 1)
        gold = mix(gold, (0.085, 0.10, 0.070), 0.8 * dirt)
        base = mix(base, gold, part["gold"])
        base = mix(base, mix((0.13, 0.018, 0.020), (0.055, 0.010, 0.014), step(-0.3, 0.4, fbm(p, 6, 3, 3))), part["cloth"])
        base = mix(base, (0.012, 0.010, 0.012), step(0.2, 1.3, deep) * (1 - 0.6 * part["gold"]))
        base = mix(base, base * 1.5, step(0.15, 0.9, -deep) * 0.6)
        rough = 0.66 + 0.18 * fbm(p, 14, 3, 4)
        return base, rough * (1 - part["gold"]) + part["gold"] * (0.30 + 0.40 * dirt) + 0.2 * part["cloth"]

    sk = motion.Skeleton(j)
    return dict(name="lord", joints=j, shapes=shapes, voxel=0.0085, sculpt=sculpt, color=color,
                clips=giant_clips(sk, {"chest": (3, 0, 0)}, 1.1), skeleton=sk, triangles=15000, reach=0.045,
                eye=((1.0, 0.60, 0.12), 1.0), soft=0.05)


ALL = [crawler, brute, warden, golem, lord]

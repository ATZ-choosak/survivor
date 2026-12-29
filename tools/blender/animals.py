"""Animals of the forest and of the sea: a deer, a boar, a shark and a turtle.

They have the same bones as the creatures. On four legs the arms are the front legs. In the water
the bones of the right leg are the tail, and the arms are the fins."""

import math

import numpy as np

import motion
from creatures import V, toward
from kit import Ball, Cone, both, cells, fbm, mix, noise, ridged, step

wave = lambda t, shift=0.0: math.sin(2 * math.pi * (t + shift))


class Beast(motion.Skeleton):
    """Front knees bend forward and hind ones back."""

    bends = (-1.0, 1.0)


def legs(t, stride, duty, lift, order):
    """Four hooves that stay where they are put down. `order` is when each one starts."""
    pose = {}
    for key, start in zip(("step.R", "reach.R", "step.L", "reach.L"), order):
        phase = (t + start) % 1
        half = stride * duty / 2
        if phase < duty:
            u = phase / duty
            pose[key] = (0, half - 2 * half * u, 0, -30 * max(0, u - 0.8) / 0.2)
        else:
            u = (phase - duty) / (1 - duty)
            ease = u * u * (3 - 2 * u)
            pose[key] = (0, -half + 2 * half * ease, lift * math.sin(math.pi * u), -55 * math.sin(math.pi * u) ** 0.7 - 30 * (1 - u) ** 3)
    return pose


STILL = {k: (0, 0, 0, 0) for k in ("step.R", "step.L", "reach.R", "reach.L")}


def beast_clips(size, down, walk, run):
    """`down` turns neck and head to the grass."""

    def idle(t):
        air = wave(2 * t)
        return {**STILL, "root": (0.008 * wave(t), 0, 0.004 * air), "spine": (0.6 * air, 0, 0),
                "neck": (2 * wave(t, 0.1), 0, 9 * wave(t, 0.3)), "head": (3 * wave(2 * t, 0.2), 0, 12 * wave(t, 0.22))}

    def graze(t):
        low = motion.keys([(0, {}), (0.14, {"neck": (down[0], 0, 0), "head": (down[1], 0, 0), "chest": (down[2], 0, 0)}),
                           (0.80, {"neck": (down[0] - 2, 0, 0), "head": (down[1], 0, 0), "chest": (down[2], 0, 0)}), (1, {})], t)
        chew = step(0.14, 0.2, t) * step(0.80, 0.74, t)
        return motion.add(low, {**STILL, "jaw": (-9 * chew * max(0, wave(12 * t)), 0, 0),
                                "neck": (0, 0, 7 * chew * wave(2 * t)), "head": (3 * chew * wave(6 * t), 0, 0)})

    def walks(t):
        pose = legs(t, order=(0, 0.75, 0.5, 0.25), **walk)
        nod = wave(2 * t, 0.1)
        return {**pose, "root": (0.012 * wave(t), 0, -0.012 * size + 0.008 * wave(2 * t)), "pelvis": (0, 1.5 * wave(t), 2 * wave(t)),
                "chest": (0, 0, -3 * wave(t)), "neck": (4 * nod - 6, 0, 0), "head": (-2 * nod + 4, 0, 0)}

    def runs(t):
        pose = legs(t, order=(0.0, 0.45, 0.88, 0.33), **run)
        bound = wave(t, 0.05)
        return {**pose, "root": (0, 0, (0.05 * wave(t, -0.22) - 0.03) * size), "pelvis": (-9 * bound, 0, 0), "spine": (6 * bound, 0, 0),
                "chest": (9 * bound, 0, 0), "neck": (-14 - 8 * bound, 0, 0), "head": (10 + 4 * bound, 0, 0)}

    def gore(t):
        return motion.keys([
            (0, STILL),
            (0.42, {**STILL, "root": (0, -0.09, -0.07), "chest": (-10, 0, 0), "neck": (-38, 0, 0), "head": (-10, 0, 0)}),
            (0.55, {**STILL, "root": (0, 0.16, -0.02), "chest": (6, 0, 0), "neck": (14, 0, 8), "head": (26, 0, 6)}),
            (1, STILL)], t)

    def ready(t):
        paw = max(0, wave(2 * t))
        return motion.add(motion.keys([(0, STILL), (0.5, {**STILL, "root": (0, -0.06, -0.06), "neck": (-30, 0, 0), "head": (-6, 0, 0)}),
                                       (1, {**STILL, "root": (0, -0.09, -0.08), "neck": (-34, 0, 0), "head": (-8, 0, 0)})], t),
                          {"reach.R": (0, 0.08 * paw, 0.12 * paw, -40 * paw)})

    def dazed(t):
        return {**STILL, "root": (0.04 * wave(t), 0, -0.07), "pelvis": (0, 4 * wave(t), 0), "neck": (-32 + 6 * wave(t, 0.2), 0, 12 * wave(t, 0.1)),
                "head": (-8, 8 * wave(t), 0)}

    def kicks(t):
        return {**STILL, "root": (0.04 * wave(3 * t), 0, 0.02 * wave(2 * t)), "spine": (0, 0, 8 * wave(3 * t)), "neck": (10 * wave(2 * t), 0, 18 * wave(3 * t)),
                "head": (10, 0, -12 * wave(3 * t))}

    def falls(t):
        limp = lambda a: {f"{b}.{s}": (x * a, 0, 0) for s in "RL" for b, x in (("arm", 12), ("forearm", -22), ("thigh", -8), ("shin", 16))}
        return motion.keys([
            (0, {}), (0.25, {"root": (0.03, 0, -0.10 * size), "pelvis": (0, 14, 0), "neck": (-18, 0, 0), **limp(0.8)}),
            (0.62, {"root": (0.20 * size, 0, -0.70 * size), "pelvis": (0, 86, 0), "neck": (-12, 0, -6), "head": (0, 0, 6), **limp(1.6)}),
            (0.72, {"root": (0.21 * size, 0, -0.67 * size), "pelvis": (0, 82, 0), "neck": (-8, 0, 8), "head": (0, 0, 4), **limp(1.3)}),
            (1, {"root": (0.21 * size, 0, -0.71 * size), "pelvis": (0, 87, 0), "neck": (-10, 0, -10), "head": (0, 0, -5), **limp(1.5)})], t)

    return [
        ("idle", 5.0, True, 0.0, idle), ("search", 8.0, True, 0.0, graze),
        ("walk", 1.1, True, walk["stride"], walks), ("run", 0.5, True, run["stride"], runs),
        ("swipe", 0.8, False, 0.0, gore), ("charge", 0.9, False, 0.0, ready), ("slam", 0.8, False, 0.0, gore),
        ("stagger", 2.0, True, 0.0, dazed), ("struggle", 1.0, True, 0.0, kicks), ("die", 1.3, False, 0.0, falls),
    ]


def hoof(j, bones, thick):
    """A split hoof at the end of a leg."""
    ankle, knuckle, tip = (V(*j[b]) for b in bones)
    name = {"hand": "fingers.R", "foot": "foot.R"}[bones[0]]
    out = [Ball(bones[0] + ".R", ankle, thick * 1.15, k=0.01), Cone(name, ankle, knuckle, thick * 0.95, thick * 0.95, k=0.012)]
    for side in (-0.45, 0.45):
        out.append(Cone(name, knuckle + V(side * thick, 0, 0), tip + V(side * thick, 0, thick * 0.55), thick * 0.72, thick * 0.55, part="claw", k=0.003))
    return out


def fur(p, long=1.0):
    return 0.0013 * long * noise(p * [1.6, 0.5, 1.0], 130, 3) + 0.0010 * long * noise(p * [1.4, 0.6, 1.0], 60, 5)


def deer():
    j = dict(
        pelvis=(0, -0.46, 0.93), spine=(0, -0.14, 0.93), chest=(0, 0.22, 0.92), neck=(0, 0.42, 1.03),
        head=(0, 0.68, 1.41), jaw=(0, 0.71, 1.385), muzzle=(0, 0.95, 1.335),
        arm=(0.105, 0.32, 0.84), forearm=(0.110, 0.345, 0.45), hand=(0.110, 0.315, 0.10), fingers=(0.110, 0.345, 0.045), fingertip=(0.110, 0.375, 0.0),
        thigh=(0.100, -0.44, 0.88), shin=(0.115, -0.60, 0.47), foot=(0.115, -0.535, 0.10), toe=(0.115, -0.50, 0.040),
    )
    shapes = [
        Ball("chest", (0, 0.24, 0.90), (0.135, 0.245, 0.190), turn=(8, 0, 0), k=0.06),
        Cone("spine", (0, -0.36, 0.925), (0, 0.16, 0.90), 0.140, 0.155, k=0.07),
        Ball("spine", (0, -0.10, 0.865), (0.145, 0.27, 0.135), k=0.06),
        Ball("pelvis", (0, -0.46, 0.94), (0.125, 0.185, 0.155), k=0.06),
        Ball("chest", (0, 0.25, 1.045), (0.055, 0.20, 0.050), k=0.05),
        Cone("neck", (0, 0.36, 0.98), (0, 0.55, 1.20), 0.120, 0.078, k=0.07),
        Cone("neck", (0, 0.52, 1.17), (0, 0.69, 1.40), 0.078, 0.058, k=0.04),
        Ball("head", (0, 0.735, 1.425), (0.060, 0.095, 0.066), turn=(-18, 0, 0), k=0.03),
        Cone("head", (0, 0.79, 1.408), (0, 0.935, 1.352), 0.047, 0.030, k=0.025),
        Cone("jaw", (0, 0.735, 1.372), (0, 0.915, 1.325), 0.034, 0.019, k=0.012),
        Ball("head", (0, 0.962, 1.350), (0.023, 0.014, 0.017), part="claw", k=0.006),
        Cone("pelvis", (0, -0.62, 1.00), (0, -0.725, 0.86), 0.034, 0.024, k=0.02),
    ]
    right = [
        Ball("thigh.R", (0.088, -0.455, 0.845), (0.066, 0.135, 0.160), turn=(-12, 0, 0), k=0.05),
        Cone("thigh.R", (0.098, -0.46, 0.80), toward(j["thigh"], j["shin"], 0.97), 0.088, 0.034, k=0.035),
        Cone("shin.R", j["shin"], j["foot"], 0.030, 0.019, k=0.015),
        Cone("shin.R", V(*j["shin"]) + V(0, -0.026, 0.02), toward(j["shin"], j["foot"], 0.35) + V(0, -0.016, 0), 0.015, 0.012, k=0.012),
        Ball("arm.R", (0.090, 0.30, 0.86), (0.050, 0.105, 0.135), turn=(10, 0, 0), k=0.05),
        Cone("arm.R", (0.100, 0.32, 0.78), j["forearm"], 0.058, 0.029, k=0.03),
        Cone("forearm.R", j["forearm"], j["hand"], 0.027, 0.017, k=0.012),
        Ball("forearm.R", j["forearm"], 0.031, k=0.012),
        *hoof(j, ("hand", "fingers", "fingertip"), 0.021), *hoof(j, ("foot", "toe", "toe"), 0.022),
        # Ears.
        Ball("head", (0.105, 0.665, 1.480), (0.052, 0.012, 0.027), turn=(0, -28, -22), k=0.010),
        Ball("head", (0.110, 0.677, 1.482), (0.036, 0.008, 0.016), turn=(0, -28, -22), k=0.005, cut=True),
        Ball("head", (0.052, 0.770, 1.434), (0.012, 0.018, 0.015), part="eye", k=0.001),
        Cone("head", (0.034, 0.795, 1.452), (0.056, 0.735, 1.460), 0.012, 0.010, k=0.010),
    ]
    # Antlers: a beam that sweeps back and out, with three tines.
    beam = [V(0.030, 0.700, 1.475), V(0.075, 0.630, 1.590), V(0.150, 0.585, 1.715), V(0.185, 0.625, 1.850), V(0.170, 0.690, 1.950)]
    for i, (a, b) in enumerate(zip(beam, beam[1:])):
        right.append(Cone("head", a, b, 0.0155 - 0.0025 * i, 0.0130 - 0.0025 * i, part="bone", k=0.006))
    for base, tip in [(beam[0] + V(0.01, 0, 0.03), V(0.070, 0.800, 1.600)), (beam[2], V(0.205, 0.700, 1.790)), (beam[3], V(0.255, 0.590, 1.935))]:
        right.append(Cone("head", base, tip, 0.0110, 0.0035, part="bone", k=0.006))
    shapes += both(right)

    def sculpt(p, n, part):
        return (1 - part["bone"] - part["claw"] - part["eye"]) * fur(p) + part["bone"] * 0.0018 * ridged(p * [1, 1, 0.4], 60, 2, 3)

    def color(p, n, deep, part):
        base = mix((0.200, 0.092, 0.034), (0.300, 0.150, 0.060), step(-0.5, 0.6, fbm(p * [1, 0.6, 1], 9, 4, 11)))
        # A dark line along the back, spots on the sides, and a pale belly.
        base = mix(base, (0.075, 0.036, 0.018), step(0.045, 0.012, np.abs(p[:, 0])) * step(0.3, 0.9, n[:, 2]) * step(0.75, 0.5, p[:, 1]))
        spots = step(0.30, 0.20, cells(p + [0, 0.3, 0], 13.5, 4)[0]) * step(0.78, 0.86, p[:, 2]) * step(0.36, 0.26, p[:, 1]) * step(1.18, 1.08, p[:, 2])
        base = mix(base, (0.66, 0.58, 0.46), 0.85 * spots)
        belly = np.maximum(step(-0.25, -0.75, n[:, 2]) * step(0.62, 0.72, p[:, 2]) * step(0.6, 0.45, p[:, 1]),
                           step(0.32, 0.55, p[:, 1]) * step(1.30, 1.05, p[:, 2]) * step(0.75, 0.9, p[:, 2]) * step(-0.05, 0.6, n[:, 1] - n[:, 2]))
        inner = step(0.02, 0.06, 0.12 - np.abs(p[:, 0])) * step(0.80, 0.60, p[:, 2])
        base = mix(base, (0.58, 0.50, 0.38), 0.8 * np.maximum(belly, 0.5 * inner))
        base = mix(base, (0.62, 0.55, 0.44), 0.85 * step(-0.58, -0.66, p[:, 1]) * step(0.80, 0.86, p[:, 2]) * step(0.3, -0.3, n[:, 2]))
        muzzle = step(0.86, 0.93, p[:, 1]) * step(1.2, 1.3, p[:, 2])
        base = mix(base, (0.050, 0.030, 0.022), 0.8 * muzzle)
        base = mix(base, base * 0.35, step(0.2, 1.2, deep) * 0.8)
        base = mix(base, base * [0.55, 0.5, 0.5], step(0.42, 0.10, p[:, 2]) * 0.7)
        return base, 0.72 + 0.10 * fbm(p, 20, 3, 4)

    clips = beast_clips(0.93, (-96, 34, -10), dict(stride=1.15, duty=0.62, lift=0.10), dict(stride=3.4, duty=0.27, lift=0.24))
    return dict(name="deer", joints=j, shapes=shapes, voxel=0.0046, sculpt=sculpt, color=color, clips=clips, skeleton=Beast(j),
                triangles=6500, reach=0.02, eye=((0.010, 0.007, 0.005), 0.0), soft=0.028)


def boar():
    j = dict(
        pelvis=(0, -0.42, 0.60), spine=(0, -0.12, 0.63), chest=(0, 0.18, 0.63), neck=(0, 0.36, 0.63),
        head=(0, 0.52, 0.60), jaw=(0, 0.56, 0.545), muzzle=(0, 0.88, 0.46),
        arm=(0.130, 0.24, 0.52), forearm=(0.130, 0.265, 0.29), hand=(0.130, 0.235, 0.085), fingers=(0.130, 0.260, 0.040), fingertip=(0.130, 0.285, 0.0),
        thigh=(0.120, -0.40, 0.55), shin=(0.130, -0.50, 0.31), foot=(0.130, -0.455, 0.085), toe=(0.130, -0.425, 0.036),
    )
    shapes = [
        Ball("chest", (0, 0.17, 0.62), (0.205, 0.265, 0.245), k=0.07),
        Cone("spine", (0, -0.34, 0.60), (0, 0.10, 0.61), 0.190, 0.215, k=0.08),
        Ball("spine", (0, -0.12, 0.54), (0.190, 0.28, 0.170), k=0.07),
        Ball("pelvis", (0, -0.42, 0.595), (0.165, 0.185, 0.190), k=0.07),
        # The hump over the shoulders.
        Ball("chest", (0, 0.17, 0.835), (0.075, 0.21, 0.065), turn=(-6, 0, 0), k=0.07),
        Cone("neck", (0, 0.30, 0.64), (0, 0.50, 0.60), 0.195, 0.145, k=0.07),
        Ball("head", (0, 0.555, 0.590), (0.115, 0.150, 0.120), turn=(-20, 0, 0), k=0.04),
        Cone("head", (0, 0.62, 0.555), (0, 0.835, 0.470), 0.082, 0.050, k=0.035),
        Cone("jaw", (0, 0.58, 0.495), (0, 0.800, 0.425), 0.060, 0.030, k=0.014),
        Cone("head", (0, 0.850, 0.467), (0, 0.870, 0.460), 0.052, 0.050, part="claw", k=0.006),
        Cone("pelvis", (0, -0.585, 0.68), (0.015, -0.655, 0.52), 0.017, 0.012, k=0.012),
        Ball("pelvis", (0.017, -0.660, 0.49), (0.018, 0.018, 0.036), k=0.01),
    ]
    right = [
        Ball("thigh.R", (0.115, -0.41, 0.53), (0.078, 0.140, 0.145), turn=(-14, 0, 0), k=0.05),
        Cone("thigh.R", (0.120, -0.42, 0.47), j["shin"], 0.088, 0.044, k=0.03),
        Cone("shin.R", j["shin"], j["foot"], 0.038, 0.026, k=0.015),
        Ball("arm.R", (0.130, 0.23, 0.55), (0.075, 0.125, 0.145), k=0.05),
        Cone("arm.R", (0.130, 0.24, 0.46), j["forearm"], 0.070, 0.038, k=0.03),
        Cone("forearm.R", j["forearm"], j["hand"], 0.034, 0.025, k=0.012),
        *hoof(j, ("hand", "fingers", "fingertip"), 0.027), *hoof(j, ("foot", "toe", "toe"), 0.027),
        Cone("head", (0.070, 0.505, 0.690), (0.120, 0.475, 0.775), 0.038, 0.010, k=0.014),
        Ball("head", (0.098, 0.508, 0.730), (0.018, 0.012, 0.036), turn=(0, 25, 0), k=0.005, cut=True),
        Ball("head", (0.082, 0.622, 0.622), (0.011, 0.014, 0.012), part="eye", k=0.001),
        Cone("head", (0.060, 0.655, 0.640), (0.094, 0.590, 0.655), 0.018, 0.016, k=0.012),
        Ball("head", (0.020, 0.915, 0.468), (0.010, 0.022, 0.013), k=0.003, cut=True, part="socket"),
        # Tusks.
        Cone("jaw", (0.045, 0.745, 0.445), (0.088, 0.775, 0.492), 0.0125, 0.0095, part="bone", k=0.004),
        Cone("jaw", (0.088, 0.775, 0.492), (0.092, 0.752, 0.552), 0.0095, 0.0025, part="bone", k=0.002),
    ]
    shapes += both(right)
    # Bristles along the back.
    for i, y in enumerate(np.linspace(-0.30, 0.44, 26)):
        z = 0.83 + 0.065 * math.exp(-((y - 0.17) / 0.17) ** 2) - 0.30 * max(0, y - 0.28) - 0.12 * max(0, -y)
        bone = "spine" if y < 0.03 else "chest" if y < 0.32 else "neck"
        for x in (-0.012, 0.012):
            shapes.append(Cone(bone, (x, y, z - 0.03), (x * 2.2, y - 0.055, z + 0.040 + 0.016 * ((i * 7) % 5) / 5), 0.0095, 0.0025, part="wood", k=0.006))

    def sculpt(p, n, part):
        return (1 - part["bone"] - part["claw"] - part["eye"]) * (fur(p, 2.0) + 0.003 * ridged(p * [1, 0.45, 1], 30, 2, 7) * step(0.62, 0.4, p[:, 1]))

    def color(p, n, deep, part):
        base = mix((0.040, 0.027, 0.018), (0.115, 0.075, 0.046), step(-0.4, 0.6, fbm(p * [1, 0.4, 1], 14, 4, 11)))
        base = mix(base, (0.150, 0.110, 0.075), 0.6 * step(0.5, 0.7, p[:, 1]) * step(0.62, 0.50, p[:, 2]))
        base = mix(base, (0.018, 0.013, 0.010), 0.8 * step(0.35, 0.95, n[:, 2]))
        base = mix(base, (0.012, 0.009, 0.008), part["wood"])
        base = mix(base, (0.022, 0.016, 0.013), 0.7 * step(0.36, 0.12, p[:, 2]))
        # Mud from wallowing.
        base = mix(base, (0.110, 0.074, 0.043), 0.65 * step(0.52, 0.30, p[:, 2]) * step(-0.1, 0.5, noise(p, 9, 5)))
        base = mix(base, base * 0.3, step(0.2, 1.2, deep) * 0.8)
        return base, 0.78 + 0.10 * fbm(p, 20, 3, 4)

    clips = beast_clips(0.60, (-30, -16, -12), dict(stride=0.82, duty=0.62, lift=0.07), dict(stride=2.1, duty=0.30, lift=0.15))
    return dict(name="boar", joints=j, shapes=shapes, voxel=0.0044, sculpt=sculpt, color=color, clips=clips, skeleton=Beast(j),
                triangles=6500, reach=0.02, eye=((0.012, 0.006, 0.004), 0.0), soft=0.030)


# ---------------------------------------------------------------- in the water


def fish_clips(wide, slow, fast, long):
    """The body bends in a wave that grows towards the tail."""

    def swim(t, much, beat=1):
        at = lambda shift: 1.0 * wave(beat * t, shift)
        return {"chest": (0, 0, 0.18 * much * at(0.10)), "neck": (0, 0, 0.10 * much * at(0.14)), "head": (0, 0, 0.15 * much * at(0.18)),
                "pelvis": (0, 0, 0.10 * much * at(0.0)), "thigh.R": (0, 0, 0.55 * much * at(-0.12)), "shin.R": (0, 0, 0.90 * much * at(-0.24)),
                "foot.R": (0, 0, 1.20 * much * at(-0.36)), "arm.R": (0, 3 * at(0.2), 0), "arm.L": (0, 3 * at(0.2), 0)}

    def bite(t):
        jaw = motion.keys([(0, {}), (0.45, {"jaw": (-34, 0, 0), "head": (16, 0, 0)}), (0.58, {"jaw": (4, 0, 0), "head": (-6, 0, 22)}), (1, {})], t)
        return motion.add(swim(t, wide * 1.5, 2), jaw)

    def sinks(t):
        return motion.keys([(0, {}), (0.6, {"pelvis": (0, 130, 0), "thigh.R": (0, 0, 14)}), (1, {"pelvis": (0, 172, 0), "thigh.R": (0, 0, 18), "shin.R": (0, 0, 14), "jaw": (-14, 0, 0)})], t)

    return [
        ("idle", 3.0, True, 0.0, lambda t: swim(t, wide * 0.5)), ("search", 3.0, True, 0.0, lambda t: swim(t, wide * 0.5)),
        ("walk", 1.6, True, long * 0.8, lambda t: swim(t, wide)), ("run", 0.7, True, long * 1.2, lambda t: swim(t, wide * 1.35)),
        ("swipe", 0.9, False, 0.0, bite), ("charge", 0.7, False, 0.0, lambda t: swim(t, wide)), ("slam", 0.9, False, 0.0, bite),
        ("stagger", 2.0, True, 0.0, lambda t: swim(t, wide)), ("struggle", 1.0, True, 0.0, lambda t: swim(t, wide * 2, 2)), ("die", 2.0, False, 0.0, sinks),
    ]


def fin(bone, points, thick, k=0.02, part="skin"):
    """A thin blade between a leading and a trailing edge."""
    out = []
    lead, trail = points
    # Close enough together to join into one surface, also at the thin edge.
    count = int(max(np.linalg.norm(lead[1] - lead[0]), np.linalg.norm(trail[1] - trail[0])) / (thick * 0.42)) + 2
    for i in range(count):
        u = i / (count - 1)
        a, b = toward(lead[0], lead[1], u), toward(trail[0], trail[1], u)
        out.append(Cone(bone, a, b, thick * (1.25 - 0.70 * u), thick * 0.45, part=part, k=k))
    return out


def shark():
    j = dict(
        pelvis=(0, -0.20, 0), spine=(0, 0.05, 0), chest=(0, 0.35, 0), neck=(0, 0.62, 0), head=(0, 0.80, 0.0), jaw=(0, 0.86, -0.075), muzzle=(0, 1.25, 0.02),
        arm=(0.17, 0.42, -0.08), forearm=(0.32, 0.30, -0.14), hand=(0.45, 0.20, -0.19), fingers=(0.52, 0.12, -0.22), fingertip=(0.58, 0.05, -0.24),
        thigh=(0, -0.45, 0), shin=(0, -0.78, 0.005), foot=(0, -1.05, 0.02), toe=(0, -1.30, 0.03),
    )
    shapes = [
        Ball("chest", (0, 0.35, 0), (0.195, 0.52, 0.215), k=0.06),
        Ball("spine", (0, 0.02, 0.0), (0.185, 0.50, 0.200), k=0.08),
        Cone("pelvis", (0, 0.0, 0), (0, -0.42, 0.0), 0.165, 0.115, k=0.08),
        Cone("thigh.R", (0, -0.42, 0), (0, -0.76, 0.005), 0.112, 0.062, k=0.05),
        Cone("shin.R", (0, -0.76, 0.005), (0, -1.05, 0.02), 0.060, 0.030, k=0.03),
        Cone("head", (0, 0.72, 0.01), (0, 1.12, 0.035), 0.165, 0.066, k=0.07),
        Ball("head", (0, 1.13, 0.035), (0.085, 0.115, 0.040), k=0.05),
        Cone("jaw", (0, 0.80, -0.085), (0, 0.985, -0.070), 0.105, 0.062, k=0.018),
        Ball("head", (0, 0.985, -0.030), (0.105, 0.115, 0.018), turn=(5, 0, 0), k=0.008, cut=True, part="mouth"),
        # Fin on the back and the two on the tail.
        *fin("chest", ((V(0, 0.33, 0.17), V(0, 0.02, 0.50)), (V(0, 0.00, 0.17), V(0, -0.05, 0.47))), 0.022, 0.03),
        *fin("foot.R", ((V(0, -1.00, 0.03), V(0, -1.42, 0.42)), (V(0, -1.12, 0.03), V(0, -1.46, 0.40))), 0.020, 0.025),
        *fin("foot.R", ((V(0, -1.00, 0.01), V(0, -1.25, -0.20)), (V(0, -1.11, 0.02), V(0, -1.28, -0.19))), 0.018, 0.025),
        *fin("shin.R", ((V(0, -0.74, 0.05), V(0, -0.86, 0.13)), (V(0, -0.82, 0.04), V(0, -0.89, 0.125))), 0.010, 0.012),
    ]
    right = [
        *fin("arm.R", ((V(0.13, 0.46, -0.10), V(0.58, 0.08, -0.25)), (V(0.13, 0.22, -0.11), V(0.56, 0.02, -0.245))), 0.022, 0.03),
        *fin("pelvis", ((V(0.06, -0.24, -0.10), V(0.17, -0.40, -0.17)), (V(0.05, -0.36, -0.10), V(0.15, -0.44, -0.165))), 0.012, 0.02),
        Ball("head", (0.112, 0.965, 0.045), (0.012, 0.021, 0.021), part="eye", k=0.002),
    ]
    for i in range(5):
        y = 0.70 - 0.050 * i
        right.append(Ball("neck", (0.205 + 0.002 * i, y, -0.005), (0.040, 0.0065, 0.095), turn=(12, 0, 0), k=0.008, cut=True, part="socket"))
    shapes += both(right)
    for low, z, bone in [(1, -0.018, "head"), (-1, -0.050, "jaw")]:
        for a in np.linspace(-1.25, 1.25, 17):
            x, y = 0.078 * math.sin(a), 0.945 + 0.105 * math.cos(a)
            shapes.append(Cone(bone, (x, y, z), (x * 0.97, y - 0.004, z - low * 0.026), 0.0075, 0.0012, part="bone", k=0.002))

    def sculpt(p, n, part):
        return (1 - part["bone"] - part["eye"]) * (0.0010 * noise(p, 90, 3) + 0.0014 * noise(p * [1, 0.3, 1], 24, 4))

    def color(p, n, deep, part):
        base = mix((0.075, 0.098, 0.115), (0.125, 0.150, 0.165), step(-0.5, 0.6, fbm(p * [1, 0.5, 1], 6, 4, 11)))
        line = p[:, 2] + 0.03 * noise(p, 9, 3) + 0.10 * n[:, 2]
        base = mix(base, (0.62, 0.64, 0.62), step(-0.015, -0.075, line))
        base = mix(base, (0.035, 0.046, 0.055), 0.7 * step(0.40, 0.55, np.abs(p[:, 0])))
        base = mix(base, base * 0.45, step(0.3, 1.2, deep) * 0.7)
        return base, 0.36 + 0.12 * fbm(p, 14, 3, 4)

    return dict(name="shark", joints=j, shapes=shapes, voxel=0.0068, sculpt=sculpt, color=color, clips=fish_clips(15, 0, 0, 2.6),
                skeleton=motion.Skeleton(j), triangles=6000, reach=0.02, eye=((0.006, 0.006, 0.007), 0.0), soft=0.045)


def turtle():
    j = dict(
        pelvis=(0, -0.20, 0), spine=(0, -0.05, 0.02), chest=(0, 0.14, 0.02), neck=(0, 0.34, 0.0), head=(0, 0.47, 0.02), jaw=(0, 0.50, 0.0), muzzle=(0, 0.64, 0.01),
        arm=(0.23, 0.22, -0.02), forearm=(0.40, 0.21, -0.03), hand=(0.56, 0.08, -0.04), fingers=(0.64, -0.03, -0.045), fingertip=(0.69, -0.12, -0.05),
        thigh=(0.17, -0.30, -0.02), shin=(0.23, -0.39, -0.03), foot=(0.27, -0.47, -0.035), toe=(0.29, -0.55, -0.04),
    )
    shapes = [
        Ball("spine", (0, -0.02, 0.025), (0.305, 0.385, 0.135), part="rock", k=0.02),
        Ball("spine", (0, -0.02, -0.185), (0.42, 0.50, 0.170), part="rock", k=0.02, cut=True),
        Ball("spine", (0, -0.01, -0.030), (0.255, 0.335, 0.055), k=0.02),
        Cone("neck", (0, 0.27, 0.0), (0, 0.45, 0.015), 0.080, 0.062, k=0.03),
        Ball("head", (0, 0.515, 0.025), (0.062, 0.090, 0.058), k=0.03),
        Cone("head", (0, 0.56, 0.020), (0, 0.610, 0.008), 0.038, 0.020, k=0.02),
        Cone("jaw", (0, 0.50, -0.015), (0, 0.585, -0.010), 0.036, 0.018, k=0.008),
        Cone("pelvis", (0, -0.37, -0.02), (0, -0.47, -0.03), 0.030, 0.008, k=0.02),
    ]
    right = [
        Cone("arm.R", (0.19, 0.22, -0.02), j["forearm"], 0.060, 0.050, k=0.03),
        *fin("forearm.R", ((V(0.36, 0.26, -0.03), V(0.58, 0.10, -0.04)), (V(0.36, 0.15, -0.03), V(0.52, 0.02, -0.04))), 0.026, 0.03),
        *fin("hand.R", ((V(0.56, 0.13, -0.04), V(0.72, -0.17, -0.05)), (V(0.50, 0.03, -0.04), V(0.69, -0.18, -0.05))), 0.020, 0.03),
        Cone("thigh.R", (0.14, -0.27, -0.02), j["shin"], 0.050, 0.040, k=0.03),
        *fin("foot.R", ((V(0.26, -0.37, -0.03), V(0.34, -0.55, -0.04)), (V(0.19, -0.41, -0.03), V(0.27, -0.58, -0.04))), 0.020, 0.025),
        Ball("head", (0.050, 0.555, 0.045), (0.010, 0.014, 0.014), part="eye", k=0.002),
    ]
    shapes += both(right)

    def plates(p):
        a, b = cells(p * [1.0, 0.92, 0.25] + [0.5, 0.17, 0], 5.6, 12)
        return b - a

    def sculpt(p, n, part):
        soft = 1 - part["rock"] - part["eye"]
        a, b = cells(p, 34, 4)
        return part["rock"] * (0.010 * step(0.0, 0.16, plates(p)) + 0.0012 * noise(p, 60, 2)) + soft * 0.0030 * step(0.02, 0.2, b - a)

    def color(p, n, deep, part):
        a, b = cells(p, 34, 4)
        skin = mix((0.34, 0.32, 0.19), (0.075, 0.085, 0.045), step(0.03, 0.20, b - a))
        rays = ridged(p * [1, 1, 0.2], 16, 3, 5)
        shell = mix((0.045, 0.036, 0.016), (0.250, 0.150, 0.046), step(0.35, 0.8, rays) * 0.9)
        shell = mix((0.020, 0.018, 0.010), shell, step(0.0, 0.12, plates(p)))
        shell = mix(shell, (0.060, 0.090, 0.035), 0.45 * step(0.1, 0.6, fbm(p, 5, 3, 9)))
        base = mix(skin, shell, part["rock"])
        base = mix(base, (0.52, 0.48, 0.32), (1 - part["rock"]) * step(-0.3, -0.8, n[:, 2]))
        return mix(base, base * 0.4, step(0.3, 1.2, deep) * 0.7), 0.42 + 0.16 * part["rock"] + 0.08 * fbm(p, 14, 3, 4)

    def swim(t, much):
        # Both front flippers beat together, like wings.
        flap, late = wave(t), wave(t, -0.13)
        pose = {"root": (0, 0, -0.02 * flap), "pelvis": (1.5 * late, 0, 0), "neck": (-2 * late, 0, 0), "head": (2 * late, 0, 6 * wave(t * 1.0, 0.3) * 0.3)}
        for s, sign in motion.SIDES:
            pose[f"arm.{s}"] = (8 * wave(t, 0.25) * much, -sign * 30 * much * flap, sign * 6 * wave(t, 0.25))
            pose[f"forearm.{s}"] = (0, -sign * 16 * much * late, 0)
            pose[f"hand.{s}"] = (0, -sign * 18 * much * late, 0)
            pose[f"thigh.{s}"] = (0, -sign * 7 * late, sign * 5 * wave(t, 0.4 if s == "R" else 0.9))
        return pose

    sinks = lambda t: motion.keys([(0, {}), (1, {"pelvis": (10, 160, 0), "neck": (-20, 0, 10)})], t)
    clips = [
        ("idle", 4.0, True, 0.0, lambda t: swim(t, 0.4)), ("search", 4.0, True, 0.0, lambda t: swim(t, 0.4)),
        ("walk", 2.6, True, 1.1, lambda t: swim(t, 0.85)), ("run", 1.3, True, 1.5, lambda t: swim(t, 1.15)),
        ("swipe", 1.0, False, 0.0, lambda t: swim(t, 1)), ("charge", 1.0, False, 0.0, lambda t: swim(t, 1)), ("slam", 1.0, False, 0.0, lambda t: swim(t, 1)),
        ("stagger", 2.0, True, 0.0, lambda t: swim(t, 0.5)), ("struggle", 1.0, True, 0.0, lambda t: swim(t, 1.3)), ("die", 2.0, False, 0.0, sinks),
    ]
    return dict(name="turtle", joints=j, shapes=shapes, voxel=0.0046, sculpt=sculpt, color=color, clips=clips, skeleton=motion.Skeleton(j),
                triangles=5000, reach=0.02, eye=((0.006, 0.006, 0.005), 0.0), soft=0.030)


ALL = [deer, boar, shark, turtle]

"""Skeletons and how they move. A pose gives every bone a turn about the axes of the whole body:
+X pitches back (and swings hanging limbs forward), +Y leans right, +Z turns left. Feet and hands
can be given a place instead, and the limb bends to reach it."""

import math

import numpy as np

from kit import rotation

SIDES = (("R", 1.0), ("L", -1.0))
FPS = 30


class Skeleton:
    # Which way the joints of leg and arm point: 1 is forward.
    bends = (1.0, -1.0)

    def __init__(self, joints):
        """`joints` has places on the right side for paired bones."""
        middle = ["pelvis", "spine", "chest", "neck", "head", "jaw"]
        self.names, self.parent, self.head, self.tail = [], [], [], []
        tails = {"pelvis": "spine", "spine": "chest", "chest": "neck", "neck": "head"}

        def add(name, parent, head, tail):
            self.names.append(name)
            self.parent.append(self.names.index(parent) if parent else -1)
            self.head.append(np.array(head, float))
            self.tail.append(np.array(tail, float))

        for i, name in enumerate(middle):
            parent = None if i == 0 else ("head" if name == "jaw" else middle[i - 1])
            tail = joints[tails[name]] if name in tails else joints["muzzle"]
            add(name, parent, joints[name], tail)
        for s, sign in SIDES:
            m = np.array([sign, 1, 1])
            for name, parent, tail in [
                ("arm", "chest", "forearm"),
                ("forearm", "arm", "hand"),
                ("hand", "forearm", "fingers"),
                ("fingers", "hand", "fingertip"),
                ("thigh", "pelvis", "shin"),
                ("shin", "thigh", "foot"),
                ("foot", "shin", "toe"),
            ]:
                if parent not in middle:
                    parent += "." + s
                add(f"{name}.{s}", parent, np.array(joints[name]) * m, np.array(joints[tail]) * m)

    def index(self, name):
        return self.names.index(name)

    def solve(self, pose):
        """Turns and places of all joints."""
        count = len(self.names)
        turn, at = [None] * count, [None] * count
        offset = np.array(pose.get("root", (0, 0, 0)), float)
        for i, name in enumerate(self.names):
            local = rotation(pose.get(name, (0, 0, 0)))
            if self.parent[i] < 0:
                turn[i], at[i] = local, self.head[i] + offset
                continue
            p = self.parent[i]
            turn[i] = turn[p] @ local
            at[i] = at[p] + turn[p] @ (self.head[i] - self.head[p])
        for s, _ in SIDES:
            for upper, lower, end, key, bend in [
                ("thigh", "shin", "foot", "step", self.bends[0]),
                ("arm", "forearm", "hand", "reach", self.bends[1]),
            ]:
                goal = pose.get(f"{key}.{s}")
                if goal is None:
                    continue
                self._reach(turn, at, *(self.index(f"{b}.{s}") for b in (upper, lower, end)), goal, bend)
        return turn, at

    def _reach(self, turn, at, upper, lower, end, goal, bend):
        x, y, z, pitch = goal
        target = self.head[end] + np.array([x, y, z])
        start = at[upper]
        a = np.linalg.norm(self.head[lower] - self.head[upper])
        b = np.linalg.norm(self.head[end] - self.head[lower])
        way = target - start
        far = np.linalg.norm(way)
        d = min(max(far, abs(a - b) + 1e-3), (a + b) * 0.999)
        way /= far
        # The knee points forward and the elbow back, never sideways.
        side = np.array([0, bend, 0]) - way * way[1] * bend
        side /= max(np.linalg.norm(side), 1e-6)
        along = (a * a + d * d - b * b) / (2 * d)
        out = math.sqrt(max(a * a - along * along, 0))
        joint = start + way * along + side * out
        target = start + way * d
        across = np.cross(way, side)

        def frame(v, normal):
            v = v / np.linalg.norm(v)
            normal = normal - v * (normal @ v)
            normal /= max(np.linalg.norm(normal), 1e-6)
            return np.stack([v, normal, np.cross(v, normal)], 1)

        rest_up, rest_low = self.head[lower] - self.head[upper], self.head[end] - self.head[lower]
        rest_across = np.cross(self.head[end] - self.head[upper], np.array([0, bend, 0]))
        turn[upper] = frame(joint - start, across) @ frame(rest_up, rest_across).T
        turn[lower] = frame(target - joint, across) @ frame(rest_low, rest_across).T
        at[lower], at[end] = joint, target
        turn[end] = rotation((pitch, 0, 0))
        for i, p in enumerate(self.parent):
            if p == end:
                # What hangs on the hand or foot keeps the turn it had relative to it.
                turn[i] = turn[end] @ rotation(self._fingers)
                at[i] = target + turn[end] @ (self.head[i] - self.head[end])

    _fingers = (0, 0, 0)


def quaternion(m):
    """x, y, z, w of a turn."""
    w = math.sqrt(max(0, 1 + m[0, 0] + m[1, 1] + m[2, 2])) / 2
    x = math.copysign(math.sqrt(max(0, 1 + m[0, 0] - m[1, 1] - m[2, 2])) / 2, m[2, 1] - m[1, 2])
    y = math.copysign(math.sqrt(max(0, 1 - m[0, 0] + m[1, 1] - m[2, 2])) / 2, m[0, 2] - m[2, 0])
    z = math.copysign(math.sqrt(max(0, 1 - m[0, 0] - m[1, 1] + m[2, 2])) / 2, m[1, 0] - m[0, 1])
    q = np.array([x, y, z, w])
    return q / np.linalg.norm(q)


def add(*poses):
    total = {}
    for pose in poses:
        for name, value in pose.items():
            old = total.get(name)
            value = np.array(value, float)
            total[name] = value if old is None else old + value
    return total


def keys(frames, t):
    """A smooth way through `(time, pose)` pairs."""
    times = [f[0] for f in frames]
    t = min(max(t, times[0]), times[-1])
    i = max(0, min(len(times) - 2, sum(1 for x in times if x <= t) - 1))
    names = {n for _, pose in frames for n in pose}
    span = times[i + 1] - times[i]
    u = (t - times[i]) / span
    result = {}
    for name in names:
        width = 4 if name.startswith(("step", "reach")) else 3
        value = lambda j: np.array(frames[j][1].get(name, (0,) * width), float)
        a, b = value(i), value(i + 1)

        def slope(j):
            if j == 0 or j == len(times) - 1:
                return np.zeros(width)
            before, after = value(j) - value(j - 1), value(j + 1) - value(j)
            m = (value(j + 1) - value(j - 1)) / (times[j + 1] - times[j - 1])
            # No overshoot at a hold or a turning point.
            return np.where(before * after <= 0, 0, m)

        h = u * u * (3 - 2 * u)
        ma, mb = slope(i) * span, slope(i + 1) * span
        result[name] = (
            a + (b - a) * h + ma * (u**3 - 2 * u * u + u) + mb * (u**3 - u * u)
        )
    return result


def gait(t, stride, duty, lift, width=0.0, sink=0.0, sway=1.0, arms=22.0, twist=6.0, bend=25.0, lean=0.0):
    """One cycle of walking or running: both feet stay where they are put down."""
    pose = {}
    wave = lambda shift=0.0, times=1: math.sin(2 * math.pi * (times * t + shift))
    for s, sign in SIDES:
        phase = (t + (0 if s == "R" else 0.5)) % 1
        half = stride * duty / 2
        if phase < duty:
            u = phase / duty
            y, z = half - 2 * half * u, 0.0
            # Heel first, and off the toes.
            pitch = 14 * max(0, 1 - u * 6) - 38 * max(0, u - 0.72) / 0.28
            z = 0.25 * lift * max(0, u - 0.72) / 0.28
        else:
            u = (phase - duty) / (1 - duty)
            ease = u * u * (3 - 2 * u)
            y = -half + 2 * half * ease
            z = lift * math.sin(math.pi * u) ** 0.8 + 0.25 * lift * (1 - u) ** 3
            pitch = -38 * (1 - u) ** 1.5 + 14 * u**2
        pose[f"step.{s}"] = (sign * width, y, z, pitch)
        # Arms go against the legs, and the forearm follows a little later.
        swing = math.cos(2 * math.pi * (phase - 0.08))
        late = math.cos(2 * math.pi * (phase - 0.17))
        pose[f"arm.{s}"] = (-arms * swing, 0, 0)
        pose[f"forearm.{s}"] = (bend - 0.5 * arms * late, 0, 0)
        pose[f"hand.{s}"] = (-8 - 0.35 * arms * late, 0, 0)
        pose[f"fingers.{s}"] = (10, 0, 0)
    side = math.cos(2 * math.pi * (t - duty / 2))
    bounce = 0.018 if duty > 0.5 else 0.045
    pose["root"] = (0.030 * sway * side, 0, -sink - bounce * stride * math.cos(4 * math.pi * (t - duty / 2 + 0.02)) * (1 if duty > 0.5 else -1))
    turn = math.cos(2 * math.pi * (t - 0.04))
    pose["pelvis"] = (-lean * 0.35, 2.5 * sway * side, twist * turn)
    pose["spine"] = (-lean * 0.35 + 1.5 * wave(0.1, 2), -2 * sway * side, -twist * 0.9 * turn)
    pose["chest"] = (-lean * 0.3, -2 * sway * side, -twist * 0.9 * turn)
    pose["neck"] = (lean * 0.45 - 1.5 * wave(0.18, 2), 0.8 * sway * side, twist * 0.4 * turn)
    pose["head"] = (lean * 0.45 - 1.5 * wave(0.24, 2), 0.6 * sway * side, twist * 0.4 * turn)
    pose["jaw"] = (-4 - 2 * wave(0.1, 2), 0, 0)
    return pose


def stand(t, sink=0.02, breath=1.0):
    """Breathing, with the weight going from one leg to the other."""
    slow = math.sin(2 * math.pi * t)
    air = math.sin(4 * math.pi * t)
    late = math.sin(4 * math.pi * t - 0.9)
    pose = {
        "root": (0.02 * slow, 0, -sink + 0.006 * air),
        "pelvis": (0, 1.2 * slow, 2 * slow),
        "spine": (1.4 * breath * air, -1.0 * slow, -1.5 * slow),
        "chest": (2.2 * breath * air, -1.0 * slow, -1 * slow),
        "neck": (-1.8 * breath * late, 0, 2 * math.sin(2 * math.pi * t + 1)),
        "head": (-1.6 * breath * late, 0, 5 * math.sin(2 * math.pi * t + 1.4)),
        "jaw": (-3 - 3 * late, 0, 0),
    }
    for s, sign in SIDES:
        pose[f"step.{s}"] = (0, 0.0, 0, 0)
        pose[f"arm.{s}"] = (3 * late, -1.5 * sign * air, 0)
        pose[f"forearm.{s}"] = (8 + 3 * late, 0, 0)
        pose[f"hand.{s}"] = (-4 + 4 * late, 0, 0)
        pose[f"fingers.{s}"] = (6 + 6 * math.sin(2 * math.pi * t + sign), 0, 0)
    return pose


PLANTED = {"step.R": (0, 0, 0, 0), "step.L": (0, 0, 0, 0)}


def swipe(t):
    """Raises the right arm until half time, tears down across the body, and recovers."""
    return keys(
        [
            (0.0, {**PLANTED, "forearm.R": (15, 0, 0), "forearm.L": (15, 0, 0)}),
            (0.38, {
                "root": (0.05, -0.10, -0.06), "step.R": (0.05, -0.28, 0, 0), "step.L": (0, 0.12, 0, 0),
                "pelvis": (4, 0, -22), "spine": (6, 4, -16), "chest": (8, 6, -20),
                "neck": (-6, 0, 24), "head": (-6, 0, 26), "jaw": (-14, 0, 0),
                "arm.R": (150, -28, 0), "forearm.R": (62, 0, 0), "hand.R": (28, 0, 0), "fingers.R": (-34, 0, 0),
                "arm.L": (18, 18, 0), "forearm.L": (40, 0, 0), "fingers.L": (-10, 0, 0),
            }),
            (0.50, {
                "root": (0.05, -0.13, -0.08), "step.R": (0.05, -0.28, 0, 0), "step.L": (0, 0.16, 0.05, 6),
                "pelvis": (5, 0, -27), "spine": (8, 5, -19), "chest": (11, 8, -24),
                "neck": (-8, 0, 28), "head": (-8, 0, 30), "jaw": (-22, 0, 0),
                "arm.R": (163, -32, 0), "forearm.R": (70, 0, 0), "hand.R": (34, 0, 0), "fingers.R": (-42, 0, 0),
                "arm.L": (24, 22, 0), "forearm.L": (48, 0, 0), "fingers.L": (-14, 0, 0),
            }),
            (0.62, {
                "root": (-0.04, 0.22, -0.16), "step.R": (0.05, -0.28, 0.03, -30), "step.L": (0, 0.42, 0, 0),
                "pelvis": (-10, 0, 24), "spine": (-14, -4, 18), "chest": (-16, -6, 26),
                "neck": (12, 0, -20), "head": (10, 0, -20), "jaw": (-30, 0, 0),
                "arm.R": (58, 22, 0), "forearm.R": (18, 0, 0), "hand.R": (-10, 0, 0), "fingers.R": (8, 0, 0),
                "arm.L": (-34, 24, 0), "forearm.L": (34, 0, 0),
            }),
            (0.76, {
                "root": (-0.05, 0.24, -0.18), "step.R": (0.05, -0.28, 0.04, -34), "step.L": (0, 0.42, 0, 0),
                "pelvis": (-12, 0, 32), "spine": (-16, -6, 22), "chest": (-18, -8, 30),
                "neck": (14, 0, -26), "head": (12, 0, -26), "jaw": (-14, 0, 0),
                "arm.R": (8, 40, 0), "forearm.R": (30, 0, 0), "hand.R": (-22, 0, 0), "fingers.R": (24, 0, 0),
                "arm.L": (-40, 26, 0), "forearm.L": (30, 0, 0),
            }),
            (1.0, {**PLANTED, "forearm.R": (15, 0, 0), "forearm.L": (15, 0, 0)}),
        ],
        t,
    )


def slam(t):
    """Both arms high until half time, then into the ground."""

    def arms(raise_, out, bend, hand, fingers):
        return {
            f"{bone}.{s}": value
            for s, sign in SIDES
            for bone, value in [
                ("arm", (raise_, -sign * out, 0)), ("forearm", (bend, 0, 0)),
                ("hand", (hand, 0, 0)), ("fingers", (fingers, 0, 0)),
            ]
        }

    return keys(
        [
            (0.0, {**PLANTED, **arms(0, 0, 15, 0, 0)}),
            (0.30, {**PLANTED, "root": (0, -0.04, -0.16), "pelvis": (-8, 0, 0), "spine": (-10, 0, 0),
                    "chest": (-8, 0, 0), "head": (14, 0, 0), **arms(55, 20, 60, 10, 40)}),
            (0.50, {**PLANTED, "root": (0, -0.12, 0.03), "pelvis": (8, 0, 0), "spine": (14, 0, 0),
                    "chest": (16, 0, 0), "neck": (-10, 0, 0), "head": (-8, 0, 0), "jaw": (-30, 0, 0),
                    **arms(172, 12, 38, 20, 60)}),
            (0.62, {**PLANTED, "root": (0, 0.16, -0.34), "pelvis": (-26, 0, 0), "spine": (-26, 0, 0),
                    "chest": (-22, 0, 0), "neck": (26, 0, 0), "head": (24, 0, 0), "jaw": (-34, 0, 0),
                    **arms(62, 6, 6, -20, 60)}),
            (0.78, {**PLANTED, "root": (0, 0.17, -0.38), "pelvis": (-28, 0, 0), "spine": (-28, 0, 0),
                    "chest": (-22, 0, 0), "neck": (24, 0, 0), "head": (22, 0, 0), "jaw": (-16, 0, 0),
                    **arms(56, 8, 10, -24, 60)}),
            (1.0, {**PLANTED, **arms(0, 0, 15, 0, 0)}),
        ],
        t,
    )


def crouch_to_charge(t):
    return keys(
        [
            (0.0, PLANTED),
            (0.7, {
                "root": (0, -0.12, -0.26), "step.R": (0.04, -0.34, 0, -18), "step.L": (0, 0.20, 0, 0),
                "pelvis": (-22, 0, 0), "spine": (-20, 0, 0), "chest": (-16, 0, 0),
                "neck": (24, 0, 0), "head": (24, 0, 0), "jaw": (-20, 0, 0),
                "arm.R": (-30, -26, 0), "arm.L": (-30, 26, 0), "forearm.R": (62, 0, 0), "forearm.L": (62, 0, 0),
                "fingers.R": (30, 0, 0), "fingers.L": (30, 0, 0),
            }),
            (1.0, {
                "root": (0, -0.17, -0.31), "step.R": (0.04, -0.34, 0, -24), "step.L": (0, 0.20, 0, 0),
                "pelvis": (-25, 0, 0), "spine": (-23, 0, 0), "chest": (-18, 0, 0),
                "neck": (28, 0, 0), "head": (28, 0, 0), "jaw": (-30, 0, 0),
                "arm.R": (-40, -32, 0), "arm.L": (-40, 32, 0), "forearm.R": (72, 0, 0), "forearm.L": (72, 0, 0),
                "fingers.R": (40, 0, 0), "fingers.L": (40, 0, 0),
            }),
        ],
        t,
    )


def stagger(t):
    """Dazed: the head hangs and the body circles."""
    a, b = math.sin(2 * math.pi * t), math.cos(2 * math.pi * t)
    pose = {
        "root": (0.05 * a, 0.04 * b, -0.18 + 0.02 * math.sin(4 * math.pi * t)),
        "step.R": (0.06, -0.10, 0, 0), "step.L": (-0.06, 0.14, 0, 0),
        "pelvis": (-10 + 3 * b, 5 * a, 3 * a), "spine": (-15 + 3 * b, 5 * a, 2 * a),
        "chest": (-14 + 3 * b, 4 * a, 0), "neck": (-18 + 6 * b, 10 * a, 0),
        "head": (-16 + 7 * math.cos(2 * math.pi * t - 0.7), 12 * math.sin(2 * math.pi * t - 0.7), 0),
        "jaw": (-22, 0, 0),
    }
    for s, sign in SIDES:
        pose[f"arm.{s}"] = (20 + 7 * math.sin(2 * math.pi * t + sign), -8 * sign, 0)
        pose[f"forearm.{s}"] = (14 + 6 * math.sin(2 * math.pi * t + sign - 0.6), 0, 0)
        pose[f"hand.{s}"] = (-12, 0, 0)
    return pose


def struggle(t):
    """Held by the legs, tearing to get free."""
    fast, slow = math.sin(6 * math.pi * t), math.sin(2 * math.pi * t)
    pose = {
        "root": (0.05 * fast, 0.03 * slow, -0.10 + 0.03 * math.sin(4 * math.pi * t)), **PLANTED,
        "pelvis": (-8, 0, 10 * fast), "spine": (-12 + 6 * slow, 4 * fast, 12 * fast),
        "chest": (-10 + 6 * slow, 4 * fast, 12 * fast), "neck": (14, 0, -10 * fast),
        "head": (14 + 10 * slow, 0, -14 * fast), "jaw": (-24 + 10 * fast, 0, 0),
    }
    for s, sign in SIDES:
        pose[f"arm.{s}"] = (40 + 34 * math.sin(6 * math.pi * t + sign * 1.4), -16 * sign, 0)
        pose[f"forearm.{s}"] = (50 + 24 * math.sin(6 * math.pi * t + sign * 1.4 - 0.7), 0, 0)
        pose[f"fingers.{s}"] = (-20, 0, 0)
    return pose


def search(t, base):
    """Stands still, sniffs, and looks around."""
    look = keys([(0, {}), (0.18, {"head": (6, 8, 34), "neck": (4, 0, 22), "chest": (0, 0, 12)}),
                 (0.36, {"head": (10, 8, 38), "neck": (8, 0, 24), "chest": (0, 0, 14)}),
                 (0.58, {"head": (0, -8, -36), "neck": (2, 0, -24), "chest": (0, 0, -14)}),
                 (0.78, {"head": (12, -10, -40), "neck": (8, 0, -26), "chest": (0, 0, -16)}), (1, {})], t)
    return add(base(t), look)


def die(t, fall, lie):
    """Knees give in first, then the rest falls forward. `fall` is how low the hips end, and `lie`
    how far the body has to tip to be level."""

    def arms(raise_, bend, out):
        return {f"{b}.{s}": x for s, sign in SIDES for b, x in
                [("arm", (raise_, -sign * out, 0)), ("forearm", (bend, 0, 0))]}

    return keys(
        [
            (0.0, PLANTED),
            (0.18, {**PLANTED, "root": (0, -0.08, -0.05), "spine": (14, 0, 0), "chest": (18, 0, 0),
                    "neck": (16, 0, 0), "head": (20, 0, 0), "jaw": (-34, 0, 0), **arms(-20, 30, 28)}),
            (0.45, {"step.R": (0.03, -0.12 * fall, 0.04, -55), "step.L": (-0.03, -0.18 * fall, 0.04, -55),
                    "root": (0, 0.06, -0.62 * fall), "pelvis": (-12, 0, 6), "spine": (-14, 4, 0), "chest": (-10, 0, 0),
                    "neck": (-20, 0, 0), "head": (-24, 0, 0), **arms(16, 20, 8)}),
            (0.74, {"step.R": (0.06, -0.80 * fall, 0.06, -84), "step.L": (-0.05, -0.90 * fall, 0.06, -84),
                    "root": (0, 0.20 * fall, -0.84 * fall), "pelvis": (-lie, 0, 8), "spine": (4, 4, 4),
                    "chest": (10, 4, 0), "neck": (24, 8, 0), "head": (10, 12, 10), **arms(lie + 62, 14, 40)}),
            (0.84, {"step.R": (0.06, -0.82 * fall, 0.06, -84), "step.L": (-0.05, -0.92 * fall, 0.06, -84),
                    "root": (0, 0.22 * fall, -0.80 * fall), "pelvis": (-lie, 0, 8), "spine": (8, 4, 4),
                    "chest": (14, 4, 0), "neck": (30, 8, 0), "head": (14, 12, 10), **arms(lie + 66, 12, 42)}),
            (1.0, {"step.R": (0.06, -0.82 * fall, 0.05, -86), "step.L": (-0.05, -0.92 * fall, 0.05, -86),
                   "root": (0, 0.22 * fall, -0.84 * fall), "pelvis": (-lie, 0, 8), "spine": (3, 4, 4),
                   "chest": (9, 4, 0), "neck": (16, 10, 0), "head": (6, 16, 14), **arms(lie + 60, 14, 44)}),
        ],
        t,
    )

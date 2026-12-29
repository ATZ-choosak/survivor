"""The right hand of the player around an upright handle, with the forearm in a torn sleeve.

Laid out as in the game: the handle runs along +Z here, through the origin.
"""

import numpy as np

from kit import Ball, Cone, Shape, fbm, mix, noise, ridged, step

V = lambda *a: np.array(a, float)
# From the layout in hands.rs, which has -Z in front where this has +Y.
m = lambda x, y, z: V(x, -z, y)
unit = lambda v: v / np.linalg.norm(v)


class Limb(Shape):
    """Pieces that melt into each other, but only touch what lies beside them."""

    def __init__(self, pieces, k, inner):
        self.pieces, self.inner = pieces, inner
        super().__init__("hand", "skin", k, False, np.min([p.low for p in pieces], 0), np.max([p.high for p in pieces], 0))

    def distance(self, p):
        d = self.pieces[0].distance(p)
        for piece in self.pieces[1:]:
            q = piece.distance(p)
            h = np.maximum(self.inner - np.abs(d - q), 0) / self.inner
            d = np.minimum(d, q) - h * h * self.inner * 0.25
        return d


def finger(joints, thick, nail_way):
    """From the knuckle to the tip, with pads between the joints and a nail."""
    a, b, c, d = joints
    r = thick
    pieces = [Cone("hand", a, b, r * 1.04, r * 0.98), Cone("hand", b, c, r * 0.96, r * 0.92), Cone("hand", c, d, r * 0.91, r * 0.76)]
    # The joints are bony on the back, and between them is flesh on the inside.
    pieces += [Ball("hand", b, r * 1.03), Ball("hand", c, r * 0.95)]
    for (p, q), size in zip([(a, b), (b, c)], [0.90, 0.84]):
        pieces.append(Ball("hand", (p + q) / 2 + unit(m(0, (p + q)[2] / 2, 0) - (p + q) / 2) * r * 0.24, r * size))
    along = unit(d - c)
    out = unit(nail_way - along * (nail_way @ along))
    pieces.append(Ball("hand", d - along * r * 0.35 - out * r * 0.16, r * 0.80))
    side = np.cross(along, out)
    nail = Ball("hand", d - along * r * 0.10 + out * r * 0.60, V(r * 0.62, r * 0.78, r * 0.32), part="nail", k=0.0006)
    nail.turn = np.stack([side, along, out], 1).astype(np.float32)
    return Limb(pieces, 0.0016, 0.005), nail


def hand():
    shapes, joints, knuckles = [], [], []
    for i in range(4):
        y = 0.0300 - 0.0192 * i
        long = [0.98, 1.05, 1.0, 0.86][i]
        thick = [0.0100, 0.0103, 0.0099, 0.0088][i]
        # Every finger closes a little more than the one above it.
        j = [
            m(0.047, y, -0.022 + 0.0035 * abs(i - 1)),
            m(0.012, y - 0.001, -0.0465 * long),
            m(-0.0265, y - 0.003, -0.0285 * long),
            m(-0.0315, y - 0.0045, 0.0015),
        ]
        shapes += finger(j, thick, V(-1, 0.1, 0))
        joints += [(j[1], unit(j[2] - j[0]), thick), (j[2], unit(j[3] - j[1]), thick * 0.9)]
        knuckles.append(j[0])
    wrist, elbow = m(0.056, -0.050, 0.052), m(0.170, -0.300, 0.300)
    axis = unit(elbow - wrist)
    at = lambda u: wrist + (elbow - wrist) * u
    # Towards the thumb.
    wide = unit(np.cross(axis, V(1, 0, 0)))
    wide = wide if wide[2] > 0 else -wide
    flat = np.cross(axis, wide)
    flat = flat if flat[0] > 0 else -flat

    # The palm: a slab of four bones, with the balls of the thumb and of the little finger.
    for i, knuckle in enumerate(knuckles):
        root = wrist + wide * (0.0125 - 0.0085 * i) + axis * -0.006
        shapes.append(Cone("hand", knuckle + V(-0.002, 0, 0), root, 0.0122, 0.0150, k=0.007))
        shapes.append(Ball("hand", knuckle + V(0.0035, 0.002, 0), 0.0096, k=0.006))
        shapes.append(Cone("hand", knuckle + V(0.0095, -0.004, 0), root + V(0.0125, 0, 0), 0.0019, 0.0022, k=0.006))
    shapes += [
        Ball("hand", m(0.041, -0.030, 0.018), (0.015, 0.033, 0.016), turn=(-20, 0, 0), k=0.012),
        Ball("hand", m(0.042, 0.004, 0.012), (0.016, 0.034, 0.030), k=0.012),
    ]
    thumb = [m(0.041, -0.022, 0.040), m(0.023, 0.014, 0.0405), m(-0.007, 0.0385, 0.0335), m(-0.0275, 0.0505, 0.0125)]
    shapes += finger(thumb, 0.0113, V(-0.35, -0.75, 0.55))
    joints += [(thumb[1], unit(thumb[2] - thumb[0]), 0.012), (thumb[2], unit(thumb[3] - thumb[1]), 0.0115)]
    shapes += [
        # The root of the thumb and the web towards the first finger.
        Ball("hand", m(0.037, -0.010, 0.034), (0.0165, 0.018, 0.034), turn=(18, -24, 0), k=0.012),
        Ball("hand", m(0.038, 0.012, 0.020), (0.0110, 0.022, 0.017), k=0.012),
    ]
    # Two bones side by side make the wrist wider than it is thick.
    for side, near, far in [(1, 0.0182, 0.036), (-1, 0.0172, 0.034)]:
        o = wide * 0.0105 * side
        shapes += [
            Cone("hand", at(-0.06) + o, at(0.22) + o, near, near * 1.05, k=0.012),
            Cone("hand", at(0.20) + o, at(0.66) + o * 0.9, near * 1.05, far, k=0.018),
        ]
    shapes += [
        Ball("hand", at(0.055) - wide * 0.018 + flat * 0.010, 0.0090, k=0.010),
        Cone("hand", at(0.02) - flat * 0.0155, at(0.40) - flat * 0.020, 0.0030, 0.0065, k=0.010),
        # A strip of cloth wound around the wrist, and the sleeve, rolled up and torn.
    ]
    for turn in range(5):
        u = 0.115 + 0.036 * turn
        lean = wide * 0.004 * (-1) ** turn
        for side in (1, -1):
            o = wide * 0.0105 * side
            shapes.append(Cone("hand", at(u) + o + axis * 0.0035 * side + lean * 0.3, at(u + 0.026) + o + axis * 0.0035 * side - lean * 0.3, 0.0230 + 0.0007 * turn, part="cloth", k=0.0022))
    shapes += [
        Cone("hand", at(0.60), at(1.0), 0.055, 0.066, part="sleeve", k=0.004),
        Cone("hand", at(0.575), at(0.615), 0.0585, 0.0600, part="sleeve", k=0.006),
        Cone("hand", at(0.635), at(0.665), 0.0600, 0.0605, part="sleeve", k=0.006),
    ]

    def near_joints(p):
        """How close to a joint of a finger, and how far along the finger from it."""
        close, along = np.zeros(len(p)), np.zeros(len(p))
        for j, way, r in joints:
            q = p - j
            mask = np.exp(-((q @ way) / (r * 0.62)) ** 2) * (np.linalg.norm(q, axis=1) < r * 1.7)
            along = np.where(mask > close, q @ way, along)
            close = np.maximum(close, mask)
        return close, along

    def veins(p, n):
        lines = step(0.93, 0.995, 1 - np.abs(noise(p, 17, 8)))
        return lines * step(0.35, 0.8, n @ flat) * step(-0.015, 0.02, (p - wrist) @ axis + 0.055)

    def sculpt(p, n, part):
        skin = part["skin"]
        along = (p - wrist) @ axis
        close, u = near_joints(p)
        creases = close * np.abs(np.sin(u * 1150 + 1.2 * noise(p, 260, 12))) ** 0.7
        pores = ridged(p, 420, 2, 3) - 0.5
        round_ = p - wrist - along[:, None] * axis
        angle = np.arctan2(round_ @ np.cross(axis, V(0, 0, 1)), round_[:, 2])
        folds = np.sin(along * 210 + 2.5 * noise(p, 18, 4) + 1.5 * np.sin(angle * 2))
        weave = np.sin(angle * 150) * np.sin(along * 2600)
        threads = np.sin(along * 3400 + 3 * noise(p, 60, 3)) + 0.7 * np.sin(angle * 110)
        body = skin * (0.00013 * pores + 0.00055 * veins(p, n) + 0.00042 * (creases - 0.5 * close) + 0.00035 * noise(p, 75, 5))
        cloth = part["cloth"] * (0.0009 * fbm(p, 95, 3, 7) + 0.00016 * threads)
        return body + cloth + part["sleeve"] * (0.0024 * folds + 0.0022 * fbm(p, 40, 3, 5) + 0.0002 * weave)

    def color(p, n, deep, part):
        base = mix((0.47, 0.245, 0.155), (0.60, 0.345, 0.230), step(-0.5, 0.6, fbm(p, 32, 4, 11)))
        base = mix(base, (0.53, 0.30, 0.205), 0.4 * step(-0.2, 0.5, noise(p, 260, 13)))
        base = base * np.array((0.86, 0.80, 0.76), np.float32)
        # Redder at the joints and the tips, blue veins, dirt in the creases, and a few scratches.
        close, _ = near_joints(p)
        tips = np.zeros(len(p))
        for j, _, r in joints[1::2]:
            tips = np.maximum(tips, 1 - step(0.012, 0.036, np.linalg.norm(p - j, axis=1)))
        base = mix(base, (0.57, 0.225, 0.155), np.clip(0.42 * close + 0.30 * tips, 0, 0.6))
        base = mix(base, (0.34, 0.225, 0.205), 0.30 * veins(p, n))
        base = mix(base, (0.21, 0.095, 0.055), 0.70 * step(0.12, 1.0, deep))
        base = mix(base, (0.17, 0.110, 0.070), 0.55 * step(0.05, 0.55, fbm(p, 34, 4, 31)))
        scratch = step(0.985, 0.997, 1 - np.abs(noise(p * [1, 1, 0.4], 26, 52))) * step(0.25, 0.4, noise(p, 13, 45))
        base = mix(base, (0.30, 0.035, 0.025), 0.75 * scratch)
        nail = mix((0.70, 0.49, 0.40), (0.42, 0.29, 0.22), step(0.0, 0.7, noise(p, 160, 6)))
        nail = mix(nail, (0.12, 0.075, 0.050), 0.8 * step(0.05, 0.8, deep))
        base = mix(base, nail, part["nail"])
        strip = mix((0.34, 0.285, 0.195), (0.50, 0.43, 0.315), step(-0.5, 0.5, fbm(p, 40, 4, 19)))
        strip = mix(strip, (0.16, 0.115, 0.070), 0.85 * step(-0.25, 0.5, fbm(p, 24, 3, 23)))
        strip = mix(strip, (0.06, 0.042, 0.028), step(0.05, 0.9, deep))
        base = mix(base, strip, part["cloth"])
        cloth = mix((0.115, 0.095, 0.062), (0.215, 0.180, 0.120), step(-0.5, 0.6, fbm(p, 22, 4, 9)))
        cloth = mix(cloth, (0.030, 0.022, 0.016), step(0.0, 1.0, deep))
        base = mix(base, cloth, part["sleeve"])
        rough = 0.52 + 0.08 * fbm(p, 60, 3, 4) + 0.12 * step(0.1, 0.8, deep)
        rough = rough + (0.92 - rough) * (part["sleeve"] + part["cloth"]) + (0.30 - rough) * part["nail"]
        return base, rough

    return dict(name="hand", shapes=shapes, voxel=0.00070, sculpt=sculpt, color=color, triangles=16000, reach=0.004,
                eye=((0, 0, 0), 0.0))

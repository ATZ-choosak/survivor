"""The right hand of the player around an upright handle, with the forearm in a torn sleeve.

Laid out as in the game: the handle runs along +Z here, through the origin.
"""

import numpy as np

from kit import Ball, Cone, cells, fbm, mix, noise, ridged, step

V = lambda *a: np.array(a, float)
# From the layout in hands.rs, which has -Z in front where this has +Y.
m = lambda x, y, z: V(x, -z, y)


def hand():
    shapes = []
    # Palm: the ball of the thumb, the heel, and the back with its tendons.
    shapes += [
        Ball("hand", m(0.043, -0.002, 0.004), (0.024, 0.040, 0.050), k=0.012),
        Ball("hand", m(0.036, 0.004, 0.030), (0.022, 0.024, 0.044), k=0.014),
        Ball("hand", m(0.022, -0.012, 0.043), (0.023, 0.019, 0.034), turn=(0, 24, 0), k=0.014),
        Ball("hand", m(0.044, -0.036, 0.024), (0.022, 0.030, 0.024), k=0.014),
    ]
    for i in range(4):
        z = 0.040 - 0.0265 * i
        long = [0.96, 1.05, 1.0, 0.86][i]
        thick = [0.0118, 0.0122, 0.0116, 0.0102][i]
        j = [m(0.050, z, -0.022), m(0.022, z - 0.002, -0.050 * long), m(-0.022, z - 0.004, -0.041 * long), m(-0.0335, z - 0.006, -0.004)]
        wrist = m(0.052, -0.052 + 0.006 * i, 0.044)
        shapes += [
            Cone("hand", wrist, j[0], 0.0040, 0.0060, k=0.010),
            Ball("hand", j[0] + V(0.002, 0, 0), thick * 1.12, k=0.008),
            Cone("hand", j[0], j[1], thick * 1.02, thick * 0.98, k=0.006),
            Ball("hand", j[1], thick * 1.10, k=0.004),
            Cone("hand", j[1], j[2], thick * 0.95, thick * 0.90, k=0.004),
            Ball("hand", j[2], thick * 0.99, k=0.004),
            Cone("hand", j[2], j[3], thick * 0.90, thick * 0.80, k=0.004),
            Ball("hand", j[3] + V(-0.0068, -0.001, 0), V(0.0040, 0.0075, 0.0062), part="nail", k=0.001),
        ]
    t = [m(0.034, -0.012, 0.046), m(0.012, 0.030, 0.047), m(-0.020, 0.050, 0.034)]
    shapes += [
        Cone("hand", t[0], t[1], 0.0165, 0.0135, k=0.010),
        Ball("hand", t[1], 0.0142, k=0.005),
        Cone("hand", t[1], t[2], 0.0135, 0.0112, k=0.005),
        Ball("hand", t[2] + V(-0.003, -0.0078, 0.002), V(0.0078, 0.0040, 0.0066), turn=(0, 30, 0), part="nail", k=0.001),
    ]
    wrist, elbow = m(0.050, -0.052, 0.050), m(0.170, -0.300, 0.300)
    way = (elbow - wrist) / np.linalg.norm(elbow - wrist)
    at = lambda u: wrist + (elbow - wrist) * u
    shapes += [
        Cone("hand", at(-0.08), at(0.12), 0.0265, 0.0265, k=0.018),
        Cone("hand", at(0.08), at(0.62), 0.0265, 0.044, k=0.02),
        Ball("hand", at(0.02) + V(0.022, 0.006, 0.004), 0.0095, k=0.012),
        Cone("hand", at(0.05) + V(-0.010, 0.016, 0.006), at(0.45) + V(-0.012, 0.020, 0.010), 0.0060, 0.012, k=0.014),
        # The sleeve, rolled up and torn.
        Cone("hand", at(0.60), at(1.0), 0.055, 0.066, part="sleeve", k=0.004),
        Cone("hand", at(0.575), at(0.615), 0.0585, 0.0600, part="sleeve", k=0.006),
        Cone("hand", at(0.635), at(0.665), 0.0600, 0.0605, part="sleeve", k=0.006),
    ]
    axis = way

    def sculpt(p, n, part):
        skin = part["skin"]
        along = (p - wrist) @ axis
        lines = ridged(p, 120, 2, 3) - 0.5
        veins = step(0.90, 0.99, 1 - np.abs(noise(p * 1.0, 24, 8))) * step(0.0, 0.5, n[:, 0])
        round_ = p - wrist - along[:, None] * axis
        angle = np.arctan2(round_ @ np.cross(axis, V(0, 0, 1)), round_[:, 2])
        folds = np.sin(along * 210 + 2.5 * noise(p, 18, 4) + 1.5 * np.sin(angle * 2))
        weave = np.sin(angle * 150) * np.sin(along * 2600)
        return skin * (0.00075 * lines + 0.0011 * veins + 0.0003 * noise(p, 420, 3)) + part["sleeve"] * (0.0024 * folds + 0.0022 * fbm(p, 40, 3, 5) + 0.0002 * weave)

    def color(p, n, deep, part):
        base = mix((0.40, 0.205, 0.125), (0.56, 0.315, 0.205), step(-0.5, 0.6, fbm(p, 26, 4, 11)))
        # Redder at the joints and the tips, blue veins, dirt in the creases, and a few cuts.
        tips = step(0.012, -0.03, p[:, 0]) + 0.6 * step(0.035, 0.055, p[:, 1])
        base = mix(base, (0.52, 0.20, 0.145), 0.45 * np.clip(tips, 0, 1))
        base = mix(base, (0.26, 0.17, 0.16), 0.35 * step(0.90, 0.99, 1 - np.abs(noise(p, 24, 8))) * step(0.0, 0.5, n[:, 0]))
        base = mix(base, (0.13, 0.060, 0.035), 0.75 * step(0.1, 1.0, deep))
        base = mix(base, (0.10, 0.065, 0.040), 0.62 * step(0.05, 0.5, fbm(p, 30, 4, 31)))
        base = mix(base, (0.24, 0.020, 0.015), 0.85 * step(0.975, 0.995, 1 - np.abs(noise(p * [1, 1, 0.5], 21, 44))) * step(0.2, 0.4, noise(p, 9, 45)))
        nail = mix((0.60, 0.40, 0.31), (0.16, 0.10, 0.07), step(0.0, 0.6, noise(p, 160, 6)))
        base = mix(base, nail, part["nail"])
        cloth = mix((0.115, 0.095, 0.062), (0.215, 0.180, 0.120), step(-0.5, 0.6, fbm(p, 22, 4, 9)))
        cloth = mix(cloth, (0.030, 0.022, 0.016), step(0.0, 1.0, deep))
        base = mix(base, cloth, part["sleeve"])
        rough = 0.50 + 0.14 * fbm(p, 60, 3, 4) + 0.12 * step(0.1, 0.8, deep)
        return base, rough + (0.92 - rough) * part["sleeve"] + (0.32 - rough) * part["nail"]

    return dict(name="hand", shapes=shapes, voxel=0.00082, sculpt=sculpt, color=color, triangles=6000, reach=0.005,
                eye=((0, 0, 0), 0.0))

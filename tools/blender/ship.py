"""The ship as it was before the storm, and the parts that are stolen from it, as FBX files in
art/models/ship_parts: `blender --background --python tools/blender/ship.py -- [name ...]`.

Only makes files that are missing, unless they are named. Afterwards `cook.py -- props` brings
them into the game. x is right, +y the front, and z up from the keel. The hull has the shape of
`hull_point` in crates/game/src/models.rs, so that it is the same ship that lies on the beach.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bmesh
import bpy
from mathutils import Matrix, Vector

import art
import blocks
import kit
import structures

V = Vector
HALF_LENGTH = 4.1
OAK, DARK, DECK = (0.235, 0.120, 0.055), (0.105, 0.056, 0.030), (0.330, 0.225, 0.125)
BELOW, BAND, TRIM = (0.120, 0.035, 0.025), (0.075, 0.125, 0.135), (0.480, 0.430, 0.330)
SAIL, ROPE, IRON = (0.560, 0.500, 0.390), (0.360, 0.260, 0.140), (0.130, 0.140, 0.155)
BRASS, GREEN, RUST = (0.620, 0.400, 0.130), (0.060, 0.120, 0.095), (0.260, 0.095, 0.045)
GLASS, WORN = (1.0, 0.56, 0.20), "metal_worn_0.35"


def smooth(a, b, x):
    t = min(max((x - a) / (b - a), 0), 1)
    return t * t * (3 - 2 * t)


def hull(along, up, side=1):
    """On the outside, from the bow at 0 to the stern at 1, and from the keel at 0 to the rail."""
    along = min(max(along, 0), 1)
    aft = 1 - along
    full = (1 - aft**2.6) ** 0.75 * (1 - 0.35 * along**4)
    rail, keel = 1.75 + 2.1 * aft**2.6 + 0.75 * along**3.5, 0.9 * aft**5 + 0.25 * along**5
    turn = up * math.pi / 2
    width = max(math.sin(turn), 0) ** 0.75 * (0.92 + 0.08 * up)
    return V((
        side * (1.5 * full * width + 0.05),
        HALF_LENGTH - 2 * HALF_LENGTH * along + 0.75 * aft**6 * up,
        keel + (rail - keel) * max(1 - math.cos(turn), 0) ** 0.85,
    ))


def deck_height(along):
    return 1.28 + 0.95 * (1 - along) ** 2.6 + 0.40 * along**3.5


def up_at(along, z):
    """How far up the side a height is."""
    low, high = 0.0, 1.0
    for _ in range(24):
        middle = (low + high) / 2
        low, high = (middle, high) if hull(along, middle).z < z else (low, middle)
    return low


def half_width(y, z):
    """Inside of the planks at a place."""
    along = (HALF_LENGTH - y) / (2 * HALF_LENGTH)
    return hull(along, up_at(along, z)).x - 0.05 if 0 <= along <= 1 else 0


def along_of(y):
    return min(max((HALF_LENGTH - y) / (2 * HALF_LENGTH), 0), 1)


class Model(structures.Model):
    def strip(self, rows, color, kind="plank", metres=0.9):
        """A closed solid through outlines that follow each other."""
        part = bmesh.new()
        rings = [[part.verts.new(p) for p in row] for row in rows]
        n = len(rings[0])
        for a, b in zip(rings, rings[1:]):
            for i in range(n):
                part.faces.new((a[i], a[(i + 1) % n], b[(i + 1) % n], b[i]))
        part.faces.new(rings[0][::-1])
        part.faces.new(rings[-1])
        bmesh.ops.recalc_face_normals(part, faces=part.faces[:])
        self.add(part, Matrix(), color, kind, smooth=True, metres=metres)

    def tube(self, points, r, color, kind="rope", sides=6, metres=0.35):
        points = [V(p) for p in points]
        rows = []
        for i, p in enumerate(points):
            way = (points[min(i + 1, len(points) - 1)] - points[max(i - 1, 0)]).normalized()
            one = way.cross(V((0.3, 0.2, 1)) if abs(way.z) < 0.8 else V((1, 0.2, 0))).normalized()
            two, size = way.cross(one), r[i] if isinstance(r, (list, tuple)) else r
            rows.append([p + (one * math.cos(t) + two * math.sin(t)) * size for t in (2 * math.pi * k / sides for k in range(sides))])
        self.strip(rows, color, kind, metres)

    def ring(self, middle, r, thick, color, kind="plank", axis="Y", count=24, sides=6, metres=0.9):
        part, turns = bmesh.new(), {"X": ((0, 1, 0), (0, 0, 1), (1, 0, 0)), "Y": ((1, 0, 0), (0, 0, 1), (0, 1, 0)), "Z": ((1, 0, 0), (0, 1, 0), (0, 0, 1))}
        a, b, c = (V(v) for v in turns[axis])
        rings = []
        for i in range(count):
            t = 2 * math.pi * i / count
            out = a * math.cos(t) + b * math.sin(t)
            rings.append([part.verts.new(out * (r + thick * math.cos(s)) + c * thick * math.sin(s)) for s in (2 * math.pi * k / sides for k in range(sides))])
        for i in range(count):
            p, q = rings[i], rings[(i + 1) % count]
            for k in range(sides):
                part.faces.new((p[k], p[(k + 1) % sides], q[(k + 1) % sides], q[k]))
        bmesh.ops.recalc_face_normals(part, faces=part.faces[:])
        self.add(part, Matrix.Translation(V(middle)), color, kind, smooth=True, metres=metres)

    def turned(self, a, b, rings, color, kind="metal", sides=14, metres=0.6):
        """Something from a lathe: pairs of how far from `a` to `b`, and how thick."""
        a, b = V(a), V(b)
        way = (b - a).normalized()
        one = way.cross(V((0, 0, 1)) if abs(way.z) < 0.8 else V((1, 0, 0))).normalized()
        two = way.cross(one)
        rows = [[a.lerp(b, t) + (one * math.cos(s) + two * math.sin(s)) * r for s in (2 * math.pi * k / sides for k in range(sides))] for t, r in rings]
        self.strip(rows, color, kind, metres)

    def sheet(self, at, columns, rows, color, thick=0.012):
        """Cloth: `at` gives a place for two numbers from 0 to 1."""
        part = bmesh.new()
        grid = [[V(at(i / columns, j / rows)) for i in range(columns + 1)] for j in range(rows + 1)]
        out = (grid[0][-1] - grid[0][0]).cross(grid[-1][0] - grid[0][0]).normalized() * thick
        faces = [[[part.verts.new(p + out * s) for p in row] for row in grid] for s in (-0.5, 0.5)]
        for k, side in enumerate(faces):
            for j in range(rows):
                for i in range(columns):
                    four = [side[j][i], side[j][i + 1], side[j + 1][i + 1], side[j + 1][i]]
                    part.faces.new(four if k else four[::-1])
        edge = [(0, i) for i in range(columns)] + [(j, columns) for j in range(rows)] + [(rows, i) for i in range(columns, 0, -1)] + [(j, 0) for j in range(rows, 0, -1)]
        for (a, b), (c, d) in zip(edge, edge[1:] + edge[:1]):
            part.faces.new((faces[0][a][b], faces[0][c][d], faces[1][c][d], faces[1][a][b]))
        bmesh.ops.recalc_face_normals(part, faces=part.faces[:])
        self.add(part, Matrix(), color, "cloth", smooth=True)

    def save(self, name):
        data = bpy.data.meshes.new(name)
        self.mesh.to_mesh(data)
        for face in data.polygons:
            face.use_smooth = True
        data.set_sharp_from_angle(angle=math.radians(38))
        ob = bpy.data.objects.new(name, data)
        bpy.context.scene.collection.objects.link(ob)
        number = {v: k for k, v in blocks.SURFACE.items()}
        for kind in self.kinds:
            base = kind.split("_")[0]
            material = blocks.material(number.get(base, blocks.PLAIN), 0, {})
            material.name = kind
            data.materials.append(material)
        blocks.plain_links(ob)
        art.save_fbx(os.path.join(art.MODELS, "ship_parts", name + ".fbx"), [ob])
        data.calc_loop_triangles()
        print(f"  {name}: {len(data.loop_triangles)} triangles", flush=True)


# ---------------------------------------------------------------- the ship


def side_strip(m, side, from_, to, outline, color, steps=24, **how):
    """Along the side: `outline` gives the corners at a place, seen from the front."""
    m.strip([outline(from_ + (to - from_) * i / steps, side) for i in range(steps + 1)], color, **how)


def planking(m):
    strakes = 12
    for side in (-1, 1):
        for k in range(strakes):
            low, high = k / strakes, (k + 1) / strakes

            def outline(t, s):
                def out(up):
                    a, u = min(max(t, 0.02), 0.98), min(max(up, 0.04), 0.96)
                    n = (hull(a, u + 0.03, s) - hull(a, u - 0.03, s)).cross(hull(a + 0.01, u, s) - hull(a - 0.01, u, s)).normalized()
                    return n if n.x * s > 0 else -n

                a, b, na, nb = hull(t, low, s), hull(t, high, s), out(low), out(high)
                # Every plank lies over the one below.
                return [a + na * 0.030, b + nb * 0.004, b - nb * 0.040, a - na * 0.040]

            color = BAND if k == strakes - 2 else TRIM if k == strakes - 3 else BELOW if high < 0.56 else OAK
            # Two lengths with the joint in another place than that of the neighbours.
            joint = (0.38, 0.62, 0.50)[k % 3]
            side_strip(m, side, 0, joint - 0.0008, outline, color, 16)
            side_strip(m, side, joint + 0.0008, 1, outline, color, 16)

        def rail(t, s):
            p = hull(t, 1, s)
            return [p + V((s * 0.09, 0, -0.01)), p + V((s * 0.09, 0, 0.05)), p + V((-s * 0.13, 0, 0.05)), p + V((-s * 0.13, 0, -0.01))]

        def wale(t, s):
            p = hull(t, 0.80, s)
            return [p + V((s * 0.015, 0, -0.045)), p + V((s * 0.085, 0, -0.03)), p + V((s * 0.085, 0, 0.03)), p + V((s * 0.015, 0, 0.045))]

        side_strip(m, side, 0.0, 1.0, rail, DARK, 30)
        side_strip(m, side, 0.01, 1.0, wale, DARK, 30)
        # Stanchions between the deck and the rail.
        for i in range(1, 15):
            t = i / 15
            a = hull(t, up_at(t, deck_height(t) - 0.05), side) - V((side * 0.075, 0, 0))
            b = hull(t, 1, side) - V((side * 0.075, 0, 0))
            m.beam(a, b, 0.075, 0.06, DARK, up=(side, 0, 0), bevel=0.006)


def backbone(m):
    keel = [hull(i / 20, 0).lerp(hull(i / 20, 0, -1), 0.5) for i in range(21)]
    m.strip([[p + V((x, 0, z)) for x, z in ((-0.08, 0.05), (0.08, 0.05), (0.07, -0.17), (-0.07, -0.17))] for p in keel], DARK)
    stem = [(hull(0, i / 12).lerp(hull(0, i / 12, -1), 0.5)) for i in range(13)]
    stem.append(stem[-1] + V((0, 0.05, 0.34)))
    m.strip([[p + V((x, y, 0)) for x, y in ((-0.09, -0.10), (0.09, -0.10), (0.055, 0.17), (-0.055, 0.17))] for p in stem], DARK)
    # Closed at the stern, with a frame around it.
    rows = 8
    for i in range(rows):
        low, high = 0.03 + 0.97 * i / rows, 0.03 + 0.97 * (i + 1) / rows
        a, b = hull(1, low), hull(1, high)
        m.strip([[V((s * a.x, a.y + 0.02, a.z)), V((s * b.x, b.y + 0.02, b.z)), V((s * b.x, b.y - 0.05, b.z)), V((s * a.x, a.y - 0.05, a.z))] for s in (-1, 1)], BAND if i == rows - 1 else OAK)
    top = hull(1, 1)
    m.beam((-top.x - 0.07, top.y - 0.02, top.z + 0.03), (top.x + 0.07, top.y - 0.02, top.z + 0.03), 0.20, 0.07, DARK)
    # The rudder below the water, on iron hinges.
    m.beam((0, -4.20, 0.10), (0, -4.20, 1.95), 0.10, 0.09, DARK, up=(1, 0, 0))
    m.box((0, -4.42, 0.55), (0.06, 0.40, 0.95), BELOW, bevel=0.015)
    for z in (0.35, 0.85, 1.45):
        m.box((0, -4.22, z), (0.11, 0.18, 0.05), IRON, WORN, bevel=0.005)


def deck(m):
    wide = 0.15
    # Dark below, so that no water shines through the joints.
    rows = []
    for i in range(31):
        t = 0.015 + 0.985 * i / 30
        y, z = HALF_LENGTH - 2 * HALF_LENGTH * t, deck_height(t)
        x = max(half_width(y, z), 0.02)
        rows.append([V((-x, y, z - 0.03)), V((x, y, z - 0.03)), V((x, y, z - 0.07)), V((-x, y, z - 0.07))])
    m.strip(rows, (0.02, 0.013, 0.008))
    for i in range(-9, 10):
        x = i * wide
        inside = [y for y in (4.0 - 0.1 * k for k in range(82)) if half_width(y, deck_height(along_of(y))) > abs(x) + 0.02]
        if len(inside) < 3:
            continue
        start, end = max(inside), max(min(inside), -4.08)
        cut = m.rng.uniform(end + 1.2, start - 1.2) if start - end > 3 else None
        for a, b in ([(start, cut + 0.003), (cut - 0.003, end)] if cut else [(start, end)]):
            steps = max(3, round((a - b) / 0.35))
            line = []
            for k in range(steps + 1):
                y = a + (b - a) * k / steps
                z = deck_height(along_of(y))
                line.append([V((x - wide / 2 + 0.004, y, z)), V((x + wide / 2 - 0.004, y, z)), V((x + wide / 2 - 0.004, y, z - 0.035)), V((x - wide / 2 + 0.004, y, z - 0.035))])
            m.strip(line, DECK)
    for side in (-1, 1):
        def waterway(t, s):
            y, z = HALF_LENGTH - 2 * HALF_LENGTH * t, deck_height(t)
            x = max(half_width(y, z), 0.02)
            return [V((s * x, y, z - 0.02)), V((s * x, y, z + 0.035)), V((s * max(x - 0.14, 0), y, z + 0.022)), V((s * max(x - 0.14, 0), y, z - 0.02))]

        side_strip(m, side, 0.03, 1.0, waterway, DARK, 30)

    # A plate in the bow, where the boards would end in points.
    plate = []
    for i in range(9):
        t = 0.012 + 0.125 * i / 8
        y, z = HALF_LENGTH - 2 * HALF_LENGTH * t, deck_height(t)
        x = max(half_width(y, z), 0.02)
        plate.append([V((-x, y, z + 0.028)), V((x, y, z + 0.028)), V((x, y, z - 0.01)), V((-x, y, z - 0.01))])
    m.strip(plate, DARK)


def on_deck(x, y, up=0.0):
    return V((x, y, deck_height(along_of(y)) + up))


def furniture(m):
    # The roof of the cabin below, with a hatch and lit windows.
    y0, y1, x, high = 0.95, 2.35, 0.50, 0.74
    base = on_deck(0, y0).z - 0.03
    for s in (-1, 1):
        m.box((s * x, (y0 + y1) / 2, base + high / 2), (0.05, y1 - y0, high + 0.12), OAK)
        for y in (1.25, 1.65, 2.05):
            m.ring((s * (x + 0.028), y, base + 0.55), 0.085, 0.018, BRASS, "metal", "X", 16)
            m.turned((s * (x + 0.02), y, base + 0.55), (s * (x + 0.034), y, base + 0.55), ((0, 0.08), (1, 0.08)), GLASS, "plain_glow_2.5")
    for y in (y0, y1):
        m.box((0, y, base + high / 2), (2 * x + 0.05, 0.05, high + 0.12), OAK)
    for i in range(7):
        a = -0.60 + 0.20 * i
        crown = lambda q: base + high + 0.10 - 0.16 * q * q
        m.beam((a, y0 - 0.06, crown(a)), (a, y1 + 0.06, crown(a)), 0.196, 0.035, TRIM if abs(i - 3) == 3 else DECK, up=(0.3 * a, 0, 1), bevel=0.006)
    m.box((0, 1.38, base + high + 0.145), (0.56, 0.62, 0.07), DARK)
    m.box((0, 1.38, base + high + 0.19), (0.48, 0.54, 0.03), OAK)
    # The engine has a box of its own, with a pipe.
    b = on_deck(0, -1.4).z
    m.box((0, -1.4, b + 0.24), (0.72, 0.80, 0.50), OAK, bevel=0.015)
    m.box((0, -1.4, b + 0.51), (0.82, 0.90, 0.05), DARK, bevel=0.012)
    for y in (-1.62, -1.4, -1.18):
        for s in (-1, 1):
            m.box((s * 0.365, y, b + 0.28), (0.012, 0.15, 0.22), DARK, bevel=0)
    m.tube([(-0.24, -1.66, b + 0.50), (-0.24, -1.66, b + 1.25), (-0.24, -1.70, b + 1.36), (-0.24, -1.82, b + 1.42)], 0.05, IRON, WORN, 10)
    # Casks, lashed to the side, and a chest.
    for x, y, r in ((-0.98, 0.15, 0.21), (-1.02, -0.32, 0.20)):
        foot = on_deck(x, y)
        m.turned(foot, foot + V((0, 0, 0.60)), ((0, r * 0.82), (0.12, r * 0.93), (0.35, r * 1.02), (0.5, r * 1.05), (0.65, r * 1.02), (0.88, r * 0.93), (1, r * 0.82)), OAK, "plank", 16)
        for z, k in ((0.08, 0.90), (0.20, 0.98), (0.40, 0.98), (0.52, 0.90)):
            m.ring(foot + V((0, 0, z)), r * k + 0.004, 0.011, IRON, WORN, "Z", 18, 4)
    at = on_deck(-0.88, -2.35)
    m.box(at + V((0, 0, 0.17)), (0.36, 0.62, 0.34), OAK)
    m.box(at + V((0, 0, 0.365)), (0.40, 0.66, 0.06), DARK, bevel=0.015)
    for y in (-0.22, 0.22):
        m.box(at + V((0, y, 0.20)), (0.375, 0.04, 0.40), IRON, WORN, bevel=0.004)
    # Coils of rope.
    for x, y, r in ((0.95, -2.75, 0.17), (0.42, 2.85, 0.15), (-0.80, -1.05, 0.15)):
        for i in range(4):
            m.ring(on_deck(x, y, 0.025 + 0.045 * i) + V((0.008 * (-1) ** i, 0, 0)), r - 0.01 * (i % 2), 0.025, ROPE, "rope", "Z", 20, 6, 0.3)
    # A ring to throw to whoever falls in.
    along = along_of(-2.1)
    inside = hull(along, 0.86).x - 0.14
    m.ring((-inside, -2.1, 1.86), 0.19, 0.05, TRIM, "cloth", "X", 24, 8)
    # Windlass, bitts and anchor at the bow.
    z = on_deck(0, 2.95).z
    for s in (-1, 1):
        m.box((s * 0.30, 3.02, z + 0.17), (0.08, 0.14, 0.40), DARK)
    m.turned((-0.27, 3.02, z + 0.22), (0.27, 3.02, z + 0.22), ((0, 0.055), (0.2, 0.075), (0.5, 0.065), (0.8, 0.075), (1, 0.055)), OAK, "plank")
    a = hull(0.12, 0.90) + V((0.10, 0, 0.0))
    m.tube([a + V((0, 0.10, 0.16)), a + V((0.02, -0.10, -0.55))], 0.028, IRON, WORN, 8)
    m.tube([a + V((0.02, 0.18, -0.34)), a + V((0.03, 0.06, -0.52)), a + V((0.03, -0.11, -0.58)), a + V((0.03, -0.28, -0.46)), a + V((0.02, -0.36, -0.27))], [0.012, 0.028, 0.034, 0.028, 0.012], IRON, WORN, 8)
    m.ring(a + V((0, 0.11, 0.21)), 0.05, 0.012, IRON, WORN, "X", 12)


MAST = V((0, 0.5, 0.5))
TOP = 8.1


def rig(m):
    m.turned(MAST, V((0, 0.42, TOP)), ((0, 0.12), (0.3, 0.115), (0.8, 0.085), (1, 0.05)), OAK, "plank", 14)
    m.ring((0, 0.5, on_deck(0, 0.5).z + 0.03), 0.14, 0.035, DARK, "plank", "Z", 16)
    for z in (3.0, 5.9, 6.9):
        m.ring((0, 0.49 - 0.01 * (z - 3), z), 0.105 - 0.008 * (z - 3), 0.016, IRON, WORN, "Z", 16)
    m.turned((0, 0.42, TOP), (0, 0.42, TOP + 0.10), ((0, 0.05), (0.3, 0.08), (0.7, 0.08), (1, 0.03)), BRASS, "metal")
    # The boom and the gaff stand out to port, and a reef is taken in.
    boom = V((-math.sin(0.50), -math.cos(0.50), 0.05))
    gaff = V((-math.sin(0.62), -math.cos(0.62), 0.95)).normalized()
    tack, throat = V((0, 0.36, 2.95)), V((0, 0.34, 5.35))
    clew, peak = tack + boom * 3.45, throat + gaff * 2.55
    m.turned(tack, tack + boom * 3.75, ((0, 0.05), (0.5, 0.07), (1, 0.045)), OAK, "plank", 10)
    m.turned(throat - gaff * 0.1, throat + gaff * 2.8, ((0, 0.05), (0.5, 0.055), (1, 0.035)), OAK, "plank", 10)
    wind = boom.cross(V((0, 0, 1))).normalized()
    wind = wind if wind.x < 0 else -wind

    def main(u, v):
        low, high = tack.lerp(clew, u) + V((0, 0, 0.10)), throat.lerp(peak, u) - V((0, 0, 0.05))
        belly = 0.42 * math.sin(math.pi * min(u * 1.15, 1) ** 0.75) * (0.35 + 0.65 * math.sin(math.pi * min(max(v, 0), 1)))
        return low.lerp(high, v) + wind * belly

    # Cloths that were sewn together, each a little other than the next.
    cloths = 6
    for k in range(cloths):
        m.sheet(lambda u, v, k=k: main((k + u * 1.03) / cloths, v), 4, 14, SAIL)
    for u0, u1, v0, v1 in ((0, 1, 0.19, 0.19), (0, 0, 0, 1), (1, 1, 0, 1)):
        m.tube([main(u0 + (u1 - u0) * i / 20, v0 + (v1 - v0) * i / 20) for i in range(21)], 0.014, ROPE)
    for i in range(1, 12):
        p = main(i / 12, 0.19)
        for s in (-1, 1):
            m.tube([p + wind * 0.02 * s, p + wind * 0.035 * s - V((0, 0, 0.10)), p + wind * 0.03 * s + boom * 0.02 - V((0, 0, 0.22))], 0.006, ROPE, sides=4)
    # What the reef has taken in, along the boom.
    m.tube([tack + boom * (0.05 + 3.35 * i / 24) + V((0, 0, 0.11 + 0.015 * math.sin(i * 1.7))) for i in range(25)], [0.03 + 0.055 * math.sin(math.pi * (i + 1) / 26) ** 0.4 + 0.008 * (i % 2) for i in range(25)], SAIL, "cloth", 9, 0.9)
    for i in range(7):
        m.ring((0, 0.475, 3.2 + 0.34 * i), 0.13, 0.013, DARK, "plank", "Z", 16, 5)
    # The bowsprit with a jib.
    stem = hull(0, 1).lerp(hull(0, 1, -1), 0.5)
    tip = stem + V((0, 1.75, 0.42))
    m.turned(stem + V((0, -1.0, -0.10)), tip, ((0, 0.085), (0.5, 0.08), (1, 0.045)), OAK, "plank", 12)
    head, foot, corner = V((0, 0.55, 6.75)), tip + V((0, -0.12, 0.10)), V((-0.72, 1.55, 3.05))

    def jib(u, v):
        fore, after = foot.lerp(head, v), corner.lerp(head, v)
        return fore.lerp(after, u) + V((-0.34 * math.sin(math.pi * u) * (1 - v) ** 0.6 * min(1, v * 4 + 0.35), 0, 0))

    for k in range(3):
        m.sheet(lambda u, v, k=k: jib(u * 1.0, (k + v * 1.02) / 3 * 0.985), 8, 5, SAIL)
    m.tube([jib(1, i / 12 * 0.985) for i in range(13)], 0.012, ROPE)
    m.tube([jib(i / 12, 0) for i in range(13)], 0.012, ROPE)
    # What holds the mast, with steps to climb on.
    up = V((0, 0.47, 6.85))
    m.tube([tip, V((0, 0.44, 7.0))], 0.014, ROPE)
    m.tube([tip - V((0, 0.1, 0.04)), hull(0, 0.35).lerp(hull(0, 0.35, -1), 0.5) + V((0, 0.16, 0))], 0.016, IRON, WORN)
    for s in (-1, 1):
        feet = []
        for t in (0.42, 0.49, 0.56):
            low = hull(t, 1, s) + V((s * 0.05, 0, 0.05))
            feet.append(low)
            m.box(low + V((0, 0, -0.10)), (0.03, 0.06, 0.34), IRON, WORN, bevel=0.004)
            m.turned(low + V((0, 0, 0.05)), low + V((0, 0, 0.17)), ((0, 0.03), (0.3, 0.05), (0.7, 0.05), (1, 0.03)), DARK, "plank", 8)
            m.tube([low + V((0, 0, 0.1)), up + V((s * 0.06, 0, 0))], 0.015, ROPE)
        for i in range(1, 12):
            k = 0.06 + 0.058 * i
            m.tube([f.lerp(up, k) for f in feet], 0.009, ROPE, sides=4)
        m.tube([hull(0.97, 1, s) + V((-s * 0.1, 0, 0.05)), V((s * 0.03, 0.42, 7.2))], 0.012, ROPE)
    # Lines that lead down from above.
    m.tube([peak, V((0, 0.44, 7.5))], 0.011, ROPE)
    m.tube([throat.lerp(peak, 0.5), V((0, 0.44, 7.2))], 0.011, ROPE)
    m.tube([clew + V((0, 0, -0.05)), on_deck(-0.5, -3.3, 0.1)], 0.013, ROPE)
    m.tube([corner, on_deck(-1.15, 0.75, 0.35)], 0.012, ROPE)
    for x, y in ((0.13, 0.55), (-0.13, 0.52), (0.06, 0.64)):
        m.tube([on_deck(x, y, 0.5), V((x * 0.6, 0.5, 6.8))], 0.009, ROPE, sides=4)
        m.ring(on_deck(x * 1.25, y, 0.55), 0.07, 0.018, ROPE, "rope", "X", 12, 5, 0.3)


def lantern(m, at, s=1.0):
    at = V(at)
    m.turned(at, at + V((0, 0, 0.20 * s)), ((0, 0.055 * s), (0.5, 0.066 * s), (1, 0.05 * s)), GLASS, "plain_glow_9.0", 10)
    m.turned(at - V((0, 0, 0.05 * s)), at, ((0, 0.085 * s), (1, 0.07 * s)), BRASS, "metal")
    m.turned(at + V((0, 0, 0.20 * s)), at + V((0, 0, 0.32 * s)), ((0, 0.09 * s), (0.5, 0.045 * s), (1, 0.02 * s)), BRASS, "metal")
    for i in range(4):
        t = math.pi / 4 + i * math.pi / 2
        o = V((math.cos(t), math.sin(t), 0)) * 0.072 * s
        m.tube([at + o, at + o + V((0, 0, 0.20 * s))], 0.007 * s, BRASS, "metal", 4)
    m.ring(at + V((0, 0, 0.36 * s)), 0.035 * s, 0.006 * s, BRASS, "metal", "Y", 10, 4)


def whole_ship(m):
    planking(m)
    backbone(m)
    deck(m)
    furniture(m)
    rig(m)
    # Lights at the stern, on an iron arm, and beside the mast. See `ship` in shapes/ship.rs.
    top = hull(1, 1).z
    m.tube([(0, -4.08, top), (0, -4.12, top + 0.50), (0, -4.30, top + 0.66), (0, -4.42, top + 0.60)], 0.02, IRON, WORN)
    lantern(m, (0, -4.42, top + 0.18), 1.25)
    lantern(m, (0.21, 0.42, 2.55))
    m.tube([(0.08, 0.46, 2.93), (0.21, 0.42, 2.92)], 0.014, IRON, WORN)


# ---------------------------------------------------------------- the parts


def rudder(m):
    """The wheel on its post."""
    m.turned((0, -0.10, -0.75), (0, -0.10, 0.06), ((0, 0.13), (0.05, 0.13), (0.08, 0.085), (0.5, 0.07), (0.9, 0.085), (1, 0.06)), DARK, "plank", 12)
    m.turned((0, -0.17, 0), (0, 0.07, 0), ((0, 0.05), (0.15, 0.085), (0.85, 0.085), (1, 0.03)), BRASS, "metal", 16)
    for r, thick, color, kind in ((0.385, 0.036, OAK, "plank"), (0.385, 0.012, BRASS, "metal"), (0.135, 0.026, DARK, "plank")):
        m.ring((0, 0.035 if kind == "metal" else 0, 0), r, thick, color, kind, "Y", 32, 8)
    for i in range(8):
        t = 2 * math.pi * i / 8
        out = V((math.sin(t), 0, math.cos(t)))
        m.turned(out * 0.07, out * 0.56, ((0, 0.020), (0.15, 0.024), (0.35, 0.016), (0.58, 0.024), (0.70, 0.016), (0.80, 0.025), (0.93, 0.024), (1, 0.010)), OAK, "plank", 8)


def sail(m):
    """Rolled up around its yard, and tied."""
    m.turned((-0.6, 0, 0), (0.6, 0, 0), ((0, 0.040), (1, 0.040)), OAK, "plank", 10)
    steps, turns = 26, 26
    part = bmesh.new()
    rows = []
    for i in range(steps + 1):
        x = -0.53 + 1.06 * i / steps
        tied = min(abs(x - b) for b in (-0.36, 0.0, 0.36))
        size = 0.118 + 0.050 * smooth(0.0, 0.11, tied) - 0.035 * smooth(0.44, 0.53, abs(x))
        row = []
        for k in range(turns):
            t = 2 * math.pi * k / turns
            fold = 0.011 * math.sin(7 * t + 2.2 * math.sin(x * 5)) + 0.007 * math.sin(13 * t + x * 9)
            row.append(V((x + 0.02 * math.sin(3 * t) * (abs(x) > 0.5), math.cos(t) * (size + fold), math.sin(t) * (size * 0.96 + fold))))
        rows.append(row)
    part.free()
    m.strip(rows, SAIL, "cloth", 0.6)
    for b in (-0.36, 0.0, 0.36):
        for d in (-0.018, 0.018):
            m.ring((b + d, 0, 0), 0.126, 0.018, ROPE, "rope", "X", 22, 6, 0.3)
        m.tube([(b, 0.10, 0.10), (b + 0.03, 0.155, 0.06), (b + 0.05, 0.17, -0.03)], 0.012, ROPE)


def engine(m):
    """One of the old ones: three cylinders on a crankcase, a flywheel, and a pipe."""
    m.box((0, 0.0, -0.12), (0.40, 0.66, 0.24), GREEN, WORN, bevel=0.03)
    for s in (-1, 1):
        m.box((s * 0.215, 0, -0.215), (0.11, 0.74, 0.05), IRON, WORN, bevel=0.01)
        for y in (-0.3, 0, 0.3):
            m.turned((s * 0.235, y, -0.19), (s * 0.235, y, -0.155), ((0, 0.022), (1, 0.022)), IRON, "metal", 6)
    for y in (-0.21, 0.0, 0.21):
        m.box((0, y, 0.10), (0.26, 0.19, 0.24), GREEN, WORN, bevel=0.035)
        for z in (0.05, 0.10, 0.15):
            m.box((0, y, z), (0.30, 0.198, 0.016), GREEN, WORN, bevel=0.004)
        m.turned((0, y, 0.21), (0, y, 0.33), ((0, 0.105), (0.25, 0.105), (0.3, 0.085), (0.8, 0.085), (1, 0.05)), IRON, WORN, 18)
        m.turned((0, y, 0.33), (0, y, 0.40), ((0, 0.022), (0.5, 0.022), (0.55, 0.030), (1, 0.030)), BRASS, "metal", 8)
        for k in range(4):
            t = math.pi / 4 + k * math.pi / 2
            p = V((0.09 * math.cos(t), y + 0.09 * math.sin(t), 0.23))
            m.turned(p, p + V((0, 0, 0.03)), ((0, 0.014), (1, 0.014)), IRON, "metal", 6)
        # Into the pipe on the right, and fuel from the left.
        m.tube([(0.11, y, 0.16), (0.19, y, 0.17), (0.23, y, 0.19)], 0.032, RUST, "metal_worn_0.8", 10)
        m.tube([(-0.17, y, 0.02), (-0.20, y, 0.16), (-0.13, y, 0.34), (0, y, 0.375)], 0.008, BRASS, "metal", 6)
    m.turned((0.25, -0.33, 0.19), (0.25, 0.33, 0.19), ((0, 0.03), (0.03, 0.048), (0.97, 0.048), (1, 0.03)), RUST, "metal_worn_0.8", 12)
    m.tube([(0.25, -0.24, 0.20), (0.27, -0.27, 0.32), (0.30, -0.29, 0.45), (0.30, -0.29, 0.78), (0.32, -0.29, 0.83), (0.37, -0.29, 0.85)], 0.036, RUST, "metal_worn_0.9", 12)
    m.box((-0.215, 0, -0.02), (0.06, 0.46, 0.10), IRON, WORN, bevel=0.012)
    # The flywheel in front, with spokes and a handle.
    m.ring((0, 0.43, -0.02), 0.205, 0.040, IRON, WORN, "Y", 32, 8)
    m.turned((0, 0.32, -0.02), (0, 0.50, -0.02), ((0, 0.05), (0.8, 0.05), (0.85, 0.035), (1, 0.035)), IRON, "metal", 14)
    for k in range(5):
        t = 2 * math.pi * k / 5
        m.tube([(0.03 * math.cos(t), 0.43, -0.02 + 0.03 * math.sin(t)), (0.19 * math.cos(t), 0.43, -0.02 + 0.19 * math.sin(t))], 0.020, IRON, WORN, 8)
    m.tube([(0.15, 0.45, 0.06), (0.15, 0.55, 0.06)], 0.014, OAK, "plank", 8)
    # Shaft to the propeller, and a plate with the name of its maker.
    m.turned((0, -0.43, -0.10), (0, -0.30, -0.10), ((0, 0.035), (0.3, 0.035), (0.35, 0.075), (0.7, 0.075), (0.75, 0.045), (1, 0.045)), IRON, "metal", 14)
    m.box((-0.203, 0.0, -0.125), (0.008, 0.20, 0.07), BRASS, "metal", bevel=0.002)


ALL = {"whole_ship": whole_ship, "rudder": rudder, "sail": sail, "engine": engine}

if __name__ == "__main__":
    named = "--" in sys.argv
    for seed, name in enumerate(ALL):
        if name not in art.wanted(ALL):
            continue
        if named or not os.path.exists(os.path.join(art.MODELS, "ship_parts", name + ".fbx")):
            kit.reset()
            model = Model(seed + 31)
            ALL[name](model)
            model.save(name)

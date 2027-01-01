"""The pieces of houses as FBX files in art/models/buildings:
`blender --background --python tools/blender/structures.py -- [name ...]`.

Only makes files that are missing, unless they are named. Afterwards `cook.py -- props` brings
them into the game. Sizes follow MODULE, STOREY, SLAB, FOUNDATION and ROOF_RISE in
crates/sim/src/config.rs. x is right, +y the front, and z up from the underside.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Vector

import art
import blocks
import kit

V = Vector
HALF, STOREY, SLAB, FOUNDATION, DEPTH, RISE = 1.5, 2.6, 0.15, 0.3, 1.6, 1.8
PEELED, BOARD, DARK = (0.250, 0.155, 0.085), (0.300, 0.190, 0.105), (0.120, 0.075, 0.042)
BARK, STRAW, STONE = (0.175, 0.120, 0.080), (0.400, 0.300, 0.130), (0.250, 0.245, 0.235)
ROPE, IRON, HIDE, CLOTH = (0.42, 0.29, 0.14), (0.20, 0.21, 0.23), (0.210, 0.115, 0.055), (0.60, 0.53, 0.40)


class Model:
    """Collects pieces; each is a closed solid with one color and one surface."""

    def __init__(self, seed):
        self.mesh, self.rng, self.kinds, self.pieces = bmesh.new(), np.random.default_rng(seed), [], 0
        self.uv = self.mesh.loops.layers.uv.new("uv")
        self.tint = self.mesh.loops.layers.float_color.new("tint")

    def add(self, part, place, color, kind, smooth=False, metres=0.9):
        """Lays the surface along the longest side of `part`, which is then put in its place."""
        self.pieces += 1
        shade = 1 + self.rng.uniform(-0.13, 0.13)
        co = np.array([v.co for v in part.verts])
        grain = int(np.ptp(co, axis=0).argmax())
        order = [grain] + [a for a in range(3) if a != grain]
        if kind not in self.kinds:
            self.kinds.append(kind)
        shift = self.rng.uniform(0, 1, 2)
        made = {v: self.mesh.verts.new(place @ v.co) for v in part.verts}
        part.normal_update()
        for face in part.faces:
            across = max((abs(face.normal[a]), i) for i, a in enumerate(order))[1]
            sides = [a for i, a in enumerate(order) if i != across]
            new = self.mesh.faces.new([made[v] for v in face.verts])
            new.smooth, new.material_index = smooth, self.kinds.index(kind)
            for loop, old in zip(new.loops, face.verts):
                loop[self.uv].uv = (old.co[sides[0]] / metres + shift[0], old.co[sides[1]] / metres + shift[1])
                loop[self.tint] = (*[c * shade for c in color], 1)
        part.free()

    def box(self, middle, size, color=BOARD, kind="plank", turn=None, bevel=0.012, rough=0.0, metres=0.9):
        part = bmesh.new()
        bmesh.ops.create_cube(part, size=1)
        for v in part.verts:
            v.co = V(a * b for a, b in zip(v.co, size))
        if bevel:
            bmesh.ops.bevel(part, geom=part.edges[:], offset=min(bevel, min(size) * 0.4), segments=1, affect="EDGES")
        if rough:
            for v in part.verts:
                v.co += V(self.rng.uniform(-rough, rough, 3))
        self.add(part, Matrix.Translation(V(middle)) @ (turn or Matrix()), color, kind, metres=metres)

    def beam(self, a, b, wide, thick, color=BOARD, kind="plank", up=(0, 0, 1), **how):
        """A board from `a` to `b`, `thick` along `up`."""
        a, b = V(a), V(b)
        along = (b - a).normalized()
        side = V(up).cross(along).normalized()
        turn = Matrix((along, side, along.cross(side))).transposed().to_4x4()
        self.box((a + b) / 2, ((b - a).length, wide, thick), color, kind, turn, **how)

    def log(self, a, b, r, color=PEELED, kind="plank", sides=8, taper=0.94, metres=0.9):
        a, b = V(a), V(b)
        part = bmesh.new()
        bmesh.ops.create_cone(part, cap_ends=True, segments=sides, radius1=r, radius2=r * taper, depth=(b - a).length)
        spin = Matrix.Rotation(self.rng.uniform(0, 6.28), 4, "Z")
        for v in part.verts:
            v.co = spin @ (v.co * (1 + self.rng.uniform(-0.03, 0.03)) if v.co.xy.length > 0 else v.co)
        turn = (b - a).to_track_quat("Z", "Y").to_matrix().to_4x4()
        self.add(part, Matrix.Translation((a + b) / 2) @ turn, color, kind, smooth=False, metres=metres)

    def stone(self, middle, size, turn=None):
        """A hewn block with worn edges."""
        shade = self.rng.uniform(0.82, 1.18)
        self.box(middle, size, tuple(c * shade for c in STONE), "rock", turn, bevel=min(size) * 0.16, rough=min(size) * 0.05, metres=0.8)

    def save(self, name):
        self.mesh.normal_update()
        data = bpy.data.meshes.new(name)
        self.mesh.to_mesh(data)
        ob = bpy.data.objects.new(name, data)
        bpy.context.scene.collection.objects.link(ob)
        cache, number = {}, {v: k for k, v in blocks.SURFACE.items()}
        for kind in self.kinds:
            data.materials.append(blocks.material(number.get(kind, blocks.PLAIN), 0, cache))
        blocks.plain_links(ob)
        art.save_fbx(os.path.join(art.MODELS, "buildings", name + ".fbx"), [ob])
        data.calc_loop_triangles()
        co = np.array([v.co for v in data.vertices])
        print(f"  {name}: {len(data.loop_triangles)} triangles, {co.min(0).round(2)} to {co.max(0).round(2)}", flush=True)


# ---------------------------------------------------------------- walls

ROW = 0.2


def logs(m, low, high, left, right):
    """Logs on top of each other between two heights."""
    rows = max(1, round((high - low) / ROW))
    step = (high - low) / rows
    for i in range(rows):
        z, r = low + step * (i + 0.5), step * 0.56
        a, b = (left, 0, z), (right, 0, z)
        m.log(*((a, b) if i % 2 else (b, a)), r)


def posts(m, *xs, high=STOREY):
    for x in xs:
        m.box((x, 0, high / 2), (0.15, 0.25, high), DARK, bevel=0.02, rough=0.004)


def wall(m):
    logs(m, 0, STOREY, -1.45, 1.45)
    posts(m, -1.425, 1.425)


def window_wall(m):
    logs(m, 0, 1.0, -1.45, 1.45)
    logs(m, 1.95, STOREY, -1.45, 1.45)
    logs(m, 1.0, 1.95, -1.45, -0.62)
    logs(m, 1.0, 1.95, 0.62, 1.45)
    posts(m, -1.425, 1.425)
    for x in (-0.62, 0.62):
        m.box((x, 0, 1.475), (0.10, 0.28, 1.05), DARK)
    for z, wide in ((0.98, 0.36), (1.97, 0.28)):
        m.box((0, 0, z), (1.42, wide, 0.08), DARK)
    # Bars, and shutters that stand open on the outside.
    m.box((0, 0, 1.475), (0.05, 0.05, 0.94), BOARD)
    m.box((0, 0, 1.475), (1.16, 0.045, 0.05), BOARD)
    for side in (-1, 1):
        for i in range(3):
            m.box((side * (0.79 + 0.185 * i), 0.165, 1.475), (0.175, 0.035, 0.98 + 0.02 * (i % 2)), BOARD)
        for z in (1.14, 1.81):
            m.box((side * 0.975, 0.195, z), (0.56, 0.03, 0.08), DARK)


def stone_wall(m):
    m.box((0, 0, 1.24), (2.92, 0.14, 2.46), (0.10, 0.095, 0.085), "soil", bevel=0)
    rows = 9
    for row in range(rows):
        high, x = 2.44 / rows, -HALF
        wide = m.rng.uniform(0.3, 0.6)
        while x < HALF - 0.01:
            wide = min(wide, HALF - x)
            if HALF - x - wide < 0.2:
                wide = HALF - x
            m.stone((x + wide / 2, m.rng.uniform(-0.01, 0.01), high * (row + 0.5)), (wide - 0.015, m.rng.uniform(0.25, 0.30), high - 0.012))
            x += wide
            wide = m.rng.uniform(0.3, 0.62)
    m.box((0, 0, 2.52), (3.0, 0.26, 0.16), DARK, bevel=0.02, rough=0.004)


def half_wall(m):
    logs(m, 0, 0.92, -1.45, 1.45)
    posts(m, -1.425, 1.425, high=0.94)
    m.box((0, 0, 0.965), (3.0, 0.30, 0.07), BOARD)


def frame(m):
    logs(m, 0, 2.15, -1.45, -0.68)
    logs(m, 0, 2.15, 0.68, 1.45)
    logs(m, 2.2, STOREY, -1.45, 1.45)
    posts(m, -1.425, 1.425)
    for x in (-0.66, 0.66):
        m.box((x, 0, 1.08), (0.13, 0.29, 2.16), DARK, bevel=0.02)
    m.box((0, 0, 2.17), (1.62, 0.29, 0.13), DARK, bevel=0.02)


def leaf(m, open_):
    """The door itself. Its hinges are on the left."""
    hinge = Matrix.Translation(V((-0.585, 0.03, 0))) @ Matrix.Rotation(math.radians(100 if open_ else 0), 4, "Z")

    def board(x, y, z, size, color, kind="plank"):
        m.box(hinge @ V((x + 0.585, y, z)), size, color, kind, hinge.to_3x3().to_4x4(), bevel=0.008)

    for i in range(5):
        board(-0.468 + 0.234 * i, 0, 1.06, (0.228, 0.055, 2.06), BOARD)
    for z in (0.38, 1.72):
        for y in (0.045, -0.045):
            board(0, y, z, (1.10, 0.035, 0.15), DARK)
        board(-0.32, 0.068, z, (0.52, 0.012, 0.05), IRON, "metal")
    for y in (0.08, -0.08):
        board(0.47, y, 1.05, (0.03, 0.05, 0.20), IRON, "metal")


def door(m):
    frame(m)
    leaf(m, False)


def door_open(m):
    frame(m)
    leaf(m, True)


def gable(m):
    # The low corner is on the left.
    count = 12
    for i in range(count):
        wide = 2 * HALF / count
        x = -HALF + wide * (i + 0.5)
        high = RISE * (x + HALF) / (2 * HALF)
        part = bmesh.new()
        bmesh.ops.create_cube(part, size=1)
        for v in part.verts:
            slope = RISE / (2 * HALF) * v.co.x * wide
            v.co = V((v.co.x * (wide - 0.012), v.co.y * 0.06, high + slope if v.co.z > 0 else 0))
        m.add(part, Matrix.Translation(V((x, 0.02 * (i % 2) - 0.01, 0))), BOARD, "plank")
    m.beam((-HALF, 0, 0.0), (HALF, 0, RISE - 0.06), 0.18, 0.10, DARK)
    m.box((0, 0, 0.05), (3.0, 0.2, 0.1), DARK)
    m.box((HALF - 0.06, 0, RISE / 2 - 0.03), (0.12, 0.18, RISE - 0.08), DARK)
    m.beam((0.1, 0.07, 0.08), (HALF - 0.1, 0.07, 1.25), 0.05, 0.10, DARK)


# ---------------------------------------------------------------- what is walked on


def foundation(m):
    m.box((0, 0, (0.18 - DEPTH) / 2), (2.7, 2.7, DEPTH + 0.18), (0.09, 0.085, 0.075), "soil", bevel=0)
    heights = [0.40, 0.40, 0.36, 0.33, 0.29]
    for side in range(4):
        turn = Matrix.Rotation(side * math.pi / 2, 4, "Z")
        z = -DEPTH
        for row, high in enumerate(heights):
            # Corner stones alternate between the two sides.
            x = -HALF if (row + side) % 2 else -HALF + 0.26
            end = HALF if (row + side) % 2 == 0 else HALF - 0.26
            while x < end - 0.01:
                wide = min(m.rng.uniform(0.42, 0.82), end - x)
                if end - x - wide < 0.28:
                    wide = end - x
                deep = m.rng.uniform(0.25, 0.28)
                m.stone(turn @ V((x + wide / 2, HALF - deep / 2, z + high / 2)), (wide - 0.015, deep, high - 0.012), turn)
                x += wide
            z += high
    deck(m, 0.18, 0.12)


def deck(m, low, thick):
    count = 11
    for i in range(count):
        wide = 3.0 / count
        y = -HALF + wide * (i + 0.5)
        cut = m.rng.uniform(-0.9, 0.9)
        for a, b in ((-HALF, cut), (cut, HALF)):
            m.box(((a + b) / 2, y, low + thick / 2 + m.rng.uniform(-0.004, 0.0)), (b - a - 0.008, wide - 0.010, thick), BOARD, bevel=0.008)


def floor(m):
    deck(m, 0.09, 0.06)
    for x in (-1.42, -0.5, 0.5, 1.42):
        m.box((x, 0, 0.045), (0.14, 2.98, 0.09), DARK)


def stairs(m):
    steps, high = 11, STOREY + SLAB
    run, rise = 2 * HALF / steps, high / steps
    for i in range(steps):
        y, z = -HALF + run * (i + 0.5), rise * (i + 1)
        m.box((0, y + 0.01, z - 0.035), (2.86, run + 0.04, 0.07), BOARD, rough=0.003)
    for x in (-1.40, 0.0, 1.40):
        m.beam((x, -HALF + 0.02, 0.02), (x, HALF - 0.04, high - 0.27), 0.12, 0.30, DARK)
    for x in (-1.40, 1.40):
        m.box((x, HALF - 0.10, (high - 0.2) / 2), (0.14, 0.14, high - 0.2), DARK)


def pillar(m):
    m.log((0, 0, 0), (0, 0, STOREY), 0.145, PEELED, sides=10)
    for z in (0.06, STOREY - 0.06):
        m.box((0, 0, z), (0.36, 0.36, 0.12), DARK, bevel=0.02)


# ---------------------------------------------------------------- above


def roof(m):
    """Rises towards the front. Thatch in rows, each over the one below."""
    way = V((0, 2 * HALF, RISE)).normalized()
    out = V((0, -RISE, 2 * HALF)).normalized()
    turn = Matrix((V((1, 0, 0)), way, out)).transposed().to_4x4()
    foot = V((0, -HALF, 0.0))
    long = math.hypot(2 * HALF, RISE)
    for x in (-1.38, -0.46, 0.46, 1.38):
        a = foot - way * 0.22 + V((x, 0, 0))
        m.log(a + out * 0.015, a + way * (long + 0.20) + out * 0.015, 0.05, PEELED, sides=6)
    for t in (0.02, 0.35, 0.68, 0.98):
        at = foot + way * (long * t) + out * 0.05
        m.log(at + V((-HALF, 0, 0)), at + V((HALF, 0, 0)), 0.028, BARK, "bark", sides=5)
    rows, count = 8, 13
    for row in range(rows):
        start = -0.34 + (long + 0.06) * row / rows
        for i in range(count):
            wide = 2 * HALF / count
            x = -HALF + wide * (i + 0.5)
            length = min(0.74 + m.rng.uniform(-0.05, 0.05), long + 0.05 - start)
            low = start + m.rng.uniform(-0.07, 0.04)
            shade = m.rng.uniform(0.72, 1.12)
            part = bmesh.new()
            bmesh.ops.create_cube(part, size=1)
            for v in part.verts:
                up = v.co.y > 0
                # Thick and splayed at the lower end, thin where the next row covers it.
                thick = 0.045 if up else 0.105
                spread = 1.02 if up else 1.10
                x_ = max(-HALF, min(HALF, x + v.co.x * wide * spread)) - x
                v.co = V((x_, v.co.y * length, (0.055 + (thick if v.co.z > 0 else 0))))
            bmesh.ops.subdivide_edges(part, edges=[e for e in part.edges if abs(e.verts[0].co.x - e.verts[1].co.x) > wide * 0.5 and e.verts[0].co.y < 0], cuts=2)
            for v in part.verts:
                if v.co.y < 0:
                    v.co.y += m.rng.uniform(-0.05, 0.05)
                    v.co.z += m.rng.uniform(-0.012, 0.012)
            place = Matrix.Translation(foot + way * (low + length / 2) + V((x, 0, 0))) @ turn
            m.add(part, place, tuple(c * shade for c in STRAW), "thatch", metres=0.9)
    for t in (0.18, 0.50, 0.82):
        at = foot + way * (long * t) + out * 0.185
        m.log(at + V((-HALF, 0, 0)), at + V((HALF, 0, 0)), 0.020, BARK, "bark", sides=5)


# ---------------------------------------------------------------- inside


def bed(m):
    for x in (-0.54, 0.54):
        m.log((x, -1.02, 0.24), (x, 1.02, 0.24), 0.055)
        for y, high in ((-0.98, 0.42), (0.98, 0.70)):
            m.log((x, y, 0), (x, y, high), 0.055, DARK)
    for y, zs in ((0.98, (0.24, 0.42, 0.60)), (-0.98, (0.24, 0.36))):
        for z in zs:
            m.log((-0.54, y, z), (0.54, y, z), 0.045)
    for i in range(7):
        m.box((0, -0.84 + 0.28 * i, 0.27), (1.02, 0.16, 0.03), BOARD, bevel=0.006)
    soft(m, (0, 0.0, 0.35), (1.00, 1.86, 0.16), STRAW, "bark", 0.018)
    soft(m, (0, -0.26, 0.40), (1.12, 1.30, 0.13), HIDE, "hide", 0.022)
    soft(m, (0, 0.44, 0.445), (1.13, 0.20, 0.08), CLOTH, "cloth", 0.012)
    soft(m, (0, 0.74, 0.46), (0.72, 0.34, 0.14), CLOTH, "cloth", 0.016)


def soft(m, middle, size, color, kind, rough):
    part = bmesh.new()
    bmesh.ops.create_cube(part, size=1)
    bmesh.ops.subdivide_edges(part, edges=part.edges[:], cuts=5, use_grid_fill=True)
    for v in part.verts:
        x, y, z = (2 * a for a in v.co)
        # Rounds the edges off.
        r = max(abs(x), abs(y)) ** 6
        v.co = V((x * (1 - 0.05 * abs(z)) * size[0] / 2, y * (1 - 0.05 * abs(z)) * size[1] / 2, z * (1 - 0.55 * r) * size[2] / 2))
        v.co += V(m.rng.uniform(-rough, rough, 3))
    m.add(part, Matrix.Translation(V(middle)), color, kind, smooth=True, metres=0.7)


ALL = {
    "foundation": foundation, "floor": floor, "wall": wall, "window_wall": window_wall, "stone_wall": stone_wall,
    "half_wall": half_wall, "doorway": frame, "door": door, "door_open": door_open, "stairs": stairs, "roof": roof,
    "gable": gable, "pillar": pillar, "bed": bed,
}

if __name__ == "__main__":
    named = "--" in sys.argv
    for seed, name in enumerate(ALL):
        if name not in art.wanted(ALL):
            continue
        if named or not os.path.exists(os.path.join(art.MODELS, "buildings", name + ".fbx")):
            kit.reset()
            model = Model(seed + 11)
            ALL[name](model)
            model.save(name)

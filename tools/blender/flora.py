"""Trees, stumps, rocks, ore and bushes: `blender --background --python tools/blender/flora.py`.

Trunks and rocks are sculpted like the creatures and then made lighter, with their colors on the
vertices. Leaves are bent cards with the pictures of foliage.py. Writes flora.mesh and foliage.tex
to crates/game/assets, and an editable flora.blend with everything in target/blender.
"""

import math
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bmesh
import bpy
import numpy as np
from mathutils import Vector
from mathutils.kdtree import KDTree

import foliage
import kit
from kit import Cone, F, Stone, fbm, mix, noise, sphere_way, step, unit

ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
OUT = os.path.join(ROOT, "crates", "game", "assets")
WORK = os.path.join(ROOT, "target", "blender")

# Surfaces that are not pictures of leaves. Must match shaders/plant.wgsl.
PLAIN, BARK, ROCK = -1, -2, -3
BROAD, NARROW, PALM, FERN, BIG, RINGS, GRASS = range(7)
# Trees are cut at this height, in the units of their mesh. Must match shaders/plant.wgsl.
CUT = 0.8
UP = np.array([0, 0, 1], F)


class Out:
    """The vertices of one mesh."""

    def __init__(self):
        self.rows, self.faces, self.count = [], [], 0

    def add(self, at, normal, color, tris, *, uv=None, layer=PLAIN, sway=0.0, leaf=0.0, shine=0.0):
        n = len(at)
        wide = lambda x, k: np.broadcast_to(np.asarray(x, F).reshape(-1, k) if np.ndim(x) else np.full((1, k), x, F), (n, k))
        normal = np.asarray(normal, F)
        normal = normal / np.maximum(np.linalg.norm(normal, axis=-1, keepdims=True), 1e-9)
        self.rows.append(np.concatenate([np.asarray(at, F), wide(sway, 1), np.broadcast_to(normal, (n, 3)), wide(leaf, 1), wide(color, 3), wide(shine, 1), wide(0.0 if uv is None else uv, 2), wide(float(layer), 1)], 1))
        self.faces.append(np.asarray(tris, np.int64) + self.count)
        self.count += n

    def done(self):
        return np.concatenate(self.rows), np.concatenate(self.faces)


# ---------------------------------------------------------------- sculpting


def light_mesh(high, triangles):
    """Points and triangles of a copy with fewer of them."""
    low = high.copy()
    low.data = high.data.copy()
    bpy.context.scene.collection.objects.link(low)
    kit.activate(low)
    first = sum(len(p.vertices) - 2 for p in low.data.polygons)
    if triangles < first:
        change = low.modifiers.new("fewer", "DECIMATE")
        change.ratio = triangles / first
        change.use_collapse_triangulate = True
        bpy.ops.object.modifier_apply(modifier=change.name)
    bm = bmesh.new()
    bm.from_mesh(low.data)
    bpy.data.objects.remove(low)
    return bm


def arrays(bm):
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bm.verts.index_update()
    return np.array([v.co for v in bm.verts], F).reshape(-1, 3), np.array([[v.index for v in f.verts] for f in bm.faces], np.int64).reshape(-1, 3)


class Sculpture:
    """A detailed mesh that lighter ones take their colors and normals from."""

    def __init__(self, name, shapes, voxel, displace, color):
        points, quads = kit.surface(shapes, voxel)
        normals = kit.vertex_normals(points, quads)
        points = points + normals * displace(points, normals)[:, None].astype(F)
        self.normals = kit.vertex_normals(points, quads)
        deep = kit.hollows(points, quads, self.normals, 8)
        self.color, self.shine = color(points, self.normals, deep)
        self.points = points
        self.object = kit.make_object(name, points, quads)
        self.tree = KDTree(len(points))
        for i, p in enumerate(points):
            self.tree.insert(p, i)
        self.tree.balance()

    def look(self, at, wide):
        """Mean of what lies around some points."""
        normal, color, shine = [], [], []
        for p in at:
            near = [i for _, i, _ in self.tree.find_n(Vector(p), wide)]
            normal.append(self.normals[near].mean(0))
            color.append(self.color[near].mean(0))
            shine.append(self.shine[near].mean())
        return np.array(normal, F), np.array(color, F), np.array(shine, F)[:, None]

    def lighter(self, triangles):
        return light_mesh(self.object, triangles)


# ---------------------------------------------------------------- wood


def bend(points, n):
    """A smooth curve through some points."""
    p = np.array(points, F)
    t = np.linspace(0, len(p) - 1, n)
    i = np.clip(t.astype(int), 0, len(p) - 2)
    f = (t - i)[:, None]
    before, after = p[np.maximum(i - 1, 0)], p[np.minimum(i + 2, len(p) - 1)]
    a, b = p[i], p[i + 1]
    return 0.5 * (2 * a + (b - before) * f + (2 * before - 5 * a + 4 * b - after) * f**2 + (3 * a - before - 3 * b + after) * f**3)


def rod(path, radii, k=0.05):
    radii = np.interp(np.linspace(0, 1, len(path)), np.linspace(0, 1, len(radii)), radii)
    return [Cone("", path[i], path[i + 1], radii[i], radii[i + 1], k=k) for i in range(len(path) - 1)]


def add_trunk(out, sculpture, triangles, near, radius, sway, reach=14):
    """The trunk with a cap inside it, where it breaks when it falls."""
    bm = sculpture.lighter(triangles)
    if near:
        # Enough points for the notch that an axe leaves.
        cut = lambda at, way, low, high: bmesh.ops.bisect_plane(bm, geom=[x for x in bm.verts[:] + bm.edges[:] + bm.faces[:] if in_band(x, low, high)], plane_co=at, plane_no=way, dist=0.0005)
        for z in np.linspace(CUT - 0.36, CUT + 0.36, 11):
            cut((0, 0, z), (0, 0, 1), CUT - 0.9, CUT + 0.9)
        for a in np.linspace(0, math.pi, 7, endpoint=False):
            cut((0, 0, 0), (math.cos(a), math.sin(a), 0), CUT - 0.37, CUT + 0.37)
    at, tris = arrays(bm)
    normal, color, _ = sculpture.look(at, reach if near else reach * 3)
    out.add(at, normal, color, tris, uv=[radius, 0.0], layer=BARK, sway=sway(at))
    cap(out, bm, CUT, -1)
    bm.free()


def in_band(x, low, high):
    verts = [x] if isinstance(x, bmesh.types.BMVert) else x.verts
    return all(low <= v.co.z <= high and math.hypot(v.co.x, v.co.y) < 1.0 for v in verts)


def cap(out, bm, height, way, tilt=(0.0, 0.0)):
    """A slice through the trunk, seen from one side."""
    part = bm.copy()
    no = Vector((tilt[0], tilt[1], 1.0)).normalized()
    result = bmesh.ops.bisect_plane(part, geom=part.verts[:] + part.edges[:] + part.faces[:], plane_co=(0, 0, height), plane_no=no)
    ring = [v.co.copy() for v in result["geom_cut"] if isinstance(v, bmesh.types.BMVert) and math.hypot(v.co.x, v.co.y) < 1.2]
    part.free()
    middle = np.mean([list(p) for p in ring], 0)
    ring.sort(key=lambda p: math.atan2(p.y - middle[1], p.x - middle[0]))
    at = np.array([middle] + [list(p) for p in ring], F)
    r = np.linalg.norm(at[1:, :2] - middle[:2], axis=-1).max()
    uv = (at[:, :2] - middle[:2]) / (2.1 * r) + 0.5
    n = len(ring)
    fan = np.array([[0, 1 + i, 1 + (i + 1) % n] for i in range(n)])
    shade = np.full((n + 1, 3), 0.5, F)
    shade[1:] *= 0.8
    out.add(at, np.array(no) * way, shade, fan if way > 0 else fan[:, ::-1], uv=uv, layer=RINGS)
    return middle, r


def add_stump(sculpture, triangles, seed):
    out = Out()
    bm = sculpture.lighter(triangles)
    tilt = (0.05, -0.07)
    no = Vector((*tilt, 1.0)).normalized()
    middle, r = cap(out, bm, CUT, 1, tilt)
    bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=(0, 0, CUT), plane_no=no, clear_outer=True)
    at, tris = arrays(bm)
    bm.free()
    normal, color, _ = sculpture.look(at, 14)
    out.add(at, normal, color, tris, uv=[0.0, 0.0], layer=BARK)
    # Splinters stand where it tore instead of being cut.
    rng = np.random.default_rng(seed)
    for i in range(13):
        across = (i / 12 * 2 - 1) * 0.80
        root = middle + np.array([across * r, (0.30 + 0.12 * rng.uniform(-1, 1)) * r * math.sqrt(max(1 - across**2, 0)), -0.03])
        tall, thick = rng.uniform(0.05, 0.21), rng.uniform(0.018, 0.04)
        tip = root + np.array([rng.uniform(-0.02, 0.02), rng.uniform(-0.02, 0.02), tall])
        corners = [root + thick * np.array([math.cos(a) * 1.5, math.sin(a) * 0.7, 0]) for a in np.arange(4) * math.pi / 2 + rng.uniform(0, 1)]
        for k in range(4):
            a, b = corners[k], corners[(k + 1) % 4]
            tone = np.array([(0.33, 0.20, 0.09)] * 2 + [(0.60, 0.42, 0.22)]) * rng.uniform(0.75, 1.1)
            out.add([a, b, tip], np.cross(b - a, tip - a), tone, [[0, 1, 2]])
    return out


# ---------------------------------------------------------------- leaves


def strip(out, path, side, wide, layer, *, color, normal, sway, leaf=0.8, fold=0.0, u=(0.0, 1.0)):
    """A picture along a path. With a fold it hangs down on both sides of its middle."""
    path = np.asarray(path, F)
    n = len(path)
    side = np.broadcast_to(np.asarray(side, F), (n, 3))
    columns = [0.0, 0.5, 1.0] if fold else [0.0, 1.0]
    along = np.linspace(0, 1, n)
    at, uv, shade, lean, move = [], [], [], [], []
    for i in range(n):
        ahead = unit(path[min(i + 1, n - 1)] - path[max(i - 1, 0)])
        up = np.cross(side[i], ahead)
        for v in columns:
            out_ = v * 2 - 1
            at.append(path[i] + side[i] * out_ * wide / 2 - up * abs(out_) * wide / 2 * fold * np.sign(up[2] or 1))
            uv.append((u[0] + (u[1] - u[0]) * along[i], v))
            shade.append(color(along[i]))
            lean.append(normal(path[i], up * np.sign(up[2] or 1), side[i] * out_))
            move.append(sway(along[i]))
    m = len(columns)
    tris = []
    for i in range(n - 1):
        for j in range(m - 1):
            a, b, c, d = i * m + j, i * m + j + 1, (i + 1) * m + j + 1, (i + 1) * m + j
            tris += [[a, b, c], [a, c, d]]
    out.add(at, np.array(lean), np.array(shade), tris, uv=np.array(uv), layer=layer, sway=np.array(move)[:, None], leaf=leaf)


def blob(out, rng, middle, size, cards, layer, detail, tint, crown, base_sway, long=1.05):
    """A round mass of twigs that all grow outwards."""
    turn = rng.uniform(0, 6)
    for i in range(cards):
        way = sphere_way(i, cards, turn)
        if way[2] < -0.75:
            continue
        way = unit(way + rng.uniform(-0.25, 0.25, 3))
        across = unit(np.cross(way, rng.uniform(-1, 1, 3) + UP * 0.6))
        reach = size * long * rng.uniform(0.85, 1.2)
        squash = np.array([1, 1, 0.78], F)
        root = middle + way * squash * size * (0.12 if detail < 2 else -0.25)
        drop = -UP * reach * rng.uniform(0.10, 0.30)
        steps = [3, 2, 2][detail]
        t = np.linspace(0, 1, steps)[:, None]
        path = root + way * squash * reach * t + drop * t * t
        # Little light gets into the middle and under the crown.
        low = 0.72 + 0.28 * way[2]
        tone = np.asarray(tint, F) * rng.uniform(0.82, 1.18)
        from_crown = lambda p: unit((p - crown[0]) / crown[1])
        strip(
            out, path, across, reach * 1.05, layer,
            color=lambda s: np.clip(tone * low * (0.42 + 0.66 * s), 0, 1),
            normal=lambda p, up, o: unit(from_crown(p) * 0.9 + way * 0.7 + up * np.sign(up @ way or 1) * 0.35 + UP * 0.25),
            sway=lambda s: base_sway + 0.055 * s, leaf=0.72,
        )


def tree(name, seed, height, spread, layer, tint, roots, thick):
    rng = np.random.default_rng(seed)
    path = bend([(0.0, 0.0, -0.45), (0.0, 0.0, 0.8), (0.16, 0.08, height * 0.45), (0.02, -0.08, height * 0.8), (-0.05, 0.0, height * 1.02)], 16)
    shapes = rod(path, [thick * 1.25, thick, thick * 0.86, thick * 0.62, thick * 0.30], 0.10)
    for i in range(roots):
        a = i * 2 * math.pi / roots + rng.uniform(-0.3, 0.3)
        way = np.array([math.cos(a), math.sin(a), 0])
        bow = np.array([-way[1], way[0], 0]) * rng.uniform(-0.18, 0.18)
        reach = rng.uniform(0.75, 1.15) * (0.55 + thick)
        root = bend([way * thick * 0.35 + UP * 0.62, way * (thick + 0.10) + UP * 0.22, way * reach * 0.75 + bow + UP * 0.02, way * reach * 1.25 + bow * 2 - UP * 0.25], 8)
        shapes += rod(root, [thick * 0.32, thick * 0.36, thick * 0.26, 0.05], 0.14)
    blobs = [(np.array([0.0, 0.0, height + spread * 0.42]), spread * 0.52)]
    limbs = 7
    for i in range(limbs):
        a = i * 2.39996 + rng.uniform(-0.25, 0.25)
        out_ = spread * rng.uniform(0.55, 0.78)
        end = np.array([math.cos(a) * out_, math.sin(a) * out_, height + spread * rng.uniform(-0.18, 0.30)])
        start = path[int(rng.uniform(0.62, 0.92) * (len(path) - 1))]
        elbow = start * 0.45 + end * 0.55 - UP * spread * 0.10 + rng.uniform(-0.12, 0.12, 3)
        shapes += rod(bend([start, elbow, end], 8), [thick * 0.36, thick * 0.22, 0.035], 0.07)
        for side in (-1, 1):
            b = a + side * rng.uniform(0.5, 0.8)
            shapes += rod(bend([elbow, elbow * 0.4 + end * 0.6 + np.array([math.cos(b), math.sin(b), 0.3]) * 0.35, end + np.array([math.cos(b), math.sin(b), 0.35]) * 0.55 * spread / 2.5], 5), [thick * 0.17, 0.05, 0.02], 0.04)
        blobs.append((end, spread * rng.uniform(0.36, 0.48)))

    def displace(p, n):
        # Ridges that run along the trunk and part and join again.
        a = np.arctan2(p[:, 1], p[:, 0])
        q = np.stack([np.cos(a) * 1.3, np.sin(a) * 1.3, p[:, 2] * 0.22], -1).astype(F)
        ridge = 1 - np.abs(noise(q + 0.12 * fbm(p, 2.0, 2, seed)[:, None], 4.2, seed))
        fine = fbm(p * np.array([1, 1, 0.3], F), 16, 3, seed + 1)
        knots = step(0.52, 0.75, noise(p, 2.3, seed + 2))
        trunk = step(0.0, thick * 0.6, thick * 1.6 - np.abs(np.hypot(p[:, 0], p[:, 1]) - thick * 0.6)) * step(height, height * 0.6, p[:, 2])
        return (0.045 * (ridge - 0.7) + 0.030 * knots) * trunk + 0.008 * fine

    def color(p, n, deep):
        tone = fbm(p, 3.0, 3, seed + 4)
        c = mix((0.125, 0.092, 0.062), (0.235, 0.185, 0.135), step(-0.5, 0.6, tone))
        c = mix(c, (0.30, 0.29, 0.245), step(0.25, 0.6, noise(p, 5.0, seed + 5)) * 0.65)
        c = mix(c, (0.030, 0.021, 0.014), step(0.05, 0.9, deep) * 0.85)
        c = mix(c, c * 1.45, step(0.05, 0.8, -deep))
        c = mix(c, (0.065, 0.105, 0.028), step(1.7, 0.0, p[:, 2] + 0.5 * tone) * step(-0.25, 0.7, n[:, 1] + tone) * 0.75)
        return c * (0.55 + 0.45 * step(-0.1, 0.5, p[:, 2]))[:, None], np.zeros(len(p), F)

    wood = Sculpture(name + ".wood", shapes, 0.030, displace, color)
    middle = np.array([0, 0, height + spread * 0.02], F)
    crown = (middle, np.array([spread, spread, spread * 0.8], F))
    sway = lambda at: 0.03 * np.clip(at[:, 2:] / height, 0, 1) ** 2
    meshes = []
    for detail in range(3):
        out = Out()
        add_trunk(out, wood, [1500, 330, 60][detail], detail == 0, thick, sway)
        for i, (at, size) in enumerate(blobs):
            blob(out, np.random.default_rng(seed * 50 + i), at, size, [34, 14, 5][detail], layer, detail, np.asarray(tint) * (0.86 + 0.08 * (i % 4)), crown, 0.03, [1.0, 1.25, 1.7][detail])
        meshes.append(out)
    stumps = [add_stump(wood, n, seed) for n in (1500, 420, 130)]
    return meshes, stumps


def palm(name, seed, height, lean, thick=0.165):
    rng = np.random.default_rng(seed)
    trunk = lambda t: np.array([lean * max(t - 0.12, 0) ** 1.8, 0.22 * math.sin(max(t - 0.12, 0) * 3.0), height * t - 0.4 * (1 - t)], F)
    path = np.array([trunk(t) for t in np.linspace(0, 1, 26)])
    shapes = rod(path, [thick * 1.75, thick * 1.15, thick * 0.92, thick * 0.80, thick * 0.74, thick * 0.80], 0.06)
    for i in range(16):
        a = i * 2.39996
        reach = rng.uniform(0.32, 0.5)
        shapes.append(Cone("", np.array([math.cos(a) * 0.12, math.sin(a) * 0.12, 0.05]), np.array([math.cos(a) * reach, math.sin(a) * reach, -0.28]), 0.045, 0.02, k=0.05))
    top = path[-1]
    # The husks of the leaves that fell last.
    for i in range(9):
        a = i * 2.39996
        way = np.array([math.cos(a), math.sin(a), 0])
        shapes.append(Cone("", top + way * 0.05 - UP * (0.42 - 0.03 * i), top + way * rng.uniform(0.17, 0.24) - UP * (0.10 - 0.03 * i), 0.055, 0.022, k=0.03))

    def displace(p, n):
        tall = p[:, 2] + 0.05 * noise(p, 2.0, seed) + 0.03 * np.sin(np.arctan2(p[:, 1], p[:, 0]) * 2)
        ring = (tall * 7.5) % 1.0
        # Every old leaf has left a ring with a sharp upper edge.
        body = step(0.15, 0.5, p[:, 2]) * step(top[2] - 0.3, top[2] - 0.9, p[:, 2])
        return body * (0.024 * ring**2.2 - 0.010) + 0.006 * fbm(p * np.array([1, 1, 0.35], F), 20, 3, seed + 1)

    def color(p, n, deep):
        tone = fbm(p, 3.5, 3, seed + 4)
        c = mix((0.20, 0.155, 0.110), (0.36, 0.30, 0.225), step(-0.5, 0.6, tone))
        ring = ((p[:, 2] + 0.05 * noise(p, 2.0, seed) + 0.03 * np.sin(np.arctan2(p[:, 1], p[:, 0]) * 2)) * 7.5) % 1.0
        c = c * (0.62 + 0.55 * ring)[:, None]
        c = mix(c, (0.045, 0.032, 0.022), step(0.05, 0.9, deep) * 0.7)
        c = mix(c, (0.17, 0.11, 0.045), step(top[2] - 0.55, top[2] - 0.3, p[:, 2]))
        return c * (0.6 + 0.4 * step(-0.1, 0.4, p[:, 2]))[:, None], np.zeros(len(p), F)

    wood = Sculpture(name + ".wood", shapes, 0.018, displace, color)
    sway = lambda at: 0.12 * np.clip(at[:, 2:] / height, 0, 1) ** 2
    meshes = []
    for detail in range(3):
        out = Out()
        add_trunk(out, wood, [1700, 330, 50][detail], detail == 0, thick, sway, 8)
        fronds = [21, 15, 9][detail]
        r2 = np.random.default_rng(seed + 5)
        for i in range(fronds):
            a = i * 2.39996 + r2.uniform(-0.15, 0.15)
            age = i / fronds
            way, side = np.array([math.cos(a), math.sin(a), 0], F), np.array([-math.sin(a), math.cos(a), 0], F)
            rise = 1.35 - 1.75 * age
            reach = r2.uniform(2.6, 3.3)
            t = np.linspace(0, 1, [9, 5, 4][detail])[:, None]
            # Goes up first and then hangs down under its own weight.
            path_ = top - UP * 0.05 + (way * (t - 0.16 * t * t) + UP * (rise * t - t * t * (0.62 + 0.62 * max(rise, 0.0)))) * reach
            twist = unit(side + UP * r2.uniform(-0.35, 0.35))
            green = mix((0.47, 0.50, 0.46), (0.74, 0.56, 0.36), age**2.2)
            strip(
                out, path_, twist, reach * [0.40, 0.42, 0.50][detail], PALM,
                color=lambda s: np.clip(green * (0.55 + 0.5 * s), 0, 1),
                normal=lambda p, up, o: unit(up + o * 0.45 + UP * 0.2),
                sway=lambda s: 0.12 + 0.20 * s * s, fold=0.42 if detail < 2 else 0.25,
            )
        if detail < 2:
            for i in range(6 if detail == 0 else 4):
                a = i * 2.2
                at = top + np.array([math.cos(a) * 0.20, math.sin(a) * 0.20, -0.22 - 0.07 * (i % 3)])
                ball = bmesh.new()
                bmesh.ops.create_icosphere(ball, subdivisions=2 if detail == 0 else 1, radius=1.0)
                p, tris = arrays(ball)
                ball.free()
                q = p * np.array([0.115, 0.115, 0.14], F)
                shade = mix((0.10, 0.125, 0.030), (0.18, 0.115, 0.045), np.full(len(p), (i % 3) / 2)) * (0.65 + 0.35 * p[:, 2:])
                out.add(at + q, p, shade, tris, sway=0.12)
        meshes.append(out)
    stumps = [add_stump(wood, n, seed) for n in (2600, 800, 220)]
    return meshes, stumps


# ---------------------------------------------------------------- stone


def stone_look(seed, deep, p, n, low=(0.150, 0.140, 0.122), high=(0.36, 0.335, 0.29)):
    tone = fbm(p, 2.6, 4, seed)
    c = mix(low, high, step(-0.55, 0.6, tone))
    layers = np.sin((p[:, 2] + 0.25 * p[:, 0] + 0.14 * noise(p, 2.0, seed)) * 17)
    c = c * (1 + 0.12 * layers)[:, None]
    c = mix(c, (0.21, 0.135, 0.075), step(0.2, 0.7, noise(p, 1.9, seed + 3)) * 0.45)
    # Pale lichen in rings, on what sees the sky.
    spots = step(0.42, 0.55, noise(p, 7.5, seed + 9)) * step(0.0, 0.6, n[:, 2] + 0.4)
    c = mix(c, (0.44, 0.45, 0.33), spots * 0.6)
    c = mix(c, (0.045, 0.040, 0.034), step(0.05, 1.0, deep) * 0.85)
    c = mix(c, (0.56, 0.53, 0.47), step(0.10, 1.1, -deep) * 0.55)
    c = mix(c, (0.055, 0.080, 0.028), step(0.35, 0.85, n[:, 2] + 0.45 * noise(p, 3.0, seed + 6)) * step(0.0, 0.4, noise(p, 1.6, seed + 7) + 0.1) * 0.85)
    return c * (0.55 + 0.45 * step(-0.12, 0.35, p[:, 2]))[:, None]


def stone_bumps(seed):
    def displace(p, n):
        crack = np.abs(noise(p + 0.2 * fbm(p, 2.0, 2, seed)[:, None], 1.7, seed + 1))
        strata = np.sin((p[:, 2] + 0.25 * p[:, 0] + 0.14 * noise(p, 2.0, seed)) * 17)
        return 0.018 * fbm(p, 4.0, 4, seed) - 0.050 * step(0.045, 0.0, crack) + 0.008 * strata + 0.008 * fbm(p, 22, 2, seed + 2)

    return displace


def rock(name, seed, stones, triangles, ore=None):
    """`ore` is a list of spots with ore, with its color."""
    spots, look = ore or ([], None)
    centres = np.array([p for p, _, _ in spots], F).reshape(-1, 3)

    def color(p, n, deep):
        c = stone_look(seed, deep, p, n)
        if not spots:
            return c, np.zeros(len(p), F)
        # Rust or soot runs down from the lumps.
        near = np.full(len(p), 9.0, F)
        for at, _, size in spots:
            d = (p - at) * np.array([1, 1, 0.8], F)
            near = np.minimum(near, np.linalg.norm(d, axis=-1) / size)
        around = step(2.6, 0.7, near + 0.8 * fbm(p, 6, 3, seed + 12))
        return mix(c, look["stain"], around * 0.8), np.zeros(len(p), F)

    body = Sculpture(name, stones, 0.022, stone_bumps(seed), color)
    meshes = []
    for detail in range(3):
        out = Out()
        bm = body.lighter(triangles[detail])
        at, tris = arrays(bm)
        bm.free()
        # Nothing of what is under the ground is ever seen.
        keep = (at[tris][:, :, 2] > -0.22).any(-1)
        normal, c, _ = body.look(at, [3, 16, 60][detail])
        used, new = np.unique(tris[keep], return_inverse=True)
        out.add(at[used], normal[used], c[used], new.reshape(-1, 3), layer=ROCK)
        for i, (spot, way, size) in enumerate(spots):
            crystals(out, np.random.default_rng(seed * 100 + i), spot, way, size, look, [4, 2, 1][detail])
        meshes.append(out)
    return meshes


def crystals(out, rng, spot, way, size, look, count):
    """A cluster of broken lumps with flat faces that stick out of the rock."""
    across = unit(np.cross(way, UP + 0.01))
    other = np.cross(way, across)
    for i in range(count):
        r = size * (1.0 if i == 0 else rng.uniform(0.35, 0.75))
        a, off = i * 2.39996, 0.0 if i == 0 else size * rng.uniform(0.7, 1.25)
        middle = spot + (across * math.cos(a) + other * math.sin(a)) * off - way * r * 0.25
        points = np.stack([sphere_way(k, 11, a * 3) * rng.uniform(0.72, 1.12) for k in range(11)])
        axes = np.stack([across * rng.uniform(0.75, 1.1), other * rng.uniform(0.75, 1.1), way * rng.uniform(0.8, 1.25)])
        bm = bmesh.new()
        for p in points @ axes * r + middle:
            bm.verts.new(p)
        bmesh.ops.convex_hull(bm, input=bm.verts)
        at, tris = arrays(bm)
        bm.free()
        base = np.asarray(look["low"]) + (np.asarray(look["high"]) - np.asarray(look["low"])) * rng.uniform(0, 1)
        bright = rng.uniform() < look["metal"]
        for t in tris:
            corners = at[t]
            n = np.cross(corners[1] - corners[0], corners[2] - corners[0])
            if n @ (corners.mean(0) - middle) < 0:
                corners, n = corners[::-1], -n
            # Hidden in the rock.
            if unit(n) @ way < -0.55:
                continue
            tone = np.asarray(look["bright"] if bright else base) * rng.uniform(0.8, 1.2)
            out.add(corners, n, tone, [[0, 1, 2]], layer=ROCK, shine=look["shine"] * (1.0 if bright else 0.6))


def seams(seed, stones, count, size, bands, spread):
    """Spots on the surface of some stones, along a few lines: place, direction and size."""
    rng = np.random.default_rng(seed)
    spots = []
    for b in range(bands):
        a, tilt, height = rng.uniform(0, 6.28), rng.uniform(-0.5, 0.5), 0.22 + 0.78 * (b + 0.5) / bands
        for i in range(count):
            if rng.uniform() < 0.2:
                continue
            t = a + (i / count) * 2 * math.pi + rng.uniform(-0.12, 0.12)
            p = np.array([[math.cos(t) * 1.5, math.sin(t) * 1.5, height + tilt * math.cos(t) * 0.5 + rng.uniform(-spread, spread)]], F)
            # From outside to the surface.
            for _ in range(30):
                d = kit.union(stones, p, 3.0)
                if d[0] < 0.004:
                    break
                p[0, :2] *= 1 - 0.6 * min(d[0], 0.4) / max(np.linalg.norm(p[0, :2]), 0.05)
            if p[0, 2] < 0.05 or np.linalg.norm(p[0, :2]) < 0.08:
                continue
            e = 0.02
            way = unit([float(kit.union(stones, p + e * np.eye(3, dtype=F)[k], 3.0)[0] - kit.union(stones, p - e * np.eye(3, dtype=F)[k], 3.0)[0]) for k in range(3)])
            spots.append((p[0].copy(), way, size * rng.uniform(0.6, 1.3)))
    return spots


IRON = dict(low=(0.17, 0.055, 0.022), high=(0.42, 0.165, 0.055), bright=(0.52, 0.45, 0.40), stain=(0.20, 0.085, 0.036), metal=0.35, shine=0.8)
COAL = dict(low=(0.007, 0.007, 0.009), high=(0.022, 0.022, 0.027), bright=(0.060, 0.062, 0.072), stain=(0.045, 0.043, 0.041), metal=0.25, shine=1.0)


def rubble(name, seed):
    """What is left on the ground."""
    rng = np.random.default_rng(seed)
    stones = []
    for i in range(15):
        a, r = i * 2.39996, 0.85 * math.sqrt((i + 0.2) / 15)
        size = rng.uniform(0.09, 0.23) * (1.25 - 0.4 * r)
        stones.append(Stone((math.cos(a) * r, math.sin(a) * r, size * 0.35), np.array([1.2, 1.0, 0.75]) * size, seed * 40 + i, 11, 0.04, k=0.004))
    return rock(name, seed, stones, [900, 260, 60])


# ---------------------------------------------------------------- small plants


def fern():
    meshes = []
    for detail in range(3):
        out, rng = Out(), np.random.default_rng(31)
        for i in range([10, 7, 5][detail]):
            a = i * 2.39996
            way, side = np.array([math.cos(a), math.sin(a), 0], F), np.array([-math.sin(a), math.cos(a), 0], F)
            rise, reach = rng.uniform(0.85, 1.35), rng.uniform(0.85, 1.25)
            t = np.linspace(0, 1, [6, 4, 3][detail])[:, None]
            path = UP * 0.02 + (way * (t - 0.1 * t * t) + UP * (rise * t - t * t * (0.45 + 0.75 * rise))) * reach
            tone = np.array((0.50, 0.50, 0.50)) * rng.uniform(0.8, 1.2)
            strip(out, path, side, reach * 0.42, FERN, color=lambda s: tone * (0.35 + 0.75 * s), normal=lambda p, up, o: unit(up + o * 0.4 + UP * 0.4), sway=lambda s: 0.09 * s * s, fold=0.22 if detail == 0 else 0.0)
        meshes.append(out)
    return meshes


def broad_leaf():
    meshes = []
    for detail in range(3):
        out, rng = Out(), np.random.default_rng(41)
        for i in range([9, 7, 5][detail]):
            a = i * 2.39996
            way, side = np.array([math.cos(a), math.sin(a), 0], F), np.array([-math.sin(a), math.cos(a), 0], F)
            up_, reach = rng.uniform(0.55, 1.15), rng.uniform(0.75, 1.2)
            t = np.linspace(0, 1, [6, 4, 3][detail])[:, None]
            path = UP * 0.03 + (way * t + UP * (up_ * 1.6 * t - up_ * 1.35 * t * t)) * reach
            tone = np.array((0.50, 0.50, 0.50)) * rng.uniform(0.7, 1.25)
            strip(out, path, unit(side + UP * rng.uniform(-0.25, 0.25)), reach * 0.62, BIG, color=lambda s: np.clip(tone * (0.4 + 0.75 * s), 0, 1), normal=lambda p, up, o: unit(up - o * 0.35 + UP * 0.3), sway=lambda s: 0.06 * s, leaf=0.7, fold=-0.22 if detail < 2 else 0.0)
        meshes.append(out)
    return meshes


def grass():
    meshes = []
    for detail in range(3):
        out, rng = Out(), np.random.default_rng(71)
        for i in range([6, 4, 2][detail]):
            a = i * 2.39996
            way, side = np.array([math.cos(a), math.sin(a), 0], F), np.array([-math.sin(a), math.cos(a), 0], F)
            tall = rng.uniform(0.42, 0.72)
            t = np.linspace(0, 1, [4, 3, 2][detail])[:, None]
            path = way * rng.uniform(0.0, 0.16) - UP * 0.03 + (way * 0.42 * t * t + UP * (t - 0.12 * t * t)) * tall
            tone = np.array((0.62, 0.62, 0.55)) * rng.uniform(0.8, 1.2)
            strip(out, path, unit(side + way * rng.uniform(-0.3, 0.3)), tall * [1.0, 1.15, 1.5][detail], GRASS, color=lambda s: np.clip(tone * (0.35 + 0.7 * s), 0, 1), normal=lambda p, up, o: unit(UP + way * 0.25 + o * 0.2), sway=lambda s: 0.09 * s * s, leaf=0.6)
        meshes.append(out)
    return meshes


def bush():
    meshes = []
    for detail in range(3):
        out = Out()
        crown = (np.array([0, 0, 0.35], F), np.array([1, 1, 0.8], F))
        for i in range(3):
            a = i * 2.1
            at = np.array([math.cos(a) * 0.34, math.sin(a) * 0.34, 0.40 + 0.14 * i])
            blob(out, np.random.default_rng(50 + i), at, 0.58, [17, 8, 3][detail], NARROW if i == 1 else BROAD, detail, np.array((0.5, 0.52, 0.48)) * (0.9 + 0.1 * i), crown, 0.0, [1.0, 1.2, 1.6][detail])
        meshes.append(out)
    return meshes


# ---------------------------------------------------------------- files


def build():
    """Meshes by name, in the order of `Plant` in models.rs."""
    done = {}
    trees = [
        ("palm", lambda n: palm(n, 1, 7.2, 1.0)),
        ("leaning_palm", lambda n: palm(n, 2, 6.2, 3.0)),
        ("tree", lambda n: tree(n, 3, 4.6, 2.6, BROAD, (0.62, 0.62, 0.55), 6, 0.27)),
        ("tall_tree", lambda n: tree(n, 4, 7.0, 3.0, NARROW, (0.66, 0.64, 0.54), 7, 0.33)),
    ]
    stumps = {}
    for name, make in trees:
        done[name], stumps[name + "_stump"] = make(name)
    done |= stumps
    boulder = [Stone((0, 0, 0.38), (1.0, 0.88, 0.98), 11, 17), Stone((0.72, 0.38, 0.12), (0.52, 0.48, 0.44), 12, 13)]
    crag = [Stone((0, 0.1, 0.55), (0.72, 0.66, 1.22), 21, 15), Stone((-0.45, -0.28, 0.25), (0.62, 0.55, 0.70), 22, 14), Stone((0.55, -0.15, 0.12), (0.45, 0.5, 0.42), 23, 12)]
    vein = [Stone((0, 0, 0.45), (0.92, 0.80, 1.02), 31, 16), Stone((-0.62, 0.25, 0.2), (0.52, 0.52, 0.55), 32, 13)]
    seam = [Stone((0, 0, 0.34), (1.08, 0.86, 0.80), 41, 15), Stone((0.55, -0.40, 0.2), (0.52, 0.5, 0.48), 42, 12)]
    # Half of it is gone, broken off along a face.
    bite = lambda s, seed, at: s + [Stone(at, (1.05, 0.95, 0.85), seed, 9, 0.03, k=0.01, cut=True)]
    kinds = [
        ("boulder", 11, boulder, [], (0.75, -0.55, 1.10)),
        ("crag", 21, crag, [], (0.55, -0.25, 1.35)),
        ("iron_vein", 31, vein, seams(33, vein, 13, 0.105, 3, 0.07), (0.60, -0.55, 1.15)),
        ("coal_seam", 41, seam, seams(43, seam, 13, 0.135, 2, 0.08), (0.65, -0.5, 0.98)),
    ]
    looks = {"iron_vein": IRON, "coal_seam": COAL}
    counts = [1700, 420, 90]
    for name, seed, stones, nuggets, _ in kinds:
        done[name] = rock(name, seed, stones, counts, (nuggets, looks.get(name)) if nuggets else None)
    for name, seed, stones, nuggets, at in kinds:
        left = bite(stones, seed + 3, at)
        inner = []
        if nuggets:
            inner = [s for s in nuggets if kit.union(left, s[0][None], 1.0)[0] < 0.05]
            # Fresh lumps in the broken face.
            inner += seams(seed + 5, left, 9, 0.11, 2, 0.08)
        done["broken_" + name] = rock("broken_" + name, seed, left, counts, (inner, looks[name]) if inner else None)
    done["rubble"] = rubble("rubble", 61)
    done["fern"], done["broad_leaf"], done["bush"], done["grass"] = fern(), broad_leaf(), bush(), grass()
    return done


def write(path, meshes):
    with open(path, "wb") as f:
        flat = [out.done() for details in meshes.values() for out in details]
        f.write(struct.pack("<4sI", b"FLOR", len(flat)))
        for rows, tris in flat:
            v = np.zeros(len(rows), np.dtype([("at", "<f4", 3), ("sway", "<f4"), ("normal", "i1", 4), ("color", "u1", 4), ("look", "<f4", 3)]))
            v["at"], v["sway"] = kit.game(rows[:, :3]), rows[:, 3]
            v["normal"][:, :3] = np.round(kit.game(rows[:, 4:7]) * 127)
            v["normal"][:, 3] = np.round(rows[:, 7] * 127)
            v["color"] = np.round(np.clip(rows[:, 8:12], 0, 1) * 255)
            v["look"] = rows[:, 12:15]
            f.write(struct.pack("<II", len(rows), tris.size))
            f.write(v.tobytes())
            f.write(tris.astype("<u4").tobytes())
    for name, details in meshes.items():
        print(f"  {name}: {[len(o.done()[1]) for o in details]} triangles")
    print(f"  {os.path.basename(path)}: {os.path.getsize(path) / 1e6:.2f} MB")


def show(meshes, layers):
    """Everything side by side in a .blend file, and a picture of it."""
    for ob in list(bpy.data.objects):
        bpy.data.objects.remove(ob)
    scene = bpy.context.scene
    images = []
    for i, layer in enumerate(layers):
        size = layer["color"].shape[0]
        rgba = np.concatenate([layer["color"], layer["rough"]], -1)[::-1].astype(F)
        image = bpy.data.images.new(f"leaves.{i}", size, size, alpha=True, float_buffer=True)
        image.pixels.foreach_set(rgba.ravel())
        image.pack()
        images.append(image)

    def material(layer):
        m = bpy.data.materials.new(f"surface.{layer}")
        m.use_nodes = True
        nodes, links = m.node_tree.nodes, m.node_tree.links
        shader, tint = nodes["Principled BSDF"], nodes.new("ShaderNodeAttribute")
        tint.attribute_name = "paint.tint"
        shader.inputs["Roughness"].default_value = 0.75
        if layer < 0:
            links.new(tint.outputs[0], shader.inputs["Base Color"])
            return m
        image, both = nodes.new("ShaderNodeTexImage"), nodes.new("ShaderNodeVectorMath")
        image.image, both.operation = images[layer], "MULTIPLY_ADD"
        links.new(image.outputs[0], both.inputs[0])
        links.new(tint.outputs[0], both.inputs[1])
        scale = nodes.new("ShaderNodeVectorMath")
        scale.operation = "SCALE"
        scale.inputs["Scale"].default_value = 2.0
        both.inputs[2].default_value = (0, 0, 0)
        links.new(both.outputs[0], scale.inputs[0])
        links.new(scale.outputs[0], shader.inputs["Base Color"])
        links.new(image.outputs[1], shader.inputs["Alpha"])
        return m

    materials = {k: material(k) for k in range(-3, len(layers))}
    x = 0.0
    rows = [["palm", "leaning_palm", "tree", "tall_tree"], [n for n in meshes if n not in ("palm", "leaning_palm", "tree", "tall_tree")]]
    for depth, names in enumerate(rows):
        x = 0.0
        for name in names:
            data, tris = meshes[name][0].done()
            width = np.abs(data[:, 0]).max() + 0.25
            x += width
            ob = kit.make_object(name, data[:, :3], tris.astype(np.int32))
            ob.location = (x, -depth * 9.0, 0)
            x += width
            color = ob.data.color_attributes.new("paint.tint", "FLOAT_COLOR", "POINT")
            color.data.foreach_set("color", np.concatenate([data[:, 8:11], np.ones((len(data), 1), F)], 1).ravel())
            uv = ob.data.uv_layers.new(name="uv")
            corner = np.empty(len(ob.data.loops), np.int32)
            ob.data.loops.foreach_get("vertex_index", corner)
            uv.data.foreach_set("uv", (data[corner, 12:14] * np.array([1, -1]) + np.array([0, 1])).astype(F).ravel())
            used = sorted({int(k) for k in data[:, 14]})
            for k in used:
                ob.data.materials.append(materials[k])
            first = np.empty(len(ob.data.polygons), np.int32)
            ob.data.polygons.foreach_get("loop_start", first)
            ob.data.polygons.foreach_set("material_index", np.array([used.index(int(k)) for k in data[corner[first], 14]], np.int32))
    sun = bpy.data.lights.new("sun", "SUN")
    sun.energy, sun.angle = 4.0, 0.02
    ob = bpy.data.objects.new("sun", sun)
    ob.rotation_euler = (0.75, 0.25, 0.4)
    scene.collection.objects.link(ob)
    scene.world = bpy.data.worlds.new("world")
    scene.world.use_nodes = True
    scene.world.node_tree.nodes["Background"].inputs[0].default_value = (0.45, 0.55, 0.65, 1)
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    scene.collection.objects.link(camera)
    scene.camera = camera
    camera.data.type = "ORTHO"
    scene.cycles.samples = 32
    for name, at, wide, size in [("trees", (15.5, -30, 4.2), 33, (2000, 640)), ("stones", (x / 2, -36, 9.5), x + 0.5, (2000, 420))]:
        camera.location, camera.data.ortho_scale = at, wide
        camera.rotation_euler = (math.radians(90 if name == "trees" else 70), 0, 0)
        for ob in scene.objects:
            if ob.type == "MESH":
                ob.hide_render = (ob.location.y < -4) == (name == "trees")
        scene.render.resolution_x, scene.render.resolution_y = size
        scene.render.filepath = os.path.join(WORK, f"flora.{name}.png")
        bpy.ops.render.render(write_still=True)
    for ob in scene.objects:
        ob.hide_render = False
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "flora.blend"), compress=True)


if __name__ == "__main__":
    wanted = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else ["leaves"]
    layers = foliage.make("leaves" in wanted)
    if "leaves" in wanted:
        kit.write_textures(os.path.join(OUT, "foliage.tex"), layers, cutout=True)
    kit.reset()
    meshes = build()
    write(os.path.join(OUT, "flora.mesh"), meshes)
    show(meshes, layers)

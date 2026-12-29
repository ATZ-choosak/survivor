"""Sculpting kit: shapes as distance fields, details as noise, and the way into Blender and out.

Everything is in the coordinates of Blender: Z is up and creatures look along +Y, so their right
side is +X. The game has Y up and looks along -Z; `game` converts on export.
"""

import math
import struct

import bmesh
import bpy
import numpy as np
import openvdb

F = np.float32


def game(points):
    points = np.asarray(points, F)
    return np.stack([points[..., 0], points[..., 2], -points[..., 1]], -1)


# ---------------------------------------------------------------- noise


def _hash(ix, iy, iz, seed):
    h = (
        ix.astype(np.uint32) * np.uint32(73856093)
        ^ iy.astype(np.uint32) * np.uint32(19349663)
        ^ iz.astype(np.uint32) * np.uint32(83492791)
        ^ np.uint32(seed * 2654435761 % 2**32)
    )
    h = (h ^ (h >> np.uint32(15))) * np.uint32(2246822519)
    h = (h ^ (h >> np.uint32(13))) * np.uint32(3266489917)
    return h ^ (h >> np.uint32(16))


def noise(p, scale=1.0, seed=0):
    """Smooth noise from -1 to 1 with about `scale` bumps per metre."""
    p = p * F(scale)
    cell = np.floor(p).astype(np.int32)
    f = p - cell
    s = f * f * f * (f * (f * 6 - 15) + 10)
    total = 0
    for dx in (0, 1):
        for dy in (0, 1):
            for dz in (0, 1):
                h = _hash(cell[:, 0] + dx, cell[:, 1] + dy, cell[:, 2] + dz, seed)
                g = np.stack([(h >> np.uint32(k)) & np.uint32(1023) for k in (0, 10, 20)], -1)
                g = g.astype(F) / 511.5 - 1
                d = f - np.array([dx, dy, dz], F)
                w = np.where(dx, s[:, 0], 1 - s[:, 0]) * np.where(dy, s[:, 1], 1 - s[:, 1])
                w = w * np.where(dz, s[:, 2], 1 - s[:, 2])
                total = total + w * (g * d).sum(-1)
    return np.clip(total * 1.5, -1, 1)


def fbm(p, scale=1.0, octaves=4, seed=0):
    total, amount = 0, 1.0
    for i in range(octaves):
        total = total + noise(p, scale * 2.03**i, seed + i * 17) * amount
        amount *= 0.5
    return total / (2 - 2 * 0.5**octaves)


def ridged(p, scale=1.0, octaves=3, seed=0):
    """Sharp crests, from 0 to 1."""
    total, amount = 0, 1.0
    for i in range(octaves):
        total = total + (1 - np.abs(noise(p, scale * 2.03**i, seed + i * 31))) * amount
        amount *= 0.5
    return (total / (2 - 2 * 0.5**octaves)) ** 2


def cells(p, scale=1.0, seed=0):
    """Distance to the nearest and to the second nearest of scattered points."""
    p = p * F(scale)
    cell = np.floor(p).astype(np.int32)
    first = np.full(len(p), 9, F)
    second = first.copy()
    for dx in (-1, 0, 1):
        for dy in (-1, 0, 1):
            for dz in (-1, 0, 1):
                c = cell + np.array([dx, dy, dz], np.int32)
                h = _hash(c[:, 0], c[:, 1], c[:, 2], seed)
                g = np.stack([(h >> np.uint32(k)) & np.uint32(1023) for k in (0, 10, 20)], -1)
                d = np.linalg.norm(c + g.astype(F) / 1023 - p, axis=-1)
                second = np.minimum(second, np.maximum(first, d))
                first = np.minimum(first, d)
    return first, second


def step(low, high, x):
    t = np.clip((x - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


def mix(a, b, t):
    a, b = np.asarray(a, F), np.asarray(b, F)
    return a + (b - a) * np.asarray(t, F)[..., None]


# ---------------------------------------------------------------- distance fields


def rotation(degrees):
    """Around X, then Y, then Z."""
    x, y, z = np.radians(degrees)
    cx, sx, cy, sy, cz, sz = (f(a) for a in (x, y, z) for f in (math.cos, math.sin))
    rx = np.array([[1, 0, 0], [0, cx, -sx], [0, sx, cx]])
    ry = np.array([[cy, 0, sy], [0, 1, 0], [-sy, 0, cy]])
    rz = np.array([[cz, -sz, 0], [sz, cz, 0], [0, 0, 1]])
    return rz @ ry @ rx


class Shape:
    """One piece of clay. `bone` moves it, `part` decides how it is painted, `k` is how softly it
    joins the rest, and `cut` takes it away instead."""

    def __init__(self, bone, part, k, cut, low, high):
        self.bone, self.part, self.k, self.cut = bone, part, k, cut
        self.low, self.high = np.asarray(low, F), np.asarray(high, F)


class Cone(Shape):
    """A rod with round ends, `ra` thick at `a` and `rb` at `b`."""

    def __init__(self, bone, a, b, ra, rb=None, part="skin", k=0.02, cut=False, flat=1.0):
        rb = ra if rb is None else rb
        self.a, self.b, self.ra, self.rb = np.asarray(a, F), np.asarray(b, F), ra, rb
        r = max(ra, rb)
        super().__init__(
            bone, part, k, cut, np.minimum(self.a, self.b) - r, np.maximum(self.a, self.b) + r
        )

    def distance(self, p):
        ab = self.b - self.a
        t = np.clip(((p - self.a) @ ab) / max(float(ab @ ab), 1e-9), 0, 1)
        return np.linalg.norm(p - self.a - t[:, None] * ab, axis=-1) - (
            self.ra + (self.rb - self.ra) * t
        )


class Ball(Shape):
    def __init__(self, bone, at, radii, turn=(0, 0, 0), part="skin", k=0.02, cut=False):
        self.at = np.asarray(at, F)
        self.radii = np.broadcast_to(np.asarray(radii, F), 3)
        self.turn = rotation(turn).astype(F)
        r = float(self.radii.max())
        super().__init__(bone, part, k, cut, self.at - r, self.at + r)

    def distance(self, p):
        q = (p - self.at) @ self.turn
        k0 = np.linalg.norm(q / self.radii, axis=-1)
        k1 = np.linalg.norm(q / (self.radii * self.radii), axis=-1)
        return k0 * (k0 - 1) / np.maximum(k1, 1e-6)


class Box(Shape):
    def __init__(self, bone, at, half, turn=(0, 0, 0), round=0.01, part="skin", k=0.01, cut=False):
        self.at, self.half = np.asarray(at, F), np.asarray(half, F)
        self.turn = rotation(turn).astype(F)
        self.round = min(round, float(self.half.min()) * 0.95)
        r = float(np.linalg.norm(self.half))
        super().__init__(bone, part, k, cut, self.at - r, self.at + r)

    def distance(self, p):
        q = np.abs((p - self.at) @ self.turn) - self.half + self.round
        outside = np.linalg.norm(np.maximum(q, 0), axis=-1)
        return outside + np.minimum(q.max(-1), 0) - self.round


def unit(v):
    v = np.asarray(v, F)
    return v / max(float(np.linalg.norm(v)), 1e-9)


def sphere_way(i, n, turn):
    z = 1 - 2 * (i + 0.5) / n
    a, r = i * 2.39996 + turn, math.sqrt(1 - z * z)
    return np.array([r * math.cos(a), r * math.sin(a), z], F)


class Stone(Shape):
    """Broken along flat faces, whose edges have worn off a little."""

    def __init__(self, at, radii, seed, faces=15, sharp=0.022, k=0.02, cut=False, part="rock"):
        rng = np.random.default_rng(seed)
        self.at, self.radii = np.asarray(at, F), np.broadcast_to(np.asarray(radii, F), 3)
        ways = np.stack([unit(sphere_way(i, faces, seed) + rng.uniform(-0.38, 0.38, 3)) for i in range(faces)])
        self.ways, self.far, self.sharp = ways, rng.uniform(0.70, 0.98, faces).astype(F), sharp
        super().__init__("", part, k, cut, self.at - self.radii * 1.3, self.at + self.radii * 1.3)

    def distance(self, p):
        q = (p - self.at) / self.radii
        d = q @ self.ways.T - self.far
        top = d.max(-1, keepdims=True)
        smooth = top[:, 0] + self.sharp * np.log(np.exp((d - top) / self.sharp).sum(-1))
        ball = np.linalg.norm(q, axis=-1) - 1.08
        return np.maximum(smooth, ball) * float(self.radii.min())


def mirrored(shape):
    """The same on the left. Bones and parts of the right end in `.R`."""
    import copy

    other = copy.copy(shape)
    flip = np.array([-1, 1, 1], F)
    for name in ("a", "b", "at"):
        if hasattr(other, name):
            setattr(other, name, getattr(shape, name) * flip)
    if hasattr(other, "turn"):
        other.turn = np.diag(flip) @ shape.turn @ np.diag(flip)
    other.bone = shape.bone.replace(".R", ".L")
    low, high = shape.low * flip, shape.high * flip
    other.low, other.high = np.minimum(low, high), np.maximum(low, high)
    return other


def both(shapes):
    return shapes + [mirrored(s) for s in shapes]


def union(shapes, p, near=0.06):
    """The joined distance at some points."""
    d = np.full(len(p), 1.0, F)
    for s in shapes:
        pad = near + 2 * s.k
        inside = np.all((p > s.low - pad) & (p < s.high + pad), axis=-1)
        if not inside.any():
            continue
        q = s.distance(p[inside]).astype(F)
        old = d[inside]
        k = max(s.k, 1e-4)
        if s.cut:
            h = np.maximum(k - np.abs(old + q), 0) / k
            d[inside] = np.maximum(old, -q) + h * h * k * 0.25
        else:
            h = np.maximum(k - np.abs(old - q), 0) / k
            d[inside] = np.minimum(old, q) - h * h * k * 0.25
    return d


def settle(shapes, points):
    """Moves points onto the surface of some shapes."""
    points = np.asarray(points, F).copy()
    e = 0.004
    for _ in range(6):
        d = union(shapes, points, 0.5)
        slope = np.stack([union(shapes, points + e * np.eye(3, dtype=F)[i], 0.5) - d for i in range(3)], -1)
        slope /= np.maximum(np.linalg.norm(slope, axis=-1, keepdims=True), 1e-9)
        points -= slope * d[:, None]
    return points


def surface(shapes, voxel):
    """A closed mesh around the shapes: points and quads."""
    solid = [s for s in shapes if not s.cut]
    low = np.min([s.low for s in solid], 0) - 4 * voxel
    high = np.max([s.high for s in solid], 0) + 4 * voxel
    count = np.ceil((high - low) / voxel).astype(int) + 1
    field = np.full(count, 4 * voxel, F)
    axes = [low[i] + voxel * np.arange(count[i], dtype=F) for i in range(3)]
    # In bricks, so that far shapes cost nothing.
    size = 40
    for x in range(0, count[0], size):
        for y in range(0, count[1], size):
            for z in range(0, count[2], size):
                where = tuple(
                    slice(a, min(a + size, n)) for a, n in zip((x, y, z), count)
                )
                corner = [axes[i][where[i]] for i in range(3)]
                lo = np.array([c[0] for c in corner])
                hi = np.array([c[-1] for c in corner])
                pad = 6 * voxel
                close = [
                    s
                    for s in shapes
                    if np.all(s.low - 2 * s.k - pad < hi) and np.all(s.high + 2 * s.k + pad > lo)
                ]
                if not close:
                    continue
                grid = np.stack(np.meshgrid(*corner, indexing="ij"), -1)
                d = union(close, grid.reshape(-1, 3))
                field[where] = d.reshape(grid.shape[:3])
    field = np.clip(field, -4 * voxel, 4 * voxel)
    vdb = openvdb.FloatGrid(4 * voxel)
    vdb.copyFromArray(field)
    points, quads = vdb.convertToQuads(isovalue=0.0)
    points = np.asarray(points, F) * voxel + low
    return points.astype(F), np.asarray(quads)


def vertex_normals(points, faces):
    a, b, c = (points[faces[:, i]] for i in range(3))
    d = points[faces[:, -1]]
    n = np.cross(c - a, d - b)
    total = np.zeros_like(points)
    for i in range(faces.shape[1]):
        for axis in range(3):
            total[:, axis] += np.bincount(faces[:, i], n[:, axis], len(points)).astype(F)
    return total / np.maximum(np.linalg.norm(total, axis=-1, keepdims=True), 1e-12)


def hollows(points, faces, normals, rounds=6):
    """How deep each point lies between its neighbours: above 0 in creases, below on edges."""
    edges = np.concatenate([faces[:, [i, (i + 1) % faces.shape[1]]] for i in range(faces.shape[1])])
    length = np.linalg.norm(points[edges[:, 0]] - points[edges[:, 1]], axis=-1).mean()
    count = np.bincount(edges.ravel(), minlength=len(points)).astype(F)
    smooth = points.copy()
    for _ in range(rounds):
        total = np.zeros_like(points)
        for axis in range(3):
            total[:, axis] = np.bincount(edges[:, 0], smooth[edges[:, 1], axis], len(points))
            total[:, axis] += np.bincount(edges[:, 1], smooth[edges[:, 0], axis], len(points))
        smooth = total / count[:, None]
    return ((smooth - points) * normals).sum(-1) / length


# ---------------------------------------------------------------- Blender


# Set while a window shows the work, which a new file would close.
LIVE = False


def reset():
    if LIVE:
        for kind in (bpy.data.objects, bpy.data.meshes, bpy.data.materials, bpy.data.cameras, bpy.data.lights):
            for thing in list(kind):
                kind.remove(thing)
    else:
        bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    prefs = bpy.context.preferences.addons["cycles"].preferences
    prefs.compute_device_type = "OPTIX"
    prefs.get_devices()
    for device in prefs.devices:
        device.use = device.type == "OPTIX"
    scene.cycles.device = "GPU"
    scene.cycles.samples = 1
    scene.view_settings.view_transform = "Standard"
    return scene


def make_object(name, points, faces):
    mesh = bpy.data.meshes.new(name)
    size = faces.shape[1]
    mesh.vertices.add(len(points))
    mesh.vertices.foreach_set("co", points.astype(F).ravel())
    mesh.loops.add(faces.size)
    mesh.loops.foreach_set("vertex_index", faces.astype(np.int32).ravel())
    mesh.polygons.add(len(faces))
    mesh.polygons.foreach_set("loop_start", np.arange(0, faces.size, size, dtype=np.int32))
    mesh.update(calc_edges=True)
    mesh.validate()
    mesh.polygons.foreach_set("use_smooth", np.ones(len(faces), bool))
    ob = bpy.data.objects.new(name, mesh)
    bpy.context.scene.collection.objects.link(ob)
    return ob


def paint(ob, name, colors):
    data = ob.data.color_attributes.new("paint." + name, "FLOAT_COLOR", "POINT")
    rgba = np.ones((len(colors), 4), F)
    rgba[:, :3] = colors
    data.data.foreach_set("color", rgba.ravel())


def activate(ob):
    for other in bpy.context.selected_objects:
        other.select_set(False)
    ob.select_set(True)
    bpy.context.view_layer.objects.active = ob


def lighter(high, triangles):
    """A copy with few triangles, unwrapped."""
    low = high.copy()
    low.data = high.data.copy()
    low.name = high.name + ".low"
    bpy.context.scene.collection.objects.link(low)
    activate(low)
    first = sum(len(p.vertices) - 2 for p in low.data.polygons)
    change = low.modifiers.new("fewer", "DECIMATE")
    change.ratio = triangles / first
    change.use_collapse_triangulate = True
    bpy.ops.object.modifier_apply(modifier=change.name)
    while low.data.color_attributes:
        low.data.color_attributes.remove(low.data.color_attributes[0])
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(70), island_margin=0.0025)
    bpy.ops.object.mode_set(mode="OBJECT")
    bpy.ops.object.shade_smooth()
    return low


def bake(high, low, size, reach):
    """Color with roughness, and normals, of the detailed mesh on the light one."""
    scene = bpy.context.scene
    seen = bpy.data.materials.new("seen")
    seen.use_nodes = True
    nodes, links = seen.node_tree.nodes, seen.node_tree.links
    nodes.clear()
    out = nodes.new("ShaderNodeOutputMaterial")
    shine = nodes.new("ShaderNodeEmission")
    links.new(shine.outputs[0], out.inputs[0])
    value = nodes.new("ShaderNodeAttribute")
    links.new(value.outputs[0], shine.inputs[0])
    high.data.materials.clear()
    high.data.materials.append(seen)

    target = bpy.data.materials.new("target")
    target.use_nodes = True
    image_node = target.node_tree.nodes.new("ShaderNodeTexImage")
    target.node_tree.nodes.active = image_node
    low.data.materials.clear()
    low.data.materials.append(target)

    activate(low)
    high.select_set(True)
    result = {}
    for name, kind, samples in [
        ("color", "EMIT", 4),
        ("rough", "EMIT", 4),
        ("normal", "NORMAL", 4),
        ("shade", "AO", 48),
    ]:
        image = bpy.data.images.new(f"{high.name}.{name}", size, size, float_buffer=True)
        image.colorspace_settings.name = "Non-Color"
        image_node.image = image
        if kind == "EMIT":
            value.attribute_name = "paint." + name
            high.data.update_tag()
            bpy.context.view_layer.update()
        scene.cycles.samples = samples
        bpy.ops.object.bake(
            type=kind,
            use_selected_to_active=True,
            cage_extrusion=reach,
            max_ray_distance=reach * 2.5,
            margin=12,
            margin_type="EXTEND",
            normal_space="TANGENT",
        )
        pixels = np.empty(size * size * 4, F)
        image.pixels.foreach_get(pixels)
        # Images start at the bottom, textures at the top.
        result[name] = pixels.reshape(size, size, 4)[::-1, :, :3].copy()
        image.pack()
    return result


def triangles(low):
    """Vertices split where their UV differs, and indices, in the coordinates of the game."""
    mesh = low.data
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.triangulate(bm, faces=bm.faces)
    bm.to_mesh(mesh)
    bm.free()
    mesh.calc_tangents()
    n = len(mesh.loops)
    index = np.empty(n, np.int32)
    mesh.loops.foreach_get("vertex_index", index)
    data = {}
    for key, width in [("normal", 3), ("tangent", 3), ("bitangent_sign", 1)]:
        values = np.empty(n * width, F)
        mesh.loops.foreach_get(key, values)
        data[key] = values.reshape(n, width)
    uv = np.empty(n * 2, F)
    mesh.uv_layers.active.data.foreach_get("uv", uv)
    uv = uv.reshape(n, 2)
    points = np.empty(len(mesh.vertices) * 3, F)
    mesh.vertices.foreach_get("co", points)
    points = points.reshape(-1, 3)
    # Seams differ in UV, and hard edges in their normal.
    key = np.concatenate(
        [index[:, None], np.round(uv * 8192), np.round(data["normal"] * 16), np.round(data["tangent"] * 4), data["bitangent_sign"]],
        1,
    ).astype(np.int64)
    _, first, new = np.unique(key, axis=0, return_index=True, return_inverse=True)
    return {
        "vertex": index[first],
        "at": points[index[first]],
        "normal": data["normal"][first],
        "tangent": data["tangent"][first],
        "sign": data["bitangent_sign"][first, 0],
        "uv": np.stack([uv[first, 0], 1 - uv[first, 1]], -1),
        "index": new.reshape(-1, 3),
    }


# ---------------------------------------------------------------- files


def _blocks(image):
    h, w, c = image.shape
    return image.reshape(h // 4, 4, w // 4, 4, c).transpose(0, 2, 1, 3, 4).reshape(-1, 16, c)


def bc4(values):
    """One channel from 0 to 1 in 8 bytes for 16 pixels."""
    v = np.clip(np.round(values * 255), 0, 255).reshape(-1, 16)
    high, low = v.max(1), v.min(1)
    flat = high == low
    span = np.maximum(high - low, 1)
    # 0 is the high end, 1 the low end, and 2 to 7 run from high to low in between.
    place = np.round((high[:, None] - v) / span[:, None] * 7).astype(np.uint64)
    code = np.where(place == 0, 0, np.where(place == 7, 1, place + 1)).astype(np.uint64)
    code[flat] = 0
    bits = np.zeros(len(v), np.uint64)
    for i in range(16):
        bits |= code[:, i] << np.uint64(3 * i)
    out = high.astype(np.uint64) | low.astype(np.uint64) << np.uint64(8) | bits << np.uint64(16)
    return out.astype("<u8")


def bc1(rgb):
    """Color from 0 to 1 in 8 bytes for 16 pixels, always with four shades."""
    c = np.clip(rgb, 0, 1).reshape(-1, 16, 3) * 255
    mean = c.mean(1, keepdims=True)
    d = c - mean
    cov = np.einsum("nij,nik->njk", d, d)
    axis = np.ones((len(c), 3)) / 3**0.5
    for _ in range(8):
        axis = np.einsum("njk,nk->nj", cov, axis)
        axis /= np.maximum(np.linalg.norm(axis, axis=-1, keepdims=True), 1e-9)
    t = np.einsum("nij,nj->ni", d, axis)
    inset = (t.max(1) - t.min(1)) / 32
    ends = [
        np.clip(mean[:, 0] + axis * (t.max(1) - inset)[:, None], 0, 255),
        np.clip(mean[:, 0] + axis * (t.min(1) + inset)[:, None], 0, 255),
    ]

    def pack(e):
        r, g, b = (np.round(e[:, i] / 255 * m).astype(np.uint32) for i, m in enumerate((31, 63, 31)))
        return r << 11 | g << 5 | b

    def unpack(v):
        r, g, b = v >> 11 & 31, v >> 5 & 63, v & 31
        return np.stack([r / 31, g / 63, b / 31], -1) * 255

    a, b = pack(ends[0]), pack(ends[1])
    a, b = np.maximum(a, b), np.minimum(a, b)
    pa, pb = unpack(a), unpack(b)
    shades = np.stack([pa, pb, (2 * pa + pb) / 3, (pa + 2 * pb) / 3], 1)
    error = ((c[:, :, None] - shades[:, None]) ** 2).sum(-1)
    code = error.argmin(-1).astype(np.uint64)
    code[a == b] = 0
    out = a.astype(np.uint64) | b.astype(np.uint64) << np.uint64(16)
    for i in range(16):
        out |= code[:, i] << np.uint64(32 + 2 * i)
    return out.astype("<u8")


def to_srgb(x):
    x = np.clip(x, 0, 1)
    return np.where(x < 0.0031308, x * 12.92, 1.055 * np.maximum(x, 1e-6) ** (1 / 2.4) - 0.055)


def half_size(image):
    h, w, c = image.shape
    return image.reshape(h // 2, 2, w // 2, 2, c).mean((1, 3))


def cover(alpha, share):
    """Alpha for a smaller picture, so that as much as before is above one half."""
    limit = np.quantile(alpha, 1 - share) if 0 < share < 1 else 0.5
    return np.clip(alpha * 0.5 / max(float(limit), 0.02), 0, 1)


def write_textures(path, layers, srgb=True, cutout=False):
    """Texture arrays with all mips: BC3 with color and roughness, then BC5 with normals.

    Each layer has linear `color`, `rough` and `normal`, the last from 0 to 1.
    With `cutout`, `rough` is an outline instead, and far leaves do not thin out.
    """
    size = layers[0]["color"].shape[0]
    mips = int(math.log2(size)) - 1
    first, second = [], []
    for layer in layers:
        color, rough, normal = layer["color"], layer["rough"][..., :1], layer["normal"] * 2 - 1
        share = float((rough > 0.5).mean())
        for _ in range(mips):
            stored = to_srgb(color) if srgb else color
            shown = cover(rough, share) if cutout else rough
            pair = np.stack([bc4(_blocks(shown)), bc1(_blocks(stored))], -1)
            first.append(pair.tobytes())
            unit = normal / np.maximum(np.linalg.norm(normal, axis=-1, keepdims=True), 1e-6)
            xy = _blocks(unit[..., :2] * 0.5 + 0.5)
            second.append(np.stack([bc4(xy[..., 0]), bc4(xy[..., 1])], -1).tobytes())
            color, rough, normal = half_size(color), half_size(rough), half_size(normal)
    with open(path, "wb") as f:
        f.write(struct.pack("<4sIII", b"TEXS", size, len(layers), mips))
        f.write(b"".join(first))
        f.write(b"".join(second))

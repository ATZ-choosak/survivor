"""Pictures of everything in the bags and menus, taken of small models under studio light:
`blender --background --python tools/blender/icons.py -- [name ...]`.

Writes crates/game/assets/icons/*.png, 256 pixels wide and transparent. The game shows any
square PNG by the same name, so a painted one can take its place; do not run this again for it.
Buildings and tools are the models from the game, the rest is made here.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np
from mathutils import Matrix, Vector

import art
import blocks
import cook
import kit
from kit import Ball, Box, Cone, Stone, fbm, noise, step

OUT = os.path.join(art.ASSETS, "icons")
SIZE = 256
V = Vector
TAU = math.tau
PI = math.pi

# ---------------------------------------------------------------- surfaces

WOOD, DARK_WOOD, PALE_WOOD = (0.30, 0.16, 0.07), (0.15, 0.08, 0.04), (0.55, 0.36, 0.18)
IRON, DARK_IRON, RUST = (0.42, 0.45, 0.50), (0.12, 0.13, 0.15), (0.42, 0.14, 0.04)
CLOTH, ROPE, BRASS = (0.72, 0.62, 0.44), (0.52, 0.34, 0.15), (0.85, 0.52, 0.16)
RED, BONE, PAPER = (0.62, 0.035, 0.025), (0.74, 0.65, 0.46), (0.78, 0.63, 0.40)


def mat(color, rough=0.5, metal=0.0, tex=None, scale=2.0, glow=0.0, clear=0.0, through=0.0, bump=1.0, second=None):
    """Paint, with one of the surfaces of the game over it."""
    m = bpy.data.materials.new("paint")
    m.use_nodes = True
    nodes, links = m.node_tree.nodes, m.node_tree.links
    s = nodes["Principled BSDF"]
    s.inputs["Base Color"].default_value = (*color, 1)
    s.inputs["Roughness"].default_value = rough
    s.inputs["Metallic"].default_value = metal
    s.inputs["Coat Weight"].default_value = clear
    s.inputs["Transmission Weight"].default_value = through
    if glow:
        s.inputs["Emission Color"].default_value = (*color, 1)
        s.inputs["Emission Strength"].default_value = glow
    if second is not None:
        # Spots of another color.
        spots, fade, mix = nodes.new("ShaderNodeTexNoise"), nodes.new("ShaderNodeValToRGB"), nodes.new("ShaderNodeMix")
        where = nodes.new("ShaderNodeTexCoord")
        spots.inputs["Scale"].default_value, spots.inputs["Detail"].default_value = second[1], 5.0
        links.new(where.outputs["Object"], spots.inputs["Vector"])
        fade.color_ramp.elements[0].position, fade.color_ramp.elements[1].position = second[2], second[2] + 0.12
        links.new(spots.outputs[0], fade.inputs[0])
        mix.data_type = "RGBA"
        mix.inputs[6].default_value, mix.inputs[7].default_value = (*color, 1), (*second[0], 1)
        links.new(fade.outputs[0], mix.inputs[0])
        links.new(mix.outputs[2], s.inputs["Base Color"])
    if tex:
        where, size = nodes.new("ShaderNodeTexCoord"), nodes.new("ShaderNodeMapping")
        size.inputs["Scale"].default_value = (scale,) * 3
        links.new(where.outputs["Object"], size.inputs[0])

        def picture(key):
            t = nodes.new("ShaderNodeTexImage")
            t.image = bpy.data.images.load(os.path.join(art.TEXTURES, "materials", f"{tex}_{key}.png"), check_existing=True)
            t.projection, t.projection_blend = "BOX", 0.3
            if key != "color":
                t.image.colorspace_settings.name = "Non-Color"
            links.new(size.outputs[0], t.inputs[0])
            return t.outputs[0]

        both, twice = nodes.new("ShaderNodeVectorMath"), nodes.new("ShaderNodeVectorMath")
        both.operation, twice.operation = "MULTIPLY", "SCALE"
        base = s.inputs["Base Color"]
        if base.is_linked:
            links.new(base.links[0].from_socket, both.inputs[0])
        else:
            both.inputs[0].default_value = color
        links.new(picture("color"), both.inputs[1])
        links.new(both.outputs[0], twice.inputs[0])
        twice.inputs["Scale"].default_value = 2.2
        links.new(twice.outputs[0], base)
        rise = nodes.new("ShaderNodeBump")
        rise.inputs["Strength"].default_value, rise.inputs["Distance"].default_value = 0.6 * bump, 0.03
        links.new(picture("color"), rise.inputs["Height"])
        links.new(rise.outputs[0], s.inputs["Normal"])
    return m


wood = lambda c=WOOD, scale=1.4: mat(c, 0.62, tex="plank", scale=scale)
bark = lambda c=(0.24, 0.15, 0.09): mat(c, 0.85, tex="bark", scale=1.1)
iron = lambda c=IRON, rough=0.32: mat(c, rough, 0.9, tex="metal", scale=0.9)
cloth = lambda c=CLOTH, scale=1.2: mat(c, 0.9, tex="cloth", scale=scale)
leather = lambda c=(0.30, 0.12, 0.045): mat(c, 0.5, tex="hide", scale=1.2)
brass = lambda: mat(BRASS, 0.25, 1.0)
rope_ = lambda c=ROPE: mat(c, 0.9)
bone = lambda: mat(BONE, 0.45, second=((0.42, 0.29, 0.15), 3.0, 0.58))


# ---------------------------------------------------------------- shapes


def put(ob, m, smooth=True):
    ob.data.materials.clear()
    ob.data.materials.append(m)
    if ob.type == "MESH":
        for p in ob.data.polygons:
            p.use_smooth = smooth
    return ob


def bevel(ob, size, steps=3):
    b = ob.modifiers.new("bevel", "BEVEL")
    b.width, b.segments, b.limit_method, b.harden_normals = size, steps, "ANGLE", False
    ob.modifiers.new("even", "WEIGHTED_NORMAL")
    return ob


def ball(at, r, m, turn=(0, 0, 0)):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=48, ring_count=24, location=at, rotation=[math.radians(a) for a in turn])
    ob = bpy.context.object
    ob.scale = r if hasattr(r, "__len__") else (r, r, r)
    return put(ob, m)


def box(at, size, m, turn=(0, 0, 0), edge=0.03):
    bpy.ops.mesh.primitive_cube_add(size=1, location=at, rotation=[math.radians(a) for a in turn])
    ob = bpy.context.object
    ob.scale = size
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    return bevel(put(ob, m), min(edge, min(size) * 0.45))


def rod(a, b, r, m, r2=None, edge=0.02, sides=40):
    a, b = V(a), V(b)
    way = b - a
    bpy.ops.mesh.primitive_cone_add(vertices=sides, radius1=r, radius2=r if r2 is None else r2, depth=way.length, location=(a + b) / 2)
    ob = bpy.context.object
    ob.rotation_mode = "QUATERNION"
    ob.rotation_quaternion = way.to_track_quat("Z", "Y")
    put(ob, m)
    return bevel(ob, min(edge, r * 0.4, max(r2 or r, 0.001) * 0.4)) if edge else ob


def tube(points, r, m, smooth=True, closed=False):
    """Along a line; `r` may be a number for every point."""
    curve = bpy.data.curves.new("tube", "CURVE")
    curve.dimensions, curve.bevel_depth, curve.bevel_resolution, curve.use_fill_caps = "3D", 1.0, 8, True
    line = curve.splines.new("NURBS" if smooth else "POLY")
    line.points.add(len(points) - 1)
    radii = r if hasattr(r, "__len__") else [r] * len(points)
    for p, at, wide in zip(line.points, points, radii):
        p.co, p.radius = (*at, 1), wide
    line.use_cyclic_u, line.use_endpoint_u, line.order_u, line.resolution_u = closed, True, 3, 8
    ob = bpy.data.objects.new("tube", curve)
    bpy.context.scene.collection.objects.link(ob)
    for s in curve.splines:
        s.use_smooth = True
    ob.data.materials.append(m)
    return ob


def twisted(points, r, m, turns=None):
    """A rope of three strands."""
    p = np.array(points, float)
    length = np.linalg.norm(np.diff(p, axis=0), axis=1)
    far = np.concatenate([[0], np.cumsum(length)])
    n = max(int(far[-1] / (r * 0.55)), 24)
    at = np.stack([np.interp(np.linspace(0, far[-1], n), far, p[:, i]) for i in range(3)], -1)
    way = np.gradient(at, axis=0)
    way /= np.linalg.norm(way, axis=1, keepdims=True)
    side = np.cross(way, [0.31, 0.17, 0.94])
    side /= np.linalg.norm(side, axis=1, keepdims=True)
    up = np.cross(way, side)
    turn = np.linspace(0, far[-1] / (r * 7.5) * TAU, n)
    for strand in range(3):
        a = (turn + strand * TAU / 3)[:, None]
        tube(at + (side * np.cos(a) + up * np.sin(a)) * r * 0.52, r * 0.60, m)


def ring(center, radius, turn=(0, 0, 0), n=33, squash=1.0):
    m = Matrix.Rotation(math.radians(turn[2]), 3, "Z") @ Matrix.Rotation(math.radians(turn[1]), 3, "Y") @ Matrix.Rotation(math.radians(turn[0]), 3, "X")
    return [tuple(V(center) + m @ V((math.cos(a) * radius, math.sin(a) * radius * squash, 0))) for a in np.linspace(0, TAU, n)]


def torus(center, radius, r, m, turn=(0, 0, 0)):
    bpy.ops.mesh.primitive_torus_add(major_radius=radius, minor_radius=r, major_segments=72, minor_segments=20, location=center, rotation=[math.radians(a) for a in turn])
    return put(bpy.context.object, m)


def plate(outline, thick, m, at=(0, 0, 0), turn=(90, 0, 0), edge=0.02, rounded=False):
    """Cut out of a sheet. The outline is in the plane of the picture, x and up."""
    curve = bpy.data.curves.new("plate", "CURVE")
    curve.dimensions, curve.fill_mode, curve.extrude, curve.bevel_depth, curve.bevel_resolution = "2D", "BOTH", thick / 2, edge, 3
    lines = outline if hasattr(outline[0][0], "__len__") else [outline]
    for points in lines:
        line = curve.splines.new("NURBS" if rounded else "POLY")
        line.points.add(len(points) - 1)
        for p, (x, y) in zip(line.points, points):
            p.co = (x, y, 0, 1)
        line.use_cyclic_u, line.order_u, line.resolution_u = True, 3, 10
    ob = bpy.data.objects.new("plate", curve)
    ob.location, ob.rotation_euler = at, [math.radians(a) for a in turn]
    bpy.context.scene.collection.objects.link(ob)
    ob.data.materials.append(m)
    return ob


def lathe(profile, m, at=(0, 0, 0), turn=(0, 0, 0), smooth=True):
    """Turned around an upright axis from points (radius, height)."""
    n = 64
    a = np.linspace(0, TAU, n, endpoint=False)
    points = np.concatenate([np.stack([np.cos(a) * r, np.sin(a) * r, np.full(n, z)], -1) for r, z in profile])
    i = np.arange(n)
    quads = np.concatenate([np.stack([k * n + i, k * n + (i + 1) % n, (k + 1) * n + (i + 1) % n, (k + 1) * n + i], -1) for k in range(len(profile) - 1)])
    ob = kit.make_object("lathe", points, quads.astype(np.int32))
    ob.location, ob.rotation_euler = at, [math.radians(x) for x in turn]
    split = ob.modifiers.new("edges", "EDGE_SPLIT")
    split.split_angle = math.radians(50)
    return put(ob, m)


def clay(shapes, m, voxel=0.02, sculpt=None):
    """Sculpted from distance fields; `sculpt` moves the skin in or out."""
    points, quads = kit.surface(shapes, voxel)
    if sculpt:
        points = points + kit.vertex_normals(points, quads) * sculpt(points)[:, None].astype(np.float32)
    return put(kit.make_object("clay", points, quads.astype(np.int32)), m)


def sheet(shape, m, thick=0.015, n=40):
    """A bent sheet: `shape` gives a place for u and v from 0 to 1."""
    u, v = np.meshgrid(np.linspace(0, 1, n), np.linspace(0, 1, n), indexing="ij")
    points = np.stack(np.broadcast_arrays(*shape(u, v)), -1).reshape(-1, 3)
    k = np.arange(n * n).reshape(n, n)
    ob = kit.make_object("sheet", points, np.stack([k[:-1, :-1], k[1:, :-1], k[1:, 1:], k[:-1, 1:]], -1).reshape(-1, 4).astype(np.int32))
    ob.modifiers.new("thick", "SOLIDIFY").thickness = thick
    return put(ob, m)


def leaf(foot, tip, wide, m, droop=0.15, cup=0.25):
    foot, tip = np.array(foot, float), np.array(tip, float)
    way = tip - foot
    side = np.cross(way, [0, 0, 1])
    side /= max(np.linalg.norm(side), 1e-6)
    up = np.cross(side, way)
    up /= np.linalg.norm(up)

    def shape(u, v):
        half = wide * np.sin(PI * u**0.75) ** 0.8 + 0.004
        across = (v * 2 - 1) * half
        lift = np.abs(v * 2 - 1) * half * cup - droop * u * u + 0.012 * np.sin(u * 40) * np.abs(v * 2 - 1)
        return [foot[i] + way[i] * u + side[i] * across + up[i] * lift for i in range(3)]

    return sheet(shape, m, 0.008)


def flame(at, size, color=(1.0, 0.20, 0.02), core=(1.0, 0.50, 0.04), strength=0.95):
    """Tongues of fire, light inside."""
    x, y, z = at
    for grow, c, power, front in ((1.0, color, strength, 0.0), (0.62, core, strength, -0.25), (0.30, (1.0, 0.88, 0.40), strength, -0.42)):
        s = size * grow
        tongues = [
            [(0, 0.00, 0.21), (0.00, 0.22, 0.27), (0.05, 0.50, 0.17), (-0.02, 0.78, 0.07), (0.05, 1.02, 0.006)],
            [(0.14, 0.10, 0.12), (0.23, 0.32, 0.12), (0.21, 0.52, 0.055), (0.27, 0.70, 0.005)],
            [(-0.13, 0.10, 0.13), (-0.22, 0.30, 0.12), (-0.19, 0.50, 0.055), (-0.26, 0.64, 0.005)],
        ]
        m = mat(c, 1.0, glow=power)
        # Only its own light, or it turns pale.
        m.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = (0, 0, 0, 1)
        m.node_tree.nodes["Principled BSDF"].inputs["Specular IOR Level"].default_value = 0.0
        for t in tongues[: 3 if grow > 0.5 else 1]:
            tube([(x + a * s, y + front * size * 0.5, z + b * s) for a, b, _ in t], [r * s for _, _, r in t], m)


def import_tool(name, turn, at=(0, 0, 0), scale=1.0):
    before = set(bpy.context.scene.objects)
    bpy.ops.import_scene.fbx(filepath=os.path.join(art.MODELS, "tools", name + ".fbx"))
    for ob in set(bpy.context.scene.objects) - before:
        ob.matrix_world = Matrix.Translation(at) @ Matrix.Rotation(math.radians(turn[2]), 4, "Z") @ Matrix.Rotation(math.radians(turn[1]), 4, "Y") @ Matrix.Rotation(math.radians(turn[0]), 4, "X") @ Matrix.Scale(scale, 4) @ ob.matrix_world


def from_fbx(name, turn=0.0):
    """A building or an item as it is in the game."""
    before = set(bpy.context.scene.objects)
    bpy.ops.import_scene.fbx(filepath=os.path.join(art.MODELS, name + ".fbx"), colors_type="LINEAR")
    bpy.context.view_layer.update()
    parts = [o for o in set(bpy.context.scene.objects) - before if o.type == "MESH"]
    kinds, cache = {"plain": blocks.PLAIN} | {v: k for k, v in blocks.SURFACE.items()}, {}
    for ob in parts:
        ob.data.transform(ob.matrix_world)
        ob.matrix_world = Matrix()
        for i, m in enumerate(ob.data.materials):
            kind, _, glow = cook.surface(m.name)
            if kind in kinds:
                # FBX has lost how the tint goes over the picture.
                ob.data.materials[i] = blocks.material(kinds[kind], glow, cache)
    ob = parts[0]
    if len(parts) > 1:
        with bpy.context.temp_override(active_object=ob, selected_editable_objects=parts):
            bpy.ops.object.join()
    ob.rotation_mode = "XYZ"
    ob.rotation_euler = (0, 0, math.radians(turn))
    bevel(ob, 0.012, 2)
    return ob


# ---------------------------------------------------------------- resources


def r_wood():
    end = mat((0.62, 0.40, 0.20), 0.7, tex="plank", scale=0.5)
    line = mat((0.36, 0.20, 0.09), 0.8)
    for x, z, long, turn in [(-0.42, 0.0, 1.0, 3), (0.42, 0.02, 0.94, -4), (0.0, 0.66, 0.9, 6)]:
        c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn))
        a, b = (x + s * long, -c * long, z), (x - s * long, c * long, z)
        rod(a, b, 0.38, bark(), edge=0.03)
        face = V(a) + V((s, -c, 0)) * 0.005
        rod(face, face - V((s, -c, 0)) * 0.03, 0.335, end, edge=0.005)
        for r in (0.27, 0.19, 0.11, 0.04):
            torus(face, r, 0.012, line, (90, 0, turn))


def rocks(places, m, voxel=0.022, rough=0.03):
    for seed, at, size in places:
        clay([Stone(at, size, seed, 13, 0.015)], m, voxel, lambda p: rough * fbm(p, 3.5, 4, seed) + rough * 0.4 * noise(p, 14, seed))


def r_stone():
    m = mat((0.36, 0.35, 0.34), 0.8, tex="rock", scale=0.7)
    rocks([(11, (0, 0, 0), (0.82, 0.70, 0.66)), (22, (0.72, -0.48, -0.32), (0.40, 0.36, 0.32)), (35, (-0.62, -0.60, -0.36), (0.32, 0.30, 0.26))], m)


def r_fiber():
    greens = [mat(c, 0.55) for c in ((0.16, 0.30, 0.05), (0.24, 0.38, 0.08), (0.36, 0.42, 0.12))]
    rng = np.random.default_rng(4)
    for i in range(46):
        a, r = rng.uniform(0, TAU), rng.uniform(0, 0.15)
        x, y = math.cos(a) * r, math.sin(a) * r
        lean = rng.uniform(1.8, 4.6)
        tall = rng.uniform(0.85, 1.25)
        tube([(x * 2.2, y * 2.2, -0.95), (x, y, 0), (x * lean, y * lean, tall * 0.7), (x * lean * 1.9, y * lean * 1.9, tall)], [0.022, 0.030, 0.024, 0.003], greens[i % 3])
    for z in (-0.08, 0.0, 0.08):
        twisted(ring((0, 0, z), 0.20), 0.045, rope_())


def r_scrap():
    m, rust = iron(), mat((0.36, 0.38, 0.40), 0.55, 0.6, tex="metal", scale=0.8, second=(RUST, 2.6, 0.48))
    sheet(lambda u, v: [1.5 * u - 0.75, 1.1 * v - 0.55, 0.16 * np.sin(u * 5) + 0.10 * v], rust, 0.05)
    teeth = []
    for i in range(48):
        a, r = i / 48 * TAU, 0.50 if i % 4 < 2 else 0.40
        teeth.append((math.cos(a) * r, math.sin(a) * r))
    hole = [(math.cos(-a) * 0.17, math.sin(-a) * 0.17) for a in np.linspace(0, TAU, 24, endpoint=False)]
    plate([teeth, hole], 0.13, m, (-0.22, -0.42, 0.46), (62, 8, -20), 0.015)
    rod((0.30, 0.42, 0.20), (0.86, -0.55, 0.62), 0.12, rust)
    rod((0.80, -0.45, 0.58), (0.90, -0.62, 0.65), 0.17, m, sides=6)


def coil(center, radius, r, turns, m, turn=(0, 0, 0), high=1.9):
    points = []
    for layer in range(turns):
        points += [(x, y, z + (layer + i / 32) * r * high) for i, (x, y, z) in enumerate(ring((0, 0, 0), radius * (1 - 0.03 * (layer % 2)))[:-1])]
    t = Matrix.Translation(center) @ Matrix.Rotation(math.radians(turn[2]), 4, "Z") @ Matrix.Rotation(math.radians(turn[0]), 4, "X")
    return [tuple(t @ V(p)) for p in points]


def r_rope():
    m = rope_()
    path = coil((0, 0, 0), 0.62, 0.115, 4, m)
    twisted(path, 0.115, m)
    twisted([(0.62, 0, -0.02), (0.72, -0.42, -0.04), (0.50, -0.80, -0.05), (0.92, -0.98, -0.06)], 0.11, m)


def r_canvas():
    for i, (wide, z) in enumerate([(1.0, 0), (0.97, 0.25), (0.93, 0.50)]):
        m = cloth((0.70 - 0.04 * i, 0.60 - 0.03 * i, 0.43))
        clay([Box("", (0.02 * i, 0, z), (0.85 * wide, 0.62 * wide, 0.125), round=0.12)], m, 0.025, lambda p: 0.035 * fbm(p, 2.0, 4, i))
    for x in (-0.38, 0.38):
        twisted([(x, -0.68, -0.14), (x, -0.68, 0.62), (x, 0.66, 0.66), (x, 0.68, -0.14)], 0.045, rope_((0.42, 0.24, 0.10)))


def r_resin():
    m = mat((0.95, 0.30, 0.02), 0.08, clear=1.0, through=0.55, glow=0.10)
    clay([Ball("", (0, 0, 0), (0.60, 0.56, 0.56), k=0.2), Cone("", (0, 0, 0.3), (0.05, 0, 1.0), 0.36, 0.05, k=0.2), Ball("", (0.55, -0.40, -0.32), (0.27, 0.27, 0.23), k=0.1), Ball("", (-0.56, -0.36, -0.36), (0.21, 0.2, 0.18), k=0.08)], m)


def r_coconut():
    husk = mat((0.20, 0.10, 0.04), 0.9, tex="bark", scale=1.6, bump=1.6)
    ball((-0.42, 0.30, 0.08), (0.62, 0.62, 0.66), husk)
    dark = mat((0.03, 0.015, 0.01), 0.8)
    for x, z in ((-0.62, 0.36), (-0.36, 0.42), (-0.50, 0.14)):
        ball((x, -0.27, z), (0.065, 0.05, 0.075), dark)
    half = [(0.0, -0.60), (0.30, -0.54), (0.50, -0.36), (0.60, -0.08), (0.60, 0.0)]
    tilt = dict(at=(0.45, -0.52, -0.10), turn=(38, 14, 0))
    lathe(half, husk, **tilt)
    lathe([(0.60, 0.0), (0.54, 0.015), (0.53, 0.0), (0.52, -0.08), (0.40, -0.34), (0.2, -0.45), (0, -0.48)], mat((0.93, 0.90, 0.82), 0.35, clear=0.3), **tilt)


def ore(lump, spot, seed):
    stones = [(seed, (0, 0, 0), (0.80, 0.68, 0.66)), (seed + 1, (0.70, -0.48, -0.34), (0.36, 0.34, 0.30))]
    rocks(stones, lump)
    rng = np.random.default_rng(seed)
    for i in range(11):
        way = kit.sphere_way(i, 11, 0.4)
        if way[1] > 0.35 or way[2] < -0.45:
            continue
        clay([Stone(way * (0.62, 0.55, 0.52), rng.uniform(0.13, 0.22, 3), seed + 10 + i, 8, 0.01)], spot, 0.012)


def r_iron_ore():
    ore(mat((0.24, 0.20, 0.17), 0.85, tex="rock", scale=0.7), mat((0.75, 0.30, 0.10), 0.30, 0.75, second=((0.85, 0.50, 0.22), 8, 0.5)), 31)


def r_coal():
    ore(mat((0.018, 0.018, 0.021), 0.42, tex="chipped", scale=0.8, clear=0.4), mat((0.05, 0.05, 0.06), 0.12, 0.3, clear=1.0), 43)


def one_bone(a, b, r):
    a, b = np.array(a, float), np.array(b, float)
    way = (b - a) / np.linalg.norm(b - a)
    side = np.cross(way, [0, 1, 0])
    knobs = [Ball("", at + way * r * s + side * r * 1.05 * q, r * 1.45, k=r) for at, s in ((a, -0.2), (b, 0.2)) for q in (-1, 1)]
    return [Cone("", a, b, r * 1.15, r * 1.15, k=r)] + knobs


def r_bone():
    m = bone()
    clay(one_bone((-0.72, 0.05, -0.55), (0.68, 0.05, 0.62), 0.155), m, 0.02, lambda p: 0.012 * noise(p, 6, 2))
    clay(one_bone((-0.62, -0.28, 0.48), (0.66, -0.28, -0.52), 0.115), m, 0.018)


def gland(color, vein, glow):
    skin = mat(color, 0.16, clear=1.0, glow=glow, second=(tuple(c * 0.45 for c in color), 3.2, 0.50))
    clay([Ball("", (0, 0, -0.15), (0.58, 0.54, 0.60), k=0.15), Ball("", (0.50, -0.30, -0.42), 0.27, k=0.14), Ball("", (-0.42, -0.28, -0.50), 0.22, k=0.12), Cone("", (0, 0, 0.3), (0.10, 0, 0.72), 0.24, 0.11, k=0.2)], skin, 0.02, lambda p: 0.03 * noise(p, 5, 3))
    v = mat(vein, 0.35, clear=0.5)
    tube([(0.10, 0, 0.66), (0.10, 0, 0.92), (0.30, -0.02, 1.08), (0.44, 0, 1.0)], [0.13, 0.10, 0.09, 0.10], v)
    for x in (-0.30, 0.02, 0.32):
        tube([(0.06 + x * 0.2, -0.16, 0.56), (x * 0.9, -0.46, 0.18), (x * 1.3, -0.56, -0.18), (x * 1.2, -0.48, -0.52)], [0.05, 0.034, 0.024, 0.008], v)


def r_venom_gland():
    gland((0.36, 0.72, 0.03), (0.20, 0.03, 0.10), 0.12)


def r_phosphor_gland():
    gland((0.03, 0.80, 0.62), (0.02, 0.16, 0.22), 0.9)


def r_plank():
    for i, (z, turn) in enumerate([(0, 0), (0.21, 9), (0.42, -6)]):
        ob = box((0, 0, z), (0.52, 2.0, 0.16), wood((0.50 + 0.05 * i, 0.31, 0.15), 0.9), (0, 0, turn), 0.02)
        for y in (-0.85, 0.85):
            for x in (-0.14, 0.14):
                c, s = math.cos(math.radians(turn)), math.sin(math.radians(turn))
                ball((x * c - y * s, x * s + y * c, z + 0.085), (0.035, 0.035, 0.014), iron(DARK_IRON))


def ingot(at, turn=0):
    m = mat((0.50, 0.53, 0.58), 0.24, 1.0, tex="metal", scale=0.7, bump=0.5)
    x, y, h = 0.29, 0.66, 0.15
    p = np.array([(-x, -y, -h), (x, -y, -h), (x, y, -h), (-x, y, -h), (-x * 0.68, -y * 0.86, h), (x * 0.68, -y * 0.86, h), (x * 0.68, y * 0.86, h), (-x * 0.68, y * 0.86, h)])
    ob = kit.make_object("ingot", p, np.array([(3, 2, 1, 0), (4, 5, 6, 7), (0, 1, 5, 4), (1, 2, 6, 5), (2, 3, 7, 6), (3, 0, 4, 7)], np.int32))
    ob.location, ob.rotation_euler.z = at, math.radians(turn)
    bevel(put(ob, m), 0.035, 4)


def r_iron():
    ingot((-0.32, 0, 0), 2)
    ingot((0.32, 0, 0), -2)
    ingot((0, 0, 0.30), 4)


def nail(a, b, m, r=0.055):
    a, b = V(a), V(b)
    way = (b - a).normalized()
    rod(a, b - way * 0.22, r, m, edge=0.005)
    rod(b - way * 0.22, b, r, m, 0.002, edge=0)
    rod(a - way * 0.05, a + way * 0.02, r * 2.5, m, edge=0.015)


def r_nails():
    m = mat((0.55, 0.57, 0.60), 0.28, 1.0, tex="metal", scale=0.9, bump=0.3)
    nail((-0.62, 0.1, 0.62), (0.28, 0.1, -0.72), m)
    nail((0.02, -0.1, 0.80), (0.05, -0.1, -0.80), m)
    nail((0.66, 0.0, 0.55), (-0.38, 0.0, -0.66), m)


def haunch(meat, fat):
    clay([Ball("", (-0.22, 0, 0.12), (0.64, 0.46, 0.52), (0, 38, 0), k=0.2), Cone("", (0.05, 0, -0.12), (0.48, 0, -0.50), 0.32, 0.13, k=0.2)], meat, 0.02, lambda p: 0.035 * fbm(p, 3, 4, 5))
    clay(one_bone((0.32, 0, -0.36), (0.82, 0, -0.80), 0.095), bone(), 0.014)
    if fat:
        clay([Ball("", (-0.36, -0.36, 0.22), (0.30, 0.10, 0.26), (0, 38, 0), k=0.03)], fat, 0.014, lambda p: 0.012 * noise(p, 6, 1))
        clay([Cone("", (-0.44, -0.45, 0.16), (-0.27, -0.45, 0.30), 0.07, 0.07)], bone(), 0.012)


def r_meat():
    haunch(mat((0.52, 0.035, 0.03), 0.28, clear=0.7, second=((0.70, 0.22, 0.17), 3.2, 0.60)), mat((0.86, 0.58, 0.46), 0.35, clear=0.4))


def s_roast():
    haunch(mat((0.40, 0.13, 0.025), 0.25, clear=0.9, second=((0.15, 0.04, 0.012), 3.0, 0.50)), None)


def one_fish(skin, belly, fin, at=(0, 0, 0)):
    """Looks to the left, its back up."""
    x, y, z = at
    body = [
        Ball("", (x - 0.25, y, z), (0.52, 0.17, 0.30), (0, 0, 0), k=0.12),
        Cone("", (x - 0.10, y, z), (x + 0.62, y, z + 0.02), 0.25, 0.07, k=0.12),
    ]
    clay(body, skin, 0.018, lambda p: 0.010 * noise(p, 16, 4))
    clay([Ball("", (x - 0.22, y, z - 0.10), (0.44, 0.155, 0.215), (0, 0, 0), k=0.05)], belly, 0.018)
    plate([(0, 0), (0.18, 0.10), (0.42, 0.36), (0.34, 0.04), (0.44, -0.32), (0.18, -0.08)], 0.035, fin, (x + 0.60, y, z + 0.02))
    plate([(-0.30, 0), (-0.14, 0.20), (0.16, 0.13), (0.34, 0.0)], 0.03, fin, (x - 0.05, y, z + 0.24))
    plate([(-0.10, 0), (0.12, -0.16), (0.20, 0.0)], 0.03, fin, (x + 0.08, y, z - 0.22))
    for side in (-1, 1):
        ball((x - 0.55, y + side * 0.115, z + 0.06), 0.045, mat((0.85, 0.75, 0.42), 0.15, clear=1.0))
        ball((x - 0.565, y + side * 0.148, z + 0.06), 0.022, mat((0.01, 0.01, 0.01), 0.1, clear=1.0))
        plate([(0, 0), (0.24, 0.07), (0.26, -0.10)], 0.02, fin, (x - 0.20, y + side * 0.19, z - 0.06))


def r_fish():
    skin = mat((0.16, 0.25, 0.30), 0.20, clear=0.9, second=((0.05, 0.09, 0.12), 6.0, 0.55))
    one_fish(skin, mat((0.62, 0.64, 0.60), 0.18, clear=0.9), mat((0.42, 0.20, 0.09), 0.35, clear=0.5))


def r_herb():
    stem = mat((0.12, 0.22, 0.05), 0.6)
    greens = [mat(c, 0.42, second=(tuple(x * 1.5 for x in c), 4, 0.5)) for c in ((0.05, 0.22, 0.04), (0.10, 0.32, 0.06), (0.20, 0.42, 0.10))]
    tube([(-0.05, 0, -1.0), (0.02, 0, -0.3), (-0.02, 0, 0.35), (0.04, 0, 0.75)], [0.05, 0.04, 0.03, 0.015], stem)
    for i, (z, long) in enumerate([(-0.45, 0.82), (-0.35, 0.80), (-0.02, 0.76), (0.08, 0.72), (0.36, 0.58), (0.44, 0.54)]):
        side = -1 if i % 2 else 1
        leaf((0, 0, z), (side * long, -0.18 + 0.1 * (i % 3), z + long * 0.55), 0.21 * long / 0.75, greens[i % 3])
    leaf((0.02, 0, 0.60), (0.08, -0.1, 1.15), 0.14, greens[2])
    flower = mat((0.86, 0.80, 0.95), 0.5)
    for i in range(6):
        a = i / 6 * TAU
        ball((0.0 + 0.085 * math.cos(a), -0.24, 0.62 + 0.085 * math.sin(a)), (0.06, 0.03, 0.06), flower)
    ball((0.0, -0.27, 0.62), 0.045, mat((0.95, 0.62, 0.05), 0.5))


def r_pulley():
    m, dark = wood((0.42, 0.22, 0.09), 1.0), iron(DARK_IRON)
    shell = [(math.cos(a) * 0.52, math.sin(a) * 0.70) for a in np.linspace(0, TAU, 40, endpoint=False)]
    for y in (-0.20, 0.20):
        plate(shell, 0.08, m, (0, y, 0), edge=0.03)
    lathe([(0, -0.10), (0.44, -0.10), (0.36, 0), (0.44, 0.10), (0, 0.10)], iron(), turn=(90, 0, 0))
    rod((0, -0.32, 0), (0, 0.32, 0), 0.12, dark, sides=6)
    torus((0, 0, 0.86), 0.17, 0.055, dark, (90, 0, 0))
    twisted([(-0.41, 0, -1.05), (-0.41, 0, 0.0), (-0.28, 0, 0.30), (0, 0, 0.41), (0.28, 0, 0.30), (0.41, 0, 0.0), (0.41, 0, -0.9)], 0.07, rope_())


# ---------------------------------------------------------------- supplies


def s_meal():
    husk = mat((0.20, 0.10, 0.04), 0.9, tex="bark", scale=1.6)
    lathe([(0, -0.62), (0.40, -0.55), (0.70, -0.30), (0.80, 0.0), (0.72, 0.02), (0.66, -0.12), (0, -0.2)], husk)
    lathe([(0.72, 0.02), (0.64, 0.0), (0.60, -0.16), (0, -0.2)], mat((0.93, 0.90, 0.82), 0.4))
    m = mat((0.80, 0.36, 0.08), 0.3, clear=0.6, second=((0.92, 0.62, 0.22), 4, 0.5))
    rng = np.random.default_rng(3)
    for i in range(16):
        a, r = i * 2.4, 0.13 * math.sqrt(i)
        box((math.cos(a) * r, math.sin(a) * r, 0.02 + rng.uniform(0, 0.12)), rng.uniform(0.20, 0.30, 3), m, rng.uniform(0, 90, 3), 0.05)
    green = mat((0.10, 0.34, 0.05), 0.5)
    leaf((0.05, 0, 0.12), (0.52, -0.2, 0.60), 0.17, green)
    leaf((0.0, 0, 0.12), (-0.35, -0.1, 0.66), 0.15, green)


def soup(liquid, lumps):
    """The shell of a coconut, full to the brim."""
    husk = mat((0.20, 0.10, 0.04), 0.9, tex="bark", scale=1.6)
    lathe([(0, -0.62), (0.40, -0.55), (0.70, -0.30), (0.80, 0.0), (0.72, 0.02), (0.66, -0.12), (0, -0.2)], husk)
    lathe([(0, -0.07), (0.70, -0.07)], mat(liquid, 0.08, clear=1.0))
    rng = np.random.default_rng(5)
    for i in range(12):
        a, r = i * 2.4, 0.165 * math.sqrt(i)
        color, size = lumps[i % len(lumps)]
        box((math.cos(a) * r, math.sin(a) * r, -0.05 + rng.uniform(0, 0.05)), [size * s for s in rng.uniform(0.75, 1.2, 3)], mat(color, 0.35, clear=0.4), rng.uniform(0, 90, 3), 0.05)
    green = mat((0.10, 0.34, 0.05), 0.5)
    leaf((0.05, 0, 0.02), (0.48, -0.2, 0.42), 0.13, green)
    leaf((0.0, 0, 0.02), (-0.32, -0.1, 0.46), 0.12, green)


def s_fish_soup():
    soup((0.72, 0.55, 0.28), [((0.86, 0.78, 0.66), 0.27), ((0.80, 0.42, 0.24), 0.18), ((0.90, 0.84, 0.74), 0.22)])


def s_stew():
    soup((0.24, 0.085, 0.025), [((0.26, 0.10, 0.045), 0.28), ((0.70, 0.28, 0.05), 0.19), ((0.20, 0.075, 0.03), 0.25), ((0.62, 0.52, 0.22), 0.17)])


def s_grilled_fish():
    skin = mat((0.40, 0.20, 0.06), 0.35, clear=0.6, second=((0.08, 0.035, 0.015), 4.0, 0.50))
    rod((0, 0, -1.35), (0, 0, 1.12), 0.045, bark((0.22, 0.13, 0.07)), 0.03)
    before = set(bpy.context.scene.objects)
    one_fish(skin, mat((0.55, 0.32, 0.12), 0.35, clear=0.5, second=((0.12, 0.05, 0.02), 5.0, 0.55)), mat((0.14, 0.06, 0.025), 0.7))
    up = Matrix.Translation((0, 0, 0.22)) @ Matrix.Rotation(math.radians(90), 4, "Y")
    bpy.context.view_layer.update()
    for ob in set(bpy.context.scene.objects) - before:
        ob.matrix_world = up @ ob.matrix_world


def s_smoked_meat():
    m = mat((0.27, 0.055, 0.02), 0.40, clear=0.5, second=((0.10, 0.025, 0.012), 4.0, 0.50))
    fat = mat((0.72, 0.46, 0.22), 0.45, clear=0.3)
    for i, (x, turn) in enumerate([(-0.42, 7), (0.0, -3), (0.42, 6)]):
        clay([Box("", (x, 0.04 * i, -0.05), (0.17, 0.075, 0.78 - 0.08 * (i % 2)), (0, turn, 0), round=0.06, k=0.1)], m, 0.02, lambda p: 0.030 * fbm(p, 4, 3, i))
        clay([Box("", (x + 0.13, 0.04 * i - 0.02, -0.05), (0.035, 0.080, 0.66), (0, turn, 0), round=0.03, k=0.05)], fat, 0.016, lambda p: 0.012 * noise(p, 7, i))
    twisted([(-0.70, 0, 0.78), (0, 0.02, 0.70), (0.70, 0, 0.80)], 0.045, rope_())


def s_bandage():
    m = cloth((0.86, 0.82, 0.74), 1.6)
    spiral = [(math.cos(a) * (0.14 + 0.022 * a), math.sin(a) * (0.14 + 0.022 * a)) for a in np.linspace(0, TAU * 3.6, 150)]
    ob = sheet(lambda u, v: [np.interp(u, np.linspace(0, 1, 150), [p[0] for p in spiral]), 0.86 * v - 0.43, np.interp(u, np.linspace(0, 1, 150), [p[1] for p in spiral])], m, 0.05, 150)
    ob.rotation_euler = (math.radians(90), 0, math.radians(18))
    sheet(lambda u, v: [0.55 + 0.75 * u, -0.45 - 0.30 * u + 0.05 * np.sin(u * 7), 0.86 * v - 0.43 + 0.0 * u], m, 0.05)
    red = mat(RED, 0.6)
    bend = lambda x: -math.sqrt(max(0.66**2 - x * x, 0)) - 0.025
    for wide, tall in ((0.44, 0.15), (0.15, 0.44)):
        sheet(lambda u, v: [wide * (u - 0.5) - 0.02, -np.sqrt(0.67**2 - (wide * (u - 0.5)) ** 2) + 0.0 * v, tall * (v - 0.5)], red, 0.02)


def s_water():
    m = iron((0.55, 0.57, 0.60), 0.26)
    lathe([(0, -0.70), (0.50, -0.70), (0.53, -0.66), (0.62, 0.58), (0.66, 0.62), (0.62, 0.66), (0.57, 0.60), (0.54, 0.30), (0, 0.30)], m)
    for z in (-0.30, 0.18):
        torus((0, 0, z), 0.56 + 0.075 * z, 0.025, m)
    lathe([(0, 0.42), (0.58, 0.42)], mat((0.03, 0.28, 0.50), 0.03, clear=1.0, glow=0.10))
    tube([(0.58, 0, 0.42), (0.98, 0, 0.40), (1.0, 0, -0.10), (0.56, 0, -0.32)], 0.055, m)


def bottle(liquid, glow):
    glass = mat(liquid, 0.05, clear=1.0, through=0.35, glow=glow)
    lathe([(0, -0.82), (0.44, -0.82), (0.56, -0.72), (0.58, -0.30), (0.50, 0.02), (0.24, 0.26), (0.19, 0.36), (0.19, 0.60)], glass)
    lathe([(0.19, 0.58), (0.26, 0.60), (0.26, 0.68), (0.19, 0.70), (0.0, 0.70)], mat((0.70, 0.80, 0.80), 0.08, clear=1.0))
    rod((0, 0, 0.62), (0, 0, 0.94), 0.165, mat((0.52, 0.30, 0.13), 0.9, second=((0.30, 0.15, 0.06), 14, 0.5)), 0.19)
    sheet(lambda u, v: [0.595 * np.sin((u - 0.5) * 1.7), -0.595 * np.cos((u - 0.5) * 1.7), -0.66 + 0.46 * v], mat(PAPER, 0.85, second=((0.50, 0.34, 0.17), 4, 0.60)), 0.012)
    twisted(ring((0, 0, 0.42), 0.21), 0.03, rope_())


def mark(shape, m):
    """On the label of a bottle."""
    for a, b, r in shape:
        ball_at = lambda p: (p[0], -math.sqrt(0.62**2 - p[0] ** 2), p[1])
        rod(ball_at(a), ball_at(b), r, m, edge=0)


def s_antidote():
    bottle((0.10, 0.52, 0.06), 0.10)
    mark([((-0.13, -0.43), (0.13, -0.43), 0.035), ((0, -0.56), (0, -0.30), 0.035)], mat((0.05, 0.25, 0.03), 0.6))


def s_tonic():
    bottle((0.22, 0.08, 0.66), 0.14)
    mark([((-0.12, -0.36), (0, -0.54), 0.03), ((0, -0.54), (0.12, -0.36), 0.03), ((-0.12, -0.36), (0.12, -0.36), 0.03)], mat((0.12, 0.03, 0.32), 0.6))


def s_flare():
    a, b = V((-0.62, 0, -0.80)), V((0.26, 0, 0.28))
    way = (b - a).normalized()
    rod(a, b, 0.17, mat((0.66, 0.03, 0.02), 0.45, second=((0.42, 0.02, 0.015), 5, 0.6)))
    rod(a + way * 0.22, a + way * 0.58, 0.178, mat(PAPER, 0.8), edge=0.004)
    rod(a - way * 0.06, a + way * 0.10, 0.19, iron(DARK_IRON))
    rod(b, b + way * 0.08, 0.11, mat((0.05, 0.03, 0.02), 0.9))
    hot = b + way * 0.18
    ball(hot, 0.16, mat((1.0, 0.75, 0.40), 1, glow=6))
    rng = np.random.default_rng(9)
    for i in range(30):
        d = V((way.x + rng.uniform(-0.9, 0.9), rng.uniform(-0.6, 0.2), way.z + rng.uniform(-0.9, 0.9))).normalized()
        far = rng.uniform(0.30, 0.72)
        tube([hot + d * 0.10, hot + d * far * 0.6, hot + d * far], [0.035, 0.02, 0.002], mat((1.0, 0.22 + 0.4 * rng.random(), 0.04), 1, glow=4))


def pennant(m):
    return sheet(lambda u, v: [0.08 + 1.0 * u, 0.10 * np.sin(u * 7) * u, 0.92 - 0.40 * u + (v - 0.5) * 0.84 * (1 - 0.97 * u) + 0.10 * u - 0.10], m, 0.02)


def s_marker():
    rod((-0.35, 0, -1.05), (-0.33, 0, 1.06), 0.075, wood((0.40, 0.24, 0.11), 1.0))
    rod((-0.33, 0, 1.05), (-0.33, 0, 1.22), 0.075, wood(PALE_WOOD), 0.004, edge=0)
    pennant(mat((0.70, 0.045, 0.03), 0.75, tex="cloth", scale=1.4)).location.x = -0.35
    for z in (0.40, 0.46, 1.0, 0.94):
        twisted(ring((-0.33, 0, z), 0.085), 0.026, rope_())


def arrow(a, b, tip, m_wood, m_vane):
    a, b = V(a), V(b)
    way = (b - a).normalized()
    side = way.cross(V((0, 1, 0)))
    rod(a, b, 0.045, m_wood, edge=0.005)
    base = b - way * 0.03
    ob = lathe([(0, 0), (0.05, 0), (0.17, 0.02), (0.02, 0.44), (0, 0.46)], tip)
    ob.location, ob.rotation_mode, ob.rotation_quaternion = base, "QUATERNION", way.to_track_quat("Z", "Y")
    ob.scale = (1, 0.5, 1)
    for s in (-1, 1):
        p = [a + way * 0.03, a + way * 0.10 + side * 0.17 * s, a + way * 0.42 + side * 0.15 * s, a + way * 0.52]
        mesh = kit.make_object("vane", np.array(p), np.array([(0, 1, 2, 3)], np.int32))
        mesh.modifiers.new("thick", "SOLIDIFY").thickness = 0.02
        put(mesh, m_vane)
    twisted([b - way * 0.10, b - way * 0.02], 0.06, rope_())


def bolts(tip, vane):
    m = wood((0.46, 0.28, 0.13), 1.0)
    arrow((-0.78, 0.0, -0.52), (0.30, 0.0, 0.62), tip, m, vane)
    arrow((-0.36, -0.2, -0.82), (0.66, -0.2, 0.26), tip, m, vane)


def s_bolt():
    bolts(iron((0.55, 0.58, 0.62), 0.25), mat((0.80, 0.76, 0.66), 0.8))


def s_venom_bolt():
    bolts(mat((0.30, 0.75, 0.03), 0.12, clear=1.0, glow=0.5), mat((0.10, 0.20, 0.05), 0.8))


# ---------------------------------------------------------------- gear, ship


def g_compass():
    lathe([(0, -0.16), (0.78, -0.16), (0.88, -0.08), (0.88, 0.10), (0.82, 0.16), (0.74, 0.12), (0.74, 0.06), (0, 0.06)], brass())
    lathe([(0, 0.07), (0.74, 0.07)], mat((0.80, 0.70, 0.50), 0.6, second=((0.58, 0.42, 0.22), 3, 0.58)))
    dark = mat((0.06, 0.035, 0.02), 0.6)
    for i in range(16):
        a, long = i / 16 * TAU, 0.17 if i % 4 == 0 else 0.08
        box((math.cos(a) * (0.70 - long / 2), math.sin(a) * (0.70 - long / 2), 0.075), (long, 0.03, 0.01), dark, (0, 0, math.degrees(a)), 0.002)
    for sign, color in ((1, RED), (-1, (0.10, 0.12, 0.16))):
        w = V((math.cos(0.9), math.sin(0.9), 0)) * sign
        s = V((-w.y, w.x, 0)) * 0.10
        z = V((0, 0, 0.12))
        ob = kit.make_object("needle", np.array([w * 0.56 + z, s + z, -s + z, z + V((0, 0, 0.05))]), np.array([(0, 1, 3), (0, 3, 2), (0, 2, 1)], np.int32))
        put(ob, mat(color, 0.3, 0.3), False)
    ball((0, 0, 0.14), (0.065, 0.065, 0.05), brass())
    torus((0, 1.04, 0), 0.17, 0.045, brass())


def scroll(shade=1.0):
    m = mat(tuple(c * shade for c in PAPER), 0.85, second=((0.52, 0.35, 0.16), 2.2, 0.58))

    def shape(u, v):
        x = (u - 0.5) * 2.0
        roll = np.clip((np.abs(x) - 0.74) / 0.26, 0, 1) * 5.2
        far = 0.74 + 0.15 * np.sin(roll)
        return [np.where(np.abs(x) < 0.74, x, np.sign(x) * far), (v - 0.5) * 1.45 + 0.02 * np.sin(u * 30), np.where(np.abs(x) < 0.74, 0.03 * np.sin(x * 3), 0.15 * (1 - np.cos(roll)))]

    sheet(shape, m, 0.012, 90)


def g_chart():
    scroll()
    land = mat((0.24, 0.32, 0.12), 0.9)
    ob = plate([(-0.36, -0.10), (-0.22, 0.22), (0.02, 0.32), (0.24, 0.18), (0.38, -0.04), (0.20, -0.30), (-0.12, -0.34)], 0.004, land, (0, 0.08, 0.045), (0, 0, 0), 0.004, True)
    del ob
    red = mat(RED, 0.6)
    for i in range(6):
        t = i / 5
        ball((-0.52 + 0.68 * t, -0.42 + 0.52 * t + 0.10 * math.sin(t * 6), 0.07), (0.032, 0.032, 0.012), red)
    for s in (45, -45):
        box((0.28, 0.20, 0.075), (0.24, 0.05, 0.015), red, (0, 0, s), 0.005)


def g_water_bag():
    m = leather((0.36, 0.15, 0.055))
    clay([Ball("", (0, 0, -0.22), (0.62, 0.34, 0.58), k=0.2), Cone("", (0.16, 0, 0.2), (0.32, 0, 0.72), 0.25, 0.13, k=0.25)], m, 0.02, lambda p: 0.02 * fbm(p, 3, 4, 2))
    rod((0.30, 0, 0.66), (0.37, 0, 0.86), 0.16, brass(), 0.14)
    rod((0.37, 0, 0.86), (0.42, 0, 1.02), 0.11, wood(DARK_WOOD))
    tube([(0.40, 0, 0.70), (-0.10, 0.05, 1.12), (-0.62, 0.05, 0.62), (-0.60, 0, -0.10)], 0.035, mat((0.13, 0.05, 0.02), 0.6))
    stitch = mat((0.72, 0.52, 0.28), 0.8)
    for i in range(11):
        a = -0.35 - i * 0.24
        x, z = math.cos(a) * 0.50, -0.22 + math.sin(a) * 0.46
        tube([(x * 1.0, -0.20, z), (x * 1.0 + 0.05, -0.215, z + 0.05)], 0.018, stitch)


def g_crowbar():
    m = mat((0.10, 0.10, 0.11), 0.35, 0.85, tex="metal", scale=0.9, second=((0.36, 0.12, 0.05), 3, 0.62))
    tube([(-0.72, 0, -0.98), (-0.62, 0, -0.80), (-0.10, 0, 0.05), (0.32, 0, 0.72), (0.52, 0, 0.98), (0.82, 0, 0.98), (0.92, 0, 0.66)], [0.05, 0.09, 0.09, 0.09, 0.09, 0.085, 0.03], m)
    rod((-0.42, 0, -0.46), (-0.18, 0, -0.08), 0.118, mat(RED, 0.5, tex="cloth", scale=2), edge=0.02)


def g_climbing_rope():
    m = rope_((0.62, 0.40, 0.16))
    twisted(coil((-0.12, 0, -0.22), 0.60, 0.085, 5, m, (72, 0, 0)), 0.085, m)
    steel = iron((0.58, 0.60, 0.64), 0.2)
    twisted([(0.36, -0.42, -0.05), (0.52, -0.38, 0.35), (0.50, -0.30, 0.62)], 0.08, m)
    torus((0.50, -0.30, 0.72), 0.10, 0.04, steel, (90, 0, 0))
    rod((0.50, -0.30, 0.80), (0.50, -0.30, 1.05), 0.055, steel)
    for a in (0, 120, 240):
        c, s = math.cos(math.radians(a + 20)), math.sin(math.radians(a + 20))
        tube([(0.50, -0.30, 1.0), (0.50 + 0.18 * c, -0.30 + 0.18 * s, 1.18), (0.50 + 0.38 * c, -0.30 + 0.38 * s, 1.04), (0.50 + 0.38 * c, -0.30 + 0.38 * s, 0.80)], [0.05, 0.05, 0.045, 0.006], steel)


def g_warm_coat():
    m = leather((0.34, 0.15, 0.06))
    clay([Cone("", (0, 0, 0.45), (0, 0, -0.60), 0.36, 0.50, k=0.15), Cone("", (0.32, 0, 0.55), (0.82, -0.05, -0.30), 0.21, 0.17, k=0.12), Cone("", (-0.32, 0, 0.55), (-0.82, -0.05, -0.30), 0.21, 0.17, k=0.12), Box("", (0, 0, -1.10), (0.9, 0.9, 0.28), k=0.02, cut=True), Ball("", (0, -0.05, 0.92), (0.22, 0.30, 0.25), k=0.05, cut=True)], m, 0.02, lambda p: 0.03 * fbm(p, 2.6, 4, 8))
    fur = mat((0.80, 0.70, 0.54), 0.95, second=((0.56, 0.42, 0.26), 6, 0.55))
    fuzz = lambda p: 0.06 * noise(p, 9, 3) + 0.03 * noise(p, 22, 4)
    clay([Cone("", a, b, 0.10, 0.10, k=0.06) for a, b in zip(ring((0, 0, 0.72), 0.32, (12, 0, 0), 11), ring((0, 0, 0.72), 0.32, (12, 0, 0), 11)[1:])], fur, 0.018, fuzz)
    clay([Cone("", (0, -0.38, 0.52), (0, -0.52, -0.76), 0.075, 0.075)], fur, 0.018, fuzz)
    for x in (-0.80, 0.80):
        clay([Ball("", (x * 1.03, -0.05, -0.36), (0.21, 0.21, 0.10), (0, 25 * (-1 if x > 0 else 1), 0))], fur, 0.018, fuzz)
    for z in (0.22, -0.10, -0.42):
        ball((0.17, -0.46 - 0.05 * (0.2 - z), z), (0.05, 0.035, 0.05), brass())


def u_plating():
    dark = iron(DARK_IRON)
    for i in range(3):
        m = mat((0.36, 0.40, 0.46), 0.32, 0.9, tex="metal", scale=0.6, second=((0.30, 0.13, 0.06), 2.2, 0.66))
        z = 0.56 - 0.54 * i
        box((0.04 * (i - 1), -0.05 * i, z), (1.75, 0.10, 0.62), m, (-9, 0, 0), 0.025)
        for x in (-0.74, -0.25, 0.25, 0.74):
            ball((x + 0.04 * (i - 1), -0.05 * i - 0.10, z + 0.16), (0.06, 0.05, 0.06), dark)


def u_windlass():
    m = wood((0.34, 0.18, 0.08), 1.0)
    rod((-0.72, 0, 0), (0.72, 0, 0), 0.26, m)
    for x in (-0.78, 0.78):
        box((x, 0, -0.12), (0.18, 0.62, 1.05), wood(DARK_WOOD, 1.0))
        rod((x * 1.10, 0, 0), (x * 1.24, 0, 0), 0.12, iron(DARK_IRON))
    path = []
    for i in range(180):
        a = i / 180 * TAU * 5.5
        path.append((-0.42 + 0.84 * i / 180, math.cos(a) * 0.32, math.sin(a) * 0.32))
    twisted(path + [(0.44, -0.40, -0.40), (0.46, -0.50, -0.80)], 0.072, rope_())
    for a in (0, 90):
        c, s = math.cos(math.radians(a + 25)), math.sin(math.radians(a + 25))
        rod((-1.02, c * 0.55, s * 0.55), (-1.02, -c * 0.55, -s * 0.55), 0.05, wood(PALE_WOOD))


def p_rudder():
    m = wood((0.40, 0.19, 0.07), 1.2)
    torus((0, 0, 0), 0.66, 0.085, m, (90, 0, 0))
    torus((0, -0.06, 0), 0.66, 0.035, brass(), (90, 0, 0))
    for i in range(8):
        a = i / 8 * TAU
        d = V((math.cos(a), 0, math.sin(a)))
        rod(d * 0.12, d * 0.72, 0.045, m)
        tube([d * 0.72, d * 0.82, d * 0.92, d * 1.02, d * 1.06], [0.035, 0.06, 0.07, 0.055, 0.03], m)
    rod((0, -0.13, 0), (0, 0.13, 0), 0.20, m)
    rod((0, -0.17, 0), (0, -0.10, 0), 0.12, brass())
    ball((0, -0.18, 0), (0.06, 0.05, 0.06), brass())


def sail(x, y, wide, low, high, m, puff=0.32):
    return sheet(lambda u, v: [x + (u - 0.5) * wide * (1.0 - 0.16 * v), y - puff * np.sin(PI * np.clip(v * 0.9 + 0.1, 0, 1)) * np.sin(PI * (0.1 + 0.8 * u)) - 0.02, low + (high - low) * v + 0.05 * np.sin(PI * u) * (1 - v)], m, 0.015)


def p_sail():
    m = wood((0.34, 0.18, 0.08), 1.0)
    rod((0, 0, -1.12), (0, 0, 1.15), 0.075, m, 0.05)
    cream = cloth((0.82, 0.72, 0.52), 0.9)
    for low, high, wide in ((-0.78, 0.14, 1.75), (0.24, 0.90, 1.35)):
        sail(0, -0.08, wide, low, high, cream)
        rod((-wide * 0.47, -0.08, high + 0.03), (wide * 0.47, -0.08, high + 0.03), 0.05, m)
    for x in (-1, 1):
        twisted([(x * 0.80, -0.10, -0.76), (x * 0.30, 0, -1.05), (0, 0, -1.08)], 0.022, rope_())


def p_engine():
    m, dark = iron((0.36, 0.40, 0.44)), iron(DARK_IRON)
    box((0, 0.05, -0.30), (1.25, 0.85, 0.62), mat((0.10, 0.20, 0.20), 0.4, 0.6, tex="metal", scale=0.7, second=((0.30, 0.12, 0.05), 2.4, 0.62)), edge=0.05)
    box((0, 0.05, -0.66), (1.45, 0.98, 0.12), dark)
    for x in (-0.40, 0.0, 0.40):
        rod((x, 0.10, 0.0), (x, 0.10, 0.44), 0.17, m)
        for z in (0.10, 0.20, 0.30):
            rod((x, 0.10, z), (x, 0.10, z + 0.035), 0.21, dark, edge=0.008)
        rod((x, 0.10, 0.44), (x, 0.10, 0.54), 0.07, brass(), sides=6)
    teeth, hole = [], [(math.cos(-a) * 0.13, math.sin(-a) * 0.13) for a in np.linspace(0, TAU, 24, endpoint=False)]
    for i in range(56):
        a, r = i / 56 * TAU, 0.47 if i % 4 < 2 else 0.38
        teeth.append((math.cos(a) * r, math.sin(a) * r))
    plate([teeth, hole], 0.12, brass(), (-0.26, -0.50, -0.30), edge=0.012)
    small = [(x * 0.55, y * 0.55) for x, y in teeth]
    plate(small, 0.12, m, (0.40, -0.50, -0.10), edge=0.012)
    tube([(0.62, 0.2, -0.2), (0.88, 0.2, -0.1), (0.88, 0.2, 0.5), (0.88, 0.2, 0.82)], 0.09, mat((0.40, 0.17, 0.08), 0.6, 0.6, tex="metal", scale=1))


# ---------------------------------------------------------------- signs


def i_heart():
    clay([Ball("", (0.36, 0, 0.26), (0.46, 0.34, 0.44), (0, 0, 0), k=0.10), Ball("", (-0.36, 0, 0.26), (0.46, 0.34, 0.44), k=0.10), Cone("", (0.27, 0, 0.12), (0, 0, -0.72), 0.44, 0.06, k=0.12), Cone("", (-0.27, 0, 0.12), (0, 0, -0.72), 0.44, 0.06, k=0.12)], mat((0.78, 0.02, 0.025), 0.16, clear=1.0, glow=0.12), 0.02)


def i_stamina():
    plate([(0.18, 1.0), (-0.52, -0.10), (-0.06, -0.10), (-0.22, -1.0), (0.54, 0.18), (0.06, 0.18)], 0.20, mat((1.0, 0.58, 0.03), 0.22, 0.2, clear=0.8, glow=0.25), edge=0.05)


def drop(x, z, size, m):
    clay([Ball("", (x, 0, z), 0.52 * size, k=0.25 * size), Cone("", (x, 0, z + 0.25 * size), (x, 0, z + 1.12 * size), 0.38 * size, 0.02 * size, k=0.25 * size)], m, 0.02 * size)


def i_thirst():
    drop(0, -0.35, 1.25, mat((0.03, 0.35, 0.85), 0.06, clear=1.0, glow=0.22))


def i_bleeding():
    m = mat((0.72, 0.01, 0.015), 0.08, clear=1.0, glow=0.14)
    drop(-0.28, -0.20, 1.10, m)
    drop(0.52, -0.55, 0.62, m)


def i_breath():
    m = mat((0.10, 0.52, 0.85), 0.04, clear=1.0, through=0.35, glow=0.30)
    white = mat((1, 1, 1), 0.3, glow=1.5)
    for x, z, r in ((-0.22, -0.28, 0.56), (0.52, 0.34, 0.34), (-0.18, 0.72, 0.21)):
        ball((x, 0, z), r, m)
        ball((x - r * 0.36, -r * 0.80, z + r * 0.40), r * 0.12, white)


def i_warmth():
    flame((0, 0, -0.9), 1.75)


def i_cold():
    m = mat((0.42, 0.78, 1.0), 0.10, clear=1.0, glow=0.35)
    for i in range(6):
        d = V((math.cos(i * PI / 3 + PI / 6), 0, math.sin(i * PI / 3 + PI / 6)))
        rod((0, 0, 0), d * 1.0, 0.065, m)
        ball(d, 0.085, m)
        for far, long in ((0.42, 0.24), (0.68, 0.24)):
            for s in (-1, 1):
                w = Matrix.Rotation(s * PI / 3.4, 3, "Y") @ d
                rod(d * far, d * far + w * long, 0.045, m)
    ball((0, 0, 0), 0.13, m)


def i_warning():
    tri = [(0.0, 0.95), (-1.0, -0.78), (1.0, -0.78)]
    curve = plate(tri, 0.14, mat((1.0, 0.56, 0.02), 0.28, 0.1, clear=0.6, glow=0.2), edge=0.13)
    del curve
    dark = mat((0.05, 0.03, 0.02), 0.5)
    tube([(0, -0.24, 0.42), (0, -0.24, 0.1), (0, -0.24, -0.22)], [0.13, 0.11, 0.07], dark)
    ball((0, -0.22, -0.50), (0.115, 0.08, 0.115), dark)


def i_ship():
    m = wood((0.36, 0.18, 0.075), 1.2)

    def hull(u, v):
        x = (u - 0.5) * 2.3
        half = 0.36 * np.clip(1 - np.abs(2 * u - 1) ** 2.6, 0, 1) ** 0.6
        a = (v - 0.5) * PI
        rise = 0.30 * np.abs(2 * u - 1) ** 2.4
        return [x * (1 - 0.10 * np.cos(a)), half * np.sin(a), -0.32 + rise - 0.42 * np.cos(a) * (1 - 0.35 * np.abs(2 * u - 1) ** 2)]

    sheet(hull, m, 0.05, 60)
    rod((0.05, 0, -0.60), (0.05, 0, 1.15), 0.045, wood(DARK_WOOD))
    cream = cloth((0.88, 0.78, 0.58), 0.9)
    sheet(lambda u, v: [0.12 + 0.86 * u * (1 - v), -0.20 * np.sin(PI * u) * (1 - v), -0.22 + 1.24 * v], cream, 0.015)
    sheet(lambda u, v: [-0.04 - 0.82 * u * (1 - v), -0.16 * np.sin(PI * u) * (1 - v), -0.22 + 1.02 * v], cream, 0.015)


def i_hunger():
    m = mat((0.52, 0.17, 0.03), 0.22, clear=1.0, second=((0.26, 0.07, 0.015), 2.6, 0.55))
    clay([Ball("", (-0.22, 0, 0.24), (0.60, 0.48, 0.54), (0, 45, 0), k=0.2), Cone("", (0.0, 0, 0.0), (0.42, 0, -0.42), 0.32, 0.12, k=0.25)], m, 0.02, lambda p: 0.018 * fbm(p, 3, 3, 5))
    clay([Cone("", (0.32, 0, -0.32), (0.74, 0, -0.74), 0.085, 0.085, k=0.05), Ball("", (0.86, 0, -0.70), 0.135, k=0.06), Ball("", (0.70, 0, -0.86), 0.135, k=0.06)], bone(), 0.014)


def i_mind():
    m = mat((0.86, 0.30, 0.32), 0.28, clear=0.7, glow=0.06)

    def folds(p):
        q = p + 0.10 * np.stack([noise(p, 4, 1), noise(p, 4, 2), noise(p, 4, 3)], -1)
        wave = np.abs(noise(q, 5.2, 7))
        gap = np.exp(-((p[:, 0] / 0.045) ** 2))
        return 0.115 * step(0.0, 0.22, wave) - 0.10 - 0.09 * gap

    clay([Ball("", (0.30, 0, 0.12), (0.58, 0.62, 0.72), (0, 6, 0), k=0.05), Ball("", (-0.30, 0, 0.12), (0.58, 0.62, 0.72), (0, -6, 0), k=0.05), Ball("", (0, 0.10, -0.52), (0.46, 0.38, 0.28), k=0.05)], m, 0.014, folds)


def i_poison():
    m = mat((0.42, 0.72, 0.06), 0.30, clear=0.6, glow=0.10)
    dark = [Ball("", (0.27, -0.50, 0.12), (0.20, 0.30, 0.19), k=0.04, cut=True), Ball("", (-0.27, -0.50, 0.12), (0.20, 0.30, 0.19), k=0.04, cut=True), Cone("", (0, -0.62, -0.16), (0, -0.62, -0.06), 0.10, 0.03, k=0.02, cut=True)]
    teeth = [Box("", (x, -0.50, -0.80), (0.018, 0.30, 0.20), round=0.01, k=0.02, cut=True) for x in (-0.24, -0.08, 0.08, 0.24)]
    clay([Ball("", (0, 0, 0.28), (0.76, 0.66, 0.66), k=0.1), Box("", (0, -0.16, -0.52), (0.40, 0.40, 0.30), round=0.12, k=0.18)] + dark + teeth, m, 0.018)
    ball((0, 0.1, 0.1), 0.45, mat((0.03, 0.07, 0.01), 0.8))


def i_note():
    m = mat((0.84, 0.70, 0.46), 0.85, second=((0.60, 0.42, 0.20), 2.4, 0.58))
    sheet(lambda u, v: [(u - 0.5) * 1.35, 0.10 * np.sin(v * 4 + u) - 0.25 * np.clip(u + (1 - v) - 1.55, 0, 1), (v - 0.5) * 1.8], m, 0.012)
    ink = mat((0.10, 0.055, 0.03), 0.8)
    for i, long in enumerate((0.9, 0.98, 0.84, 0.95, 0.55)):
        z = 0.52 - 0.26 * i
        v = z / 1.8 + 0.5
        tube([(-0.48 + long * t, 0.10 * math.sin(v * 4 + t * 0.7) - 0.035, z + 0.014 * math.sin(t * 40)) for t in np.linspace(0, 1, 26)], 0.026, ink)
    ball((0.40, -0.02, -0.66), (0.17, 0.05, 0.17), mat((0.55, 0.02, 0.02), 0.25, clear=0.5))


# ---------------------------------------------------------------- the list


def building(kind, turn=0, fire=None):
    def make():
        from_fbx("buildings/" + kind, turn)
        for at, size in fire or ():
            flame(at, size)

    return make


def thicker(by, light):
    """For things so thin that they vanish at the size of a slot: every side moves out, and the color
    gets lighter."""
    for ob in [o for o in bpy.context.scene.objects if o.type == "MESH" and o.data.uv_layers]:
        size = ob.matrix_world.median_scale
        normals = [v.normal.copy() for v in ob.data.vertices]
        for v, n in zip(ob.data.vertices, normals):
            v.co += n * by / size
        for m in ob.data.materials:
            nodes, links = m.node_tree.nodes, m.node_tree.links
            color = nodes["Principled BSDF"].inputs["Base Color"]
            if color.links:
                source, gain = color.links[0].from_socket, nodes.new("ShaderNodeVectorMath")
                gain.operation, gain.inputs[1].default_value = "SCALE", (1, 1, 1)
                gain.inputs["Scale"].default_value = light
                links.new(source, gain.inputs[0])
                links.new(gain.outputs[0], color)


def arrow():
    import_tool("arrow", (50, 0, 0))
    thicker(0.007, 2.2)


def held(name, turn=(0, 38, 0)):
    return lambda: import_tool(name, turn)


def crossbow():
    ob = from_fbx("items/crossbow")
    ob.rotation_euler = [math.radians(a) for a in (52, 0, -38)]


def torch(color, core):
    def make():
        ob = from_fbx("items/torch")
        ob.rotation_euler = (0, math.radians(16), 0)
        flame((0.085, 0, 0.30), 0.42, color, core)

    return make


# Name: how it is made, and where the camera stands: degrees to the side and up.
CORNER, FRONT, SIGN = (32, 28), (12, 14), (0, 4)
ALL = {}
for name, make in list(globals().items()):
    kinds = {"r_": CORNER, "s_": FRONT, "g_": FRONT, "u_": (24, 18), "p_": (20, 14), "i_": SIGN}
    if callable(make) and name[:2] in kinds:
        ALL[name[2:]] = (make, kinds[name[:2]])
for name in ("fiber", "resin", "bone", "venom_gland", "phosphor_gland", "nails", "meat", "herb", "pulley"):
    ALL[name] = (ALL[name][0], (14, 12))
ALL["compass"], ALL["chart"] = (g_compass, (18, 52)), (g_chart, (14, 48))
ALL["meal"], ALL["water"] = (s_meal, (10, 36)), (s_water, (20, 26))
ALL["ship"], ALL["note"] = (i_ship, (16, 14)), (i_note, (14, 6))
for name in art.TOOLS:
    ALL[name] = (held(name, (0, 45, 0) if "spear" in name else (0, 32, 0)), (180, 6))
for name in ("knife", "club", "machete", "cutlass"):
    ALL[name] = (held(name, (0, 32, 0)), (180, 6))
# These lie in the plane that the others are thin in.
def bow():
    import_tool("bow", (32, 0, 0))
    thicker(0.014, 2.4)
    m = mat((0.62, 0.58, 0.50), 0.8)
    a = math.radians(32)
    ends = [(0, math.cos(a) * -0.181 - math.sin(a) * z, math.sin(a) * -0.181 + math.cos(a) * z) for z in (-0.603, 0.603)]
    rod(ends[0], ends[1], 0.009, m)


ALL["bow"], ALL["arrow"] = (bow, (90, 6)), (arrow, (90, 6))
ALL["crossbow"] = (crossbow, (0, 10))
ALL["torch"] = (torch((1.0, 0.20, 0.02), (1.0, 0.50, 0.04)), (0, 6))
ALL["phosphor_torch"] = (torch((0.02, 0.75, 0.50), (0.25, 1.0, 0.75)), (0, 6))
for kind, turn, fire in [
    ("Fence", 0, None), ("SpikeTrap", 0, None), ("Torch", 0, [((0, 0, 1.52), 0.85)]), ("Campfire", 0, [((0, 0, 0.18), 1.25)]),
    ("Bench", 0, None), ("Forge", 0, [((0, -0.66, 0.24), 0.42)]), ("CartographyTable", 0, None), ("ThornFence", 0, None),
    ("Tripwire", 0, None), ("SteelTrap", 0, None), ("PitchMoat", 0, [((-0.4, 0.2, 0.05), 0.95), ((0.45, 0.1, 0.05), 1.15), ((0, -0.45, 0.05), 0.8)]),
    ("NoiseAlarm", 0, None), ("Bait", 0, None), ("Tent", 0, None), ("Hammock", 0, None), ("Generator", 0, None), ("Spotlight", 0, None),
    ("Foundation", 0, None), ("Floor", 0, None), ("Wall", 0, None), ("WindowWall", 180, None), ("StoneWall", 0, None), ("HalfWall", 0, None),
    ("Doorway", 0, None), ("Door", 180, None), ("Stairs", 0, None), ("Roof", 0, None), ("Gable", 0, None), ("Pillar", 0, None), ("Bed", 0, None),
]:
    # Their front is what looks at the player.
    ALL["building_" + blocks.snake(kind)] = (building(blocks.snake(kind), turn, fire), (30, 24))


# ---------------------------------------------------------------- the studio


def light(at, power, size, color):
    data = bpy.data.lights.new("light", "AREA")
    data.energy, data.size, data.color = power, size, color
    ob = bpy.data.objects.new("light", data)
    ob.location, ob.rotation_euler = at, (-V(at)).to_track_quat("-Z", "Y").to_euler()
    bpy.context.scene.collection.objects.link(ob)


def shoot(name, view):
    """Centers what is there, fits it into the frame, and takes the picture."""
    scene = bpy.context.scene
    bpy.context.view_layer.update()
    side, up = (math.radians(a) for a in view)
    way = V((math.sin(side) * math.cos(up), -math.cos(side) * math.cos(up), math.sin(up)))
    turn = way.to_track_quat("Z", "Y")
    graph = bpy.context.evaluated_depsgraph_get()
    seen = []
    for ob in [o for o in scene.objects if o.type in ("MESH", "CURVE")]:
        solid = ob.evaluated_get(graph)
        mesh = solid.to_mesh()
        co = np.empty(len(mesh.vertices) * 3, np.float32)
        mesh.vertices.foreach_get("co", co)
        world = np.array(solid.matrix_world)
        seen.append(co.reshape(-1, 3) @ world[:3, :3].T + world[:3, 3])
        solid.to_mesh_clear()
    seen = np.concatenate(seen) @ np.array(turn.to_matrix())
    low, high = seen.min(0), seen.max(0)
    size = float(max(high[:2] - low[:2]))
    center = (low + high) / 2
    if name.endswith("spear"):
        # Only the upper part of the long shaft, or the head would be tiny.
        size *= 0.50
        center[:2] = (low[0] + size / 2, high[1] - size / 2)
    middle = turn @ V(center.tolist())
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    camera.data.type, camera.data.ortho_scale = "ORTHO", size * 1.07
    camera.data.clip_end = 1000
    camera.location, camera.rotation_mode, camera.rotation_quaternion = middle + way * size * 6, "QUATERNION", turn
    scene.collection.objects.link(camera)
    scene.camera = camera
    # The same light on everything, however large it is: warm from the upper left, cold from behind.
    for (x, y, z), power, wide, color in [
        ((-1.5, 1.7, 2.2), 62, 1.1, (1.0, 0.93, 0.82)),
        ((2.3, 0.5, 1.2), 20, 1.8, (0.72, 0.84, 1.0)),
        ((1.5, 1.6, -2.0), 85, 0.9, (0.55, 0.78, 1.0)),
        ((-1.9, -0.4, -1.7), 45, 0.9, (1.0, 0.72, 0.42)),
    ]:
        at = turn @ V((x, y, z)) * size
        light(at, power * size * size, wide * size, color)
    for ob in scene.objects:
        if ob.type == "LIGHT":
            ob.location += middle
    scene.world = bpy.data.worlds.new("world")
    scene.world.use_nodes = True
    scene.world.node_tree.nodes["Background"].inputs[0].default_value = (0.30, 0.34, 0.40, 1)
    render = scene.render
    render.film_transparent, render.resolution_x, render.resolution_y = True, SIZE, SIZE
    render.image_settings.file_format, render.image_settings.color_mode = "PNG", "RGBA"
    scene.view_settings.view_transform, scene.view_settings.look = "Khronos PBR Neutral", "None"
    scene.cycles.samples, scene.cycles.use_denoising = 72, True
    render.filepath = os.path.join(OUT, name + ".png")
    bpy.ops.render.render(write_still=True)


if __name__ == "__main__":
    os.makedirs(OUT, exist_ok=True)
    for name in art.wanted(ALL):
        make, view = ALL[name]
        kit.reset()
        make()
        shoot(name, view)
        print(f"  icon {name}", flush=True)

"""Models that other people made, from the GLB files of sketchfab.com:
`blender --background --python tools/blender/sketchfab.py -- <folder> name ...`.

Looks for `<folder>/<name>/*.glb`, lays the model out as arms.py does (the handle along +Z and
gripped at the origin, blades to -X, the player looks along +Y), and writes FBX and PNG files to
art/, over whatever was changed there by hand. `cook.py -- skins name ...` brings them into the
game. Who made them and under which license is in art/README.md.
"""

import glob
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bmesh
import bpy
import numpy as np
from mathutils import Matrix

import art
import kit

SIZE = 512
MOST = 4000
# As on the pictures of arms.py: darker than this starts to glow in the sun.
SMOOTHEST = 0.17


def frame(up, edge):
    """Turns the direction `up` to +Z and the side `edge` to -X."""
    z = np.array(up, float) / np.linalg.norm(up)
    x = -np.array(edge, float)
    x -= z * (x @ z)
    x /= np.linalg.norm(x)
    return np.array([x, np.cross(z, x), z])


def tilted(degrees, along, over):
    """`along`, turned towards `over`."""
    a = math.radians(degrees)
    return np.array(along, float) * math.cos(a) + np.array(over, float) * math.sin(a)


X, Y, Z = np.eye(3)
# turn: the axes of the game's layout in those of the file; grip: what comes to the origin, in the
# file; length: metres of the longest side; metal: how much lighter metal gets, because the game
# has no reflections that would do it; skin: how finely loose pieces are wrapped in one surface;
# tint: what the color is multiplied with.
MODELS = {
    "knife": dict(turn=frame(tilted(8, X, Z), -Z), grip=(0.157, -0.1625, -2.32), length=0.31, metal=1.6),
    "club": dict(turn=np.array([X, Y, Z]), grip=(-7.2, -1.0, 33.0), length=0.74, metal=1.0, tint=(0.62, 0.50, 0.38)),
    "machete": dict(turn=frame(tilted(4, Y, Z), -Z), grip=(0, -0.653, 0.103), length=0.54, metal=1.4),
    "cutlass": dict(turn=frame((0.469, 0, -0.883), (-0.883, 0, -0.469)), grip=(-0.198, 0, 0.283), length=0.80, metal=1.3),
    "bow": dict(turn=np.array([Y, -X, Z]), grip=(-0.074, 0, 0), length=1.40, metal=1.0, tint=(2.3, 2.0, 1.6)),
    "arrow": dict(turn=None, grip=None, length=0.78, metal=1.3, tint=(1.9, 1.7, 1.45)),
    "barrel": dict(turn=np.array([X, Y, Z]), grip=None, length=0.62, metal=1.0, skin=0.005),
    "chest": dict(turn=np.array([X, Y, Z]), grip=None, length=0.66, metal=1.0),
}


def points(mesh):
    out = np.empty(len(mesh.vertices) * 3, np.float32)
    mesh.vertices.foreach_get("co", out)
    return out.reshape(-1, 3).astype(float)


def joined(path):
    """All meshes of the file as one, in metres of the scene."""
    kit.reset()
    bpy.ops.import_scene.gltf(filepath=path, merge_vertices=True)
    bpy.context.view_layer.update()
    meshes = [o for o in bpy.context.scene.objects if o.type == "MESH"]
    images = pictures(meshes)
    for o in meshes:
        place = o.matrix_world.copy()
        o.parent = None
        o.data.transform(place)
        o.matrix_world = Matrix()
        while len(o.data.uv_layers) > 1:
            o.data.uv_layers.remove(o.data.uv_layers[-1])
        o.data.uv_layers[0].name = "UVMap"
    bpy.ops.object.select_all(action="DESELECT")
    for o in meshes:
        o.select_set(True)
    bpy.context.view_layer.objects.active = meshes[0]
    if len(meshes) > 1:
        bpy.ops.object.join()
    return bpy.context.view_layer.objects.active, images


def pictures(meshes):
    """Color, roughness with metal, and normals. Several materials lie side by side in the pictures,
    and the UV maps are moved to their part."""
    materials = sorted({m for o in meshes for m in o.data.materials}, key=lambda m: m.name)
    sets = [stored(m) for m in materials]
    if len(sets) == 1:
        return sets[0]
    for o in meshes:
        assert len(o.data.materials) == 1
        layer = o.data.uv_layers[0].data
        uv = np.empty(len(layer) * 2, np.float32)
        layer.foreach_get("uv", uv)
        uv = np.clip(uv.reshape(-1, 2), 0.002, 0.998)
        uv[:, 0] = (uv[:, 0] + materials.index(o.data.materials[0])) / len(sets)
        layer.foreach_set("uv", uv.ravel())
    size = max(max(p.shape) for s in sets for p in s)
    large = lambda p: p.repeat(size // p.shape[0], 0).repeat(size // p.shape[1], 1)
    return tuple(np.concatenate([large(s[k]) for s in sets], 1) for k in range(3))


def stored(material):
    """The three pictures of a material, and plain ones for what it has none of."""
    shader = next(n for n in material.node_tree.nodes if n.type == "BSDF_PRINCIPLED")

    def behind(socket, plain):
        todo = [l.from_node for l in shader.inputs[socket].links]
        while todo:
            node = todo.pop()
            if node.type == "TEX_IMAGE":
                image = node.image
                w, h = image.size
                image.colorspace_settings.name = "Non-Color"
                pixels = np.empty(w * h * 4, np.float32)
                image.pixels.foreach_get(pixels)
                return pixels.reshape(h, w, 4)[::-1, :, :3]
            todo += [l.from_node for i in node.inputs for l in i.links]
        return np.full((256, 256, 3), plain, np.float32)

    return behind("Base Color", (0.5, 0.5, 0.5)), behind("Roughness", (1, 0.9, 0)), behind("Normal", (0.5, 0.5, 1))


def fitted(pixels, low, high):
    """The part between two corners (u, v), averaged to SIZE x SIZE."""
    for axis, (a, b) in enumerate([(1 - high[1], 1 - low[1]), (low[0], high[0])]):
        n = pixels.shape[axis]
        total = np.concatenate([np.zeros_like(pixels.take([0], axis), np.float64), np.cumsum(pixels, axis, np.float64)], axis)
        at = np.linspace(a, b, SIZE + 1) * n
        whole = np.minimum(at.astype(int), n - 1)
        shape = [-1 if i == axis else 1 for i in range(3)]
        part = (at - whole).reshape(shape)
        edge = total.take(whole, axis) * (1 - part) + total.take(whole + 1, axis) * part
        pixels = (np.diff(edge, axis=axis) / (at[1] - at[0])).astype(np.float32)
    return pixels


def without_string(mesh):
    """The game draws the string of the bow, because it moves."""
    bm = bmesh.new()
    bm.from_mesh(mesh)
    todo, loose = set(bm.verts), []
    while todo:
        part, front = set(), [todo.pop()]
        while front:
            v = front.pop()
            part.add(v)
            near = {e.other_vert(v) for e in v.link_edges} & todo
            todo -= near
            front += near
        at = np.array([v.co for v in part])
        wide = np.ptp(at, 0)
        if wide[2] > 1.0 and wide[0] < 0.04:
            loose += part
    assert loose, "no string found"
    bmesh.ops.delete(bm, geom=loose, context="VERTS")
    bm.to_mesh(mesh)
    bm.free()


def rebaked(high, images, reach, skin):
    """A light copy with its own pictures, for models in so many pieces that fewer triangles tear the
    pictures apart."""
    if skin:
        # One closed surface around all the pieces.
        whole = high.copy()
        whole.data = high.data.copy()
        bpy.context.scene.collection.objects.link(whole)
        kit.activate(whole)
        remesh = whole.modifiers.new("skin", "REMESH")
        remesh.mode, remesh.voxel_size = "VOXEL", skin
        bpy.ops.object.modifier_apply(modifier=remesh.name)
        low = kit.lighter(whole, MOST)
        bpy.data.objects.remove(whole)
    else:
        low = kit.lighter(high, MOST)
    seen = bpy.data.materials.new("seen")
    seen.use_nodes = True
    nodes, links = seen.node_tree.nodes, seen.node_tree.links
    nodes.clear()
    out, shine, body = (nodes.new("ShaderNode" + n) for n in ("OutputMaterial", "Emission", "BsdfDiffuse"))
    picture, bump = nodes.new("ShaderNodeTexImage"), nodes.new("ShaderNodeNormalMap")
    links.new(picture.outputs[0], shine.inputs[0])
    links.new(picture.outputs[0], bump.inputs["Color"])
    links.new(bump.outputs[0], body.inputs["Normal"])
    high.data.materials.clear()
    high.data.materials.append(seen)
    target = bpy.data.materials.new("target")
    target.use_nodes = True
    onto = target.node_tree.nodes.new("ShaderNodeTexImage")
    target.node_tree.nodes.active = onto
    low.data.materials.clear()
    low.data.materials.append(target)
    kit.activate(low)
    high.select_set(True)
    bpy.context.scene.cycles.samples = 16
    result = []
    for pixels, kind in zip(images, ("EMIT", "EMIT", "NORMAL")):
        h, w, _ = pixels.shape
        source = bpy.data.images.new("source", w, h, float_buffer=True)
        source.colorspace_settings.name = "Non-Color"
        source.pixels.foreach_set(np.concatenate([pixels, np.ones((h, w, 1), np.float32)], 2)[::-1].astype(np.float32).ravel())
        picture.image = source
        links.new((shine if kind == "EMIT" else body).outputs[0], out.inputs[0])
        onto.image = bpy.data.images.new("onto", SIZE, SIZE, float_buffer=True)
        onto.image.colorspace_settings.name = "Non-Color"
        bpy.ops.object.bake(type=kind, use_selected_to_active=True, cage_extrusion=reach, max_ray_distance=reach * 2.5, margin=12, margin_type="EXTEND", normal_space="TANGENT")
        got = np.empty(SIZE * SIZE * 4, np.float32)
        onto.image.pixels.foreach_get(got)
        result.append(got.reshape(SIZE, SIZE, 4)[::-1, :, :3].copy())
    bpy.data.objects.remove(high)
    return low, result


def convert(name, path):
    how = MODELS[name]
    ob, (color, other, normal) = joined(path)
    mesh = ob.data
    if name == "bow":
        without_string(mesh)
    at = points(mesh)
    turn, grip = how["turn"], how["grip"]
    if name == "arrow":
        # It lies askew in the file, with the feathers up.
        middle = at.mean(0)
        along = np.linalg.svd(at - middle, full_matrices=False)[2][0]
        along = along if along[2] < 0 else -along
        side = np.cross(along, Z) / np.linalg.norm(np.cross(along, Z))
        turn = np.array([side, along, np.cross(side, along)])
        ends = (at - middle) @ along
        axis = at[ends > np.quantile(ends, 0.9)].mean(0)
        grip = axis + along * (ends.min() - (axis - middle) @ along)
    if grip is None:
        grip = np.append((at.min(0) + at.max(0))[:2] / 2, at[:, 2].min())
    at = (at - grip) @ turn.T
    scale = how["length"] / np.ptp(at, 0).max()
    place = np.eye(4)
    place[:3, :3] = turn * scale
    place[:3, 3] = -turn @ np.array(grip) * scale
    mesh.transform(Matrix(place))
    if name == "cutlass":
        # The knob at the end is as large as a fist.
        for v in mesh.vertices:
            v.co.xy *= 1 - 0.45 * min(max((-0.055 - v.co.z) / 0.03, 0), 1)
    if name == "club":
        # Made for a giant: the head would hide half of the screen.
        for v in mesh.vertices:
            v.co.xy *= 1 - 0.56 * min(max((v.co.z - 0.05) / 0.20, 0), 1)
    kit.activate(ob)
    count = sum(len(p.vertices) - 2 for p in mesh.polygons)
    color = art.from_srgb(color).astype(np.float32)
    if count > MOST * 2:
        ob, (color, other, normal) = rebaked(ob, (color, other, normal), 0.012 * how["length"], how.get("skin"))
    mesh = ob.data
    # Pictures that repeat: every triangle goes to the first one.
    uv = np.empty(len(mesh.loops) * 2, np.float32)
    layer = mesh.uv_layers[0]
    layer.data.foreach_get("uv", uv)
    uv = uv.reshape(-1, 2)
    for p in mesh.polygons:
        corners = slice(p.loop_start, p.loop_start + p.loop_total)
        uv[corners] -= np.floor(uv[corners].mean(0))
    over = np.maximum(uv.max(0) - 1, -uv.min(0)).max()
    print(f"    uv {uv.min(0).round(3)} {uv.max(0).round(3)}, {over:.3f} over the edge")
    # Only the part of the pictures that the model uses.
    low = np.clip(uv.min(0) - 0.004, 0, 1)
    high = np.clip(uv.max(0) + 0.004, 0, 1)
    layer.data.foreach_set("uv", np.clip((uv - low) / (high - low), 0, 1).astype(np.float32).ravel())
    color, other, normal = (fitted(p, low, high) for p in (color, other, normal))
    metal = other[..., 2:]
    color = color * (1 + (how["metal"] - 1) * metal) * np.array(how.get("tint", (1, 1, 1)), np.float32)
    normal = normal * 2 - 1
    normal /= np.maximum(np.linalg.norm(normal, axis=2, keepdims=True), 1e-4)
    path = os.path.join(art.TEXTURES, "skins", name)
    art.write_png(f"{path}_color.png", kit.to_srgb(np.clip(color, 0, 1)))
    art.write_png(f"{path}_rough.png", np.clip(other[..., 1:2], SMOOTHEST, 1))
    art.write_png(f"{path}_normal.png", normal * 0.5 + 0.5)
    ob.name = mesh.name = name
    mesh.materials.clear()
    mesh.materials.append(art.look(name, "skins"))
    art.save_fbx(os.path.join(art.folder(name), name + ".fbx"), [ob])
    at = points(mesh)
    print(f"  {name}: {sum(len(p.vertices) - 2 for p in mesh.polygons)} triangles, from {at.min(0).round(3)} to {at.max(0).round(3)}, metal {metal.mean():.2f}", flush=True)


if __name__ == "__main__":
    folder, *names = sys.argv[sys.argv.index("--") + 1 :]
    for name in names:
        (path,) = glob.glob(os.path.join(os.path.abspath(folder), name, "*.glb"))
        convert(name, path)

"""Turns what the game reads into files that any 3D or paint program opens:
`blender --background --python tools/blender/unpack.py -- [name ...]`.

Writes FBX files with their skeletons and movements, and PNG files, to art/. Changes made there
by hand are overwritten. `cook.py` goes the other way.
"""

import json
import os
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np
from mathutils import Matrix, Quaternion, Vector

import animals
import art
import creatures
import kit
from art import F


def blender(points):
    """The other way around as `kit.game`."""
    points = np.asarray(points, F)
    return np.stack([points[..., 0], -points[..., 2], points[..., 1]], -1)


# ---------------------------------------------------------------- textures


def unpack_bc4(words):
    high, low = (words & 255).astype(float), (words >> np.uint64(8) & np.uint64(255)).astype(float)
    code = np.stack([(words >> np.uint64(16 + 3 * i)) & np.uint64(7) for i in range(16)], 1).astype(int)
    # Eight shades if the first is higher; the files never use the other way, except for one shade.
    place = np.where(code == 0, 0, np.where(code == 1, 7, code - 1)) / 7
    return (high[:, None] + (low - high)[:, None] * place) / 255


def unpack_bc1(words):
    def shade(v):
        return np.stack([(v >> 11 & 31) / 31, (v >> 5 & 63) / 63, (v & 31) / 31], -1)

    a, b = (words & np.uint64(0xFFFF)).astype(int), (words >> np.uint64(16) & np.uint64(0xFFFF)).astype(int)
    a, b = shade(a), shade(b)
    shades = np.stack([a, b, (2 * a + b) / 3, (a + 2 * b) / 3], 1)
    code = np.stack([(words >> np.uint64(32 + 2 * i)) & np.uint64(3) for i in range(16)], 1).astype(int)
    return np.take_along_axis(shades, code[..., None], 1)


def whole(blocks, size):
    n, c = size // 4, blocks.shape[-1]
    return blocks.reshape(n, n, 4, 4, c).transpose(0, 2, 1, 3, 4).reshape(size, size, c)


def read_textures(name):
    """The largest pictures: color as stored with roughness or outline, and normals."""
    with open(os.path.join(art.ASSETS, name), "rb") as f:
        data = f.read()
    magic, size, layers, mips = struct.unpack_from("<4sIII", data)
    assert magic == b"TEXS"
    words = np.frombuffer(data, "<u8", offset=16)
    first, second = words[: len(words) // 2], words[len(words) // 2 :]
    stride = sum((size >> m) ** 2 // 16 for m in range(mips)) * 2
    for layer in range(layers):
        part = first[layer * stride :][: size * size // 8].reshape(-1, 2)
        color = np.concatenate([unpack_bc1(part[:, 1]), unpack_bc4(part[:, 0])[..., None]], -1)
        part = second[layer * stride :][: size * size // 8].reshape(-1, 2)
        xy = np.stack([unpack_bc4(part[:, i]) for i in (0, 1)], -1) * 2 - 1
        z = np.sqrt(np.clip(1 - (xy**2).sum(-1, keepdims=True), 0, 1))
        yield whole(color, size), whole(np.concatenate([xy, z], -1) * 0.5 + 0.5, size)


def pictures(folder, name, color, normal, cutout=False):
    path = os.path.join(art.TEXTURES, folder, name)
    if cutout:
        art.write_png(path + "_color.png", color)
    else:
        art.write_png(path + "_color.png", color[..., :3])
        art.write_png(path + "_rough.png", color[..., 3:])
    art.write_png(path + "_normal.png", normal)


def textures():
    for i, (color, normal) in enumerate(read_textures("skins.tex")):
        if i < len(art.WHOLE):
            pictures("skins", art.WHOLE[i], color, normal)
            continue
        half = len(color) // 2
        for cell, name in enumerate(art.QUARTERS[(i - len(art.WHOLE)) * 4 :][:4]):
            part = slice(cell // 2 * half, (cell // 2 + 1) * half), slice(cell % 2 * half, (cell % 2 + 1) * half)
            pictures("skins", name, color[part], normal[part])
    for name, (color, normal) in zip(art.MATERIALS, read_textures("materials.tex")):
        pictures("materials", name, color, normal)
    for name, (color, normal) in zip(art.FOLIAGE, read_textures("foliage.tex")):
        pictures("foliage", name, color, normal, True)


# ---------------------------------------------------------------- figures

VERTEX = np.dtype([("at", "<f4", 3), ("normal", "i1", 4), ("tangent", "i1", 4), ("uv", "<u2", 2), ("joints", "u1", 4), ("weights", "u1", 4)])


class Reader:
    def __init__(self, path):
        with open(path, "rb") as f:
            self.data = f.read()
        self.at = 0

    def take(self, form):
        out = struct.unpack_from("<" + form, self.data, self.at)
        self.at += struct.calcsize("<" + form)
        return out

    def many(self, kind, count):
        kind = np.dtype(kind)
        out = np.frombuffer(self.data, kind, count, self.at)
        self.at += count * kind.itemsize
        return out


def read_model(name):
    """Meshes, joints at rest, and clips as (name, seconds, loops, metres, keys)."""
    r = Reader(os.path.join(art.ASSETS, name + ".model"))
    magic, meshes, bones, clips = r.take("4sIII")
    assert magic == b"MODL"
    parts = []
    for _ in range(meshes):
        vertices, indices = r.take("II")
        parts.append((r.many(VERTEX, vertices), r.many("<u2", indices).reshape(-1, 3)))
        r.at += indices % 2 * 2
    heads = r.many("<f4", bones * 3).reshape(-1, 3)
    moves = []
    for _ in range(clips):
        title, frames, seconds, loops, metres = r.take("12sIfIf")
        keys = r.many("<f4", frames * bones * 7).reshape(frames, bones, 7)
        moves.append((title.rstrip(b"\0").decode(), seconds, loops, metres, keys))
    assert r.at == len(r.data)
    return parts, heads, moves


def smooth(ob, corners, normals):
    """The stored normals instead of the ones that Blender finds."""
    ob.data.normals_split_custom_set([Vector(n).normalized() for n in normals[corners].tolist()])


def joined(rows, index):
    """The mesh with its seams closed. Returns its object data and the vertex of every point."""
    _, first, new = np.unique(np.round(rows["at"] * 2e4).astype(int), axis=0, return_index=True, return_inverse=True)
    return first, new.reshape(-1)[index]


def sound(faces):
    """Which triangles Blender keeps: those with three corners, and only once."""
    first = np.zeros(len(faces), bool)
    first[np.unique(np.sort(faces, 1), axis=0, return_index=True)[1]] = True
    return first & (faces[:, 0] != faces[:, 1]) & (faces[:, 1] != faces[:, 2]) & (faces[:, 0] != faces[:, 2])


def figure(name):
    parts, heads, moves = read_model(name)
    rows, index = parts[0]
    kit.reset()
    bpy.context.scene.render.fps = art.FPS
    first, faces = joined(rows, index)
    fine = sound(faces)
    index, faces = index[fine], faces[fine]
    ob = kit.make_object(name, blender(rows["at"][first]), faces.astype(np.int32))
    corners = index.ravel()
    assert len(ob.data.loops) == len(corners), f"{name}: {len(ob.data.loops)} of {len(corners)} corners"
    uv = rows["uv"] / 65535
    if name in art.QUARTERS:
        cell = art.QUARTERS.index(name) % 4
        uv = uv * 2 - [cell % 2, cell // 2]
    uv = np.stack([uv[:, 0], 1 - uv[:, 1]], -1)
    ob.data.uv_layers.new(name="uv").data.foreach_set("uv", uv[corners].astype(F).ravel())
    smooth(ob, corners, blender(rows["normal"][:, :3] / 127))
    ob.data.materials.append(art.look(name, "skins"))
    objects = [ob]
    if len(heads):
        if name in art.TRIBE:
            import tribe as maker
        else:
            maker = creatures if name in art.CREATURES else animals
        make = getattr(maker, name)
        motions = art.read_json(art.MOTIONS) if os.path.exists(art.MOTIONS) else {}
        motions[name] = {clip: {"loops": bool(loops), "metres": round(metres, 4)} for clip, _, loops, metres, _ in moves}
        with open(art.MOTIONS, "w", encoding="utf-8", newline="\n") as f:
            json.dump(motions, f, indent=2)
            f.write("\n")
        objects.insert(0, rig(name, ob, rows[first], blender(heads), moves, make()["skeleton"]))
    art.save_fbx(os.path.join(art.folder(name), name + ".fbx"), objects)
    print(f"  {name}: {len(faces)} triangles, {len(heads)} bones, {len(moves)} movements", flush=True)


def rig(name, low, rows, heads, moves, skeleton):
    data = bpy.data.armatures.new(name + "_rig")
    ob = bpy.data.objects.new(name + "_rig", data)
    bpy.context.scene.collection.objects.link(ob)
    kit.activate(ob)
    bpy.ops.object.mode_set(mode="EDIT")
    for i, bone in enumerate(skeleton.names):
        new = data.edit_bones.new(bone)
        new.head, new.tail = heads[i].tolist(), (heads[i] + skeleton.tail[i] - skeleton.head[i]).tolist()
        if skeleton.parent[i] >= 0:
            new.parent = data.edit_bones[skeleton.names[skeleton.parent[i]]]
    bpy.ops.object.mode_set(mode="OBJECT")
    for i, bone in enumerate(skeleton.names):
        group = low.vertex_groups.new(name=bone)
        for k in range(4):
            for v in np.nonzero((rows["joints"][:, k] == i) & (rows["weights"][:, k] > 0))[0]:
                group.add([int(v)], float(rows["weights"][v, k]) / 255, "ADD")
    low.parent = ob
    low.modifiers.new("rig", "ARMATURE").object = ob
    rest = [data.bones[n].matrix_local.to_quaternion() for n in skeleton.names]
    ob.animation_data_create()
    for clip, _, _, _, keys in moves:
        action = bpy.data.actions.new(clip)
        action.use_fake_user = True
        ob.animation_data.action = action
        before = {}
        for frame, bones in enumerate(keys):
            turn = [Quaternion((q[3], q[0], -q[2], q[1])) for q in bones[:, :4].astype(float)]
            for i, bone in enumerate(skeleton.names):
                pb, p = ob.pose.bones[bone], skeleton.parent[i]
                pb.rotation_mode = "QUATERNION"
                local = turn[i] if p < 0 else turn[p].inverted() @ turn[i]
                q = rest[i].inverted() @ local @ rest[i]
                # The short way from the last frame.
                if i in before and q.dot(before[i]) < 0:
                    q.negate()
                before[i] = q.copy()
                pb.rotation_quaternion = q
                pb.keyframe_insert("rotation_quaternion", frame=frame)
                if p < 0:
                    pb.location = rest[i].inverted() @ Vector((blender(bones[i, 4:]) - heads[i]).tolist())
                    pb.keyframe_insert("location", frame=frame)
    return ob


# ---------------------------------------------------------------- plants

LEAF = np.dtype([("at", "<f4", 3), ("sway", "<f4"), ("normal", "i1", 4), ("color", "u1", 4), ("look", "<f4", 3)])


def plants(names):
    r = Reader(os.path.join(art.ASSETS, "flora.mesh"))
    magic, count = r.take("4sI")
    assert magic == b"FLOR" and count == 3 * len(art.PLANTS)
    title = {v: k for k, v in art.SURFACES.items()}
    for name in art.PLANTS:
        meshes = []
        for _ in range(3):
            vertices, indices = r.take("II")
            meshes.append((r.many(LEAF, vertices), r.many("<u4", indices).reshape(-1, 3)))
        if name not in names:
            continue
        kit.reset()
        objects = []
        for detail, (rows, index) in enumerate(meshes):
            index = index[sound(index)]
            ob = kit.make_object(f"{name}_LOD{detail}", blender(rows["at"]), index.astype(np.int32))
            assert len(ob.data.loops) == index.size, name
            corners = index.ravel()
            place = np.stack([rows["look"][:, 0], 1 - rows["look"][:, 1]], -1)
            ob.data.uv_layers.new(name="uv").data.foreach_set("uv", place[corners].astype(F).ravel())
            wind = np.ones((len(rows), 4), F)
            wind[:, 0], wind[:, 1], wind[:, 2] = rows["sway"], rows["normal"][:, 3] / 127, 0
            for layer, values in (("tint", rows["color"] / 255), ("wind", wind)):
                colors = ob.data.color_attributes.new(layer, "FLOAT_COLOR", "CORNER")
                colors.data.foreach_set("color", values[corners].astype(F).ravel())
            smooth(ob, corners, blender(rows["normal"][:, :3] / 127))
            layers = rows["look"][index[:, 0], 2].astype(int)
            used = sorted(set(layers.tolist()))
            for layer in used:
                old = bpy.data.materials.get(title[layer])
                if not old:
                    old = art.look(title[layer].removeprefix("leaf_"), "foliage", True) if layer >= 0 else bpy.data.materials.new(title[layer])
                    old.name = title[layer]
                ob.data.materials.append(old)
            ob.data.polygons.foreach_set("material_index", np.array([used.index(k) for k in layers], np.int32))
            objects.append(ob)
        art.save_fbx(os.path.join(art.MODELS, "plants", name + ".fbx"), objects)
        print(f"  {name}: {[len(i) for _, i in meshes]} triangles", flush=True)


if __name__ == "__main__":
    asked = art.wanted(["textures"] + art.FIGURES + art.PLANTS)
    if "textures" in asked:
        textures()
    for name in art.FIGURES:
        if name in asked:
            figure(name)
    plants(asked)

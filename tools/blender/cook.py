"""Turns the FBX and PNG files in art/ into what the game reads:
`blender --background --python tools/blender/cook.py -- [name ...]`.

Names are those of the FBX files, and `skins`, `materials`, `foliage`, `plants` and `props`.
Buildings, items and parts of the ship share one file, so the name of any of them makes all of
them. Without names it makes everything. Build the game afterwards: the files become part of the program.
"""

import os
import re
import struct
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np

import art
import kit
from art import F

# Triangles of the mesh for far away, compared with the other one.
FAR_SHARE = 0.2
CLIPS = ["idle", "search", "walk", "run", "swipe", "charge", "slam", "stagger", "struggle", "die"]
# In the order that the game knows them by.
BONES = ["pelvis", "spine", "chest", "neck", "head", "jaw"] + [
    f"{part}.{side}" for side in "RL" for part in ("arm", "forearm", "hand", "fingers", "thigh", "shin", "foot")
]


HAND_CLIPS = ["idle", "grip", "swing", "punch", "aim", "shoot", "cradle", "hold", "take", "pinch", "throw"]
HAND_BONES = ["forearm", "hand"] + [f"{finger}{i}" for finger in ("thumb", "index", "middle", "ring", "little") for i in (1, 2, 3)]


def skeleton(name):
    """Bones and movements of a figure, in the order that the game knows them by."""
    return (HAND_BONES, HAND_CLIPS) if name == "hand" else (BONES, CLIPS)


# ---------------------------------------------------------------- textures


def read(folder, name, cutout=False):
    path = os.path.join(art.TEXTURES, folder, name)
    color = art.read_png(path + "_color.png")
    rough = color[..., 3:] if cutout else art.read_png(path + "_rough.png")[..., :1]
    return dict(color=art.from_srgb(color[..., :3]).astype(F), rough=rough, normal=art.read_png(path + "_normal.png")[..., :3])


def write(name, layers, **how):
    path = os.path.join(art.ASSETS, name)
    kit.write_textures(path, layers, **how)
    print(f"  {name}: {len(layers)} layers, {os.path.getsize(path) / 1e6:.1f} MB", flush=True)


def skins():
    layers = [read("skins", n) for n in art.WHOLE]
    for i in range(0, len(art.QUARTERS), 4):
        four = [read("skins", n) for n in art.QUARTERS[i : i + 4]]
        rows = lambda k: [np.concatenate([p[k] for p in four[j : j + 2]], 1) for j in (0, 2)]
        layers.append({k: np.concatenate(rows(k), 0) for k in ("color", "rough", "normal")})
    write("skins.tex", layers)


# ---------------------------------------------------------------- figures


def turned(matrix, mesh):
    """The mesh as it stands in the scene."""
    place, turn = np.array(matrix), np.array(matrix.to_quaternion().to_matrix())
    mesh["at"] = mesh["at"] @ place[:3, :3].T + place[:3, 3]
    for key in ("normal", "tangent"):
        mesh[key] = mesh[key] @ turn.T
    return mesh


def weights(ob, vertices, bones):
    """The four bones that move each vertex most."""
    unknown = [g.name for g in ob.vertex_groups if g.name not in bones]
    assert not unknown, f"unknown bones {unknown}"
    all_weights = np.zeros((len(ob.data.vertices), len(bones)), F)
    bone = [bones.index(g.name) for g in ob.vertex_groups]
    for v in ob.data.vertices:
        for g in v.groups:
            all_weights[v.index, bone[g.group]] = g.weight
    all_weights = all_weights[vertices]
    joints = np.argsort(-all_weights, 1, kind="stable")[:, :4]
    w = np.take_along_axis(all_weights, joints, 1)
    total = w.sum(1, keepdims=True)
    assert (total > 0).all(), f"{ob.name} has vertices that no bone moves"
    return joints, w / total


def pack_mesh(mesh, skin):
    """Vertices and indices as the game reads them."""
    at, n, t = (kit.game(mesh[k]) for k in ("at", "normal", "tangent"))
    count = len(at)
    assert count < 65536
    vertex = np.zeros(count, np.dtype([
        ("at", "<f4", 3), ("normal", "i1", 4), ("tangent", "i1", 4), ("uv", "<u2", 2), ("joints", "u1", 4), ("weights", "u1", 4),
    ]))
    vertex["at"] = at
    vertex["normal"][:, :3] = np.round(n * 127)
    vertex["tangent"][:, :3] = np.round(t * 127)
    vertex["tangent"][:, 3] = np.where(mesh["sign"] < 0, -127, 127)
    vertex["uv"] = np.round(np.clip(mesh["uv"], 0, 1) * 65535)
    if skin is None:
        vertex["weights"][:, 0] = 255
    else:
        joints, w = skin
        units = np.floor(w * 255).astype(int)
        units[:, 0] += 255 - units.sum(1)
        vertex["joints"], vertex["weights"] = joints, units
    index = mesh["index"].astype("<u2").tobytes()
    return count, mesh["index"].size, vertex.tobytes() + index + b"\0" * (-len(index) % 4)


def movements(rig, bones, clips):
    """Every clip as its frames, with turn and place of all bones in the game."""
    scene = bpy.context.scene
    found = {a.name.split("|")[-1]: a for a in bpy.data.actions}
    missing = [c for c in clips if c not in found]
    assert not missing, f"no movement called {missing}, only {sorted(found)}"
    rest = [(rig.matrix_world @ rig.data.bones[n].matrix_local) for n in bones]
    out = {}
    for clip in clips:
        action = found[clip]
        rig.animation_data.action = action
        rig.animation_data.action_slot = action.slots[0]
        first, last = (round(f) for f in action.frame_range)
        frames = []
        for frame in range(first, last + 1):
            scene.frame_set(frame)
            row = []
            for name, still in zip(bones, rest):
                now = rig.matrix_world @ rig.pose.bones[name].matrix
                turn = now.to_quaternion() @ still.to_quaternion().inverted()
                row.append((turn.x, turn.z, -turn.y, turn.w, *kit.game(now.translation)))
            frames.append(row)
        out[clip] = np.array(frames, "<f4")
    heads = kit.game(np.array([m.translation for m in rest]))
    return heads, out


def figure(name):
    bones, listed = skeleton(name)
    objects = art.load_fbx(os.path.join(art.folder(name), name + ".fbx"))
    low = max((o for o in objects if o.type == "MESH"), key=lambda o: len(o.data.polygons))
    rig = next((o for o in objects if o.type == "ARMATURE"), None)
    if rig:
        rig.data.pose_position = "REST"
        bpy.context.view_layer.update()
    meshes = [low]
    if rig:
        # With the same texture, for creatures that are small on the screen.
        far = low.copy()
        far.data = low.data.copy()
        far.modifiers.clear()
        bpy.context.scene.collection.objects.link(far)
        kit.activate(far)
        fewer = far.modifiers.new("fewer", "DECIMATE")
        fewer.ratio = FAR_SHARE
        bpy.ops.object.modifier_apply(modifier="fewer")
        meshes.append(far)
    pairs = []
    for ob in meshes:
        mesh = turned(ob.matrix_world, kit.triangles(ob))
        if name in art.QUARTERS:
            cell = art.QUARTERS.index(name) % 4
            mesh["uv"] = (np.clip(mesh["uv"], 0, 1) + [cell % 2, cell // 2]) / 2
        pairs.append((mesh, weights(ob, mesh["vertex"], bones) if rig else None))
    heads, clips = [], {}
    if rig:
        rig.data.pose_position = "POSE"
        heads, clips = movements(rig, bones, listed)
    path = os.path.join(art.ASSETS, name + ".model")
    how = art.read_json(art.MOTIONS).get(name, {})
    with open(path, "wb") as f:
        f.write(struct.pack("<4sIII", b"MODL", len(pairs), len(heads), len(clips)))
        for vertices, indices, data in [pack_mesh(*pair) for pair in pairs]:
            f.write(struct.pack("<II", vertices, indices) + data)
        if rig:
            f.write(heads.astype("<f4").tobytes())
        for clip, keys in clips.items():
            seconds = (len(keys) - 1) / art.FPS
            f.write(struct.pack("<12sIfIf", clip.encode(), len(keys), seconds, how[clip]["loops"], how[clip]["metres"]))
            f.write(keys.tobytes())
    print(f"  {name}: {[len(m['index']) for m, _ in pairs]} triangles, {os.path.getsize(path) / 1e6:.2f} MB", flush=True)


# ---------------------------------------------------------------- plants


def leaves(ob):
    """One detail of a plant as the rows and triangles of flora.mesh."""
    mesh = ob.data
    mesh.calc_loop_triangles()
    corners = np.empty(len(mesh.loop_triangles) * 3, np.int32)
    mesh.loop_triangles.foreach_get("loops", corners)
    faces = np.empty(len(mesh.loop_triangles), np.int32)
    mesh.loop_triangles.foreach_get("polygon_index", faces)

    def values(items, key, width, kind=F):
        out = np.empty(len(items) * width, kind)
        items.foreach_get(key, out)
        return out.reshape(-1, width)

    place, turn = np.array(ob.matrix_world), np.array(ob.matrix_world.to_quaternion().to_matrix())
    points = values(mesh.vertices, "co", 3) @ place[:3, :3].T + place[:3, 3]
    at = kit.game(points[values(mesh.loops, "vertex_index", 1, np.int32)[:, 0]])
    normal = kit.game(values(mesh.corner_normals, "vector", 3) @ turn.T)
    uv = values(mesh.uv_layers[0].data, "uv", 2)
    colors = {}
    for layer in ("tint", "wind"):
        data = mesh.color_attributes[layer]
        assert data.domain == "CORNER"
        colors[layer] = values(data.data, "color", 4)
    kinds = [art.SURFACES[m.name.split(".")[0]] for m in mesh.materials]
    layers = np.array(kinds, F)[values(mesh.polygons, "material_index", 1, np.int32)[:, 0]]
    rows = np.zeros(len(corners), np.dtype([("at", "<f4", 3), ("sway", "<f4"), ("normal", "i1", 4), ("color", "u1", 4), ("look", "<f4", 3)]))
    rows["at"], rows["sway"] = np.round(at, 6)[corners], np.round(colors["wind"][corners, 0], 5)
    rows["normal"][:, :3] = np.round(normal[corners] * 127)
    rows["normal"][:, 3] = np.round(np.clip(colors["wind"][corners, 1], -1, 1) * 127)
    rows["color"] = np.round(np.clip(colors["tint"][corners], 0, 1) * 255)
    rows["look"][:, 0], rows["look"][:, 1] = np.round(uv[corners, 0], 5), np.round(1 - uv[corners, 1], 5)
    rows["look"][:, 2] = np.repeat(layers[faces], 3)
    once, new = np.unique(rows, return_inverse=True)
    return once, new.reshape(-1).astype("<u4")


def plants():
    path = os.path.join(art.ASSETS, "flora.mesh")
    out = [struct.pack("<4sI", b"FLOR", 3 * len(art.PLANTS))]
    for name in art.PLANTS:
        objects = {o.name: o for o in art.load_fbx(os.path.join(art.MODELS, "plants", name + ".fbx"))}
        for detail in range(3):
            rows, index = leaves(objects[f"{name}_LOD{detail}"])
            out.append(struct.pack("<II", len(rows), len(index)) + rows.tobytes() + index.tobytes())
    with open(path, "wb") as f:
        f.write(b"".join(out))
    print(f"  flora.mesh: {os.path.getsize(path) / 1e6:.2f} MB", flush=True)


# ---------------------------------------------------------------- props

PROP = np.dtype([
    ("at", "<f4", 3), ("sway", "<f4"), ("normal", "i1", 4), ("color", "<f2", 4), ("uv", "<f4", 2), ("look", "u1", 4),
])
# What the shader draws without a picture.
NO_PICTURE = 255


def surface(name):
    """What the name of a material says: `plank`, `metal_worn_0.6`, `plain_glow_2.0`. Gives the
    kind, the wear if there is one, and the glow."""
    name = re.sub(r"\.\d{3}$", "", name)
    kind = re.split(r"_(?=worn_|glow_)", name)[0]
    known = ["plain"] + art.MATERIALS
    assert kind in known, f"unknown material {name}: it has to start with one of {known}"
    worn, glow = (re.search(rf"_{key}_(\d+(?:\.\d+)?)", name) for key in ("worn", "glow"))
    return kind, float(worn[1]) if worn else None, float(glow[1]) if glow else 0.0


def pieces(points, faces):
    """A number for every triangle that says which connected piece it belongs to."""
    spot = np.unique(np.round(points * 1e4).astype(np.int64), axis=0, return_inverse=True)[1].reshape(-1)
    corners = spot[faces]
    piece = np.arange(corners.max() + 1)
    while True:
        new = piece.copy()
        lowest = piece[corners].min(1)
        for i in range(3):
            np.minimum.at(new, corners[:, i], lowest)
        if (new == piece).all():
            return np.unique(piece[corners[:, 0]], return_inverse=True)[1].reshape(-1)
        piece = new


def solid(ob, path, wear, first):
    """One object as corners of triangles for props.mesh, and how many pieces it has."""
    mesh = ob.data
    assert mesh.materials and all(mesh.materials), f"{path}: {ob.name} has a slot without a material"
    looks = [surface(m.name) for m in mesh.materials]
    mesh.calc_loop_triangles()

    def values(items, key, width, kind=F):
        out = np.empty(len(items) * width, kind)
        items.foreach_get(key, out)
        return out.reshape(-1, width)

    corners = values(mesh.loop_triangles, "loops", 3, np.int32)
    faces = values(mesh.loop_triangles, "polygon_index", 1, np.int32)[:, 0]
    slot = np.minimum(values(mesh.polygons, "material_index", 1, np.int32)[faces, 0], len(looks) - 1)
    spot = values(mesh.loops, "vertex_index", 1, np.int32)[:, 0]
    place = np.array(ob.matrix_world)
    points = values(mesh.vertices, "co", 3) @ place[:3, :3].T + place[:3, 3]
    normal = values(mesh.corner_normals, "vector", 3) @ np.linalg.inv(place[:3, :3])
    normal /= np.maximum(np.linalg.norm(normal, axis=1, keepdims=True), 1e-9)
    if np.linalg.det(place[:3, :3]) < 0:
        # Mirroring turned the triangles inside out.
        corners = corners[:, ::-1]

    kinds = np.array([kind for kind, _, _ in looks])[slot]
    if mesh.uv_layers:
        uv = values(mesh.uv_layers.active.data, "uv", 2)
    else:
        assert (kinds == "plain").all(), f"{path}: {ob.name} needs a UV map for its pictures"
        uv = np.zeros((len(mesh.loops), 2), F)
    tint = np.ones((len(mesh.loops), 4), F)
    colors = mesh.color_attributes.get("tint")
    if colors:
        tint = values(colors.data, "color", 4)
        if colors.domain == "POINT":
            tint = tint[spot]

    part = pieces(points, spot[corners])
    layer = np.array([NO_PICTURE if k == "plain" else art.MATERIALS.index(k) for k in kinds])
    for i in np.unique(part[kinds == "rock"]):
        # Small stones show another picture.
        mine = part == i
        if np.ptp(points[spot[corners[mine]]].reshape(-1, 3), axis=0).max() < 0.66:
            layer[mine & (kinds == "rock")] = art.MATERIALS.index("chipped")

    # The name of a material says how worn it is, or else the list, by the closest color.
    worn, shade = np.zeros(len(corners), F), tint[corners, :3].mean(1)
    for i, (kind, said, _) in enumerate(looks):
        mine, listed = slot == i, wear.get(path, {}).get(kind)
        if said is not None:
            worn[mine] = said
        elif listed and mine.any():
            far = np.linalg.norm(shade[mine][:, None] - np.array([k["color"] for k in listed]), axis=2)
            worn[mine] = np.array([k["wear"] for k in listed])[far.argmin(1)]

    every = corners.ravel()
    rows = np.zeros(len(every), PROP)
    rows["at"] = np.round(kit.game(points[spot[every]]), 6)
    rows["normal"][:, :3] = np.round(kit.game(normal[every]) * 127)
    rows["color"][:, :3] = tint[every, :3]
    rows["color"][:, 3] = np.repeat(np.array([glow for _, _, glow in looks])[slot], 3)
    rows["uv"][:, 0], rows["uv"][:, 1] = np.round(uv[every, 0], 5), np.round(1 - uv[every, 1], 5)
    rows["look"][:, 0] = np.repeat(layer, 3)
    rows["look"][:, 1] = np.repeat(np.round(np.clip(worn, 0, 1) * 255), 3)
    # Neighbours get numbers that are far apart.
    rows["look"][:, 2] = np.repeat(((part + first) * 157 + 41) % 256, 3)
    if path == "items/marker":
        # The wind moves the pennant more, the further it is from the stake.
        rows["sway"] = np.where(np.repeat(kinds == "cloth", 3), np.linalg.norm(rows["at"][:, [0, 2]], axis=1), 0)
    return rows, part.max() + 1


def props():
    path = os.path.join(art.ASSETS, "props.mesh")
    wear = art.read_json(art.WEAR)
    unknown = sorted(set(wear) - set(art.PROPS))
    assert not unknown, f"wear.json names {unknown}, which do not exist"
    out, triangles = [struct.pack("<4sI", b"PROP", len(art.PROPS))], 0
    for name in art.PROPS:
        found, count = [], 0
        for ob in art.load_fbx(os.path.join(art.MODELS, name + ".fbx")):
            if ob.type == "MESH" and ob.data.polygons:
                rows, more = solid(ob, name, wear, count)
                found.append(rows)
                count += more
        assert found, f"{name} has no mesh"
        once, index = np.unique(np.concatenate(found), return_inverse=True)
        out.append(struct.pack("<32sII", name.encode(), len(once), index.size) + once.tobytes())
        out.append(index.astype("<u4").tobytes())
        triangles += index.size // 3
        print(f"  {name}: {index.size // 3} triangles in {count} pieces", flush=True)
    with open(path, "wb") as f:
        f.write(b"".join(out))
    print(f"  props.mesh: {triangles} triangles, {os.path.getsize(path) / 1e6:.2f} MB", flush=True)


if __name__ == "__main__":
    in_props = [name.split("/")[1] for name in art.PROPS]
    asked = art.wanted(["skins", "materials", "foliage", "plants", "props"] + art.FIGURES + in_props)
    assert asked, "nothing by that name"
    if "skins" in asked:
        skins()
    if "materials" in asked:
        write("materials.tex", [read("materials", n) for n in art.MATERIALS])
    if "foliage" in asked:
        write("foliage.tex", [read("foliage", n, True) for n in art.FOLIAGE], cutout=True)
    if "plants" in asked:
        plants()
    if "props" in asked or any(name in asked for name in in_props):
        props()
    for name in art.FIGURES:
        if name in asked:
            figure(name)

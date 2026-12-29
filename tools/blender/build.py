"""Builds the creatures: `blender --background --python tools/blender/build.py -- [name ...]`.

Writes the models to crates/game/assets, and keeps editable .blend files and pictures in
target/blender.
"""

import os
import struct
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np
from mathutils import Matrix, Vector

import animals
import creatures
import hand
import kit
import motion
import tools

ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
OUT = os.path.join(ROOT, "crates", "game", "assets")
WORK = os.path.join(ROOT, "target", "blender")
SIZE = 1024
# Triangles of the mesh for far away, compared with the other one.
FAR_SHARE = 0.2
PARTS = ["skin", "bone", "claw", "eye", "mouth", "socket", "wood", "plank", "rope", "rock", "coral", "flesh", "gold", "cloth", "nail", "sleeve", "metal"]


def sculpt(c):
    """The detailed mesh with colors."""
    shapes = c["shapes"]
    points, quads = kit.surface(shapes, c["voxel"])
    normals = kit.vertex_normals(points, quads)
    nearest = {}
    for s in shapes:
        pad = 0.06
        near = np.all((points > s.low - pad) & (points < s.high + pad), axis=-1)
        if not near.any():
            continue
        d = np.abs(s.distance(points[near])).astype(np.float32)
        best = nearest.setdefault(s.part, np.full(len(points), 1.0, np.float32))
        best[near] = np.minimum(best[near], d)
    names = list(nearest)
    distance = np.stack([nearest[n] for n in names], -1)
    # A narrow seam between parts instead of a hard edge.
    weight = np.exp(-(distance - distance.min(-1, keepdims=True)) / (c["voxel"] * 0.7))
    weight /= weight.sum(-1, keepdims=True)
    part = {n: np.zeros(len(points), np.float32) for n in PARTS}
    for i, n in enumerate(names):
        part[n] = weight[:, i]
    points = points + normals * c["sculpt"](points, normals, part)[:, None].astype(np.float32)
    normals = kit.vertex_normals(points, quads)
    deep = kit.hollows(points, quads, normals)
    color, rough = c["color"](points, normals, deep, part)
    bone = kit.mix((0.24, 0.185, 0.115), (0.52, 0.45, 0.33), kit.step(-0.4, 0.6, kit.fbm(points, 18, 3, 3)))
    bone = kit.mix(bone, (0.05, 0.03, 0.02), kit.step(0.1, 1.0, deep))
    claw = kit.mix((0.020, 0.016, 0.014), (0.115, 0.085, 0.060), kit.step(-0.3, 0.7, kit.noise(points, 30, 8)))
    for name, paint, shine in [("bone", bone, 0.42), ("claw", claw, 0.30), ("mouth", (0.075, 0.010, 0.010), 0.22), ("socket", (0.012, 0.007, 0.007), 0.6)]:
        color = kit.mix(color, paint, part[name])
        rough = rough + (shine - rough) * part[name]
    # Below 0.1 the roughness means light given off instead; see model.wgsl.
    rough = np.clip(rough, 0.16, 1.0)
    glow, bright = c["eye"]
    color = kit.mix(color, glow, part["eye"])
    rough = rough + ((1 - bright) * 0.1 - rough) * kit.step(0.4, 0.6, part["eye"])
    print(f"  {len(points)} points")
    high = kit.make_object(c["name"], points, quads)
    kit.paint(high, "color", color)
    kit.paint(high, "rough", np.repeat(rough[:, None], 3, 1))
    return high


def weights(c, points):
    """The four bones that move each point most."""
    names = c["skeleton"].names
    distance = np.full((len(points), len(names)), 1e3, np.float32)
    for s in c["shapes"]:
        if s.cut:
            continue
        i = names.index(s.bone)
        distance[:, i] = np.minimum(distance[:, i], s.distance(points))
    distance -= distance.min(1, keepdims=True)
    w = np.exp(-distance / c["soft"])
    joints = np.argsort(-w, 1)[:, :4]
    w = np.take_along_axis(w, joints, 1)
    w[w < 0.02] = 0
    return joints, w / w.sum(1, keepdims=True)


def rig(c, low, joints, w):
    """An armature with the clips as actions, for the .blend file and for pictures."""
    sk = c["skeleton"]
    data = bpy.data.armatures.new(c["name"])
    ob = bpy.data.objects.new(c["name"] + ".rig", data)
    bpy.context.scene.collection.objects.link(ob)
    kit.activate(ob)
    bpy.ops.object.mode_set(mode="EDIT")
    for i, name in enumerate(sk.names):
        bone = data.edit_bones.new(name)
        bone.head, bone.tail = sk.head[i], sk.tail[i]
        if sk.parent[i] >= 0:
            bone.parent = data.edit_bones[sk.names[sk.parent[i]]]
    bpy.ops.object.mode_set(mode="OBJECT")
    for i, name in enumerate(sk.names):
        group = low.vertex_groups.new(name=name)
        for k in range(4):
            for v in np.nonzero((joints[:, k] == i) & (w[:, k] > 0))[0]:
                group.add([int(v)], float(w[v, k]), "REPLACE")
    low.parent = ob
    low.modifiers.new("rig", "ARMATURE").object = ob
    rest = [ob.data.bones[n].matrix_local.to_3x3() for n in sk.names]
    ob.animation_data_create()
    for name, seconds, loops, _, pose in c["clips"]:
        action = bpy.data.actions.new(f"{c['name']}.{name}")
        action.use_fake_user = True
        ob.animation_data.action = action
        count = max(2, round(seconds * 15))
        for frame in range(count + 1):
            turn, at = sk.solve(pose(frame / count))
            for i, bone in enumerate(sk.names):
                pb = ob.pose.bones[bone]
                pb.rotation_mode = "QUATERNION"
                p = sk.parent[i]
                local = turn[i] if p < 0 else turn[p].T @ turn[i]
                pb.rotation_quaternion = (rest[i].inverted() @ Matrix(local.tolist()) @ rest[i]).to_quaternion()
                pb.keyframe_insert("rotation_quaternion", frame=frame * 2)
                if p < 0:
                    pb.location = rest[i].inverted() @ Vector(at[i] - sk.head[i])
                    pb.keyframe_insert("location", frame=frame * 2)
    return ob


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
        whole = np.floor(w * 255).astype(int)
        whole[:, 0] += 255 - whole.sum(1)
        vertex["joints"], vertex["weights"] = joints, whole
    index = mesh["index"].astype("<u2").tobytes()
    return count, mesh["index"].size, vertex.tobytes() + index + b"\0" * (-len(index) % 4)


def write_model(path, meshes, skeleton=None, clips=()):
    """`meshes` are pairs of mesh and weights: the one for near, and the one for far away."""
    bones = len(skeleton.names) if skeleton else 0
    with open(path, "wb") as f:
        f.write(struct.pack("<4sIII", b"MODL", len(meshes), bones, len(clips)))
        for vertices, indices, data in [pack_mesh(*pair) for pair in meshes]:
            f.write(struct.pack("<II", vertices, indices))
            f.write(data)
        if skeleton:
            f.write(kit.game(np.array(skeleton.head)).astype("<f4").tobytes())
        for name, seconds, loops, metres, pose in clips:
            frames = max(2, round(seconds * motion.FPS)) + 1
            f.write(struct.pack("<12sIfIf", name.encode(), frames, seconds, int(loops), metres))
            for i in range(frames):
                turn, places = skeleton.solve(pose(i / (frames - 1)))
                for m, p in zip(turn, places):
                    q = motion.quaternion(m)
                    f.write(struct.pack("<7f", q[0], q[2], -q[1], q[3], *kit.game(p)))
    sizes = ", ".join(f"{len(mesh['at'])} vertices {mesh['index'].size // 3} triangles" for mesh, _ in meshes)
    print(f"  {os.path.basename(path)}: {sizes}, {os.path.getsize(path) / 1e6:.2f} MB")


def picture(low, baked, path, ob=None, frames=(), distance=3.2, height=1.0):
    """A look at the light model with its textures."""
    scene = bpy.context.scene
    material = bpy.data.materials.new("look")
    material.use_nodes = True
    nodes, links = material.node_tree.nodes, material.node_tree.links
    shader = nodes["Principled BSDF"]
    for key, socket in [("color", "Base Color"), ("rough", "Roughness"), ("normal", None)]:
        image = nodes.new("ShaderNodeTexImage")
        image.image = bpy.data.images[f"{low.name[:-4]}.{key}"]
        if socket:
            links.new(image.outputs[0], shader.inputs[socket])
        else:
            bump = nodes.new("ShaderNodeNormalMap")
            links.new(image.outputs[0], bump.inputs["Color"])
            links.new(bump.outputs[0], shader.inputs["Normal"])
    low.data.materials.clear()
    low.data.materials.append(material)
    if not scene.camera:
        camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
        scene.collection.objects.link(camera)
        scene.camera = camera
        for at, power, size, tint in [((-2.5, 3.5, 4), 520, 1.5, (1, 0.93, 0.85)), ((3.5, -1.5, 2.5), 240, 1.0, (0.6, 0.75, 1)), ((3, 4, 1), 160, 3, (1, 1, 1))]:
            data = bpy.data.lights.new("light", "AREA")
            data.energy, data.size, data.color = power * (distance / 3.2) ** 2, size, tint
            light = bpy.data.objects.new("light", data)
            light.location = [x * distance / 3.2 for x in at]
            light.rotation_euler = (Vector((0, 0, height)) - light.location).to_track_quat("-Z", "Y").to_euler()
            scene.collection.objects.link(light)
        world = bpy.data.worlds.new("world")
        scene.world = world
        world.use_nodes = True
        world.node_tree.nodes["Background"].inputs[0].default_value = (0.05, 0.055, 0.065, 1)
    scene.cycles.samples = 24
    scene.render.resolution_x, scene.render.resolution_y = 560, 640
    if low.name in bpy.data.objects:
        for other in scene.objects:
            if other.type == "MESH":
                other.hide_render = other != low
    for i, (action, frame, angle) in enumerate(frames):
        if ob and action:
            ob.animation_data.action = bpy.data.actions[action]
            scene.frame_set(frame)
        a = np.radians(angle)
        scene.camera.location = (np.sin(a) * distance, np.cos(a) * distance, height * 1.25)
        scene.camera.rotation_euler = (Vector((0, 0, height)) - scene.camera.location).to_track_quat("-Z", "Y").to_euler()
        scene.camera.data.lens = 62
        scene.render.filepath = f"{path}.{i}.png"
        bpy.ops.render.render(write_still=True)
    sheet(path, len(frames), 5)


def sheet(path, count, columns):
    """Puts the pictures of a model into one."""
    tiles = []
    for i in range(count):
        image = bpy.data.images.load(f"{path}.{i}.png")
        w, h = image.size
        pixels = np.empty(w * h * 4, np.float32)
        image.pixels.foreach_get(pixels)
        tiles.append(pixels.reshape(h, w, 4))
        bpy.data.images.remove(image)
        os.remove(f"{path}.{i}.png")
    while len(tiles) % columns:
        tiles.append(np.zeros_like(tiles[0]))
    rows = [np.concatenate(tiles[i : i + columns], 1) for i in range(0, len(tiles), columns)]
    whole = np.concatenate(rows[::-1], 0)
    image = bpy.data.images.new("sheet", whole.shape[1], whole.shape[0])
    image.pixels.foreach_set(whole.ravel())
    image.filepath_raw, image.file_format = path + ".png", "PNG"
    image.save()
    bpy.data.images.remove(image)


def shaded(baked):
    """Some of the shade in the hollows goes into the color, because the game has little of it."""
    shade = baked["shade"][..., :1]
    return dict(color=baked["color"] * (0.45 + 0.55 * shade), rough=baked["rough"], normal=baked["normal"])


def save(name, baked):
    np.savez(os.path.join(WORK, name + ".npz"), **{k: v.astype(np.float16) for k, v in shaded(baked).items()})


def make_creature(make, cell=None):
    """With a `cell`, four of them share a layer of the texture."""
    c = make()
    start = time.time()
    kit.reset()
    high = sculpt(c)
    low = kit.lighter(high, c["triangles"])
    baked = kit.bake(high, low, SIZE if cell is None else SIZE // 2, c["reach"])
    mesh = kit.triangles(low)
    # With the same texture, for creatures that are small on the screen.
    far = low.copy()
    far.data = low.data.copy()
    bpy.context.scene.collection.objects.link(far)
    kit.activate(far)
    fewer = far.modifiers.new("fewer", "DECIMATE")
    fewer.ratio = FAR_SHARE
    bpy.ops.object.modifier_apply(modifier="fewer")
    small = kit.triangles(far)
    bpy.data.objects.remove(far)
    if cell is not None:
        for m in (mesh, small):
            m["uv"] = (np.clip(m["uv"], 0, 1) + [cell % 2, cell // 2]) / 2
    pairs = [(m, weights(c, m["at"])) for m in (mesh, small)]
    write_model(os.path.join(OUT, c["name"] + ".model"), pairs, c["skeleton"], c["clips"])
    save(c["name"], baked)
    points = np.empty(len(low.data.vertices) * 3, np.float32)
    low.data.vertices.foreach_get("co", points)
    ob = rig(c, low, *weights(c, points.reshape(-1, 3)))
    tall = max(p[2] for p in c["skeleton"].head)
    n = c["name"]
    frames = [(f"{n}.idle", 0, 28), (f"{n}.idle", 0, 90), (f"{n}.idle", 0, 205), (f"{n}.walk", 4, 90), (f"{n}.run", 5, 62), (f"{n}.swipe", 15, 28), (f"{n}.swipe", 20, 40), (f"{n}.slam", 24, 60), (f"{n}.die", 54, 62), (f"{n}.stagger", 10, 60)]
    heads = np.array(c["skeleton"].head)
    wide = max(tall * 2.7, np.ptp(heads[:, 1]) * 2.6)
    picture(low, baked, os.path.join(WORK, n), ob, frames, wide, tall * 0.55)
    high.hide_set(True)
    bpy.data.objects.remove(high)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, n + ".blend"), compress=True)
    print(f"  {n} done in {time.time() - start:.0f} s")


def make_hand():
    c = hand.hand()
    kit.reset()
    high = sculpt(c)
    low = kit.lighter(high, c["triangles"])
    baked = kit.bake(high, low, SIZE, c["reach"])
    write_model(os.path.join(OUT, "hand.model"), [(kit.triangles(low), None)])
    save("hand", baked)
    picture(low, baked, os.path.join(WORK, "hand"), None, [(None, 0, a) for a in (0, 90, 180, 230, 270)], 0.75, 0.0)
    bpy.data.objects.remove(high)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, "hand.blend"), compress=True)


def make_tool(c, cell):
    kit.reset()
    high = sculpt(c)
    low = kit.lighter(high, c["triangles"])
    baked = kit.bake(high, low, SIZE // 2, c["reach"])
    mesh = kit.triangles(low)
    # Four of them share a layer.
    mesh["uv"] = (np.clip(mesh["uv"], 0, 1) + [cell % 2, cell // 2]) / 2
    write_model(os.path.join(OUT, c["name"] + ".model"), [(mesh, None)])
    save(c["name"], baked)
    long = c["name"].endswith("spear")
    picture(low, baked, os.path.join(WORK, c["name"]), None, [(None, 0, a) for a in (0, 60, 180)], 2.4 if long else 0.85, 0.1)
    bpy.data.objects.remove(high)
    bpy.ops.wm.save_as_mainfile(filepath=os.path.join(WORK, c["name"] + ".blend"), compress=True)


ORDER = ["crawler", "brute", "warden", "golem", "lord", "hand"]


def pack():
    layers = [dict(np.load(os.path.join(WORK, n + ".npz"))) for n in ORDER]
    layers = [{k: v.astype(np.float32) for k, v in layer.items()} for layer in layers]
    names = [f"{tools.TIERS[tier]}_{kind.__name__}" for kind, tier in tools.ALL]
    names += [make.__name__ for make in animals.ALL]
    cells = [dict(np.load(os.path.join(WORK, n + ".npz"))) for n in names]
    for i in range(0, len(cells), 4):
        join = lambda k: np.concatenate([np.concatenate([c[k] for c in cells[j : j + 2]], 1) for j in (i, i + 2)], 0)
        layers.append({k: join(k).astype(np.float32) for k in ("color", "rough", "normal")})
    path = os.path.join(OUT, "skins.tex")
    kit.write_textures(path, layers)
    print(f"  skins.tex: {os.path.getsize(path) / 1e6:.1f} MB")


if __name__ == "__main__":
    wanted = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else ORDER + ["pack"]
    os.makedirs(OUT, exist_ok=True)
    os.makedirs(WORK, exist_ok=True)
    for make in creatures.ALL:
        if make.__name__ in wanted:
            make_creature(make)
    for i, make in enumerate(animals.ALL):
        if make.__name__ in wanted or wanted[0] == ORDER[0]:
            make_creature(make, i)
    if "hand" in wanted:
        make_hand()
    for i, (kind, tier) in enumerate(tools.ALL):
        if kind.__name__ in wanted or wanted[0] == ORDER[0]:
            make_tool(tools.tool(kind, tier), i % 4)
    if "pack" in wanted:
        pack()

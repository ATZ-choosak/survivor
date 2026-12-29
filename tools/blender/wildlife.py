"""Animals from the "Realistic Animated Pack", as FBX files with a skeleton, movements and pictures:
`blender --background --python tools/blender/wildlife.py -- pack.fbx [name ...]`, or with
`--draft folder` in front of the names for pictures of the movements only.

In the pack they are statues in the middle of a step. Each one gets bones where its joints are, is
put on its feet, and then moves like the animals in `animals.py`. Afterwards run `cook.py` with the
same names and `skins`.
"""

import json
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np
from mathutils import Matrix, Quaternion, Vector

import animals
import art
import kit
import motion
from animals import STILL, legs, wave

LIMBS = {"arm": ("arm", "forearm", "hand", "fingers", "fingertip"), "leg": ("thigh", "shin", "foot", "toe")}


def step(low, high, x):
    t = np.clip((x - low) / (high - low), 0, 1)
    return t * t * (3 - 2 * t)


# ---------------------------------------------------------------- how they move


class Paws(motion.Skeleton):
    """Elbows bend back, and so do the heels."""

    bends = (-1.0, -1.0)


class Heavy(motion.Skeleton):
    """Walks on its soles, with knees that bend forward."""

    bends = (1.0, -1.0)


def hunts(clips, size, jaw=34, low=1.0):
    """Teeth instead of horns."""

    def bite(t):
        return motion.keys([
            (0, STILL),
            (0.34, {**STILL, "root": (0, -0.10 * size, -0.10 * size * low), "neck": (10, 0, 0), "head": (6, 0, 0), "jaw": (-jaw * 0.6, 0, 0)}),
            (0.50, {**STILL, "root": (0, 0.20 * size, 0.02 * size), "chest": (4, 0, 0), "neck": (-10, 0, 0), "head": (10, 0, 0), "jaw": (-jaw, 0, 0)}),
            (0.60, {**STILL, "root": (0, 0.24 * size, -0.02 * size), "neck": (-16, 0, 6), "head": (0, 0, 8), "jaw": (0, 0, 0)}),
            (0.74, {**STILL, "root": (0, 0.14 * size, -0.03 * size), "neck": (-12, 0, -8), "head": (2, 0, -12), "jaw": (0, 0, 0)}),
            (1, STILL)], t)

    def snarl(t):
        shake = 2.0 * wave(9 * t)
        return motion.add(motion.keys([
            (0, STILL), (0.4, {**STILL, "root": (0, -0.05 * size, -0.12 * size * low), "neck": (-14, 0, 0), "head": (12, 0, 0), "jaw": (-14, 0, 0)}),
            (1, {**STILL, "root": (0, -0.08 * size, -0.15 * size * low), "neck": (-18, 0, 0), "head": (15, 0, 0), "jaw": (-17, 0, 0)})], t),
            {"head": (0, 0, 0.4 * shake), "jaw": (shake, 0, 0)})

    other = {"swipe": bite, "slam": bite, "charge": snarl}
    return [(n, s, loop, m, other.get(n, pose)) for n, s, loop, m, pose in clips]


def sniffs(clips, down):
    """Looks for a trail with the nose, instead of eating grass."""

    def search(t):
        low = motion.keys([(0, {}), (0.16, {"neck": (down[0], 0, 0), "head": (down[1], 0, 0), "chest": (down[2], 0, 0)}),
                           (0.55, {"neck": (down[0], 0, 10), "head": (down[1], 0, 8), "chest": (down[2], 0, 0)}),
                           (0.68, {"neck": (8, 0, -18), "head": (4, 0, -14)}), (0.86, {"neck": (8, 0, 20), "head": (2, 0, 16)}), (1, {})], t)
        busy = max(0.0, math.sin(math.pi * min(1, t / 0.6)))
        return motion.add(STILL, low, {"head": (2.5 * busy * wave(12 * t), 0, 6 * busy * wave(3 * t))})

    return [(n, s, loop, m, search if n == "search" else pose) for n, s, loop, m, pose in clips]


def swipes(clips):
    """A bear hits with its paw."""

    def paw(t):
        stand = {k: STILL[k] for k in ("step.R", "step.L", "reach.L")}
        return motion.keys([
            (0, STILL),
            (0.38, {**stand, "reach.R": (0.06, 0.20, 0.24, 35), "root": (-0.05, -0.06, -0.02), "chest": (10, 0, -8), "neck": (-6, 0, 8), "jaw": (-16, 0, 0)}),
            (0.50, {**stand, "reach.R": (0.08, 0.44, 0.36, 60), "root": (-0.05, 0.02, 0.0), "chest": (12, 0, -8), "neck": (-8, 0, 8), "jaw": (-26, 0, 0)}),
            (0.62, {**stand, "reach.R": (-0.22, 0.46, 0.12, 10), "root": (0.03, 0.12, -0.07), "chest": (-4, 0, 12), "neck": (4, 0, -8), "jaw": (-22, 0, 0)}),
            (0.80, {**stand, "reach.R": (-0.10, 0.18, 0.04, 0), "root": (0.02, 0.08, -0.04), "chest": (-2, 0, 6), "jaw": (-8, 0, 0)}),
            (1, STILL)], t)

    return [(n, s, loop, m, paw if n in ("swipe", "slam") else pose) for n, s, loop, m, pose in clips]


def crawls(clips, walk, run):
    """Close to the ground, with a body that bends to the side."""

    def goes(gait, order, bend):
        def pose(t):
            side = wave(t, 0.1)
            return {**legs(t, order=order, **gait), "root": (0.02 * side, 0, 0.02 + 0.01 * wave(2 * t)), "pelvis": (0, 0, bend * side), "spine": (0, 0, -bend * side),
                    "chest": (0, 0, -bend * wave(t, 0.02)), "neck": (0, 0, 0.7 * bend * side), "head": (0, 0, 0.5 * bend * side)}
        return pose

    def falls(t):
        return motion.keys([(0, STILL), (0.3, {"root": (0, 0, -0.05), "neck": (-6, 0, 10), "jaw": (-30, 0, 0)}),
                            (0.7, {"root": (0.05, 0, -0.10), "pelvis": (0, 24, 0), "chest": (0, 14, 0), "neck": (-10, 10, -8), "jaw": (-22, 0, 0)}),
                            (1, {"root": (0.05, 0, -0.12), "pelvis": (0, 20, 0), "chest": (0, 12, 0), "neck": (-10, 12, -8), "jaw": (-14, 0, 0)})], t)

    def lies(t):
        air = wave(2 * t)
        gape = max(0.0, math.sin(2 * math.pi * t)) ** 2
        return {**STILL, "root": (0, 0, 0.005 * air), "neck": (3 * gape, 0, 3 * wave(t)), "head": (4 * gape, 0, 4 * wave(t, 0.2)), "jaw": (-26 * gape, 0, 0)}

    other = {"walk": (walk["stride"], goes(walk, (0, 0.5, 0.5, 0.0), 7)), "run": (run["stride"], goes(run, (0, 0.5, 0.5, 0.0), 10)),
             "die": (0.0, falls), "search": (0.0, lies)}
    return [(n, s, loop, *other.get(n, (m, pose))) for n, s, loop, m, pose in clips]


def hops(clips, stride, high):
    """Both hind legs together."""

    def goes(length, up, stretch):
        def pose(t):
            # In the air the feet do not have to keep up with the ground.
            gait = legs(t, length * 0.36, 0.42, up * 0.4, (0.0, 0.42, 0.0, 0.50))
            air = max(0.0, math.sin(2 * math.pi * (t - 0.34)))
            arc = wave(t, -0.20)
            return {**gait, "root": (0, 0, up * air - 0.012), "pelvis": (stretch * arc, 0, 0), "spine": (-stretch * 0.6 * arc, 0, 0),
                    "chest": (-stretch * 0.7 * arc, 0, 0), "neck": (stretch * 0.4 * arc, 0, 0), "head": (-3, 0, 0)}
        return pose

    other = {"walk": (0.55, stride * 0.5, goes(stride * 0.5, high * 0.5, 9)), "run": (0.36, stride, goes(stride, high, 16))}
    return [(n, other[n][0], loop, *other[n][1:]) if n in other else (n, s, loop, m, pose) for n, s, loop, m, pose in clips]


# ---------------------------------------------------------------- the animals

# Joints as (y, z) in the pack, seen from the right side, with those of the left side where they
# differ. `front` and `hind` are where the feet belong, as (x, y). `mouth` is the line between the
# jaws. `move` gets the height of the hips after `size`.
ALL = {
    "deer": dict(
        parts=["M_Deer.001", "M_DeerAntler.001"], pictures=["Image_10", "Image_11"], size=0.84, triangles=7500, kind=animals.Beast,
        middle=dict(pelvis=(-.96, 1.20), spine=(-.61, 1.20), chest=(-.12, 1.20), neck=(.20, 1.24), head=(.755, 1.37), jaw=(.80, 1.25), muzzle=(1.10, 1.08)),
        arm=[(.04, 1.04), (-.06, .51), (-.055, .16), (0, .07), (.06, 0)], leg=[(-.96, 1.14), (-1.15, .61), (-1.135, .16), (-1.05, .04)],
        front=(.11, -.055), hind=(.12, -1.13),
        move=lambda h: animals.beast_clips(h, (-62, 6, -14), dict(stride=1.25, duty=.62, lift=.11), dict(stride=3.6, duty=.27, lift=.26)),
    ),
    "boar": dict(
        parts=["M_Boar"], pictures=["Image_7"], size=0.86, triangles=6500, kind=animals.Beast,
        middle=dict(pelvis=(-.635, .76), spine=(-.38, .76), chest=(.03, .79), neck=(.33, .79), head=(.555, .76), jaw=(.635, .60), muzzle=(.93, .53)),
        arm=[(.14, .60), (.08, .33), (.085, .135), (.14, .055), (.20, .01)], leg=[(-.54, .67), (-.63, .32), (-.61, .11), (-.52, .03)],
        left=dict(arm=[(.14, .60), (.015, .32), (.03, .13), (.07, .055), (.11, .01)], leg=[(-.54, .67), (-.87, .32), (-.92, .11), (-.86, .03)]),
        front=(.11, .07), hind=(.12, -.66), drop=(0, 0, .03),
        move=lambda h: animals.beast_clips(h, (-30, 4, -10), dict(stride=.80, duty=.62, lift=.07), dict(stride=2.1, duty=.30, lift=.13)),
    ),
    "goat": dict(
        parts=["M_MountainGoat", "MountainGoat_Antle"], pictures=["Image_27", "Image_26"], size=0.84, triangles=7000, kind=animals.Beast,
        middle=dict(pelvis=(-.655, .975), spine=(-.42, .95), chest=(-.055, .92), neck=(.22, .96), head=(.56, 1.09), jaw=(.585, 1.02), muzzle=(.815, .99)),
        across=dict(pelvis=-.10, spine=.05, chest=.20, neck=.25, head=.14, jaw=.12, muzzle=-.04),
        arm=[(.04, .75), (.07, .405), (.16, .11), (.195, .055), (.24, .015)], leg=[(-.67, .75), (-.70, .43), (-.635, .11), (-.56, .05)],
        left=dict(arm=[(.14, .75), (.29, .39), (.39, .125), (.43, .085), (.48, .055)], leg=[(-.60, .75), (-.59, .42), (-.56, .14), (-.51, .09)]),
        front=(.13, .06), hind=(.13, -.70), drop=(0, 0, .055),
        move=lambda h: animals.beast_clips(h, (-58, 8, -14), dict(stride=.95, duty=.62, lift=.09), dict(stride=2.7, duty=.28, lift=.22)),
    ),
    "bear": dict(
        parts=["M_Bear"], pictures=["Image_3"], size=0.74, triangles=7500, kind=Heavy, mouth=((1.21, 1.255), (1.40, 1.185)),
        middle=dict(pelvis=(-1.01, 1.30), spine=(-.58, 1.30), chest=(0, 1.30), neck=(.48, 1.37), head=(.87, 1.44), jaw=(1.0, 1.27), muzzle=(1.42, 1.275)),
        arm=[(.265, 1.10), (.145, .625), (.12, .17), (.24, .10), (.385, .03)], leg=[(-.82, 1.10), (-.65, .72), (-.78, .17), (-.50, .07)],
        left=dict(arm=[(.20, 1.10), (-.05, .625), (.05, .17), (.15, .10), (.24, .03)], leg=[(-.95, 1.10), (-1.05, .72), (-1.34, .17), (-1.10, .06)]),
        front=(.24, .10), hind=(.23, -.92),
        move=lambda h: swipes(sniffs(hunts(animals.beast_clips(h, (-30, 0, 0), dict(stride=1.05, duty=.64, lift=.08), dict(stride=2.6, duty=.32, lift=.16)), h, 30, 0.5), (-34, 0, -12))),
    ),
    "wolf": dict(
        parts=None, pictures=["Image_31"], flip=True, size=0.80, triangles=7000, kind=Paws, mouth=((1.0, .886), (1.155, .856)),
        middle=dict(pelvis=(-.405, .89), spine=(-.12, .89), chest=(.285, .91), neck=(.61, .95), head=(.91, 1.01), jaw=(.98, .90), muzzle=(1.20, .88)),
        arm=[(.487, .79), (.385, .61), (.426, .16), (.51, .07), (.61, .02)], leg=[(-.425, .81), (-.64, .365), (-.60, .10), (-.51, .03)],
        front=(.115, .42), hind=(.115, -.60),
        move=lambda h: sniffs(hunts(animals.beast_clips(h, (-40, 0, 0), dict(stride=1.0, duty=.60, lift=.09), dict(stride=2.9, duty=.28, lift=.20)), h), (-44, 0, -14)),
    ),
    "alligator": dict(
        parts=["M_American_Alligator"], pictures=["Image_0"], size=0.84, triangles=8000, kind=Heavy, mouth=((1.66, .62), (2.08, .78)),
        # It lies in a curve.
        curve=[(-2.2, .64), (-1.7, .64), (-1.2, .56), (-.5, .36), (0, .19), (.5, .06), (.92, -.02), (1.27, -.07), (1.55, -.15), (2.1, -.30)],
        middle=dict(pelvis=(0, .44), spine=(.35, .46), chest=(.92, .50), neck=(1.27, .50), head=(1.50, .56), jaw=(1.60, .52), muzzle=(2.0, .80)),
        across=dict(pelvis=0, spine=0, chest=0, neck=0, head=0, jaw=0, muzzle=0),
        arm=[(1.08, .48, .26), (.98, .27, .40), (1.05, .08, .47), (1.14, .05, .47), (1.27, .03, .48)],
        leg=[(.0, .38, .24), (.24, .34, .34), (.14, .09, .38), (.38, .05, .43)],
        left=dict(arm=[(1.08, .48, -.24), (.98, .27, -.40), (1.06, .08, -.50), (1.16, .05, -.52), (1.28, .03, -.55)],
                  leg=[(-.02, .38, -.24), (-.10, .20, -.45), (-.22, .10, -.42), (-.02, .06, -.52)]),
        front=(.46, 1.04), hind=(.44, .12), pose=dict(jaw=30, head=-24),
        move=lambda h: crawls(hunts(animals.beast_clips(h, (-4, 0, 0), dict(stride=.6, duty=.6, lift=.06), dict(stride=1.2, duty=.5, lift=.09)), h, 40, 0.2),
                              dict(stride=.60, duty=.66, lift=.06), dict(stride=1.25, duty=.52, lift=.09)),
    ),
    "fox": dict(
        parts=["M_Fox"], pictures=["Image_12"], size=0.92, triangles=5000, kind=Paws, mouth=((.53, .527), (.615, .500)),
        middle=dict(pelvis=(-.22, .417), spine=(-.066, .43), chest=(.20, .45), neck=(.35, .48), head=(.494, .58), jaw=(.527, .54), muzzle=(.648, .516)),
        arm=[(.263, .373), (.21, .297), (.235, .10), (.264, .048), (.31, .02)], leg=[(-.176, .373), (-.24, .143), (-.143, .04), (-.077, .02)],
        left=dict(arm=[(.263, .373), (.21, .297), (.235, .10), (.264, .048), (.31, .02)], leg=[(-.25, .373), (-.373, .20), (-.35, .045), (-.29, .025)]),
        front=(.055, .235), hind=(.055, -.29), stand=.03,
        move=lambda h: sniffs(hunts(animals.beast_clips(h, (-40, 0, 0), dict(stride=.50, duty=.60, lift=.05), dict(stride=1.6, duty=.28, lift=.11)), h), (-50, -6, -14)),
    ),
    "rabbit": dict(
        parts=["M_Rabbit"], pictures=["Image_29"], size=0.72, triangles=4000, kind=Heavy,
        middle=dict(pelvis=(-.085, .115), spine=(-.075, .20), chest=(-.02, .31), neck=(.055, .42), head=(.10, .49), jaw=(.12, .455), muzzle=(.19, .42)),
        arm=[(.045, .30), (.04, .22), (.065, .045), (.085, .02), (.115, .01)], leg=[(-.12, .10), (.0, .125), (-.085, .035), (.10, .015)],
        front=(.035, .13), hind=(.062, -.10), apart=.055, voxel=.006, soft=10, pose=dict(pelvis=-34, spine=-8, chest=-8, neck=22, head=22), drop=(0, -.02, .05),
        move=lambda h: hops(animals.beast_clips(h, (-24, 6, -8), dict(stride=.3, duty=.6, lift=.03), dict(stride=1.2, duty=.3, lift=.05)), 1.25, .14),
    ),
}


# ---------------------------------------------------------------- out of the pack


def statue(name):
    """The animal alone, looking along +Y, with its feet on the ground."""
    parts = ALL[name]["parts"]
    if parts is None:
        ob = next(o for o in bpy.data.objects if o.type == "MESH" and o.find_armature())
        ob.find_armature().data.pose_position = "REST"
        bpy.context.view_layer.update()
    else:
        ob = next(o for o in bpy.data.objects if o.type == "MESH" and parts[0] in o.data.materials)
    mesh = bpy.data.meshes.new_from_object(ob.evaluated_get(bpy.context.evaluated_depsgraph_get()))
    mesh.transform(ob.matrix_world)
    import bmesh

    bm = bmesh.new()
    bm.from_mesh(mesh)
    if parts:
        keep = [i for i, m in enumerate(mesh.materials) if m.name in parts]
        bmesh.ops.delete(bm, geom=[f for f in bm.faces if f.material_index not in keep], context="FACES")
        # The first picture belongs to the body.
        order = {mesh.materials.find(p): i for i, p in enumerate(parts)}
        for f in bm.faces:
            f.material_index = order[f.material_index]
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    bm.to_mesh(mesh)
    bm.free()
    co = np.empty(len(mesh.vertices) * 3, np.float32)
    mesh.vertices.foreach_get("co", co)
    co = co.reshape(-1, 3)
    low, high = co.min(0), co.max(0)
    mesh.transform(Matrix.Rotation(math.pi, 4, "Z") @ Matrix.Translation((*(-(low + high) / 2)[:2], -low[2])))
    if mesh.has_custom_normals:
        mesh.free_normals_split() if hasattr(mesh, "free_normals_split") else mesh.attributes.remove(mesh.attributes["custom_normal"])
    own = mesh.uv_layers.active.name
    for layer in [l.name for l in mesh.uv_layers if l.name != own]:
        mesh.uv_layers.remove(mesh.uv_layers[layer])
    mesh.uv_layers[0].name = "uv"
    alone = bpy.data.objects.new(name, mesh)
    alone.vertex_groups.clear()
    for o in list(bpy.data.objects):
        if o != alone:
            bpy.data.objects.remove(o)
    bpy.context.scene.collection.objects.link(alone)
    return alone


def points(ob):
    co = np.empty(len(ob.data.vertices) * 3, np.float32)
    ob.data.vertices.foreach_get("co", co)
    return co.reshape(-1, 3).astype(float)


def joints(c, co):
    """Finds the third coordinate: how far to the side each joint is."""
    tall = c["middle"]["pelvis"][1]

    def slab(y, z, reach):
        near = co[(np.abs(co[:, 1] - y) < reach) & (np.abs(co[:, 2] - z) < reach), 0]
        return (near.min(), near.max()) if len(near) else (0.0, 0.0)

    across = c.get("across")
    place = {}
    for bone, (y, z) in c["middle"].items():
        low, high = slab(y, z, 0.07 * tall)
        place[bone] = np.array((across[bone] if across else (low + high) / 2, y, z))
    sides = {}
    for sign, own in ((1, c), (-1, c.get("left", c))):
        out = {}
        for limb, names in LIMBS.items():
            for i, (bone, spot) in enumerate(zip(names, own[limb])):
                y, z = spot[:2]
                if len(spot) == 3:
                    out[bone] = np.array((spot[2], y, z))
                    continue
                if i == 0:
                    # Inside the body.
                    low, high = slab(y, z, 0.06 * tall)
                    out[bone] = np.array(((low + high) / 2 + sign * 0.27 * (high - low), y, z))
                    continue
                r = 0.055 * tall
                near = co[(np.abs(co[:, 1] - y) < 1.4 * r) & (np.abs(co[:, 2] - z) < r)]
                assert len(near), f"nothing at {bone} {y} {z}"
                x = np.sort(near[:, 0])
                gap = np.diff(x)
                if len(gap) and gap.max() > 0.035 * tall:
                    split = x[gap.argmax()] + gap.max() / 2
                    near = near[(near[:, 0] - split) * sign > 0]
                out[bone] = np.array(((near[:, 0].min() + near[:, 0].max()) / 2, y, z))
        sides[sign] = out
    return place, sides


def bind(ob, sk, voxel):
    """Weights of all bones, one row for each vertex."""
    data = bpy.data.armatures.new("bind")
    rig = bpy.data.objects.new("bind", data)
    bpy.context.scene.collection.objects.link(rig)
    kit.activate(rig)
    bpy.ops.object.mode_set(mode="EDIT")
    for i, bone in enumerate(sk.names):
        b = data.edit_bones.new(bone)
        b.head, b.tail = sk.head[i], sk.tail[i]
        if sk.parent[i] >= 0:
            b.parent = data.edit_bones[sk.names[sk.parent[i]]]
        b.use_deform = bone != "jaw"
    bpy.ops.object.mode_set(mode="OBJECT")
    kit.activate(ob)
    ob.select_set(True)
    rig.select_set(True)
    bpy.context.view_layer.objects.active = rig
    bpy.ops.object.parent_set(type="ARMATURE_AUTO")
    w = np.zeros((len(ob.data.vertices), len(sk.names)))
    number = {g.index: sk.names.index(g.name) for g in ob.vertex_groups}
    for v in ob.data.vertices:
        for g in v.groups:
            w[v.index, number[g.group]] = g.weight
    ob.vertex_groups.clear()
    ob.modifiers.clear()
    ob.parent = None
    bpy.data.objects.remove(rig)
    # Loose pieces, like teeth and claws, move with the closest part of the body, as a whole.
    co = points(ob)
    from mathutils.kdtree import KDTree

    def closest(rows):
        tree = KDTree(int(rows.sum()))
        for i in np.nonzero(rows)[0]:
            tree.insert(co[i], int(i))
        tree.balance()
        return lambda p: tree.find(p)[1:]

    lost = w.sum(1) < 1e-3
    if lost.mean() > 0.5:
        # Blender gives up on some meshes. A closed skin around it always works.
        around = ob.copy()
        around.data = ob.data.copy()
        bpy.context.scene.collection.objects.link(around)
        kit.activate(around)
        around.data.remesh_voxel_size = voxel * np.ptp(co[:, 2])
        bpy.ops.object.voxel_remesh()
        inner = bind(around, sk, voxel)
        shell = points(around)
        tree = KDTree(len(shell))
        for i, p in enumerate(shell):
            tree.insert(p, i)
        tree.balance()
        for i, p in enumerate(co):
            near = tree.find_n(p, 4)
            share = np.array([1 / (d + 1e-4) for _, _, d in near])
            w[i] = share @ inner[[n for _, n, _ in near]] / share.sum()
        bpy.data.objects.remove(around)
        lost[:] = False
    piece = pieces(ob)
    numbers, sizes = np.unique(piece, return_counts=True)
    body = np.isin(piece, numbers[sizes > 0.04 * len(co)]) & ~lost
    find = closest(body)
    for p, size in zip(numbers, sizes):
        own = np.nonzero(piece == p)[0]
        if size <= 0.04 * len(co) or lost[own].all():
            w[own] = w[min((find(co[i]) for i in own[:: max(1, size // 200)]), key=lambda n: n[1])[0]]
        else:
            for i in own[lost[own]]:
                w[i] = w[find(co[i])[0]]
    print(f"    {int(lost.sum())} of {len(w)} vertices had no bone", flush=True)
    return w / w.sum(1, keepdims=True)


def own_legs(ob, co, w, sk, high):
    """Feet that touch each other stay with their own leg."""
    limbs = [f"{n}.{s}" for s in "RL" for n in ("arm", "thigh")]
    chains = [[sk.index(f"{b}.{l[-1]}") for b in ((LIMBS["arm"][:4]) if l[0] == "a" else LIMBS["leg"][:3])] for l in limbs]
    high = high or 0.92 * min(sk.head[c[1]][2] for c in chains)
    low = co[:, 2] < high
    piece = pieces(ob, low)
    for p in np.unique(piece[low]):
        own = np.nonzero((piece == p) & low)[0]
        share = [w[np.ix_(own, c)].sum() for c in chains]
        if sum(share) < 0.6 * len(own):
            continue
        best = chains[int(np.argmax(share))]
        # A loose claw goes where its closest neighbours with a leg went.
        mine = w[np.ix_(own, best)]
        empty = mine.sum(1) < 1e-3
        if empty.any():
            d = np.stack([np.linalg.norm(co[own[empty]] - sk.head[b], axis=1) for b in best], 1)
            mine[empty] = np.eye(len(best))[d.argmin(1)]
        w[own] = 0
        w[np.ix_(own, best)] = mine / mine.sum(1, keepdims=True)
    return w


def pieces(ob, only=None):
    """A number for each vertex, the same for all that hang together."""
    edges = np.empty(len(ob.data.edges) * 2, np.int32)
    ob.data.edges.foreach_get("vertices", edges)
    a, b = edges.reshape(-1, 2).T
    if only is not None:
        both = only[a] & only[b]
        a, b = a[both], b[both]
    label = np.arange(len(ob.data.vertices))
    while True:
        low = np.minimum(label[a], label[b])
        new = label.copy()
        np.minimum.at(new, a, low)
        np.minimum.at(new, b, low)
        new = new[new]
        if (new == label).all():
            return label
        label = new


def upright(c, co, w, sk):
    """Puts it on its feet, straight and with all legs below it. Also gives the new joints."""
    pose = c.get("pose", {})
    count = len(sk.names)
    turn, at = [None] * count, [None] * count
    for i, name in enumerate(sk.names):
        p = sk.parent[i]
        if name in c["middle"]:
            d = sk.tail[i] - sk.head[i]
            yaw = math.degrees(math.atan2(d[0], d[1])) if abs(d[1]) > 1e-4 and not c.get("curve") else 0
            total = 0.0
            q = i
            while q >= 0:
                total += pose.get(sk.names[q], 0)
                q = sk.parent[q]
            turn[i] = kit.rotation((total, 0, 0)) @ kit.rotation((0, 0, yaw))
            at[i] = np.array((0, *sk.head[i][1:])) + np.array(c.get("drop", (0, 0, 0))) if p < 0 else at[p] + turn[p] @ (sk.head[i] - sk.head[p])
        else:
            turn[i] = turn[p].copy()
            at[i] = at[p] + turn[p] @ (sk.head[i] - sk.head[p])
    for s, sign in motion.SIDES:
        for upper, lower, end, where, bend in [("thigh", "shin", "foot", c["hind"], sk.bends[0]), ("arm", "forearm", "hand", c["front"], sk.bends[1])]:
            a, b, e = (sk.index(f"{n}.{s}") for n in (upper, lower, end))
            both = [sk.head[sk.index(f"{end}.{t}")][2] for t in "RL"]
            goal = np.array((sign * where[0], where[1], sum(both) / 2)) - sk.head[e]
            sk._reach(turn, at, a, b, e, (*goal, 0), bend)
    new = np.zeros_like(co)
    for i in range(count):
        new += w[:, i : i + 1] * ((co - sk.head[i]) @ turn[i].T + at[i])
    ends = {}
    for i, name in enumerate(sk.names):
        ends[name] = (at[i], at[i] + turn[i] @ (sk.tail[i] - sk.head[i]))
    flip = np.array((-1, 1, 1))
    j = {n: ends[n][0] * (0, 1, 1) for n in ("pelvis", "spine", "chest", "neck", "head", "jaw")}
    j["muzzle"] = ends["head"][1] * (0, 1, 1)
    for names in LIMBS.values():
        for n in names[:-1]:
            j[n] = (ends[n + ".R"][0] + ends[n + ".L"][0] * flip) / 2
        j[names[-1]] = (ends[names[-2] + ".R"][1] + ends[names[-2] + ".L"][1] * flip) / 2
    ground = np.percentile(new[:, 2], 0.2)
    new[:, 2] -= ground
    for n in j:
        j[n] = (j[n] - (0, 0, ground)) * c["size"]
    return new * c["size"], j


class Found(motion.Skeleton):
    """Both sides as they are, instead of one and its mirror image."""

    def __init__(self, c, place, sides):
        super().__init__({**place, **sides[1]})
        self.bends = c["kind"].bends
        for s, sign in motion.SIDES:
            for names in LIMBS.values():
                for a, b in zip(names, names[1:]):
                    i = self.index(f"{a}.{s}")
                    self.head[i], self.tail[i] = np.array(sides[sign][a], float), np.array(sides[sign][b], float)


def animal(name, pack):
    c = ALL[name]
    bpy.ops.wm.read_factory_settings(use_empty=True)
    bpy.context.scene.render.fps = art.FPS
    if pack.endswith(".blend"):
        bpy.ops.wm.open_mainfile(filepath=pack)
    else:
        bpy.ops.import_scene.fbx(filepath=pack)
    ob = statue(name)
    kit.activate(ob)
    fewer = ob.modifiers.new("fewer", "DECIMATE")
    fewer.ratio = min(1.0, c["triangles"] / sum(len(p.vertices) - 2 for p in ob.data.polygons))
    fewer.use_collapse_triangulate = True
    bpy.ops.object.modifier_apply(modifier="fewer")
    co = points(ob)
    if c.get("curve"):
        y, x = np.array(c["curve"]).T
        co[:, 0] -= np.interp(co[:, 1], y, x)
        ob.data.vertices.foreach_set("co", co.astype(np.float32).ravel())
        ob.data.update()
    place, sides = joints(c, co)
    sk = Found(c, place, sides)
    w = bind(ob, sk, c.get("voxel", 0.016))
    if c.get("mouth"):
        a, b = (np.array(p) for p in c["mouth"])
        d = (b - a) / np.linalg.norm(b - a)
        below = (co[:, 1] - a[0]) * d[1] - (co[:, 2] - a[1]) * d[0]
        soft = 0.012 * place["pelvis"][2]
        jaw = step(-0.3 * soft, soft, below) * step(-2.0 * soft, 3.0 * soft, (co[:, 1:] - a) @ d) * (w[:, sk.index("head")] > 0.4)
        w = w * (1 - jaw[:, None])
        w[:, sk.index("jaw")] += jaw
    w = own_legs(ob, co, w, sk, c.get("apart"))
    if c.get("soft"):
        edges = np.empty(len(ob.data.edges) * 2, np.int32)
        ob.data.edges.foreach_get("vertices", edges)
        a, b = edges.reshape(-1, 2).T
        for _ in range(c["soft"]):
            total, count = w.copy(), np.ones((len(w), 1))
            np.add.at(total, a, w[b])
            np.add.at(total, b, w[a])
            np.add.at(count, a, 1)
            np.add.at(count, b, 1)
            w = total / count
    new, j = upright(c, co, w, sk)
    ob.data.vertices.foreach_set("co", new.astype(np.float32).ravel())
    ob.data.update()
    for p in ob.data.polygons:
        p.use_smooth = True
    return ob, w, c["kind"](j), c["move"](j["pelvis"][2])


# ---------------------------------------------------------------- pictures and files


def pixels(name, pack, size):
    """A picture of the pack as sRGB from 0 to 1, the top row first."""
    folder = os.path.join(os.path.dirname(pack), "textures")
    image = bpy.data.images.load(os.path.join(folder, name + ".png"))
    image.colorspace_settings.name = "Non-Color"
    image.alpha_mode = "CHANNEL_PACKED"
    if image.size[0] != size:
        image.scale(size, size)
    out = np.empty(size * size * 4, np.float32)
    image.pixels.foreach_get(out)
    return out.reshape(size, size, 4)[::-1, :, :3]


def paint(name, ob, pack):
    """Puts its pictures into one, and makes the other two from it."""
    c = ALL[name]
    full = 1024 if name in art.WHOLE else 512
    share = 1.0 if len(c["pictures"]) == 1 else 0.81
    body = round(full * share)
    small = round(full * 0.18)
    whole = np.zeros((full, full, 3), np.float32)
    first = pixels(c["pictures"][0], pack, body)
    whole[:] = np.median(first.reshape(-1, 3), 0)
    whole[full - body :, :body] = first
    count = len(ob.data.loops)
    uv = np.empty(count * 2, np.float32)
    layer = ob.data.uv_layers["uv"].data
    layer.foreach_get("uv", uv)
    uv = uv.reshape(-1, 2)
    uv -= np.floor(uv + 1e-4 * np.sign(0.5 - uv)) * ((uv < -1e-3) | (uv > 1.001))
    if len(c["pictures"]) > 1:
        whole[:small, full - small :] = pixels(c["pictures"][1], pack, small)
        slot = np.empty(len(ob.data.polygons), np.int32)
        ob.data.polygons.foreach_get("material_index", slot)
        total = np.empty(len(ob.data.polygons), np.int32)
        ob.data.polygons.foreach_get("loop_total", total)
        extra = np.repeat(slot, total) == 1
        uv[~extra] *= body / full
        uv[extra] = uv[extra] * small / full + [1 - small / full, 1 - small / full]
        ob.data.polygons.foreach_set("material_index", np.zeros(len(slot), np.int32))
    if c.get("flip"):
        uv[:, 1] = 1 - uv[:, 1]
    layer.foreach_set("uv", uv.ravel())
    # Fur is higher where it is brighter.
    grey = whole @ np.array((0.3, 0.6, 0.1), np.float32)
    around = grey.copy()
    for shift in (1, 2, 4):
        around = sum(np.roll(around, s, a) for s in (-shift, shift) for a in (0, 1)) / 4
    height = np.clip(grey - around, -0.15, 0.15) * 2.6
    dx = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) / 2
    dy = (np.roll(height, 1, 0) - np.roll(height, -1, 0)) / 2
    n = np.stack([-dx * 2, -dy * 2, np.ones_like(dx)], -1)
    n /= np.linalg.norm(n, axis=-1, keepdims=True)
    path = os.path.join(art.TEXTURES, "skins", name)
    art.write_png(path + "_color.png", whole)
    art.write_png(path + "_normal.png", n * 0.5 + 0.5)
    rough = c.get("rough", 0.86) - 0.25 * np.clip(grey - 0.55, 0, 1)
    art.write_png(path + "_rough.png", rough[..., None])


def rig(ob, w, sk, clips):
    data = bpy.data.armatures.new(ob.name + "_rig")
    arm = bpy.data.objects.new(ob.name + "_rig", data)
    bpy.context.scene.collection.objects.link(arm)
    kit.activate(arm)
    bpy.ops.object.mode_set(mode="EDIT")
    for i, bone in enumerate(sk.names):
        b = data.edit_bones.new(bone)
        b.head, b.tail = sk.head[i], sk.tail[i]
        if sk.parent[i] >= 0:
            b.parent = data.edit_bones[sk.names[sk.parent[i]]]
    bpy.ops.object.mode_set(mode="OBJECT")
    best = np.argsort(-w, 1)[:, :4]
    for i, bone in enumerate(sk.names):
        group = ob.vertex_groups.new(name=bone)
        for v in np.nonzero((best == i).any(1) & (w[:, i] > 0.01))[0]:
            group.add([int(v)], float(w[v, i]), "REPLACE")
    ob.parent = arm
    ob.modifiers.new("rig", "ARMATURE").object = arm
    rest = [data.bones[n].matrix_local.to_quaternion() for n in sk.names]
    arm.animation_data_create()
    for clip, seconds, _, _, pose in clips:
        action = bpy.data.actions.new(clip)
        action.use_fake_user = True
        arm.animation_data.action = action
        frames = max(2, round(seconds * art.FPS))
        before = {}
        for frame in range(frames + 1):
            turn, at = sk.solve(pose(frame / frames))
            turn = [Matrix(m.tolist()).to_quaternion() for m in turn]
            for i, bone in enumerate(sk.names):
                pb, p = arm.pose.bones[bone], sk.parent[i]
                pb.rotation_mode = "QUATERNION"
                local = turn[i] if p < 0 else turn[p].inverted() @ turn[i]
                q = rest[i].inverted() @ local @ rest[i]
                if i in before and q.dot(before[i]) < 0:
                    q.negate()
                before[i] = q.copy()
                pb.rotation_quaternion = q
                pb.keyframe_insert("rotation_quaternion", frame=frame)
                if p < 0:
                    pb.location = rest[i].inverted() @ Vector((at[i] - sk.head[i]).tolist())
                    pb.keyframe_insert("location", frame=frame)
    return arm


def draft(folder, name, ob, arm, clips, pack):
    """The movements from the side and one from the front."""
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_WORKBENCH"
    scene.display.shading.light, scene.display.shading.color_type = "STUDIO", "TEXTURE"
    scene.view_settings.view_transform = "Standard"
    scene.render.resolution_x = scene.render.resolution_y = 320
    scene.render.film_transparent = True
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    scene.collection.objects.link(camera)
    scene.camera = camera
    camera.data.type = "ORTHO"
    co = points(ob)
    size = max(np.ptp(co[:, 1]), np.ptp(co[:, 2])) * 1.2
    camera.data.ortho_scale = size
    frames = {c[0]: round(c[1] * art.FPS) for c in clips}
    shots = [("idle", 0, 90), ("idle", 0, 25), ("idle", 0, 200), ("search", .4, 90), ("walk", 0, 90), ("walk", .25, 90), ("walk", .6, 60), ("run", .1, 90), ("run", .4, 90),
             ("run", .75, 90), ("charge", 1, 60), ("swipe", .35, 60), ("swipe", .5, 60), ("die", 1, 40)]
    for i, (clip, t, angle) in enumerate(shots):
        action = bpy.data.actions[clip]
        arm.animation_data.action = action
        arm.animation_data.action_slot = action.slots[0]
        scene.frame_set(round(frames[clip] * t))
        a = math.radians(angle)
        d = Vector((math.sin(a), math.cos(a), 0.12)).normalized()
        middle = Vector((0, float(co[:, 1].min() + co[:, 1].max()) / 2, size * 0.40))
        camera.location = middle + d * 20
        camera.rotation_euler = d.to_track_quat("Z", "Y").to_euler()
        scene.render.filepath = os.path.join(folder, f"{name}.{i}.png")
        bpy.ops.render.render(write_still=True)
    import build

    build.sheet(os.path.join(folder, name), len(shots), 7)


def main():
    args = sys.argv[sys.argv.index("--") + 1 :]
    pack, args = args[0], args[1:]
    folder = None
    if args and args[0] == "--draft":
        folder, args = args[1], args[2:]
    for name in args or ALL:
        ob, w, sk, clips = animal(name, pack)
        where = os.environ.get("PACK_PICTURES") or pack
        paint(name, ob, where)
        ob.data.materials.clear()
        ob.data.materials.append(art.look(name, "skins"))
        arm = rig(ob, w, sk, clips)
        print(f"  {name}: {len(ob.data.polygons)} triangles, hips at {sk.head[0].round(2)}, head at {sk.head[4].round(2)}", flush=True)
        if folder:
            draft(folder, name, ob, arm, clips, pack)
            continue
        art.save_fbx(os.path.join(art.folder(name), name + ".fbx"), [arm, ob])
        motions = art.read_json(art.MOTIONS)
        motions[name] = {clip: {"loops": bool(loops), "metres": round(metres, 4)} for clip, _, loops, metres, _ in clips}
        with open(art.MOTIONS, "w", encoding="utf-8", newline="\n") as f:
            json.dump(motions, f, indent=2)
            f.write("\n")


if __name__ == "__main__":
    main()

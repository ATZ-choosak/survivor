"""Makes the hand of the player from a scanned or generated left hand:
`blender --background --python tools/blender/player_hand.py -- hand.glb [draft-folder]`.

Closes and lengthens the cut arm, puts it into a sleeve, gives it bones and movements, and writes
art/models/tools/hand.fbx, art/textures/skins/hand_*.png and the entry in motions.json, over what
is there. With a folder it only writes pictures of the poses to it. Afterwards run cook.py.

In the file the left hand closes around an upright handle through the origin and points along +Y.
"""

import json
import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bmesh
import bpy
import numpy as np
from mathutils import Matrix, Quaternion, Vector
from mathutils.bvhtree import BVHTree

import art
import kit

V = Vector
SIZE = 1024
# Metres per unit of the source, which makes the hand 19 cm long.
SCALE = 0.28
# Joints in the source, from the knuckle to the tip.
JOINTS = {
    "thumb": [(0.030, 0.062, 0.385), (0.178, 0.088, 0.450), (0.259, 0.138, 0.547), (0.319, 0.160, 0.637)],
    "index": [(0.068, 0.050, 0.629), (0.123, 0.084, 0.773), (0.152, 0.122, 0.860), (0.178, 0.142, 0.943)],
    "middle": [(-0.030, 0.056, 0.638), (0.005, 0.099, 0.806), (0.019, 0.139, 0.901), (0.033, 0.166, 0.995)],
    "ring": [(-0.104, 0.070, 0.626), (-0.094, 0.111, 0.788), (-0.091, 0.153, 0.874), (-0.088, 0.180, 0.964)],
    "little": [(-0.192, 0.084, 0.594), (-0.211, 0.108, 0.720), (-0.226, 0.137, 0.792), (-0.242, 0.159, 0.874)],
}
WRIST = (-0.105, 0.037, 0.335)
# The picture has lost its color along this line on the outside of the wrist.
MEND = V((0, -0.030, 0.335)), V((0, -0.135, 0.080))
FINGERS = list(JOINTS)
# Half as thick as the three parts of a finger, in metres.
THICK = {"thumb": (0.0150, 0.0128, 0.0105), "index": (0.0115, 0.0108, 0.0092), "middle": (0.0115, 0.0110, 0.0092), "ring": (0.0110, 0.0100, 0.0086), "little": (0.0095, 0.0085, 0.0076)}
# How far the handle leans from straight across the palm towards the fingertips.
SLANT = math.radians(17)
HANDLE = 0.0195
ARM = 0.40
# The cloth goes on to the shoulder, so that a stretched arm does not end in the picture.
SHOULDER = 0.80
FPS = art.FPS


def smooth(a, b, x):
    t = np.clip((np.asarray(x, float) - a) / (b - a), 0, 1)
    return t * t * (3 - 2 * t)


# ---------------------------------------------------------------- mesh


def load(path):
    """The welded hand around the handle, its joints, and the middle of the wrist."""
    kit.reset()
    bpy.ops.import_scene.gltf(filepath=path)
    ob = next(o for o in bpy.data.objects if o.type == "MESH")
    bm = bmesh.new()
    bm.from_mesh(ob.data)
    bm.transform(ob.matrix_world)
    bmesh.ops.remove_doubles(bm, verts=bm.verts, dist=1e-5)
    mend = bm.verts.layers.float.new("mend")
    for v in bm.verts:
        a, b = MEND
        t = min(max((v.co - a).dot(b - a) / (b - a).length_squared, 0), 1)
        far = (v.co - a.lerp(b, t)).yz.length
        v[mend] = float(1 - smooth(0.045, 0.085, far)) if v.co.x < -0.09 else 0.0
    joints = {f: [V(p) for p in j] for f, j in JOINTS.items()}
    wrist = V(WRIST)
    knuckles = sum((joints[f][0] for f in FINGERS[1:]), V()) / 4
    ahead = (knuckles - wrist).normalized()
    across = joints["index"][0] - joints["little"][0]
    across = (across - ahead * across.dot(ahead)).normalized()
    palm = ahead.cross(across)
    up = across * math.cos(SLANT) + ahead * math.sin(SLANT)
    front = up.cross(palm)
    # Rows are the axes of the new frame.
    turn = Matrix((palm, front, up)).to_4x4()
    start = knuckles - ahead * 0.062
    place = Matrix.Scale(SCALE, 4) @ turn @ Matrix.Translation(-start)
    # Moves the palm back until the handle just touches it.
    bm.transform(place)
    near = np.array([v.co for v in bm.verts if abs(v.co.z) < 0.04 and v.co.y < 0.012 and v.co.x < 0.06])
    low, high = 0.0, 0.08
    for _ in range(30):
        back = (low + high) / 2
        if np.hypot(near[:, 0] - back, near[:, 1]).min() < HANDLE * 0.96:
            low = back
        else:
            high = back
    place = Matrix.Translation((-high, 0, 0)) @ place
    bm.transform(Matrix.Translation((-high, 0, 0)))
    joints = {f: [place @ p for p in j] for f, j in joints.items()}
    material = ob.data.materials[0]
    image = next(n.image for n in material.node_tree.nodes if n.type == "TEX_IMAGE")
    return bm, joints, place @ wrist, image


def loops(bm):
    """The open rims, each in order."""
    left, out = {e for e in bm.edges if e.is_boundary}, []
    while left:
        edge = left.pop()
        rim = [edge.verts[0], edge.verts[1]]
        while True:
            following = next((e for e in rim[-1].link_edges if e in left), None)
            if following is None:
                break
            left.discard(following)
            rim.append(following.other_vert(rim[-1]))
        out.append(rim[:-1] if rim[0] is rim[-1] else rim)
    return sorted(out, key=len)


def lengthen(bm, wrist):
    """Goes on from the rim of the arm. Returns the direction of the arm and where the rim was."""
    # Drops the ragged end first.
    *holes, rim = loops(bm)
    for hole in holes:
        if len(hole) >= 3:
            bmesh.ops.contextual_create(bm, geom=hole)
    middle = sum((v.co for v in rim), V()) / len(rim)
    way = (middle - wrist).normalized()
    cut = (middle - wrist).length - 0.012
    bmesh.ops.bisect_plane(bm, geom=bm.verts[:] + bm.edges[:] + bm.faces[:], plane_co=wrist + way * cut, plane_no=way, clear_outer=True)
    rim = loops(bm)[-1]
    middle = sum((v.co for v in rim), V()) / len(rim)
    way = (middle - wrist).normalized()
    cut = (middle - wrist).length
    side = (rim[0].co - middle)
    side = (side - way * side.dot(way)).normalized()
    other = way.cross(side)
    shape = [((v.co - middle).dot(side), (v.co - middle).dot(other)) for v in rim]
    size = sum(math.hypot(*s) for s in shape) / len(shape)
    before = rim
    uv = bm.loops.layers.uv.active
    for step in range(1, 13):
        far = 0.0145 * step
        round_ = float(smooth(0, 0.10, far))
        grow = 1 + 0.30 * float(smooth(0.0, 0.17, far))
        ring = []
        for (a, b), v in zip(shape, rim):
            here = math.hypot(a, b)
            keep = (1 - round_) + round_ * size / here
            ring.append(bm.verts.new(middle + way * (far + (v.co - middle).dot(way) * (1 - round_)) + (side * a + other * b) * keep * grow))
        n = len(ring)
        for i in range(n):
            face = bm.faces.new((before[i], before[(i + 1) % n], ring[(i + 1) % n], ring[i]))
            face.smooth = True
        before = ring
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    return way, cut, size


def sleeve(wrist, way, start, size):
    """A rolled cuff and the cloth behind it, open towards the hand."""
    side = way.cross(V((1, 0, 0))).normalized()
    other = way.cross(side)
    a, r = start, size * 1.30
    # Along the arm and away from it: from inside the opening, over the roll, to the elbow.
    path = [(a + 0.050, r + 0.001), (a + 0.022, r + 0.003), (a + 0.006, r + 0.0045), (a, r + 0.008), (a + 0.003, r + 0.0125), (a + 0.012, r + 0.0150),
            (a + 0.024, r + 0.0150), (a + 0.033, r + 0.0130), (a + 0.036, r + 0.0095), (a + 0.040, r + 0.0080)]
    path += [(a + 0.040 + (ARM - a - 0.040) * t, r + 0.0085 + 0.020 * t) for t in np.linspace(0.06, 1, 22)]
    path += [(ARM + (SHOULDER - ARM) * t, r + 0.0285 + 0.020 * t) for t in np.linspace(0, 1, 23)[1:]]
    path.append((SHOULDER + 0.004, 0.002))
    n = 72
    at = []
    for u, out in path:
        angle = np.arange(n) * math.tau / n
        behind = smooth(a + 0.035, a + 0.07, u)
        folds = 0.0030 * np.sin(u * 150 + 1.3 * np.sin(angle * 2 + 0.6) + 0.7 * np.sin(angle * 3)) + 0.0022 * np.sin(angle * 5 + u * 60)
        roll = 0.0012 * np.sin(angle * 4 + u * 90) + 0.0008 * np.sin(angle * 11 + 2)
        radius = out + (folds * behind + roll * (1 - behind)) * (out > r + 0.004)
        for t, k in zip(angle, radius):
            at.append(wrist + way * (u + 0.0016 * math.sin(3 * t + 1) * (1 - behind)) + (side * math.cos(t) + other * math.sin(t)) * k)
    faces = [(i * n + j, i * n + (j + 1) % n, (i + 1) * n + (j + 1) % n, (i + 1) * n + j) for i in range(len(path) - 1) for j in range(n)]
    mesh = bpy.data.meshes.new("sleeve")
    mesh.from_pydata([tuple(p) for p in at], [], faces)
    bm = bmesh.new()
    bm.from_mesh(mesh)
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    # They point away from the arm on the outside.
    outer = max(bm.faces, key=lambda f: ((f.calc_center_median() - wrist) - way * (f.calc_center_median() - wrist).dot(way)).length)
    middle = outer.calc_center_median() - wrist
    if outer.normal.dot(middle - way * middle.dot(way)) < 0:
        bmesh.ops.reverse_faces(bm, faces=bm.faces)
    bm.to_mesh(mesh)
    bm.free()
    for p in mesh.polygons:
        p.use_smooth = True
    ob = bpy.data.objects.new("sleeve", mesh)
    bpy.context.scene.collection.objects.link(ob)
    return ob


# ---------------------------------------------------------------- bones


def bones(joints, wrist, way):
    """Name, parent, head and tail."""
    out = [("forearm", None, wrist + way * 0.27, wrist), ("hand", "forearm", wrist, joints["middle"][0])]
    for finger in FINGERS:
        parent = "hand"
        for i in range(3):
            out.append((f"{finger}{i + 1}", parent, joints[finger][i], joints[finger][i + 1]))
            parent = f"{finger}{i + 1}"
    return out


def rig(skin, cloth, layout, wrist, way):
    data = bpy.data.armatures.new("rig")
    ob = bpy.data.objects.new("rig", data)
    bpy.context.scene.collection.objects.link(ob)
    kit.activate(ob)
    bpy.ops.object.mode_set(mode="EDIT")
    for name, parent, head, tail in layout:
        bone = data.edit_bones.new(name)
        bone.head, bone.tail = head, tail
        bone.align_roll(V((1, 0, 0)))
        if parent:
            bone.parent = data.edit_bones[parent]
    bpy.ops.object.mode_set(mode="OBJECT")
    kit.activate(skin)
    skin.select_set(True)
    ob.select_set(True)
    bpy.context.view_layer.objects.active = ob
    bpy.ops.object.parent_set(type="ARMATURE_AUTO")
    names = [b[0] for b in layout]
    w = np.zeros((len(skin.data.vertices), len(names)))
    group = [names.index(g.name) for g in skin.vertex_groups]
    for v in skin.data.vertices:
        for g in v.groups:
            w[v.index, group[g.group]] = g.weight
    at = np.array([v.co for v in skin.data.vertices])
    # The wrist bends softly over a few centimetres, and nothing on the arm follows a finger.
    along = (at - np.array(wrist)) @ np.array(way)
    arm = smooth(-0.022, 0.030, along)
    rest = w[:, 1:].copy()
    lost = rest.sum(1) < 1e-4
    rest[lost, 0] = 1
    rest /= rest.sum(1, keepdims=True)
    w = np.concatenate([arm[:, None], rest * (1 - arm)[:, None]], 1)
    skin.vertex_groups.clear()
    for i, name in enumerate(names):
        g = skin.vertex_groups.new(name=name)
        for v in np.nonzero(w[:, i] > 0.004)[0]:
            g.add([int(v)], float(w[v, i]), "REPLACE")
    g = cloth.vertex_groups.new(name="forearm")
    g.add(list(range(len(cloth.data.vertices))), 1.0, "REPLACE")
    print(f"  {int(lost.sum())} vertices without a bone", flush=True)
    return ob


# ---------------------------------------------------------------- poses

# A pose turns every bone at its joint, as seen in the open hand, on top of what its parent does.
turned = lambda axis, degrees: Quaternion(axis, math.radians(degrees))


class Hand:
    def __init__(self, joints):
        self.joints = joints
        self.palm = V((1, 0, 0))
        self.bend = {f: [(b - a).cross(self.palm).normalized() for a, b in zip(j, j[1:])] for f, j in joints.items()}
        # The thumb closes across the palm.
        t = joints["thumb"]
        self.close = (t[2] - t[0]).cross(V((0.75, 0.25, -0.75))).normalized()
        self.bend["thumb"] = [self.close] * 3

    def where(self, finger, turns):
        """The joints of a finger after its three turns."""
        rest = self.joints[finger]
        now, all_ = [rest[0]], Quaternion()
        for i in range(3):
            all_ = all_ @ turns[i]
            now.append(now[-1] + all_ @ (rest[i + 1] - rest[i]))
        return now

    def flex(self, finger, degrees, spread=0.0):
        turns = [turned(a, d) for a, d in zip(self.bend[finger], degrees)]
        turns[0] = turned(self.palm, spread) @ turns[0]
        return turns

    def wrap(self, finger, radius, most=(88, 100, 70), spread=0.0):
        """Bends one joint after the other until the finger lies on the handle."""
        degrees = [0.0, 0.0, 0.0]
        for i in range(3):
            for d in np.arange(0, most[i] + 0.1, 1.0):
                degrees[i] = float(d)
                p = self.where(finger, self.flex(finger, degrees, spread))
                q = [p[i].lerp(p[i + 1], t) for t in np.linspace(0.35, 1, 8)]
                if min(math.hypot(x.x, x.y) for x in q) < radius + THICK[finger][i] * 0.93:
                    break
        return self.flex(finger, degrees, spread)

    def oppose(self, radius, others, goal, seed=1):
        """The thumb around the handle, with its tip near `goal` and clear of the other fingers."""
        rng = np.random.default_rng(seed)
        j = self.joints["thumb"]
        along = (j[1] - j[0]).normalized()
        aside = along.cross(self.close)
        fixed = [(a.lerp(b, t), THICK[f][i]) for f, turns in others.items() for i, (a, b) in enumerate(zip(self.where(f, turns), self.where(f, turns)[1:])) for t in np.linspace(0, 1, 6)]
        fat, points = np.array([r for _, r in fixed]), np.array([p for p, _ in fixed])

        def turns(x):
            first = turned(self.close, x[0]) @ turned(aside, x[1]) @ turned(along, x[2])
            return [first, turned(self.close, x[3]), turned(self.close, x[4])]

        def cost(x):
            p = self.where("thumb", turns(x))
            total = 9.0 * (p[3] - goal).length / 0.02
            for i in range(3):
                for t in np.linspace(0.3 if i == 0 else 0.0, 1, 6):
                    q = p[i].lerp(p[i + 1], t)
                    thick = THICK["thumb"][i]
                    if radius > 0:
                        total += 500 * max(0, radius + thick * 0.90 - math.hypot(q.x, q.y)) / 0.01
                    if i:
                        total += 120 * float(np.maximum(0, fat + thick - np.linalg.norm(points - np.array(q), axis=1)).max()) / 0.01
            return total + 0.0016 * (x[0] ** 2 + x[1] ** 2 + 2.5 * x[2] ** 2 + 0.6 * x[3] ** 2 + 0.6 * x[4] ** 2)

        low, high = np.array([-35, -45, -35, -8, -8]), np.array([60, 45, 35, 55, 70])
        best = np.zeros(5)
        value = cost(best)
        for i in range(2600):
            size = 26 * (1 - i / 2600) ** 1.5 + 1
            x = np.clip(best + rng.normal(0, size, 5), low, high)
            c = cost(x)
            if c < value:
                best, value = x, c
        print("  thumb", best.round().astype(int), round(value, 1), flush=True)
        return turns(best)

    def grip(self, radius, trigger=None):
        pose = {f: self.wrap(f, radius) for f in FINGERS[1:]}
        if trigger:
            pose["index"] = self.flex("index", trigger)
        tip = self.where("middle", pose["middle"])[2]
        goal = V((radius * 0.7 + 0.008, radius * 0.75 + 0.008, self.joints["index"][0].z + 0.012))
        goal = V((goal.x, goal.y, max(goal.z, tip.z + 0.02)))
        pose["thumb"] = self.oppose(radius, pose, goal)
        return pose


def mixed(a, b, share):
    return {f: [p.slerp(q, share) for p, q in zip(a[f], b[f])] for f in FINGERS}


def poses(hand):
    flex = lambda table, thumb: {f: hand.flex(f, *t) for f, t in zip(FINGERS[1:], table)} | {"thumb": thumb}
    thumb = lambda a, b, c: [turned(hand.close, d) for d in (a, b, c)]
    out = {"open": {f: [Quaternion()] * 3 for f in FINGERS}}
    out["relaxed"] = flex([((20, 24, 14), -3), ((27, 30, 17), 0), ((32, 34, 19), 3), ((36, 36, 20), 7)], thumb(14, 10, 12))
    out["stretched"] = flex([((2, 4, 2), 4), ((0, 3, 2), 0), ((2, 4, 2), -3), ((4, 6, 3), -8)], thumb(-10, -2, 0))
    out["cradle"] = flex([((16, 24, 14), -4), ((18, 26, 15), 0), ((21, 27, 16), 4), ((26, 28, 16), 9)], thumb(4, 8, 14))
    out["grip"] = hand.grip(HANDLE)
    out["squeezed"] = hand.grip(HANDLE - 0.0025)
    out["loose"] = hand.grip(HANDLE + 0.0045)
    out["stock"] = hand.grip(0.0235, trigger=(34, 40, 16))
    out["pull"] = out["stock"] | {"index": hand.flex("index", (40, 66, 30))}
    out["round"] = hand.grip(0.034)
    fist = {f: hand.flex(f, (80, 98, 62)) for f in FINGERS[1:]}
    fist["thumb"] = hand.oppose(0, fist, hand.where("middle", fist["middle"])[1] + V((0.016, 0.012, 0.012)))
    out["fist"] = fist
    pinch = flex([((52, 46, 24), 0), ((60, 52, 28), 0), ((66, 58, 30), 2), ((70, 60, 32), 5)], None)
    pinch["thumb"] = hand.oppose(0, {f: pinch[f] for f in ("index", "middle")}, hand.where("index", pinch["index"])[3] + V((-0.004, -0.012, 0.004)))
    out["pinch"] = pinch
    return out


# Seconds, whether it goes round and round, and the poses at which share of it. The game knows the
# movements by these names.
def movements(p):
    slightly = lambda a, b, share: mixed(p[a], p[b], share)
    return {
        "idle": (4.0, True, [(0, p["relaxed"]), (0.3, slightly("relaxed", "cradle", 0.45)), (0.62, slightly("relaxed", "grip", 0.12)), (1, p["relaxed"])]),
        "grip": (5.0, True, [(0, p["grip"]), (0.42, p["grip"]), (0.52, slightly("grip", "loose", 0.55)), (0.62, slightly("grip", "squeezed", 0.5)), (0.8, p["grip"]), (1, p["grip"])]),
        # Winds up until 0.63 of it, where the blow lands.
        "swing": (0.6, False, [(0, p["grip"]), (0.25, p["loose"]), (0.55, p["squeezed"]), (0.75, p["squeezed"]), (1, p["grip"])]),
        "punch": (0.6, False, [(0, p["relaxed"]), (0.3, p["fist"]), (0.75, p["fist"]), (1, p["relaxed"])]),
        "aim": (4.0, True, [(0, p["stock"]), (0.5, slightly("stock", "pull", 0.18)), (1, p["stock"])]),
        "shoot": (0.6, False, [(0, p["stock"]), (0.50, slightly("stock", "pull", 0.5)), (0.60, p["pull"]), (0.72, p["pull"]), (1, p["stock"])]),
        "cradle": (4.0, True, [(0, p["cradle"]), (0.5, slightly("cradle", "relaxed", 0.25)), (1, p["cradle"])]),
        "hold": (4.0, True, [(0, p["round"]), (0.5, slightly("round", "relaxed", 0.05)), (1, p["round"])]),
        # Stretches, closes around something at the middle and keeps it.
        "take": (0.6, False, [(0, p["relaxed"]), (0.34, p["stretched"]), (0.60, p["round"]), (0.85, slightly("round", "relaxed", 0.3)), (1, p["relaxed"])]),
        "pinch": (0.8, True, [(0, p["pinch"]), (0.5, slightly("pinch", "relaxed", 0.22)), (1, p["pinch"])]),
        "throw": (0.5, False, [(0, p["grip"]), (0.18, p["grip"]), (0.42, p["stretched"]), (1, p["relaxed"])]),
    }


def ease(t):
    return t * t * (3 - 2 * t)


def animate(armature, clips):
    armature.animation_data_create()
    rest = {b.name: b.matrix_local.to_quaternion() for b in armature.data.bones}
    for b in armature.pose.bones:
        b.rotation_mode = "QUATERNION"
    listed = {}
    for clip, (seconds, loops_, keys) in clips.items():
        action = bpy.data.actions.new(clip)
        armature.animation_data.action = action
        frames = round(seconds * FPS)
        before = {}
        for frame in range(frames + 1):
            share = frame / frames
            i = max(k for k in range(len(keys) - 1) if keys[k][0] <= share)
            (a, pose_a), (b, pose_b) = keys[i], keys[i + 1]
            pose = mixed(pose_a, pose_b, ease((share - a) / (b - a)))
            for bone in armature.pose.bones:
                turn = Quaternion()
                if bone.name[:-1] in pose:
                    q = rest[bone.name]
                    turn = q.inverted() @ pose[bone.name[:-1]][int(bone.name[-1]) - 1] @ q
                if bone.name in before and turn.dot(before[bone.name]) < 0:
                    turn.negate()
                before[bone.name] = turn
                bone.rotation_quaternion = turn
                bone.keyframe_insert("rotation_quaternion", frame=frame)
        listed[clip] = {"loops": loops_, "metres": 0.0}
    return listed


def show(armature, pose):
    armature.animation_data_clear()
    for bone in armature.pose.bones:
        bone.rotation_mode = "QUATERNION"
        q = armature.data.bones[bone.name].matrix_local.to_quaternion()
        bone.rotation_quaternion = q.inverted() @ pose[bone.name[:-1]][int(bone.name[-1]) - 1] @ q if bone.name[:-1] in pose else Quaternion()


# ---------------------------------------------------------------- surface


def skin_material(image, wrist, way, cut):
    """The picture that came with it, going over into skin without one along the arm and where the
    picture is grey."""
    m = bpy.data.materials.new("skin")
    m.use_nodes = True
    nodes, links = m.node_tree.nodes, m.node_tree.links

    def node(kind, **values):
        n = nodes.new("ShaderNode" + kind)
        for key, value in values.items():
            if key in ("operation", "data_type", "blend_type", "feature", "interpolation_type", "attribute_name", "uv_map"):
                setattr(n, key, value)
            else:
                n.inputs[key].default_value = value
        return n

    def math_(operation, a, b=None):
        n = node("Math", operation=operation)
        for i, x in enumerate((a, b)):
            if x is None:
                continue
            if isinstance(x, (int, float)):
                n.inputs[i].default_value = x
            else:
                links.new(x, n.inputs[i])
        return n.outputs[0]

    def ramp(x, a, b):
        n = node("MapRange", interpolation_type="SMOOTHSTEP")
        n.inputs[1].default_value, n.inputs[2].default_value = a, b
        links.new(x, n.inputs[0])
        return n.outputs[0]

    def blend(share, a, b, how="MIX"):
        n = node("Mix", data_type="RGBA", blend_type=how)
        for i, x in ((0, share), (6, a), (7, b)):
            if isinstance(x, (int, float, tuple)):
                n.inputs[i].default_value = x
            else:
                links.new(x, n.inputs[i])
        return n.outputs[2]

    where = node("UVMap", uv_map="source")
    picture = nodes.new("ShaderNodeTexImage")
    picture.image = image
    links.new(where.outputs[0], picture.inputs[0])
    place = nodes.new("ShaderNodeNewGeometry").outputs["Position"]
    split = nodes.new("ShaderNodeSeparateColor")
    split.mode = "HSV"
    links.new(picture.outputs[0], split.inputs[0])
    away = node("VectorMath", operation="DOT_PRODUCT")
    links.new(place, away.inputs[0])
    away.inputs[1].default_value = way
    along = math_("SUBTRACT", away.outputs["Value"], wrist.dot(way))

    noise = lambda scale, detail=3.0: (lambda n: (links.new(place, n.inputs["Vector"]), n.outputs[0])[1])(node("TexNoise", Scale=scale, Detail=detail))
    cells = node("TexVoronoi", feature="DISTANCE_TO_EDGE", Scale=620.0)
    links.new(place, cells.inputs["Vector"])
    creases = math_("SUBTRACT", 1.0, ramp(cells.outputs["Distance"], 0.0, 0.16))
    plain = blend(ramp(noise(38.0), 0.35, 0.68), SKIN_LIGHT, SKIN_DARK)
    plain = blend(math_("MULTIPLY", creases, math_("MULTIPLY", 0.55, ramp(noise(90.0), 0.3, 0.7))), plain, SKIN_CREASE)

    # The picture has lost its color in one place on the arm.
    grey = math_("MULTIPLY", math_("SUBTRACT", 1.0, ramp(split.outputs[1], 0.36, 0.56)), ramp(along, -0.030, -0.012))
    spot = nodes.new("ShaderNodeAttribute")
    spot.attribute_name = "mend"
    grey = math_("MAXIMUM", grey, spot.outputs["Fac"])
    far = ramp(math_("ADD", along, math_("MULTIPLY", math_("SUBTRACT", noise(70.0), 0.5), 0.03)), cut - 0.045, cut - 0.012)
    share = math_("MAXIMUM", grey, far)
    color = blend(share, picture.outputs[0], plain)
    light = nodes.new("ShaderNodeRGBToBW")
    links.new(color, light.inputs[0])
    # Nails are paler and pinker than anything else.
    nail = math_("MULTIPLY", ramp(split.outputs[2], 0.80, 0.90), math_("SUBTRACT", 1.0, ramp(split.outputs[1], 0.36, 0.46)))
    nail = math_("MULTIPLY", nail, math_("SUBTRACT", 1.0, ramp(along, -0.08, -0.05)))
    rough = math_("SUBTRACT", math_("ADD", 0.50, math_("MULTIPLY", noise(300.0), 0.12)), math_("MULTIPLY", nail, 0.24))
    rough = math_("ADD", rough, math_("MULTIPLY", math_("SUBTRACT", 1.0, ramp(light.outputs[0], 0.10, 0.28)), 0.18))
    rise = node("Bump", Strength=0.55, Distance=0.0016)
    links.new(light.outputs[0], rise.inputs["Height"])
    return finish(m, color, rough, rise.outputs[0])


SKIN_LIGHT, SKIN_DARK, SKIN_CREASE = (0.52, 0.27, 0.13, 1), (0.42, 0.20, 0.09, 1), (0.20, 0.085, 0.04, 1)


def cloth_material():
    m = bpy.data.materials.new("cloth")
    m.use_nodes = True
    nodes, links = m.node_tree.nodes, m.node_tree.links
    place = nodes.new("ShaderNodeNewGeometry").outputs["Position"]

    def of(kind, scale, detail=None):
        n = nodes.new("ShaderNodeTex" + kind)
        n.inputs["Scale"].default_value = scale
        if detail is not None:
            n.inputs["Detail"].default_value = detail
        links.new(place, n.inputs["Vector"])
        return n.outputs[0]

    ramp = nodes.new("ShaderNodeValToRGB")
    ramp.color_ramp.elements[0].position, ramp.color_ramp.elements[0].color = 0.32, (0.085, 0.070, 0.045, 1)
    ramp.color_ramp.elements[1].position, ramp.color_ramp.elements[1].color = 0.70, (0.235, 0.200, 0.135, 1)
    links.new(of("Noise", 26.0, 5.0), ramp.inputs[0])
    thread = nodes.new("ShaderNodeMix")
    thread.data_type, thread.blend_type = "RGBA", "MULTIPLY"
    thread.inputs[0].default_value = 0.55
    links.new(ramp.outputs[0], thread.inputs[6])
    fine = nodes.new("ShaderNodeValToRGB")
    fine.color_ramp.elements[0].color, fine.color_ramp.elements[1].color = (0.45, 0.45, 0.45, 1), (1.4, 1.4, 1.4, 1)
    fine.color_ramp.elements[0].position, fine.color_ramp.elements[1].position = 0.3, 0.7
    links.new(of("Noise", 520.0, 2.0), fine.inputs[0])
    links.new(fine.outputs[0], thread.inputs[7])
    rise = nodes.new("ShaderNodeBump")
    rise.inputs["Strength"].default_value, rise.inputs["Distance"].default_value = 0.6, 0.0022
    links.new(of("Noise", 420.0, 3.0), rise.inputs["Height"])
    return finish(m, thread.outputs[2], 0.93, rise.outputs[0])


def finish(m, color, rough, normal):
    """Keeps the sockets that are baked, and shows them."""
    nodes, links = m.node_tree.nodes, m.node_tree.links
    shader = nodes["Principled BSDF"]
    links.new(color, shader.inputs["Base Color"])
    if isinstance(rough, float):
        value = nodes.new("ShaderNodeValue")
        value.outputs[0].default_value = rough
        rough = value.outputs[0]
    links.new(rough, shader.inputs["Roughness"])
    links.new(normal, shader.inputs["Normal"])
    return m


def bake(ob):
    scene = bpy.context.scene
    scene.render.engine = "CYCLES"
    kit.activate(ob)
    out = {}
    glow = {}
    for m in ob.data.materials:
        nodes, links = m.node_tree.nodes, m.node_tree.links
        shine = nodes.new("ShaderNodeEmission")
        glow[m] = (shine, nodes["Principled BSDF"], next(n for n in nodes if n.type == "OUTPUT_MATERIAL"))
        nodes.active = nodes.new("ShaderNodeTexImage")
    for key, kind, samples in (("color", "EMIT", 8), ("rough", "EMIT", 4), ("normal", "NORMAL", 8), ("shade", "AO", 40)):
        image = bpy.data.images.new("baked." + key, SIZE, SIZE, float_buffer=True)
        image.colorspace_settings.name = "Non-Color"
        for m, (shine, shader, output) in glow.items():
            links = m.node_tree.links
            m.node_tree.nodes.active.image = image
            if kind == "EMIT":
                source = shader.inputs["Base Color" if key == "color" else "Roughness"].links[0].from_socket
                links.new(source, shine.inputs[0])
                links.new(shine.outputs[0], output.inputs[0])
            else:
                links.new(shader.outputs[0], output.inputs[0])
        scene.cycles.samples = samples
        bpy.ops.object.bake(type=kind, margin=10, margin_type="EXTEND", normal_space="TANGENT")
        pixels = np.empty(SIZE * SIZE * 4, np.float32)
        image.pixels.foreach_get(pixels)
        out[key] = pixels.reshape(SIZE, SIZE, 4)[::-1, :, :3].copy()
        print("  baked", key, flush=True)
    return out


def lay_out(ob, cloth_slot):
    """A new map with room for the arm and the sleeve, which gets less of it."""
    layers = ob.data.uv_layers
    layers[0].name = "source"
    layers.new(name="map")
    layers.active = layers["map"]
    layers["map"].active_render = True
    kit.activate(ob)
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.smart_project(angle_limit=math.radians(72), island_margin=0.0, area_weight=0.6)
    bpy.ops.uv.average_islands_scale()
    bpy.ops.object.mode_set(mode="OBJECT")
    uv = layers["map"].data
    for p in ob.data.polygons:
        if p.material_index == cloth_slot:
            for i in p.loop_indices:
                uv[i].uv *= 0.27
    bpy.ops.object.mode_set(mode="EDIT")
    bpy.ops.mesh.select_all(action="SELECT")
    bpy.ops.uv.select_all(action="SELECT")
    bpy.ops.uv.pack_islands(margin=0.006, rotate=True, scale=True)
    bpy.ops.object.mode_set(mode="OBJECT")


# ---------------------------------------------------------------- pictures


def draft(folder, armature, all_poses, radius):
    """Every pose from two sides."""
    scene = bpy.context.scene
    scene.render.engine = "BLENDER_WORKBENCH"
    scene.display.shading.light, scene.display.shading.color_type = "STUDIO", "MATERIAL"
    scene.display.shading.show_cavity = True
    scene.render.resolution_x = scene.render.resolution_y = 380
    world = bpy.data.worlds.new("w")
    scene.world = world
    world.color = (0.5, 0.5, 0.55)
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 3
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    camera.data.type, camera.data.ortho_scale, camera.data.clip_start = "ORTHO", 0.30, 0.01
    scene.collection.objects.link(sun)
    scene.collection.objects.link(camera)
    scene.camera = camera
    bpy.ops.mesh.primitive_cylinder_add(radius=1, depth=0.3, vertices=48)
    stick = bpy.context.object
    paint = bpy.data.materials.new("stick")
    paint.diffuse_color = (0.1, 0.3, 0.6, 1)
    paint.use_nodes = True
    paint.node_tree.nodes["Principled BSDF"].inputs[0].default_value = (0.05, 0.2, 0.6, 1)
    stick.data.materials.append(paint)
    rows = []
    for name, pose in all_poses.items():
        show(armature, pose)
        r = radius.get(name, 0)
        stick.scale = (r, r, 1) if r else (1e-4,) * 3
        row = []
        for way in ((1, 0.35, 0.3), (-1, 0.5, 0.35), (0.1, 1, 0.9)):
            d = V(way).normalized()
            camera.location = V((-0.01, -0.03, -0.01)) + d
            camera.rotation_euler = (-d).to_track_quat("-Z", "Z" if abs(d.z) < 0.9 else "Y").to_euler()
            sun.rotation_euler = (-(d + V((0.3, 0.3, 0.7)))).to_track_quat("-Z", "Y").to_euler()
            scene.render.filepath = os.path.join(folder, "one.png")
            bpy.ops.render.render(write_still=True)
            row.append(art.read_png(scene.render.filepath)[..., :3])
        rows.append(np.concatenate(row, 1))
    half = (len(rows) + 1) // 2
    while len(rows) < half * 2:
        rows.append(rows[-1] * 0)
    art.write_png(os.path.join(folder, "poses.png"), np.concatenate([np.concatenate(rows[:half]), np.concatenate(rows[half:])], 1))


def main():
    source, *folder = sys.argv[sys.argv.index("--") + 1 :]
    bm, joints, wrist, image = load(source)
    way, cut, size = lengthen(bm, wrist)
    mesh = bpy.data.meshes.new("hand")
    for old in list(bpy.data.objects):
        bpy.data.objects.remove(old)
    bm.to_mesh(mesh)
    bm.free()
    skin = bpy.data.objects.new("hand", mesh)
    bpy.context.scene.collection.objects.link(skin)
    for p in mesh.polygons:
        p.use_smooth = True
    cloth = sleeve(wrist, way, cut + 0.055, size)
    print(f"  {len(mesh.polygons)} + {len(cloth.data.polygons)} faces, wrist {tuple(round(x, 3) for x in wrist)}, arm {tuple(round(x, 2) for x in way)}, cut {cut:.3f}, thick {size:.3f}", flush=True)
    armature = rig(skin, cloth, bones(joints, wrist, way), wrist, way)
    mesh.materials.clear()
    mesh.materials.append(skin_material(image, wrist, way, cut))
    cloth.data.materials.append(cloth_material())
    cloth.data.uv_layers.new(name=mesh.uv_layers[0].name)
    kit.activate(skin)
    cloth.select_set(True)
    bpy.ops.object.join()
    lay_out(skin, 1)
    hand = Hand(joints)
    all_poses = poses(hand)
    if folder:
        draft(folder[0], armature, all_poses, {"grip": HANDLE, "squeezed": HANDLE, "loose": HANDLE, "stock": 0.0235, "pull": 0.0235, "round": 0.034})
        return
    armature.data.pose_position = "REST"
    baked = bake(skin)
    shade = np.clip(baked["shade"][..., :1], 0, 1)
    color = np.clip(baked["color"], 0, 1) * (0.55 + 0.45 * shade)
    path = os.path.join(art.TEXTURES, "skins", "hand_")
    art.write_png(path + "color.png", kit.to_srgb(color))
    art.write_png(path + "rough.png", np.clip(baked["rough"][..., :1], 0.2, 1))
    art.write_png(path + "normal.png", baked["normal"])
    armature.data.pose_position = "POSE"
    skin.data.uv_layers.remove(skin.data.uv_layers["source"])
    for m in list(bpy.data.materials):
        if m.name.startswith("hand"):
            bpy.data.materials.remove(m)
    skin.data.materials.clear()
    skin.data.materials.append(art.look("hand", "skins"))
    listed = animate(armature, movements(all_poses))
    art.save_fbx(os.path.join(art.folder("hand"), "hand.fbx"), [armature, skin])
    motions = art.read_json(art.MOTIONS)
    motions["hand"] = listed
    import json

    with open(art.MOTIONS, "w", encoding="utf-8", newline="\n") as f:
        json.dump(motions, f, indent=2)
        f.write("\n")
    print("  written", flush=True)


if __name__ == "__main__":
    main()

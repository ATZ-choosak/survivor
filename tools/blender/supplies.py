"""What the hands hold while eating, drinking and dressing wounds, as FBX files in
art/models/items: `blender --background --python tools/blender/supplies.py -- [name ...]`.

The same models as on the icons, as large as they are in a hand. Only makes files that are missing,
unless they are named. Afterwards `cook.py -- props` brings them into the game.
"""

import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np

import art
import blocks
import icons
import kit

# What makes it, metres per unit of the icon, triangles, and how it is moved and turned (in
# degrees around x, y and z) so that the hand closes around the upright axis.
ALL = {
    "cup": (icons.s_water, 0.060, 1800, (0, 0, 0.1), (0, 0, 180)),
    "bowl": (icons.s_meal, 0.085, 2600, (0, 0, 0.62), (0, 0, 0)),
    "roast": (icons.s_roast, 0.085, 1600, None, (0, 0, 0)),
    "soup": (icons.s_fish_soup, 0.085, 2600, (0, 0, 0.62), (0, 0, 0)),
    "stew": (icons.s_stew, 0.085, 2600, (0, 0, 0.62), (0, 0, 0)),
    "grilled_fish": (icons.s_grilled_fish, 0.105, 1500, (0, 0, 0.80), (0, 0, 90)),
    "smoked_meat": (icons.s_smoked_meat, 0.075, 1200, (0, 0, 0.30), (0, 0, 0)),
    "fish": (icons.r_fish, 0.19, 1300, (0, 0, 0.30), (0, 0, 0)),
    "bandage": (icons.s_bandage, 0.052, 1600, (0, 0, 0), (0, 0, 0)),
    "antidote": (icons.s_antidote, 0.058, 2200, (0, 0, 0.35), (0, 0, 180)),
    "tonic": (icons.s_tonic, 0.058, 2200, (0, 0, 0.35), (0, 0, 180)),
}


def color_of(m):
    shader = m.node_tree.nodes["Principled BSDF"]
    glow = shader.inputs["Emission Strength"].default_value if shader.inputs["Emission Color"].default_value[:3] != (1, 1, 1) else 0
    image = next((n.image.name for n in m.node_tree.nodes if n.type == "TEX_IMAGE" and "_color" in n.image.name), "")
    kind = image.split("_color")[0] or "plain"
    if shader.inputs["Metallic"].default_value > 0.5:
        kind = "metal"
    return kind, tuple(shader.inputs["Base Color"].default_value[:3]), glow


def make(name):
    build, size, triangles, move, turn = ALL[name]
    kit.reset()
    build()
    graph = bpy.context.evaluated_depsgraph_get()
    bpy.context.view_layer.update()
    parts, cache = [], {}
    for ob in [o for o in bpy.context.scene.objects if o.type in ("MESH", "CURVE")]:
        solid = ob.evaluated_get(graph)
        mesh = bpy.data.meshes.new_from_object(solid, depsgraph=graph)
        mesh.transform(ob.matrix_world)
        kind, color, glow = color_of(ob.data.materials[0])
        parts.append((mesh, kind, color, glow))
    for ob in list(bpy.data.objects):
        bpy.data.objects.remove(ob)
    total = sum(len(p[0].loop_triangles) or (p[0].calc_loop_triangles() or len(p[0].loop_triangles)) for p in parts)
    made = []
    for mesh, kind, color, glow in parts:
        ob = bpy.data.objects.new(name, mesh)
        bpy.context.scene.collection.objects.link(ob)
        kit.activate(ob)
        fewer = ob.modifiers.new("fewer", "DECIMATE")
        fewer.ratio = min(1.0, triangles / total)
        bpy.ops.object.modifier_apply(modifier="fewer")
        mesh = ob.data
        for layer in list(mesh.color_attributes):
            mesh.color_attributes.remove(layer)
        while mesh.uv_layers:
            mesh.uv_layers.remove(mesh.uv_layers[0])
        mesh.uv_layers.new(name="uv")
        bpy.ops.object.mode_set(mode="EDIT")
        bpy.ops.mesh.select_all(action="SELECT")
        bpy.ops.uv.cube_project(cube_size=2.4)
        bpy.ops.object.mode_set(mode="OBJECT")
        tint = mesh.color_attributes.new("tint", "FLOAT_COLOR", "CORNER")
        tint.data.foreach_set("color", np.tile([*color, 1.0], len(mesh.loops)).astype(np.float32))
        number = {v: k for k, v in blocks.SURFACE.items()}.get(kind, blocks.PLAIN)
        mesh.materials.clear()
        mesh.materials.append(blocks.material(number, round(glow, 1), cache))
        made.append(ob)
    kit.activate(made[0])
    for ob in made:
        ob.select_set(True)
    bpy.ops.object.join()
    ob = bpy.context.object
    from mathutils import Euler, Matrix, Vector

    if move is None:
        # Held by the bone, which is made upright.
        co = np.array([v.co for v in ob.data.vertices])
        middle = co.mean(0)
        way = np.linalg.svd(co - middle, full_matrices=False)[2][0]
        thin = lambda s: np.ptp(co[(co - middle) @ (way * s) > 0.75 * ((co - middle) @ (way * s)).max()], axis=0).max()
        way = way if thin(1) < thin(-1) else -way
        end = ((co - middle) @ way).max()
        grip = middle + way * (end - 0.42)
        place = Vector(-way).rotation_difference(Vector((0, 0, 1))).to_matrix().to_4x4() @ Matrix.Translation(Vector(-grip))
    else:
        place = Euler(np.radians(turn)).to_matrix().to_4x4() @ Matrix.Translation(Vector(move))
    ob.data.transform(Matrix.Scale(size, 4) @ place)
    blocks.plain_links(ob)
    ob.name = name
    art.save_fbx(os.path.join(art.MODELS, "items", name + ".fbx"), [ob])
    co = np.array([v.co for v in ob.data.vertices])
    print(f"  {name}: {len(ob.data.polygons)} faces, {co.min(0).round(3)} to {co.max(0).round(3)}", flush=True)


if __name__ == "__main__":
    named = "--" in sys.argv
    for name in art.wanted(ALL):
        if named or not os.path.exists(os.path.join(art.MODELS, "items", name + ".fbx")):
            make(name)

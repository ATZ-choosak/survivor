"""Buildings, ship parts and things on the ground, which the game puts together from simple blocks,
as FBX files: `blender --background --python tools/blender/blocks.py`.

This made the first version of those files, from blocks that the game no longer has. The FBX files
are now the originals that `cook.py` reads, so this only makes those that are missing. `icons.py`
uses the materials from here.
"""

import os
import re
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np

import art
import kit
from art import F

FILE = os.path.join(art.ROOT, "target", "blender", "blocks.json")
# In the order of `Material` in shapes.rs, with the surface that the shader lays over it.
PLAIN, WOOD, STONE, METAL, CLOTH, ROPE, HIDE = range(7)
SURFACE = {WOOD: "plank", STONE: "rock", METAL: "metal", CLOTH: "cloth", ROPE: "rope", HIDE: "hide", 7: "bark", 8: "soil"}
FOLDERS = {"building": "buildings", "part": "ship_parts", "resource": "items", "supply": "items", "tool": "items"}


def turn_of(q):
    x, y, z, w = q
    return np.array([
        [1 - 2 * (y * y + z * z), 2 * (x * y - z * w), 2 * (x * z + y * w)],
        [2 * (x * y + z * w), 1 - 2 * (x * x + z * z), 2 * (y * z - x * w)],
        [2 * (x * z - y * w), 2 * (y * z + x * w), 1 - 2 * (x * x + y * y)],
    ])


def back(points):
    """From the coordinates of the game."""
    return np.stack([points[:, 0], -points[:, 2], points[:, 1]], -1)


def grain_first(v, size):
    """Turns the longest side to x, like the shader."""
    if size[1] > size[0] and size[1] > size[2]:
        return v[:, [1, 0, 2]]
    if size[2] >= size[0]:
        return v[:, [2, 1, 0]]
    return v


def material(kind, glow, cache):
    key = (kind, round(glow, 1))
    if key in cache:
        return cache[key]
    name = {PLAIN: "plain"}.get(kind) or SURFACE[kind]
    if glow > 0:
        name += f"_glow_{glow:.1f}"
    m = bpy.data.materials.new(name)
    m.use_nodes = True
    nodes, links = m.node_tree.nodes, m.node_tree.links
    shader, tint = nodes["Principled BSDF"], nodes.new("ShaderNodeVertexColor")
    tint.layer_name = "tint"
    shader.inputs["Roughness"].default_value = 0.6
    color = tint.outputs[0]
    if kind != PLAIN:
        for which, socket in (("color", None), ("rough", "Roughness"), ("normal", "Normal")):
            image = nodes.new("ShaderNodeTexImage")
            image.name = which
            image.image = bpy.data.images.load(os.path.join(art.TEXTURES, "materials", f"{name.split('_')[0]}_{which}.png"), check_existing=True)
            if which == "color":
                # The pictures are around one half, which changes nothing.
                both = nodes.new("ShaderNodeVectorMath")
                both.operation = "MULTIPLY_ADD"
                both.inputs[2].default_value = (0, 0, 0)
                twice = nodes.new("ShaderNodeVectorMath")
                twice.operation = "SCALE"
                twice.inputs["Scale"].default_value = 2.4 if kind == METAL else 2.0
                links.new(tint.outputs[0], both.inputs[0])
                links.new(image.outputs[0], both.inputs[1])
                links.new(both.outputs[0], twice.inputs[0])
                color = twice.outputs[0]
                continue
            image.image.colorspace_settings.name = "Non-Color"
            if which == "normal":
                bump = nodes.new("ShaderNodeNormalMap")
                links.new(image.outputs[0], bump.inputs["Color"])
                links.new(bump.outputs[0], shader.inputs[socket])
            else:
                links.new(image.outputs[0], shader.inputs[socket])
        shader.inputs["Metallic"].default_value = 0.8 if kind == METAL else 0.0
    links.new(color, shader.inputs["Base Color"])
    if glow > 0:
        links.new(color, shader.inputs["Emission Color"])
        shader.inputs["Emission Strength"].default_value = glow
    cache[key] = m
    return m


def build(name, blocks, shapes):
    """One object with all blocks, their colors, and the surfaces laid on as in the game."""
    at, normal, uv, tint, faces, kinds, cache, used = [], [], [], [], [], [], {}, []
    count = 0
    for i, block in enumerate(blocks):
        shape = shapes[block["shape"]]
        half, turn = np.array(block["half"]), turn_of(block["turn"])
        local = np.array(shape["at"]) * half
        n = np.array(shape["normal"]) / np.maximum(half, 1e-4)
        n /= np.linalg.norm(n, axis=1, keepdims=True)
        index = np.array(shape["index"]).reshape(-1, 3)
        cover = np.clip(half.max() * 0.9, 0.16, 1.1)
        if block["material"] == ROPE:
            cover = np.clip(half.min() * 7, 0.03, 0.5)
        along, across = grain_first(local, half) / cover, np.abs(grain_first(n, half))
        # From the side that the surface faces.
        side = across.argmax(1)
        pairs = np.array([[2, 1], [0, 2], [0, 1]])[side]
        uv.append(np.take_along_axis(along, pairs, 1) + (i * 0.37 % 1, i * 0.61 % 1))
        at.append(back(local @ turn.T + block["center"]))
        normal.append(back(n @ turn.T))
        tint.append(np.tile([*block["color"], 1.0], (len(local), 1)))
        faces.append(index + count)
        count += len(local)
        m = material(block["material"], block["glow"], cache)
        if m not in used:
            used.append(m)
        kinds += [used.index(m)] * len(index)
    at, faces = np.concatenate(at), np.concatenate(faces)
    # Flat ends of round bars have triangles without an area.
    fine = np.linalg.norm(np.cross(at[faces[:, 1]] - at[faces[:, 0]], at[faces[:, 2]] - at[faces[:, 0]]), axis=1) > 1e-10
    faces, kinds = faces[fine], np.array(kinds, np.int32)[fine]
    ob = kit.make_object(name, at, faces.astype(np.int32))
    corners = faces.ravel()
    assert len(ob.data.loops) == len(corners), name
    ob.data.uv_layers.new(name="uv").data.foreach_set("uv", np.concatenate(uv)[corners].astype(F).ravel())
    ob.data.color_attributes.new("tint", "FLOAT_COLOR", "CORNER").data.foreach_set("color", np.concatenate(tint)[corners].astype(F).ravel())
    ob.data.normals_split_custom_set(np.concatenate(normal)[corners].tolist())
    for m in used:
        ob.data.materials.append(m)
    ob.data.polygons.foreach_set("material_index", kinds)
    return ob


def plain_links(ob):
    """FBX knows only pictures that are the color; the tint stays with the corners."""
    for m in ob.data.materials:
        nodes = m.node_tree.nodes
        if "color" in nodes:
            m.node_tree.links.new(nodes["color"].outputs[0], nodes["Principled BSDF"].inputs["Base Color"])


def snake(name):
    return re.sub(r"(?<=[a-z])(?=[A-Z])", "_", name).lower()


if __name__ == "__main__":
    file = art.read_json(FILE)
    for name, blocks in file["models"].items():
        kind, own = name.split("/")
        spent = own.endswith("_spent")
        if spent and blocks == file["models"][name.removesuffix("_spent")]:
            continue
        path = os.path.join(art.MODELS, FOLDERS[kind], snake(own) + ".fbx")
        if os.path.exists(path):
            print(f"  {snake(own)}: kept", flush=True)
            continue
        kit.reset()
        ob = build(snake(own), blocks, file["shapes"])
        plain_links(ob)
        art.save_fbx(path, [ob])
        print(f"  {snake(own)}: {len(blocks)} blocks", flush=True)

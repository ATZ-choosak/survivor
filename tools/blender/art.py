"""What `unpack.py` and `cook.py` share: where the editable files are, and how to read and write
them. The game itself reads only what `cook.py` makes of them."""

import json
import os
import struct
import sys
import zlib

import bpy
import numpy as np

import kit

F = np.float32
ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
ART = os.path.join(ROOT, "art")
MODELS = os.path.join(ART, "models")
TEXTURES = os.path.join(ART, "textures")
ASSETS = os.path.join(ROOT, "crates", "game", "assets")
FPS = 30

CREATURES = ["crawler", "brute", "warden", "golem", "lord"]
# From the pack; see wildlife.py.
WILD = ["deer", "boar", "goat", "bear", "wolf", "alligator"]
SMALL = ["shark", "turtle", "fox", "rabbit"]
ANIMALS = WILD + SMALL
TOOLS = [f"{tier}_{kind}" for kind in ("axe", "pickaxe", "spear", "hammer") for tier in ("wooden", "stone", "iron")]
# One layer of skins.tex each, and then four to a layer.
WHOLE = CREATURES + ["hand"] + WILD
# From arms.py.
ARMS = ["knife", "club", "machete", "cutlass", "bow", "arrow", "barrel", "chest"]
# From tribe.py.
TRIBE = ["masked", "shaman", "chief", "frozen"]
QUARTERS = TOOLS + SMALL + ARMS + TRIBE
FIGURES = WHOLE + QUARTERS
# In the order of `Texture` in shapes.rs.
MATERIALS = ["sand", "grass", "soil", "rock", "plank", "bark", "metal", "cloth", "masonry", "hide", "chipped", "rope"]
# From scans.py.
MATERIALS += ["moss", "snow", "thatch"]
# In the order of the layers in shaders/plant.wgsl.
FOLIAGE = ["broad", "narrow", "palm", "fern", "big", "rings", "grass", "reed", "flowers"]
# From forest.py.
FOLIAGE += ["spruce", "spruce_hang", "lupine", "dry_grass", "spruce_far"]
# In the order of `Plant` in flora.rs.
PLANTS = (
    ["palm", "leaning_palm", "tree", "tall_tree"]
    + ["palm_stump", "leaning_palm_stump", "tree_stump", "tall_tree_stump"]
    + ["boulder", "crag", "iron_vein", "coal_seam"]
    + ["broken_boulder", "broken_crag", "broken_iron_vein", "broken_coal_seam"]
    + ["rubble"]
    # From forest.py.
    + ["spruce", "old_spruce", "snag", "spruce_stump", "old_spruce_stump", "snag_stump"]
    + ["mossy_boulder", "tall_rock", "broken_mossy_boulder", "broken_tall_rock", "outcrop"]
    + ["fern", "broad_leaf", "bush", "grass", "reed", "flowers", "hibiscus", "turf"]
    + ["sapling", "dry_grass", "lupine", "log", "mossy_stones"]
)
# Surfaces of plants that are not pictures of leaves, as materials in the FBX files.
SURFACES = {"plain": -1, "bark": -2, "rock": -3, "turf": -4} | {"leaf_" + n: i for i, n in enumerate(FOLIAGE)}
MOTIONS = os.path.join(MODELS, "motions.json")
WEAR = os.path.join(MODELS, "wear.json")
# Buildings, things on the ground or in the hands, and parts of the ship. In the order of `Prop`
# in props.rs.
PROPS = (
    ["buildings/" + n for n in (
        "fence", "spike_trap", "torch", "campfire", "campfire_spent", "bench", "forge", "cartography_table",
        "thorn_fence", "tripwire", "tripwire_spent", "steel_trap", "steel_trap_spent", "pitch_moat", "pitch_moat_spent",
        "noise_alarm", "bait", "tent", "hammock", "generator", "generator_spent", "spotlight",
        "foundation", "floor", "wall", "window_wall", "stone_wall", "half_wall", "doorway", "door", "door_open",
        "stairs", "roof", "gable", "pillar", "bed",
    )]
    + ["items/" + n for n in (
        "wood", "stone", "fiber", "scrap", "rope", "canvas", "resin", "coconut", "herb", "bone", "venom_gland",
        "phosphor_gland", "plank", "iron", "nails", "pulley", "iron_ore", "coal", "meat", "fish",
        "crossbow", "torch", "phosphor_torch", "marker",
        "cup", "bowl", "soup", "stew", "roast", "grilled_fish", "smoked_meat", "bandage", "antidote", "tonic",
    )]
    + ["ship_parts/" + n for n in ("rudder", "sail", "engine", "whole_ship")]
)


def folder(name):
    """Where the FBX file of a figure belongs."""
    kind = "creatures" if name in CREATURES + ANIMALS + TRIBE else "tools"
    return os.path.join(MODELS, kind)


def wanted(names):
    """The ones named on the command line, or all."""
    asked = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    return [n for n in names if not asked or n in asked]


def read_json(path):
    with open(path, encoding="utf-8") as f:
        return json.load(f)


# ---------------------------------------------------------------- pictures


def write_png(path, pixels):
    """Bytes with 1, 3 or 4 channels, the top row first."""
    os.makedirs(os.path.dirname(path), exist_ok=True)
    pixels = np.asarray(pixels)
    if pixels.dtype != np.uint8:
        pixels = np.round(np.clip(pixels, 0, 1) * 255).astype(np.uint8)
    h, w, c = pixels.shape
    # Every row as the difference to the one above, which packs well.
    rows = pixels.reshape(h, -1).astype(np.int16)
    change = np.diff(rows, axis=0, prepend=np.zeros((1, rows.shape[1]), np.int16)).astype(np.uint8)
    data = np.concatenate([np.full((h, 1), 2, np.uint8), change], 1).tobytes()
    with open(path, "wb") as f:
        f.write(b"\x89PNG\r\n\x1a\n")
        head = struct.pack(">IIBBBBB", w, h, 8, {1: 0, 3: 2, 4: 6}[c], 0, 0, 0)
        for kind, chunk in ((b"IHDR", head), (b"IDAT", zlib.compress(data, 9)), (b"IEND", b"")):
            f.write(struct.pack(">I", len(chunk)) + kind + chunk + struct.pack(">I", zlib.crc32(kind + chunk)))


def read_png(path):
    """The stored numbers from 0 to 1 as RGBA, the top row first."""
    image = bpy.data.images.load(path)
    image.colorspace_settings.name = "Non-Color"
    image.alpha_mode = "CHANNEL_PACKED"
    w, h = image.size
    pixels = np.empty(w * h * 4, F)
    image.pixels.foreach_get(pixels)
    bpy.data.images.remove(image)
    return pixels.reshape(h, w, 4)[::-1]


def from_srgb(x):
    return np.where(x <= 0.04045, x / 12.92, ((x + 0.055) / 1.055) ** 2.4)


def look(name, folder, alpha=False):
    """A material that shows the pictures of a figure."""
    material = bpy.data.materials.new(name)
    material.use_nodes = True
    nodes, links = material.node_tree.nodes, material.node_tree.links
    shader = nodes["Principled BSDF"]
    for key, socket in [("color", "Base Color"), ("rough", "Roughness"), ("normal", "Normal")]:
        path = os.path.join(TEXTURES, folder, f"{name}_{key}.png")
        if not os.path.exists(path):
            continue
        image = nodes.new("ShaderNodeTexImage")
        image.image = bpy.data.images.load(path, check_existing=True)
        if key != "color":
            image.image.colorspace_settings.name = "Non-Color"
        if key == "normal":
            bump = nodes.new("ShaderNodeNormalMap")
            links.new(image.outputs[0], bump.inputs["Color"])
            links.new(bump.outputs[0], shader.inputs[socket])
        else:
            links.new(image.outputs[0], shader.inputs[socket])
        if key == "color" and alpha:
            links.new(image.outputs[1], shader.inputs["Alpha"])
    return material


# ---------------------------------------------------------------- FBX


def save_fbx(path, objects):
    os.makedirs(os.path.dirname(path), exist_ok=True)
    for ob in bpy.context.scene.objects:
        ob.select_set(ob in objects)
    bpy.context.view_layer.objects.active = objects[0]
    bpy.ops.export_scene.fbx(
        filepath=path,
        use_selection=True,
        apply_scale_options="FBX_SCALE_UNITS",
        mesh_smooth_type="OFF",
        colors_type="LINEAR",
        add_leaf_bones=False,
        bake_anim=any(ob.type == "ARMATURE" for ob in objects),
        bake_anim_use_nla_strips=False,
        bake_anim_use_all_actions=True,
        bake_anim_simplify_factor=0.0,
        path_mode="RELATIVE",
    )


def load_fbx(path):
    """Opens a file in an empty scene."""
    kit.reset()
    bpy.context.scene.render.fps = FPS
    bpy.ops.import_scene.fbx(filepath=path, colors_type="LINEAR")
    bpy.context.view_layer.update()
    return list(bpy.context.scene.objects)

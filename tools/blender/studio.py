"""Shows in an open Blender window how the models are made, step by step.

The makers are generators that stop after every step. Without a window they simply run through;
in a window a timer takes one step at a time, and draws what there is in between.
"""

import math
import time

import bpy
import numpy as np
from mathutils import Euler, Vector

import kit

LIVE = not bpy.app.background
# Seconds between two steps.
PACE = 0.05
# How long the view still turns by itself at the end.
SHOWN = 10.0

_note = ["", ""]
_look = dict(at=Vector((0, 0, 3)), size=9.0, want_at=Vector((0, 0, 3)), want_size=9.0, turn=0.6, tilt=1.28)


def note(title, text=""):
    """What is written over the picture."""
    _note[:] = [title, text]
    print(f"  {title}: {text}", flush=True)


def look_at(at, size, tilt=1.28):
    """The view glides there."""
    _look["want_at"], _look["want_size"], _look["tilt"] = Vector(at), size, tilt


def run(steps, after=None):
    """Takes all steps, in front of the user if there is a window."""
    if not LIVE:
        for _ in steps:
            pass
        if after:
            after()
        return
    kit.LIVE = True
    bpy.context.preferences.view.show_splash = False
    bpy.app.timers.register(lambda: _prepare(steps, after), first_interval=0.5)


def _view():
    window = bpy.context.window_manager.windows[0]
    area = max((a for a in window.screen.areas if a.type == "VIEW_3D"), key=lambda a: a.width * a.height)
    region = next(r for r in area.regions if r.type == "WINDOW")
    return dict(window=window, screen=window.screen, area=area, region=region)


def _prepare(steps, after):
    with bpy.context.temp_override(**_view()):
        bpy.ops.screen.screen_full_area(use_hide_panels=True)
    bpy.app.timers.register(lambda: _begin(steps, after), first_interval=0.5)


def _begin(steps, after):
    space = _view()["area"].spaces.active
    space.shading.type = "MATERIAL"
    space.shading.use_scene_lights = space.shading.use_scene_world = True
    space.overlay.show_overlays = False
    space.show_gizmo = False
    space.clip_end = 500
    font = blf_font()
    bpy.types.SpaceView3D.draw_handler_add(_write, (font,), "WINDOW", "POST_PIXEL")
    state = dict(done=False, last=time.time())

    def tick():
        now = time.time()
        passed, state["last"] = min(now - state["last"], 0.1), now
        view = _view()
        if not state["done"]:
            try:
                with bpy.context.temp_override(**view):
                    next(steps)
            except StopIteration:
                state["done"] = now
                if after:
                    with bpy.context.temp_override(**view):
                        after()
        if state["done"] and now - state["done"] > SHOWN:
            # From here on the mouse turns the view.
            return None
        _glide(view, passed)
        return PACE if not state["done"] else 0.03

    bpy.app.timers.register(tick, first_interval=0.1, persistent=True)


def _glide(view, passed):
    region = view["area"].spaces.active.region_3d
    ease = 1 - math.exp(-passed * 5)
    _look["at"] = _look["at"].lerp(_look["want_at"], ease)
    _look["size"] += (_look["want_size"] - _look["size"]) * ease
    _look["turn"] += passed * 0.16
    region.view_perspective = "PERSP"
    region.view_location = _look["at"]
    region.view_distance = _look["size"]
    region.view_rotation = Euler((_look["tilt"], 0, _look["turn"])).to_quaternion()
    view["area"].tag_redraw()


def blf_font():
    import blf

    font = blf.load("C:/Windows/Fonts/tahoma.ttf")
    return font if font >= 0 else 0


def _write(font):
    import blf

    for text, y, size in ((_note[0], 86, 34), (_note[1], 46, 22)):
        blf.size(font, size)
        blf.position(font, 40, y, 0)
        blf.color(font, 1, 1, 1, 1)
        blf.enable(font, blf.SHADOW)
        blf.shadow(font, 5, 0, 0, 0, 0.9)
        blf.draw(font, text)


def replace(name, make):
    """The object with this name, made anew. Does nothing without a window."""
    if not LIVE:
        return
    old = bpy.data.objects.get(name)
    at = old.location.copy() if old else Vector(PLACE)
    if old:
        mesh = old.data
        bpy.data.objects.remove(old)
        if mesh and not mesh.users:
            bpy.data.meshes.remove(mesh)
    ob = make()
    if not ob.data.materials:
        clay = bpy.data.materials.get("clay")
        if not clay:
            clay = bpy.data.materials.new("clay")
            clay.diffuse_color = (0.36, 0.20, 0.12, 1)
            clay.use_nodes = True
            clay.node_tree.nodes["Principled BSDF"].inputs["Base Color"].default_value = clay.diffuse_color
        ob.data.materials.append(clay)
    ob.name = name
    ob.location = at


# Where new objects stand.
PLACE = [0.0, 0.0, 0.0]


def rods(name, shapes):
    """The bare rods that a trunk is made from, as thin tubes."""

    def make():
        points, faces = [], []
        for s in shapes:
            if not hasattr(s, "ra"):
                # A rough lump for a stone.
                first, rows = len(points), 5
                for j in range(rows + 1):
                    up = math.pi * j / rows
                    points += [s.at + s.radii * 0.8 * np.array([math.sin(up) * math.cos(a), math.sin(up) * math.sin(a), math.cos(up)]) for a in np.arange(8) * math.pi / 4]
                faces += [[first + j * 8 + i, first + j * 8 + (i + 1) % 8, first + j * 8 + 8 + (i + 1) % 8, first + j * 8 + 8 + i] for j in range(rows) for i in range(8)]
                continue
            way = s.b - s.a
            way = way / max(np.linalg.norm(way), 1e-6)
            side = np.cross(way, [0.3, 0.9, 0.2])
            side /= max(np.linalg.norm(side), 1e-6)
            other = np.cross(way, side)
            first = len(points)
            for at, r in ((s.a, s.ra), (s.b, s.rb)):
                points += [at + (side * math.cos(a) + other * math.sin(a)) * r * 0.8 for a in np.arange(6) * math.pi / 3]
            faces += [[first + i, first + (i + 1) % 6, first + 6 + (i + 1) % 6, first + 6 + i] for i in range(6)]
        return kit.make_object(name, np.array(points, kit.F), np.array(faces, np.int32))

    replace(name, make)

"""Pictures of leaves with an outline, for the cards that crowns and fronds are made of.

Every leaf is modelled, laid out in front of a camera and rendered twice: once with its colors and
the shade between the leaves, and once with its normals.
"""

import math
import sys
import os

import bpy
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import kit
import studio
from kit import F, mix, step

SIZE = 1024
WORK = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "target", "blender")


class Sheet:
    """Collects leaves on a square from 0 to 1, seen from above."""

    def __init__(self, seed):
        self.points, self.faces, self.colors, self.count = [], [], [], 0
        self.rng = np.random.default_rng(seed)

    def grid(self, points, colors, rows, columns):
        a = np.arange(rows * columns).reshape(rows, columns)
        quads = np.stack([a[:-1, :-1], a[1:, :-1], a[1:, 1:], a[:-1, 1:]], -1).reshape(-1, 4)
        self.points.append(points.reshape(-1, 3))
        self.colors.append(colors.reshape(-1, 3))
        self.faces.append(quads + self.count)
        self.count += rows * columns

    def leaf(self, at, angle, length, width, color, *, curl=0.12, fold=0.25, veins=9, tip=1.0, height=0.0, roll=0.0, rows=56, columns=29, wear=0.5):
        """`tip` above 1 makes it widest near its stem."""
        rng = self.rng
        u, v = np.meshgrid(np.linspace(0, 1, rows), np.linspace(-1, 1, columns), indexing="ij")
        outline = np.sin(math.pi * np.clip(u, 0, 1) ** (1 / tip)) ** 0.75 * (1 - 0.25 * u)
        outline = np.maximum(outline, 0.03 * (1 - u))
        bend = rng.uniform(-0.12, 0.12)
        x = u * length
        y = v * outline * width / 2 + bend * length * u * u
        side = np.abs(v)
        rib = np.exp(-((v / 0.055) ** 2))
        # Veins run forward from the middle to the edge.
        wave = np.sin((u * veins - side * 1.35) * 2 * math.pi)
        vein = np.clip(wave - 0.72, 0, 1) / 0.28 * (1 - rib)
        z = height + length * (0.10 * np.sin(math.pi * u) - curl * u * u) + side * outline * width * fold
        z = z + 0.006 * length * wave * (1 - rib) * outline - 0.02 * width * rib + v * roll * width * outline
        base = np.asarray(color) * rng.uniform(0.78, 1.25)
        base = base * (1 + rng.uniform(-0.10, 0.16) * np.array([1.0, 0.25, 0.1]))
        tone = 0.92 + 0.10 * wave * outline + rng.uniform(-0.05, 0.05)
        rgb = base * tone[..., None]
        rgb = mix(rgb, base * np.array([1.9, 1.45, 1.5]), np.clip(rib + 0.45 * vein, 0, 1) * 0.65)
        dots = np.stack([x, y, np.full_like(x, rng.uniform(0, 99))], -1).reshape(-1, 3).astype(F)
        blotch = kit.fbm(dots, 16 / max(length, 0.05) * 0.3, 3, 5).reshape(rows, columns)
        rgb = mix(rgb, base * np.array([1.8, 1.25, 0.5]), step(0.25, 0.8, blotch + side * 0.25) * wear * 0.7)
        # Dry along the edge and at the point.
        dry = step(0.86, 1.02, side + 0.16 * blotch) * 0.6 + step(0.93, 1.0, u + 0.1 * blotch)
        rgb = mix(rgb, (0.17, 0.115, 0.035), np.clip(dry, 0, 1) * wear)
        c, s = math.cos(angle), math.sin(angle)
        points = np.stack([at[0] + x * c - y * s, at[1] + x * s + y * c, z], -1)
        self.grid(points.astype(F), rgb.astype(F), rows, columns)

    def stem(self, path, radii, color, sides=10):
        path = np.asarray(path, F)
        along = np.gradient(path, axis=0)
        along /= np.linalg.norm(along, axis=-1, keepdims=True)
        across = np.stack([-along[:, 1], along[:, 0], np.zeros(len(path))], -1)
        up = np.cross(along, across)
        turn = np.linspace(0, 2 * math.pi, sides)
        ring = path[:, None] + (across[:, None] * np.cos(turn)[None, :, None] + up[:, None] * np.sin(turn)[None, :, None]) * np.asarray(radii)[:, None, None]
        self.grid(ring.astype(F), np.broadcast_to(np.asarray(color, F), ring.shape).copy(), len(path), sides)

    def object(self, name):
        ob = kit.make_object(name, np.concatenate(self.points), np.concatenate(self.faces))
        kit.paint(ob, "color", np.concatenate(self.colors))
        return ob

    def render(self, name, samples=(96, 32)):
        kit.reset()
        scene = bpy.context.scene
        ob = self.object(name)
        camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
        camera.data.type, camera.data.ortho_scale = "ORTHO", 1.0
        camera.location = (0.5, 0.5, 5)
        scene.collection.objects.link(camera)
        scene.camera = camera
        scene.render.resolution_x = scene.render.resolution_y = SIZE
        scene.render.film_transparent = True
        scene.render.image_settings.file_format = "OPEN_EXR"
        scene.render.image_settings.color_depth = "32"
        scene.render.image_settings.color_mode = "RGBA"
        scene.cycles.use_denoising = False
        out = {}
        for what, samples in zip(("color", "normal"), samples):
            material = bpy.data.materials.new(what)
            material.use_nodes = True
            nodes, links = material.node_tree.nodes, material.node_tree.links
            nodes.clear()
            end, shine = nodes.new("ShaderNodeOutputMaterial"), nodes.new("ShaderNodeEmission")
            links.new(shine.outputs[0], end.inputs[0])
            if what == "color":
                value, shade = nodes.new("ShaderNodeAttribute"), nodes.new("ShaderNodeAmbientOcclusion")
                value.attribute_name = "paint.color"
                shade.inputs["Distance"].default_value = 0.10
                links.new(value.outputs[0], shade.inputs["Color"])
                links.new(shade.outputs["Color"], shine.inputs[0])
            else:
                value, scale = nodes.new("ShaderNodeNewGeometry"), nodes.new("ShaderNodeVectorMath")
                scale.operation = "MULTIPLY_ADD"
                scale.inputs[1].default_value = scale.inputs[2].default_value = (0.5, 0.5, 0.5)
                links.new(value.outputs["Normal"], scale.inputs[0])
                links.new(scale.outputs[0], shine.inputs[0])
            ob.data.materials.clear()
            ob.data.materials.append(material)
            scene.cycles.samples = samples
            path = os.path.join(WORK, f"{name}.{what}.exr")
            scene.render.filepath = path
            bpy.ops.render.render(write_still=True)
            image = bpy.data.images.load(path)
            pixels = np.empty(SIZE * SIZE * 4, F)
            image.pixels.foreach_get(pixels)
            os.remove(path)
            out[what] = pixels.reshape(SIZE, SIZE, 4)[::-1]
        if studio.LIVE:
            show(ob, value_name="paint.color")
        alpha = out["color"][..., 3:]
        print(f"  {name}: {alpha.mean() * 100:.0f} % covered")
        return dict(
            color=spread(out["color"][..., :3], alpha),
            rough=alpha.copy(),
            normal=spread(out["normal"][..., :3], out["normal"][..., 3:]),
        )


def show(ob, value_name):
    """Leaves the finished sheet in the window, with its colors."""
    material = bpy.data.materials.new("sheet")
    material.use_nodes = True
    nodes, links = material.node_tree.nodes, material.node_tree.links
    value = nodes.new("ShaderNodeAttribute")
    value.attribute_name = value_name
    links.new(value.outputs[0], nodes["Principled BSDF"].inputs["Base Color"])
    ob.data.materials.clear()
    ob.data.materials.append(material)
    sun = bpy.data.objects.new("sun", bpy.data.lights.new("sun", "SUN"))
    sun.data.energy = 4.0
    sun.rotation_euler = (0.5, 0.4, 0)
    bpy.context.scene.collection.objects.link(sun)
    studio.look_at((0.5, 0.5, 0), 1.7, 0.45)


def spread(color, alpha):
    """Fills what is empty with the colors around it, so that edges have no dark rim."""
    levels = [(color, alpha)]
    while levels[-1][0].shape[0] > 1:
        levels.append(tuple(kit.half_size(x) for x in levels[-1]))
    filled = levels[-1][0] / np.maximum(levels[-1][1], 1e-6)
    for c, a in reversed(levels[:-1]):
        wide = np.repeat(np.repeat(filled, 2, 0), 2, 1)
        filled = np.where(a > 1e-4, c / np.maximum(a, 1e-4), wide) * np.minimum(a * 4, 1) + wide * (1 - np.minimum(a * 4, 1))
    return filled.astype(F)


BARK = (0.075, 0.052, 0.030)


def spray(seed, count, long, wide, color, *, forks, droop, tip):
    """A twig that comes in at the left edge, with leaves all along."""
    s = Sheet(seed)
    rng = s.rng
    main = [(0.0, 0.5), (0.25, 0.51), (0.5, 0.49), (0.80, 0.5)]
    twigs = [(main, 0.011)]
    for i in range(forks):
        t = 0.14 + 0.62 * i / forks
        way = (0.75 - 0.35 * t + rng.uniform(-0.1, 0.1)) * (1 if i % 2 else -1)
        reach = 0.44 - 0.16 * t
        x, y = t, 0.5
        twigs.append(([(x, y), (x + reach * 0.5 * math.cos(way), y + reach * 0.5 * math.sin(way)), (x + reach * math.cos(way * 0.85), y + reach * math.sin(way * 0.95))], 0.007))
    for path, thick in twigs:
        path = np.array([(x, y, 0.0) for x, y in path])
        t = np.linspace(0, len(path) - 1, 24)
        fine = np.stack([np.interp(t, range(len(path)), path[:, k]) for k in range(3)], -1)
        s.stem(fine, np.linspace(thick, thick * 0.35, 24), BARK)
    each = count // len(twigs)
    for path, _ in twigs:
        path = np.array(path)
        n = each + (4 if path is twigs[0][0] else 0)
        for i in range(n):
            t = (0.18 + 0.82 * (i + 0.5) / n) * (len(path) - 1)
            k = min(int(t), len(path) - 2)
            at = path[k] + (path[k + 1] - path[k]) * (t - k)
            way = path[k + 1] - path[k]
            angle = math.atan2(way[1], way[0]) + (rng.uniform(0.5, 1.1) if i % 2 else -rng.uniform(0.5, 1.1))
            if i >= n - 1:
                angle = math.atan2(way[1], way[0]) + rng.uniform(-0.2, 0.2)
            size = long * rng.uniform(0.72, 1.12)
            # Whatever would leave the picture turns back in.
            for _ in range(12):
                end = at + size * np.array([math.cos(angle), math.sin(angle)])
                if 0.03 < end[0] < 0.97 and 0.03 < end[1] < 0.97:
                    break
                size *= 0.93
                angle *= 0.94
            s.leaf(at, angle, size, size * wide * rng.uniform(0.85, 1.15), color, height=rng.uniform(-0.035, 0.05), roll=rng.uniform(-0.35, 0.35), curl=droop * rng.uniform(0.5, 1.5), tip=tip)
    return s


def broad():
    return spray(1, 104, 0.170, 0.52, (0.072, 0.172, 0.024), forks=9, droop=0.14, tip=1.15).render("broad")


def narrow():
    return spray(2, 130, 0.180, 0.30, (0.056, 0.146, 0.030), forks=9, droop=0.24, tip=1.25).render("narrow")


def palm():
    """A frond from its stem at the left to its point at the right."""
    s = Sheet(3)
    rng = s.rng
    t = np.linspace(0, 1, 60)
    s.stem(np.stack([t * 0.985, np.full(60, 0.5), 0.02 - 0.0 * t], -1), 0.0125 * (1 - t * 0.9), (0.20, 0.19, 0.055))
    pairs = 54
    for i in range(pairs):
        u = 0.075 + 0.90 * i / pairs
        reach = 0.455 * (math.sin(math.pi * (0.13 + 0.83 * u)) ** 0.55)
        for side in (-1, 1):
            lean = 1.18 - 0.62 * u + rng.uniform(-0.07, 0.07)
            size = reach * rng.uniform(0.90, 1.02)
            length = min(size / math.sin(lean) if lean > 0.6 else size * 1.2, (0.99 - u) / max(math.cos(lean), 0.05), 0.47 / math.sin(lean))
            s.leaf((u, 0.5), side * lean, length, 0.0245, (0.070, 0.145, 0.022), curl=0.10, fold=0.55, veins=0.01, tip=1.9, height=rng.uniform(-0.01, 0.015), rows=40, columns=9, wear=0.55)
    return s.render("palm")


def fern():
    """Leaflets in rows on both sides of a stem, each with a wavy edge."""
    s = Sheet(4)
    rng = s.rng
    t = np.linspace(0, 1, 50)
    s.stem(np.stack([t * 0.98, np.full(50, 0.5), np.zeros(50)], -1), 0.0095 * (1 - t * 0.85), (0.13, 0.10, 0.03))
    pairs = 27
    for i in range(pairs):
        u = 0.08 + 0.895 * i / pairs
        reach = 0.44 * math.sin(math.pi * (0.22 + 0.775 * u)) ** 0.85
        for side in (-1, 1):
            lean = side * (1.34 - 0.55 * u + rng.uniform(-0.05, 0.05))
            s.leaf((u, 0.5), lean, reach * rng.uniform(0.93, 1.04), 0.041 + 0.006 * (1 - u), (0.062, 0.165, 0.026), curl=0.08, fold=0.25, veins=11, tip=1.75, height=rng.uniform(-0.004, 0.008), rows=60, columns=13, wear=0.35)
    return s.render("fern")


def big():
    s = Sheet(5)
    t = np.linspace(0, 1, 30)
    s.stem(np.stack([t * 0.1, np.full(30, 0.5), np.zeros(30)], -1), 0.013 - 0.004 * t, (0.10, 0.16, 0.04))
    s.rng = np.random.default_rng(12)
    s.leaf((0.06, 0.5), 0.0, 0.92, 0.80, (0.052, 0.170, 0.032), curl=0.05, fold=0.12, veins=11, tip=1.55, rows=420, columns=301, wear=0.45)
    # Straight, so that it stays in the middle of its card.
    p = s.points[-1]
    middle = p.reshape(420, 301, 3)[:, 150:151, 1:2]
    s.points[-1] = (p.reshape(420, 301, 3) - np.concatenate([np.zeros_like(middle), middle - 0.5, np.zeros_like(middle)], -1)).reshape(-1, 3)
    return s.render("big")


def rings():
    """The end of a log, with bark around it."""
    axis = (np.arange(SIZE) + 0.5) / SIZE * 2 - 1
    x, y = np.meshgrid(axis, axis)
    p = np.stack([x, y, np.zeros_like(x)], -1).reshape(-1, 3).astype(F)
    turn = np.arctan2(y, x)
    r = np.hypot(x + 0.05, y - 0.03)
    wavy = r + 0.035 * kit.fbm(p, 2.2, 3, 1).reshape(x.shape)
    ring = np.sin(wavy * 95 + 5 * np.sin(wavy * 9))
    around = np.stack([np.cos(turn) * 9, np.sin(turn) * 9, wavy * 1.2], -1).reshape(-1, 3).astype(F)
    ray = kit.noise(around, 3.0, 4).reshape(x.shape)
    crack = step(0.045, 0.0, np.abs(kit.noise(around, 0.42, 7).reshape(x.shape))) * step(0.08, 0.3, wavy) * step(0.95, 0.6, wavy)
    grain = kit.fbm(p, 40, 3, 9).reshape(x.shape)
    chop = kit.ridged(p * np.array([1, 0.25, 1], F), 5, 2, 11).reshape(x.shape)
    tone = 0.80 + 0.13 * ring + 0.10 * ray + 0.12 * grain - 0.60 * crack
    wood = mix((0.36, 0.20, 0.085), (0.56, 0.37, 0.185), step(0.25, 0.75, wavy)) * tone[..., None]
    height = 0.0012 * ring + 0.0016 * grain - 0.012 * crack + 0.006 * chop
    slope_x, slope_y = np.gradient(height, axis=1) * SIZE / 2, np.gradient(height, axis=0) * SIZE / 2
    normal = np.stack([-slope_x, slope_y, np.ones_like(x)], -1)
    normal /= np.linalg.norm(normal, axis=-1, keepdims=True)
    return dict(color=np.clip(wood, 0, 1).astype(F), rough=np.ones((SIZE, SIZE, 1), F), normal=(normal * 0.5 + 0.5).astype(F))


def grass():
    """A tuft that grows from the left edge."""
    s = Sheet(7)
    rng = s.rng
    for i in range(96):
        at = (rng.uniform(-0.01, 0.02), 0.5 + rng.normal(0, 0.12))
        lean = (at[1] - 0.5) * 1.5 + rng.normal(0, 0.20)
        size = rng.uniform(0.40, 0.97) * (1 - 0.5 * abs(lean))
        while not 0.02 < at[1] + size * math.sin(lean) * 1.1 < 0.98:
            lean *= 0.85
        tone = (0.095, 0.205, 0.036) if rng.uniform() < 0.82 else (0.255, 0.225, 0.080)
        s.leaf(at, lean, size, rng.uniform(0.016, 0.028), tone, curl=0.05, fold=0.35, veins=0.01, tip=2.2, height=rng.uniform(-0.05, 0.05), rows=36, columns=7, wear=0.4)
    return s.render("grass")


def reed():
    """Tall stalks with seed heads."""
    s = Sheet(8)
    rng = s.rng
    for i in range(46):
        y = 0.5 + rng.normal(0, 0.10)
        s.leaf((0.0, y), (y - 0.5) * 1.6 + rng.normal(0, 0.14), rng.uniform(0.35, 0.72), rng.uniform(0.016, 0.026), (0.120, 0.195, 0.045), curl=0.05, fold=0.35, veins=0.01, tip=2.2, height=rng.uniform(-0.05, 0.02), rows=30, columns=7, wear=0.6)
    for i in range(13):
        y = 0.5 + rng.normal(0, 0.08)
        lean = (y - 0.5) * 1.5 + rng.normal(0, 0.12)
        size = rng.uniform(0.68, 0.94)
        t = np.linspace(0, 1, 24)
        path = np.stack([size * t * math.cos(lean), y + size * t * math.sin(lean) + 0.06 * t * t * rng.uniform(-1, 1), np.full(24, 0.05)], -1)
        path[:, 1] = np.clip(path[:, 1], 0.06, 0.94)
        s.stem(path, 0.0035 * (1 - 0.5 * t), (0.235, 0.205, 0.075))
        # Grains along the last quarter.
        for k in range(30):
            u = 0.72 + 0.28 * k / 30
            j = u * 23
            at = path[int(j)] + (path[min(int(j) + 1, 23)] - path[int(j)]) * (j % 1)
            s.leaf(at[:2], lean + (0.55 if k % 2 else -0.55), 0.042 * (1.25 - u * 0.6), 0.013, (0.40, 0.30, 0.125), curl=0.0, fold=0.2, veins=0.01, height=0.06, rows=9, columns=5, wear=0.2)
    return s.render("reed")


def flowers():
    """Thin stalks from the left edge with open blossoms and buds."""
    s = Sheet(9)
    rng = s.rng
    kinds = [((0.86, 0.80, 0.72), 8), ((0.86, 0.52, 0.045), 6), ((0.62, 0.115, 0.215), 5), ((0.40, 0.21, 0.62), 5)]
    for i in range(26):
        y = 0.5 + rng.normal(0, 0.13)
        s.leaf((0.0, y), (y - 0.5) * 1.7 + rng.normal(0, 0.2), rng.uniform(0.22, 0.50), rng.uniform(0.030, 0.055), (0.075, 0.170, 0.030), curl=0.05, fold=0.3, veins=6, tip=1.4, height=rng.uniform(-0.05, 0.0), rows=30, columns=9, wear=0.3)
    for i in range(12):
        y0, far = 0.5 + rng.normal(0, 0.07), 0.12 + 0.76 * (i + 0.5) / 12
        end = np.array([rng.uniform(0.52, 0.90), far])
        t = np.linspace(0, 1, 24)
        path = np.stack([end[0] * t, y0 + (end[1] - y0) * t**1.4, np.full(24, 0.04)], -1)
        s.stem(path, 0.0045 * (1 - 0.4 * t), (0.080, 0.150, 0.035))
        petals, count = kinds[int(rng.integers(0, 4))]
        size, turn = rng.uniform(0.045, 0.075), rng.uniform(0, 6)
        for k in range(count):
            s.leaf(end, turn + k * 2 * math.pi / count, size, size * 5.2 / count, petals, curl=0.10, fold=0.12, veins=0.01, tip=0.72, height=0.08 + 0.002 * (k % 2), rows=20, columns=11, wear=0.0)
        for k in range(16):
            a, r = k * 2.4, size * 0.24 * math.sqrt(k / 16)
            s.leaf(end + r * np.array([math.cos(a), math.sin(a)]), a, 0.012, 0.012, (0.62, 0.36, 0.03), curl=0.0, fold=0.0, veins=0.01, height=0.10, rows=6, columns=5, wear=0.0)
    return s.render("flowers")


# In the order of the layers in shaders/plant.wgsl.
ALL = [broad, narrow, palm, fern, big, rings, grass, reed, flowers]


def steps(fresh=True):
    """Renders the pictures, or reads the ones from last time."""
    layers = []
    for draw in ALL:
        path = os.path.join(WORK, f"leaf.{draw.__name__}.npz")
        if fresh or not os.path.exists(path):
            studio.note("วาดใบ", draw.__name__)
            yield
            np.savez(path, **{k: v.astype(np.float16) for k, v in draw().items()})
        layers.append(dict(np.load(path)))
    layers = [{k: v.astype(F) for k, v in layer.items()} for layer in layers]
    picture = np.concatenate([np.where(l["rough"] > 0.5, l["color"] ** 0.45, 0.25)[::3, ::3] for l in layers], 1)[::-1]
    rgba = np.ones((*picture.shape[:2], 4), F)
    rgba[..., :3] = picture
    image = bpy.data.images.new("sheet", rgba.shape[1], rgba.shape[0])
    image.pixels.foreach_set(rgba.ravel())
    image.filepath_raw, image.file_format = os.path.join(WORK, "foliage.png"), "PNG"
    image.save()
    return layers

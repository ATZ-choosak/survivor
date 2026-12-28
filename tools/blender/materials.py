"""Surfaces that repeat without a seam: `blender --background --python tools/blender/materials.py`.

Their colors are neutral, with 0.5 for "as it is": the game multiplies them, times two, with the
color of whatever is made of them.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import numpy as np

import kit
from kit import step

SIZE = 512
OUT = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "crates", "game", "assets", "materials.tex")

_axis = (np.arange(SIZE) + 0.5) / SIZE
U, W = np.meshgrid(_axis, _axis)


def noise(across, down, seed, u=U, w=W):
    """Smooth noise from -1 to 1 with that many waves on the texture. It repeats at the edges."""
    rng = np.random.default_rng(seed)
    angle = rng.uniform(0, 2 * math.pi, (down, across))
    gx, gy = np.cos(angle), np.sin(angle)
    x, y = u * across, w * down
    x0, y0 = np.floor(x).astype(int), np.floor(y).astype(int)
    fx, fy = x - x0, y - y0
    sx, sy = (f * f * f * (f * (f * 6 - 15) + 10) for f in (fx, fy))

    def corner(i, j):
        a, b = (y0 + j) % down, (x0 + i) % across
        return gx[a, b] * (fx - i) + gy[a, b] * (fy - j)

    top = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * sx
    low = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * sx
    return (top + (low - top) * sy) * 1.5


def fbm(across, down, seed, octaves=5, u=U, w=W):
    out, size = 0, 1.0
    for i in range(octaves):
        if max(across, down) << i > SIZE // 2:
            break
        out = out + noise(across << i, down << i, seed + i, u, w) * size
        size *= 0.5
    return out


def cells(across, down, seed, u=U, w=W, jitter=0.9):
    """Distances to the nearest and second nearest of scattered points, and which one it is."""
    rng = np.random.default_rng(seed)
    px, py = (0.5 + (rng.random((down, across)) - 0.5) * jitter for _ in range(2))
    own = rng.random((down, across))
    x, y = u * across, w * down
    x0, y0 = np.floor(x).astype(int), np.floor(y).astype(int)
    first, second = np.full(x.shape, 9.0), np.full(x.shape, 9.0)
    which = np.zeros(x.shape)
    for j in (-1, 0, 1):
        for i in (-1, 0, 1):
            a, b = (y0 + j) % down, (x0 + i) % across
            d = np.hypot(x0 + i + px[a, b] - x, y0 + j + py[a, b] - y)
            nearer = d < first
            second = np.where(nearer, first, np.minimum(second, d))
            which = np.where(nearer, own[a, b], which)
            first = np.where(nearer, d, first)
    return first, second, which


def finish(height, tone, rough, strength, tint=None):
    """`height` in texture widths times `strength`; `tone` is brightness around 0.5."""
    slope_x = (np.roll(height, -1, 1) - np.roll(height, 1, 1)) * SIZE / 2 * strength
    slope_y = (np.roll(height, -1, 0) - np.roll(height, 1, 0)) * SIZE / 2 * strength
    normal = np.stack([-slope_x, -slope_y, np.ones_like(height)], -1)
    normal /= np.linalg.norm(normal, axis=-1, keepdims=True)
    # Hollows are darker than what stands out.
    blurred = height
    for shift in (1, 2, 4, 8):
        blurred = sum(np.roll(blurred, s, a) for a in (0, 1) for s in (-shift, shift)) / 4
    deep = np.clip((blurred - height) * strength * 14, -0.25, 0.6)
    tone = tone * (1 - deep)
    color = np.repeat(tone[..., None], 3, -1)
    if tint is not None:
        color = color * tint
    # On average it must change nothing.
    color = np.clip(color * (0.5 / color.mean((0, 1))), 0, 1)
    return dict(
        color=color.astype(np.float32),
        rough=np.clip(rough, 0.05, 1)[..., None].astype(np.float32),
        normal=(normal * 0.5 + 0.5).astype(np.float32),
    )


def tinted(amount, color):
    """A color that is mixed in where `amount` is 1; white is no change."""
    return 1 + (np.asarray(color) - 1) * np.clip(amount, 0, 1)[..., None]


def sand():
    ripple = np.sin(2 * math.pi * (W * 7 + 0.35 * noise(3, 3, 1) + 0.12 * noise(9, 9, 2)))
    grain = noise(200, 200, 3) * 0.5 + noise(128, 128, 4) * 0.5
    first, _, which = cells(26, 26, 5)
    pebble = step(0.32, 0.10, first) * (which > 0.86)
    height = 0.0035 * ripple + 0.0011 * grain + 0.007 * pebble + 0.004 * fbm(4, 4, 6, 4)
    tone = 0.5 + 0.05 * ripple + 0.09 * grain + 0.05 * fbm(5, 5, 7) + 0.10 * pebble * (which - 0.93) * 14
    return finish(height, tone, 0.88 - 0.25 * pebble, 1.6, tinted(pebble * 0.6, (0.95, 0.9, 0.9)))


def stamp(x, y, angle, long, wide, bend=0.0, tip=0.6):
    """Lays one leaf or blade over what is there. Returns its texels and, for them, the place
    along it and across it."""
    count, rows = int(long * 1.6) + 2, max(int(wide * 1.7), 1)
    t = np.repeat(np.linspace(0, 1, count), 2 * rows + 1)
    v = np.tile(np.linspace(-1, 1, 2 * rows + 1), count)
    edge = np.sin(math.pi * np.clip(t, 0.001, 1) ** tip) ** 0.7
    way = angle + bend * t
    x = x + np.cos(way) * long * t - np.sin(angle) * v * edge * wide
    y = y + np.sin(way) * long * t + np.cos(angle) * v * edge * wide
    return np.floor(y).astype(int) % SIZE, np.floor(x).astype(int) % SIZE, t, v


def grass():
    """Short turf. The blades that stand up from it are models."""
    height, tone, yellow = 0.004 * fbm(10, 10, 9), np.full((SIZE, SIZE), 0.20), np.zeros((SIZE, SIZE))
    rng = np.random.default_rng(8)
    count = 5200
    for i in range(count):
        level = i / count
        x, y = rng.random(2) * SIZE
        iy, ix, t, v = stamp(x, y, rng.uniform(0, 2 * math.pi), rng.uniform(16, 38), rng.uniform(0.7, 1.5), rng.uniform(-0.7, 0.7), 0.8)
        fold = 1 - np.abs(v)
        height[iy, ix] = 0.008 * level + 0.002 * fold
        tone[iy, ix] = (0.30 + 0.20 * level + rng.uniform(-0.05, 0.05)) * (0.85 + 0.2 * fold) * (0.75 + 0.35 * t)
        yellow[iy, ix] = rng.random() ** 3
    tone = tone * (1 + 0.16 * fbm(4, 4, 10, 3))
    return finish(height, tone, np.full_like(tone, 0.80), 0.8, tinted(yellow, (1.45, 1.06, 0.75)))


def soil():
    """The floor of a forest: crumbs, twigs and the leaves of last year."""
    crumbs = fbm(30, 30, 24, 4)
    first, _, which = cells(46, 46, 21)
    grit = step(0.42, 0.10, first) * (which > 0.55)
    height = 0.006 * fbm(5, 5, 22) + 0.003 * crumbs + 0.004 * grit
    tone = 0.30 + 0.07 * crumbs + 0.10 * grit * which
    hue = np.ones((SIZE, SIZE, 3)) * np.array([1.12, 0.96, 0.78])
    rng = np.random.default_rng(25)
    colors = np.array([(1.35, 0.98, 0.62), (1.45, 0.85, 0.50), (1.15, 1.02, 0.80), (1.05, 1.10, 0.62)])
    count = 760
    for i in range(count):
        x, y = rng.random(2) * SIZE
        level = i / count
        if rng.random() < 0.22:
            iy, ix, t, v = stamp(x, y, rng.uniform(0, 6.3), rng.uniform(30, 95), rng.uniform(0.9, 1.8), rng.uniform(-0.3, 0.3), 1.0)
            height[iy, ix] = 0.014 + 0.004 * np.sqrt(1 - v * v)
            tone[iy, ix] = rng.uniform(0.30, 0.50) * (0.8 + 0.3 * (1 - np.abs(v)))
            hue[iy, ix] = (1.12, 0.98, 0.85)
            continue
        long = rng.uniform(24, 52)
        iy, ix, t, v = stamp(x, y, rng.uniform(0, 6.3), long, long * rng.uniform(0.17, 0.27), rng.uniform(-0.4, 0.4), 0.85)
        rib = np.exp(-((v / 0.10) ** 2))
        vein = np.clip(np.sin((t * 8 - np.abs(v) * 1.2) * 2 * math.pi), 0.5, 1) - 0.5
        height[iy, ix] = 0.006 + 0.006 * level + 0.007 * np.abs(v) ** 2 * rng.uniform(-0.5, 1.2) + 0.002 * rib
        tone[iy, ix] = (0.26 + 0.20 * level + rng.uniform(-0.06, 0.10)) * (1 - 0.18 * rib - 0.15 * vein) * (1 - 0.25 * (np.abs(v) > 0.86))
        hue[iy, ix] = colors[rng.integers(0, 4)]
    return finish(height, tone, np.full_like(tone, 0.90), 1.2, hue)


def rock():
    """Weathered granite: broken faces, a few long cracks and grains of different minerals."""
    u, w = U + 0.02 * noise(4, 4, 31) + 0.006 * noise(17, 17, 32), W + 0.02 * noise(4, 4, 33) + 0.006 * noise(17, 17, 34)
    # Every face of the broken stone is tilted another way.
    height = np.zeros_like(U)
    edge = np.zeros_like(U)
    for count, depth, seed in ((5, 0.030, 35), (11, 0.013, 36), (24, 0.005, 37)):
        first, second, which = cells(count, count, seed, u, w)
        tilt = which * 2 * math.pi * 7
        height += depth * (0.5 * noise(count, count, seed + 20) + first * np.cos(tilt) * 0.9)
        edge = np.maximum(edge, step(0.10, 0.0, second - first) * depth / 0.030)
    grain = noise(170, 170, 43)
    pits = fbm(24, 24, 49, 4)
    crack = step(0.016, 0.0, np.abs(noise(2, 3, 39, u, w))) * step(-0.1, 0.25, noise(3, 3, 40))
    _, _, mineral = cells(120, 120, 44)
    height += 0.006 * pits + 0.0012 * grain - 0.016 * crack
    tone = 0.50 + 0.10 * fbm(4, 4, 45) + 0.07 * pits + 0.05 * grain + 0.10 * (mineral > 0.92) - 0.12 * (mineral < 0.09) - 0.20 * crack + 0.07 * edge
    lichen = step(0.20, 0.70, fbm(5, 5, 46)) * step(0.30, 0.05, np.abs(noise(30, 30, 47)))
    warm = step(-0.1, 0.8, fbm(2, 2, 48))
    return finish(height, tone + 0.12 * lichen, 0.84 + 0.06 * grain, 1.0, tinted(lichen * 0.7, (0.98, 1.06, 0.78)) * tinted(warm * 0.6, (1.10, 1.0, 0.88)))


def plank():
    """One surface of a board; the grain runs along U."""
    w = W + 0.012 * noise(2, 5, 51) + 0.004 * noise(5, 16, 52)
    rings = noise(1, 26, 53, U, w) + 0.6 * noise(2, 60, 54, U, w)
    fibre = noise(6, 200, 55, U, w)
    first, _, which = cells(2, 6, 56, U, W)
    knot = step(0.15, 0.02, first) * (which > 0.72)
    ring = np.sin(first * 60) * step(0.34, 0.05, first) * (which > 0.72)
    split = step(0.045, 0.0, np.abs(noise(2, 11, 57, U, w))) * step(0.25, 0.6, noise(3, 9, 58))
    height = 0.0040 * rings + 0.0022 * fibre + 0.0012 * ring - 0.016 * split - 0.002 * knot
    tone = 0.5 + 0.13 * rings + 0.09 * fibre + 0.05 * ring - 0.22 * knot - 0.34 * split + 0.07 * fbm(3, 3, 59)
    grey = step(-0.1, 0.6, fbm(2, 4, 60))
    return finish(height, tone, 0.74 + 0.12 * fibre, 1.3, tinted(grey * 0.7, (0.92, 1.0, 1.08)))


def bark():
    """Long ridges that part and join again, with furrows in between. Grows along U."""
    w = W + 0.016 * noise(3, 5, 61) + 0.007 * noise(11, 18, 62) + 0.003 * noise(30, 40, 63)
    ridge = 1 - np.abs(noise(2, 13, 64, U, w)) * 2.0
    second = 1 - np.abs(noise(5, 27, 65, U, w)) * 1.8
    furrow = np.clip(np.maximum(ridge, 0) * 0.55 + np.maximum(second, 0) * 0.45, 0, 1)
    # The ridges are broken into plates.
    plates = step(-0.10, 0.12, noise(14, 34, 66, U, w))
    fibre = noise(26, 150, 69, U, w)
    crumbs = fbm(40, 90, 70, 3, U, w)
    height = 0.030 * furrow**1.3 + 0.006 * plates * furrow + 0.0035 * fibre + 0.004 * crumbs
    tone = 0.12 + 0.36 * furrow + 0.07 * plates * furrow + 0.09 * fibre + 0.10 * crumbs
    moss = step(0.15, 0.7, fbm(3, 5, 71)) * step(0.35, 0.8, furrow)
    return finish(height, tone, np.full_like(tone, 0.92), 0.9, tinted(moss * 0.55, (0.86, 1.12, 0.62)))


def metal():
    dent = step(0.42, 0.0, cells(7, 7, 71)[0])
    scratch = step(0.03, 0.0, np.abs(noise(3, 40, 72, U + 0.1 * W, W))) + step(0.03, 0.0, np.abs(noise(30, 4, 73)))
    rust = step(0.0, 0.55, fbm(5, 5, 74, 6))
    scale = fbm(24, 24, 75, 4)
    height = -0.004 * dent + rust * (0.004 + 0.004 * scale) - 0.0012 * scratch
    tone = 0.55 + 0.06 * noise(4, 120, 76) + 0.07 * scratch - rust * (0.16 - 0.12 * scale)
    return finish(height, tone, 0.34 + 0.52 * rust + 0.08 * noise(12, 12, 77), 1.4, tinted(rust, (1.45, 0.82, 0.55)))


def cloth():
    across, down = 84, 84
    x, y = U * across + 0.25 * noise(9, 9, 81), W * down + 0.25 * noise(9, 9, 82)
    over = (np.floor(x) + np.floor(y)) % 2 == 0
    thread_x, thread_y = np.sin(math.pi * (x % 1)), np.sin(math.pi * (y % 1))
    weave = np.where(over, thread_y * (0.6 + 0.4 * thread_x), thread_x * (0.6 + 0.4 * thread_y))
    creases = fbm(3, 3, 83, 3)
    stain = step(0.1, 0.7, fbm(3, 3, 84))
    height = 0.0024 * weave + 0.018 * creases
    tone = 0.36 + 0.20 * weave + 0.06 * noise(84, 84, 85) + 0.05 * creases - 0.12 * stain
    return finish(height, tone, np.full_like(tone, 0.95), 1.2, tinted(stain, (1.05, 0.95, 0.8)))


def masonry():
    """Blocks of a temple, three and a half metres of wall, worn and cracked."""
    rows = 6
    y = W * rows + 0.03 * noise(8, 8, 91)
    row = np.floor(y).astype(int) % rows
    rng = np.random.default_rng(92)
    x = U * 3 + 0.5 * (row % 2) + 0.03 * noise(8, 8, 93)
    column = np.floor(x).astype(int) % 3
    own = rng.random((rows, 3))[row, column]
    fx, fy = x % 1, y % 1
    edge = np.minimum(np.minimum(fx, 1 - fx) * 2.0, np.minimum(fy, 1 - fy)) + 0.035 * fbm(10, 10, 94)
    block = step(0.015, 0.10, edge)
    a, b, _ = cells(4, 4, 95, U + 0.03 * noise(6, 6, 96), W + 0.03 * noise(6, 6, 97))
    crack = step(0.035, 0.0, b - a) * step(0.0, 0.4, noise(3, 3, 98))
    # Every third block carries a worn spiral.
    r, angle = np.hypot((fx - 0.5) * 2, fy - 0.5), np.arctan2(fy - 0.5, (fx - 0.5) * 2)
    carved = step(0.3, 0.7, np.sin(r * 44 + angle)) * step(0.36, 0.30, r) * (own > 0.70)
    height = 0.026 * block + 0.010 * fbm(8, 8, 99, 6) + 0.008 * own * block - 0.012 * crack - 0.007 * carved
    tone = 0.26 + 0.24 * block + 0.12 * (own - 0.5) + 0.10 * fbm(7, 7, 100, 6) - 0.14 * crack - 0.07 * carved
    moss = np.clip(step(0.1, 0.6, fbm(4, 4, 101)) * (1.2 - block) + 0.5 * step(0.35, 0.8, fbm(4, 4, 102)), 0, 1)
    return finish(height, tone, 0.86 - 0.1 * block, 0.9, tinted(moss, (0.72, 1.08, 0.55)))


def hide():
    a, b, which = cells(26, 26, 111, U + 0.015 * noise(9, 9, 112), W + 0.015 * noise(9, 9, 113))
    scale = step(0.0, 0.35, b - a)
    folds = 1 - np.abs(noise(5, 12, 114))
    height = 0.006 * scale + 0.014 * folds ** 3 + 0.004 * fbm(9, 9, 115)
    tone = 0.36 + 0.14 * scale + 0.08 * (which - 0.5) + 0.10 * fbm(6, 6, 116)
    return finish(height, tone, 0.55 + 0.15 * noise(12, 12, 117), 1.1)


def chipped():
    """Stone as it breaks from the blows of a tool."""
    a, b, which = cells(9, 9, 121, U + 0.02 * noise(6, 6, 122), W + 0.02 * noise(6, 6, 123))
    rng = np.random.default_rng(124)
    tilt = np.sin(which * 91) * (U * 9 % 1 - 0.5) + np.cos(which * 57) * (W * 9 % 1 - 0.5)
    height = 0.012 * which + 0.010 * (1 - a) + 0.003 * tilt + 0.003 * fbm(16, 16, 125)
    tone = 0.44 + 0.16 * (which - 0.5) + 0.08 * fbm(12, 12, 126) + 0.10 * step(0.07, 0.0, b - a)
    del rng
    return finish(height, tone, 0.62 + 0.15 * which, 1.0)


def rope():
    """Strands twisted around U, twelve turns."""
    lay = (U * 12 + W * 6) % 1
    strand = np.sin(math.pi * lay)
    yarn = np.sin(2 * math.pi * (U * 24 - W * 48))
    height = 0.016 * strand + 0.0022 * yarn
    tone = 0.24 + 0.30 * strand + 0.05 * yarn + 0.07 * noise(60, 60, 131)
    return finish(height, tone, np.full_like(tone, 0.93), 1.0)


# In the order of `Texture` in shapes.rs.
ALL = [sand, grass, soil, rock, plank, bark, metal, cloth, masonry, hide, chipped, rope]



def ui_tiles():
    """Lit pictures of paper, wood, leather and brass for boards and buttons, in shades of grey."""
    fibre = np.abs(noise(60, 9, 141)) + np.abs(noise(9, 60, 142))
    blotch = fbm(3, 3, 143, 5)
    paper = finish(0.004 * fbm(5, 5, 144, 6) + 0.0006 * fibre, 0.5 + 0.05 * blotch + 0.02 * fibre, np.ones_like(U), 1.0)
    brushed = noise(3, 220, 145)
    brass = finish(0.0008 * brushed + 0.002 * fbm(8, 8, 146), 0.5 + 0.05 * brushed + 0.05 * fbm(4, 4, 147), np.ones_like(U), 1.0)
    tiles = []
    for made, contrast in ((paper, 0.5), (plank(), 0.8), (hide(), 0.28), (brass, 0.6)):
        normal = made["normal"] * 2 - 1
        # Light from the upper left.
        light = np.clip(normal @ np.array([-0.45, 0.55, 0.70]), 0, None) / 0.70
        shade = made["color"].mean(-1) * light
        shade = 0.8 * (1 + (shade / shade.mean() - 1) * contrast)
        small = shade.reshape(SIZE // 2, 2, SIZE // 2, 2).mean((1, 3))
        tiles.append((np.clip(small, 0, 1) * 255).astype(np.uint8)[::-1])
    return np.stack(tiles)


if __name__ == "__main__":
    import bpy

    layers = [make() for make in ALL]
    kit.write_textures(OUT, layers)
    ui_tiles().tofile(os.path.join(os.path.dirname(OUT), "ui.grey"))
    print(f"  materials.tex: {os.path.getsize(OUT) / 1e6:.1f} MB")
    rows = [np.concatenate([l[key] if key != "color" else l[key] ** 0.45 for l in layers[i : i + 6]], 1) for i in (0, 6) for key in ("color", "normal")]
    whole = np.concatenate(rows, 0)[::-2, ::2]
    rgba = np.ones((*whole.shape[:2], 4), np.float32)
    rgba[..., :3] = whole
    image = bpy.data.images.new("sheet", rgba.shape[1], rgba.shape[0])
    image.pixels.foreach_set(rgba.ravel())
    image.filepath_raw = os.path.join(os.path.dirname(OUT), "..", "..", "..", "target", "blender", "materials.png")
    image.file_format = "PNG"
    image.save()

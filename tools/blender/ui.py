"""The pieces that menus and the HUD are put together from:
`blender --background --python tools/blender/ui.py -- [name ...]`.

Writes crates/game/assets/ui/*.png with two pixels to a point of the screen. What each is for,
and which of them stretch, is in art/README.md. A piece that was painted by hand must not be made
again here.
"""

import math
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np

import art
import kit
from kit import fbm, noise, step

OUT = os.path.join(art.ASSETS, "ui")
TAU, PI = math.tau, math.pi

GOLD, GREEN, RED = (0.925, 0.745, 0.384), (0.44, 0.784, 0.486), (0.933, 0.32, 0.282)
SLATE, DEEP = (0.055, 0.080, 0.112), (0.030, 0.046, 0.066)
STEEL = (0.40, 0.475, 0.55)
BRASS, OLD_BRASS = (0.80, 0.60, 0.30), (0.30, 0.19, 0.08)


# ---------------------------------------------------------------- a canvas


class Canvas:
    """Layers over each other, measured in pixels from the middle, y down."""

    def __init__(self, w, h=None):
        h = h or w
        self.w, self.h = w, h
        y, x = np.mgrid[0:h, 0:w].astype(float)
        self.x, self.y = x + 0.5 - w / 2, y + 0.5 - h / 2
        self.color, self.alpha = np.zeros((h, w, 3)), np.zeros((h, w))

    def put(self, color, cover):
        """Paint of a color, or one color for every pixel, where `cover` is up to 1."""
        cover = np.clip(np.broadcast_to(cover, self.alpha.shape), 0, 1)
        color = np.broadcast_to(np.asarray(color, float), self.color.shape)
        out = cover + self.alpha * (1 - cover)
        mixed = color * cover[..., None] + self.color * (self.alpha * (1 - cover))[..., None]
        self.color = mixed / np.maximum(out, 1e-6)[..., None]
        self.alpha = out

    def light(self, amount):
        """Makes what is there brighter or darker."""
        self.color = np.clip(self.color * (1 + np.asarray(amount))[..., None], 0, 1)

    def cut(self, cover):
        self.alpha = self.alpha * np.clip(cover, 0, 1)

    def grain(self, scale=0.08, octaves=4, seed=1):
        return fbm(np.stack([self.x, self.y, np.zeros_like(self.x)], -1).reshape(-1, 3) * scale, 1.0, octaves, seed).reshape(self.h, self.w)

    def speck(self, seed=1):
        return np.random.default_rng(seed).normal(0, 1, (self.h, self.w))

    # Distances to an edge in pixels, below 0 inside.

    def slab(self, inset, chamfer):
        """A plate with cut corners."""
        dx, dy = np.abs(self.x) - self.w / 2 + inset, np.abs(self.y) - self.h / 2 + inset
        return np.maximum(np.maximum(dx, dy), (dx + dy + chamfer) / math.sqrt(2))

    def disc(self, r, x=0.0, y=0.0):
        return np.hypot(self.x - x, self.y - y) - r

    def shape(self, points):
        """A closed shape with straight edges."""
        p = np.array(points, float)
        far, inside = np.full(self.x.shape, 1e9), np.zeros(self.x.shape, bool)
        for a, b in zip(p, np.roll(p, -1, 0)):
            e = b - a
            wx, wy = self.x - a[0], self.y - a[1]
            t = np.clip((wx * e[0] + wy * e[1]) / max(e @ e, 1e-9), 0, 1)
            far = np.minimum(far, np.hypot(wx - t * e[0], wy - t * e[1]))
            crosses = (a[1] > self.y) != (b[1] > self.y)
            with np.errstate(divide="ignore", invalid="ignore"):
                inside ^= crosses & (self.x < e[0] * (self.y - a[1]) / e[1] + a[0])
        return np.where(inside, -far, far)

    def line(self, a, b, r):
        a, b = np.array(a, float), np.array(b, float)
        e = b - a
        wx, wy = self.x - a[0], self.y - a[1]
        t = np.clip((wx * e[0] + wy * e[1]) / max(e @ e, 1e-9), 0, 1)
        return np.hypot(wx - t * e[0], wy - t * e[1]) - r

    def save(self, name):
        art.write_png(os.path.join(OUT, name + ".png"), np.concatenate([self.color, self.alpha[..., None]], -1))


def fill(d):
    """How much of a pixel is inside."""
    return np.clip(0.5 - d, 0, 1)


def rim(d, width):
    """The band just inside an edge."""
    return fill(d) * (1 - fill(d + width))


def glow(d, reach):
    return np.exp(-np.maximum(d, 0) / reach) * np.clip(1 - np.maximum(d, 0) / (reach * 4), 0, 1)


def slope(d):
    """Which way the edge faces: 1 to the light, which comes from above and a little left."""
    gy, gx = np.gradient(d)
    return np.clip(-(gy * 0.9 + gx * 0.42), -1, 1)


def bevel(c, d, width, color, strength=0.5, seed=3):
    """A metal band inside an edge, lit from above and worn."""
    worn = 0.10 * c.grain(0.11, 4, seed) + 0.025 * c.speck(seed)
    shade = 1 + strength * slope(d) + worn
    c.put(np.clip(np.asarray(color)[None, None] * shade[..., None], 0, 1), rim(d, width))
    c.put((0, 0, 0), 0.55 * rim(d + width, 1.6))


# ---------------------------------------------------------------- boards


def slate():
    """What fills the boards; its edges fit together."""
    n = 256
    rng = np.random.default_rng(5)
    f = np.fft.fftfreq(n)
    fx, fy = np.meshgrid(f, f)
    tone = np.zeros((n, n))
    # Brushed sideways, with soft clouds.
    for sx, sy, amount in ((2.0, 40.0, 0.5), (14.0, 14.0, 0.9), (0.5, 0.5, 0.35)):
        wave = np.fft.ifft2(np.fft.fft2(rng.normal(0, 1, (n, n))) * np.exp(-((fx * 60 / sx) ** 2 + (fy * 60 / sy) ** 2) * 0.5 if sx > 1 else -(fx * 0))).real
        tone += amount * wave / wave.std()
    tone /= tone.std()
    c = Canvas(n)
    c.put(np.asarray(SLATE)[None, None] * (1 + 0.085 * tone[..., None]), 0.90)
    c.save("slate")


def panel():
    """The frame around a board. The middle is empty, `slate` shows through."""
    c = Canvas(128)
    d = c.slab(3, 14)
    c.put((0, 0, 0), 0.30 * fill(d - 3) * (1 - fill(d + 4)))
    # Dark towards the edges.
    c.put(DEEP, 0.55 * fill(d) * np.clip(1 + d / 34, 0, 1) ** 1.6)
    bevel(c, d, 4.2, tuple(v * 0.62 for v in STEEL), 0.45)
    c.put(STEEL, 0.30 * rim(d + 9.5, 1.2))
    # Brackets on the corners, held by rivets.
    dx, dy = np.abs(c.x) - 61, np.abs(c.y) - 61
    corner = np.maximum(np.maximum(-dx - 27, -dy - 27), np.minimum(-dx - 9.5, -dy - 9.5))
    bracket = np.maximum(d, corner)
    c.put((0, 0, 0), 0.45 * fill(np.maximum(d, corner - 2)))
    worn = 0.12 * c.grain(0.10, 4, 9) + 0.03 * c.speck(9)
    shade = 0.80 + 0.42 * slope(bracket) * rim(bracket, 2.2) + worn
    c.put(np.clip(np.asarray(STEEL)[None, None] * shade[..., None], 0, 1), fill(bracket))
    for sx in (-1, 1):
        for sy in (-1, 1):
            r = c.disc(2.7, sx * 50.5, sy * 50.5)
            c.put((0.02, 0.03, 0.04), 0.7 * fill(r - 1.0))
            c.put(np.clip(np.asarray((0.62, 0.70, 0.78))[None, None] * (0.8 + 0.5 * slope(r))[..., None], 0, 1), fill(r))
    c.save("panel")


def panel_edge():
    """A line in any color over the frame, for what is good, bad or chosen."""
    c = Canvas(128)
    d = c.slab(3, 14)
    c.put((1, 1, 1), 0.95 * rim(d + 0.4, 3.4))
    c.put((1, 1, 1), 0.22 * fill(d + 3) * glow(-d - 3, 7))
    c.save("panel_edge")


def alarm():
    c = Canvas(96)
    d = c.slab(3, 12)
    c.put((0, 0, 0), 0.35 * fill(d - 3))
    tone = 1 + 0.16 * c.grain(0.07, 4, 21) + 0.03 * c.speck(21)
    c.put(np.asarray((0.27, 0.045, 0.05))[None, None] * tone[..., None], 0.94 * fill(d))
    c.put((0.09, 0.01, 0.015), 0.6 * fill(d) * np.clip(1 + d / 20, 0, 1) ** 1.5)
    bevel(c, d, 3.4, (0.80, 0.24, 0.20), 0.4)
    c.save("alarm")


def chip():
    """A board for one line of words."""
    c = Canvas(64)
    d = c.slab(3, 10)
    c.put((0, 0, 0), 0.35 * fill(d - 2.5))
    tone = 1 + 0.12 * c.grain(0.07, 4, 23) + 0.03 * c.speck(23) - 0.20 * c.y / 64
    c.put(np.asarray(SLATE)[None, None] * tone[..., None], 0.90 * fill(d))
    bevel(c, d, 2.8, tuple(v * 0.66 for v in STEEL), 0.42)
    c.save("chip")


def label():
    """Behind words that stand in the world."""
    c = Canvas(48)
    d = c.slab(7, 8)
    c.put((0.02, 0.03, 0.045), 0.58 * np.clip(0.5 - d / 7, 0, 1))
    c.save("label")


# ---------------------------------------------------------------- slots and buttons


def recess(size, chamfer, back, edge, shine=None, depth=0.6):
    """A hollow in the board."""
    c = Canvas(size)
    d = c.slab(3, chamfer)
    c.put((0, 0, 0), 0.40 * fill(d - 2.5))
    tone = 1 + 0.10 * c.grain(0.06, 3, 31) + 0.025 * c.speck(31)
    tone += 0.16 * c.y / size
    c.put(np.asarray(back)[None, None] * tone[..., None], 0.96 * fill(d))
    # The upper edge throws a shadow into it.
    high = np.clip(1 + (d - np.clip(c.y, -30, 30) * 0.10) / 13, 0, 1)
    c.put((0.01, 0.015, 0.02), depth * fill(d) * high**2)
    if shine is not None:
        c.put(shine, 0.40 * fill(d) * glow(-d, 6))
    bevel(c, d, 2.6 if shine is None else 3.8, edge, 0.42, 7)
    return c


def slot():
    recess(96, 10, (0.105, 0.145, 0.190), tuple(v * 0.70 for v in STEEL)).save("slot")


def slot_hover():
    recess(96, 10, (0.165, 0.215, 0.270), (0.72, 0.62, 0.42)).save("slot_hover")


def slot_ready():
    recess(96, 10, (0.105, 0.155, 0.180), (0.34, 0.62, 0.40)).save("slot_ready")


def slot_lit():
    recess(96, 10, (0.200, 0.185, 0.145), GOLD, GOLD, 0.35).save("slot_lit")


def key(name, size, face, edge, shift=0.0, shine=None):
    """Raised, unlike a slot."""
    c = Canvas(size)
    d = c.slab(3, 9)
    c.put((0, 0, 0), 0.42 * fill(c.slab(1.5, 9)))
    tone = 1 + 0.10 * c.grain(0.05, 3, 41) + 0.028 * c.speck(41) - (0.30 - shift) * c.y / size
    c.put(np.clip(np.asarray(face)[None, None] * tone[..., None], 0, 1), 0.98 * fill(d))
    c.put((1, 1, 1), max(0.10 - shift, 0) * rim(d + 3.2, 1.4) * np.clip(-c.y / size * 4, 0, 1))
    if shine is not None:
        c.put(shine, 0.30 * fill(d) * glow(-d, 8))
    bevel(c, d, 3.0, edge, 0.45 - shift, 13)
    c.save(name)


def button():
    key("button", 96, (0.155, 0.205, 0.260), tuple(v * 0.85 for v in STEEL))


def button_hover():
    key("button_hover", 96, (0.285, 0.265, 0.215), GOLD, shine=GOLD)


def button_down():
    key("button_down", 96, (0.095, 0.110, 0.125), tuple(v * 0.8 for v in GOLD), 0.6)


def key_cap():
    c = Canvas(56)
    # The side of the key shows below its face.
    d = c.slab(3, 9)
    c.put((0, 0, 0), 0.45 * fill(c.slab(1.5, 9)))
    c.put((0.085, 0.11, 0.14), fill(d))
    lift = np.maximum(d, c.y - 19)
    tone = 1 + 0.02 * c.speck(3) - 0.25 * c.y / 56
    c.put(np.asarray((0.175, 0.225, 0.28))[None, None] * tone[..., None], fill(lift))
    bevel(c, lift, 2.2, (0.52, 0.59, 0.65), 0.35)
    c.save("key")


def checkbox():
    recess(56, 8, (0.105, 0.145, 0.190), tuple(v * 0.8 for v in STEEL)).save("checkbox")


def checkbox_on():
    c = recess(56, 8, (0.200, 0.185, 0.145), GOLD, GOLD, 0.35)
    tick = np.minimum(c.line((-11, 1), (-3, 9), 2.9), c.line((-3, 9), (12, -10), 2.9))
    c.put((0, 0, 0), 0.6 * fill(tick - 2))
    c.put((1.0, 0.86, 0.52), fill(tick))
    c.save("checkbox_on")


# ---------------------------------------------------------------- bars and gauges


def bar():
    c = Canvas(64, 28)
    d = c.slab(1.5, 7)
    c.put((0.02, 0.03, 0.045), 0.96 * fill(d))
    c.put((0, 0, 0), 0.5 * fill(d) * np.clip(-c.y / 10, 0, 1))
    bevel(c, d, 2.4, tuple(v * 0.72 for v in STEEL), 0.40)
    c.save("bar")


def bar_fill():
    """In grey, the game gives it its color."""
    c = Canvas(64, 20)
    d = c.slab(0.5, 4)
    high = 0.5 - c.y / 20
    tone = 0.58 + 0.36 * high + 0.20 * np.exp(-(((high - 0.76) / 0.10) ** 2))
    c.put(np.repeat(np.clip(tone, 0, 1)[..., None], 3, -1), fill(d))
    c.save("bar_fill")


def gauge():
    c = Canvas(192)
    d = c.disc(93)
    c.put((0, 0, 0), 0.4 * fill(d - 2))
    c.put(np.asarray((0.060, 0.085, 0.115))[None, None] * (1 + 0.10 * c.grain(0.05, 3, 6) + 0.025 * c.speck(6))[..., None], 0.95 * fill(d))
    bevel(c, d, 4.5, tuple(v * 0.75 for v in STEEL), 0.42)
    groove = np.maximum(c.disc(85), -c.disc(69))
    c.put((0.015, 0.022, 0.032), 0.95 * fill(groove))
    c.put(STEEL, 0.30 * rim(-c.disc(68), 1.5) * fill(c.disc(70)))
    c.put((0, 0, 0), 0.35 * fill(c.disc(67)) * np.clip(-c.y / 60, 0, 1))
    c.save("gauge")


def gauge_fill():
    """The whole ring in grey. The game cuts it to its share and gives it its color."""
    c = Canvas(192)
    d = np.maximum(c.disc(83.5), -c.disc(70.5))
    high = np.clip((np.hypot(c.x, c.y) - 70.5) / 13, 0, 1)
    tone = 0.62 + 0.22 * high + 0.26 * np.exp(-(((high - 0.70) / 0.16) ** 2))
    c.put(np.repeat(np.clip(tone, 0, 1)[..., None], 3, -1), fill(d))
    c.save("gauge_fill")


def socket():
    """Holds a part of the ship."""
    c = Canvas(136)
    d = c.disc(64)
    c.put((0, 0, 0), 0.4 * fill(d - 2.5))
    c.put(np.asarray((0.10, 0.14, 0.185))[None, None] * (1 + 0.10 * c.grain(0.05, 3, 16) + 0.025 * c.speck(16))[..., None], 0.97 * fill(d))
    c.put((0.01, 0.015, 0.02), 0.65 * fill(d) * np.clip(1 + (d - c.y * 0.16) / 18, 0, 1) ** 2)
    bevel(c, d, 5.5, tuple(v * 0.78 for v in STEEL), 0.42)
    for i in range(4):
        a = i * PI / 2 + PI / 4
        r = c.disc(2.6, 61.2 * math.cos(a), 61.2 * math.sin(a))
        c.put((0.02, 0.03, 0.04), 0.7 * fill(r - 1))
        c.put((0.66, 0.73, 0.80), fill(r))
    c.save("socket")


def socket_ring():
    c = Canvas(136)
    d = c.disc(58)
    c.put((1, 1, 1), rim(d, 3.6))
    c.put((1, 1, 1), 0.28 * fill(d) * glow(-d - 3, 6))
    c.save("socket_ring")


def valve():
    """A wheel to turn, in grey."""
    c = Canvas(160)
    ring = np.abs(c.disc(62)) - 7
    d = ring
    for i in range(3):
        a = i * TAU / 3 - PI / 2
        d = np.minimum(d, c.line((0, 0), (62 * math.cos(a), 62 * math.sin(a)), 5))
    d = np.minimum(d, c.disc(15))
    tone = 0.74 + 0.30 * slope(d) * np.clip(1 + d / 6, 0, 1) + 0.10 * c.grain(0.09, 4, 4)
    c.put((0, 0, 0), 0.5 * fill(d - 2.5))
    c.put(np.repeat(np.clip(tone, 0, 1)[..., None], 3, -1), fill(d))
    c.put((0.08, 0.08, 0.08), fill(c.disc(5.5)))
    c.save("valve")


# ---------------------------------------------------------------- the dial


def dial(name, night):
    c = Canvas(448)
    R = 148.0
    c.y = c.y - 14
    if night:
        c.put((1.0, 0.12, 0.08), 0.50 * glow(c.disc(R + 26), 13))
    # What it hangs from, and the points of a compass.
    loop = np.abs(c.disc(21, 0, -R - 52)) - 5.5
    c.put(OLD_BRASS, fill(loop - 2))
    metal = lambda d, seed=5: np.clip(np.asarray(BRASS)[None, None] * (0.92 + 0.42 * slope(d) + 0.10 * c.grain(0.07, 4, seed) + 0.02 * c.speck(seed))[..., None], 0, 1)
    c.put(metal(loop), fill(loop))
    for i in range(8):
        a = i * PI / 4
        w, s = np.array((math.cos(a), math.sin(a))), np.array((-math.sin(a), math.cos(a)))
        long = 49 if i % 2 == 0 else 35
        d = c.shape([w * (R + 8) - s * 17, w * (R + long), w * (R + 8) + s * 17])
        c.put(OLD_BRASS, fill(d - 2.5))
        side = c.x * s[0] + c.y * s[1]
        c.put(metal(d) * np.where(side * (s[1] + s[0] * 0.4) > 0, 0.72, 1.08)[..., None].clip(0, 1.2), fill(d))
    d = c.disc(R + 26)
    c.put((0, 0, 0), 0.4 * fill(d - 3))
    c.put(OLD_BRASS, fill(d))
    band = np.maximum(c.disc(R + 23), -c.disc(R + 3))
    r = np.hypot(c.x, c.y)
    turn = np.sin(((r - R - 3) / 20).clip(0, 1) * PI)
    c.put(np.clip(metal(d) * (0.62 + 0.55 * turn)[..., None], 0, 1), fill(band))
    for i in range(60):
        a = i * TAU / 60
        w = (math.cos(a), math.sin(a))
        inner = 8 if i % 5 else 5
        tick = c.line((w[0] * (R + inner), w[1] * (R + inner)), (w[0] * (R + 17), w[1] * (R + 17)), 0.8 if i % 5 else 1.7)
        c.put((0.16, 0.09, 0.03), 0.75 * fill(tick))
    face = c.disc(R)
    # The sky above, the night below, painted on enamel.
    up = -c.y / R
    blend = lambda stops: np.stack([np.interp(up, [s[0] for s in stops], [s[1][k] for s in stops]) for k in range(3)], -1)
    cloud = 0.045 * c.grain(0.018, 5, 12)
    dusk = (0.62, 0.14, 0.13) if night else (0.76, 0.40, 0.22)
    sky = blend([(-1.0, (0.055, 0.055, 0.16)), (-0.45, (0.13, 0.10, 0.27)), (-0.12, dusk), (0.0, (0.86, 0.50, 0.26)), (0.001, (0.97, 0.82, 0.55)), (0.30, (0.60, 0.80, 0.90)), (1.0, (0.20, 0.47, 0.72))])
    if night:
        sky = np.where(up[..., None] > 0, sky * (0.62, 0.62, 0.70), sky)
    c.put(np.clip(sky + cloud[..., None], 0, 1), fill(face))
    # The sun, with long and short rays.
    sy = -84
    a = np.arctan2(c.y - sy, c.x)
    far = np.hypot(c.x, c.y - sy)
    long = np.where(np.cos(a * 8) > 0, 50, 41)
    ray = np.maximum(np.abs(np.sin(a * 8)) * far * 0.5 - (long - far) * 0.18, far - long)
    c.put((1.0, 0.86, 0.40), 0.40 * glow(c.disc(26, 0, sy), 14) * fill(face))
    c.put((0.93, 0.62, 0.12), fill(ray) * fill(-c.disc(30, 0, sy)))
    disc = c.disc(26.5, 0, sy)
    c.put((0.60, 0.33, 0.04), fill(disc - 1.5))
    c.put(np.clip(np.asarray((1.0, 0.77, 0.20))[None, None] * (1 - 0.0045 * (c.y - sy))[..., None], 0, 1), fill(disc))
    # Clouds with flat bottoms.
    for x, y, s in ((-86, -48, 1.0), (84, -46, 0.8)):
        d = np.full_like(c.x, 1e9)
        for dx, dy, r_ in ((-21, 0, 13), (-3, -9, 19), (17, -2, 14), (31, 3, 9)):
            d = np.minimum(d, c.disc(r_ * s, x + dx * s, y + dy * s))
        d = np.maximum(d, c.y - y - 9 * s)
        c.put(np.clip(np.asarray((0.97, 0.98, 1.0))[None, None] * (0.94 - 0.008 * (c.y - y))[..., None], 0, 1), 0.95 * fill(d))
    # The moon among stars.
    my = 82
    moon = np.maximum(c.disc(33, -4, my), -c.disc(28, 12, my - 9))
    c.put((0.95, 0.90, 0.72), 0.28 * glow(moon, 12) * fill(face) * (c.y > 0))
    c.put(np.clip(np.asarray((0.98, 0.93, 0.78))[None, None] * (0.95 + 0.10 * c.grain(0.08, 3, 2))[..., None], 0, 1), fill(moon))
    for x, y, r_ in ((-92, 62, 5), (-60, 116, 4), (84, 76, 5.5), (62, 122, 4), (-104, 32, 3), (110, 36, 3.2), (42, 56, 3)):
        star = np.sqrt(np.abs(c.x - x)) + np.sqrt(np.abs(c.y - y)) - math.sqrt(r_ * 1.5)
        c.put((1.0, 0.97, 0.86), np.clip(0.6 - star, 0, 1))
    c.put(OLD_BRASS, 0.85 * fill(np.maximum(np.abs(c.y) - 1.3, face)))
    # Glass over it.
    c.put((0, 0, 0), 0.50 * fill(face) * np.clip(1 + face / 26, 0, 1) ** 2)
    shine = np.maximum(c.disc(R - 9), -c.disc(R + 30, 34, 66))
    c.put((1, 1, 1), 0.13 * np.clip(0.5 - shine / 5, 0, 1))
    c.y = c.y + 14
    c.save(name)


def needle(name, color):
    """Points up; turns around its middle."""
    c = Canvas(296)
    tip = c.shape([(-13, 0), (0, -124), (13, 0), (0, 12)])
    tail = c.shape([(-11, 0), (-7, 58), (0, 70), (7, 58), (11, 0)])
    c.put((0, 0, 0), 0.35 * np.clip(0.5 - np.minimum(tip, tail) / 5, 0, 1))
    for d, tone in ((tail, (0.74, 0.60, 0.40)), (tip, color)):
        c.put((0.05, 0.03, 0.02), 0.9 * fill(d - 1.8))
        c.put(np.clip(np.asarray(tone)[None, None] * np.where(c.x < 0, 1.22, 0.80)[..., None], 0, 1), fill(d))
    hub = c.disc(16)
    c.put(OLD_BRASS, fill(hub - 1.5))
    c.put(np.clip(np.asarray(BRASS)[None, None] * (0.95 + 0.45 * slope(hub) * np.clip(1 + hub / 7, 0, 1))[..., None], 0, 1), fill(hub))
    c.put((0.20, 0.12, 0.05), fill(c.disc(4.5)))
    c.save(name)


# ---------------------------------------------------------------- marks


def sign():
    """Holds the number of a marker."""
    c = Canvas(80)
    d = (np.abs(c.x) + np.abs(c.y) - 34) / math.sqrt(2)
    c.put((0, 0, 0), 0.42 * np.clip(0.5 - (d - 1) / 5, 0, 1))
    c.put(np.asarray((0.085, 0.12, 0.165))[None, None] * (1 + 0.12 * c.grain(0.08, 3, 8))[..., None], 0.98 * fill(d))
    bevel(c, d, 4.2, GOLD, 0.35)
    c.save("sign")


def sign_arrow():
    c = Canvas(40)
    d = c.shape([(13, 0), (-9, -16), (-4, 0), (-9, 16)])
    c.put((0, 0, 0), 0.5 * np.clip(0.5 - (d - 1) / 3, 0, 1))
    c.put(np.clip(np.asarray(GOLD)[None, None] * np.where(c.y < 0, 1.08, 0.80)[..., None], 0, 1), fill(d))
    c.save("sign_arrow")


def badge():
    c = Canvas(56)
    d = c.disc(24)
    c.put((0, 0, 0), 0.45 * fill(d - 2))
    c.put(np.repeat((0.70 - 0.006 * c.y)[..., None], 3, -1), fill(d))
    c.put((1, 1, 1), 0.65 * rim(d, 2.4))
    c.save("badge")


def light():
    """A small lamp, in grey."""
    c = Canvas(24)
    d = c.disc(7.5)
    c.put((0, 0, 0), 0.5 * fill(d - 2))
    c.put(np.repeat(np.clip(0.86 - 0.03 * c.y, 0, 1)[..., None], 3, -1), fill(d))
    c.save("light")


def crosshair():
    c = Canvas(32)
    d = c.disc(4.4)
    c.put((0, 0, 0), 0.60 * np.clip(0.5 - (d - 1) / 2.6, 0, 1))
    c.put((1, 1, 1), fill(d))
    c.save("crosshair")


def hit():
    c = Canvas(64)
    d = np.full_like(c.x, 1e9)
    for x in (-1, 1):
        for y in (-1, 1):
            d = np.minimum(d, c.line((x * 13, y * 13), (x * 27, y * 27), 1.0) - 1.2 * np.clip((np.hypot(c.x, c.y) - 16) / 22, 0, 1))
    c.put((0, 0, 0), 0.5 * np.clip(0.5 - (d - 1) / 2.4, 0, 1))
    c.put((1, 1, 1), fill(d))
    c.save("hit")


def close():
    c = Canvas(48)
    d = np.minimum(c.line((-13, -13), (13, 13), 2.6), c.line((-13, 13), (13, -13), 2.6))
    c.put((0, 0, 0), 0.5 * fill(d - 2))
    c.put((1, 1, 1), fill(d))
    c.save("close")


def wound():
    c = Canvas(96)
    r = np.hypot(c.x, c.y) / 46 * (1 + 0.16 * c.grain(0.05, 4, 6))
    c.put(np.repeat((0.72 + 0.28 * np.clip(1 - r * 1.6, 0, 1))[..., None], 3, -1), 0.92 * np.clip(1 - r, 0, 1) ** 0.9)
    c.save("wound")


# ---------------------------------------------------------------- paper


def paper():
    """A page of the journal, one pixel to a point."""
    c = Canvas(736, 676)
    d = c.slab(18, 6) + 2.6 * c.grain(0.020, 5, 3) + 0.8 * c.grain(0.12, 3, 4)
    c.put((0, 0, 0), 0.55 * np.clip(0.5 - (c.slab(18, 8) - 2 - (c.y / 676) * 4) / 15, 0, 1) ** 1.4)
    tone = 1 + 0.050 * c.grain(0.006, 5, 7) + 0.030 * c.grain(0.05, 4, 8) + 0.016 * c.speck(8)
    # Fibers.
    tone += 0.05 * np.clip(noise(np.stack([c.x * 0.02, c.y * 0.35, c.x * 0], -1).reshape(-1, 3), 1.0, 9).reshape(c.h, c.w), 0, 1)
    c.put(np.clip(np.asarray((0.825, 0.725, 0.545))[None, None] * tone[..., None], 0, 1), fill(d))
    # Browned by age from the edges inwards.
    edge = np.clip(1 + (d + 9 * c.grain(0.012, 5, 14)) / 62, 0, 1)
    c.put((0.42, 0.26, 0.11), 0.60 * fill(d) * edge**2.4)
    c.put((0.20, 0.11, 0.04), 0.55 * fill(d) * np.clip(1 + d / 7, 0, 1) ** 2)
    # Where a cup and drops of water stood.
    for x, y, r in ((215, 190, 58), (-262, -236, 30), (-228, 226, 44)):
        far = c.disc(r, x, y) + 4 * c.grain(0.03, 4, int(r))
        c.put((0.45, 0.28, 0.12), fill(d) * (0.055 * fill(far / 4) + 0.20 * np.exp(-((far / 2.2) ** 2)) * np.clip(0.75 + 0.8 * c.grain(0.02, 3, 5), 0, 1)))
    for at in (-160, 0, 160):
        fold = c.y - at + 0.8 * c.grain(0.02, 3, 77)
        c.put((0.22, 0.13, 0.05), 0.20 * fill(d) * np.exp(-((fold / 1.3) ** 2)))
        c.put((1.0, 0.95, 0.82), 0.22 * fill(d) * np.exp(-(((fold - 2.4) / 1.3) ** 2)))
        c.light(0.035 * np.clip(1 - np.abs(fold) / 60, 0, 1) * np.sign(fold))
    c.save("paper")


# ---------------------------------------------------------------- pictures from the studio


def logo():
    """The name of the game, cut from steel and set in gold."""
    import icons
    from mathutils import Vector as V

    kit.reset()
    curve = bpy.data.curves.new("name", "FONT")
    curve.font = bpy.data.fonts.load("C:/Windows/Fonts/georgiab.ttf")
    curve.body, curve.size, curve.space_character = "KEELHAVEN", 1.0, 1.10
    curve.align_x, curve.align_y = "CENTER", "CENTER"
    curve.extrude, curve.bevel_depth, curve.bevel_resolution = 0.07, 0.013, 3
    ob = bpy.data.objects.new("name", curve)
    ob.rotation_euler.x = PI / 2
    bpy.context.scene.collection.objects.link(ob)
    ob.data.materials.append(icons.mat((1.0, 0.86, 0.58), 0.40, 0.25))
    shoot("logo", 760, 176, 0.0, 0.0)


def body():
    """The figure in the inventory. The game puts wounds on it, so the pose must stay."""
    import icons
    from kit import Ball, Cone

    kit.reset()
    parts = []
    # x and height of the whole body, as the game counts them.
    limb = lambda a, b, ra, rb, y=0.0: parts.append(Cone("", (a[0], y, -a[1]), (b[0], y, -b[1]), ra, rb, k=0.018))
    for s in (-1, 1):
        limb((s * 0.105, -0.300), (s * 0.150, -0.150), 0.033, 0.026)
        limb((s * 0.150, -0.150), (s * 0.185, 0.010), 0.026, 0.017)
        limb((s * 0.188, 0.030), (s * 0.194, 0.070), 0.019, 0.013)
        limb((s * 0.050, 0.030), (s * 0.062, 0.235), 0.043, 0.032)
        limb((s * 0.062, 0.235), (s * 0.070, 0.440), 0.036, 0.019)
        parts.append(Cone("", (s * 0.070, 0.01, -0.470), (s * 0.084, -0.06, -0.482), 0.021, 0.016, k=0.012))
    limb((-0.075, -0.300), (0.075, -0.300), 0.042, 0.042)
    limb((0.0, -0.265), (0.0, -0.120), 0.082, 0.064)
    limb((0.0, -0.120), (0.0, 0.010), 0.060, 0.060)
    limb((0.0, -0.375), (0.0, -0.320), 0.029, 0.034)
    parts.append(Ball("", (0, 0, 0.432), (0.045, 0.052, 0.058), k=0.02))
    parts.append(Ball("", (0, -0.015, 0.400), (0.033, 0.040, 0.034), k=0.02))
    icons.clay(parts, icons.mat((0.16, 0.225, 0.30), 0.55, 0.2), 0.0045)
    shoot("body", 288, 560, 0.0, 0.0, (0.0, 0.0), 1.02 * 288 / 560)


def shoot(name, w, h, side, up, middle=None, wide=None):
    """A picture of the scene, as wide as asked for or as what is in it."""
    import icons
    from mathutils import Vector as V

    scene = bpy.context.scene
    bpy.context.view_layer.update()
    graph = bpy.context.evaluated_depsgraph_get()
    seen = np.array([ob.evaluated_get(graph).matrix_world @ V(c) for ob in scene.objects if ob.type != "CAMERA" for c in ob.evaluated_get(graph).bound_box])
    center = (seen.min(0) + seen.max(0)) / 2
    if middle is not None:
        center = np.array([middle[0], 0, middle[1]])
    wide = wide or float(np.ptp(seen[:, 0])) * 1.03
    camera = bpy.data.objects.new("camera", bpy.data.cameras.new("camera"))
    camera.data.type, camera.data.ortho_scale = "ORTHO", max(wide, wide * h / w)
    camera.location, camera.rotation_euler = (center[0], -20, center[2]), (PI / 2, 0, 0)
    scene.collection.objects.link(camera)
    scene.camera = camera
    size = max(wide, wide * h / w)
    for at, power, large, color in [((-1.2, -1.6, 1.9), 60, 1.0, (1.0, 0.93, 0.82)), ((1.6, 1.4, 1.2), 90, 1.2, (0.55, 0.78, 1.0)), ((-1.7, 1.2, -0.5), 40, 1.0, (1.0, 0.75, 0.45))]:
        icons.light(V(at) * size, power * size * size, large * size, color)
    for ob in scene.objects:
        if ob.type == "LIGHT":
            ob.location += V(center.tolist())
    scene.world = bpy.data.worlds.new("world")
    scene.world.use_nodes = True
    scene.world.node_tree.nodes["Background"].inputs[0].default_value = (0.25, 0.29, 0.35, 1)
    render = scene.render
    render.film_transparent, render.resolution_x, render.resolution_y = True, w, h
    render.image_settings.file_format, render.image_settings.color_mode = "PNG", "RGBA"
    scene.view_settings.view_transform, scene.view_settings.look = "Khronos PBR Neutral", "None"
    scene.cycles.samples, scene.cycles.use_denoising = 96, True
    render.filepath = os.path.join(OUT, name + ".png")
    bpy.ops.render.render(write_still=True)


ALL = {
    "slate": slate, "panel": panel, "panel_edge": panel_edge, "alarm": alarm, "chip": chip, "label": label,
    "slot": slot, "slot_hover": slot_hover, "slot_ready": slot_ready, "slot_lit": slot_lit,
    "button": button, "button_hover": button_hover, "button_down": button_down, "key": key_cap,
    "checkbox": checkbox, "checkbox_on": checkbox_on, "bar": bar, "bar_fill": bar_fill,
    "gauge": gauge, "gauge_fill": gauge_fill, "socket": socket, "socket_ring": socket_ring, "valve": valve,
    "dial_day": lambda: dial("dial_day", False), "dial_night": lambda: dial("dial_night", True),
    "needle_day": lambda: needle("needle_day", (0.30, 0.18, 0.10)), "needle_night": lambda: needle("needle_night", (0.90, 0.20, 0.16)),
    "sign": sign, "sign_arrow": sign_arrow, "badge": badge, "light": light, "crosshair": crosshair,
    "hit": hit, "close": close, "wound": wound, "paper": paper, "logo": logo, "body": body,
}

if __name__ == "__main__":
    for name in art.wanted(ALL):
        ALL[name]()
        print(f"  ui {name}", flush=True)

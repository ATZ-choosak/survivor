"""Turns downloaded surface scans into the textures of the game:
`blender --background --python tools/blender/scans.py -- FOLDER [name ...]`.

FOLDER holds the archives of ambientCG.com as they were downloaded; SCANS says which one becomes
what. Writes art/textures/materials/<name>_{color,rough,normal}.png over whatever is there. Run
`cook.py -- materials` afterwards.
"""

import os
import sys
import tempfile
import zipfile

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import numpy as np

import art
import kit

SIZE = 512
# Of each: the archive, and how much of the large bright and dark patches is evened out, because
# they would show that the picture repeats, and the contrast: 1 is that of the photo. All are
# CC0 1.0.
SCANS = {
    "sand": ("Ground080_1K-JPG", 0.8, 1.0),
    "grass": ("Grass004_1K-JPG", 0.8, 0.7),
    "soil": ("Ground023_1K-JPG", 0.7, 0.65),
    "rock": ("Rock030_1K-JPG", 0.6, 0.9),
    "plank": ("Planks039_1K-JPG", 0.8, 0.8),
    "bark": ("Bark014_1K-JPG", 0.7, 1.35),
    "metal": ("Metal064_1K-JPG", 0.9, 0.35),
    "cloth": ("Fabric030_1K-JPG", 0.5, 0.8),
    "masonry": ("Bricks112B_1K-JPG", 0.6, 0.9),
    "hide": ("Leather014_1K-JPG", 0.5, 1.0),
    "rope": ("Rope001_1K-JPG", 0.3, 0.9),
    "moss": ("Ground037_1K-JPG", 0.7, 0.7),
    "snow": ("Snow005_1K-JPG", 0.3, 1.0),
    "thatch": ("ThatchedRoof001A_1K-JPG", 0.6, 1.1),
}
# The grain of the game runs along x, and in these photos it runs upwards.
UPRIGHT = {"bark", "rope", "thatch"}
# The rows of each board without the gaps between them, because in the game every board is its own
# piece. They follow one another with a soft edge, each also mirrored.
BOARDS = {"plank": ((8, 164), (184, 336), (356, 500))}
SOFT = 16


def picture(archive, member):
    """Values from 0 to 1 as they are in the file, the top row first."""
    with tempfile.TemporaryDirectory() as folder:
        path = os.path.join(folder, "picture.jpg")
        with open(path, "wb") as f:
            f.write(archive.read(member))
        image = bpy.data.images.load(path)
        image.colorspace_settings.name = "Non-Color"
        wide, high = image.size
        pixels = np.empty(wide * high * 4, np.float32)
        image.pixels.foreach_get(pixels)
        bpy.data.images.remove(image)
    return pixels.reshape(high, wide, 4)[::-1, :, :3]


def shrunk(pixels):
    """Averages squares of pixels down to the size of the game."""
    by = pixels.shape[0] // SIZE
    assert pixels.shape[:2] == (SIZE * by, SIZE * by), pixels.shape
    return pixels.reshape(SIZE, by, SIZE, by, -1).mean((1, 3))


def straight(name, pixels, normal=False):
    """Makes it square, with the grain along x and without gaps between boards."""
    high, wide = pixels.shape[:2]
    if name in BOARDS:
        strips = []
        for first, last in BOARDS[name]:
            board = pixels[first:last]
            strips += [board, board[::-1] * (np.array([1, -1, 1]) if normal else 1)]
        pixels = joined(strips, wide)
    elif high < wide:
        pixels = np.tile(pixels, (wide // high, 1, 1))
    if name in UPRIGHT:
        # A quarter to the left: what pointed right points up now. Green points down.
        pixels = np.rot90(pixels)
        if normal:
            pixels = np.stack([pixels[..., 1], -pixels[..., 0], pixels[..., 2]], -1)
    return pixels


def joined(strips, high):
    """Lays strips one below the other, around the edge of the picture, stretched to its height."""
    whole = sum(len(strip) - SOFT for strip in strips)
    out = np.zeros((whole, *strips[0].shape[1:]), np.float32)
    start = 0
    for strip in strips:
        rows = np.arange(len(strip))
        share = np.minimum(1, np.minimum(rows + 0.5, len(strip) - rows - 0.5) / SOFT)
        np.add.at(out, (start + rows) % whole, strip * share[:, None, None])
        start += len(strip) - SOFT
    at = np.arange(high) * whole / high
    low = at.astype(int)
    part = (at - low)[:, None, None]
    return out[low] * (1 - part) + out[(low + 1) % whole] * part


def patches(tone):
    """The brightness of the wider surroundings of every pixel."""
    f = np.fft.fftfreq(SIZE) * SIZE
    keep = np.exp(-(f[:, None] ** 2 + f[None, :] ** 2) / (2 * 2.2**2))
    return np.fft.ifft2(np.fft.fft2(tone) * keep).real


def convert(folder, name):
    asset, even, contrast = SCANS[name]
    with zipfile.ZipFile(os.path.join(folder, asset + ".zip")) as archive:
        members = {m.rsplit("_", 1)[-1]: m for m in archive.namelist()}
        color = shrunk(straight(name, art.from_srgb(picture(archive, members["Color.jpg"]))))
        rough = shrunk(straight(name, picture(archive, members["Roughness.jpg"])))[..., 0]
        # The other one has its green upside down.
        normal = shrunk(straight(name, picture(archive, members["NormalDX.jpg"]) * 2 - 1, True))
        if "AmbientOcclusion.jpg" in members:
            color = color * shrunk(straight(name, picture(archive, members["AmbientOcclusion.jpg"])))[..., :1]
    tone = color.mean(-1)
    color = color / (patches(tone) / tone.mean())[..., None] ** even
    color = (color / color.mean((0, 1))) ** contrast
    # The shader has a color for each kind of ground, so on average this must change nothing.
    for _ in range(4):
        color = np.clip(color * (0.5 / color.mean((0, 1))), 0, 1)
    normal /= np.maximum(np.linalg.norm(normal, axis=-1, keepdims=True), 1e-6)
    path = os.path.join(art.TEXTURES, "materials", name)
    byte = lambda x: np.round(np.clip(x, 0, 1) * 255).astype(np.uint8)
    art.write_png(path + "_color.png", byte(kit.to_srgb(color)))
    art.write_png(path + "_rough.png", byte(rough)[..., None])
    art.write_png(path + "_normal.png", byte(normal * 0.5 + 0.5))
    print(f"SCAN {name} {asset}: contrast {color.mean(-1).std():.3f}, rough {rough.mean():.2f}, bumps {np.hypot(normal[..., 0], normal[..., 1]).mean():.3f}, clipped {(color >= 1).mean():.3%}")


def main():
    folder, *names = sys.argv[sys.argv.index("--") + 1 :]
    for name in names or SCANS:
        convert(folder, name)


main()

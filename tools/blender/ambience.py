"""Makes the sounds of the surroundings, which repeat without an end, from recordings that others gave
away: `blender --background --python-exit-code 1 --python tools/blender/ambience.py -- FOLDER [name ...]`.

FOLDER holds the unpacked packs of OpenGameArt.org named in art/README.md, all CC0 1.0. Writes
crates/game/assets/ambience/<name>.ogg over whatever is there.
"""

import glob
import os
import sys
import zlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import aud
import numpy as np

ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
OUT = os.path.join(ROOT, "crates", "game", "assets", "ambience")
# The game keeps them unpacked in memory, so none has a higher rate than its sound needs.
FULL, DULL = 32000, 16000


def band(x, low, high):
    """Keeps what lies between two frequencies, with soft edges, in a sound that repeats."""
    f = np.fft.rfftfreq(len(x), 1 / band.rate)
    gain = 1 / (1 + (low / np.maximum(f, 1e-3)) ** 6) / (1 + (f / high) ** 8)
    return np.fft.irfft(np.fft.rfft(x, axis=0) * gain[:, None], len(x), axis=0)


def read(folder, file, rate, speed=1.0, since=0.0, seconds=None):
    """Both channels at `rate`."""
    paths = [p for p in glob.glob(os.path.join(folder, "**", glob.escape(file)), recursive=True) if "__MACOSX" not in p]
    assert paths, f"{file} is not in {folder}"
    sound = aud.Sound.file(sorted(paths)[0])
    own = sound.specs[0]
    x = sound.data().astype(np.float64)
    x = x[int(since * own) : None if seconds is None else int((since + seconds) * own)]
    x = x if x.shape[1] == 2 else np.repeat(x[:, :1], 2, 1)
    f = np.fft.rfftfreq(len(x), 1 / own)
    x = np.fft.irfft(np.fft.rfft(x, axis=0) * (f < rate * 0.47 / speed)[:, None], len(x), axis=0)
    at = np.arange(0, len(x) - 1, speed * own / rate)
    return np.stack([np.interp(at, np.arange(len(x)), x[:, c]) for c in (0, 1)], 1)


def joined(x, rate, seconds):
    """Fades the end into the beginning, so that nobody hears where it starts again."""
    n = int(seconds * rate)
    share = np.linspace(0, 1, n)[:, None]
    out = x[:-n].copy()
    out[:n] = x[:n] * np.sqrt(share) + x[-n:] * np.sqrt(1 - share)
    return out


def woven(name, parts, rate, seconds, piece):
    """A long sound from short ones: pieces from anywhere in them, each fading into the next."""
    rng = np.random.default_rng(zlib.crc32(name.encode()))
    total = int(seconds * rate)
    count = max(round(2 * seconds / piece), 3)
    step = total // count
    out = np.zeros((step * count, 2))
    window = np.sqrt(0.5 - 0.5 * np.cos(2 * np.pi * (np.arange(2 * step) + 0.5) / (2 * step)))[:, None]
    for i in range(count):
        source = parts[i % len(parts)]
        assert len(source) > 2 * step, f"{name}: a piece is longer than what it comes from"
        start = rng.integers(0, len(source) - 2 * step)
        np.add.at(out, (np.arange(2 * step) + i * step) % len(out), source[start : start + 2 * step] * window)
    return out


def waves(name, parts, rate, seconds, every):
    """One wave after another, each where the last one runs out."""
    rng = np.random.default_rng(zlib.crc32(name.encode()))
    count = round(seconds / every)
    out = np.zeros((int(seconds * rate), 2))
    for i in range(count):
        wave = parts[i % len(parts)] * rng.uniform(0.55, 1.0)
        n = len(wave)
        ends = np.minimum(1, np.minimum(np.arange(n) / (0.25 * rate), (n - np.arange(n)) / (0.9 * rate)))
        start = int((i + rng.uniform(-0.2, 0.2)) * seconds / count * rate)
        np.add.at(out, (start + np.arange(n)) % len(out), wave * ends[:, None])
    return out


def shore(f, r):
    files = ["wave_01_cc0-18363__jasinski__alkaibeach.flac", "wave_02_cc0-18363__jasinski__alkaibeach.flac",
             "wave_03_cc0-18363__jasinski__alkaibeach.flac", "wave_04_cc0-18363__jasinski__alkaibeach.flac"]
    return waves("surf", [read(f, file, r, speed) for speed in (0.72, 0.85) for file in files], r, 24, 2.1)


# Of each: samples per second, whether it has two channels, which frequencies it keeps, how loud it
# is on average in dB(A), and how it is made. What lies at a place in the world has one channel.
LOOPS = {
    "forest": (FULL, 2, 200, 9000, -33, lambda f, r: joined(read(f, "Forest_Ambience.mp3", r, 1, 4, 24), r, 3)),
    "birds": (FULL, 2, 900, 14000, -31, lambda f, r: joined(read(f, "birds-isaiah658_0.ogg", r), r, 0.6)),
    "crickets": (FULL, 2, 900, 14000, -32, lambda f, r: joined(read(f, "crickets_1.mp3", r, 1, 0.2, 11), r, 1)),
    "surf": (FULL, 1, 70, 12000, -25, shore),
    "wind": (DULL, 2, 60, 5000, -27, lambda f, r: woven("wind", [read(f, "wind_woosh_loop.ogg", r, s) for s in (0.7, 0.85, 1.0)], r, 18, 4.5)),
    "rain": (FULL, 2, 150, 14000, -26, lambda f, r: joined(read(f, "1.ogg", r, 1, 1, 22), r, 2)),
    "storm": (FULL, 2, 40, 12000, -23, lambda f, r: joined(read(f, "rain-thunder.ogg", r, 1, 12, 32), r, 4)),
    "fire": (FULL, 1, 60, 12000, -27, lambda f, r: woven("fire", [read(f, "fire-1.wav", r, s) for s in (0.9, 1.0)], r, 14, 1.8)),
    "cavern": (DULL, 2, 40, 6000, -33, lambda f, r: joined(read(f, "dungeon_ambient_1_0.ogg", r, 1, 20, 30), r, 4)),
    "drips": (FULL, 2, 200, 12000, -34, lambda f, r: joined(read(f, "atmosbasement.mp3_.flac", r), r, 1.5)),
    "underwater": (DULL, 2, 30, 1500, -32, lambda f, r: joined(read(f, "underwater_or_space_engine_0.ogg", r, 1, 20, 22), r, 4)),
    "stream": (FULL, 1, 150, 12000, -27, lambda f, r: woven("stream", [read(f, "loop_water_02.ogg", r, s) for s in (0.85, 1.0)], r, 14, 4)),
    # Heavy rain, slowed down: many tons of drops that hit the same spot.
    "falls": (FULL, 1, 50, 8000, -22, lambda f, r: woven("falls", [read(f, "2.ogg", r, s) for s in (0.5, 0.62)], r, 14, 5)),
    "madness": (DULL, 2, 40, 5000, -33, lambda f, r: joined(read(f, "atmoseerie02.mp3.flac", r), r, 3)),
}


def heard(x, rate):
    """The average of what the ear takes from it, by the A curve."""
    f = np.fft.rfftfreq(len(x), 1 / rate) ** 2
    curve = 1.2589 * 12194**2 * f**2 / ((f + 20.6**2) * np.sqrt((f + 107.7**2) * (f + 737.9**2)) * (f + 12194**2))
    return np.sqrt(np.mean(np.fft.irfft(np.fft.rfft(x, axis=0) * curve[:, None], len(x), axis=0) ** 2))


def main():
    folder, *names = sys.argv[sys.argv.index("--") + 1 :]
    if set(names) - set(LOOPS):
        sys.exit(f"unknown: {sorted(set(names) - set(LOOPS))}")
    os.makedirs(OUT, exist_ok=True)
    for name in names or LOOPS:
        rate, channels, low, high, level, make = LOOPS[name]
        band.rate = rate
        x = band(make(folder, rate), low, high)
        if channels == 1:
            x = x.mean(1, keepdims=True)
        # A bass that the ear hardly takes must not fill all there is, and one peak not decide.
        plain = np.sqrt(np.mean(x**2))
        gain = min(10 ** (level / 20) / heard(x, rate), 10 ** (-17 / 20) / plain)
        x = (0.8 * np.tanh(gain * x / 0.8)).astype(np.float32)
        path = os.path.join(OUT, name + ".ogg")
        aud.Sound.buffer(x, rate).write(path, rate, channels, aud.FORMAT_FLOAT32, aud.CONTAINER_OGG, aud.CODEC_VORBIS, 80000 if channels == 2 else 64000, 1024)
        print(f"LOOP {name}: {len(x) / rate:.1f} s, heard {20 * np.log10(heard(x, rate)):.0f} dB, plain {20 * np.log10(np.sqrt(np.mean(x**2))):.0f}, peak {np.abs(x).max():.2f}, {os.path.getsize(path) / 1e3:.0f} kB, joint {np.abs(x[0] - x[-1]).max():.3f}")


main()

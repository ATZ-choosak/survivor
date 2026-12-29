"""Makes up the sounds of the game: `blender --background --python tools/blender/sounds.py -- [name ...]`.

Stand-ins until recorded ones take their place. Writes crates/game/assets/sounds/<name>_<take>.ogg
over whatever is there, so give the names to make anew once some files are recordings.
"""

import os
import sys
import zlib

import aud
import numpy as np

ROOT = os.path.abspath(os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", ".."))
OUT = os.path.join(ROOT, "crates", "game", "assets", "sounds")
RATE = 44100


# --- Building blocks. Every one gives samples from about -1 to 1. ---


def clock(seconds):
    return np.arange(int(seconds * RATE)) / RATE


def noise(rng, seconds):
    return rng.standard_normal(int(seconds * RATE)) * 0.3


def band(x, low, high, soft=0.35):
    """Keeps what lies between two frequencies, with soft edges."""
    f = np.fft.rfftfreq(len(x) * 2, 1 / RATE)
    octaves = np.log2(np.maximum(f, 1.0))
    lo, hi = np.log2(max(low, 1.0)), np.log2(high)
    gain = 1 / (1 + np.exp(-(octaves - lo) / soft * 3)) / (1 + np.exp((octaves - hi) / soft * 3))
    return np.fft.irfft(np.fft.rfft(x, len(x) * 2) * gain)[: len(x)]


def level(x):
    return x / max(np.sqrt(np.mean(x**2)), 1e-9) * 0.25


def decay(seconds, half, rise=0.002):
    t = clock(seconds)
    return np.minimum(t / rise, 1) * 0.5 ** (t / half)


def curve(seconds, points):
    """A line through (part of the time, value)."""
    t = clock(seconds) / seconds
    return np.interp(t, [p[0] for p in points], [p[1] for p in points])


def tone(frequency, wobble=0):
    """A sine whose frequency may change from sample to sample."""
    return np.sin(2 * np.pi * np.cumsum(frequency) / RATE + wobble)


def steady(seconds, frequency):
    return np.full(int(seconds * RATE), float(frequency))


def ring(seconds, partials):
    """Struck wood, stone or metal: (frequency, loudness, seconds to half)."""
    t = clock(seconds)
    return sum(a * np.sin(2 * np.pi * f * t) * 0.5 ** (t / h) for f, a, h in partials)


def thump(seconds, start, end, half):
    t = clock(seconds)
    f = end + (start - end) * 0.5 ** (t / 0.018)
    # Bent, so that small speakers, which cannot play the tone itself, play what is above it.
    return np.tanh(3 * tone(f, 0.3) * decay(seconds, half, 0.003)) * 0.8


def slow(rng, seconds, speed):
    """Wanders about 0, for what must not be even."""
    points = rng.standard_normal(max(int(seconds * speed), 1) + 3)
    x = clock(seconds) * speed
    i = x.astype(int)
    u = x - i
    u = u * u * (3 - 2 * u)
    return points[i] * (1 - u) + points[i + 1] * u


def grains(rng, seconds, count, length, low, high, fall=0.5):
    """Many tiny crackles: gravel, splinters, dry leaves."""
    out = np.zeros(int(seconds * RATE))
    for _ in range(count):
        at = int(min(rng.exponential(fall), 0.97) * seconds * RATE)
        n = max(int(length * rng.uniform(0.5, 1.6) * RATE), 40)
        n = min(n, len(out) - at)
        if n > 40:
            out[at : at + n] += rng.standard_normal(n) * 0.5 ** (np.arange(n) / (n * 0.2)) * rng.uniform(0.2, 1)
    return level(band(out, low, high))


def bubbles(rng, seconds, count, low, high):
    out = np.zeros(int(seconds * RATE))
    for _ in range(count):
        at = int(rng.uniform(0.02, 0.8) * seconds * RATE)
        n = min(int(rng.uniform(0.02, 0.07) * RATE), len(out) - at)
        f = rng.uniform(low, high)
        t = np.arange(n) / RATE
        out[at : at + n] += np.sin(2 * np.pi * f * t * (1 + t * 6)) * np.sin(np.pi * np.arange(n) / n) * rng.uniform(0.2, 1)
    return out * 0.4


def throat(rng, seconds, pitch, vowel, rough, breath):
    """A voice: folds that snap shut, a mouth of a shape, and air rushing by.

    `pitch` in Hz per sample, `vowel` as (frequency, width, loudness), `rough` from 0 to 1.
    """
    shake = 1 + 0.02 * slow(rng, seconds, 9) + rough * 0.10 * slow(rng, seconds, 70)
    phase = np.cumsum(pitch * shake) / RATE
    saw = 2 * (phase % 1) - 1
    # Every second beat weaker gives a growl an octave below.
    under = 1 - rough * 0.55 * (0.5 + 0.5 * np.sin(np.pi * phase))
    flutter = 1 - rough * 0.35 * (0.5 + 0.5 * np.sin(2 * np.pi * np.cumsum(27 + 6 * slow(rng, seconds, 5)) / RATE))
    source = saw * under * flutter + breath * noise(rng, seconds) * 2
    f = np.fft.rfftfreq(len(source) * 2, 1 / RATE)
    gain = 0.04 / (1 + (f / 900) ** 2)
    for middle, width, loud in vowel:
        gain = gain + loud / (1 + ((f - middle) / width) ** 2)
    out = level(np.fft.irfft(np.fft.rfft(source, len(source) * 2) * gain)[: len(source)])
    return np.tanh(out * (1 + 3 * rough)) / (1 + rough)


def hall(rng, x, seconds, amount, dark=2500):
    """The echo of a wide land."""
    tail = band(noise(rng, seconds), 80, dark) * decay(seconds, seconds / 7, 0.01)
    n = len(x) + len(tail)
    wet = np.fft.irfft(np.fft.rfft(x, n) * np.fft.rfft(tail, n), n)
    out = np.zeros(n)
    out[: len(x)] = x
    return out + wet / max(np.max(np.abs(wet)), 1e-9) * np.max(np.abs(x)) * amount


def mix(*parts):
    """Adds sounds that begin at their own times: (seconds, loudness, samples)."""
    out = np.zeros(max(int(at * RATE) + len(x) for at, _, x in parts))
    for at, loud, x in parts:
        i = int(at * RATE)
        out[i : i + len(x)] += x * loud
    return out


# --- The sounds. `r` is chance, `v` a number near 1 that makes takes differ. ---


def step_sand(r, v):
    body = level(band(noise(r, 0.26), 250 * v, 2600)) * curve(0.26, [(0, 0), (0.12, 1), (0.35, 0.45), (0.5, 0.55), (1, 0)])
    return mix((0, 1, body), (0, 0.25, grains(r, 0.26, 40, 0.004, 1500, 7000)), (0, 0.35, thump(0.12, 110 * v, 60, 0.03)))


def step_grass(r, v):
    swish = level(band(noise(r, 0.28), 1400 * v, 7500)) * curve(0.28, [(0, 0), (0.15, 0.7), (0.4, 0.3), (0.55, 0.45), (1, 0)])
    return mix((0, 0.6, swish), (0, 0.45, grains(r, 0.26, 26, 0.006, 1800, 9000)), (0, 0.3, thump(0.14, 130 * v, 65, 0.02)))


def step_stone(r, v):
    knock = band(noise(r, 0.12), 500, 3800) * decay(0.12, 0.010)
    heel = ring(0.14, [(420 * v, 0.5, 0.012), (980 * v, 0.3, 0.008), (1730 * v, 0.2, 0.006)])
    return mix((0, 3, knock), (0, 0.6, heel), (0, 0.35, thump(0.1, 170 * v, 85, 0.015)), (0.05, 0.16, grains(r, 0.16, 18, 0.004, 2000, 9000)))


def step_snow(r, v):
    crunch = grains(r, 0.30, 110, 0.006, 700 * v, 4200, 0.4)
    return mix((0, 0.8, crunch * curve(0.30, [(0, 0), (0.1, 1), (0.7, 0.6), (1, 0)])), (0, 0.3, thump(0.14, 100 * v, 60, 0.04)))


def step_water(r, v):
    wash = level(band(noise(r, 0.45), 350 * v, 4200)) * curve(0.45, [(0, 0), (0.08, 1), (0.3, 0.4), (1, 0)])
    return mix((0, 0.9, wash), (0.05, 0.7, bubbles(r, 0.40, 14, 400 * v, 1400)), (0, 0.4, thump(0.14, 140, 70, 0.03)))


def jump(r, v):
    cloth = level(band(noise(r, 0.22), 500, 3000)) * curve(0.22, [(0, 0), (0.3, 1), (1, 0)])
    pitch = curve(0.20, [(0, 135 * v), (0.4, 165 * v), (1, 125 * v)])
    grunt = throat(r, 0.20, pitch, [(520, 90, 1), (1150, 130, 0.4)], 0.15, 0.6) * curve(0.20, [(0, 0), (0.2, 1), (1, 0)])
    return mix((0, 0.5, cloth), (0.01, 0.6, grunt))


def land(r, v):
    return mix((0, 1, thump(0.3, 150 * v, 48, 0.05)), (0, 1.4, band(noise(r, 0.2), 200, 1800) * decay(0.2, 0.025)), (0.02, 0.3, grains(r, 0.25, 30, 0.005, 900, 6000)))


def splash(r, v):
    wash = level(band(noise(r, 1.2), 250 * v, 5000)) * curve(1.2, [(0, 0), (0.03, 1), (0.2, 0.55), (1, 0)])
    return mix((0, 1, wash), (0, 0.8, thump(0.35, 120, 45, 0.07)), (0.15, 0.9, bubbles(r, 1.0, 50, 250, 1300)))


def stroke(r, v):
    wash = level(band(noise(r, 0.7), 300 * v, 2600)) * curve(0.7, [(0, 0), (0.35, 1), (1, 0)])
    return mix((0, 0.7, wash), (0.15, 0.6, bubbles(r, 0.55, 18, 300, 1000)))


def hurt(r, v):
    d = 0.38 * v
    pitch = curve(d, [(0, 190 / v), (0.18, 235 / v), (1, 130 / v)])
    vowel = [(700, 110, 1), (1220, 140, 0.55), (2600, 220, 0.2)]
    return throat(r, d, pitch, vowel, 0.35, 0.5) * curve(d, [(0, 0), (0.06, 1), (0.45, 0.7), (1, 0)])


def pant(r, v):
    into = level(band(noise(r, 0.42), 900 * v, 3800)) * curve(0.42, [(0, 0), (0.6, 0.55), (1, 0)])
    out = level(band(noise(r, 0.50), 450 * v, 2200)) * curve(0.50, [(0, 0), (0.2, 1), (1, 0)])
    return mix((0, 0.6, into), (0.48, 0.9, out))


def heartbeat(r, v):
    return mix((0, 1, thump(0.22, 75, 42, 0.06)), (0.23, 0.7, thump(0.24, 62, 36, 0.06)), (0, 0.12, band(noise(r, 0.06), 100, 400) * decay(0.06, 0.02) * 6))


def death(r, v):
    pitch = curve(1.3, [(0, 185), (0.1, 210), (0.6, 120), (1, 72)])
    voice = throat(r, 1.3, pitch, [(620, 110, 1), (1080, 140, 0.45)], 0.5, 0.8) * curve(1.3, [(0, 0), (0.05, 1), (0.5, 0.6), (1, 0)])
    drone = tone(curve(3.2, [(0, 73), (1, 55)])) + 0.5 * tone(curve(3.2, [(0, 110), (1, 77)]))
    return mix((0, 0.8, voice), (1.05, 0.9, thump(0.5, 110, 40, 0.09)), (0.4, 0.4, drone * curve(3.2, [(0, 0), (0.25, 1), (1, 0)])))


def swing(r, v):
    d = 0.26 * v
    t = clock(d) / d
    whoosh = sum(level(band(noise(r, d), f, f * 2.2)) * np.exp(-(((t - m) / 0.2) ** 2)) for f, m in ((350, 0.35), (750, 0.5), (1400, 0.55)))
    return whoosh * np.sin(np.pi * t)


def chop(r, v):
    crack = band(noise(r, 0.10), 900, 6500) * decay(0.10, 0.007, 0.0005)
    log = ring(0.32, [(178 * v, 1, 0.030), (331 * v, 0.7, 0.022), (587 * v, 0.45, 0.014), (1130 * v, 0.25, 0.007)])
    return mix((0, 4, crack), (0, 0.8, log), (0.02, 0.2, grains(r, 0.25, 16, 0.004, 1800, 8000, 0.25)))


def mine(r, v):
    click = band(noise(r, 0.05), 2000, 12000) * decay(0.05, 0.003, 0.0003)
    steel = ring(0.6, [(2310 * v, 0.5, 0.05), (3720 * v, 0.35, 0.04), (5480 * v, 0.22, 0.025), (7110 * v, 0.1, 0.015)])
    rock = ring(0.12, [(390 * v, 0.7, 0.012), (860 * v, 0.5, 0.009)])
    return mix((0, 4, click), (0, 0.45, steel), (0, 0.9, rock), (0.04, 0.25, grains(r, 0.35, 26, 0.004, 1500, 8000, 0.25)))


def hit_flesh(r, v):
    slap = band(noise(r, 0.12), 350, 2600) * decay(0.12, 0.014, 0.001)
    wet = level(band(noise(r, 0.16), 250, 1200)) * curve(0.16, [(0, 0), (0.25, 1), (1, 0)])
    return mix((0, 3, slap), (0, 1, thump(0.2, 160 * v, 60, 0.035)), (0.02, 0.35, wet))


def hit_stone(r, v):
    return mix((0, 0.6, mine(r, v * 0.55)), (0, 0.9, thump(0.25, 140 * v, 55, 0.05)), (0.03, 0.4, grains(r, 0.5, 60, 0.008, 500, 4500, 0.3)))


def hit_wood(r, v):
    crack = band(noise(r, 0.1), 500, 4000) * decay(0.1, 0.010, 0.0008)
    plank = ring(0.4, [(112 * v, 1, 0.05), (203 * v, 0.8, 0.036), (367 * v, 0.5, 0.022), (690 * v, 0.3, 0.012)])
    return mix((0, 3, crack), (0, 0.8, plank), (0, 0.6, thump(0.2, 130, 60, 0.04)))


def shoot(r, v):
    string = ring(0.35, [(146 * v, 0.8, 0.035), (293 * v, 0.6, 0.025), (445 * v, 0.35, 0.018), (890 * v, 0.2, 0.01)])
    click = band(noise(r, 0.04), 1200, 8000) * decay(0.04, 0.004, 0.0003)
    away = level(band(noise(r, 0.3), 1500, 6000)) * curve(0.3, [(0, 0), (0.1, 1), (1, 0)])
    return mix((0, 4, click), (0.004, 1, string), (0.01, 0.3, away))


def tool_break(r, v):
    snap = band(noise(r, 0.08), 1000, 9000) * decay(0.08, 0.005, 0.0003)
    metal = ring(0.7, [(1240 * v, 0.4, 0.07), (1985 * v, 0.35, 0.05), (3310 * v, 0.25, 0.04)])
    return mix((0, 5, snap), (0.05, 3.5, snap), (0, 0.5, metal), (0.03, 0.5, grains(r, 0.6, 30, 0.006, 900, 6000, 0.3)), (0.3, 0.4, hit_wood(r, 1.7)))


def tree_fall(r, v):
    groan = band(np.sign(tone(curve(1.1, [(0, 26 * v), (1, 62 * v)]) * (1 + 0.2 * slow(r, 1.1, 20)))) * 0.5, 180, 1300)
    rush = level(band(noise(r, 1.5), 700, 6500)) * curve(1.5, [(0, 0), (0.75, 1), (1, 0.2)])
    crash = level(band(noise(r, 1.4), 200, 5000)) * decay(1.4, 0.16)
    return mix(
        (0, 1.0, groan * curve(1.1, [(0, 0.2), (0.7, 1), (1, 0)])),
        (0, 0.6, grains(r, 1.3, 50, 0.008, 700, 6000, 0.6)),
        (0.4, 0.5, rush),
        (1.75, 1.8, crash),
        (1.75, 1.3, thump(0.9, 95, 34, 0.15)),
        (1.8, 0.5, grains(r, 1.2, 80, 0.008, 900, 6000, 0.25)),
    )


def rock_break(r, v):
    burst = level(band(noise(r, 0.5), 250, 5000)) * decay(0.5, 0.05)
    parts = [(0, 1.6, burst), (0, 1, thump(0.4, 120, 45, 0.07)), (0.03, 0.8, grains(r, 0.9, 90, 0.010, 400, 5000, 0.3))]
    for _ in range(5):
        parts.append((r.uniform(0.1, 0.6), r.uniform(0.2, 0.5), step_stone(r, r.uniform(0.6, 1.4))))
    return mix(*parts)


def wood_break(r, v):
    burst = level(band(noise(r, 0.5), 300, 5500)) * decay(0.5, 0.045)
    parts = [(0, 1.5, burst), (0, 0.9, thump(0.4, 110, 45, 0.07)), (0, 0.8, grains(r, 0.9, 70, 0.007, 900, 7000, 0.3))]
    for _ in range(6):
        parts.append((r.uniform(0.02, 0.6), r.uniform(0.3, 0.7), hit_wood(r, r.uniform(0.8, 1.7))))
    return mix(*parts)


def beast(r, seconds, pitches, size, rough, breath, shape):
    """The voice of something with a mouth `size` times that of a human."""
    vowel = [(560 / size, 120 / size, 1), (1050 / size, 160 / size, 0.6), (2300 / size, 300 / size, 0.25)]
    return throat(r, seconds, curve(seconds, pitches), vowel, rough, breath) * curve(seconds, shape)


def crawler_step(r, v):
    return mix(*[(i * 0.028 * v, 1 - i * 0.25, band(noise(r, 0.05), 1200, 6500) * decay(0.05, 0.005, 0.0005) * 3) for i in range(3)], (0, 0.4, grains(r, 0.12, 12, 0.003, 1500, 7000)))


def crawler_growl(r, v):
    d = 0.9 * v
    growl = beast(r, d, [(0, 95 / v), (0.4, 120 / v), (1, 80 / v)], 0.85, 0.9, 0.9, [(0, 0), (0.2, 0.8), (0.7, 1), (1, 0)])
    clicks = grains(r, d, 22, 0.004, 1800, 6000, 0.5)
    return mix((0, 1, growl), (0, 0.18, clicks))


def crawler_attack(r, v):
    d = 0.5 * v
    return mix((0, 1, beast(r, d, [(0, 210), (0.25, 390 / v), (1, 170)], 0.75, 0.8, 1.2, [(0, 0), (0.1, 1), (0.5, 0.8), (1, 0)])), (0.05, 0.5, swing(r, 1)))


def crawler_hurt(r, v):
    d = 0.34 * v
    return beast(r, d, [(0, 340 / v), (0.2, 520 / v), (1, 260 / v)], 0.7, 0.6, 0.8, [(0, 0), (0.08, 1), (0.4, 0.6), (1, 0)])


def crawler_die(r, v):
    d = 1.2 * v
    cry = beast(r, d, [(0, 480), (0.15, 560 / v), (0.6, 230), (1, 85)], 0.75, 0.8, 1.0, [(0, 0), (0.04, 1), (0.5, 0.7), (1, 0)])
    return mix((0, 1, cry), (0.8 * v, 0.6, thump(0.3, 110, 50, 0.05)), (0.8 * v, 0.3, grains(r, 0.4, 20, 0.005, 800, 5000, 0.3)))


def brute_step(r, v):
    return mix((0, 1.2, thump(0.4, 90 * v, 38, 0.07)), (0, 1.5, band(noise(r, 0.2), 120, 1100) * decay(0.2, 0.025)), (0.03, 0.18, grains(r, 0.25, 22, 0.005, 700, 4000)))


def brute_growl(r, v):
    d = 1.4 * v
    return beast(r, d, [(0, 52 / v), (0.4, 66 / v), (1, 46 / v)], 1.7, 1.0, 0.7, [(0, 0), (0.25, 0.9), (0.7, 1), (1, 0)])


def brute_attack(r, v):
    d = 0.75 * v
    return mix((0, 1, beast(r, d, [(0, 85), (0.3, 150 / v), (1, 70)], 1.5, 0.95, 0.9, [(0, 0), (0.15, 1), (0.6, 0.8), (1, 0)])), (0.15, 0.6, swing(r, 1.5)))


def brute_hurt(r, v):
    d = 0.5 * v
    return beast(r, d, [(0, 140 / v), (0.2, 170 / v), (1, 85 / v)], 1.45, 0.8, 0.8, [(0, 0), (0.08, 1), (0.4, 0.7), (1, 0)])


def brute_die(r, v):
    d = 1.9 * v
    cry = beast(r, d, [(0, 130), (0.15, 175 / v), (0.6, 80), (1, 36)], 1.6, 0.95, 0.9, [(0, 0), (0.05, 1), (0.5, 0.75), (1, 0)])
    return mix((0, 1, cry), (1.5 * v, 1.3, thump(0.7, 85, 32, 0.12)), (1.5 * v, 0.4, grains(r, 0.5, 30, 0.007, 500, 4000, 0.3)))


def boss_step(r, v):
    return mix((0, 1.3, thump(0.8, 85 * v, 40, 0.11)), (0, 2.5, band(noise(r, 0.35), 90, 900) * decay(0.35, 0.05)), (0.04, 0.25, grains(r, 0.6, 50, 0.007, 400, 3500, 0.3)))


def roar(r, d, low, high, size, rough):
    shape = [(0, 0), (0.12, 0.8), (0.3, 1), (0.7, 0.85), (1, 0)]
    pitch = [(0, low), (0.25, high), (0.6, high * 0.85), (1, low * 0.7)]
    one = beast(r, d, pitch, size, rough, 0.9, shape)
    two = beast(r, d, [(t, f * 0.51) for t, f in pitch], size * 1.35, rough, 0.6, shape)
    return one + 0.8 * two


def warden_roar(r, v):
    d = 2.2
    creak = band(np.sign(tone(curve(d, [(0, 18), (0.5, 44), (1, 14)]) * (1 + 0.25 * slow(r, d, 14)))) * 0.5, 250, 1600)
    return hall(r, mix((0, 1, roar(r, d, 62, 118, 1.7, 0.95)), (0, 0.6, creak * curve(d, [(0, 0), (0.3, 1), (1, 0)]))), 2.0, 0.3)


def golem_roar(r, v):
    d = 2.4
    grind = level(band(noise(r, d), 60, 900) * (0.4 + np.abs(slow(r, d, 22)))) * curve(d, [(0, 0), (0.3, 1), (0.8, 0.8), (1, 0)])
    return hall(r, mix((0, 0.7, roar(r, d, 40, 66, 2.3, 1.0)), (0, 1.0, grind), (0, 0.5, grains(r, d, 160, 0.012, 200, 2500, 0.5))), 2.0, 0.3)


def lord_roar(r, v):
    d = 3.0
    return hall(r, mix((0, 1, roar(r, d, 46, 92, 2.1, 0.95)), (0.12, 0.6, roar(r, d - 0.2, 70, 139, 1.6, 0.9)), (0, 0.6, tone(curve(d, [(0, 34), (0.3, 48), (1, 27)])) * curve(d, [(0, 0), (0.3, 1), (1, 0)]))), 2.6, 0.4)


def windup_swipe(r, v):
    d = 0.6
    return mix((0, 1, beast(r, d, [(0, 70), (1, 165)], 1.6, 0.8, 1.0, [(0, 0), (0.8, 1), (1, 0)])), (0.25, 0.5, level(band(noise(r, 0.35), 400, 3000)) * curve(0.35, [(0, 0), (0.8, 1), (1, 0)])))


def windup_charge(r, v):
    d = 0.95
    snort = level(band(noise(r, 0.3), 250, 2200)) * curve(0.3, [(0, 0), (0.15, 1), (1, 0)])
    scrape = grains(r, 0.35, 90, 0.008, 300, 3000, 0.5)
    return mix((0, 1, snort), (0.4, 1, snort), (0.15, 0.5, scrape), (0.55, 0.5, scrape), (0, 0.6, beast(r, d, [(0, 55), (1, 92)], 1.8, 1.0, 0.7, [(0, 0), (0.9, 1), (1, 0)])))


def windup_slam(r, v):
    d = 1.05
    rise = tone(curve(d, [(0, 45), (1, 130)])) * curve(d, [(0, 0), (0.9, 1), (1, 0)])
    return mix((0, 0.6, rise), (0, 1, beast(r, d, [(0, 60), (0.9, 190), (1, 180)], 1.8, 0.9, 0.9, [(0, 0), (0.85, 1), (1, 0)])))


def boss_blow(r, v):
    return mix((0, 1.2, swing(r, 1.5)), (0.1, 0.5, thump(0.4, 100, 40, 0.07)))


def boss_slam(r, v):
    boom = level(band(noise(r, 1.4), 35, 900)) * decay(1.4, 0.16)
    return hall(r, mix((0, 1.6, thump(1.4, 95, 25, 0.22)), (0, 1.5, boom), (0.03, 0.8, grains(r, 1.4, 140, 0.012, 250, 4500, 0.3))), 1.5, 0.25)


def boss_hurt(r, v):
    d = 0.55 * v
    return beast(r, d, [(0, 105 / v), (0.2, 135 / v), (1, 65 / v)], 1.8, 0.9, 0.8, [(0, 0), (0.08, 1), (0.4, 0.7), (1, 0)])


def boss_flee(r, v):
    d = 1.5
    return hall(r, beast(r, d, [(0, 150), (0.2, 185), (0.45, 120), (0.6, 150), (1, 70)], 1.5, 0.75, 0.9, [(0, 0), (0.06, 1), (0.42, 0.4), (0.55, 0.8), (1, 0)]), 1.5, 0.3)


def boss_die(r, v):
    d = 3.4
    cry = beast(r, d, [(0, 120), (0.1, 170), (0.4, 95), (0.55, 115), (1, 26)], 1.9, 0.95, 0.9, [(0, 0), (0.03, 1), (0.35, 0.6), (0.5, 0.85), (1, 0)])
    return hall(r, mix((0, 1, cry), (2.7, 1.6, thump(1.4, 80, 24, 0.22)), (2.72, 0.7, grains(r, 1.2, 90, 0.010, 300, 3500, 0.3))), 2.4, 0.35)


def pad(r, seconds, notes, shape, vibrato=0.004):
    """Low held notes, a little out of tune with each other."""
    out = 0
    for f in notes:
        for off in (0.997, 1.0, 1.004):
            line = steady(seconds, f * off) * (1 + vibrato * slow(r, seconds, 4))
            out = out + tone(line) + 0.35 * tone(line * 2) + 0.15 * tone(line * 3)
    return level(out) * curve(seconds, shape)


def horn(r, seconds, f):
    bend = curve(seconds, [(0, f * 0.94), (0.12, f), (0.85, f), (1, f * 0.95)]) * (1 + 0.004 * slow(r, seconds, 6))
    loud = curve(seconds, [(0, 0), (0.15, 1), (0.8, 0.9), (1, 0)])
    out = sum(tone(bend * k) * loud ** (0.6 + 0.35 * k) / k**0.8 for k in range(1, 9))
    return level(out + 0.3 * band(noise(r, seconds), 200, 1500) * loud)


def stalked(r, v):
    d = 3.0
    air = level(band(noise(r, d), 200, 900)) * curve(d, [(0, 0), (0.5, 0.35), (1, 0)])
    return mix((0, 1, pad(r, d, [55, 58.3, 82.4], [(0, 0), (0.55, 1), (1, 0)], 0.02)), (0, 0.8, air), (1.5, 0.8, heartbeat(r, 1)))


def nightfall(r, v):
    d = 4.2
    bell = ring(4.0, [(146.8, 1, 0.8), (220.6, 0.5, 0.6), (349.2, 0.35, 0.45), (590, 0.15, 0.25)]) * 0.35
    return mix((0, 0.8, pad(r, d, [73.4, 110, 130.8], [(0, 0), (0.3, 1), (1, 0)])), (0.1, 1, bell), (2.0, 0.6, bell))


def dawn(r, v):
    parts = [(0, 0.6, pad(r, 4.0, [146.8, 220, 277.2], [(0, 0), (0.4, 1), (1, 0)]))]
    for i, f in enumerate((293.7, 370, 440, 587.3)):
        parts.append((0.3 + 0.38 * i, 0.22, ring(2.4, [(f, 1, 0.45), (f * 2, 0.3, 0.25), (f * 3.01, 0.1, 0.12)])))
    return mix(*parts)


def wave_horn(r, v):
    return hall(r, mix((0, 1, horn(r, 1.3, 98)), (1.25, 1, horn(r, 2.0, 130.8)), (0, 0.6, thump(0.8, 70, 34, 0.15)), (1.25, 0.6, thump(0.8, 70, 34, 0.15))), 2.2, 0.35)


def ship_bell(r, v):
    strike = ring(1.6, [(523, 0.5, 0.35), (1046, 0.7, 0.28), (1256, 0.5, 0.22), (1568, 0.35, 0.16), (2093, 0.3, 0.1), (3140, 0.2, 0.05)])
    return mix((0, 0.5, strike), (0.28, 0.5, strike), (0.56, 0.5, strike))


def storm_begin(r, v):
    d = 4.0
    crack = level(band(noise(r, 1.2), 150, 5000) * np.abs(slow(r, 1.2, 40))) * decay(1.2, 0.13)
    roll = level(band(noise(r, d), 28, 260) * (0.3 + np.abs(slow(r, d, 7)))) * curve(d, [(0, 0), (0.08, 1), (0.5, 0.6), (1, 0)])
    hiss = level(band(noise(r, d), 2500, 9000)) * curve(d, [(0, 0), (0.4, 0.15), (0.7, 0.3), (1, 0)])
    return mix((0, 1, crack), (0.05, 1.8, roll), (0, 0.7, hiss))


def storm_end(r, v):
    d = 3.2
    roll = level(band(noise(r, d), 28, 200) * (0.3 + np.abs(slow(r, d, 5)))) * curve(d, [(0, 0), (0.2, 0.7), (1, 0)])
    drops = sum(mix((r.uniform(0, 2.4), 1, ring(0.3, [(r.uniform(700, 1700), 0.25, 0.03)])), (d - 0.01, 0, np.zeros(1))) [: int(d * RATE) - 500] for _ in range(14))
    return mix((0, 0.9, roll), (0, 0.8, drops), (0, 0.5, pad(r, d, [146.8, 220], [(0, 0), (0.4, 1), (1, 0)])))


STEPS = [step_sand, step_grass, step_stone, step_snow, step_water]
# How many takes of each.
TAKES = {
    **{f: 5 for f in STEPS},
    **{f: 4 for f in (hurt, swing, chop, mine, hit_flesh, crawler_step, crawler_growl, brute_step, brute_growl, boss_step)},
    **{f: 3 for f in (hit_stone, hit_wood, crawler_attack, crawler_hurt, crawler_die, brute_attack, brute_hurt, brute_die, boss_hurt)},
    **{f: 2 for f in (jump, land, splash, stroke, pant, shoot, tree_fall, rock_break, wood_break, boss_blow, boss_slam)},
    **{f: 1 for f in (heartbeat, death, tool_break, warden_roar, golem_roar, lord_roar, windup_swipe, windup_charge, windup_slam, boss_flee, boss_die)},
    **{f: 1 for f in (stalked, nightfall, dawn, wave_horn, ship_bell, storm_begin, storm_end)},
}


def finish(x):
    """No rumble below hearing, no clicks at the ends, and all takes equally high."""
    x = band(np.concatenate([x, np.zeros(int(0.02 * RATE))]), 24, 16000)
    loud = np.abs(x) > np.max(np.abs(x)) * 0.003
    x = x[: len(x) - int(np.argmax(loud[::-1]))]
    fade = min(int(0.02 * RATE), len(x) // 4)
    x[-fade:] *= np.linspace(1, 0, fade)
    x[:44] *= np.linspace(0, 1, 44)
    # Presses down the peaks, or one sharp knock would leave the rest too quiet.
    x = np.tanh(x / np.max(np.abs(x)) * 2) / np.tanh(2)
    return (x * 0.8).astype(np.float32)


def spectrum(x):
    """Where the middle of its power lies, in Hz."""
    power = np.abs(np.fft.rfft(x)) ** 2
    total = np.cumsum(power)
    return np.fft.rfftfreq(len(x), 1 / RATE)[np.searchsorted(total, total[-1] / 2)]


def main():
    names = sys.argv[sys.argv.index("--") + 1 :] if "--" in sys.argv else []
    known = {f.__name__ for f in TAKES}
    if set(names) - known:
        sys.exit(f"unknown sounds: {sorted(set(names) - known)}")
    os.makedirs(OUT, exist_ok=True)
    for make, takes in TAKES.items():
        name = make.__name__
        if names and name not in names:
            continue
        for take in range(1, takes + 1):
            rng = np.random.default_rng(zlib.crc32(f"{name}{take}".encode()))
            x = finish(make(rng, 1 + 0.12 * (take - (takes + 1) / 2) / max(takes - 1, 1) * 2))
            path = os.path.join(OUT, f"{name}_{take}.ogg")
            sound = aud.Sound.buffer(x.reshape(-1, 1), RATE)
            sound.write(path, RATE, 1, aud.FORMAT_FLOAT32, aud.CONTAINER_OGG, aud.CODEC_VORBIS, 112000, 1024)
            loud = 20 * np.log10(np.sqrt(np.mean(x**2)))
            print(f"SOUND {name}_{take} {len(x) / RATE:.2f} s {loud:.0f} dB {spectrum(x):.0f} Hz {os.path.getsize(path)} bytes")


if __name__ == "__main__":
    main()

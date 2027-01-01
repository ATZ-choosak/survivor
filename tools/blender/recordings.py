"""Makes sounds of the game from recordings that others gave away:
`blender --background --python-exit-code 1 --python tools/blender/recordings.py -- FOLDER [name ...]`.

FOLDER holds the unpacked packs of OpenGameArt.org named in art/README.md, all CC0 1.0; only those
that the named sounds are made of have to be there. Writes
crates/game/assets/sounds/<name>_<take>.ogg and removes other takes of the same name. What is not
listed here is still made up by sounds.py.
"""

import glob
import os
import sys
import zlib

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import aud
import numpy as np

import sounds
from sounds import OUT, RATE, band, hall, mix


def part(file, speed=1.0, loud=1.0, at=0.0, low=24, high=16000, since=0.0, until=None):
    """One recording: played faster or slower, as loud as told, from `at` seconds on. Only what lies
    between `since` and `until` seconds of it."""
    return file, speed, loud, at, low, high, since, until


def one(*files, **how):
    """A take from each file."""
    return [[part(f, **how)] for f in files]


SAND = ["SandL1", "SandR1", "SandL2", "SandR2", "SandL3", "SandR3"]
STONE = ["StoneL1", "StoneR1", "StoneL2", "StoneR2", "StoneL3", "StoneR3"]
# Takes of each sound, and each take is one or more recordings on top of each other.
RECORDED = {
    "step_sand": one(*SAND, speed=0.85, high=6000),
    # Blades rustle higher than sand and hide the ground below.
    "step_grass": [[part(f, 1.15, 1.0, low=700), part(f, 0.7, 0.35, high=900)] for f in SAND],
    "step_stone": one(*STONE),
    "step_water": one("footstep_wet_01", "footstep_wet_02", "footstep_wet_03", speed=0.85)
    + one("footstep_wet_01", "footstep_wet_03", speed=0.72),
    # Made of other sounds of the game: the feet push off and the clothes follow, and then both feet
    # come down one just after the other. No voice and no wood, which would fit no ground.
    "jump": [
        [part("step_sand_1", 1.15, 0.9), part("swing_2", 0.62, 0.22, 0.03, high=2600)],
        [part("step_sand_4", 1.25, 0.9), part("swing_3", 0.58, 0.22, 0.04, high=2400)],
        [part("step_sand_5", 1.20, 0.9), part("swing_1", 0.66, 0.22, 0.03, high=2500)],
    ],
    "land": [
        [part("step_sand_2", 0.66, 1.0, high=3200), part("step_sand_5", 0.78, 0.8, 0.045, high=4200)],
        [part("step_sand_3", 0.70, 1.0, high=3000), part("step_sand_6", 0.74, 0.8, 0.055, high=4000)],
        [part("step_sand_1", 0.64, 1.0, high=3200), part("step_sand_4", 0.80, 0.8, 0.040, high=4200)],
    ],
    "splash": one("splash1", "splash2"),
    "stroke": [[part("swim", since=1.15)], [part("swim", 0.9, until=0.95)], [part("swim", 1.1, since=1.15)], [part("swim", 1.05, until=0.95)]],
    "hurt": one("human_02", "human_03", "human_06", "human_07", speed=0.9),
    "pant": one("breath", "breath_02", speed=0.8),
    "swing": [[part(f"swish-{n}", 0.8), part("air_03", 1.1, 0.25)] for n in (1, 4, 7, 9)],
    "chop": [
        [part("wood_hit_03"), part("wood_02", 1.0, 0.6)],
        [part("wood_hit_02"), part("wood_04", 1.0, 0.7)],
        [part("wood_hit_03", 0.9), part("wood_01", 1.0, 0.6)],
        [part("wood_hit_02", 1.1), part("wood_02", 0.9, 0.6)],
    ],
    "mine": [
        [part("stones_01"), part("metal_hit_02", 1.0, 0.45)],
        [part("stones_02"), part("metal_hit_02", 0.9, 0.45)],
        [part("stones_03"), part("metal_hit_02", 1.1, 0.45)],
        [part("stones_01", 0.88), part("hit_03", 0.9, 0.6)],
    ],
    "hit_flesh": [
        [part("hit_01", 1.0, 1.0, high=3000), part("slime_03", 1.0, 0.25)],
        [part("hit_02", 1.0, 1.0, high=3000), part("slime_01", 1.0, 0.25)],
        [part("hit_01", 0.88, 1.0, high=3000), part("eat_02", 1.0, 0.3)],
        [part("hit_02", 0.88, 1.0, high=3000), part("slime_03", 0.9, 0.25)],
    ],
    "hit_stone": [[part("hit_01", 1.1, 0.5), part(f)] for f in ("stones_01", "stones_02", "rpg:stones_04")],
    "hit_wood": one("wood_hit_01", "wood_hit_02", "wood_hit_03"),
    "tool_break": [[part("wood_01"), part("item_wood_01", 1.0, 0.8, 0.03), part("metal_05", 1.0, 0.4, 0.05)]],
    "rock_break": [
        [part("hit_02", 0.7), part("rpg:stones_03", 0.8), part("stones_01", 0.8, 0.6, 0.05)],
        [part("hit_01", 0.7), part("rpg:stones_03", 0.7), part("rpg:stones_02", 0.8, 0.6)],
    ],
    "wood_break": [
        [part("wood_hit_01", 0.8), part("wood_01", 0.8, 0.8, 0.02), part("item_wood_01", 0.8, 0.7, 0.10)],
        [part("door_03", 0.9), part("wood_03", 0.8, 0.8), part("item_wood_01", 0.7, 0.7, 0.12)],
    ],
    # The small ones chitter.
    "crawler_growl": one("bug_04", "bug_10", speed=0.6) + one("bug_08", "snore", speed=0.55),
    "crawler_attack": one("monster_10", "monster_11", "monster_18", speed=0.95),
    "crawler_hurt": one("hurt_01", "hurt_03", "beast:misc_19", speed=1.05),
    "crawler_die": one("die_01", "die_04", speed=0.7) + one("monster_16", speed=0.75),
    # The big ones grunt.
    "brute_step": one("stomp_01", "footstep_wood_02", "stomp_01", "footstep_wood_04", speed=0.8),
    "brute_growl": one("grunt_06", "grunt_09", "grunt_01", "monster-1", speed=0.75),
    "brute_attack": one("monster_08", "monster_03", "roar_06", speed=0.8),
    "brute_hurt": one("grunt_03", "monster-7", "monster-2", speed=0.85),
    "brute_die": one("die_03", "monster_20", "roar_04", speed=0.65),
    "boss_step": [[part("stomp_01", s), part("footstep_wood_04", s, 0.6)] for s in (0.50, 0.55, 0.60, 0.65)],
    "warden_roar": [[part("monster-8", 0.55), part("roar_06", 0.6, 0.6, 0.1)]],
    "golem_roar": [[part("monster-1", 0.45), part("rpg:stones_03", 0.45, 0.45, 0.2), part("monster_07", 0.6, 0.4, 0.1)]],
    "lord_roar": [[part("roar_05", 0.5), part("monster_20", 0.45, 0.8, 0.1), part("monster-8", 0.36, 0.5)]],
    "boss_blow": [[part("hit_01", 0.7), part("metal_hit_01", 0.7, 0.4)], [part("hit_02", 0.6), part("metal_hit_01", 0.6, 0.4)]],
    "boss_slam": [
        [part("stomp_01", 0.4), part("hit_02", 0.45), part("rpg:stones_03", 0.55, 0.6, 0.06)],
        [part("stomp_01", 0.45), part("hit_01", 0.45), part("rpg:stones_02", 0.5, 0.6)],
    ],
    "boss_hurt": one("monster-3", "monster-7", "monster-2", speed=0.65),
    "boss_flee": [[part("monster-6", 0.5), part("monster-4", 0.45, 0.5, 0.2)]],
    "boss_die": [[part("monster_20", 0.45), part("roar_05", 0.45, 0.8, 0.8), part("stomp_01", 0.35, 0.9, 2.6)]],
    "storm_begin": [[part("thunder_01")]],
    "step_snow": one(*(f"Corsica_S-Walking_on_snow_covered_gravel_{n:02}" for n in (2, 3, 6, 7, 11, 13, 14, 15)), low=120),
    # The trunk reaches the ground after 1.9 seconds, see FALL in felling.rs.
    "tree_fall": [
        [part("tree_creak_0", 1.0, 0.5, until=1.9), part("chop-tree-fall", 0.8, 1.0, 1.9, since=1.55)],
        [part("tree_creak_0", 0.9, 0.5, since=2.1, until=3.8), part("chop-tree-fall", 0.7, 1.0, 1.9, since=1.55)],
    ],
    "wave_horn": [[part("theircoming_0", until=7.0)], [part("theircoming3_0")]],
    "eat": one("crunch.1", "crunch.2", "crunch.4", "crunch.5", "crunch.7"),
    "page": one("book_flip.1", "book_flip.4", "book_flip.5", "book_flip.6", "book_flip.7", "book_flip.8"),
    "smith": [[part("blacksmithhammer", s), part("blacksmithhammer", s * 1.02, 0.8, 0.55)] for s in (0.95, 1.05)],
    "click": [[part("ui click 14 [2018-10-13 162315]")]],
    "bear_growl": one("bear_01", "bear_02") + one("bear_01", speed=0.88),
    "wolf_growl": one("dog-growl", "dog-grumble", "dog-snarl", speed=0.85),
    "gull": one("Seagull_Ambient_1", "Seagull_Ambient_2", "Seagull_Ambient_3", low=500),
}
# Voices that carry over the land: seconds of echo, and how loud it is.
ECHO = {"warden_roar": (1.8, 0.35), "golem_roar": (1.8, 0.35), "lord_roar": (2.4, 0.4), "wave_horn": (2.0, 0.3), "gull": (0.9, 0.15), "boss_die": (2.4, 0.4), "boss_slam": (1.2, 0.25), "boss_flee": (1.4, 0.3)}
# Deep voices keep their bass, but small speakers play only what is above it, so that is raised:
# how many times.
CLEAR = {
    "swing": 3.0, "brute_growl": 5.0, "brute_attack": 2.0, "brute_hurt": 3.0, "warden_roar": 4.0, "golem_roar": 2.0,
    "lord_roar": 1.5, "boss_flee": 3.0, "boss_hurt": 5.0, "boss_slam": 1.0, "boss_die": 2.0, "storm_begin": 1.0,
}
# How loud the ear takes the loudest tenth of a second to be, in dB(A) below a full square wave.
# These are the levels of the sounds of sounds.py, which sound.rs is balanced for.
LOUD = {
    **dict.fromkeys(["crawler_hurt"], -6),
    **dict.fromkeys(["hurt", "crawler_attack"], -7),
    **dict.fromkeys(["pant", "swing"], -8),
    **dict.fromkeys(["stroke", "brute_hurt", "boss_flee"], -9),
    **dict.fromkeys(["step_water", "splash", "brute_growl", "brute_attack", "boss_blow", "boss_hurt"], -10),
    **dict.fromkeys(["step_sand", "crawler_growl", "crawler_die"], -11),
    **dict.fromkeys(["warden_roar"], -12),
    **dict.fromkeys(["wood_break", "boss_slam", "storm_begin"], -14),
    **dict.fromkeys(["tool_break", "rock_break", "golem_roar", "boss_die"], -15),
    **dict.fromkeys(["step_grass", "mine", "brute_die", "lord_roar"], -16),
    **dict.fromkeys(["step_stone", "chop", "hit_stone"], -17),
    **dict.fromkeys(["hit_flesh"], -19),
    **dict.fromkeys(["land"], -20),
    **dict.fromkeys(["jump"], -26),
    **dict.fromkeys(["hit_wood", "boss_step"], -22),
    **dict.fromkeys(["brute_step"], -23),
    **dict.fromkeys(["step_snow", "bear_growl", "wolf_growl"], -12),
    **dict.fromkeys(["eat", "smith", "gull"], -15),
    **dict.fromkeys(["tree_fall", "wave_horn", "page", "click"], -16),
}
# No sound may be pressed harder than this, in plain dB.
MOST = -7.0
# Names that two packs share are those of "100 CC0 SFX #2", unless one of these stands before them.
PACKS = {"rpg:": "80-CC0-RPG-SFX", "beast:": "80-CC0-creature"}


def find(folder):
    """Every recording by its short name."""
    found = {}
    for path in sorted(glob.glob(os.path.join(folder, "**", "*.*"), recursive=True)):
        name, kind = os.path.splitext(os.path.basename(path))
        if "__MACOSX" in path or kind not in (".wav", ".ogg", ".flac"):
            continue
        name = name.removeprefix("Fantozzi-")
        for mark, pack in PACKS.items():
            if pack in path:
                found[mark + name] = path
        if name.startswith("sfx100v2_"):
            found[name.removeprefix("sfx100v2_")] = path
        elif "sfx100v2" not in found.get(name, ""):
            found[name] = path
    return found


def recording(path, speed, since=0.0, until=None):
    """One channel at the rate of the game, without the silence before it."""
    sound = aud.Sound.file(path)
    rate = sound.specs[0]
    x = sound.data().mean(1).astype(np.float64)
    x = x[int(since * rate) : None if until is None else int(until * rate)]
    if until is not None:
        # Ends softly where it is cut off.
        fade = min(int(0.25 * rate), len(x) // 2)
        x[-fade:] *= np.linspace(1, 0, fade)
    if speed * rate > RATE:
        # Nothing may be left above what the new rate can hold.
        f = np.fft.rfftfreq(len(x), 1 / rate)
        x = np.fft.irfft(np.fft.rfft(x) * (f < RATE / 2 / speed), len(x))
    x = np.interp(np.arange(0, len(x) - 1, speed * rate / RATE), np.arange(len(x)), x)
    loud = np.abs(x) > np.max(np.abs(x)) * 0.04
    start = max(int(np.argmax(loud)) - int(0.003 * RATE), 0)
    return x[start:] / np.max(np.abs(x))


def loudest(x):
    n = min(int(0.1 * RATE), len(x))
    total = np.concatenate([[0], np.cumsum(x**2)])
    return np.sqrt(np.max(total[n:] - total[:-n]) / n)


def heard(x):
    """What is left of a sound in the ear, by the A curve."""
    size = 1 << (2 * len(x)).bit_length()
    f = np.fft.rfftfreq(size, 1 / RATE) ** 2
    curve = 1.2589 * 12194**2 * f**2 / ((f + 20.6**2) * np.sqrt((f + 107.7**2) * (f + 737.9**2)) * (f + 12194**2))
    return np.fft.irfft(np.fft.rfft(x, size) * curve)[: len(x)]


def finish(x, level):
    """As loud as asked, with the peaks pressed down, and no click at the ends."""
    x = band(np.concatenate([x, np.zeros(int(0.02 * RATE))]), 30, 16000)
    goal, most, gain = 10 ** (level / 20), 10 ** (MOST / 20), 1.0
    for _ in range(8):
        now = 0.8 * np.tanh(gain * x / 0.8)
        gain *= min(goal / loudest(heard(now)), most / loudest(now))
        gain = min(gain, 12 / np.max(np.abs(x)))
    x = 0.8 * np.tanh(gain * x / 0.8)
    loud = np.abs(x) > 0.004
    x = x[: len(x) - int(np.argmax(loud[::-1]))]
    fade = min(int(0.03 * RATE), len(x) // 4)
    x[-fade:] *= np.linspace(1, 0, fade)
    x[:44] *= np.linspace(0, 1, 44)
    return x.astype(np.float32)


def main():
    folder, *names = sys.argv[sys.argv.index("--") + 1 :]
    if set(names) - set(RECORDED):
        sys.exit(f"unknown sounds: {sorted(set(names) - set(RECORDED))}")
    files = find(folder)
    names = names or list(RECORDED)
    missing = {f for name in names for take in RECORDED[name] for f, *_ in take} - set(files)
    if missing:
        sys.exit(f"not in {folder}: {sorted(missing)}")
    for name in names:
        for old in glob.glob(os.path.join(OUT, name + "_[0-9]*.*")):
            os.remove(old)
        for take, parts in enumerate(RECORDED[name], 1):
            x = mix(*((at, loud, band(recording(files[f], speed, *cut), low, high)) for f, speed, loud, at, low, high, *cut in parts))
            if name in ECHO:
                x = hall(np.random.default_rng(zlib.crc32(name.encode())), x, *ECHO[name])
            if name in CLEAR:
                x = x + CLEAR[name] * band(x, 280, 7000)
            x = finish(x, LOUD[name])
            path = os.path.join(OUT, f"{name}_{take}.ogg")
            aud.Sound.buffer(x.reshape(-1, 1), RATE).write(path, RATE, 1, aud.FORMAT_FLOAT32, aud.CONTAINER_OGG, aud.CODEC_VORBIS, 112000, 1024)
            used = " + ".join(os.path.basename(files[f]) for f, *_ in parts)
            print(f"SOUND {name}_{take} {len(x) / RATE:.2f} s {20 * np.log10(loudest(x)):.0f} dB, heard {20 * np.log10(loudest(heard(x))):.0f}, {sounds.spectrum(x):.0f} Hz: {used}")


main()

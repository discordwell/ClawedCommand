#!/usr/bin/env python3
"""Make every sound and every piece of music in the game, from arithmetic.

    python3 tools/make_sounds.py              all of assets/audio/
    python3 tools/make_sounds.py select talk  only files whose name starts so

Needs numpy and ffmpeg. Nothing is recorded or downloaded. A voice is a row of
harmonics under moving formants (a meow is the mouth going "m-ee-ah-oo"), a blow
is shaped noise, a bell is a few fading sine tones. The same name always gives
the same sound.

Files are <name>_<number>.mp3; the game picks one of the numbers at random. The
names are those of `Sound::file` in crates/cc_client/src/audio/mod.rs. To see
what a sound looks like: tools/sound_sheet.py.
"""

import subprocess
import sys
import zlib
from pathlib import Path

import numpy as np

SR = 32000  # A sample is a whole number of nanoseconds, so loops cut exactly.
OUT = Path(__file__).resolve().parent.parent / "assets/audio"

# ------------------------------------------------------------------ building blocks


def seconds(dur):
    return np.arange(int(round(dur * SR))) / SR


def curve(t, points):
    """A line through (second, value) points, corners rounded off."""
    xs, ys = zip(*points)
    y = np.interp(t, xs, ys)
    width = min(len(t) // 8, int(0.012 * SR)) | 1
    if width < 3:
        return y
    w = np.hanning(width + 2)[1:-1]
    padded = np.pad(y, width // 2, mode="edge")
    return np.convolve(padded, w / w.sum(), mode="valid")


def decay(t, half):
    return 0.5 ** (t / half)


def attack(t, rise):
    return np.clip(t / rise, 0, 1)


def drift(rng, n, rate, depth):
    """Slow random wandering, `rate` times a second, about +-depth."""
    k = max(4, int(n / SR * rate) + 3)
    return np.interp(np.linspace(0, k - 1, n), np.arange(k), rng.normal(0, depth, k))


def band(x, low=None, high=None):
    """Keep what is between two frequencies, with soft edges."""
    f = np.fft.rfftfreq(2 * len(x), 1 / SR)
    gain = np.ones_like(f)
    if low:
        gain /= np.sqrt(1 + (low / np.maximum(f, 1)) ** 4)
    if high:
        gain /= np.sqrt(1 + (f / high) ** 4)
    return np.fft.irfft(np.fft.rfft(x, 2 * len(x)) * gain)[: len(x)]


def shaped_noise(rng, dur, gain):
    """Noise whose colour moves: gain(frequencies, second) for each short frame."""
    n, size, hop = int(round(dur * SR)), 512, 128
    out = np.zeros(n + 2 * size)
    window = np.hanning(size)
    f = np.fft.rfftfreq(size, 1 / SR)
    noise = rng.normal(0, 1, n + 2 * size)
    for start in range(0, n + size, hop):
        second = min(dur, max(0.0, (start - size / 2) / SR))
        frame = np.fft.rfft(noise[start : start + size] * window)
        out[start : start + size] += np.fft.irfft(frame * gain(f, second)) * window
    return out[size // 2 : size // 2 + n] / 1.5


def bump(f, centre, width):
    """A hill at `centre`, `width` octaves wide."""
    return np.exp(-0.5 * (np.log2(np.maximum(f, 20) / centre) / width) ** 2)


def ring(t, partials):
    """Sum of fading sines: (frequency, half life, strength)."""
    out = np.zeros_like(t)
    for freq, half, amp in partials:
        if freq < 0.45 * SR:
            out += amp * decay(t, half) * np.sin(2 * np.pi * freq * t)
    return out


def sweep(t, points):
    return np.sin(2 * np.pi * np.cumsum(curve(t, points)) / SR)


def place(length, *parts):
    """Lay (second, sound) parts over each other in `length` seconds."""
    out = np.zeros(int(round(length * SR)))
    for at, x in parts:
        i = int(round(at * SR))
        x = x[: max(0, len(out) - i)]
        out[i : i + len(x)] += x
    return out


# ------------------------------------------------------------------ voices

# First three formants in Hz of a small mouth, a cat's or a child's.
VOWELS = {
    "m": (280, 1050, 2500),
    "i": (380, 2900, 3700),
    "e": (640, 2450, 3400),
    "a": (1050, 1600, 3300),
    "o": (620, 1100, 3000),
    "u": (420, 950, 2900),
}
LOUD = {"m": 0.35, "i": 0.75, "e": 0.9, "a": 1.0, "o": 0.9, "u": 0.7}


def voice(rng, dur, pitch, mouth, level, size=1.0, tilt=1.1, breath=0.05,
          growl=(0, 0.0), rough=0.008, wobble=(0, 0.0)):
    """An animal voice.

    pitch   (second, Hz) points
    mouth   (second, vowel) points; formants glide between them
    level   (second, loudness) points
    size    formant scale: 1 is a cat, more is a smaller animal
    tilt    how fast the harmonics fade; high is soft and round
    breath  share of air
    growl   (Hz, depth) of the throat fluttering
    wobble  (Hz, depth) of the pitch swinging
    """
    t = seconds(dur)
    n = len(t)
    f0 = curve(t, pitch) * (1 + drift(rng, n, 30, rough))
    f0 *= 1 + wobble[1] * np.sin(2 * np.pi * wobble[0] * t)
    formants = [curve(t, [(s, VOWELS[v][i] * size) for s, v in mouth]) for i in range(3)]
    loud = curve(t, [(s, LOUD[v]) for s, v in mouth])
    widths, tops = (170 * size, 260 * size, 420 * size), (1.0, 0.75, 0.4)

    def resonance(f, at=slice(None)):
        g = 0.03
        for centre, width, top in zip(formants, widths, tops):
            g = g + top / (1 + ((f - centre[at]) / width) ** 2)
        return g

    phase = 2 * np.pi * np.cumsum(f0) / SR
    out = np.zeros(n)
    for k in range(1, 60):
        fk = k * f0
        if fk.min() > 0.42 * SR:
            break
        out += np.where(fk < 0.42 * SR, resonance(fk) * k**-tilt, 0) * np.sin(k * phase)
    if growl[1]:
        flutter = 0.5 + 0.5 * np.sin(2 * np.pi * growl[0] * t + drift(rng, n, 25, 0.8))
        out *= 1 - growl[1] * flutter**2
    out /= np.sqrt(np.mean(out**2)) + 1e-9
    if breath:
        air = shaped_noise(rng, dur, lambda f, s: resonance(f, min(n - 1, int(s * SR))))
        out += breath * 3 * air / (np.sqrt(np.mean(air**2)) + 1e-9)
    return out * loud * curve(t, level)


def hump(dur, rise=0.15, fall=0.45, top=1.0):
    """Loudness that comes up, stays and goes."""
    return [(0, 0), (dur * rise, top), (dur * (1 - fall), top * 0.85), (dur, 0)]


def meow(rng, dur, base, peak, end, mouth="mieau", **more):
    """The arc of a cat: up on the "ee", down on the "ow"."""
    at = {"mieau": (0, 0.12, 0.28, 0.55, 1), "miau": (0, 0.2, 0.55, 1), "meu": (0, 0.35, 1),
          "eau": (0, 0.4, 1), "miu": (0, 0.3, 1), "mia": (0, 0.3, 1)}[mouth]
    more = {"tilt": 0.85, "breath": 0.03, **more}
    return voice(
        rng, dur,
        [(0, base), (dur * 0.35, peak), (dur * 0.6, peak * 0.95), (dur, end)],
        [(dur * a, v) for a, v in zip(at, mouth)],
        hump(dur, 0.16, 0.5), **more)


def chirrup(rng, dur, low, high, rate=27, vowel="ue", **more):
    """The rolled "brrp?" of a cat that has understood."""
    return voice(
        rng, dur, [(0, low), (dur * 0.5, low * 1.1), (dur, high)],
        [(0, "m"), (dur * 0.3, vowel[0]), (dur, vowel[1])],
        hump(dur, 0.2, 0.25), growl=(rate, 0.85), **more)


# Each animal answers when it is chosen, agrees when it gets an order, and has a
# last word that is a complaint rather than a cry.


def cat(rng, kind, i):
    if kind == "select":
        return [
            lambda: meow(rng, 0.34, 430, 690, 470, "miau"),
            lambda: meow(rng, 0.27, 520, 760, 640, "mia"),
            lambda: meow(rng, 0.40, 400, 610, 380, "mieau"),
            lambda: chirrup(rng, 0.24, 380, 640, 25, "ie"),
        ][i]()
    if kind == "accept":
        return [
            lambda: chirrup(rng, 0.20, 340, 560, 29),
            lambda: meow(rng, 0.17, 480, 640, 520, "meu"),
            lambda: chirrup(rng, 0.26, 300, 520, 24, "ua"),
        ][i]()
    return [
        lambda: meow(rng, 0.62, 640, 720, 230, "mieau", growl=(21, 0.5), wobble=(8, 0.03)),
        lambda: meow(rng, 0.50, 760, 700, 260, "eau", growl=(26, 0.6), breath=0.12),
    ][i]()


def chonk(rng, kind, i):
    fat = dict(size=0.72, tilt=1.35)
    if kind == "select":
        return [
            lambda: meow(rng, 0.46, 210, 300, 190, "miau", **fat),
            lambda: meow(rng, 0.38, 240, 330, 250, "meu", **fat),
            lambda: chirrup(rng, 0.36, 170, 260, 19, "ua", **fat),
        ][i]()
    if kind == "accept":
        return [
            lambda: chirrup(rng, 0.28, 160, 230, 21, "ue", **fat),
            lambda: meow(rng, 0.24, 220, 270, 200, "meu", **fat),
        ][i]()
    return [
        lambda: meow(rng, 0.80, 300, 320, 95, "mieau", growl=(16, 0.6), **fat),
        lambda: meow(rng, 0.66, 260, 280, 110, "eau", wobble=(6, 0.05), growl=(18, 0.5), **fat),
    ][i]()


def otter(rng, kind, i):
    """Quick wet squeaks, two or three in a row."""
    def eek(dur, a, b, vowel="ie"):
        return voice(rng, dur, [(0, a), (dur * 0.3, a * 1.18), (dur, b)],
                     [(0, vowel[0]), (dur, vowel[1])], hump(dur, 0.12, 0.5),
                     size=1.25, tilt=1.5, breath=0.08)
    if kind == "select":
        return [
            lambda: place(0.30, (0, eek(0.10, 880, 1150)), (0.13, eek(0.16, 1050, 780, "ia"))),
            lambda: place(0.26, (0, eek(0.22, 760, 1180, "ui"))),
            lambda: place(0.34, (0, eek(0.08, 980, 900)), (0.10, eek(0.08, 1020, 940)),
                          (0.20, eek(0.13, 1080, 820, "ea"))),
        ][i]()
    if kind == "accept":
        return [
            lambda: place(0.20, (0, eek(0.07, 820, 900)), (0.09, eek(0.10, 960, 1150))),
            lambda: eek(0.15, 780, 1080, "ue"),
            lambda: place(0.22, (0, eek(0.09, 1040, 860)), (0.10, eek(0.11, 860, 1040))),
        ][i]()
    return [
        lambda: voice(rng, 0.55, [(0, 1150), (0.12, 1240), (0.55, 380)], [(0, "i"), (0.3, "a"), (0.55, "u")],
                      hump(0.55, 0.06, 0.6), size=1.2, tilt=1.4, wobble=(11, 0.05)),
        lambda: voice(rng, 0.45, [(0, 980), (0.1, 1100), (0.45, 330)], [(0, "e"), (0.45, "u")],
                      hump(0.45, 0.06, 0.6), size=1.2, tilt=1.4, growl=(24, 0.5)),
    ][i]()


def ferret(rng, kind, i):
    """Dooking: a string of low clucks."""
    def dook(f, dur=0.065):
        return voice(rng, dur, [(0, f), (dur * 0.4, f * 1.35), (dur, f * 0.9)],
                     [(0, "u"), (dur * 0.5, "o"), (dur, "u")], hump(dur, 0.2, 0.4), size=1.1, tilt=1.2)
    runs = {
        "select": [[430, 480, 540], [520, 460, 500, 560], [400, 520]],
        "accept": [[460, 560], [520, 500, 600]],
        "death": [[640, 560, 470, 380, 290], [600, 480, 360, 270]],
    }[kind][i]
    step = 0.085 if kind != "death" else 0.1
    return place(step * len(runs) + 0.03, *[(step * k, dook(f)) for k, f in enumerate(runs)])


def bird(rng, kind, i):
    """A crow, with the rasp turned down."""
    def caw(dur, a, b):
        return voice(rng, dur, [(0, a * 0.9), (dur * 0.2, a), (dur, b)], [(0, "a"), (dur * 0.6, "a"), (dur, "o")],
                     hump(dur, 0.08, 0.5), size=0.95, tilt=0.8, breath=0.16, growl=(68, 0.55), rough=0.03)
    if kind == "select":
        return [
            lambda: caw(0.26, 460, 380),
            lambda: place(0.36, (0, caw(0.14, 500, 440)), (0.17, caw(0.18, 480, 390))),
            lambda: voice(rng, 0.2, [(0, 700), (0.08, 980), (0.2, 620)], [(0, "o"), (0.2, "a")], hump(0.2),
                          growl=(44, 0.7), breath=0.1),
        ][i]()
    if kind == "accept":
        return [
            lambda: caw(0.15, 520, 470),
            lambda: place(0.22, (0, caw(0.09, 540, 500)), (0.11, caw(0.10, 590, 520))),
        ][i]()
    return [lambda: caw(0.55, 560, 210), lambda: place(0.6, (0, caw(0.2, 600, 480)), (0.2, caw(0.38, 500, 190)))][i]()


def badger(rng, kind, i):
    deep = dict(size=0.62, tilt=0.95, breath=0.12)
    def huff(dur, a, b, mouth="mou"):
        return voice(rng, dur, [(0, a), (dur * 0.3, a * 1.12), (dur, b)],
                     [(0, mouth[0]), (dur * 0.4, mouth[1]), (dur, mouth[2])], hump(dur, 0.14, 0.45),
                     growl=(33, 0.6), **deep)
    if kind == "select":
        return [lambda: huff(0.30, 130, 105), lambda: huff(0.24, 150, 140, "mau"),
                lambda: place(0.36, (0, huff(0.14, 120, 125)), (0.17, huff(0.18, 140, 110)))][i]()
    if kind == "accept":
        return [lambda: huff(0.18, 125, 135), lambda: huff(0.22, 145, 115, "moa")][i]()
    return [lambda: huff(0.7, 170, 62, "aou"), lambda: huff(0.6, 150, 66, "eou")][i]()


def mouse(rng, kind, i):
    def squeak(dur, a, b, c):
        return voice(rng, dur, [(0, a), (dur * 0.45, b), (dur, c)], [(0, "i"), (dur, "e")],
                     hump(dur, 0.15, 0.4), size=1.7, tilt=1.7, breath=0.05)
    if kind == "select":
        return [lambda: squeak(0.12, 1500, 2050, 1700),
                lambda: place(0.22, (0, squeak(0.08, 1650, 1900, 1800)), (0.1, squeak(0.1, 1800, 2200, 1900))),
                lambda: squeak(0.16, 1900, 1600, 2000)][i]()
    if kind == "accept":
        return [lambda: squeak(0.08, 1600, 1950, 2050), lambda: squeak(0.1, 1850, 1700, 2100)][i]()
    return [lambda: squeak(0.42, 2100, 1900, 700), lambda: squeak(0.34, 1900, 2100, 650)][i]()


def frog(rng, kind, i):
    """An axolotl: a bubble that would like to be a croak."""
    def blub(dur, a, b):
        t = seconds(dur)
        return (sweep(t, [(0, a), (dur, b)]) + 0.3 * sweep(t, [(0, a * 2), (dur, b * 2.1)])) * curve(t, hump(dur, 0.1, 0.5))
    def croak(dur, f, vowel="oa"):
        return 0.8 * voice(rng, dur, [(0, f), (dur, f * 1.15)], [(0, vowel[0]), (dur, vowel[1])],
                           hump(dur, 0.1, 0.35), size=0.75, tilt=0.55, growl=(29, 0.5))
    if kind == "select":
        return [lambda: place(0.30, (0, croak(0.12, 85)), (0.14, croak(0.15, 112, "eo"))),
                lambda: place(0.26, (0, blub(0.08, 320, 620)), (0.1, croak(0.15, 95))),
                lambda: place(0.24, (0, croak(0.22, 78, "ao")))][i]()
    if kind == "accept":
        return [lambda: place(0.2, (0, blub(0.07, 380, 700)), (0.08, blub(0.09, 460, 880))),
                lambda: croak(0.16, 100)][i]()
    return [lambda: place(0.7, (0, croak(0.3, 120, "ao")), *[(0.3 + 0.09 * k, blub(0.07, 620 - 110 * k, 900 - 150 * k)) for k in range(4)]),
            lambda: place(0.6, (0, croak(0.26, 105, "eo")), *[(0.27 + 0.1 * k, blub(0.08, 500 - 90 * k, 760 - 130 * k)) for k in range(3)])][i]()


def raccoon(rng, kind, i):
    """Chittering: fast and rolled."""
    def chit(dur, a, b, rate, mouth="ea"):
        return voice(rng, dur, [(0, a), (dur * 0.5, b), (dur, a * 0.9)], [(0, mouth[0]), (dur, mouth[1])],
                     hump(dur, 0.1, 0.35), size=1.05, tilt=1.0, growl=(rate, 0.92), breath=0.08)
    if kind == "select":
        return [lambda: chit(0.28, 420, 560, 23), lambda: chit(0.22, 520, 460, 28, "ae"),
                lambda: place(0.32, (0, chit(0.12, 480, 520, 26)), (0.14, chit(0.17, 440, 620, 24)))][i]()
    if kind == "accept":
        return [lambda: chit(0.17, 460, 600, 27), lambda: chit(0.2, 540, 500, 22, "oa")][i]()
    return [lambda: chit(0.6, 620, 420, 17, "au"), lambda: chit(0.5, 560, 330, 19, "eu")][i]()


def monkey(rng, kind, i):
    def ook(dur, a, b, mouth="uo", air=0.12):
        return voice(rng, dur, [(0, a * 0.85), (dur * 0.35, a), (dur, b)], [(0, mouth[0]), (dur, mouth[1])],
                     hump(dur, 0.15, 0.4), size=0.9, tilt=1.5, breath=air)
    if kind == "select":
        return [lambda: place(0.32, (0, ook(0.12, 330, 300)), (0.15, ook(0.16, 380, 330))),
                lambda: place(0.36, (0, ook(0.1, 320, 340)), (0.12, ook(0.1, 370, 390)), (0.24, ook(0.11, 460, 380, "oa"))),
                lambda: ook(0.2, 420, 330, "ua")][i]()
    if kind == "accept":
        return [lambda: ook(0.12, 380, 420), lambda: place(0.2, (0, ook(0.08, 340, 340)), (0.1, ook(0.1, 420, 400)))][i]()
    return [lambda: place(0.62, *[(0.14 * k, ook(0.13 + 0.03 * k, 560 - 95 * k, 480 - 100 * k, "ao")) for k in range(4)]),
            lambda: ook(0.5, 620, 200, "au")][i]()


ANIMALS = {f.__name__: f for f in (cat, chonk, otter, ferret, bird, badger, mouse, frog, raccoon, monkey)}
VARIANTS = {"select": {"cat": 4}, "accept": {"cat": 3, "otter": 3}, "death": {}}
DEFAULT_VARIANTS = {"select": 3, "accept": 2, "death": 2}


# ------------------------------------------------------------------ who is talking

def talker(rng, who, vowel):
    """One syllable of a speaker's gibberish."""
    def say(dur, points, size, **more):
        return voice(rng, dur, [(s * dur, f) for s, f in points], [(0, vowel), (dur, vowel)],
                     hump(dur, 0.14, 0.45), size=size, **more)
    if who == "cat":  # everyday cats
        return say(0.085, [(0, 350), (0.4, 400), (1, 345)], 0.98, tilt=1.2)
    if who == "chat":  # Le Chat: through the nose, each syllable a shrug
        return say(0.095, [(0, 300), (0.35, 372), (1, 268)], 0.9, tilt=0.85, growl=(52, 0.35))
    if who == "otter":  # Kelpie: small, clear, quick
        return say(0.07, [(0, 540), (0.6, 640), (1, 600)], 1.22, tilt=1.6)
    if who == "whisper":  # Deepseek: only air
        dur = 0.11
        t = seconds(dur)
        f1, f2, f3 = (x * 0.92 for x in VOWELS[vowel])
        air = shaped_noise(rng, dur, lambda f, s: bump(f, f1, 0.22) + 1.1 * bump(f, f2, 0.18) + 0.9 * bump(f, f3, 0.2) + 0.15 * bump(f, 6500, 0.4))
        return air * curve(t, hump(dur, 0.3, 0.5))
    if who == "low":  # Grok: from under the floor
        return say(0.1, [(0, 92), (0.4, 98), (1, 78)], 0.7, tilt=0.6, growl=(24, 0.45))
    if who == "sage":  # Claudeus Maximus: unhurried, rounded, never quite done
        return say(0.16, [(0, 165), (0.5, 178), (1, 160)], 0.82, tilt=1.45, wobble=(6, 0.015))
    if who == "eager":  # Llhama: every syllable a raised hand
        return say(0.075, [(0, 350), (1, 540)], 1.05, tilt=0.95, breath=0.09)
    if who == "glass":  # Gemineye: a struck glass that knows something
        dur = 0.2
        t = seconds(dur)
        f = {"a": 466, "e": 587, "i": 698, "o": 440, "u": 349}[vowel]
        tone = ring(t, [(f, 0.07, 1), (f * 1.006, 0.07, 0.8), (f * 2.76, 0.03, 0.35), (f * 5.4, 0.012, 0.15)])
        air = band(rng.normal(0, 1, len(t)), 3000, 7000)
        return (tone + 0.18 * air) * curve(t, [(0, 0), (0.02, 1), (dur * 0.7, 0.7), (dur, 0)])
    if who == "man":
        return say(0.08, [(0, 122), (0.4, 132), (1, 112)], 0.76, tilt=1.0)
    if who == "woman":
        return say(0.08, [(0, 212), (0.4, 232), (1, 200)], 0.9, tilt=1.15)
    if who == "badger":
        return say(0.1, [(0, 108), (0.4, 118), (1, 96)], 0.62, tilt=0.95, growl=(31, 0.55), breath=0.14)
    if who == "bird":
        return say(0.08, [(0, 330), (0.3, 385), (1, 310)], 1.0, tilt=0.8, growl=(66, 0.55), breath=0.13)
    if who == "raccoon":
        return say(0.09, [(0, 250), (0.5, 300), (1, 240)], 0.95, tilt=0.95, growl=(38, 0.75))
    if who == "mouse":
        return say(0.06, [(0, 980), (0.5, 1180), (1, 1050)], 1.5, tilt=1.7)
    if who == "frog":
        return say(0.12, [(0, 82), (1, 96)], 0.72, tilt=0.6, growl=(27, 0.4))
    if who == "machine":  # a rack, a television, a terminal
        dur = 0.065
        t = seconds(dur)
        f = {"a": 440, "e": 523, "i": 659, "o": 392, "u": 330}[vowel]
        tone = sum(np.sin(2 * np.pi * f * k * t) / k for k in (1, 3, 5, 7))
        return band(tone * curve(t, hump(dur, 0.08, 0.2)), 300, 3500)
    raise KeyError(who)


TALKERS = ("cat", "chat", "otter", "whisper", "low", "sage", "eager", "glass", "man", "woman",
           "badger", "bird", "raccoon", "mouse", "frog", "machine")


# ------------------------------------------------------------------ the fight


def claw(rng, i):
    """Three nails through cloth."""
    dur = 0.17
    top = (3300, 4100, 2800)[i]
    def rip(d, c):
        t = seconds(d)
        return shaped_noise(rng, d, lambda f, s: bump(f, c * (1.25 - 0.6 * s / d), 0.32)) * decay(t, d / 4) * attack(t, 0.003)
    return place(dur, *[(0.022 * k + 0.004 * i, rip(0.09, top * (1 - 0.12 * k)) * (1 - 0.2 * k)) for k in range(3)])


def spit(rng, i):
    """Ptoo."""
    dur = 0.16
    t = seconds(dur)
    air = shaped_noise(rng, dur, lambda f, s: bump(f, 2600 - 9000 * s, 0.45) + 0.3 * bump(f, 6000, 0.3))
    pop = sweep(t, [(0, 520 + 80 * i), (0.05, 190)]) * decay(t, 0.014)
    return air * attack(t, 0.002) * decay(t, 0.028) + 0.9 * pop


def splat(rng, i):
    dur = 0.22
    t = seconds(dur)
    wet = shaped_noise(rng, dur, lambda f, s: bump(f, 900 - 1800 * s, 0.5) + 0.35 * bump(f, 3000, 0.4)) * decay(t, 0.03)
    drops = [(0.03 + 0.03 * k, 0.35 * sweep(seconds(0.035), [(0, 500 + 170 * ((k + i) % 3)), (0.035, 1000 + 200 * k)])
              * np.hanning(int(0.035 * SR))) for k in range(4)]
    return place(dur, (0, wet * attack(t, 0.001)), *drops)


def sonic(rng, i):
    """A yowl that leaves the mouth as a ring."""
    dur = 0.4
    t = seconds(dur)
    base = (620, 540)[i]
    swing = 1 + 0.06 * np.sin(2 * np.pi * 17 * t)
    f = curve(t, [(0, base * 0.7), (0.07, base * 1.25), (dur, base * 0.6)]) * swing
    p = 2 * np.pi * np.cumsum(f) / SR
    x = np.sin(p) + 0.5 * np.sin(2.01 * p) + 0.3 * np.sin(3.02 * p) + 0.5 * np.sin(1.013 * p)
    return x * curve(t, [(0, 0), (0.03, 1), (0.2, 0.6), (dur, 0)])


def thump(rng, i):
    """A heavy paw. The knock at 200 Hz is what a laptop's speaker can say of it."""
    dur = 0.28
    t = seconds(dur)
    low = sweep(t, [(0, 210 - 20 * i), (0.05, 95), (dur, 52)]) * decay(t, 0.05)
    knock = ring(t, [(236 + 14 * i, 0.022, 0.7), (389, 0.014, 0.35)])
    slap = shaped_noise(rng, dur, lambda f, s: bump(f, 700, 0.7)) * decay(t, 0.012)
    return np.tanh(1.6 * (low + knock + 0.8 * slap)) * attack(t, 0.001)


def laser(rng, i):
    dur = 0.2
    t = seconds(dur)
    top = (2300, 2700)[i]
    f = [(0, top), (0.035, top * 0.55), (dur, 330)]
    x = sweep(t, f) + 0.35 * sweep(t, [(a, 2.005 * b) for a, b in f]) + 0.2 * sweep(t, [(a, 0.5 * b) for a, b in f])
    return x * attack(t, 0.002) * decay(t, 0.045)


def shot(rng, i):
    """A small cannon: pop and tail."""
    dur = 0.24
    t = seconds(dur)
    body = sweep(t, [(0, 420 + 60 * i), (0.04, 150), (dur, 80)]) * decay(t, 0.035)
    puff = shaped_noise(rng, dur, lambda f, s: bump(f, 1500 - 4000 * s, 0.7)) * decay(t, 0.03)
    return np.tanh(1.4 * (body + puff)) * attack(t, 0.001)


def explosion(rng, i):
    dur = 0.85
    t = seconds(dur)
    roar = shaped_noise(rng, dur, lambda f, s: bump(f, 180 + 900 * 0.5 ** (s / 0.07), 1.0)) * decay(t, 0.12)
    low = sweep(t, [(0, 150), (0.12, 62 - 6 * i), (dur, 38)]) * decay(t, 0.13)
    crumbs = np.zeros(len(t))
    for at in rng.uniform(0.08, 0.6, 26):
        k = int(at * SR)
        d = decay(seconds(0.03), 0.005) * rng.normal(0, 1, int(0.03 * SR))
        crumbs[k : k + len(d)] += d[: len(crumbs) - k] * rng.uniform(0.1, 0.4) * (1 - at)
    return np.tanh(2.0 * (roar + low) + 0.5 * band(crumbs, 900, 5000)) * attack(t, 0.002) * curve(t, [(0, 1), (0.6, 1), (dur, 0)])


def hit(rng, i):
    """A pillow in the wrong place."""
    dur = 0.12
    t = seconds(dur)
    c = (620, 780, 540)[i]
    cloth = shaped_noise(rng, dur, lambda f, s: bump(f, c, 0.55) + 0.25 * bump(f, 2600, 0.5)) * decay(t, 0.013)
    knock = sweep(t, [(0, c * 0.55), (dur, c * 0.22)]) * decay(t, 0.018)
    return (cloth + 0.8 * knock) * attack(t, 0.001)


def zap(rng, i):
    """Where a laser or a sound ring lands."""
    dur = 0.13
    t = seconds(dur)
    x = sweep(t, [(0, 1500 - 300 * i), (dur, 420)]) * np.sign(np.sin(2 * np.pi * (74 + 9 * i) * t))
    return band(x, 250, 5000) * decay(t, 0.024) * attack(t, 0.001)


# ------------------------------------------------------------------ the tricks


def hairball(rng, i):
    """Hrrk, hrrk, hrrrk, ptui. Everybody with a cat wakes up from it."""
    def retch(d, f0):
        t = seconds(d)
        # A throat that opens and shuts about forty times a second.
        flap = np.clip(np.sin(2 * np.pi * np.cumsum(curve(t, [(0, 30), (d * 0.6, 46), (d, 26)])) / SR), 0, 1) ** 1.5
        throat = shaped_noise(rng, d, lambda f, s: bump(f, f0 * (1 + 0.5 * s / d), 0.4) + 0.5 * bump(f, 2.7 * f0, 0.35))
        hum = sweep(t, [(0, f0 * 0.24), (d, f0 * 0.34)])
        return (throat * 1.5 + 0.4 * hum) * (0.2 + 0.8 * flap) * curve(t, hump(d, 0.25, 0.35))
    dur = 0.82
    thud = seconds(0.16)
    flop = sweep(thud, [(0, 260), (0.05, 120), (0.16, 70)]) * decay(thud, 0.03) + 0.7 * shaped_noise(
        rng, 0.16, lambda f, s: bump(f, 800, 0.6)) * decay(thud, 0.02)
    low = (560, 500)[i]
    return place(dur, (0, 0.55 * retch(0.13, low)), (0.16, 0.7 * retch(0.13, low * 1.08)), (0.31, retch(0.24, low * 1.2)),
                 (0.54, 1.1 * spit(rng, 0)), (0.64, 1.3 * flop))


def fur_gone(rng, i):
    """A cushion gives up."""
    dur = 0.35
    t = seconds(dur)
    return shaped_noise(rng, dur, lambda f, s: bump(f, 1900 - 3800 * s, 0.7)) * attack(t, 0.03) * decay(t, 0.07)


def whistle(rng, i):
    """Something large comes down from high above, for as long as it falls."""
    dur = 1.0
    t = seconds(dur)
    wobble = 1 + 0.012 * np.sin(2 * np.pi * 9 * t)
    f = curve(t, [(0, 2100), (0.3, 1750), (0.7, 1050), (dur, 560)]) * wobble
    p = 2 * np.pi * np.cumsum(f) / SR
    air = shaped_noise(rng, dur, lambda q, s: bump(q, 2000 - 1400 * s, 0.25))
    return (np.sin(p) + 0.18 * np.sin(2 * p) + 0.25 * air) * curve(t, [(0, 0), (0.08, 0.35), (0.85, 1), (dur, 0)])


def melon(rng, i):
    """The rind cracks, then everything wet."""
    dur = 0.6
    t = seconds(dur)
    crack = place(dur, *[(0.006 * k * (1 + k), (1 - 0.15 * k) * ring(seconds(0.06), [(900 - 90 * k, 0.006, 1), (1730, 0.004, 0.6)]))
                         for k in range(4)])
    low = sweep(t, [(0, 190 - 15 * i), (0.07, 85), (dur, 50)]) * decay(t, 0.06)
    wet = shaped_noise(rng, dur, lambda f, s: bump(f, 1300 - 1500 * s, 0.6) + 0.3 * bump(f, 3600, 0.4)) * decay(t, 0.07)
    drops = [(0.12 + 0.05 * k + 0.02 * rng.uniform(), 0.3 * sweep(seconds(0.04), [(0, 420 + 150 * ((k + i) % 4)), (0.04, 1100)])
              * np.hanning(int(0.04 * SR))) for k in range(7)]
    return np.tanh(1.5 * (place(dur, (0, wet), (0, 1.2 * low), *drops) + crack)) * attack(t, 0.001)


def tag(rng, i):
    """A stamp comes down, and a small bell says whom it hit."""
    dur = 0.45
    t = seconds(0.1)
    stamp = (sweep(t, [(0, 330), (0.1, 110)]) + 0.8 * shaped_noise(rng, 0.1, lambda f, s: bump(f, 1500, 0.8))) * decay(t, 0.014)
    return place(dur, (0, 1.2 * stamp), (0.05, 0.6 * bell("E6", 0.38)), (0.11, 0.5 * bell("B6", 0.32)))


def bury(rng, i):
    """Two scrapes of a shovel, a pat, and the click of the thing."""
    def scrape(d, c):
        t = seconds(d)
        return shaped_noise(rng, d, lambda f, s: bump(f, c * (0.8 + 0.5 * s / d), 0.5)) * curve(t, hump(d, 0.3, 0.4))
    t = seconds(0.08)
    pat = sweep(t, [(0, 240), (0.08, 120)]) * decay(t, 0.015)
    click = ring(seconds(0.05), [(2400, 0.004, 1), (3900, 0.003, 0.6)])
    return place(0.62, (0, scrape(0.14, 1500)), (0.17, scrape(0.14, 1250)), (0.36, 1.5 * pat), (0.5, 0.8 * click), (0.55, click))


def override(rng, i):
    """A modem talks somebody into something: up, warbling, and it snaps in."""
    dur = 0.62
    t = seconds(dur)
    gate = np.where(np.sin(2 * np.pi * 21 * t) > -0.2, 1.0, 0.25)
    f = curve(t, [(0, 320), (0.4, 1250), (0.46, 980), (dur, 980)])
    step = np.where(np.sin(2 * np.pi * 10.5 * t) > 0, 1.0, 1.26)
    p = 2 * np.pi * np.cumsum(f * np.where(t < 0.44, step, 1.0)) / SR
    buzz = np.sin(p) + 0.35 * np.sign(np.sin(p)) + 0.3 * np.sin(1.5 * p)
    snap = place(dur, (0.44, 0.9 * zap(rng, 0)))
    return band(buzz * np.where(t < 0.44, gate, 1.0), 200, 4500) * curve(t, [(0, 0), (0.03, 0.8), (0.44, 1), (dur, 0)]) + snap


def barrage(rng, i):
    """A small mouse with a very large voice."""
    dur = 0.95
    t = seconds(dur)
    swing = 1 + curve(t, [(0, 0.01), (0.3, 0.05), (dur, 0.09)]) * np.sin(2 * np.pi * 13 * t)
    f = curve(t, [(0, 480), (0.1, 1180 - 90 * i), (0.5, 1050), (dur, 420)]) * swing
    p = 2 * np.pi * np.cumsum(f) / SR
    x = np.sin(p) + 0.6 * np.sin(2.01 * p) + 0.45 * np.sin(3.02 * p) + 0.5 * np.sin(0.502 * p) + 0.4 * np.sin(1.015 * p)
    wind = shaped_noise(rng, dur, lambda q, s: bump(q, 900 + 500 * np.sin(9 * s), 0.6))
    return np.tanh(1.3 * (x + 0.9 * wind)) * curve(t, [(0, 0), (0.05, 1), (0.55, 0.85), (dur, 0)])


# ------------------------------------------------------------------ the base and the interface

NOTES = {n: i for i, n in enumerate(["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"])}
NOTES.update({"Db": 1, "Eb": 3, "Gb": 6, "Ab": 8, "Bb": 10})


def hz(note):
    return 440.0 * 2 ** ((NOTES[note[:-1]] + 12 * int(note[-1]) - 57) / 12)


def bell(note, length=0.9, bright=1.0):
    t = seconds(length)
    f = hz(note)
    return ring(t, [(f, 0.16, 1), (2 * f, 0.09, 0.3 * bright), (3.01 * f, 0.05, 0.22 * bright), (5.4 * f, 0.018, 0.12 * bright)]) * attack(t, 0.002) * curve(t, [(0, 1), (length * 0.7, 1), (length, 0)])


def wood(f, length=0.09, dull=1.0):
    t = seconds(length)
    return ring(t, [(f, 0.014 * dull, 1), (2.7 * f, 0.006 * dull, 0.4), (5.2 * f, 0.003, 0.15)]) * attack(t, 0.0008)


def horn(note, length, bend=0.0, mute=1.0):
    """A small brass player; `bend` lets the note sag at the end, in semitones."""
    t = seconds(length)
    f = hz(note) * 2 ** (curve(t, [(0, -0.6), (0.05, 0), (length * 0.45, 0), (length, bend)]) / 12)
    f *= 1 + 0.006 * np.sin(2 * np.pi * 5.2 * t) * attack(t, 0.3)
    p = 2 * np.pi * np.cumsum(f) / SR
    open_ = curve(t, [(0, 0.2), (0.06, 1), (length * 0.7, 0.7), (length, 0.3)]) * mute
    x = sum(np.sin(k * p) * k**-1.1 * open_ ** (0.35 * k) for k in range(1, 9))
    return x * curve(t, [(0, 0), (0.03, 1), (length * 0.75, 0.8), (length, 0)])


def sfx(rng, name, i):
    """The sounds that are not somebody's voice."""
    if name == "hover":
        return wood(1500, 0.04)
    if name == "click":
        return place(0.1, (0, wood(620, 0.09)), (0.012, 0.5 * wood(1240, 0.06)))
    if name == "mark":  # a click on the ground
        return place(0.12, (0, wood(430, 0.1, 1.4)), (0.03, 0.4 * wood(860, 0.06)))
    if name == "pause":
        return place(0.35, (0, 0.8 * bell("A4", 0.3, 0.4)), (0.07, bell("D4", 0.28, 0.4)))
    if name == "console":  # the command line opens
        return place(0.3, (0, wood(900, 0.05)), (0.03, 0.6 * bell("A4", 0.25, 0.6)), (0.085, 0.7 * bell("D5", 0.21, 0.6)))
    if name == "understood":
        return place(0.55, (0, 0.8 * bell("F5", 0.5)), (0.085, bell("C6", 0.46)))
    if name == "not_understood":
        return place(0.5, (0, 0.8 * horn("F4", 0.16, -0.5)), (0.17, horn("D4", 0.32, -2.2)))
    if name == "text":  # a letter arriving in a briefing
        t = seconds(0.03)
        return ring(t, [(1900 + 260 * i, 0.004, 1), (3100 + 340 * i, 0.002, 0.5)]) + 0.35 * rng.normal(0, 1, len(t)) * decay(t, 0.0025)
    if name == "radio":  # static before a voice from far away
        dur = 0.42
        t = seconds(dur)
        hiss = shaped_noise(rng, dur, lambda f, s: bump(f, 1500 + 500 * np.sin(40 * s + i), 0.55))
        chop = 0.45 + 0.55 * (drift(rng, len(t), 60, 1) > -0.3)
        beep = 0.16 * np.sin(2 * np.pi * 1320 * t) * ((t > 0.33) & (t < 0.38))
        return (hiss * band(chop, None, 300) * curve(t, [(0, 0), (0.02, 1), (0.3, 0.7), (dur, 0)])) + beep
    if name == "blink":  # all the lamps of a room go out and on again
        t = seconds(0.02)
        snap = 0.5 * rng.normal(0, 1, len(t)) * decay(t, 0.002)
        return place(0.3, (0, wood(150 + 14 * i, 0.16, 4)), (0.002, snap), (0.17, 0.3 * wood(980 + 90 * i, 0.05)))
    if name == "door":  # steel leaves fall shut, and the latch
        return place(0.7, (0, 0.9 * thump(rng, i)), (0.01, 0.6 * wood(118, 0.3, 6)), (0.13, 0.5 * wood(640, 0.12, 3)), (0.2, 0.3 * wood(900, 0.1, 2)))
    if name == "place":
        return place(0.26, (0, 0.9 * thump(rng, i)), (0.05, 0.6 * wood(310, 0.12, 2)), (0.11, 0.35 * wood(420, 0.1, 2)))
    if name == "built":
        return place(0.95, (0, 0.55 * wood(700, 0.08, 1.5)), (0.13, 0.55 * wood(780, 0.08, 1.5)), (0.26, 0.8 * bell("F4", 0.6)), (0.36, bell("C5", 0.58)))
    if name == "collapse":
        boards = [(0.05 + 0.055 * k + 0.01 * (k % 3), (0.7 - 0.05 * k) * wood(240 + 53 * ((k * 5 + i) % 7), 0.12, 2.5)) for k in range(9)]
        return place(0.95, (0, 0.8 * explosion(rng, i)), *boards)
    if name == "ready":  # a unit steps out
        return place(0.6, (0, 0.8 * bell("D5", 0.4)), (0.11, bell("A5", 0.48)))
    if name == "deliver":  # food in the bowl
        t = seconds(0.06)
        plip = sweep(t, [(0, 520 + 90 * i), (0.06, 1150 + 120 * i)]) * np.hanning(len(t))
        return place(0.25, (0, plip), (0.05, 0.35 * bell(("F5", "A5")[i], 0.2, 0.5)))
    if name == "research":
        return place(1.3, *[(0.09 * k, (0.7 + 0.08 * k) * bell(n, 0.9)) for k, n in enumerate(["D5", "F5", "A5", "C6"])])
    if name == "alarm":
        return place(0.62, *[(at, horn(n, 0.13)) for at, n in ((0, "D5"), (0.14, "F5"), (0.32, "D5"), (0.46, "F5"))])
    if name == "warning":  # time runs out
        return place(0.7, *[(0.2 * k, wood(1150, 0.12, 3)) for k in range(3)])
    if name == "objective":
        return place(1.2, (0, 0.8 * bell("F4")), (0.12, 0.9 * bell("A4")), (0.24, bell("C5")), (0.38, bell("F5", 0.8)))
    if name == "victory":
        lead = [(0, "C5", 0.16), (0.18, "C5", 0.12), (0.33, "F5", 0.3), (0.66, "E5", 0.14), (0.82, "F5", 0.14), (1.0, "A5", 0.95)]
        low = [(0, "F3", 0.3), (0.33, "A3", 0.3), (0.66, "C4", 0.3), (1.0, "F3", 0.95), (1.0, "C4", 0.95), (1.0, "F4", 0.95)]
        bells = [(1.0 + 0.1 * k, 0.7 * bell(n, 1.0)) for k, n in enumerate(["F5", "A5", "C6", "F6"])]
        return place(2.5, *[(a, horn(n, d)) for a, n, d in lead], *[(a, 0.45 * horn(n, d)) for a, n, d in low], *bells)
    if name == "defeat":  # a cat with a muted trumpet
        fall = [(0, "D4", 0.34, -0.5), (0.4, "C#4", 0.34, -0.5), (0.8, "C4", 0.34, -0.5), (1.2, "B3", 1.05, -3.0)]
        wah = [(a, horn(n, d, b) * (0.55 + 0.45 * np.sin(2 * np.pi * 5.5 * seconds(d)) ** 2)) for a, n, d, b in fall]
        return place(2.4, *wah, (1.2, 0.5 * horn("D3", 1.0)), (2.2, 0.8 * wood(300, 0.12, 2)))
    if name == "splash":  # a hull or a drone meets the sea
        dur = 0.6
        t = seconds(dur)
        return shaped_noise(rng, dur, lambda f, s: bump(f, 700 + 1500 * s, 0.8)) * attack(t, 0.02) * decay(t, 0.1)
    return globals()[name](rng, i)


SFX = {
    "hover": 1, "click": 1, "mark": 1, "pause": 1, "console": 1, "understood": 1, "not_understood": 1,
    "text": 3, "radio": 2, "blink": 3, "door": 1, "place": 2, "built": 1, "collapse": 2, "ready": 1, "deliver": 2, "research": 1,
    "alarm": 1, "warning": 1, "objective": 1, "victory": 1, "defeat": 1, "splash": 1,
    "claw": 3, "spit": 2, "splat": 2, "sonic": 2, "thump": 2, "laser": 2, "shot": 2, "explosion": 2,
    "hit": 3, "zap": 2,
    "hairball": 2, "fur_gone": 1, "whistle": 1, "melon": 2, "tag": 1, "bury": 1, "override": 1, "barrage": 2,
}


# ------------------------------------------------------------------ music


class Loop:
    """A piece that ends where it begins: what rings over the end sounds at the
    start, echo included."""

    def __init__(self, length, name):
        self.length = length
        self.x = np.zeros(int(round(length * SR)))
        self.rng = np.random.default_rng(zlib.crc32(name.encode()))

    def add(self, at, x, gain=1.0):
        i = int(round(at * SR)) % len(self.x)
        np.add.at(self.x, (i + np.arange(len(x))) % len(self.x), gain * x)

    def layer(self, other, gain):
        self.x += gain * other.x

    def echo(self, seconds_, wet, dark=3500):
        """A room, as fading dark noise."""
        n = len(self.x)
        t = np.arange(int(seconds_ * 2.2 * SR)) / SR
        room = self.rng.normal(0, 1, len(t)) * decay(t, seconds_ / 5) * attack(t, 0.012)
        spectrum = np.fft.rfft(room, n)
        f = np.fft.rfftfreq(n, 1 / SR)
        spectrum *= 1 / np.sqrt(1 + (f / dark) ** 4) / np.sqrt(1 + (180 / np.maximum(f, 1)) ** 4)
        spectrum /= np.sqrt(np.sum(room**2))
        self.x = self.x + wet * np.fft.irfft(np.fft.rfft(self.x) * spectrum, n)


def human(rng, at, spread=0.008):
    return at + rng.normal(0, spread)


def kalimba(rng, note, soft=1.0):
    t = seconds(1.8)
    f = hz(note)
    x = ring(t, [(f, 0.26, 1), (2 * f, 0.12, 0.16), (3 * f, 0.07, 0.07), (5.42 * f, 0.025, 0.12 * soft), (8.9 * f, 0.01, 0.05 * soft)])
    knock = band(rng.normal(0, 1, int(0.03 * SR)), 300, 1600) * decay(seconds(0.03), 0.004)
    x[: len(knock)] += 0.25 * soft * knock
    return x * attack(t, 0.002) * curve(t, [(0, 1), (1.4, 1), (1.8, 0)])


def pizz(note, short=0.09):
    t = seconds(0.6)
    f = hz(note)
    parts = [(k * f, short / k**0.55, k**-1.3) for k in range(1, 10)]
    return ring(t, parts) * attack(t, 0.003) * curve(t, [(0, 1), (0.45, 1), (0.6, 0)])


def bass(note, length=0.9):
    """Upright bass, with enough second harmonic to be heard on a laptop."""
    t = seconds(length + 0.15)
    f = hz(note)
    x = ring(t, [(f, 0.3, 1), (2 * f, 0.22, 0.7), (3 * f, 0.13, 0.35), (4 * f, 0.08, 0.18), (5 * f, 0.05, 0.08)])
    return x * attack(t, 0.006) * curve(t, [(0, 1), (length * 0.8, 0.8), (length, 0.15), (length + 0.15, 0)])


def pad(rng, note, length, bright=1.0, rise=0.7):
    """Three slightly different strings on one note."""
    t = seconds(length + 1.0)
    f = hz(note)
    x = np.zeros(len(t))
    for cents in (-6, 0.5, 7):
        g = f * 2 ** (cents / 1200) * (1 + 0.0015 * np.sin(2 * np.pi * rng.uniform(3.5, 5) * t + rng.uniform(0, 6)))
        p = 2 * np.pi * np.cumsum(g) / SR + rng.uniform(0, 6)
        x += sum(np.sin(k * p) * k**-1.4 * np.exp(-k * f / (1300 * bright)) for k in range(1, 12) if k * f < 9000)
    return x / 3 * curve(t, [(0, 0), (rise, 1), (length, 0.9), (length + 1.0, 0)])


def reed(note, length, strength=1.0):
    """A clarinet that is nearly asleep."""
    t = seconds(length + 0.08)
    f = hz(note) * (1 + 0.004 * np.sin(2 * np.pi * 4.8 * t) * attack(np.maximum(t - 0.25, 0), 0.4))
    p = 2 * np.pi * np.cumsum(f) / SR
    x = np.sin(p) + 0.05 * np.sin(2 * p) + 0.32 * np.sin(3 * p) + 0.12 * np.sin(5 * p) + 0.05 * np.sin(7 * p)
    return strength * x * curve(t, [(0, 0), (0.05, 0.9), (length * 0.5, 1), (length, 0.6), (length + 0.08, 0)])


def drum(f, length=0.4, knock=0.4):
    t = seconds(length)
    return (sweep(t, [(0, f * 1.7), (0.03, f), (length, f * 0.8)]) * decay(t, length / 4.5) + knock * ring(t, [(f * 3.1, 0.012, 1), (f * 4.7, 0.008, 0.6)])) * attack(t, 0.002)


def shake(rng, length=0.07, low=5000):
    t = seconds(length)
    return band(rng.normal(0, 1, len(t)), low, 11000) * attack(t, length * 0.25) * decay(t, length / 4)


def score(loop, beat, beats_per_bar, bars, play, gain):
    """Play written music: bars parted by |, each `note:beats`, a dot is a rest."""
    for b, bar in enumerate(bars.split("|")):
        at = b * beats_per_bar
        for token in bar.split():
            note, beats = token.split(":")
            if note != ".":
                loop.add(human(loop.rng, at * beat), play(note, float(beats) * beat), gain * loop.rng.uniform(0.85, 1.1))
            at += float(beats)
        assert abs(at - (b + 1) * beats_per_bar) < 1e-6 or not bar.split(), f"bar {b + 1} has {at - b * beats_per_bar} beats"


# Peace and fight walk through the same sixteen bars at the same speed, so the
# game can fade from one to the other in the middle of a phrase.
BEAT = 0.75
CHORDS = [  # bass, then the hand
    ("D2", "D3 A3 C4 E4"), ("D2", "A3 C4 E4 F4"), ("G2", "F3 B3 D4 A4"), ("G2", "F3 B3 D4 G4"),
    ("F2", "E3 A3 C4 G4"), ("F2", "A3 C4 E4 G4"), ("C3", "E3 G3 C4 D4"), ("C3", "G3 C4 D4 E4"),
    ("D2", "D3 A3 C4 E4"), ("C3", "A3 C4 E4 F4"), ("Bb2", "D3 A3 D4 F4"), ("Bb2", "F3 A3 D4 F4"),
    ("G2", "F3 Bb3 D4 A4"), ("C3", "F3 Bb3 D4 G4"), ("A2", "E3 G3 C4 E4"), ("A2", "E3 G3 D4 E4"),
]


def music_calm():
    m = Loop(48, "calm")
    rng = m.rng
    tune = """A4:1.5 C5:.5 D5:2 | .:1 F5:.5 D5:.5 C5:1 A4:1 | G4:3 .:1 | .:2 A4:.5 B4:.5 D5:1
      | C5:1.5 A4:.5 G4:2 | .:1 F4:.5 G4:.5 A4:2 | G4:3 .:1 | .:4
      | A4:1.5 C5:.5 D5:2 | .:1 F5:.5 G5:.5 F5:1 D5:1 | D5:1 C5:.5 A4:2.5 | .:2 F4:.5 G4:.5 A4:1
      | Bb4:1.5 A4:.5 G4:2 | .:1 F4:1 G4:2 | E4:1 G4:.5 A4:2.5 | .:4"""
    score(m, BEAT, 4, tune, lambda n, d: kalimba(rng, n), 0.5)
    for b, (low, hand) in enumerate(CHORDS):
        at = 4 * BEAT * b
        m.add(at, bass(low, 1.4), 0.4)
        if b % 2:
            m.add(at + 3.5 * BEAT, bass(low, 0.35), 0.22)
        notes = hand.split()
        for n in notes:
            m.add(at - 0.25, pad(rng, n, 4 * BEAT - 0.2), 0.055)
        for k, n in ((2, notes[1]), (2.5, notes[2]), (3, notes[3])) if b % 4 != 3 else ((1, notes[2]), (2.5, notes[3])):
            m.add(human(rng, at + k * BEAT), pizz(n, 0.13), 0.12)
        for e in range(8):
            m.add(human(rng, at + (e + 0.08 * (e % 2)) * BEAT / 2), shake(rng), 0.05 if e % 2 else 0.022)
    m.echo(1.6, 0.34)
    return m


def music_fight():
    m = Loop(48, "fight")
    rng = m.rng
    step = BEAT / 4
    for b, (low, hand) in enumerate(CHORDS):
        at = 4 * BEAT * b
        high = low[:-1] + str(int(low[-1]) + 1)
        for s in range(16):  # low strings that do not sit down
            if s in (0, 3, 6, 8, 10, 11, 14):
                m.add(human(rng, at + s * step, 0.004), pizz(high if s in (6, 11) else low, 0.16), 0.5 if s in (0, 8) else 0.34)
        m.add(at, bass(low, 0.6), 0.34)
        for s in (0, 6, 8, 14):
            m.add(human(rng, at + s * step, 0.004), drum(82), 0.62 if s in (0, 8) else 0.4)
        for s in (4, 12):
            m.add(human(rng, at + s * step, 0.004), drum(175, 0.22, 0.9), 0.34)
            m.add(human(rng, at + s * step, 0.004), shake(rng, 0.14, 1800), 0.12)
        if b % 4 == 3:
            for k, s in enumerate((13, 14, 15)):
                m.add(at + s * step, drum(210 - 26 * k, 0.2, 0.8), 0.3 + 0.05 * k)
        for s in range(0, 16):
            m.add(human(rng, at + s * step, 0.004), shake(rng, 0.045), (0.09, 0.03, 0.055, 0.03)[s % 4])
        notes = hand.split()
        for n in notes[1:]:  # short chords, off the beat
            for s, d in ((2.5, 0.12), (6.5, 0.12)) if b % 2 else ((2.5, 0.12),):
                m.add(at + s * BEAT / 2, pad(rng, n, d, 1.8, 0.03)[: int(0.45 * SR)] * curve(seconds(0.45), [(0, 1), (0.15, 0.8), (0.45, 0)]), 0.11)
        for n in notes[:2]:
            m.add(at - 0.1, pad(rng, n, 4 * BEAT - 0.2, 1.4, 0.3), 0.07)
    call = """. :4 | .:4 | .:4 | .:4 | A4:.5 C5:.5 A4:.5 G4:.5 A4:1 .:1 | .:2 F4:.5 G4:.5 A4:1 | G4:.75 A4:.25 G4:.5 E4:.5 D4:1 .:1 | .:4
      | .:4 | .:4 | D5:.5 C5:.5 A4:.5 C5:.5 D5:1 .:1 | .:2 F4:.5 A4:.5 D5:1 | D5:.5 Bb4:.5 A4:.5 G4:.5 A4:1 .:1
      | .:1 G4:.5 A4:.5 Bb4:1 G4:1 | A4:1.5 E4:.5 G4:.5 E4:.5 .:1 | .:4""".replace(". :", ".:")
    score(m, BEAT, 4, call, lambda n, d: horn(n, max(0.12, d * 0.85), 0, 0.75), 0.15)
    m.echo(0.9, 0.2, 3000)
    return m


def music_menu():
    """A waltz for somebody looking into a box."""
    m = Loop(48, "menu")
    rng = m.rng
    beat = 0.5
    a = "F2 A3 C4|A2 C4 F4|Bb2 D4 F4|C3 Bb3 E4|F2 A3 C4|D3 A3 F4|G2 Bb3 D4|C3 G3 E4"
    a2 = "F2 A3 C4|A2 C4 F4|Bb2 D4 F4|B2 D4 F4|C3 A3 F4|D3 F#3 C4|G2 Bb3 E4|F2 A3 C4"
    b = "D3 A3 F4|C#3 G3 E4|C3 A3 F4|B2 F3 D4|Bb2 D4 F4|A2 C4 F4|G2 Bb3 D4|C3 Bb3 E4"
    for bar, chord in enumerate("|".join((a, a2, b, a2)).split("|")):
        low, x, y = chord.split()
        at = bar * 3 * beat
        m.add(at, bass(low, 0.55), 0.42)
        for k in (1, 2):
            if bar % 8 != 7 or k == 1:
                m.add(human(rng, at + k * beat), pizz(x, 0.1), 0.17)
                m.add(human(rng, at + k * beat), pizz(y, 0.1), 0.15)
        m.add(human(rng, at + 2.5 * beat), shake(rng, 0.05), 0.03)
        m.add(human(rng, at + beat), shake(rng, 0.09, 3500), 0.035)
        for n in (x, y):
            m.add(at - 0.2, pad(rng, n, 3 * beat, 0.8, 0.5), 0.035)
    tune_a = "C5:1 D5:.5 C5:.5 A4:1 | F4:2 .:1 | D5:1 F5:.5 D5:.5 Bb4:1 | G4:2 .:1 | A4:.5 Bb4:.5 C5:1 F5:1 | D5:2 A4:1 | Bb4:1 A4:.5 G4:.5 D5:1 | C5:2 .:1"
    tune_a2 = "C5:1 D5:.5 C5:.5 A4:1 | F4:2 .:1 | D5:1 F5:.5 D5:.5 Bb4:1 | B4:1 D5:1 F5:1 | A5:1.5 G5:.5 F5:1 | F#4:1 A4:1 C5:1 | Bb4:1 G4:1 E4:1 | F4:2 .:1"
    tune_b = "A4:1.5 D5:.5 F5:1 | E5:1 C#5:1 A4:1 | D5:1 F5:.5 E5:.5 D5:1 | B4:2 .:1 | D5:1 C5:.5 Bb4:.5 F5:1 | A4:2 C5:1 | Bb4:1 A4:1 G4:1 | C5:1 Bb4:1 G4:1"
    rests = "|".join([".:3"] * 8)
    score(m, beat, 3, "|".join((tune_a, tune_a2, rests, tune_a2)), lambda n, d: kalimba(rng, n), 0.42)
    score(m, beat, 3, "|".join((rests, rests, tune_b, rests)), lambda n, d: reed(n, d * 0.92), 0.13)
    answer = "|".join([".:3", "A5:.5 F5:.5 C5:1 .:1", ".:3", ".:3", ".:3", ".:3", ".:3", "F5:.5 A5:.5 C6:1 .:1"])
    answer_b = "|".join([".:3", ".:1 E5:.5 G5:.5 A5:1", ".:3", ".:1 D5:.5 F5:.5 B5:1", ".:3", ".:3", ".:3", ".:3"])
    score(m, beat, 3, "|".join((rests, answer, answer_b, answer)), lambda n, d: kalimba(rng, n, 0.6), 0.1)
    m.echo(1.1, 0.26)
    return m


def music_strait():
    """Night water: a held fifth, glass now and then, something that listens."""
    length = 60
    m = Loop(length, "strait")
    rng = m.rng
    t = seconds(length)

    def held(f, swells, phase, amp):
        f = round(f * length) / length  # whole turns, so the end meets the start
        lift = 0.5 - 0.5 * np.cos(2 * np.pi * (swells * t / length + phase))
        # Most of it an octave and more above the root: small speakers have no bottom.
        x = sum(a * np.sin(2 * np.pi * k * f * t) for k, a in ((1, 0.5), (2, 0.35 + 0.6 * lift), (3, 0.15 + 0.4 * lift**2), (4, 0.2 * lift**2)))
        m.x += amp * (0.45 + 0.55 * lift) * x

    for f, swells, phase, amp in ((73.4, 4, 0, 0.2), (73.8, 3, 0.4, 0.17), (110.0, 5, 0.2, 0.13), (146.6, 3, 0.7, 0.07), (147.3, 4, 0.1, 0.06), (207.7, 2, 0.5, 0.025)):
        held(f, swells, phase, amp)

    def glass(note, long=3.2):
        s = seconds(long)
        f = hz(note)
        x = ring(s, [(f, 0.6, 1), (f * 1.004, 0.6, 0.7), (2.76 * f, 0.25, 0.22), (5.4 * f, 0.1, 0.08)])
        return x * curve(s, [(0, 0), (0.09, 1), (long * 0.8, 0.8), (long, 0)])

    for at, note, g in ((3, "A5", 1), (4.4, "F5", 0.7), (11, "E5", 0.9), (17.5, "D5", 0.8), (19.0, "Bb5", 0.5), (26, "A5", 0.9),
                        (33.2, "Eb5", 0.7), (34.8, "D5", 0.8), (41, "F5", 0.9), (42.5, "E5", 0.8), (49.5, "C#5", 0.6), (51, "D5", 0.9)):
        m.add(at, glass(note), 0.12 * g)
    for at in (8, 23, 38, 53):  # sonar
        for k in range(4):
            s = seconds(0.9)
            m.add(at + 0.75 * k, ring(s, [(1174.7, 0.1, 1), (1178, 0.1, 0.5)]) * attack(s, 0.004) * curve(s, [(0, 1), (0.6, 1), (0.9, 0)]), 0.07 * 0.45**k)
    for at, note in ((14, "D3"), (29, "C3"), (44, "Bb2"), (57, "A2")):
        m.add(at, pad(rng, note, 6, 0.9, 2.5), 0.08)
    sea = Loop(length, "sea")
    for k in range(10):
        s = seconds(9)
        sea.add(6 * k, band(rng.normal(0, 1, len(s)), 250, 900) * np.hanning(len(s)), rng.uniform(0.5, 1))
    m.layer(sea, 0.055)
    m.echo(2.6, 0.5, 2600)
    return m


MUSIC = {"calm": music_calm, "fight": music_fight, "menu": music_menu, "strait": music_strait}
OVERLAP = 0.6  # Seconds of its own start that a loop file carries on with.
MUSIC_LOUD = 0.032


# ------------------------------------------------------------------ writing files


def heard(x):
    """The sound with each pitch as strong as an ear takes it (A-weighting)."""
    n = len(x) + SR // 10
    f = np.maximum(np.fft.rfftfreq(n, 1 / SR), 1)
    ear = (12194**2 * f**4) / ((f**2 + 20.6**2) * np.sqrt((f**2 + 107.7**2) * (f**2 + 737.9**2)) * (f**2 + 12194**2))
    return np.fft.irfft(np.fft.rfft(x, n) * ear * 1.26, n)


def loudness(x):
    """How loud the loudest twentieth of a second is to an ear, as RMS."""
    y = heard(x)
    w = SR // 20
    power = np.convolve(y**2, np.ones(w) / w, mode="same")
    return np.sqrt(power.max())


def finish(x, loud=0.13, peak=0.8):
    """Same loudness for every effect; how loud each plays is the game's choice."""
    x = band(x, 70)
    n = len(x)
    edge = min(n // 6, int(0.004 * SR))
    x[-edge:] *= np.linspace(1, 0, edge)
    x = x * loud / (loudness(x) + 1e-9)
    top = np.abs(x).max()
    return peak * np.tanh(x / peak) if top > peak * 0.7 else x


def write(name, x, rate_args):
    OUT.mkdir(parents=True, exist_ok=True)
    pcm = (np.clip(x, -1, 1) * 32767).astype("<i2").tobytes()
    target = OUT / f"{name}.mp3"
    subprocess.run(
        ["ffmpeg", "-y", "-loglevel", "error", "-f", "s16le", "-ar", str(SR), "-ac", "1", "-i", "-",
         "-map_metadata", "-1", "-c:a", "libmp3lame", *rate_args, str(target)],
        input=pcm, check=True)
    return target.stat().st_size


def effects():
    """Every (file name, maker) that is not music."""
    for kind, usual in DEFAULT_VARIANTS.items():
        for animal, make in ANIMALS.items():
            for i in range(VARIANTS[kind].get(animal, usual)):
                yield f"{kind}_{animal}_{i + 1}", lambda rng, m=make, k=kind, i=i: m(rng, k, i)
    for who in TALKERS:
        for i, vowel in enumerate("aeiou"):
            yield f"talk_{who}_{i + 1}", lambda rng, w=who, v=vowel: talker(rng, w, v)
    for name, count in SFX.items():
        for i in range(count):
            yield f"{name}_{i + 1}", lambda rng, n=name, i=i: sfx(rng, n, i)


def main(wanted):
    total = count = 0
    asked = lambda name: not wanted or any(name.startswith(w) for w in wanted)
    if not wanted:
        for old in OUT.glob("*.mp3"):
            old.unlink()
    for name, make in effects():
        if asked(name):
            rng = np.random.default_rng(zlib.crc32(name.encode()))
            total += write(name, finish(make(rng)), ["-q:a", "6.5"])
            count += 1
    print(f"{count} effects, {total / 1000:.0f} kB")
    for name, make in MUSIC.items():
        if asked(f"music_{name}"):
            x = make().x
            x = band(x, 45)
            x = x * MUSIC_LOUD / np.sqrt(np.mean(heard(x) ** 2))
            x = np.concatenate([x, x[: int(OVERLAP * SR)]])
            size = write(f"music_{name}", 0.85 * np.tanh(x / 0.85), ["-b:a", "44k", "-abr", "1"])
            total += size
            print(f"music_{name}: {len(x) / SR - OVERLAP:.3f} s, {size / 1000:.0f} kB, peak {np.abs(x).max():.2f}")
    print(f"together {total / 1e6:.2f} MB")


if __name__ == "__main__":
    main(sys.argv[1:])

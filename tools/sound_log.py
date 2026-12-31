#!/usr/bin/env python3
"""Make a recording of a game that was played without a loudspeaker.

    CC_SOUND_LOG=heard.txt CC_SCENARIO_NO_BUILD=1 scripts/run_scenario.sh scenarios/smoke_canyon.ron
    python3 tools/sound_log.py heard.txt heard.wav [heard.png]

Lays the files of assets/audio over each other as the log says: when, how loud,
how fast and on which side. The picture has the spectrogram (0 to 8 kHz), the
level as an ear takes it, and the sounds by name. Needs numpy, Pillow, ffmpeg.
"""

import subprocess
import sys
import wave

import numpy as np
from make_sounds import OUT, SR, heard
from PIL import Image, ImageDraw

LEAD, LENGTH = 0.2, {"music_strait": 60.0}


def load(name, cache={}):
    if name not in cache:
        raw = subprocess.run(["ffmpeg", "-loglevel", "error", "-i", str(OUT / f"{name}.mp3"), "-f", "f32le", "-ac", "1", "-ar", str(SR), "-"],
                             capture_output=True, check=True).stdout
        cache[name] = np.frombuffer(raw, "<f4")
    return cache[name]


def render(lines):
    effects = [l for l in lines if len(l) == 5]
    music = {}
    for l in lines:
        if len(l) == 3:
            music.setdefault(l[1], []).append((float(l[0]), max(0.0, float(l[2]))))
    first = min(float(l[0]) for l in lines)
    length = max(float(l[0]) for l in lines) - first + 2
    n = int(length * SR)
    side = np.zeros((n, 2))
    for at, name, gain, rate, pan in effects:
        x, i = load(name), int((float(at) - first) * SR)
        x = np.interp(np.arange(0, len(x), float(rate)), np.arange(len(x)), x)[: max(0, n - i)] * float(gain)
        angle = (float(pan) + 1) * np.pi / 4
        side[i : i + len(x), 0] += x * np.cos(angle)
        side[i : i + len(x), 1] += x * np.sin(angle)
    under = np.zeros(n)
    t = np.arange(n) / SR
    for name, levels in music.items():
        whole = int(LENGTH.get(name, 48.0) * SR)
        loop = load(name)[int(LEAD * SR) :][:whole]
        at, level = zip(*levels)
        under += np.resize(loop, n) * np.interp(t, np.array(at) - first, level)
    side += under[:, None] * np.sqrt(0.5)
    return side, under, effects, first


def picture(side, under, effects, first, path):
    x, width = side.mean(axis=1), 1500
    img = Image.new("RGB", (width, 560), (12, 16, 24))
    draw = ImageDraw.Draw(img)
    size = 2048
    starts = np.linspace(0, len(x) - size, width).astype(int)
    power = np.abs(np.fft.rfft(np.stack([x[s : s + size] for s in starts]) * np.hanning(size), axis=1))
    db = 20 * np.log10(power[:, (np.linspace(0.5, 0, 270) * (size // 2)).astype(int)].T + 1e-6)
    lit = np.clip((db - db.max() + 70) / 70, 0, 1)
    img.paste(Image.fromarray(np.stack([lit**1.3 * 255, lit**2.2 * 220, lit**0.7 * 150], -1).clip(0, 255).astype("uint8")), (0, 0))
    y = lambda v: 470 - (np.clip(v, -70, 0) + 70) / 70 * 180
    for v in (-60, -40, -20, 0):
        draw.line([(0, y(v)), (width, y(v))], fill=(40, 50, 65))
        draw.text((2, y(v) - 11), str(v), fill=(120, 130, 140))
    summary = []
    for sound, colour in ((side.mean(axis=1), (115, 217, 199)), (under * np.sqrt(0.5), (210, 120, 90))):
        w = SR // 20
        level = 10 * np.log10(np.convolve(heard(sound)[: len(x)] ** 2, np.ones(w) / w, "same")[:: SR // 50] + 1e-12)
        draw.line([(i / len(level) * width, y(v)) for i, v in enumerate(level)], fill=colour)
        summary.append(f"95% {np.percentile(level, 95):.0f}, loudest {level.max():.0f}")
    last = {}
    for at, name, *_ in effects:
        kind = name.rsplit("_", 1)[0]
        lane = {"talk": 0, "text": 0, "radio": 0, "select": 1, "accept": 1, "click": 1, "hover": 1, "mark": 1, "pause": 1}.get(kind.split("_")[0], 2)
        px = (float(at) - first) * SR / len(x) * width
        draw.line([(px, 474), (px, 482 + lane * 24)], fill=(200, 160, 90))
        if px - last.get(lane, -99) > 70:
            draw.text((px + 1, 484 + lane * 24), kind[:12], fill=(230, 200, 140))
            last[lane] = px
    img.save(path)
    return f"level to the ear: all {summary[0]} dB; music {summary[1]} dB"


def main(log, out, sheet=None):
    lines = [l.split() for l in open(log) if l.strip()]
    side, under, effects, first = render(lines)
    peak = np.abs(side).max()
    print(f"{len(side) / SR:.0f} s, {len(effects)} sounds, peak {20 * np.log10(peak):.1f} dB, samples over the top {(np.abs(side) >= 1).sum()}")
    with wave.open(out, "wb") as f:
        f.setparams((2, 2, SR, 0, "NONE", ""))
        f.writeframes((side.clip(-1, 1) * 32767).astype("<i2").tobytes())
    if sheet:
        print(picture(side, under, effects, first, sheet))


if __name__ == "__main__":
    main(*sys.argv[1:])

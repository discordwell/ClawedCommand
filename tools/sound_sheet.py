#!/usr/bin/env python3
"""Look at sounds: a picture with the level curve and spectrogram of each file.

    python3 tools/sound_sheet.py sheet.png assets/audio/select_cat_*.mp3
    python3 tools/sound_sheet.py --wide sheet.png assets/audio/music_calm.mp3

Under each name: length, loudest sample, average level (dB below full scale) and
the pitch at a quarter, half and three quarters of the way. The spectrogram runs
from 0 at the bottom to 8 kHz at the top, with a line at every 2 kHz.
Needs numpy, Pillow and ffmpeg; reads anything ffmpeg does.
"""

import subprocess
import sys

import numpy as np
from PIL import Image, ImageDraw

SR = 32000
TOP = 8000


def load(path):
    raw = subprocess.run(["ffmpeg", "-loglevel", "error", "-i", path, "-f", "f32le", "-ac", "1", "-ar", str(SR), "-"],
                         capture_output=True, check=True).stdout
    return np.frombuffer(raw, "<f4")


def pitch(x):
    """Best repeat length between 60 and 2500 Hz, or None in noise."""
    x = x - x.mean()
    n = 2 * len(x)
    c = np.fft.irfft(np.abs(np.fft.rfft(x, n)) ** 2)[: len(x)]
    if c[0] < 1e-7:
        return None
    c = c / c[0]
    low, high = SR // 2500, min(SR // 60, len(x) - 1)
    best = c[low:high].max()
    if best < 0.35:
        return None
    # The first peak nearly as good as the best one is the pitch, later ones its multiples.
    for lag in range(low, high):
        if c[lag] > 0.9 * best and c[lag] >= c[lag - 1] and c[lag] >= c[lag + 1]:
            return SR / lag
    return None


def picture(path, width, height):
    x = load(path)
    img = Image.new("RGB", (width, height), (12, 16, 24))
    draw = ImageDraw.Draw(img)
    curve_h, text_h = height // 4, 24
    spec_h = height - curve_h - text_h
    size = 512 if len(x) < 4 * SR else 2048
    padded = np.pad(x, size // 2)
    starts = np.linspace(0, len(padded) - size, width).astype(int)
    frames = np.stack([padded[s : s + size] for s in starts]) * np.hanning(size)
    power = np.abs(np.fft.rfft(frames, max(size, 2048), axis=1))
    rows = np.linspace(TOP, 0, spec_h) / (SR / 2) * (power.shape[1] - 1)
    db = 20 * np.log10(power[:, rows.astype(int)].T + 1e-6)
    lit = np.clip((db - db.max() + 65) / 65, 0, 1)
    rgb = np.stack([lit**1.3 * 255, lit**2.2 * 220 + lit * 20, (lit**0.7 * 110 + lit**4 * 100)], axis=-1)
    img.paste(Image.fromarray(np.clip(rgb, 0, 255).astype("uint8")), (0, text_h))
    for k in range(2000, TOP, 2000):
        y = text_h + spec_h - k * spec_h // TOP
        draw.line([(0, y), (6, y)], fill=(120, 200, 190))
    middle = text_h + spec_h + curve_h // 2
    parts = np.array_split(x, width)
    for col, part in enumerate(parts):
        if len(part):
            draw.line([(col, middle - part.max() * curve_h / 2), (col, middle - part.min() * curve_h / 2)], fill=(115, 217, 199))
    draw.line([(0, height - 1), (width, height - 1)], fill=(60, 70, 85))
    rms = 20 * np.log10(np.sqrt(np.mean(x**2)) + 1e-9)
    peak = 20 * np.log10(np.abs(x).max() + 1e-9)
    w = min(1600, len(x) // 3)
    heard = [pitch(x[int(len(x) * q) - w // 2 :][:w]) for q in (0.25, 0.5, 0.75)]
    name = path.rsplit("/", 1)[-1].rsplit(".", 1)[0]
    draw.text((3, 0), name, fill=(255, 255, 255))
    draw.text((3, 11), f"{len(x) / SR:.2f}s {peak:.0f}/{rms:.0f}dB " + " ".join(f"{p:.0f}" if p else "-" for p in heard), fill=(170, 185, 200))
    return img


def main(args):
    wide = "--wide" in args
    args = [a for a in args if a != "--wide"]
    out, files = args[0], args[1:]
    w, h = (1400, 260) if wide else (190, 190)
    columns = 1 if wide else 8
    rows = (len(files) + columns - 1) // columns
    sheet = Image.new("RGB", (columns * (w + 4), rows * (h + 6)))
    for i, path in enumerate(files):
        sheet.paste(picture(path, w, h), (i % columns * (w + 4), i // columns * (h + 6)))
    sheet.save(out)
    print(out, sheet.size)


if __name__ == "__main__":
    main(sys.argv[1:])

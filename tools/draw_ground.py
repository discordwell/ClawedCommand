#!/usr/bin/env python3
"""Draw the small things that stand on the ground, and the resource deposits.

Writes assets/sprites/terrain/scatter.png (a sheet of 8 x 4 cells of 128 px),
the used part of each cell for the code that draws them
(crates/cc_client/src/renderer/ground/scatter_sheet.rs), and
assets/sprites/resources/*.png. Needs rsvg-convert and Pillow.

    tools/draw_ground.py [--svg DIR]     DIR also gets the SVG sources

Flat shapes in three tones, light from the left, no outlines: outlines belong to
units. In a cell the thing stands at (64, 112); 2.5 px of the sheet are one
pixel of the game at normal zoom.
"""
import argparse
import io
import math
import random
import subprocess
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
CELL = 128
COLUMNS, ROWS = 8, 4


def blob(cx, cy, rx, ry, seed, wobble=0.10, points=9):
    """A round shape with an uneven edge."""
    rng = random.Random(seed)
    pts = []
    for i in range(points):
        a = 2 * math.pi * i / points
        r = 1 + rng.uniform(-wobble, wobble)
        pts.append((cx + math.cos(a) * rx * r, cy + math.sin(a) * ry * r))
    d = ""
    for i in range(points):
        p0, p1, p2, p3 = (pts[(i + k) % points] for k in (-1, 0, 1, 2))
        c1 = (p1[0] + (p2[0] - p0[0]) / 6, p1[1] + (p2[1] - p0[1]) / 6)
        c2 = (p2[0] - (p3[0] - p1[0]) / 6, p2[1] - (p3[1] - p1[1]) / 6)
        if i == 0:
            d += f"M{p1[0]:.1f} {p1[1]:.1f}"
        d += f"C{c1[0]:.1f} {c1[1]:.1f} {c2[0]:.1f} {c2[1]:.1f} {p2[0]:.1f} {p2[1]:.1f}"
    return d + "Z"


def path(d, fill, extra=""):
    return f'<path d="{d}" fill="{fill}" {extra}/>'


def shade(cx, cy, rx, ry, opacity=0.26):
    """The soft shade a thing throws, to its right."""
    return (f'<ellipse cx="{cx}" cy="{cy}" rx="{rx}" ry="{ry}" fill="#1d2a2a" '
            f'opacity="{opacity}" filter="url(#soft)"/>')


def round_tree(seed, puffs, tones, trunk=(60, 84, 8, 30)):
    dark, mid, light = tones
    x, y, w, h = trunk
    out = shade(76, 112, 32, 11)
    out += path(f"M{x} {y}h{w}l2 {h}q-6 3 -12 0Z", "#6d5a48")
    out += path(f"M{x + w * .55} {y}h{w * .45}l2 {h}q-2 1.5 -5 1.8Z", "#584739")
    for i, (cx, cy, r) in enumerate(puffs):
        out += path(blob(cx + 2, cy + 4, r, r * .92, seed + i), dark)
    for i, (cx, cy, r) in enumerate(puffs):
        out += path(blob(cx - 1, cy - 1, r * .93, r * .84, seed + 20 + i), mid)
    for i, (cx, cy, r) in enumerate(puffs):
        out += path(blob(cx - r * .28, cy - r * .34, r * .52, r * .40, seed + 40 + i), light)
    return out


def conifer(seed, height, tones, width=27):
    dark, mid, light = tones
    rng = random.Random(seed)
    out = shade(74, 112, 26, 9)
    out += '<path d="M60 96h8l1 17q-5 2 -10 0Z" fill="#5f4f42"/>'
    top = 112 - height
    tiers = 4
    for i in range(tiers):
        k = (tiers - 1 - i) / (tiers - 1)
        cy = 102 - (tiers - 1 - i) * 0 - i * (height - 30) / tiers
        half = width * (1 - 0.72 * i / (tiers - 1)) + rng.uniform(-1, 1)
        peak = max(top, cy - 34)
        out += path(f"M64 {peak}Q{64 - half * .45} {cy - 12} {64 - half} {cy}"
                    f"Q64 {cy + 9} {64 + half} {cy}Q{64 + half * .45} {cy - 12} 64 {peak}Z",
                    mid if k < 1 else mid)
        out += path(f"M64 {peak}Q{64 + half * .10} {cy - 10} {64 + half * .18} {cy + 4.2}"
                    f"Q{64 + half * .7} {cy + 3} {64 + half} {cy}Q{64 + half * .45} {cy - 12} 64 {peak}Z", dark)
        out += path(f"M{64 - half * .16} {cy - 16}Q{64 - half * .5} {cy - 8} {64 - half * .82} {cy - 1}"
                    f"Q{64 - half * .5} {cy - 1} {64 - half * .3} {cy - 4}Z", light)
    return out


def bush(seed, puffs, tones):
    dark, mid, light = tones
    out = shade(72, 111, 28, 8)
    for i, (cx, cy, r) in enumerate(puffs):
        out += path(blob(cx + 1, cy + 3, r, r * .8, seed + i), dark)
    for i, (cx, cy, r) in enumerate(puffs):
        out += path(blob(cx - 1, cy - 1, r * .92, r * .70, seed + 20 + i), mid)
    for i, (cx, cy, r) in enumerate(puffs):
        out += path(blob(cx - r * .3, cy - r * .32, r * .48, r * .30, seed + 40 + i), light)
    return out


def tuft(blades, colour, tip):
    out = ""
    for i, (x, lean, h) in enumerate(blades):
        out += path(f"M{x - 2.4} 112Q{x + lean * .2} {112 - h * .5} {x + lean} {112 - h}"
                    f"Q{x + lean * .5 + 2} {112 - h * .4} {x + 2.4} 112Z", tip if i % 2 else colour)
    return out


def flowers(petal, heart):
    out = tuft([(52, -5, 13), (64, 1, 16), (76, 6, 12)], "#6f8d5b", "#7c9a66")
    for x, y, r in [(46, 98, 4.6), (65, 93, 5.2), (83, 99, 4.4), (57, 106, 3.8)]:
        out += "".join(f'<circle cx="{x + math.cos(a) * r * .62:.1f}" cy="{y + math.sin(a) * r * .5:.1f}" '
                       f'r="{r * .52:.1f}" fill="{petal}"/>' for a in (0.3, 1.55, 2.8, 4.1, 5.3))
        out += f'<circle cx="{x}" cy="{y}" r="{r * .36:.1f}" fill="{heart}"/>'
    return out


def stone(cx, cy, w, h, seed, tones=("#6f727a", "#91949b", "#b0b2b6")):
    dark, mid, light = tones
    out = path(blob(cx + 1, cy + 1.5, w, h, seed, .10, 7), dark)
    out += path(blob(cx - 1, cy - h * .16, w * .9, h * .78, seed, .10, 7), mid)
    out += path(blob(cx - w * .25, cy - h * .42, w * .5, h * .30, seed + 5, .12, 7), light)
    return out


def box(x, y, w, d, h, left, right, top):
    """An upright box seen like the map: (x, y) is its front corner on the ground."""
    lx, ly = x - w, y - w / 2
    rx, ry = x + d, y - d / 2
    bx, by = x - w + d, y - w / 2 - d / 2
    out = path(f"M{x} {y}L{lx} {ly}v{-h}L{x} {y - h}Z", left)
    out += path(f"M{x} {y}L{rx} {ry}v{-h}L{x} {y - h}Z", right)
    out += path(f"M{x} {y - h}L{lx} {ly - h}L{bx} {by - h}L{rx} {ry - h}Z", top)
    return out


def on_left(x, y, w, u, v, uw, vh, fill, extra=""):
    """A rectangle on a box's left face: u along it from the front corner (0..1), v up in px."""
    x0, x1 = x - w * u, x - w * (u + uw)
    y0, y1 = y - w * u / 2 - v, y - w * (u + uw) / 2 - v
    return path(f"M{x0:.1f} {y0:.1f}L{x1:.1f} {y1:.1f}v{-vh}L{x0:.1f} {y0 - vh:.1f}Z", fill, extra)


def rack(x, y, w, d, h, lights, broken=False):
    out = box(x, y, w, d, h, "#59636f", "#434c57", "#7c8791")
    units = int(h // 9)
    for i in range(units):
        v = 4 + i * (h - 6) / units
        out += on_left(x, y, w, .10, v, .80, 5.2, "#3a434d")
        if (i * 7 + int(w)) % 3 < lights:
            out += on_left(x, y, w, .16, v + 1.6, .10, 2.4, "#63d7c4")
            out += on_left(x, y, w, .32, v + 1.6, .07, 2.4, "#63d7c4", 'opacity="0.65"')
    if broken:
        out += path(f"M{x - w} {y - w / 2 - h}l{w * .45} {-w * .05}l{-w * .1} {h * .2}l{-w * .35} {h * .12}Z", "#7c8791")
    return out


def moss(cx, cy, rx, ry, seed):
    return path(blob(cx, cy, rx, ry, seed, .22, 9), "#7f9a68") + path(
        blob(cx - rx * .2, cy - ry * .25, rx * .6, ry * .5, seed + 3, .2, 8), "#93ad78")


def cells():
    leaf = ("#557459", "#6b8d67", "#86a677")
    leaf2 = ("#5d7855", "#769362", "#92ab74")
    leaf3 = ("#4f6f5b", "#64876b", "#7e9f7c")
    pine = ("#41604f", "#557a64", "#729579")
    pine2 = ("#476356", "#5d7e6c", "#7a9a83")
    out = {}
    out[0, 0] = round_tree(1, [(47, 66, 20), (81, 68, 19), (64, 48, 25)], leaf)
    out[1, 0] = round_tree(2, [(50, 60, 24), (78, 72, 18)], leaf2)
    out[2, 0] = round_tree(3, [(64, 74, 23), (62, 50, 21), (66, 32, 14)], leaf3, (60, 88, 8, 26))
    out[3, 0] = conifer(4, 98, pine)
    out[4, 0] = conifer(5, 80, pine2, 24)
    out[5, 0] = bush(6, [(48, 98, 17), (80, 100, 15), (64, 90, 19)], leaf)
    out[6, 0] = bush(7, [(56, 102, 14), (74, 104, 11)], leaf2)
    out[7, 0] = (shade(72, 112, 22, 7) + '<path d="M50 96q14 -7 28 0l3 14q-17 8 -34 0Z" fill="#6d5a48"/>'
                 '<path d="M66 99q8 -1 12 -3l3 14q-6 3 -13 4Z" fill="#584739"/>'
                 '<ellipse cx="64" cy="96" rx="14" ry="6.4" fill="#b39c7c"/>'
                 '<ellipse cx="64" cy="96" rx="8" ry="3.6" fill="none" stroke="#957f63" stroke-width="1.6"/>')

    out[0, 1] = tuft([(52, -7, 17), (59, -3, 23), (66, 2, 25), (73, 6, 19)], "#6f8d5b", "#87a56c")
    out[1, 1] = tuft([(56, -6, 13), (63, 0, 17), (70, 5, 13)], "#74925f", "#89a670")
    out[2, 1] = flowers("#e9e6da", "#d9b95f")
    out[3, 1] = flowers("#dcc27a", "#a98348")
    out[4, 1] = stone(50, 108, 7, 4.4, 11) + stone(70, 111, 9, 5.4, 12) + stone(84, 105, 4.5, 3, 13)
    out[5, 1] = shade(74, 112, 26, 7) + stone(56, 102, 18, 13, 14) + stone(82, 108, 11, 7.5, 15)
    reeds = ""
    for i, (x, lean, h) in enumerate([(48, -9, 44), (55, -4, 58), (62, 1, 50), (69, 5, 62), (76, 10, 46)]):
        reeds += path(f"M{x - 2} 112Q{x} {112 - h * .5} {x + lean} {112 - h}Q{x + lean * .5 + 2.4} {112 - h * .5} {x + 2} 112Z",
                      "#7c945f" if i % 2 else "#698253")
        if i % 2:
            reeds += f'<rect x="{x + lean - 2.6}" y="{112 - h - 8}" width="5.2" height="15" rx="2.6" fill="#7b5c43"/>'
    out[6, 1] = reeds
    lily = ""
    for cx, cy, r in [(48, 104, 13), (76, 110, 11), (72, 95, 8)]:
        lily += (f'<ellipse cx="{cx + 1}" cy="{cy + 1.5}" rx="{r}" ry="{r * .5}" fill="#4d7363"/>'
                 f'<path d="M{cx} {cy}L{cx + r * .95} {cy - r * .18}A{r} {r * .5} 0 1 1 {cx + r * .7} {cy - r * .36}Z" fill="#7ba078"/>')
    out[7, 1] = lily + '<path d="M48 98q-6 -1 -7 -6q5 0 7 3q0 -6 0 -7q4 3 3 7q3 -3 6 -2q-1 5 -9 5Z" fill="#eadfe2"/>'

    out[0, 2] = shade(80, 111, 30, 9) + rack(66, 116, 24, 16, 62, 2) + moss(52, 108, 14, 6, 31)
    out[1, 2] = (shade(78, 111, 36, 10) + box(64, 118, 34, 26, 16, "#a3a49f", "#82837f", "#bcbcb6")
                 + box(56, 106, 18, 14, 22, "#a3a49f", "#82837f", "#bcbcb6")
                 + '<path d="M44 76v-12M52 74v-16M58 78q2 -8 -2 -13" stroke="#7a5b48" stroke-width="2" fill="none"/>'
                 + moss(84, 98, 12, 5, 32))
    out[2, 2] = (shade(74, 112, 40, 10) + box(76, 118, 46, 16, 17, "#59636f", "#434c57", "#7c8791")
                 + "".join(on_left(76, 118, 46, .06 + i * .19, 3, .14, 10, "#3a434d") for i in range(5))
                 + on_left(76, 118, 46, .09, 5, .05, 3, "#63d7c4") + on_left(76, 118, 46, .47, 5, .05, 3, "#63d7c4")
                 + moss(40, 104, 13, 6, 33))
    out[3, 2] = (shade(76, 112, 26, 8) + box(66, 116, 14, 12, 10, "#8d9196", "#6e7277", "#a8acb0")
                 + '<path d="M63 104L60 62" stroke="#6e7277" stroke-width="4.5"/>'
                 '<path d="M34 46A30 30 0 0 0 82 70Z" fill="#c9ccce"/>'
                 '<path d="M34 46A30 30 0 0 0 82 70L74 74A30 30 0 0 1 34 46Z" fill="#989ca1"/>'
                 '<path d="M58 58L74 40" stroke="#7c8186" stroke-width="2.6"/><circle cx="75" cy="39" r="3.6" fill="#d8866a"/>')
    out[4, 2] = (shade(74, 112, 30, 8) + box(60, 116, 20, 20, 20, "#7b7568", "#605b51", "#989182")
                 + on_left(60, 116, 20, .2, 5, .6, 10, "#4d493f")
                 + '<path d="M78 110q14 -8 24 0q-4 8 -16 5q-10 -4 -20 0" stroke="#3f4850" stroke-width="3.4" fill="none"/>')
    out[5, 2] = (shade(76, 112, 24, 8) + '<path d="M48 66l8 -7l7 5l9 -7l8 8v44q-16 8 -32 0Z" fill="#aaaaa4"/>'
                 '<path d="M66 64l6 -7l8 8v44q-7 4 -14 4.6Z" fill="#8a8a85"/>'
                 '<path d="M48 82q16 7 32 0M48 98q16 7 32 0" stroke="#82827d" stroke-width="1.6" fill="none"/>'
                 + moss(54, 108, 13, 5, 34))
    out[6, 2] = (shade(76, 112, 28, 8) + box(70, 116, 34, 7, 32, "#4c5661", "#3a434d", "#75808a")
                 + on_left(70, 116, 34, .08, 6, .84, 22, "#274b52")
                 + path("M44 92l12 6l-4 6l10 6", "none", 'stroke="#63d7c4" stroke-width="2" opacity="0.8"')
                 + moss(80, 110, 10, 4, 35))
    out[7, 2] = (shade(70, 112, 32, 7) + stone(46, 108, 12, 7, 41, ("#777772", "#9a9a94", "#b6b6b0"))
                 + stone(70, 104, 14, 10, 42, ("#777772", "#9a9a94", "#b6b6b0"))
                 + stone(88, 110, 9, 6, 43, ("#777772", "#9a9a94", "#b6b6b0")))

    wet = ("#5d7480", "#7f939a", "#a3b1b3")
    out[0, 3] = stone(54, 104, 14, 8.5, 51, wet) + stone(78, 110, 9, 5.5, 52, wet)
    out[1, 3] = ('<path d="M30 108q30 -12 62 -4q5 3 0 7q-30 2 -60 4q-7 -3 -2 -7Z" fill="#8d7a63"/>'
                 '<path d="M32 113q30 -4 62 -4q-1 2 -2 2q-30 2 -60 4Z" fill="#6f5f4d"/>'
                 '<path d="M62 102l8 -14l5 1l-6 14Z" fill="#8d7a63"/>')
    out[2, 3] = (shade(74, 112, 22, 7) + '<path d="M58 112q4 -30 -2 -48l-14 -16l3 -2l13 12l2 -26l4 0l0 30l14 -16l3 3l-14 20q0 24 5 43Z" fill="#7a6a59"/>'
                 '<path d="M66 60l14 -14l3 3l-14 20q0 24 5 43l-8 1q-3 -28 0 -53Z" fill="#62554a"/>')
    out[3, 3] = "".join(f'<path d="M{x - 2.4} 112l1 {-h}h3l1 {h}Z" fill="#e2dac8"/>'
                        f'<path d="M{x - r} {112 - h}q{r} {-r * 1.5} {2 * r} 0q{-r} {r * .5} {-2 * r} 0Z" fill="#b9786a"/>'
                        for x, h, r in [(54, 12, 8), (67, 17, 10), (79, 9, 6.5)])
    return out


def svg(body, w=CELL, h=CELL, scale=1):
    return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{w * scale}" height="{h * scale}" viewBox="0 0 {w} {h}">'
            '<defs><filter id="soft" color-interpolation-filters="sRGB" x="-30%" y="-60%" width="160%" height="220%">'
            '<feGaussianBlur stdDeviation="2.6"/></filter></defs>' + body + "</svg>")


def render(source):
    png = subprocess.run(["rsvg-convert", "--format=png"], input=source.encode(), capture_output=True, check=True)
    return Image.open(io.BytesIO(png.stdout)).convert("RGBA")


def ring(rx, ry, colour, width=5, opacity=0.9):
    """The pale ring that marks a thing one can use."""
    return (f'<ellipse cx="80" cy="88" rx="{rx}" ry="{ry}" fill="none" stroke="{colour}" '
            f'stroke-width="{width}" opacity="{opacity}"/>')


def fish(x, y, s, flip=1):
    return (f'<g transform="translate({x} {y}) scale({s * flip} {s})">'
            '<path d="M-20 2q8 -13 24 -8q8 3 12 8q-5 7 -13 8q-14 2 -23 -8Z" fill="#f0a35c"/>'
            '<path d="M-19 2l-12 -9q1 9 0 16Z" fill="#e0874a"/>'
            '<path d="M-12 5q12 8 26 -1q-6 7 -13 6q-9 1 -13 -5Z" fill="#f7d3a4"/>'
            '<circle cx="8" cy="-1" r="2" fill="#2c3440"/></g>')


def deposits():
    """160 px pictures; the thing stands around (80, 88), the middle of its tile."""
    rim = "".join(stone(80 + math.cos(a) * 60, 88 + math.sin(a) * 30, 9 + (i % 3) * 2, 6 + (i % 2) * 2, 60 + i,
                        ("#7d8087", "#a3a6ab", "#c3c5c7"))
                  for i, a in sorted(((i, 2 * math.pi * i / 15 + .1) for i in range(15)), key=lambda t: math.sin(t[1])))
    pond = ('<ellipse cx="80" cy="90" rx="62" ry="32" fill="#3f6f86"/>'
            '<ellipse cx="80" cy="87" rx="58" ry="28" fill="#5fa3b8"/>'
            '<ellipse cx="66" cy="82" rx="34" ry="13" fill="#83c0cb" opacity="0.75"/>' + rim
            + '<ellipse cx="56" cy="94" rx="17" ry="6" fill="none" stroke="#c9e6e6" stroke-width="2.4"/>'
            '<ellipse cx="104" cy="96" rx="13" ry="5" fill="none" stroke="#c9e6e6" stroke-width="2.4"/>'
            + fish(60, 66, 1.05, 1) + fish(108, 76, .8, -1))
    berries = "".join(f'<circle cx="{x}" cy="{y}" r="6.2" fill="#a8324a"/><circle cx="{x - 1.6}" cy="{y - 1.8}" r="3.6" fill="#dd5a68"/>'
                      f'<circle cx="{x - 2.4}" cy="{y - 2.8}" r="1.5" fill="#f6b6b2"/>'
                      for x, y in [(44, 74), (60, 58), (56, 88), (78, 70), (84, 50), (98, 84), (104, 62), (78, 94), (118, 80), (36, 90)])
    leaf = ("#456b4c", "#5f8a58", "#83ab6b")
    berry = shade(94, 104, 54, 16, .34)
    puffs = [(48, 84, 26), (110, 84, 25), (64, 66, 26), (96, 64, 26), (80, 92, 28)]
    for tone, dx, dy, k in [(leaf[0], 2, 5, 1), (leaf[1], -1, -1, .93)]:
        berry += "".join(path(blob(cx + dx, cy + dy, r * k, r * k * .86, 70 + i), tone) for i, (cx, cy, r) in enumerate(puffs))
    berry += "".join(path(blob(cx - r * .3, cy - r * .36, r * .45, r * .3, 80 + i), leaf[2]) for i, (cx, cy, r) in enumerate(puffs[:4]))
    gpu = shade(96, 106, 56, 17, .34)
    for x, y, w, d, h in [(74, 86, 30, 24, 44), (112, 100, 30, 22, 30), (66, 114, 34, 26, 26)]:
        gpu += box(x, y, w, d, h, "#5a6f6b", "#40534f", "#7f9791")
        gpu += on_left(x, y, w, .12, 5, .76, h - 11, "#2c3a38")
        for i in range(int(h // 11)):
            gpu += on_left(x, y, w, .20, 8 + i * 10, .26, 4.4, "#8cf0a0") + on_left(x, y, w, .56, 8 + i * 10, .16, 4.4, "#58c67c")
        gpu += path(f"M{x - w * .2} {y - h - w * .30}l{d * .55} {-d * .28 + 1}l{-w * .34} {-w * .17}l{-d * .55} {d * .28 - 1}Z", "#8cf0a0")
    mine = shade(98, 106, 56, 17, .34)
    mine += path("M24 100L42 58L62 40L92 34L120 52L138 98Q80 126 24 100Z", "#8b7355")
    mine += path("M92 34L120 52L138 98Q112 112 84 113L88 70Z", "#6d5943")
    mine += path("M42 58L62 40L92 34L82 52L60 60Z", "#ab9068")
    mine += path("M52 108V80Q54 62 72 62T92 80V112Q72 114 52 108Z", "#2b2622")
    mine += path("M48 109V78Q50 56 72 56T96 78V112L90 112V80Q88 64 72 64T56 80V110Z", "#c79a55")
    for x, y, r in [(112, 104, 9), (126, 96, 7.5), (100, 110, 7.5), (40, 106, 8)]:
        mine += (f'<ellipse cx="{x}" cy="{y + 2}" rx="{r}" ry="{r * .8}" fill="#a87a22"/>'
                 f'<ellipse cx="{x}" cy="{y - 1}" rx="{r}" ry="{r * .78}" fill="#f2c94c"/>'
                 f'<ellipse cx="{x}" cy="{y - 1}" rx="{r * .55}" ry="{r * .4}" fill="#d7a531"/>')
    return {
        "fish_pond": pond,
        "berry_bush": berry + berries,
        "gpu_deposit": gpu,
        "monkey_mine": mine,
    }


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--svg", type=Path)
    args = parser.parse_args()
    sheet = Image.new("RGBA", (CELL * COLUMNS, CELL * ROWS))
    sources = {}
    used = {}
    for (column, row), body in cells().items():
        source = svg(body)
        sources[f"scatter_{row}_{column}"] = source
        picture = render(source)
        sheet.paste(picture, (column * CELL, row * CELL))
        # Two pixels more on each side, for the blurred copies used far away.
        left, top, right, bottom = picture.getchannel("A").point(lambda a: 255 if a > 4 else 0).getbbox()
        used[column, row] = (max(left - 2, 0), max(top - 2, 0), min(right + 2, CELL), min(bottom + 2, CELL))
    sheet.save(ROOT / "assets/sprites/terrain/scatter.png", optimize=True)
    table = "".join(
        "    [" + ", ".join(str(used.get((column, row), (0, 0, 0, 0))) for column in range(COLUMNS)) + "],\n"
        for row in range(ROWS))
    (ROOT / "crates/cc_client/src/renderer/ground/scatter_sheet.rs").write_text(
        "// Written by tools/draw_ground.py.\n\n"
        "/// The used part of every cell of the sheet, by row and column: left, top, right\n"
        "/// and bottom in pixels of the cell.\n"
        "#[rustfmt::skip]\n"
        f"pub const USED: [[(u8, u8, u8, u8); {COLUMNS}]; {ROWS}] = [\n{table}];\n\n"
        "/// Width and height of a cell in pixels.\n"
        f"pub const CELL_PIXELS: f32 = {CELL}.0;\n")
    for name, body in deposits().items():
        source = svg(body, 160, 160)
        sources[name] = source
        render(source).save(ROOT / f"assets/sprites/resources/{name}.png", optimize=True)
    if args.svg:
        args.svg.mkdir(parents=True, exist_ok=True)
        for name, source in sources.items():
            (args.svg / f"{name}.svg").write_text(source)


if __name__ == "__main__":
    main()

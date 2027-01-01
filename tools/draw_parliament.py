#!/usr/bin/env python3
"""Draw what stands in the Rex's private chamber, from simple 3D shapes.

    python3 tools/draw_parliament.py [name ...]   # assets/sprites/parliament/*.png

Same shapes, view and scale as tools/draw_dream_props.py (scenes draw them at
`scale: 0.5`): dark wood, grey stone, and violet light from Gemineye.
"""
import math
import pathlib
import random
import sys
import zlib

from draw_dream_props import Prop

OUT = pathlib.Path(__file__).resolve().parent.parent / "assets/sprites/parliament"
STONE, STONE_DK, STONE_LT = (108, 104, 122), (74, 70, 88), (140, 136, 154)
WOOD, WOOD_DK = (96, 66, 58), (62, 44, 44)
VIOLET, GLOW, PALE = (122, 74, 200), (178, 120, 255), (232, 214, 255)
PARCH, PARCH_DK = (214, 196, 156), (176, 154, 112)
RED, IRON, BRASS, INKY = (206, 52, 44), (58, 56, 72), (196, 148, 62), (44, 38, 58)


def sign(p, x, y, z, s, kind, color=GLOW):
    """A zodiac sign painted on a front that looks along +v."""
    at = lambda a, b: (x + a * s, y, z + b * s)
    strokes = {
        0: [((-1, 1), (0, 0)), ((1, 1), (0, 0)), ((0, 0), (0, -1))],
        1: [((-1, .6), (1, .6)), ((-1, -.6), (1, -.6)), ((-.5, .6), (-.5, -.6)), ((.5, .6), (.5, -.6))],
        2: [((-1, .5), (-.4, 0)), ((-.4, 0), (.2, .5)), ((.2, .5), (1, 0)), ((-1, -.3), (-.4, -.8)), ((-.4, -.8), (.2, -.3)), ((.2, -.3), (1, -.8))],
        3: [((-1, -1), (1, 1)), ((.2, 1), (1, 1)), ((1, .2), (1, 1)), ((-.6, .1), (.1, -.6))],
        4: [((-1, 0), (1, 0)), ((-1, -.6), (1, -.6)), ((-.5, 0), (-.3, .7)), ((-.3, .7), (.3, .7)), ((.3, .7), (.5, 0))],
        5: [((-.8, 1), (-.8, -.7)), ((-.8, .6), (0, .9)), ((0, .9), (0, -.7)), ((0, .6), (.8, .9)), ((.8, .9), (.8, -1)), ((.8, -1), (1.3, -.6))],
    }[kind % 6]
    for a, b in strokes:
        p.line(at(*a), at(*b), color, 2.6)


def array():
    """Gemineye: three racks as high as two crows, painted over with signs."""
    p = Prop()
    p.box((-2.1, -0.7, 0), (4.2, 1.7, 0.25), STONE_DK)
    for i, x in enumerate((-1.95, -0.6, 0.75)):
        h = (2.5, 3.1, 2.5)[i]
        p.box((x, -0.55, 0.25), (1.2, 1.1, h), IRON)
        y = 0.56
        for k in range(5):
            z = 0.45 + k * (h - 0.5) / 5
            p.poly([(x + .1, y, z), (x + 1.1, y, z), (x + 1.1, y, z + .3), (x + .1, y, z + .3)], INKY, lit=(0, 1, 0))
            for j in range(4):
                c = GLOW if (i * 7 + k * 3 + j) % 3 else PALE
                p.poly([(x + .18 + j * .1, y + .01, z + .1), (x + .25 + j * .1, y + .01, z + .1),
                        (x + .25 + j * .1, y + .01, z + .2), (x + .18 + j * .1, y + .01, z + .2)], c, ink=None)
            sign(p, x + .85, y + .02, z + .15, .13, i + k)
        p.box((x + 0.15, -0.3, h + 0.25), (0.9, 0.6, 0.12), STONE_DK)
    # The eye over the middle one.
    p.disc((0, 0.58, 3.02), (1, 0, 0), (0, 0, 1), 0.42, INKY)
    p.disc((0, 0.59, 3.02), (1, 0, 0), (0, 0, 1), 0.33, VIOLET, ink=None)
    p.disc((0, 0.60, 3.02), (1, 0, 0), (0, 0, 1), 0.19, GLOW, ink=None)
    p.disc((0, 0.61, 3.02), (1, 0, 0), (0, 0, 1), 0.08, PALE, ink=None)
    for x in (-1.6, 1.5):
        p.line((x, 0.6, 0.3), (x * 1.25, 1.5, 0.02), VIOLET, 4)
    return p


def star_table():
    p = Prop()
    p.cyl((0, 0, 0), 0.38, 0.62, STONE_DK)
    p.cyl((0, 0, 0.62), 1.15, 0.14, WOOD)
    p.disc((0, 0, 0.77), (1, 0, 0), (0, 1, 0), 1.0, (38, 30, 66), lit=(0, 0, 1))
    pts = [(-.6, -.3), (-.2, -.6), (.25, -.35), (.1, .1), (.55, .35), (-.15, .55), (-.55, .3)]
    for (a, b), (c, d) in zip(pts, pts[1:]):
        p.line((a, b, .78), (c, d, .78), VIOLET, 2.4)
    for a, b in pts:
        p.disc((a, b, .79), (1, 0, 0), (0, 1, 0), 0.07, PALE, ink=None)
    for a, b, c in ((-.8, .1, RED), (.75, -.2, BRASS), (.3, .75, STONE_LT)):
        p.cyl((a, b, .77), 0.06, 0.2, c)
    return p


def perch():
    """Where he sits: a stone that many claws have worn."""
    p = Prop()
    p.cyl((0, 0, 0), 0.72, 0.16, STONE_DK)
    p.cyl((0, 0, 0.16), 0.5, 0.34, STONE)
    p.cyl((0, 0, 0.5), 0.62, 0.12, STONE_LT)
    for a in (.4, 1.3, 2.4):
        p.line((math.cos(a) * .2, math.sin(a) * .2, .63), (math.cos(a) * .5, math.sin(a) * .5, .63), STONE_DK, 2.4)
    return p


def frame(p, x, z, w, h, paint):
    y = 0.02
    p.box((x - w / 2 - .06, -0.03, z - .06), (w + .12, 0.05, h + .12), WOOD)
    p.poly([(x - w / 2, y, z), (x + w / 2, y, z), (x + w / 2, y, z + h), (x - w / 2, y, z + h)], PARCH, lit=(0, 1, 0))
    c = (x, y + .01, z + h * .42)
    p.disc((c[0], c[1], z + h * .55), (1, 0, 0), (0, 0, 1), w * .25, paint, ink=None)
    p.poly([(x - w * .34, y + .01, z + .03), (x + w * .34, y + .01, z + .03), (x + w * .2, y + .01, z + h * .38), (x - w * .2, y + .01, z + h * .38)], paint, ink=None)
    for s in (-1, 1):
        p.poly([(x + s * w * .24, y + .02, z + h * .68), (x + s * w * .08, y + .02, z + h * .74), (x + s * w * .2, y + .02, z + h * .9)], paint, ink=None)


def rail(p):
    for x in (-1.6, 1.55):
        p.box((x, -0.12, 0), (0.08, 0.1, 2.5), WOOD_DK)
    p.box((-1.75, -0.12, 2.5), (3.5, 0.08, 0.09), BRASS)


def curtain():
    p = Prop()
    rail(p)
    n = 9
    for i in range(n):
        x0, x1 = -1.5 + 3.0 * i / n, -1.5 + 3.0 * (i + 1) / n
        bulge = 0.14 if i % 2 else 0.0
        fill = (104, 42, 84) if i % 2 else (80, 30, 68)
        p.poly([(x0, bulge, .06), (x1, .14 - bulge, .06), (x1, .14 - bulge, 2.5), (x0, bulge, 2.5)], fill, lit=(0, 1, 0.2))
    return p


def portraits():
    """Everybody who matters, drawn by the Rex himself; the otter in the middle."""
    p = Prop()
    rail(p)
    p.box((-1.5, -0.1, .5), (3.0, 0.06, 1.95), STONE_DK)
    for x, z, c in ((-1.1, 1.62, (190, 120, 60)), (-1.1, .68, (96, 92, 100)), (1.1, 1.62, (88, 74, 130)), (1.1, .68, (110, 130, 80)),
                    (-.02, 1.9, (150, 140, 150))):
        frame(p, x, z, .62, .62 if z < 1.8 else .44, c)
    frame(p, -.02, .68, .86, .96, (126, 74, 44))
    for r in (.56, .6):
        for i in range(26):
            a, b = 2 * math.pi * i / 26, 2 * math.pi * (i + 1) / 26
            p.line((-.02 + r * math.cos(a), .06, 1.16 + r * math.sin(a)), (-.02 + r * math.cos(b), .06, 1.16 + r * math.sin(b)), RED, 2.6)
    for x in (-1.52, 1.4):
        p.poly([(x, .05, .06), (x + .18, .1, .06), (x + .14, .1, 2.5), (x, .05, 2.5)], (104, 42, 84), lit=(0, 1, 0.2))
    return p


def charts(seed):
    """Reports and star charts pinned up, joined with red thread."""
    def draw():
        p = Prop()
        r = random.Random(seed)
        p.box((-1.15, -0.08, .55), (2.3, 0.07, 1.7), WOOD_DK)
        spots = []
        for i in range(8):
            x, z = -1.0 + (i % 4) * .52 + r.uniform(-.05, .05), .68 + (i // 4) * .78 + r.uniform(-.05, .08)
            w, h = r.uniform(.32, .46), r.uniform(.4, .62)
            dark = i % 3 == seed % 3
            p.poly([(x, 0, z), (x + w, 0, z + .03), (x + w - .02, 0, z + h), (x - .02, 0, z + h - .02)], (38, 30, 66) if dark else PARCH, lit=(0, 1, 0))
            for k in range(3):
                p.line((x + .06, .01, z + h * (.3 + .2 * k)), (x + w - .08, .01, z + h * (.3 + .2 * k)), GLOW if dark else PARCH_DK, 1.8)
            spots.append((x + w / 2, .02, z + h - .05))
        for a, b in zip(spots, spots[2:]):
            p.line(a, b, RED, 1.8)
        for s in spots:
            p.disc(s, (1, 0, 0), (0, 0, 1), .035, RED, ink=None)
        return p
    return draw


def door():
    """The way out: an arch in the wall on the left, with the evening in it."""
    p = Prop()
    p.box((-0.3, -1.15, 0), (0.5, 0.45, 2.3), STONE)
    p.poly([(-.1, -.7, 0), (-.1, .7, 0), (-.1, .7, 2.2), (-.1, .35, 2.6), (-.1, -.35, 2.6), (-.1, -.7, 2.2)], (150, 96, 120), lit=(1, 0, 0))
    p.poly([(-.09, -.7, 0), (-.09, .7, 0), (-.09, .7, .9), (-.09, -.7, 1.2)], (74, 56, 96), ink=None, lit=(1, 0, 0))
    p.disc((-.08, .2, 1.75), (0, 1, 0), (0, 0, 1), .2, (250, 220, 190), ink=None)
    p.box((-0.3, 0.7, 0), (0.5, 0.45, 2.3), STONE)
    p.box((-0.34, -1.25, 2.3), (0.58, 2.5, 0.4), STONE_LT)
    sign(p, .1, .0, 2.5, .0, 0)
    return p


def candles():
    p = Prop()
    p.cyl((0, 0, 0), .34, .5, STONE_DK)
    for x, y, h in ((-.14, -.1, .34), (.14, -.05, .24), (0, .15, .16)):
        p.cyl((x, y, .5), .075, h, PARCH)
        p.disc((x, y, .5 + h + .1), (1, -1, 0), (0, 0, 1), .07, (255, 190, 80), ink=None)
        p.disc((x, y, .5 + h + .09), (1, -1, 0), (0, 0, 1), .03, (255, 246, 210), ink=None)
    return p


def roost():
    """A carved column, thick enough for somebody small to stand behind."""
    p = Prop()
    p.cyl((0, 0, 0), .62, .2, STONE_DK)
    p.cyl((0, 0, .2), .44, 2.3, STONE)
    for z in (.7, 1.3, 1.9):
        p.cyl((0, 0, z), .48, .1, STONE_LT)
    p.cyl((0, 0, 2.5), .66, .22, STONE_LT)
    for a, b in ((-.5, .3), (.1, .55), (.45, -.2)):
        p.line((a * .4, b * .4, 2.78), (a * 1.6, b * 1.6, 2.86), WOOD, 6)
    return p


def reports():
    p = Prop()
    r = random.Random(3)
    for i in range(9):
        x, y, z = r.uniform(-.5, .2), r.uniform(-.5, .2), .05 * i
        a = r.uniform(-.3, .3)
        c, s = math.cos(a), math.sin(a)
        p.box((x, y, z), (.62, .46, .05), PARCH if i % 3 else PARCH_DK, axes=((c, s, 0), (-s, c, 0), (0, 0, 1)))
    p.cyl((.55, .5, 0), .12, .5, IRON, axis=(0, 1, 0.1))
    return p


PROPS = {"array": array, "star_table": star_table, "perch": perch, "curtain": curtain, "portraits": portraits,
         "charts": charts(1), "charts_2": charts(5), "door": door, "candles": candles, "roost": roost, "reports": reports}


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for name in sys.argv[1:] or PROPS:
        PROPS[name]().render(seed=zlib.crc32(name.encode())).save(OUT / f"{name}.png", optimize=True)
        print(f"assets/sprites/parliament/{name}.png")


if __name__ == "__main__":
    main()

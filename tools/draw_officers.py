#!/usr/bin/env python3
"""Kell Fisher and Rex Harmon in pieces, from the front and from behind.

    python3 tools/draw_officers.py            write the pieces, the backs and the rigs
    python3 tools/draw_officers.py --sheet F  and everything on one sheet to look at

Both were painted once, standing (assets/sprites/heroes/*_idle.png). To walk like
people they need legs with knees and arms that swing free of the shirt, so this
cuts the picture up along its own dark lines and paints what a piece covered. The
pictures from behind are made from the same ones: arms, legs and outline stay, the
back of the shirt and of the head are painted over them. `_aside` is the back with
the head turned to who walks beside them in the office: for Kell at his near side,
so one sees his face; for Rex at the far side. After it run
`cargo run -p cc_puppet --features tool -- bake`.

All places here are pixels of the 128 by 128 picture as it looks to the RIGHT.
"""

import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw, ImageOps

ROOT = Path(__file__).resolve().parent.parent
HEROES = ROOT / "assets/sprites/heroes"
CAST = ROOT / "assets/puppets/cast"
INK = (10, 8, 5)
FINE = 8


def picture(name, turned):
    img = Image.open(HEROES / f"{name}.png").convert("RGBA")
    return np.array(ImageOps.mirror(img) if turned else img).astype(float)


def inside(polygon):
    """How much of each pixel lies in a polygon, 0 to 1."""
    big = Image.new("L", (128 * FINE, 128 * FINE), 0)
    ImageDraw.Draw(big).polygon([(x * FINE, y * FINE) for x, y in polygon], fill=255)
    return np.array(big.resize((128, 128), Image.BOX)).astype(float) / 255


def near(mask, far):
    """Pixels within `far` of the mask."""
    out = np.zeros_like(mask)
    reach = int(np.ceil(far))
    for dy in range(-reach, reach + 1):
        for dx in range(-reach, reach + 1):
            if dx * dx + dy * dy <= far * far:
                out |= np.roll(np.roll(mask, dy, 0), dx, 1)
    return out


def spread(img, known, wanted):
    """Colours of the nearest known pixels, with a little of their own unrest."""
    ys, xs = np.nonzero(known)
    for y, x in zip(*np.nonzero(wanted)):
        d = (ys - y) ** 2 * 0.6 + (xs - x) ** 2
        best = np.argpartition(d, min(4, len(d) - 1))[:4]
        img[y, x, :3] = img[ys[best], xs[best], :3].mean(0)
        img[y, x, 3] = 255


def rubbed(img, polygons):
    """Without what is painted but is not the figure: its shadow."""
    for polygon in polygons:
        img[..., 3] *= 1 - inside(polygon)
    return img


class Piece:
    def __init__(self, part, own, along, full=None, soft=(), on=None, behind=False):
        """`own`: what of the picture is this piece. `full`: how far it goes on under
        others. `soft`: boxes where its hidden edge gets no ink, since another piece
        always lies there."""
        self.part, self.own, self.along = part, own, along
        self.full, self.soft, self.on, self.behind = full, soft, on, behind


def cut(img, pieces, trunk):
    """Every piece by itself, the trunk last. A pixel belongs to the last piece that
    holds it; the trunk has the rest."""
    solid = img[..., 3] > 100
    owner = np.full((128, 128), -1)
    for i, p in enumerate(pieces):
        if p.behind:
            owner[inside(p.own) >= 0.5] = i
    owner[(inside(trunk.own) >= 0.5)] = -1
    for i, p in enumerate(pieces):
        if not p.behind:
            owner[inside(p.own) >= 0.5] = i
    # Crumbs of a rim go with the piece they lie beside.
    crumbs = (owner == -1) & (img[..., 3] > 0) & ~near(inside(trunk.full) >= 0.5, 1.5)
    for far in (1, 2, 3, 5):
        for i, p in enumerate(pieces):
            beside = crumbs & near((owner == i) & solid, far)
            owner[beside] = i
            crumbs &= ~beside
    owner[crumbs] = -2
    out = []
    for i, p in [*enumerate(pieces), (-1, trunk)]:
        mine = owner == i
        piece = np.zeros_like(img)
        piece[mine] = img[mine]
        for _ in range(3):
            # Single threads of ink at the end of a cut.
            there = (piece[..., 3] > 60).astype(int)
            beside = sum(np.roll(np.roll(there, dy, 0), dx, 1) for dy in (-1, 0, 1) for dx in (-1, 0, 1))
            piece[beside <= 3] = 0
        if p.full is None:
            out.append(piece)
            continue
        whole = inside(p.full) >= 0.5
        hidden = whole & ~(mine & solid)
        bright = piece[..., :3].sum(-1) > 130
        known = mine & solid & bright
        if hidden.any() and known.any():
            spread(piece, known, hidden)
            # Its edge under the others has ink as well.
            edge = hidden & near(~(whole | (mine & solid)), 1.3)
            for x0, y0, x1, y1 in p.soft:
                edge[y0:y1, x0:x1] = False
            piece[edge, :3] = INK
        out.append(piece)
    return out


# ------------------------------------------------------------------ painting


class Brush:
    """Shapes painted large and then made small, over a picture."""

    def __init__(self, img):
        self.img = img

    def lay(self, draw):
        big = Image.new("RGBA", (128 * FINE, 128 * FINE), (0, 0, 0, 0))
        draw(ImageDraw.Draw(big))
        a = np.array(big).astype(float).reshape(128, FINE, 128, FINE, 4)
        much = a[..., 3:4]
        color = (a[..., :3] * much).sum((1, 3)) / np.maximum(much.sum((1, 3)), 1)
        much = much.mean((1, 3)) / 255
        under = self.img[..., 3:4] / 255
        whole = much + under * (1 - much)
        self.img[..., :3] = (color * much + self.img[..., :3] * under * (1 - much)) / np.maximum(whole, 1e-6)
        self.img[..., 3:4] = whole * 255

    def shape(self, points, fill, ink=1.5, closed=True):
        points = [(x * FINE, y * FINE) for x, y in smooth(points)] if closed else [(x * FINE, y * FINE) for x, y in points]
        def draw(d):
            if ink:
                d.line([*points, points[0], points[1]], fill=(*INK, 255), width=int(ink * 2 * FINE), joint="curve")
            d.polygon(points, fill=(*fill, 255))
        self.lay(draw)

    def line(self, points, color, width=1.0):
        points = [(x * FINE, y * FINE) for x, y in points]
        self.lay(lambda d: d.line(points, fill=(*color, 255), width=int(width * FINE), joint="curve"))

    def only_on(self, mask, before):
        """Keep what was painted on these pixels alone."""
        self.img[~mask] = before[~mask]


def smooth(points, rounds=2):
    """Cut the corners off, twice."""
    for _ in range(rounds):
        nxt = points[1:] + points[:1]
        points = [q for (ax, ay), (bx, by) in zip(points, nxt) for q in
                  ((ax * 0.8 + bx * 0.2, ay * 0.8 + by * 0.2), (ax * 0.2 + bx * 0.8, ay * 0.2 + by * 0.8))]
    return points


# ---------------------------------------------------------------------- Kell

KELL = {
    "shirt": (164, 141, 69), "shade": (118, 101, 46), "fold": (82, 70, 31),
    "pants": (96, 85, 34), "dark": (52, 47, 18),
    "skin": (252, 174, 112), "blush": (212, 110, 66),
    "hair": (60, 53, 52), "grey": (98, 92, 88), "shoe": (16, 18, 26), "glint": (78, 78, 84),
}


def kell_front():
    img = picture("kell_fisher_idle", True)
    pieces = [
        Piece("LegFar", [(62, 69), (77, 69), (76, 96), (86, 100), (86, 110), (60, 108), (60.5, 88), (62, 84), (65, 78)],
              [(69, 69), (69.5, 87), (68, 100), (78, 105)],
              full=[(60, 68), (76, 68), (75.5, 82), (74, 98), (62, 98), (61, 84)], soft=[(56, 60, 80, 76)], behind=True),
        Piece("LegNear", [(46, 69), (68, 69), (66.5, 77), (64, 81), (61.5, 87), (60, 92), (58.5, 100), (62, 108), (64, 120), (44, 120), (44, 108), (46, 84)],
              [(56, 69), (54, 92), (51.5, 107), (58, 114)],
              full=[(47, 68), (66, 68), (65, 78), (62, 86), (47, 86)], soft=[(40, 60, 70, 76)], behind=True),
        Piece("Weapon", [(70.5, 41), (74, 35), (80, 37), (83, 44), (84, 49), (91, 50), (92, 70), (74, 70), (73, 60), (73.5, 51), (70.5, 50)],
              [(77, 42), (80, 60)]),
        Piece("Head", [(48, 4), (82, 4), (82, 34), (72, 38.5), (68.5, 40.5), (63, 39), (58, 34), (55.5, 30.5), (50, 30)], [(64, 37), (66, 18)]),
        Piece("ArmNear", [(49.5, 41), (46, 36.5), (40, 40), (34, 56), (36, 70), (40, 86), (54, 86), (55.5, 79), (50, 72), (49.2, 56)],
              [(45, 42), (42, 59), (46, 79)]),
    ]
    trunk = Piece("Body", [(40, 30), (82, 28), (84, 50), (78, 68), (77, 75), (71, 76.5), (65, 77), (56, 76.5), (47.5, 75), (40, 60)], None,
                  full=[(46.5, 38), (56, 31), (74, 33), (78.5, 40), (76, 54), (76.5, 75), (71, 76.5), (65, 77), (56, 76.5), (48, 75), (49, 60), (47.5, 48)],
                  soft=[(46, 70, 80, 80), (50, 28, 78, 42)])
    return img, pieces, trunk


# The near arm of the picture as it looks left, where it is the right one from behind.
NEAR_ARM = [(78.5, 41), (82, 36.5), (88, 40), (94, 56), (92, 70), (88, 86), (74, 86), (72.5, 79), (78, 72), (78.8, 56)]
REX_NEAR_ARM = [(79.5, 43), (82, 36), (88, 36), (100, 54), (100, 70), (90, 80), (85, 84), (78.5, 82), (79.2, 74), (80.8, 66), (80.5, 52)]


def kell_back():
    """He goes away to the right. The near arm is at the right."""
    c = KELL
    img = picture("kell_fisher_idle", False)
    front = img.copy()
    b = Brush(img)
    arm = front.copy()
    arm_at = inside(NEAR_ARM) >= 0.5
    # The hand and the cup are gone, and everything of the front of the shirt.
    img[arm_at] = 0
    img[inside([(30, 48), (52.2, 48), (52.2, 70), (30, 70)]) >= 0.5] = 0
    img[:42] = 0
    # The far arm holds the cup before him: an elbow.
    b.shape([(50, 38), (46.5, 42), (45, 50), (46, 57), (54, 58), (56, 42)], c["shade"])
    b.shape([(47, 58), (48, 64), (54, 65), (55, 58)], c["blush"], 1.2)
    # Legs: the picture's, and the hand's place filled.
    hole = inside([(70, 72), (82, 72), (81, 86), (70, 86)]) >= 0.5
    known = (front[..., 3] > 200) & (front[..., :3].sum(-1) > 110) & ~arm_at & (inside([(64, 74), (73, 74), (80, 86), (80, 96), (70, 96)]) >= 0.5)
    spread(img, known, hole & (inside([(64, 70), (80, 70), (80.2, 90), (64, 90)]) >= 0.5))
    b.line([(80, 74), (80.2, 88)], INK, 1.6)
    # Shoes from behind: heels, and the toes away from us.
    img[inside([(40, 100), (69, 100), (69, 106.5), (90, 106.5), (90, 125), (40, 125)]) >= 0.5] = 0
    for x, y in ((60, 103), (76, 110)):
        b.shape([(x - 5, y - 4), (x + 5, y - 4), (x + 8.5, y - 3), (x + 8.5, y + 0.5), (x + 3.5, y + 3.6), (x - 3.5, y + 4), (x - 5.5, y + 2)], c["shoe"], 1.2)
        b.line([(x - 4, y + 2.6), (x + 3, y + 2.2)], c["glint"], 0.9)
    # Shirt: one broad back with a yoke, a fold down the middle, and a shadow at the near side.
    b.shape([(52, 37), (60, 33), (72, 32), (82, 37.5), (80.5, 48), (79.5, 60), (80, 67), (66, 68.5), (52.5, 66), (51.5, 52)], c["shirt"])
    body = inside(smooth([(52, 37), (60, 33), (72, 32), (82, 37.5), (80.5, 48), (79.5, 60), (80, 67), (66, 68.5), (52.5, 66), (51.5, 52)])) > 0.9
    before = img.copy()
    b.shape([(75, 33), (84, 36), (82, 70), (73, 70), (76, 52)], c["shade"], 0)
    b.shape([(50, 58), (60, 63), (72, 62), (84, 56), (84, 72), (50, 72)], c["shade"], 0)
    b.shape([(53, 62), (62, 66), (70, 66), (70, 70), (50, 70)], c["fold"], 0)
    b.line([(52, 43.5), (62, 46.5), (72, 46), (81, 42.5)], c["fold"], 1.3)
    b.line([(65.5, 46.5), (65, 64)], c["fold"], 1.2)
    b.line([(68, 47), (67.5, 63)], c["shade"], 1.0)
    b.line([(56, 50), (58, 58), (56, 62)], c["shade"], 1.2)
    b.line([(76, 48), (73, 56), (75, 62)], c["fold"], 1.1)
    b.only_on(body, before)
    # Belt, seat, pockets.
    b.shape([(52, 65), (66, 67.5), (80, 65.5), (80, 69.5), (66, 71.5), (52, 69)], (34, 30, 14), 0.8)
    b.line([(65.5, 71.5), (65, 78), (63, 82)], INK, 1.1)
    for x in (55.5, 69.5):
        b.line([(x, 74), (x + 7, 74.6)], c["dark"], 1.3)
        b.line([(x + 3.5, 74.5), (x + 3.5, 76.5)], c["dark"], 1.1)
    over(img, arm, arm_at)
    kell_head(b)
    pieces = [
        Piece("LegFar", [(51, 69), (66, 69), (63, 77), (66, 84), (68, 88), (68.3, 97), (72, 97), (72, 110), (50, 110), (51.5, 90)],
              [(59, 69), (59.5, 86), (59.5, 100), (67, 101)],
              full=[(52, 68), (68, 68), (67, 84), (66.5, 97), (54, 97), (52, 84)], soft=[(48, 60, 72, 77)], behind=True),
        Piece("LegNear", [(60, 69), (82, 69), (82, 84), (84, 104), (90, 104), (90, 118), (68, 118), (68, 103), (69.5, 99), (68, 92), (66.5, 87), (64, 81), (61.5, 77)],
              [(72, 69), (74.5, 91), (76, 106), (84, 107)],
              full=[(62, 68), (81, 68), (81, 86), (66, 86), (63, 78)], soft=[(58, 60, 88, 77)], behind=True),
        Piece("Weapon", [(51.6, 36), (44, 36), (42, 66), (53, 66), (52, 58)], [(50, 42), (49, 62)],
              full=[(56, 38), (50, 38), (45, 50), (48, 65), (56, 65)], soft=[(50, 36, 60, 68)], behind=True),
        Piece("Head", [(44, 2), (82, 2), (82, 30), (76, 32), (72, 36.5), (64, 37.5), (57, 35), (52, 30)], [(64.5, 36), (64.5, 18)]),
        Piece("ArmNear", NEAR_ARM,
              [(84, 42), (87, 59), (83.5, 79)]),
    ]
    trunk = Piece("Body", [(51.7, 30), (86, 28), (86, 60), (81.5, 70), (81.5, 75.5), (72, 77), (64, 77.5), (56, 77), (51, 75), (51, 60)], None,
                  full=[(52, 37), (58, 33), (74, 32), (81, 37), (81, 48), (79.5, 60), (81, 75), (72, 77), (64, 77.5), (56, 77), (51.5, 75), (52, 52)],
                  soft=[(50, 70, 84, 80), (54, 28, 78, 39)])
    return img, pieces, trunk


def over(img, other, at):
    """Lay a part of another picture on this one."""
    much = np.where(at, other[..., 3], 0)[..., None] / 255
    img[..., :3] = other[..., :3] * much + img[..., :3] * (1 - much)
    img[..., 3:4] = np.maximum(img[..., 3:4], much * 255)


def kell_head(b):
    c = KELL
    # Neck, the collar around it, then the skull with its short hair and one ear.
    b.shape([(57.5, 24), (72, 24), (73, 37), (57, 37)], c["blush"], 1.3)
    b.shape([(54, 34.5), (58, 33.5), (65, 36), (73, 33), (77.5, 34.5), (78, 37), (65.5, 40), (53.5, 37.5)], c["shade"], 0.6)
    b.shape([(71, 15), (75.5, 15), (76.8, 21), (75.4, 27.5), (71, 31.5), (66, 29)], c["skin"], 1.3)
    skull = [(51.2, 17), (51.6, 10), (56, 6), (64, 4.8), (71.5, 6), (75.3, 11), (75.2, 18), (73, 24.5), (69, 29), (62.5, 30), (56.5, 28), (52.6, 23.5)]
    b.shape(skull, c["hair"])
    mask = inside(smooth(skull)) > 0.9
    before = b.img.copy()
    fade = [(50, 20), (55, 22.5), (62, 24), (67, 22.5), (69.5, 17), (71, 12.5), (78, 12), (78, 34), (50, 34)]
    b.shape(fade, (78, 72, 69), 0)
    b.shape([(50, 23), (56, 25), (63, 26), (68.5, 24), (71, 18), (78, 18), (78, 34), (50, 34)], c["grey"], 0)
    b.shape([(50, 27), (58, 28.2), (64, 28.6), (70, 26.5), (76, 34), (50, 34)], c["blush"], 0)
    for line in ([(55, 11), (58, 9), (62, 8)], [(60, 13), (65, 12)], [(56, 17), (61, 18.5)], [(65, 18), (68, 16)], [(66, 8.5), (70, 10)]):
        b.line(line, (44, 38, 38), 1.1)
    b.line([(57, 7.8), (62, 6.6), (67, 6.8)], (84, 77, 75), 1.0)
    b.only_on(mask, before)
    b.shape([(70.2, 18.5), (73.4, 18), (74.8, 21), (73.6, 25.2), (70.6, 25.6)], c["skin"], 1.2)
    b.line([(72, 20.5), (73, 22.3), (72, 24.3)], c["blush"], 1.1)


# ----------------------------------------------------------------------- Rex

REX = {
    "shirt": (206, 179, 77), "shade": (150, 129, 54), "fold": (92, 80, 36),
    "pants": (104, 99, 44), "dark": (54, 54, 29), "olive": (84, 79, 38), "deep": (50, 50, 28),
    "skin": (254, 176, 116), "blush": (222, 104, 66), "hair": (66, 27, 18), "shoe": (18, 19, 26), "glint": (72, 70, 76),
}
# What is painted below his feet, looking left.
REX_SHADOW = [
    [(34, 102), (49.5, 104), (49, 107), (43, 109.5), (41, 117), (50, 118.5), (62, 115.5), (66.5, 110), (66.5, 106), (69.5, 106), (70.5, 116), (70.5, 130), (34, 130)],
    [(86, 108), (98, 108), (98, 130), (81, 130), (84.5, 125), (86.5, 114)],
]


def rex_picture(turned):
    """Without the shadow. Nothing was painted where his undershirt is."""
    img = rubbed(picture("rex_harmon_idle", False), REX_SHADOW)
    gap = (inside([(60, 39), (68, 39), (69, 47), (62, 48)]) >= 0.5) & (img[..., 3] < 200)
    img[gap] = (82, 92, 62, 255)
    return img[:, ::-1].copy() if turned else img


def rex_front():
    img = rex_picture(True)
    pieces = [
        Piece("LegFar", [(60, 76), (79, 76), (79, 98), (88, 104), (88, 120), (60, 120), (61, 100), (61, 92), (64, 86), (69, 82)],
              [(69, 76), (70, 94), (68, 108), (79, 113)],
              full=[(62, 74), (78.5, 74), (77, 92), (76, 106), (62.5, 106), (61.5, 92)], soft=[(58, 66, 82, 84)], behind=True),
        Piece("LegNear", [(41, 76), (72, 76), (69.5, 82), (64.5, 86.5), (62.5, 92), (61.5, 100), (59, 105), (59, 128), (40, 128), (41, 108), (42, 90)],
              [(53, 76), (51.5, 99), (51, 116), (57, 123)],
              full=[(43, 74), (69, 74), (67, 84), (62.5, 92), (44, 92)], soft=[(38, 66, 74, 84)], behind=True),
        Piece("ArmFar", [(76.5, 38), (82, 36), (90, 46), (90, 84), (78.3, 84), (78.3, 60), (77.5, 46)], [(79, 43), (82, 61), (82, 78)],
              full=[(76, 38), (81, 38), (84, 48), (85.5, 62), (84.5, 82), (78, 80), (76.5, 60)], soft=[(72, 36, 78, 70)]),
        Piece("Head", [(42, -2), (80, -2), (80, 33), (73, 36), (69, 40.5), (62, 42), (55, 38), (51, 33), (42, 30)], [(60, 37), (62, 17)]),
        Piece("ArmNear", [(48.5, 43), (46, 36), (40, 36), (28, 54), (28, 70), (38, 80), (43, 84), (49.5, 82), (48.8, 74), (47.2, 66), (47.5, 52)],
              [(43, 43), (36.5, 61), (44.5, 77)]),
    ]
    trunk = Piece("Body", [(40, 32), (82, 32), (78.2, 60), (79, 80), (71, 82.5), (62, 84), (52, 83.5), (43, 82), (40, 60)], None,
                  full=[(44, 40), (52, 33), (72, 33), (78, 39), (77.5, 60), (79, 80), (71, 82.5), (62, 84), (52, 83.5), (43.5, 82), (45, 66), (44.5, 50)],
                  soft=[(42, 77, 82, 88), (48, 30, 76, 44)])
    return img, pieces, trunk


def rex_back():
    c = REX
    front = rex_picture(False)
    img = front.copy()
    b = Brush(img)
    arm_at = inside(REX_NEAR_ARM) >= 0.5
    img[arm_at] = 0
    img[:44] = 0
    far_at = inside([(51.5, 38), (46, 36), (38, 46), (38, 84), (49.7, 84), (49.7, 60), (50.5, 46)]) >= 0.5
    img[far_at] = 0
    over(img, front, far_at)
    b.shape([(52, 39), (47, 42), (45, 50), (45.5, 58), (53, 58), (56, 44)], c["fold"], 1.3)
    hole = inside([(74, 70), (86, 70), (86, 88), (74, 88)]) >= 0.5
    known = (front[..., 3] > 200) & (front[..., :3].sum(-1) > 130) & ~arm_at & (inside([(64, 80), (78, 80), (84, 88), (84, 98), (70, 98)]) >= 0.5)
    spread(img, known, hole & (inside([(64, 76), (85.5, 76), (86, 90), (64, 90)]) >= 0.5))
    b.line([(85.6, 78), (85.6, 92)], INK, 1.7)
    img[inside([(38, 108), (67.5, 108), (67.5, 116), (95, 116), (95, 128), (38, 128)]) >= 0.5] = 0
    for x, y in ((58, 111), (77.5, 119)):
        b.shape([(x - 6, y - 4), (x + 6, y - 4), (x + 9.5, y - 3), (x + 9.5, y + 1), (x + 4, y + 4.4), (x - 4.5, y + 4.8), (x - 6.5, y + 2)], c["shoe"], 1.3)
        b.line([(x - 5, y + 3), (x + 3, y + 2.6)], c["glint"], 1.0)
    back = [(50.5, 41), (58, 35), (72, 34), (84, 38.5), (83.5, 50), (82, 62), (83, 72), (66, 75), (51, 71), (50, 56)]
    b.shape(back, c["shirt"])
    body = inside(smooth(back)) > 0.9
    before = img.copy()
    b.shape([(77, 34), (88, 38), (86, 76), (75, 76), (79, 56)], c["shade"], 0)
    b.shape([(48, 64), (60, 69), (72, 68), (88, 62), (88, 80), (48, 80)], c["shade"], 0)
    b.line([(50, 47.5), (62, 51), (72, 50.5), (84, 46.5)], c["fold"], 1.4)
    b.line([(65.5, 51), (65, 71)], c["fold"], 1.3)
    b.line([(68.5, 51.5), (68, 69)], c["shade"], 1.1)
    b.line([(55, 54), (57.5, 62), (55, 68)], c["shade"], 1.4)
    b.line([(79, 52), (75, 61), (77.5, 69)], c["fold"], 1.2)
    b.only_on(body, before)
    b.shape([(51, 70.5), (66, 74), (83, 71), (83, 75.5), (66, 78.5), (51, 75)], (66, 27, 18), 0.9)
    b.line([(65.5, 78.5), (65, 86), (63, 90)], INK, 1.2)
    for x in (54.5, 70):
        b.line([(x, 81.5), (x + 8, 82.2)], c["deep"], 1.5)
        b.line([(x + 4, 82), (x + 4, 84.5)], c["deep"], 1.2)
    over(img, front, arm_at)
    rex_head(b)
    pieces = [
        Piece("LegFar", [(48, 76), (68, 76), (64, 86), (66, 92), (67, 100), (68, 106), (71, 106), (71, 119), (48, 119), (49, 90)],
              [(59, 76), (58.5, 94), (58, 108), (66, 109)],
              full=[(50, 74), (68, 74), (66.5, 92), (66, 106), (52, 106), (50.5, 92)], soft=[(46, 66, 72, 84)], behind=True),
        Piece("LegNear", [(58, 76), (87, 76), (87, 108), (92, 112), (92, 128), (68, 128), (68, 108), (67, 100), (65.5, 92), (63.5, 86.5), (60, 82)],
              [(75, 76), (76.5, 99), (77, 115), (86, 116)],
              full=[(60, 74), (86, 74), (85, 92), (66, 92), (62, 84)], soft=[(56, 66, 90, 84)], behind=True),
        Piece("ArmFar", [(50.5, 36), (38, 36), (38, 86), (50, 86), (50, 58)], [(50, 43), (46.5, 61), (46.5, 78)],
              full=[(55, 40), (49, 40), (44.5, 50), (43.5, 64), (44, 82), (51, 80), (55, 58)], soft=[(50, 36, 58, 64)], behind=True),
        Piece("Head", [(42, -2), (84, -2), (84, 32), (77, 35), (73, 39.5), (65, 41), (57, 38.5), (52, 33)], [(66, 38), (66, 18)]),
        Piece("ArmNear", REX_NEAR_ARM, [(85, 43), (91.5, 61), (83.5, 77)]),
    ]
    trunk = Piece("Body", [(50.5, 30), (88, 30), (86, 60), (87, 80), (76, 84), (64, 85), (56, 84), (49, 82), (50, 60)], None,
                  full=[(51, 41), (58, 36), (74, 35), (84, 40), (83.5, 50), (82, 62), (85.5, 80), (76, 84), (64, 85), (56, 84), (50, 82), (50.5, 56)],
                  soft=[(46, 77, 90, 88), (54, 30, 80, 42)])
    return img, pieces, trunk


def rex_head(b):
    c = REX
    b.shape([(58, 28), (75, 28), (76, 41), (58, 41)], c["blush"], 1.4)
    b.shape([(54, 38), (58.5, 37), (66.5, 40), (75.5, 36.5), (80.5, 38), (81, 41), (67, 44.5), (53.5, 41.5)], c["shade"], 0.7)
    b.shape([(72, 16), (80, 17), (81, 25), (79, 32), (74, 36), (69, 32)], c["skin"], 1.4)
    skull = [(51.5, 20), (52, 12), (60, 8), (74, 9), (79, 15), (78, 24), (74, 32), (65, 35), (57, 32), (52.5, 27)]
    b.shape(skull, c["hair"])
    mask = inside(smooth(skull)) > 0.9
    before = b.img.copy()
    b.shape([(50, 29), (58, 31.5), (68, 32), (76, 27), (78, 40), (50, 40)], c["blush"], 0)
    b.line([(56, 20), (57, 26), (59, 30)], (104, 50, 34), 1.4)
    b.line([(64, 20), (64.5, 29)], (104, 50, 34), 1.3)
    b.only_on(mask, before)
    b.shape([(73, 21), (77.5, 20.5), (79, 24.5), (77.5, 29), (73.6, 29.5)], c["skin"], 1.4)
    b.line([(75.4, 23), (76.6, 25.5), (75.2, 27.8)], c["blush"], 1.3)
    # The cap from behind: the fold on top, the seam in the middle.
    cap = [(49.5, 15), (51, 5), (58, 1.5), (70, 1.5), (78, 5), (81, 14), (79, 18.5), (66, 21), (52, 19.5)]
    b.shape(cap, c["olive"])
    mask = inside(smooth(cap)) > 0.9
    before = b.img.copy()
    b.shape([(48, 12), (60, 15), (72, 14.5), (84, 9), (84, 24), (48, 24)], c["deep"], 0)
    b.line([(65.5, 1), (65, 14)], c["deep"], 1.5)
    b.line([(52, 8), (58, 5), (64, 5)], (122, 114, 56), 1.5)
    b.line([(68, 5), (75, 7)], (122, 114, 56), 1.4)
    b.only_on(mask, before)


# --------------------------------------------------------------------- files

ORDER_NOTE = "// Written by tools/draw_officers.py.\n"


def rig(name, source, pieces, feet, blow, left):
    """The joints in the coordinates of the picture as it lies on disk."""
    x = (lambda v: 128 - v) if left else (lambda v: v)
    at = lambda p: f"({x(p[0]):g}, {p[1]:g})"
    lines = [ORDER_NOTE + "(", f'    picture: "heroes/{name}",']
    if left:
        lines.append("    looks_left: true,")
    hips, shoulders = source
    lines += ["    gait: Stride,", f"    blow: {blow},", "    heavy: 0.3,", "    step: 1.35,", f"    feet: Some({at(feet)}),",
              f"    spine: ({at(hips)}, {at(shoulders)}),", "    joints: ["]
    for p in pieces:
        behind = "behind: true, " if p.behind else ""
        lines.append(f"        (part: {p.part}, {behind}how: Drawn, along: [{', '.join(at(q) for q in p.along)}]),")
    return "\n".join([*lines, "    ],", ")"]) + "\n"


def turned_head(parts, pieces, head):
    """The same figure with another head, and the picture of it."""
    parts = [p.copy() for p in parts]
    parts[[p.part for p in pieces].index("Head")] = head
    whole = np.zeros_like(head)
    behind = [q for q, p in zip(parts, pieces) if p.behind]
    for part in [*behind, parts[-1], *[q for q, p in zip(parts, pieces) if not p.behind]]:
        over(whole, part, part[..., 3] > 0)
    return whole, parts


def save(path, img):
    Image.fromarray(np.clip(img, 0, 255).round().astype(np.uint8), "RGBA").save(path, optimize=True)


def main():
    shown, done = [], {}
    def keep(name, img, parts, pieces, left, feet, spine, blow):
        sheet = np.zeros((256, 128 * len(parts), 4))
        for i, part in enumerate(parts):
            sheet[:128, i * 128:(i + 1) * 128] = part
        save(CAST / f"{name}.png", sheet)
        if not left:
            save(HEROES / f"{name}.png", img)
        (CAST / f"{name}.ron").write_text(rig(name, spine, pieces, feet, blow, left))
        shown.append((img, parts))
        done[name] = (parts, pieces)

    def head_of(name):
        parts, pieces = done[name]
        return parts[[p.part for p in pieces].index("Head")]

    for name, front, back, blow, places in (
        ("kell_fisher", kell_front, kell_back, "Yell", ((60, 116), ((62, 68), (62, 42)), (68, 116), ((66, 68), (66, 42)))),
        ("rex_harmon", rex_front, rex_back, "Point", ((61, 125), ((62, 76), (60, 43)), (68, 125), ((67, 76), (67, 43)))),
    ):
        for make, end, left, feet, spine in ((front, "", True, *places[:2]), (back, "_back", False, *places[2:])):
            img, pieces, trunk = make()
            keep(name + end, img, cut(img, pieces, trunk), pieces, left, feet, spine, blow)
        parts, pieces = done[name + "_back"]
        if name == "kell_fisher":
            head = np.roll(head_of(name), 1, 1)
        else:
            head = np.roll(head_of(name + "_back")[:, ::-1], 3, 1)
        keep(name + "_aside", *turned_head(parts, pieces, head), pieces, False, *places[2:], blow)
    if "--sheet" in sys.argv:
        k, wide = 4, max(len(p) for _, p in shown) + 1
        canvas = Image.new("RGBA", (128 * wide, 128 * len(shown)), (122, 152, 90, 255))
        for row, (img, parts) in enumerate(shown):
            for i, a in enumerate([img, *parts]):
                canvas.alpha_composite(Image.fromarray(np.clip(a, 0, 255).astype(np.uint8), "RGBA"), (i * 128, row * 128))
        canvas.resize((canvas.width * k, canvas.height * k), 0).convert("RGB").save(sys.argv[sys.argv.index("--sheet") + 1])


if __name__ == "__main__":
    main()

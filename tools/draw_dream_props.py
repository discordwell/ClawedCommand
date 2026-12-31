#!/usr/bin/env python3
"""Draw the dream base's prop sprites from simple 3D shapes.

Usage:
    python3 tools/draw_dream_props.py              # write every prop
    python3 tools/draw_dream_props.py humvee tv_set  # write some
    python3 tools/draw_dream_props.py --sheet out.png  # also write a contact sheet

Each prop is built from boxes, cylinders and flat panels in metres, projected
to the game's isometric view, shaded from the upper left and inked with a dark
outline, then written to assets/sprites/dream/<name>.png.

Scale: 2 sprite pixels per world unit, so scenes draw these at `scale: 0.5`.
The anchor tile's centre sits 12 px below the image centre, matching the
explore engine's sprite offset (decor +6, props +8 world units).

Axes: u runs along the map's x (right-down on screen), v along y (left-down),
z up. The viewer looks from +u, +v, +z.
"""

import math
import pathlib
import random
import sys
import zlib

from PIL import Image, ImageDraw

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "assets/sprites/dream"

D = 2.0  # sprite px per world unit
TILE_M = 1.6  # metres across a tile
PX_U = 32 * D / TILE_M  # screen x per metre of (u - v)
PX_V = 16 * D / TILE_M  # screen y per metre of (u + v)
PX_Z = 32 * D / 1.06  # screen y per metre up (a 1.8 m person is 54 world units)
ANCHOR_DROP = 12  # px the anchor sits below the image centre
SS = 3  # supersampling
VIEW = (1.0, 1.0, 2 * PX_V / PX_Z)
LIGHT = (0.25, 0.55, 1.0)
INK_W = 2.2  # outline width in output px


def _norm(a):
    m = math.sqrt(sum(c * c for c in a))
    return tuple(c / m for c in a)


LIGHT_N = _norm(LIGHT)


def sub(a, b):
    return (a[0] - b[0], a[1] - b[1], a[2] - b[2])


def add(a, b):
    return (a[0] + b[0], a[1] + b[1], a[2] + b[2])


def mul(a, k):
    return (a[0] * k, a[1] * k, a[2] * k)


def cross(a, b):
    return (a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0])


def dot(a, b):
    return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]


def proj(p):
    u, v, z = p
    return ((u - v) * PX_U, (u + v) * PX_V - z * PX_Z)


def shade(color, normal):
    lit = 0.55 + 0.45 * max(0.0, dot(_norm(normal), LIGHT_N))
    return tuple(min(255, int(c * lit)) for c in color)


def ink_of(color):
    return tuple(int(c * 0.22) for c in color)


class Prop:
    """A list of filled, inked polygons in draw order."""

    def __init__(self, k=1.0):
        self.polys = []  # (screen points, fill, ink or None)
        self.k = k  # size multiplier for the whole prop

    def proj(self, p):
        return proj(mul(p, self.k))

    # ---- raw shapes

    def poly(self, pts3d, fill, ink=True, lit=None):
        """A flat polygon. `lit`: shade by this normal; else the fill as given."""
        if lit is not None:
            fill = shade(fill, lit)
        self.polys.append(([self.proj(p) for p in pts3d], fill, ink_of(fill) if ink is True else ink))

    def flat(self, pts2d, z, fill, ink=True):
        """A polygon lying flat at height z (a tabletop marking, a decal)."""
        self.poly([(u, v, z) for u, v in pts2d], fill, ink, lit=(0, 0, 1))

    # ---- solids

    def box(self, o, size, color, ink=True, axes=None):
        """A box from corner `o` with edge vectors `axes` scaled by `size`
        (default: the u, v, z axes). Draws the faces that face the viewer."""
        a, b, c = axes or ((1, 0, 0), (0, 1, 0), (0, 0, 1))
        a, b, c = mul(a, size[0]), mul(b, size[1]), mul(c, size[2])
        o = tuple(o)
        corners = {}
        for i in (0, 1):
            for j in (0, 1):
                for k in (0, 1):
                    corners[i, j, k] = add(add(add(o, mul(a, i)), mul(b, j)), mul(c, k))
        centre = add(o, mul(add(add(a, b), c), 0.5))
        faces = [
            [(0, 0, 0), (0, 1, 0), (0, 1, 1), (0, 0, 1)],
            [(1, 0, 0), (1, 1, 0), (1, 1, 1), (1, 0, 1)],
            [(0, 0, 0), (1, 0, 0), (1, 0, 1), (0, 0, 1)],
            [(0, 1, 0), (1, 1, 0), (1, 1, 1), (0, 1, 1)],
            [(0, 0, 0), (1, 0, 0), (1, 1, 0), (0, 1, 0)],
            [(0, 0, 1), (1, 0, 1), (1, 1, 1), (0, 1, 1)],
        ]
        for f in faces:
            pts = [corners[k] for k in f]
            n = cross(sub(pts[1], pts[0]), sub(pts[3], pts[0]))
            mid = mul(add(add(pts[0], pts[1]), add(pts[2], pts[3])), 0.25)
            if dot(n, sub(mid, centre)) < 0:
                n = mul(n, -1)
            if dot(n, VIEW) > 1e-6:
                self.poly(pts, color, ink, lit=n)

    def cyl(self, centre, r, h, color, ink=True, axis=(0, 0, 1), n=28):
        """A cylinder from `centre` (the middle of one end) along `axis` for
        length h. Side as one silhouette, then the end that faces the viewer."""
        ax = _norm(axis)
        helper = (1, 0, 0) if abs(ax[0]) < 0.9 else (0, 1, 0)
        e1 = _norm(cross(ax, helper))
        e2 = cross(ax, e1)
        top = add(centre, mul(ax, h))
        ring = lambda c: [add(c, add(mul(e1, r * math.cos(t)), mul(e2, r * math.sin(t))))
                          for t in (2 * math.pi * i / n for i in range(n))]
        bottom_ring, top_ring = ring(centre), ring(top)
        hull = _hull([self.proj(p) for p in bottom_ring + top_ring])
        side_n = (VIEW[0] - ax[0] * dot(VIEW, ax), VIEW[1] - ax[1] * dot(VIEW, ax), VIEW[2] - ax[2] * dot(VIEW, ax))
        fill = shade(color, side_n if any(abs(c) > 1e-6 for c in side_n) else (0, 0, 1))
        self.polys.append((hull, fill, ink_of(fill) if ink else None))
        if dot(ax, VIEW) > 0:
            self.poly(top_ring, color, ink, lit=ax)
        else:
            self.poly(bottom_ring, color, ink, lit=mul(ax, -1))

    def disc(self, centre, e1, e2, r, color, ink=True, n=24, lit=None):
        """A filled circle in the plane of e1, e2 (a porthole, a clock face)."""
        pts = [add(centre, add(mul(e1, r * math.cos(t)), mul(e2, r * math.sin(t))))
               for t in (2 * math.pi * i / n for i in range(n))]
        self.poly(pts, color, ink, lit=lit)

    def line(self, a, b, color, width=1.4):
        """A thin rod drawn as a screen-space quad (cords, rotor blades seen edge-on)."""
        (x1, y1), (x2, y2) = self.proj(a), self.proj(b)
        dx, dy = x2 - x1, y2 - y1
        m = math.hypot(dx, dy) or 1
        nx, ny = -dy / m * width / 2, dx / m * width / 2
        self.polys.append(([(x1 + nx, y1 + ny), (x2 + nx, y2 + ny), (x2 - nx, y2 - ny), (x1 - nx, y1 - ny)],
                           color, None))

    # ---- output

    def render(self, seed=0):
        xs = [x for pts, _, _ in self.polys for x, _ in pts]
        ys = [y for pts, _, _ in self.polys for _, y in pts]
        pad = 6
        half_w = max(abs(min(xs)), abs(max(xs))) + pad
        top = -min(ys) + pad  # px above the anchor
        bottom = max(ys) + pad  # px below the anchor
        w = int(math.ceil(2 * half_w))
        h = int(math.ceil(max(2 * top - 2 * ANCHOR_DROP, 2 * bottom + 2 * ANCHOR_DROP)))
        w += w % 2
        h += h % 2
        ax, ay = w / 2, h / 2 + ANCHOR_DROP
        img = Image.new("RGBA", (w * SS, h * SS), (0, 0, 0, 0))
        dr = ImageDraw.Draw(img)
        for pts, fill, ink in self.polys:
            sp = [((x + ax) * SS, (y + ay) * SS) for x, y in pts]
            dr.polygon(sp, fill=fill + (255,))
            if ink is not None:
                dr.line(sp + [sp[0]], fill=ink + (255,), width=max(1, int(INK_W * SS)), joint="curve")
        img = img.resize((w, h), Image.LANCZOS)
        # A little grain so flat faces sit with the painted sprites.
        rng = random.Random(seed)
        px = img.load()
        for y in range(h):
            for x in range(w):
                r, g, b, a = px[x, y]
                if a:
                    k = 1.0 + rng.uniform(-0.035, 0.035)
                    px[x, y] = (min(255, int(r * k)), min(255, int(g * k)), min(255, int(b * k)), a)
        return img


def _hull(points):
    pts = sorted(set(points))
    if len(pts) < 3:
        return pts

    def turn(o, a, b):
        return (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])

    lower, upper = [], []
    for p in pts:
        while len(lower) >= 2 and turn(lower[-2], lower[-1], p) <= 0:
            lower.pop()
        lower.append(p)
    for p in reversed(pts):
        while len(upper) >= 2 and turn(upper[-2], upper[-1], p) <= 0:
            upper.pop()
        upper.append(p)
    return lower[:-1] + upper[:-1]


# ------------------------------------------------------------------ palette

OLIVE = (112, 116, 72)
OLIVE_DK = (78, 82, 52)
TAN = (150, 136, 96)
STEEL = (118, 124, 130)
STEEL_DK = (72, 78, 86)
STEEL_LT = (168, 172, 176)
WOOD = (128, 92, 58)
WOOD_DK = (92, 64, 40)
TIRE = (40, 40, 42)
GLASS = (70, 96, 112)
GLASS_LT = (120, 150, 165)
WHITEISH = (186, 188, 186)
RED = (168, 44, 36)
GREEN_FELT = (40, 108, 60)
CARDBOARD = (166, 128, 82)
BLACK = (34, 34, 36)
YELLOW = (206, 176, 60)
STONE = (80, 80, 84)


def legs(p, x0, y0, x1, y1, h, color, t=0.06):
    for x, y in ((x0, y0), (x1, y0), (x0, y1), (x1, y1)):
        p.box((x, y, 0), (t, t, h), color)


def table(p, x0, y0, du, dv, h, top, leg_color=None):
    legs(p, x0 + 0.05, y0 + 0.05, x0 + du - 0.11, y0 + dv - 0.11, h - 0.05, leg_color or STEEL_DK)
    p.box((x0, y0, h - 0.05), (du, dv, 0.06), top)


# ------------------------------------------------------------------ props
# Each returns a Prop; coordinates are metres from the anchor tile's centre.

def humvee():
    p = Prop()
    L, W = 4.4, 2.1
    x0, y0 = -W / 2, -L / 2
    for wy in (y0 + 0.6, y0 + L - 1.3):  # far-side wheels
        p.box((x0 - 0.05, wy, 0), (0.35, 0.75, 0.75), TIRE)
    p.box((x0, y0, 0.35), (W, L, 0.65), TAN)  # chassis
    p.box((x0 + 0.1, y0 + 1.6, 1.0), (W - 0.2, 1.7, 0.7), TAN)  # cab
    p.box((x0 + 0.1, y0 + 3.3, 1.0), (W - 0.2, 0.05, 0.62), GLASS)  # windshield edge
    # Side windows on the +u side.
    p.poly([(x0 + W - 0.1, y0 + 1.75, 1.15), (x0 + W - 0.1, y0 + 2.4, 1.15),
            (x0 + W - 0.1, y0 + 2.4, 1.6), (x0 + W - 0.1, y0 + 1.75, 1.6)], GLASS, lit=(1, 0, 0))
    p.poly([(x0 + W - 0.1, y0 + 2.5, 1.15), (x0 + W - 0.1, y0 + 3.15, 1.15),
            (x0 + W - 0.1, y0 + 3.15, 1.6), (x0 + W - 0.1, y0 + 2.5, 1.6)], GLASS, lit=(1, 0, 0))
    # Windshield on the front (+v) of the cab.
    p.poly([(x0 + 0.2, y0 + 3.35, 1.1), (x0 + W - 0.2, y0 + 3.35, 1.1),
            (x0 + W - 0.2, y0 + 3.35, 1.62), (x0 + 0.2, y0 + 3.35, 1.62)], GLASS_LT, lit=(0, 1, 0))
    # Grille and headlights.
    p.poly([(x0 + 0.5, y0 + L, 0.5), (x0 + W - 0.5, y0 + L, 0.5),
            (x0 + W - 0.5, y0 + L, 0.85), (x0 + 0.5, y0 + L, 0.85)], OLIVE_DK, lit=(0, 1, 0))
    for hx in (x0 + 0.2, x0 + W - 0.4):
        p.box((hx, y0 + L - 0.02, 0.62), (0.2, 0.05, 0.16), YELLOW)
    # Near-side wheels.
    for wy in (y0 + 0.6, y0 + L - 1.3):
        p.box((x0 + W - 0.3, wy, 0), (0.35, 0.75, 0.75), TIRE)
        p.box((x0 + W + 0.04, wy + 0.22, 0.22), (0.02, 0.3, 0.3), STEEL)
    p.box((x0 + 0.3, y0 + 0.2, 1.0), (W - 0.6, 1.2, 0.25), OLIVE_DK)  # cargo cover
    return p


def helicopter():
    p = Prop(k=1.45)
    # Fuselage along u, nose at +u.
    p.box((-3.8, -0.15, 1.2), (3.4, 0.3, 0.35), OLIVE_DK)  # tail boom
    p.box((-4.1, -0.05, 1.3), (0.5, 0.1, 1.3), OLIVE_DK)  # tail fin
    p.cyl((-4.0, 0.1, 2.2), 0.45, 0.06, STEEL_DK, axis=(0, 1, 0))  # tail rotor
    for sx in (-1.3, 1.6):  # skids
        p.box((-1.6, -0.95, 0), (3.6, 0.12, 0.1), STEEL_DK)
        p.box((-1.6, 0.83, 0), (3.6, 0.12, 0.1), STEEL_DK)
        p.box((sx, -0.92, 0.1), (0.08, 0.08, 0.45), STEEL_DK)
        p.box((sx, 0.84, 0.1), (0.08, 0.08, 0.45), STEEL_DK)
    p.box((-1.4, -0.85, 0.5), (3.2, 1.7, 1.45), OLIVE)  # cabin
    p.box((1.8, -0.7, 0.6), (0.9, 1.4, 1.1), OLIVE)  # nose
    p.poly([(2.7, -0.55, 1.05), (2.7, 0.55, 1.05), (2.7, 0.55, 1.6), (2.7, -0.55, 1.6)], GLASS_LT, lit=(1, 0, 0))
    p.poly([(1.85, 0.7, 1.05), (2.6, 0.7, 1.05), (2.6, 0.7, 1.6), (1.85, 0.7, 1.6)], GLASS, lit=(0, 1, 0))
    p.poly([(-0.6, 0.85, 0.75), (1.0, 0.85, 0.75), (1.0, 0.85, 1.75), (-0.6, 0.85, 1.75)], OLIVE_DK, lit=(0, 1, 0))  # door
    p.poly([(-0.4, 0.86, 1.25), (0.2, 0.86, 1.25), (0.2, 0.86, 1.65), (-0.4, 0.86, 1.65)], GLASS, lit=(0, 1, 0))
    p.box((-0.9, -0.5, 1.95), (1.8, 1.0, 0.35), OLIVE_DK)  # engine housing
    p.cyl((0.0, 0.0, 2.3), 0.12, 0.35, STEEL_DK)  # mast
    p.cyl((0.0, 0.0, 2.65), 0.3, 0.12, STEEL_DK)  # hub
    for a in (0.4, 0.4 + math.pi / 2, 0.4 + math.pi, 0.4 + 3 * math.pi / 2):  # rotor blades
        tip = (5.2 * math.cos(a), 5.2 * math.sin(a), 2.72)
        side = (-0.18 * math.sin(a), 0.18 * math.cos(a), 0)
        p.poly([add((0, 0, 2.72), side), add(tip, side), sub(tip, side), sub((0, 0, 2.72), side)],
               (52, 54, 50), lit=(0, 0, 1))
    return p


def m903():
    """A Patriot M903 launcher: four canisters raised on a trailer."""
    p = Prop()
    p.box((-1.0, -1.9, 0), (0.3, 0.6, 0.6), TIRE)
    p.box((-1.0, 0.9, 0), (0.3, 0.6, 0.6), TIRE)
    p.box((-1.0, -2.1, 0.4), (2.0, 4.2, 0.45), OLIVE_DK)  # trailer bed
    p.box((0.7, -1.9, 0), (0.3, 0.6, 0.6), TIRE)
    p.box((0.7, 0.9, 0), (0.3, 0.6, 0.6), TIRE)
    tilt = math.radians(32)
    along = (0, math.cos(tilt), math.sin(tilt))
    up = (0, -math.sin(tilt), math.cos(tilt))
    p.box((-0.1, -0.2, 0.85), (0.2, 0.2, 0.9), STEEL_DK)  # lift strut
    for i, ux in enumerate((-0.85, 0.0)):
        for j in (0, 1):
            o = add((ux, -1.4, 0.95), mul(up, j * 0.72))
            p.box(o, (0.82, 3.6, 0.7), OLIVE, axes=((1, 0, 0), along, up))
            end = add(add(o, mul(along, 3.6)), add(mul(up, 0.35), (0.41, 0, 0)))
            p.disc(end, (1, 0, 0), up, 0.24, OLIVE_DK, lit=along)
    return p


def drone():
    """A long-wing drone airframe on the hangar floor."""
    p = Prop()
    p.box((-0.15, -3.6, 0.55), (0.3, 7.2, 0.06), STEEL_LT)  # wing
    for y in (-0.5, 0.5):  # gear
        p.box((-0.05, y, 0), (0.1, 0.1, 0.5), STEEL_DK)
    p.box((-2.2, -0.3, 0.45), (4.2, 0.6, 0.5), STEEL_LT)  # fuselage
    p.box((2.0, -0.25, 0.5), (0.5, 0.5, 0.4), STEEL_LT)  # nose dome
    p.box((-2.5, -0.9, 0.95), (0.4, 0.08, 0.5), STEEL, axes=((1, 0, 0), _norm((0, 1, 0.8)), (0, 0, 1)))
    p.box((-2.5, 0.85, 0.95), (0.4, 0.08, 0.5), STEEL, axes=((1, 0, 0), _norm((0, -1, 0.8)), (0, 0, 1)))
    p.box((-2.3, -0.06, 0.25), (0.06, 0.12, 0.9), STEEL_DK)  # propeller
    p.poly([(1.6, -0.2, 0.96), (2.3, -0.2, 0.96), (2.3, 0.2, 0.96), (1.6, 0.2, 0.96)], GLASS, lit=(0, 0, 1))
    return p


def patriot_radar():
    """The battery's radar: a flat phased-array face raised on a trailer."""
    p = Prop()
    for y in (-1.5, 0.9):
        p.box((-0.95, y, 0), (0.3, 0.6, 0.6), TIRE)
    p.box((-1.0, -1.8, 0.4), (2.0, 3.6, 0.4), OLIVE_DK)  # trailer
    p.box((-0.9, -1.5, 0.8), (1.8, 1.6, 0.9), OLIVE)  # shelter
    for y in (-1.5, 0.9):
        p.box((0.7, y, 0), (0.3, 0.6, 0.6), TIRE)
    tilt = math.radians(25)
    up = (0, math.sin(tilt), math.cos(tilt))  # the face leans back toward -v
    p.box((-0.15, 0.4, 0.8), (0.3, 0.3, 0.8), STEEL_DK)  # mount
    o = (-1.0, 0.2, 1.2)
    p.box(o, (2.0, 0.3, 1.9), OLIVE, axes=((1, 0, 0), (0, math.cos(tilt), -math.sin(tilt)), up))
    face = add(add(o, (1.0, 0, 0)), mul(up, 0.95))
    face = add(face, (0, 0.3 * math.cos(tilt) + 0.01, -0.3 * math.sin(tilt)))
    p.disc(face, (1, 0, 0), up, 0.75, OLIVE_DK, n=8, lit=(0, math.cos(tilt), -math.sin(tilt)))
    return p


def drone_wreck():
    p = Prop()
    p.box((-0.9, -0.7, 0), (1.2, 0.35, 0.05), STEEL_DK, axes=(_norm((1, 0.4, 0)), _norm((-0.4, 1, 0)), (0, 0, 1)))
    p.box((-1.2, 0.2, 0), (2.4, 0.5, 0.45), STEEL, axes=(_norm((1, -0.3, 0.15)), _norm((0.3, 1, 0)), (0, 0, 1)))
    p.box((0.4, -0.9, 0), (0.25, 1.9, 0.06), STEEL_LT, axes=(_norm((1, 0.2, 0)), _norm((-0.2, 1, 0.12)), (0, 0, 1)))
    p.box((-1.4, 0.9, 0), (0.6, 0.5, 0.2), STEEL_DK)
    p.box((0.9, 0.7, 0), (0.3, 0.3, 0.3), (60, 60, 60))
    p.flat([(-1.6, -0.2), (-1.1, -0.5), (-0.9, -0.1)], 0.01, (40, 38, 34))
    return p


def pump():
    p = Prop()
    p.box((-1.0, -0.6, 0), (2.0, 1.2, 0.25), STEEL_DK)  # skid
    p.cyl((-0.85, 0.0, 0.75), 0.42, 1.0, (64, 96, 132), axis=(1, 0, 0))  # motor
    p.cyl((0.35, 0.0, 0.7), 0.5, 0.55, (64, 96, 132), axis=(1, 0, 0))  # pump body
    p.box((-0.3, -0.25, 0.25), (0.5, 0.5, 0.3), STEEL_DK)
    p.cyl((0.6, 0.0, 1.15), 0.16, 0.9, STEEL)  # outlet pipe
    p.cyl((0.6, 0.0, 2.0), 0.16, 0.9, STEEL, axis=(0, -1, 0))
    p.cyl((0.95, 0.0, 0.7), 0.16, 0.8, STEEL, axis=(1, 0, 0))  # inlet
    p.disc((1.75, 0.0, 0.7), (0, 1, 0), (0, 0, 1), 0.26, STEEL_DK, lit=(1, 0, 0))
    return p


def washer():
    p = Prop()
    p.box((-0.4, -0.4, 0), (0.8, 0.8, 1.0), WHITEISH)
    p.box((-0.4, -0.4, 1.0), (0.8, 0.8, 0.14), (150, 152, 150))  # control strip
    p.disc((0.0, 0.41, 0.5), (1, 0, 0), (0, 0, 1), 0.3, STEEL_DK, lit=(0, 1, 0))
    p.disc((0.0, 0.42, 0.5), (1, 0, 0), (0, 0, 1), 0.2, GLASS, lit=(0, 1, 0))
    p.box((0.15, 0.39, 1.04), (0.12, 0.03, 0.06), BLACK)
    return p


def shelf():
    p = Prop()
    for x in (-0.7, 0.62):
        for y in (-0.3, 0.22):
            p.box((x, y, 0), (0.08, 0.08, 1.9), STEEL_DK)
    rng = random.Random(7)
    for z in (0.15, 0.75, 1.35):
        p.box((-0.7, -0.3, z), (1.4, 0.6, 0.05), STEEL)
        x = -0.65
        while x < 0.5:
            w = rng.uniform(0.25, 0.42)
            hgt = rng.uniform(0.25, 0.45)
            c = rng.choice([CARDBOARD, (150, 116, 74), OLIVE, (176, 140, 92)])
            p.box((x, -0.22, z + 0.05), (w, 0.45, hgt), c)
            x += w + 0.06
    p.box((-0.7, -0.3, 1.9), (1.4, 0.6, 0.05), STEEL)
    return p


def ammo_crates():
    p = Prop()
    for o, s in (((-0.8, -0.5, 0), (0.9, 0.5, 0.4)), ((0.2, -0.5, 0), (0.9, 0.5, 0.4)),
                 ((-0.7, 0.15, 0), (0.9, 0.5, 0.4)), ((-0.5, -0.4, 0.4), (0.9, 0.5, 0.4)),
                 ((0.3, 0.2, 0), (0.5, 0.35, 0.3)), ((0.35, 0.22, 0.3), (0.5, 0.35, 0.3))):
        p.box(o, s, OLIVE_DK)
        p.box((o[0] + s[0] * 0.4, o[1] + s[1], o[2] + s[2] * 0.4), (s[0] * 0.2, 0.02, s[2] * 0.25), YELLOW)
    return p


def mess_table(sauce=False):
    p = Prop()
    for y in (-0.85, 0.6):  # benches
        legs(p, -1.9, y, 1.8, y + 0.18, 0.42, STEEL_DK)
        p.box((-2.0, y, 0.42), (4.0, 0.28, 0.06), (120, 120, 116))
    table(p, -2.1, -0.45, 4.2, 0.9, 0.78, (176, 170, 156))
    for x in (-1.5, -0.3, 0.9):
        p.box((x, -0.3, 0.79), (0.45, 0.32, 0.03), (150, 150, 140))  # trays
    if sauce:
        p.cyl((1.7, -0.1, 0.79), 0.07, 0.32, RED)
        p.cyl((1.7, -0.1, 1.11), 0.03, 0.07, (230, 210, 60))
        p.cyl((1.85, 0.12, 0.79), 0.07, 0.26, (200, 70, 30))
    return p


def chow_line():
    p = Prop()
    p.box((-2.0, -0.5, 0), (4.0, 1.0, 0.95), STEEL)  # counter, along the wall
    p.box((-2.05, -0.55, 0.95), (4.1, 1.1, 0.06), STEEL_LT)
    foods = [(196, 150, 60), (120, 140, 60), (176, 96, 60), (220, 200, 150), (150, 100, 70)]
    for i, x in enumerate((-1.8, -1.0, -0.2, 0.6, 1.4)):  # food pans
        p.box((x, -0.35, 0.97), (0.55, 0.7, 0.04), (90, 90, 92))
        p.flat([(x + 0.05, -0.3), (x + 0.5, -0.3), (x + 0.5, 0.3), (x + 0.05, 0.3)], 1.02, foods[i], ink=None)
    for x in (-2.0, 1.95):  # sneeze guard posts
        p.box((x, -0.05, 1.0), (0.06, 0.06, 0.55), STEEL_DK)
    p.box((-2.0, -0.25, 1.55), (4.0, 0.5, 0.04), GLASS_LT)
    p.box((-1.6, 0.52, 0.96), (3.2, 0.02, 0.03), STEEL_DK)  # tray rail
    return p

def tv_set():
    p = Prop()
    p.box((-0.6, -0.35, 0), (1.2, 0.7, 0.55), WOOD)  # cabinet
    p.poly([(-0.5, 0.36, 0.08), (0.5, 0.36, 0.08), (0.5, 0.36, 0.47), (-0.5, 0.36, 0.47)], WOOD_DK, lit=(0, 1, 0))
    p.box((-0.45, -0.3, 0.55), (0.9, 0.6, 0.65), (58, 58, 60))  # CRT
    p.poly([(-0.38, 0.31, 0.62), (0.3, 0.31, 0.62), (0.3, 0.31, 1.13), (-0.38, 0.31, 1.13)], (52, 70, 78), lit=(0, 1, 0))
    p.poly([(-0.3, 0.32, 0.7), (0.0, 0.32, 0.7), (0.0, 0.32, 0.95), (-0.3, 0.32, 0.95)], (88, 112, 120), ink=None, lit=(0, 1, 0))
    for z in (0.75, 0.9):
        p.disc((0.37, 0.32, z), (1, 0, 0), (0, 0, 1), 0.04, (140, 140, 140), ink=None, lit=(0, 1, 0))
    p.line((0.0, 0.0, 1.2), (-0.3, 0.2, 1.65), STEEL_DK)
    p.line((0.0, 0.0, 1.2), (0.3, -0.15, 1.7), STEEL_DK)
    return p


def microwave():
    p = Prop()
    table(p, -0.6, -0.4, 1.2, 0.8, 0.8, (150, 146, 136))
    p.box((-0.4, -0.3, 0.8), (0.8, 0.55, 0.45), (160, 162, 160))
    p.poly([(-0.34, 0.26, 0.86), (0.18, 0.26, 0.86), (0.18, 0.26, 1.19), (-0.34, 0.26, 1.19)], (46, 52, 56), lit=(0, 1, 0))
    p.poly([(0.22, 0.26, 0.86), (0.36, 0.26, 0.86), (0.36, 0.26, 1.19), (0.22, 0.26, 1.19)], (90, 92, 94), lit=(0, 1, 0))
    p.box((0.27, 0.25, 1.1), (0.06, 0.02, 0.05), (90, 200, 90))
    return p


def pool_table():
    p = Prop()
    legs(p, -1.1, -0.6, 1.0, 0.5, 0.7, WOOD_DK, t=0.14)
    p.box((-1.25, -0.72, 0.62), (2.5, 1.44, 0.16), WOOD)
    p.flat([(-1.08, -0.56), (1.08, -0.56), (1.08, 0.56), (-1.08, 0.56)], 0.79, GREEN_FELT)
    for (x, y), c in zip([(0.5, 0.0), (0.62, 0.08), (0.62, -0.08), (0.74, 0.0), (-0.6, 0.1)],
                         [RED, YELLOW, (40, 60, 160), BLACK, (230, 230, 220)]):
        p.cyl((x, y, 0.79), 0.05, 0.05, c, ink=None)
    p.line((-0.7, 0.15, 0.85), (-1.9, 0.6, 1.0), (176, 140, 90), width=2.4)
    return p


def game_table(kind):
    p = Prop()
    p.box((-0.5, -0.95, 0), (0.6, 0.4, 0.45), WOOD_DK)  # stool
    table(p, -0.6, -0.5, 1.2, 1.0, 0.75, WOOD)
    if kind == "risk":
        p.flat([(-0.45, -0.38), (0.45, -0.38), (0.45, 0.38), (-0.45, 0.38)], 0.76, (190, 176, 130))
        rng = random.Random(3)
        for _ in range(9):
            x, y = rng.uniform(-0.38, 0.32), rng.uniform(-0.3, 0.26)
            p.box((x, y, 0.76), (0.06, 0.06, 0.06), rng.choice([RED, (40, 60, 160), YELLOW, OLIVE]), ink=None)
        p.flat([(-0.3, -0.25), (-0.05, -0.3), (0.0, -0.05), (-0.25, 0.05)], 0.765, (110, 140, 80), ink=None)
        p.flat([(0.05, 0.0), (0.3, -0.05), (0.32, 0.22), (0.1, 0.25)], 0.765, (150, 120, 80), ink=None)
    else:
        p.flat([(-0.5, -0.4), (0.5, -0.4), (0.5, 0.4), (-0.5, 0.4)], 0.76, GREEN_FELT)
        for x, y in ((-0.25, -0.15), (0.1, 0.1), (0.25, -0.2), (-0.1, 0.2)):
            p.flat([(x, y), (x + 0.12, y), (x + 0.12, y + 0.17), (x, y + 0.17)], 0.77, (236, 232, 222))
        for i in range(3):
            p.cyl((0.3, 0.2, 0.76 + i * 0.03), 0.05, 0.03, RED, ink=None)
    return p


def bench():
    p = Prop()
    for y in (-0.8, 0.7):
        p.box((-0.3, y, 0), (0.6, 0.1, 0.42), STEEL_DK)
    for i in range(3):
        p.box((-0.3 + i * 0.2, -0.95, 0.42), (0.16, 1.9, 0.05), WOOD)
    p.box((-0.32, -0.9, 0.42), (0.06, 0.08, 0.45), STEEL_DK)
    p.box((-0.32, 0.82, 0.42), (0.06, 0.08, 0.45), STEEL_DK)
    p.box((-0.34, -0.95, 0.65), (0.06, 1.9, 0.12), WOOD, axes=((1, 0, 0), (0, 1, 0), (-0.25, 0, 1)))
    p.box((-0.34, -0.95, 0.82), (0.06, 1.9, 0.12), WOOD, axes=((1, 0, 0), (0, 1, 0), (-0.25, 0, 1)))
    return p


def chair():
    p = Prop()
    legs(p, -0.22, -0.22, 0.16, 0.16, 0.45, STEEL_DK, t=0.05)
    p.box((-0.25, -0.25, 0.45), (0.5, 0.5, 0.07), (64, 70, 82))
    p.box((-0.28, -0.25, 0.5), (0.06, 0.5, 0.5), (64, 70, 82))
    return p


def side_table():
    p = Prop()
    table(p, -0.7, -0.45, 1.4, 0.9, 0.75, (150, 136, 110))
    p.cyl((0.2, 0.0, 0.76), 0.06, 0.1, (220, 220, 214))
    p.cyl((-0.3, 0.1, 0.76), 0.06, 0.1, RED)
    return p


def flagpole():
    p = Prop()
    p.box((-0.8, -0.8, 0), (1.6, 1.6, 0.35), (150, 148, 140))  # planter
    p.flat([(-0.68, -0.68), (0.68, -0.68), (0.68, 0.68), (-0.68, 0.68)], 0.36, (70, 60, 44))
    for x, y in ((-0.45, -0.45), (0.45, -0.45), (-0.45, 0.45), (0.45, 0.45), (0.0, 0.5), (0.5, 0.0)):
        p.cyl((x, y, 0.36), 0.2, 0.22, (66, 104, 52))  # shrubs
    p.cyl((0.0, 0.0, 0.2), 0.05, 4.4, STEEL_LT)
    p.cyl((0.0, 0.0, 4.6), 0.09, 0.08, YELLOW)
    # The flag, hanging still: stripes on a panel along v.
    for i in range(7):
        c = RED if i % 2 == 0 else (230, 228, 220)
        z = 4.45 - i * 0.12
        p.poly([(0.02, 0.06, z), (0.02, 1.4, z - 0.05), (0.02, 1.4, z - 0.17), (0.02, 0.06, z - 0.12)], c,
               ink=None, lit=(1, 0, 0))
    p.poly([(0.03, 0.06, 4.45), (0.03, 0.65, 4.43), (0.03, 0.65, 4.07), (0.03, 0.06, 4.09)], (40, 54, 110),
           ink=None, lit=(1, 0, 0))
    p.line((0.02, 0.06, 4.45), (0.02, 1.4, 4.4), (60, 30, 30), width=1)
    return p


def fountain():
    p = Prop()
    p.box((-0.3, -0.3, 0), (0.6, 0.6, 0.85), STEEL)
    p.box((-0.38, -0.38, 0.85), (0.76, 0.76, 0.12), STEEL_LT)
    p.flat([(-0.26, -0.26), (0.26, -0.26), (0.26, 0.26), (-0.26, 0.26)], 0.98, (90, 120, 140))
    p.cyl((0.0, 0.0, 0.98), 0.04, 0.1, STEEL_DK)
    p.poly([(-0.1, 0.31, 0.3), (0.1, 0.31, 0.3), (0.1, 0.31, 0.5), (-0.1, 0.31, 0.5)], STEEL_DK, lit=(0, 1, 0))
    return p


def phone_stand():
    p = Prop()
    p.box((-0.15, -0.15, 0), (0.3, 0.3, 1.0), STEEL_DK)  # post
    p.box((-0.3, -0.35, 1.0), (0.6, 0.7, 0.8), (66, 76, 70))  # hood
    p.box((-0.18, -0.15, 1.15), (0.36, 0.3, 0.5), BLACK)  # phone body
    p.box((0.18, -0.08, 1.45), (0.08, 0.16, 0.25), (54, 54, 56))  # handset
    p.line((0.26, 0.0, 1.45), (0.24, 0.05, 1.2), (30, 30, 30))
    p.box((-0.1, 0.16, 1.4), (0.2, 0.01, 0.2), (150, 150, 140))
    return p


def medal_frame():
    p = Prop()
    p.box((-0.05, -0.35, 0), (0.1, 0.1, 1.0), WOOD_DK)  # easel legs
    p.box((-0.05, 0.25, 0), (0.1, 0.1, 1.0), WOOD_DK)
    p.box((-0.07, -0.45, 0.9), (0.08, 0.9, 0.75), WOOD)
    p.poly([(0.02, -0.36, 0.98), (0.02, 0.36, 0.98), (0.02, 0.36, 1.57), (0.02, -0.36, 1.57)], (40, 52, 90), lit=(1, 0, 0))
    p.poly([(0.03, -0.06, 1.42), (0.03, 0.06, 1.42), (0.03, 0.06, 1.25), (0.03, -0.06, 1.25)], RED, ink=None, lit=(1, 0, 0))
    p.disc((0.035, 0.0, 1.17), (0, 1, 0), (0, 0, 1), 0.11, (196, 140, 60), lit=(1, 0, 0))
    return p


def guard_booth():
    p = Prop()
    p.box((-0.9, -0.9, 0), (1.8, 1.8, 0.2), (150, 148, 140))
    p.box((-0.8, -0.8, 0.2), (1.6, 1.6, 1.0), (176, 170, 150))
    for side in ((0.81, -0.6, 0.81, 0.6), (-0.6, 0.81, 0.6, 0.81)):
        x0, y0, x1, y1 = side
        n = (1, 0, 0) if x0 == x1 else (0, 1, 0)
        p.poly([(x0, y0, 1.25), (x1, y1, 1.25), (x1, y1, 1.95), (x0, y0, 1.95)], GLASS, lit=n)
    p.box((-0.8, -0.8, 1.2), (0.05, 1.6, 0.8), (176, 170, 150))
    p.box((-0.8, -0.8, 1.2), (1.6, 0.05, 0.8), (176, 170, 150))
    p.box((0.78, -0.8, 1.2), (0.05, 0.12, 0.8), (176, 170, 150))
    p.box((-0.8, 0.78, 1.2), (0.12, 0.05, 0.8), (176, 170, 150))
    p.box((-1.0, -1.0, 2.0), (2.0, 2.0, 0.18), OLIVE_DK)  # roof
    p.box((0.81, 0.1, 0.9), (0.02, 0.4, 0.15), YELLOW)
    return p


def gate_barrier():
    p = Prop()
    p.box((-0.3, -0.3, 0), (0.6, 0.6, 1.0), (196, 176, 60))  # post
    p.box((-0.32, -0.32, 0.6), (0.64, 0.64, 0.12), BLACK)
    for i in range(8):  # the arm, red and white bands, across the road (along v)
        c = RED if i % 2 == 0 else (226, 222, 214)
        p.box((-0.07, 0.3 + i * 0.45, 0.82), (0.14, 0.45, 0.14), c, ink=(40, 30, 30))
    p.box((-0.1, 3.75, 0), (0.2, 0.2, 0.82), STEEL_DK)  # rest
    for y in (-1.3, 4.2):  # jersey barriers either side of the lane
        p.box((-0.3, y, 0), (0.6, 0.9, 0.7), (170, 166, 156))
    p.box((-0.6, -0.6, 0), (0.1, 0.1, 1.5), STEEL_DK)  # STOP sign
    p.disc((-0.48, -0.55, 1.6), (0, 1, 0), (0, 0, 1), 0.28, RED, lit=(1, 0, 0), n=8)
    return p


def memorial_wall():
    p = Prop()
    p.box((-0.4, -1.6, 0), (0.8, 3.2, 0.25), (110, 108, 104))  # plinth
    p.box((-0.2, -1.5, 0.25), (0.35, 3.0, 1.55), STONE)
    for z in (0.5, 0.7, 0.9, 1.1, 1.3, 1.5):  # names
        for y0 in (-1.35, -0.4, 0.55):
            p.poly([(0.16, y0, z), (0.16, y0 + 0.75, z), (0.16, y0 + 0.75, z + 0.05), (0.16, y0, z + 0.05)],
                   (176, 172, 150), ink=None, lit=(1, 0, 0))
    p.cyl((0.35, -1.1, 0.25), 0.12, 0.12, (60, 90, 50))  # wreath pot
    p.cyl((0.35, -1.1, 0.37), 0.08, 0.15, RED)
    return p


def mirror():
    p = Prop()
    p.box((-0.3, -0.6, 0), (0.6, 0.15, 0.08), STEEL_DK)
    p.box((-0.3, 0.45, 0), (0.6, 0.15, 0.08), STEEL_DK)
    p.box((-0.06, -0.62, 0.05), (0.12, 1.24, 1.9), STEEL_DK)
    p.poly([(0.07, -0.52, 0.2), (0.07, 0.52, 0.2), (0.07, 0.52, 1.85), (0.07, -0.52, 1.85)], (150, 186, 200), lit=(1, 0, 0))
    p.poly([(0.08, -0.4, 1.3), (0.08, -0.1, 1.75), (0.08, 0.0, 1.75), (0.08, -0.3, 1.3)], (210, 228, 232), ink=None, lit=(1, 0, 0))
    return p


def lost_found_box():
    p = Prop()
    p.box((-0.5, -0.4, 0), (1.0, 0.8, 0.6), CARDBOARD)
    p.box((-0.5, -0.4, 0.6), (1.0, 0.05, 0.35), (186, 148, 100), axes=((1, 0, 0), _norm((0, -0.5, 1)), (0, 1, 0)))
    p.box((-0.3, -0.2, 0.55), (0.35, 0.3, 0.18), OLIVE)  # a cap
    p.box((0.05, 0.0, 0.55), (0.3, 0.25, 0.12), (60, 60, 140))  # a shirt
    p.cyl((0.25, -0.2, 0.6), 0.06, 0.25, STEEL_LT)  # a water bottle
    p.poly([(-0.3, 0.41, 0.2), (0.3, 0.41, 0.2), (0.3, 0.41, 0.4), (-0.3, 0.41, 0.4)], (226, 222, 210), lit=(0, 1, 0))
    return p


def medical_scale():
    p = Prop()
    p.box((-0.35, -0.35, 0), (0.7, 0.7, 0.12), STEEL_LT)
    p.box((-0.3, -0.3, 0.12), (0.2, 0.2, 1.4), STEEL)
    p.box((-0.32, -0.6, 1.4), (0.08, 1.0, 0.1), STEEL_LT)  # beam
    p.box((-0.33, 0.0, 1.38), (0.1, 0.12, 0.14), BLACK)  # weight
    p.box((-0.33, -0.4, 1.38), (0.1, 0.08, 0.14), BLACK)
    p.box((-0.24, -0.25, 1.52), (0.06, 0.06, 0.5), STEEL)  # height rod
    return p


def track_sign():
    p = Prop()
    p.box((-0.08, -0.08, 0), (0.16, 0.16, 1.8), WOOD_DK)
    p.box((-0.05, -0.55, 1.2), (0.1, 1.1, 0.6), (226, 222, 210))
    for i, z in enumerate((1.3, 1.45, 1.6)):
        p.poly([(0.06, -0.45, z), (0.06, 0.45, z), (0.06, 0.45, z + 0.07), (0.06, -0.45, z + 0.07)],
               [RED, (40, 60, 140), BLACK][i], ink=None, lit=(1, 0, 0))
    return p


def river_gauge():
    p = Prop()
    p.box((-0.1, -0.1, -0.3), (0.2, 0.2, 2.3), WOOD_DK)
    p.box((0.1, -0.2, 0.0), (0.04, 0.4, 1.9), (230, 228, 220))
    for i in range(10):
        z = 0.1 + i * 0.18
        w = 0.3 if i % 2 == 0 else 0.15
        c = RED if i >= 7 else BLACK
        p.poly([(0.15, -0.18, z), (0.15, -0.18 + w, z), (0.15, -0.18 + w, z + 0.05), (0.15, -0.18, z + 0.05)],
               c, ink=None, lit=(1, 0, 0))
    return p


def photo_frame():
    """A filing cabinet with a framed photo on it, beside Kell's desk."""
    p = Prop()
    p.box((-0.3, -0.3, 0), (0.6, 0.6, 0.8), OLIVE_DK)
    for z in (0.1, 0.45):
        p.poly([(-0.22, 0.31, z), (0.22, 0.31, z), (0.22, 0.31, z + 0.28), (-0.22, 0.31, z + 0.28)], OLIVE, lit=(0, 1, 0))
        p.box((-0.06, 0.31, z + 0.2), (0.12, 0.03, 0.03), STEEL_LT)
    p.box((-0.15, -0.05, 0.8), (0.3, 0.06, 0.38), WOOD, axes=((1, 0, 0), _norm((0, 1, 0.3)), (0, 0, 1)))
    p.poly([(-0.11, 0.02, 0.86), (0.11, 0.02, 0.86), (0.11, 0.02, 1.13), (-0.11, 0.02, 1.13)], (190, 170, 130), ink=None, lit=(0, 1, 0))
    return p


def printer():
    p = Prop()
    p.box((-0.35, -0.35, 0), (0.7, 0.7, 0.7), STEEL_DK)
    p.box((-0.3, -0.3, 0.7), (0.6, 0.6, 0.3), (196, 196, 190))
    p.box((-0.2, 0.0, 0.95), (0.4, 0.35, 0.03), (240, 240, 236))
    p.box((-0.18, 0.05, 0.98), (0.36, 0.3, 0.03), (236, 236, 230))
    p.box((0.15, -0.25, 1.0), (0.1, 0.12, 0.02), (90, 200, 90))
    return p


def partition():
    """A cubicle partition with a yellow sticky note."""
    p = Prop()
    p.box((-0.8, -0.06, 0), (1.6, 0.12, 1.2), (102, 108, 112))
    p.box((-0.82, -0.07, 1.2), (1.64, 0.14, 0.05), STEEL_DK)
    p.poly([(0.1, 0.07, 0.8), (0.3, 0.07, 0.8), (0.3, 0.07, 1.0), (0.1, 0.07, 1.0)], YELLOW, lit=(0, 1, 0))
    return p


def doorframe(axis, kind="plain"):
    """A door frame across a two-tile gap, standing above the low cutaway
    walls. `axis` "u": the gap runs along x (the anchor is its first tile),
    "v": along y. `kind`: "plain" (wood), "exit" (an outside door, with a
    green EXIT light) or "scif" (steel, a red band and a keypad)."""
    p = Prop()
    t = TILE_M
    a0, a1 = -0.5 * t, 1.5 * t
    w, deep, tall = 0.2, 0.36, 1.9
    frame = STEEL_DK if kind == "scif" else (104, 80, 56)
    trim = (150, 150, 146)

    def span(lo, hi, z0, dz, d, color, off=0.0):
        if axis == "u":
            p.box((lo, -d / 2 + off, z0), (hi - lo, d, dz), color)
        else:
            p.box((-d / 2 + off, lo, z0), (d, hi - lo, dz), color)

    if axis == "u":
        p.flat([(a0, -0.3), (a1, -0.3), (a1, 0.3), (a0, 0.3)], 0.01, trim)
    else:
        p.flat([(-0.3, a0), (0.3, a0), (0.3, a1), (-0.3, a1)], 0.01, trim)
    span(a0, a0 + w, 0, tall, deep, frame)
    span(a1 - w, a1, 0, tall, deep, frame)
    span(a0, a1, tall, 0.16, deep, frame)
    mid = (a0 + a1) / 2
    if kind == "exit":
        span(mid - 0.35, mid + 0.35, tall + 0.16, 0.24, 0.2, (40, 150, 70))
    elif kind == "scif":
        span(a0 + w, a1 - w, tall - 0.12, 0.12, deep + 0.02, RED)
        span(a1 - w - 0.02, a1 - w, 1.0, 0.3, 0.2, BLACK, off=deep / 2)
    return p


PROPS = {
    "humvee": humvee,
    "helicopter": helicopter,
    "m903_launcher": m903,
    "patriot_radar": patriot_radar,
    "drone_airframe": drone,
    "drone_wreck": drone_wreck,
    "pump": pump,
    "washer": washer,
    "shelf": shelf,
    "ammo_crates": ammo_crates,
    "mess_table": mess_table,
    "mess_table_sauce": lambda: mess_table(sauce=True),
    "chow_line": chow_line,
    "tv_set": tv_set,
    "microwave": microwave,
    "pool_table": pool_table,
    "risk_table": lambda: game_table("risk"),
    "card_table": lambda: game_table("cards"),
    "bench": bench,
    "chair": chair,
    "side_table": side_table,
    "flagpole": flagpole,
    "fountain": fountain,
    "phone_stand": phone_stand,
    "medal_frame": medal_frame,
    "guard_booth": guard_booth,
    "gate_barrier": gate_barrier,
    "memorial_wall": memorial_wall,
    "mirror": mirror,
    "lost_found_box": lost_found_box,
    "medical_scale": medical_scale,
    "track_sign": track_sign,
    "river_gauge": river_gauge,
    "photo_frame": photo_frame,
    "printer": printer,
    "partition": partition,
    "doorframe_u": lambda: doorframe("u"),
    "doorframe_v": lambda: doorframe("v"),
    "doorframe_u_exit": lambda: doorframe("u", "exit"),
    "doorframe_v_exit": lambda: doorframe("v", "exit"),
    "doorframe_u_scif": lambda: doorframe("u", "scif"),
}


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    sheet_path = None
    if "--sheet" in sys.argv:
        sheet_path = sys.argv[sys.argv.index("--sheet") + 1]
        args = [a for a in args if a != sheet_path]
    names = args or list(PROPS)
    images = []
    for name in names:
        img = PROPS[name]().render(seed=zlib.crc32(name.encode()))
        img.save(OUT / f"{name}.png")
        images.append((name, img))
        print(f"{name}.png {img.size[0]}x{img.size[1]}")
    if sheet_path:
        cell = 260
        cols = 8
        rows = (len(images) + cols - 1) // cols
        sheet = Image.new("RGBA", (cols * cell, rows * cell), (96, 96, 92, 255))
        dr = ImageDraw.Draw(sheet)
        for i, (name, img) in enumerate(images):
            k = min(1.0, (cell - 20) / max(img.size))
            im = img.resize((max(1, int(img.size[0] * k)), max(1, int(img.size[1] * k))), Image.LANCZOS)
            x, y = (i % cols) * cell, (i // cols) * cell
            sheet.alpha_composite(im, (x + (cell - im.size[0]) // 2, y + (cell - 14 - im.size[1]) // 2))
            dr.text((x + 4, y + cell - 14), name, fill=(255, 255, 255, 255))
        sheet.save(sheet_path)
    return 0


if __name__ == "__main__":
    sys.exit(main())

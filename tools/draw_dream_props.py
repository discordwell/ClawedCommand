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

from PIL import Image, ImageDraw, ImageFilter

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "assets/sprites/dream"
# What lies on a prop or on the floor and is nothing by itself: cans, the red on
# the map, light.
OVERLAY = ROOT / "assets/sprites/overlay"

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
    # The flag at half-staff, hanging still: stripes on a panel along v.
    for i in range(7):
        c = RED if i % 2 == 0 else (230, 228, 220)
        z = 2.95 - i * 0.12
        p.poly([(0.02, 0.06, z), (0.02, 1.4, z - 0.05), (0.02, 1.4, z - 0.17), (0.02, 0.06, z - 0.12)], c,
               ink=None, lit=(1, 0, 0))
    p.poly([(0.03, 0.06, 2.95), (0.03, 0.65, 2.93), (0.03, 0.65, 2.57), (0.03, 0.06, 2.59)], (40, 54, 110),
           ink=None, lit=(1, 0, 0))
    p.line((0.02, 0.06, 2.95), (0.02, 1.4, 2.9), (60, 30, 30), width=1)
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


def door(axis):
    """The two leaves of a shut door, in the frame `doorframe` draws: steel, a
    small window in each, a bar to push, and a red lamp above."""
    p = Prop()
    a0, a1, tall = -0.5 * TILE_M + 0.2, 1.5 * TILE_M - 0.2, 1.9
    mid = (a0 + a1) / 2
    leaf = (112, 122, 130)

    def face(lo, hi, z0, z1, color, ink=True):
        """A panel on the side that faces the viewer."""
        if axis == "u":
            p.poly([(lo, 0.08, z0), (hi, 0.08, z0), (hi, 0.08, z1), (lo, 0.08, z1)], color, ink, lit=(0, 1, 0))
        else:
            p.poly([(0.08, lo, z0), (0.08, hi, z0), (0.08, hi, z1), (0.08, lo, z1)], color, ink, lit=(1, 0, 0))

    for lo, hi in ((a0, mid), (mid, a1)):
        if axis == "u":
            p.box((lo, -0.07, 0.02), (hi - lo, 0.14, tall - 0.02), leaf)
        else:
            p.box((-0.07, lo, 0.02), (0.14, hi - lo, tall - 0.02), leaf)
        face(lo + 0.16, hi - 0.16, 1.25, 1.65, GLASS)
        face(lo + 0.1, hi - 0.1, 0.9, 0.99, STEEL_LT)
        face(lo + 0.04, hi - 0.04, 0.06, 0.3, STEEL_DK, ink=None)
    at = (mid - 0.14, 0.0, tall + 0.18) if axis == "u" else (0.0, mid - 0.14, tall + 0.18)
    p.box(at, (0.28, 0.16, 0.16) if axis == "u" else (0.16, 0.28, 0.16), (214, 52, 40))
    return p


def toilet(shut=False):
    """A cubicle, open to the front or with its door shut."""
    p = Prop()
    wall = (122, 138, 140)
    p.box((-0.72, -0.75, 0.1), (1.44, 0.06, 1.75), wall)  # back
    p.box((-0.72, -0.75, 0.1), (0.06, 1.4, 1.75), wall)  # left
    p.cyl((-0.02, -0.3, 0.0), 0.2, 0.42, WHITEISH)
    p.cyl((-0.02, -0.26, 0.42), 0.26, 0.06, (214, 216, 212))
    p.disc((-0.02, -0.26, 0.485), (1, 0, 0), (0, 1, 0), 0.15, (96, 132, 150))
    p.box((-0.26, -0.68, 0.4), (0.48, 0.2, 0.45), WHITEISH)
    p.box((0.66, -0.75, 0.1), (0.06, 0.5, 1.75), wall)  # right, cut away so that one sees in
    if shut:
        p.box((-0.68, 0.6, 0.15), (1.36, 0.06, 1.6), (88, 108, 114))
        p.box((0.36, 0.66, 0.95), (0.14, 0.02, 0.1), RED)
    return p


def basin():
    """A basin against the wall on the left, a mirror above it."""
    p = Prop()
    p.box((-0.62, -0.5, 1.05), (0.06, 1.0, 0.85), STEEL_DK)
    p.poly([(-0.55, -0.42, 1.12), (-0.55, 0.42, 1.12), (-0.55, 0.42, 1.83), (-0.55, -0.42, 1.83)], GLASS_LT, lit=(1, 0, 0))
    p.poly([(-0.54, -0.2, 1.2), (-0.54, 0.0, 1.2), (-0.54, 0.3, 1.75), (-0.54, 0.1, 1.75)], (196, 214, 218), ink=None, lit=(1, 0, 0))
    p.box((-0.5, -0.08, 0.0), (0.16, 0.16, 0.7), WHITEISH)
    p.box((-0.6, -0.42, 0.68), (0.62, 0.84, 0.18), (206, 208, 204))
    p.flat([(-0.46, -0.3), (-0.08, -0.3), (-0.08, 0.3), (-0.46, 0.3)], 0.865, (132, 158, 168))
    p.cyl((-0.52, 0.0, 0.86), 0.035, 0.18, STEEL_LT)
    return p


# ---- What is there only in the breaks, and how things look by then.

INK_BLUE = (52, 78, 158)
PAPER = (232, 228, 214)
CORVID = (38, 38, 50)


def on_wall(p, v, pts, color, width=1.8):
    """A pen stroke on an upright face that looks along +v: points are (u, z)."""
    for (u1, z1), (u2, z2) in zip(pts, pts[1:]):
        p.line((u1, v, z1), (u2, v, z2), color, width)


def ring(u, z, r, squash=1.0, n=14):
    return [(u + r * math.cos(2 * math.pi * i / n), z + r * squash * math.sin(2 * math.pi * i / n)) for i in range(n + 1)]


def doodle(p, v, kind, u, z, r=0.26):
    """One of the animals on the whiteboard: a head, as somebody draws who can't draw."""
    draw = lambda pts, w=1.9: on_wall(p, v, pts, INK_BLUE, w)
    dot_ = lambda du, dz: draw([(u + du - 0.02, z + dz), (u + du + 0.03, z + dz)], 3.0)
    if kind == "crow":
        draw(ring(u, z, r * 0.8))
        draw([(u + r * 0.7, z + r * 0.35), (u + r * 1.6, z), (u + r * 0.7, z - r * 0.3)])
        draw([(u - r * 0.5, z + r * 0.7), (u - r * 0.8, z + r * 1.2), (u - r * 0.1, z + r * 0.85)])
        dot_(0.06, 0.06)
        return
    draw(ring(u, z, r, 0.72 if kind == "frog" else 0.9))
    if kind in ("cat", "raccoon"):
        for side in (-1, 1):
            draw([(u + side * r * 0.9, z + r * 0.4), (u + side * r * 0.85, z + r * 1.45), (u + side * r * 0.25, z + r * 0.9)])
    if kind == "cat":
        for dz in (-0.02, -0.09):
            draw([(u - r * 1.5, z + dz * 1.5), (u - r * 0.5, z + dz)], 1.3)
            draw([(u + r * 1.5, z + dz * 1.5), (u + r * 0.5, z + dz)], 1.3)
    if kind == "raccoon":
        draw([(u - r * 0.85, z + 0.05), (u + r * 0.85, z + 0.05)], 6.5)
    if kind == "mouse":
        for side in (-1, 1):
            draw(ring(u + side * r * 0.95, z + r * 1.0, r * 0.62))
        draw([(u - 0.03, z - r * 0.35), (u + 0.04, z - r * 0.35)], 3.4)
    if kind == "badger":
        for side in (-1, 1):
            draw([(u + side * r * 0.35, z + r * 0.85), (u + side * r * 0.4, z - r * 0.5)], 5.0)
    if kind == "frog":
        for side in (-1, 1):
            draw(ring(u + side * r * 0.62, z + r * 0.82, r * 0.36))
        draw([(u - r * 0.7, z - r * 0.2), (u, z - r * 0.42), (u + r * 0.7, z - r * 0.2)])
    if kind in ("cat", "mouse"):
        dot_(-r * 0.4, 0.05)
        dot_(r * 0.3, 0.05)


def whiteboard(*animals):
    """The Strait on a whiteboard, and who has been drawn on it by now."""
    p = Prop()
    for u in (-1.75, 1.67):
        p.box((u, -0.05, 0), (0.08, 0.1, 2.15), STEEL_DK)
    p.box((-1.85, -0.04, 0.45), (3.7, 0.08, 1.75), STEEL_LT)
    p.poly([(-1.78, 0.05, 0.52), (1.78, 0.05, 0.52), (1.78, 0.05, 2.13), (-1.78, 0.05, 2.13)], (236, 238, 236), lit=(0, 1, 0))
    on_wall(p, 0.06, [(-1.7, 1.95), (-0.9, 2.02), (-0.1, 1.9), (0.6, 2.03), (1.7, 1.93)], (150, 150, 146), 1.6)
    on_wall(p, 0.06, [(-1.7, 0.66), (-0.8, 0.6), (0.0, 0.72), (0.9, 0.6), (1.7, 0.7)], (150, 150, 146), 1.6)
    spots = [(-1.3, 1.62), (-0.5, 1.62), (0.42, 1.58), (1.27, 1.62), (-0.9, 0.9), (-0.05, 0.9)]
    for (u, z), kind in zip(spots, animals):
        doodle(p, 0.06, kind, u, z)
    p.box((-0.5, 0.03, 0.45), (1.0, 0.12, 0.03), STEEL_DK)
    p.box((-0.1, 0.07, 0.48), (0.22, 0.05, 0.05), INK_BLUE)
    return p


def photo_down():
    """Kell's filing cabinet with the photo on its face."""
    p = photo_frame()
    p.polys = p.polys[:-4] if len(p.polys) > 12 else p.polys
    p.box((-0.18, -0.15, 0.8), (0.38, 0.3, 0.05), WOOD_DK)
    return p


def log_stand():
    """A lectern with an open book and a pencil on a string."""
    p = Prop()
    p.box((-0.3, -0.3, 0), (0.6, 0.6, 0.06), STEEL_DK)
    p.box((-0.06, -0.06, 0.06), (0.12, 0.12, 0.95), STEEL)
    slope = (_norm((1, 0, -0.45)), (0, 1, 0), _norm((0.45, 0, 1)))
    p.box((-0.36, -0.48, 1.2), (0.72, 0.96, 0.05), WOOD, axes=slope)
    p.box((-0.3, -0.42, 1.25), (0.58, 0.41, 0.04), PAPER, axes=slope)
    p.box((-0.3, 0.01, 1.25), (0.58, 0.41, 0.04), PAPER, axes=slope)
    for i in range(5):
        x = 0.1 * i - 0.14
        z = 1.25 - 0.045 * i
        p.line((x, -0.36, z), (x, -0.08, z), (120, 120, 116), 1.1)
        if i < 3:
            p.line((x, 0.08, z), (x, 0.34, z), (120, 120, 116), 1.1)
    p.line((0.36, 0.48, 1.0), (0.3, 0.5, 0.55), (90, 90, 90), 1.0)
    p.box((0.27, 0.48, 0.42), (0.04, 0.04, 0.16), YELLOW)
    return p


def desk_pen():
    """A side table with nothing on it but a pen."""
    p = Prop()
    table(p, -0.36, -0.3, 0.72, 0.6, 0.72, WOOD)
    p.box((-0.24, -0.1, 0.73), (0.44, 0.2, 0.015), PAPER)
    p.cyl((-0.2, 0.06, 0.78), 0.032, 0.3, INK_BLUE, axis=(1, -0.35, 0))
    p.cyl((0.08, -0.04, 0.78), 0.034, 0.1, YELLOW, axis=(1, -0.35, 0))
    return p


def co_table(what):
    """The Colonel's side table: pens and a thimble, and what has come to it."""
    p = Prop()
    table(p, -0.55, -0.4, 1.1, 0.8, 0.75, WOOD_DK)
    p.box((-0.4, -0.28, 0.76), (0.62, 0.5, 0.012), (62, 92, 70))  # blotter
    if what == "ink":
        p.disc((-0.05, 0.05, 0.775), (1, 0, 0), (0, 1, 0), 0.09, INK_BLUE, ink=None)
        p.disc((-0.22, -0.08, 0.775), (1, 0, 0), (0, 1, 0), 0.05, INK_BLUE, ink=None)
    for v in (-0.2, -0.1):
        p.box((-0.34, v, 0.775), (0.32, 0.03, 0.03), BLACK)
    if what == "envelope":
        p.box((-0.28, -0.05, 0.775), (0.5, 0.32, 0.02), PAPER)
        p.cyl((-0.03, 0.1, 0.795), 0.05, 0.1, STEEL_LT)
    else:
        p.cyl((0.36, -0.14, 0.76), 0.05, 0.1, STEEL_LT)
    if what == "biscuit":
        p.cyl((0.36, 0.24, 0.76), 0.11, 0.04, (190, 144, 84))
        p.box((0.4, 0.1, 0.77), (0.1, 0.1, 0.05), WOOD_DK)
    return p


def trays(stacks, laid):
    """The tray table in the mess: (height of each stack), and trays laid singly."""
    p = Prop()
    table(p, -1.5, -0.45, 3.0, 0.9, 0.75, STEEL_LT)
    for i, n in enumerate(stacks):
        for k in range(n):
            p.box((-1.4 + i * 0.57, -0.36, 0.78 + k * 0.05), (0.48, 0.62, 0.035), (176, 150, 92) if k % 2 else (192, 166, 108))
        if n:
            p.box((-1.24 + i * 0.57, -0.14, 0.78 + n * 0.05), (0.14, 0.2, 0.03), (240, 240, 236))
    for i in range(laid):
        u = 0.9 - 0.57 * i
        p.box((u, -0.36, 0.78), (0.48, 0.62, 0.035), (192, 166, 108))
        p.box((u + 0.16, -0.14, 0.815), (0.14, 0.2, 0.03), (240, 240, 236))
    return p


def sacks(n, tucked=False):
    """Mail sacks against the wall."""
    p = Prop()
    spots = [(-0.9, -0.3), (-0.25, -0.4), (0.4, -0.3), (-0.6, 0.25), (0.05, 0.2), (0.7, 0.25), (-0.55, -0.1), (0.1, -0.15), (0.6, -0.05)]
    for i, (u, v) in sorted(enumerate(spots[:n]), key=lambda s: (s[0] >= 6, s[1][0] + s[1][1])):
        z = 0.55 if i >= 6 else 0.0
        p.cyl((u, v, z), 0.3, 0.5, (164, 150, 112), n=12)
        p.cyl((u, v, z + 0.5), 0.13, 0.14, (140, 126, 92), n=10)
        p.line((u - 0.12, v + 0.14, z + 0.5), (u + 0.14, v - 0.1, z + 0.5), RED, 2.4)
    if tucked:
        p.poly([(-1.1, 0.5, 0.25), (0.95, 0.5, 0.25), (0.8, -0.1, 1.2), (-0.9, -0.1, 1.2)], (108, 118, 92), lit=(0, 0.6, 1))
        p.line((-1.03, 0.3, 0.57), (0.9, 0.3, 0.57), (150, 158, 126), 3.0)
    return p


def small_scale(grape=False):
    """A scale the size of a dinner plate, on a stool."""
    p = Prop()
    legs(p, -0.24, -0.24, 0.19, 0.19, 0.6, STEEL_DK)
    p.box((-0.3, -0.3, 0.6), (0.6, 0.6, 0.05), STEEL)
    p.box((-0.2, -0.2, 0.65), (0.4, 0.4, 0.12), WHITEISH)
    p.poly([(-0.1, 0.205, 0.68), (0.1, 0.205, 0.68), (0.1, 0.205, 0.75), (-0.1, 0.205, 0.75)], (60, 120, 70), lit=(0, 1, 0))
    p.cyl((0, 0, 0.77), 0.06, 0.05, STEEL_DK)
    p.cyl((0, 0, 0.82), 0.26, 0.03, STEEL_LT)
    if grape:
        p.cyl((0.0, 0.0, 0.85), 0.055, 0.08, (104, 60, 120), n=12)
    return p


def jacket():
    """A chair with a jacket over its back and a note pinned to it."""
    p = chair()
    p.box((-0.34, -0.36, 0.55), (0.16, 0.72, 0.62), (64, 82, 112))
    p.box((-0.3, -0.5, 0.5), (0.12, 0.16, 0.5), (56, 72, 100))
    p.box((-0.3, 0.34, 0.5), (0.12, 0.16, 0.5), (56, 72, 100))
    p.poly([(-0.17, -0.14, 0.78), (-0.17, 0.16, 0.78), (-0.17, 0.16, 1.02), (-0.17, -0.14, 1.02)], PAPER, lit=(1, 0, 0))
    for z in (0.95, 0.88):
        p.line((-0.16, -0.09, z), (-0.16, 0.11, z), BLACK, 1.4)
    return p


def crates(opened=False):
    """Plain crates with nothing written on them; later one is open and empty."""
    p = Prop()
    pale = (176, 156, 116)
    p.box((-0.95, -0.6, 0), (0.9, 0.9, 0.8), pale)
    p.box((0.05, -0.75, 0), (0.95, 0.85, 0.8), pale)
    p.box((-0.5, -0.65, 0.8), (0.9, 0.8, 0.7), pale)
    if not opened:
        p.box((-0.3, 0.3, 0), (0.95, 0.8, 0.7), pale)
        return p
    p.box((-0.4, 0.32, 0), (1.2, 0.95, 0.5), pale)
    p.flat([(-0.32, 0.4), (0.72, 0.4), (0.72, 1.19), (-0.32, 1.19)], 0.5, (84, 84, 90))
    for i, r in enumerate((0.12, 0.07, 0.1, 0.13, 0.11, 0.08)):  # six hollows, no two the same
        p.disc((-0.12 + 0.32 * (i % 3), 0.6 + 0.38 * (i // 3), 0.505), (1, 0, 0), (0, 1, 0), r, (38, 38, 44), ink=None)
    p.box((0.95, 0.3, 0), (0.08, 0.95, 1.15), pale)  # the lid
    return p


def blankets():
    """Four piles of ten, each the size of a hand towel."""
    p = Prop()
    p.box((-0.8, -0.35, 0), (1.6, 0.7, 0.35), WOOD)
    for i in range(4):
        for k in range(10):
            p.box((-0.72 + i * 0.38, -0.17, 0.35 + k * 0.035), (0.3, 0.32, 0.032), [(196, 178, 120), (184, 166, 110)][k % 2])
    return p


def stall_door(level):
    """A bathroom stall with what people write on it."""
    p = Prop()
    p.box((-0.75, -0.05, 0.0), (0.12, 0.1, 1.9), STEEL)
    p.box((0.63, -0.05, 0.0), (0.12, 0.1, 1.9), STEEL)
    p.box((-0.63, -0.03, 0.25), (1.26, 0.06, 1.55), (126, 140, 128))
    p.box((0.42, 0.03, 0.95), (0.12, 0.05, 0.06), STEEL_LT)
    scrawl = lambda u, z, w, c, t=1.5: on_wall(p, 0.05, [(u + w * k / 6, z + (0.03 if k % 2 else -0.02)) for k in range(7)], c, t)
    scrawl(-0.5, 1.62, 0.5, BLACK)
    if level >= 2:
        scrawl(-0.42, 1.34, 0.8, (60, 62, 66), 2.2)
    if level >= 3:
        scrawl(-0.3, 1.14, 0.2, INK_BLUE, 1.8)
    if level >= 4:
        for i, (u, z) in enumerate([(0.1, 1.16), (-0.5, 0.98), (-0.15, 0.94), (0.1, 0.84), (-0.42, 0.76), (-0.12, 0.66), (0.2, 0.62), (-0.46, 0.54)]):
            scrawl(u, z, 0.2, [BLACK, RED, (40, 96, 62), INK_BLUE, (90, 60, 120)][i % 5], 1.8)
    return p


def mirror_towel():
    p = mirror()
    p.box((-0.1, -0.6, 1.9), (0.22, 1.2, 0.06), (206, 200, 184))
    p.poly([(0.11, -0.6, 0.55), (0.11, 0.6, 0.62), (0.11, 0.6, 1.95), (0.11, -0.6, 1.95)], (206, 200, 184), lit=(1, 0, 0))
    for z in (0.74, 0.82):
        p.line((0.12, -0.58, z), (0.12, 0.58, z + 0.05), (110, 130, 160), 2.0)
    return p


def crow(z=0.0, *more):
    """A crow, `z` metres up; more of them at the given places along u. Those
    that sit on something stand a tile in front of it and are drawn a tile back."""
    p = Prop()
    v = -1.6 if z else 0.0
    for u in (0.0, *more):
        flip = -1 if u else 1
        p.line((u - 0.03, v, z), (u - 0.03, v, z + 0.1), BLACK, 1.6)
        p.line((u + 0.05, v, z), (u + 0.05, v, z + 0.1), BLACK, 1.6)
        p.poly([(u - flip * 0.4, v, z + 0.14), (u - flip * 0.16, v, z + 0.34), (u + flip * 0.14, v, z + 0.36), (u + flip * 0.16, v, z + 0.2), (u, v, z + 0.09)], CORVID)
        p.disc((u + flip * 0.17, v, z + 0.38), (1, 0, 0), (0, 0, 1), 0.1, CORVID)
        p.poly([(u + flip * 0.25, v, z + 0.42), (u + flip * 0.42, v, z + 0.36), (u + flip * 0.25, v, z + 0.34)], (96, 96, 100))
        p.disc((u + flip * 0.2, v, z + 0.41), (1, 0, 0), (0, 0, 1), 0.02, PAPER, ink=None)
    return p


def drums():
    """Fuel drums for a pump."""
    p = Prop()
    for u, v in ((-0.6, -0.5), (0.1, -0.5), (0.8, -0.5), (-0.6, 0.2), (0.1, 0.2), (0.8, 0.2)):
        p.cyl((u, v, 0), 0.31, 0.9, (132, 62, 48))
        p.cyl((u, v, 0.9), 0.05, 0.03, STEEL_LT, n=10)
    return p


def yellow_wall():
    """A length of wall that has been painted, and the tin."""
    p = Prop()
    p.box((-1.5, -0.08, 0), (3.0, 0.16, 1.5), (224, 192, 92))
    p.poly([(1.1, 0.085, 0), (1.5, 0.085, 0), (1.5, 0.085, 1.5), (1.3, 0.085, 1.5)], (150, 152, 150), ink=None, lit=(0, 1, 0))
    p.cyl((1.0, 0.55, 0), 0.18, 0.28, STEEL_LT)
    p.disc((1.0, 0.55, 0.285), (1, 0, 0), (0, 1, 0), 0.15, (224, 192, 92))
    return p


def spare_door():
    """A door in its plastic, leaning on something."""
    p = Prop()
    lean = ((1, 0, 0), _norm((0, 1, 0.12)), _norm((0, -0.22, 1)))
    p.box((-0.55, 0.1, 0), (1.1, 0.08, 2.1), (214, 190, 130), axes=lean)
    for z in (0.5, 1.1, 1.7):
        p.line((-0.55, 0.2 - 0.22 * z, z), (0.55, 0.2 - 0.22 * z, z + 0.12), (236, 240, 240), 2.6)
    return p


def cone():
    p = Prop()
    p.box((-0.22, -0.22, 0), (0.44, 0.44, 0.05), (196, 92, 40))
    for r, z, h, c in ((0.16, 0.05, 0.2, (214, 104, 44)), (0.12, 0.25, 0.12, PAPER), (0.08, 0.37, 0.2, (214, 104, 44))):
        p.cyl((0, 0, z), r, h, c, n=14)
    return p


def small_prints():
    """Wet prints of small hands, going somewhere."""
    p = Prop()
    wet = (58, 66, 74)
    for i in range(4):
        u, v = -0.9 + i * 0.55, 0.16 if i % 2 else -0.16
        p.disc((u, v, 0.0), (1, 0, 0), (0, 1, 0), 0.07, wet, ink=None, n=10)
        for k in range(5):
            a = -0.9 + 0.45 * k
            p.line((u + 0.05, v, 0.0), (u + 0.17 * math.cos(a) + 0.03, v + 0.17 * math.sin(a), 0.0), wet, 2.0)
    return p


def step_crate():
    """A crate to stand on."""
    p = Prop()
    p.box((-0.3, -0.25, 0), (0.6, 0.5, 0.3), WOOD)
    p.line((-0.3, 0.26, 0.15), (0.3, 0.26, 0.15), WOOD_DK, 1.6)
    return p


def milk_table():
    """The table with the hot sauce, and a glass of milk next to it."""
    p = mess_table(sauce=True)
    p.cyl((0.35, 0.1, 0.78), 0.07, 0.2, (240, 240, 236))
    return p


def notes(colors):
    """The partition at Vance's desk with what is stuck to it."""
    p = Prop()
    p.box((-0.8, -0.06, 0), (1.6, 0.12, 1.3), (102, 108, 112))
    p.box((-0.82, -0.07, 1.3), (1.64, 0.14, 0.05), STEEL_DK)
    for i, c in enumerate(colors):
        u, z = -0.68 + 0.36 * (i % 4), 1.02 - 0.28 * (i // 4)
        p.poly([(u, 0.07, z), (u + 0.24, 0.07, z), (u + 0.24, 0.07, z + 0.21), (u, 0.07, z + 0.21)], c, lit=(0, 1, 0))
        p.line((u + 0.04, 0.08, z + 0.11), (u + 0.2, 0.08, z + 0.11), BLACK, 1.2)
    return p


def packed_box():
    p = Prop()
    p.box((-0.4, -0.3, 0), (0.8, 0.6, 0.45), CARDBOARD)
    p.box((-0.1, -0.3, 0.45), (0.2, 0.6, 0.01), (206, 180, 130))
    p.poly([(-0.25, 0.305, 0.14), (0.25, 0.305, 0.14), (0.25, 0.305, 0.34), (-0.25, 0.305, 0.34)], PAPER, lit=(0, 1, 0))
    p.line((-0.18, 0.31, 0.24), (0.16, 0.31, 0.24), BLACK, 1.8)
    return p

def war_map(stage=None):
    """A map on a stand, seen from the desks. `stage` 1 to 4 draws only the red
    that has come onto it by then, to lie over the bare map."""
    p = Prop()
    z0, z1, y0, y1 = 0.75, 2.05, -1.0, 1.0
    if stage is not None:  # furniture is drawn 2 map pixels lower than what one can use
        z0, z1 = z0 + 0.044, z1 + 0.044

    def at(a, b):
        """A spot on the map: a to the right, b up, both 0 to 1."""
        return (0.05, y1 + (y0 - y1) * a, z0 + (z1 - z0) * b)

    def patch(points, color, ink=None):
        p.poly([at(*q) for q in points], color, ink, lit=None)

    if stage is None:
        for y in (-0.9, 0.82):
            p.box((-0.3, y, 0), (0.6, 0.08, 0.06), STEEL_DK)
            p.box((-0.04, y, 0), (0.08, 0.08, z0), STEEL_DK)
        p.box((-0.04, y0 - 0.06, z0 - 0.06), (0.08, y1 - y0 + 0.12, z1 - z0 + 0.12), STEEL_DK)
        patch([(0, 0), (1, 0), (1, 1), (0, 1)], (196, 196, 168))
        patch([(0, 0), (1, 0), (1, 0.16), (0.7, 0.24), (0.4, 0.14), (0, 0.26)], (120, 152, 170))  # the sea
        for row in (0.35, 0.55, 0.75):
            patch([(0.04, row), (0.96, row + 0.05), (0.96, row + 0.06), (0.04, row + 0.012)], (150, 150, 120))
        patch([(0.02, 0.5), (0.3, 0.58), (0.62, 0.5), (0.98, 0.6), (0.98, 0.635), (0.62, 0.535), (0.3, 0.615), (0.02, 0.535)], (46, 74, 130))
        for a, b in ((0.16, 0.36), (0.4, 0.4), (0.62, 0.34), (0.84, 0.42)):  # ours
            patch([(a, b), (a + 0.07, b), (a + 0.07, b + 0.08), (a, b + 0.08)], (46, 74, 130))
        return p
    patches = {
        1: [[(0.06, 0.96), (0.4, 0.96), (0.34, 0.8), (0.14, 0.78)]],
        2: [[(0.4, 0.96), (0.96, 0.96), (0.9, 0.78), (0.66, 0.7), (0.34, 0.8)], [(0.1, 0.78), (0.34, 0.8), (0.28, 0.64), (0.12, 0.66)]],
        3: [[(0.02, 0.7), (0.28, 0.64), (0.66, 0.7), (0.6, 0.5), (0.3, 0.46), (0.03, 0.5)]],
        4: [[(0.66, 0.72), (0.97, 0.8), (0.97, 0.3), (0.72, 0.3), (0.6, 0.5)], [(0.03, 0.5), (0.3, 0.46), (0.6, 0.5), (0.5, 0.26), (0.2, 0.24), (0.03, 0.34)]],
    }
    for points in patches[stage]:
        patch(points, (196, 40, 32), (110, 16, 14))
    return p


def big_screen(shows):
    """A screen on the back wall of the C2 floor, three and a half tiles wide: the
    strait with what was lost there, the list of who flew, or the sky."""
    p = Prop()
    u0, u1, z0, z1, v = -2.75, 2.75, 0.72, 2.75, -0.66

    def at(a, b):
        """A spot on it: a to the right, b up, both 0 to 1."""
        return (u0 + (u1 - u0) * a, v, z0 + (z1 - z0) * b)

    def patch(points, color, ink=None):
        p.poly([at(*q) for q in points], color, ink, lit=None)

    def rect(a, b, w, h, color):
        patch([(a, b), (a + w, b), (a + w, b + h), (a, b + h)], color)

    def cross(a, b, color, r=0.05):
        for k in (1, -1):
            patch([(a - r * 0.6, b - k * r * 1.5), (a - r * 0.35, b - k * r * 1.8), (a + r * 0.6, b + k * r * 1.5), (a + r * 0.35, b + k * r * 1.8)], color)

    p.box((u0 - 0.1, v - 0.12, z0 - 0.1), (u1 - u0 + 0.2, 0.1, z1 - z0 + 0.2), (38, 42, 50))
    night, line, ours, lost = (14, 32, 48), (62, 150, 168), (126, 214, 232), (238, 72, 54)
    patch([(0, 0), (1, 0), (1, 1), (0, 1)], night)
    for i in range(1, 8):
        rect(i / 8, 0, 0.004, 1, (24, 54, 74))
    for i in range(1, 4):
        rect(0, i / 4, 1, 0.008, (24, 54, 74))
    if shows == "strait":
        patch([(0, 1), (0, 0.72), (0.2, 0.64), (0.42, 0.74), (0.6, 0.6), (0.78, 0.68), (1, 0.56), (1, 1)], (40, 84, 78), line)
        patch([(0, 0), (0, 0.2), (0.3, 0.26), (0.52, 0.16), (0.74, 0.3), (1, 0.2), (1, 0)], (40, 84, 78), line)
        for i in range(6):  # the convoy, which did not sail
            rect(0.05 + 0.045 * i, 0.34, 0.028, 0.045, ours)
        for a, b in ((0.34, 0.58), (0.45, 0.62), (0.52, 0.5), (0.6, 0.54), (0.66, 0.44), (0.76, 0.56), (0.84, 0.46), (0.71, 0.62), (0.9, 0.52)):
            cross(a, b, lost)
    elif shows == "list":
        for row in range(8):
            y = 0.86 - row * 0.108
            gone = row not in (2, 7)
            rect(0.05, y, 0.16, 0.05, ours if not gone else (150, 62, 54))
            rect(0.26, y, 0.34 if row % 3 else 0.26, 0.05, (70, 120, 140))
            rect(0.72, y, 0.2, 0.06, lost if gone else (92, 200, 120))
    else:
        for r in (0.42, 0.29, 0.16):
            ring = [(0.5 + r * 0.9 * math.cos(t), 0.5 + r * 1.1 * math.sin(t)) for t in (2 * math.pi * i / 30 for i in range(30))]
            patch(ring, night, line)
        patch([(0.5, 0.5), (0.79, 0.84), (0.87, 0.7)], (46, 120, 122))
        for a, b, c in ((0.38, 0.66, lost), (0.3, 0.44, lost), (0.58, 0.72, ours), (0.64, 0.36, lost), (0.46, 0.3, lost)):
            rect(a, b, 0.022, 0.045, c)
    return p


def cans(n):
    """Empty cans on Kell's desk, to lie over it at the desk's own place."""
    p = Prop()
    rng = random.Random(7)
    spots = [(-0.34, 0.46), (-0.16, 0.5), (-0.5, 0.3), (0.44, 0.4), (0.3, 0.52), (-0.62, 0.48), (0.58, 0.24), (-0.3, 0.2), (0.14, 0.44)]
    for i, (x, y) in enumerate(spots[:n]):
        color = (62, 176, 92) if i % 3 else (226, 190, 60)
        if i % 4 == 3:  # fallen over
            p.cyl((x, y, 0.86), 0.055, 0.19, color, axis=(rng.uniform(0.4, 1), rng.uniform(-1, 1), 0))
        else:
            p.cyl((x, y, 0.8), 0.055, 0.19, color)
            p.cyl((x, y, 0.99), 0.035, 0.005, STEEL_LT, ink=None)
    return p


def trays(n):
    """Meals somebody put down beside Kell, none of them touched."""
    p = Prop()
    for i in range(n):
        x, y, z = (-0.3 + 0.05 * (i % 2), -0.35 + 0.04 * i, 0.12 * i)
        p.box((x, y, z), (0.6, 0.8, 0.05), (168, 110, 62))
        p.box((x + 0.06, y + 0.08, z + 0.05), (0.3, 0.3, 0.04), (226, 224, 214))
        p.box((x + 0.12, y + 0.14, z + 0.09), (0.16, 0.16, 0.05), [(150, 92, 48), (190, 150, 70), (126, 140, 70)][i % 3], ink=None)
        p.cyl((x + 0.46, y + 0.2, z + 0.05), 0.06, 0.1, (220, 220, 226))
        p.box((x + 0.1, y + 0.5, z + 0.05), (0.38, 0.16, 0.05), (206, 176, 110))
    return p


def cake(left):
    """A birthday cake on a small table: whole (1.0), or what is left of it."""
    p = Prop()
    table(p, -0.5, -0.5, 1.0, 1.0, 0.72, (196, 168, 96))  # a yellow paper cloth
    p.cyl((0.0, 0.0, 0.73), 0.42, 0.02, (232, 232, 226))
    icing, sponge = (246, 236, 238), (206, 150, 92)
    if left > 0.9:
        p.cyl((0.0, 0.0, 0.75), 0.34, 0.24, icing)
        for i in range(8):
            t = math.pi * i / 4
            p.cyl((0.25 * math.cos(t), 0.25 * math.sin(t), 0.99), 0.035, 0.03, (206, 60, 84), ink=None)
        for x, y in ((-0.1, 0.0), (0.04, -0.1), (0.08, 0.08), (-0.04, 0.12)):
            p.cyl((x, y, 0.99), 0.014, 0.16, (90, 140, 210), ink=None)
            p.cyl((x, y, 1.15), 0.02, 0.05, (255, 196, 70), ink=None)
    elif left > 0.1:
        arc = [(0.34 * math.cos(t), 0.34 * math.sin(t)) for t in (math.pi * (0.75 + i / 14) for i in range(15))]
        cut = (arc[-1], arc[0])
        p.poly([(x, y, 0.75) for x, y in cut] + [(x, y, 0.99) for x, y in reversed(cut)], sponge, lit=(1, 1, 0))
        p.flat(arc, 0.99, icing)
        for x, y in arc[3::4]:
            p.cyl((x * 0.74, y * 0.74, 0.99), 0.035, 0.03, (206, 60, 84), ink=None)
    else:
        for x, y in ((-0.1, 0.05), (0.12, -0.08), (0.05, 0.16)):
            p.box((x, y, 0.75), (0.06, 0.05, 0.03), sponge, ink=None)
    for x, y in ((0.3, -0.36), (-0.4, 0.34)):
        p.cyl((x, y, 0.73), 0.1, 0.015, (238, 238, 232))
    return p


def box_packed():
    """What somebody had on a desk, in a cardboard box with a plant on top."""
    p = Prop()
    p.box((-0.34, -0.28, 0), (0.68, 0.56, 0.44), CARDBOARD)
    p.flat([(-0.28, -0.22), (0.28, -0.22), (0.28, 0.22), (-0.28, 0.22)], 0.45, (84, 62, 40))
    p.box((-0.24, -0.18, 0.42), (0.22, 0.05, 0.3), WOOD)
    p.cyl((0.12, 0.0, 0.42), 0.1, 0.16, (168, 92, 58))
    for dx, dy in ((0.0, 0.0), (0.08, 0.06), (-0.07, 0.05)):
        p.cyl((0.12 + dx, dy, 0.56), 0.07, 0.2, (76, 128, 64))
    return p


def lamp_light():
    """Light on the floor under a desk lamp, at the scale 1."""
    img = Image.new("RGBA", (256, 128))
    px = img.load()
    for y in range(128):
        for x in range(256):
            d = math.hypot((x - 127.5) / 128, (y - 63.5) / 64)
            px[x, y] = (255, 214, 140, int(165 * max(0.0, 1 - d) ** 1.3))
    return img


def sunlight(slant, length, color, strength, wide=2.4, panes=3, blur=1.6):
    """The sun through a window in the wall at the back, at the scale 1: two
    tiles wide, `length` tiles into the room, `slant` tiles aside for each."""
    at = lambda a, b: ((a + slant * b - b) * 32, (a + slant * b + b) * 16)
    corners = [at(a, b) for a in (0, wide) for b in (0, length)]
    w = 2 * int(max(abs(x) for x, _ in corners) + 5 * blur)
    h = 2 * int(max(abs(y) for _, y in corners) + 5 * blur)
    light = Image.new("L", (w, h))
    dr = ImageDraw.Draw(light)
    steps = int(length * 8)
    for row in range(steps):  # fainter further in
        b0, b1 = length * row / steps, length * (row + 1) / steps
        for pane in (wide * 0.35 * i for i in range(panes)):
            broad = wide * 0.3 if panes > 1 else wide
            quad = [at(pane, b0), at(pane + broad, b0), at(pane + broad, b1), at(pane, b1)]
            dr.polygon([(x + w / 2, y + h / 2) for x, y in quad], fill=int(255 * strength * (1 - 0.65 * row / steps)))
    img = Image.new("RGBA", (w, h), color + (0,))
    img.putalpha(light.filter(ImageFilter.GaussianBlur(blur)))
    return img


# Light on the floor.
LIGHTS = {
    "lamp_light": lamp_light,
    "sun_morning": lambda: sunlight(0.45, 9, (255, 224, 150), 0.42),
    "sun_noon": lambda: sunlight(0.0, 4, (255, 252, 236), 0.5),
    "screen_light": lambda: sunlight(0.0, 3.0, (120, 196, 226), 0.26, 3.5, 1, 12),
    "sun_evening": lambda: sunlight(-0.4, 11, (255, 150, 66), 0.44),
}

PROPS = {
    "big_screen_strait": lambda: big_screen("strait"),
    "big_screen_list": lambda: big_screen("list"),
    "big_screen_sky": lambda: big_screen("sky"),
    "war_map": war_map,
    "war_red_1": lambda: war_map(1),
    "war_red_2": lambda: war_map(2),
    "war_red_3": lambda: war_map(3),
    "war_red_4": lambda: war_map(4),
    "cans_1": lambda: cans(1),
    "cans_3": lambda: cans(3),
    "cans_6": lambda: cans(6),
    "cans_9": lambda: cans(9),
    "trays_1": lambda: trays(1),
    "trays_2": lambda: trays(2),
    "trays_3": lambda: trays(3),
    "cake": lambda: cake(1.0),
    "cake_half": lambda: cake(0.5),
    "cake_gone": lambda: cake(0.0),
    "box_packed": box_packed,
    "door_u": lambda: door("u"),
    "door_v": lambda: door("v"),
    "toilet": toilet,
    "toilet_shut": lambda: toilet(shut=True),
    "basin": basin,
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
    "whiteboard_1": lambda: whiteboard("cat"),
    "whiteboard_2": lambda: whiteboard("cat", "crow", "mouse"),
    "whiteboard_3": lambda: whiteboard("cat", "crow", "mouse", "badger", "raccoon"),
    "whiteboard_4": lambda: whiteboard("cat", "crow", "mouse", "badger", "raccoon", "frog"),
    "photo_down": photo_down,
    "log_stand": log_stand,
    "desk_pen": desk_pen,
    "co_table": lambda: co_table(None),
    "co_table_ink": lambda: co_table("ink"),
    "co_table_biscuit": lambda: co_table("biscuit"),
    "co_table_envelope": lambda: co_table("envelope"),
    "trays_200": lambda: trays([10, 10, 10, 10, 10], 0),
    "trays_31": lambda: trays([12, 0, 0, 0, 0], 3),
    "trays_0": lambda: trays([14, 14, 0, 0, 0], 1),
    "sacks_6": lambda: sacks(6),
    "sacks_9": lambda: sacks(9),
    "sacks_tucked": lambda: sacks(9, tucked=True),
    "small_scale": small_scale,
    "small_scale_grape": lambda: small_scale(grape=True),
    "jacket": jacket,
    "crates_shut": crates,
    "crates_open": lambda: crates(opened=True),
    "blankets": blankets,
    "stall_door_1": lambda: stall_door(1),
    "stall_door_2": lambda: stall_door(2),
    "stall_door_3": lambda: stall_door(3),
    "stall_door_4": lambda: stall_door(4),
    "mirror_towel": mirror_towel,
    "crow": crow,
    "crow_up": lambda: crow(4.0),
    "crows_sill": lambda: crow(1.0, 0.6),
    "crow_sill": lambda: crow(1.0),
    "drums": drums,
    "yellow_wall": yellow_wall,
    "spare_door": spare_door,
    "cone": cone,
    "small_prints": small_prints,
    "step_crate": step_crate,
    "milk_table": milk_table,
    "notes_12": lambda: notes([YELLOW] * 12),
    "notes_9": lambda: notes([YELLOW] * 9),
    "notes_0": lambda: notes([]),
    "notes_others": lambda: notes([(214, 128, 120), (132, 176, 204), YELLOW, (142, 188, 130), (206, 150, 196), (226, 220, 200), (214, 150, 90)]),
    "packed_box": packed_box,
}


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    sheet_path = None
    if "--sheet" in sys.argv:
        sheet_path = sys.argv[sys.argv.index("--sheet") + 1]
        args = [a for a in args if a != sheet_path]
    names = args or list(PROPS) + list(LIGHTS)
    images = []
    for name in names:
        if name in LIGHTS:
            LIGHTS[name]().save(OVERLAY / f"{name}.png", optimize=True)
            continue
        img = PROPS[name]().render(seed=zlib.crc32(name.encode()))
        img.save((OVERLAY if name.startswith(("cans_", "war_red_")) else OUT) / f"{name}.png")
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

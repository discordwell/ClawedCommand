#!/usr/bin/env python3
"""Draw the placeholder art for "You Are a Cat": San Francisco props and Lorraine.

Usage:
    python3 tools/gen_city_sprites.py          # writes assets/sprites/city/*.png and
                                               # assets/sprites/heroes/lorraine_{idle,walk}.png

Everything is drawn from flat-shaded isometric boxes and simple shapes, in the spirit of
the procedural terrain tiles (crates/cc_client/src/renderer/tile_gen.rs). Real art can
replace any file later; see TDL.md.

Geometry. A prop image is drawn at sprite scale 0.5, so 128 image px = 64 screen px = one
tile. One grid step along +x moves (+64, +32) image px, along +y (-64, +32). The explore
renderer centres a sprite 6-8 screen px above its tile's centre, so the ground point sits at
(w/2, h/2 + 14) and a tall prop gets a tall canvas with its lower half empty (`canvas`).
"""

from __future__ import annotations

import math
import os
from pathlib import Path

from PIL import Image, ImageDraw, ImageFilter, ImageFont

ROOT = Path(__file__).resolve().parent.parent
CITY = ROOT / "assets/sprites/city"
HEROES = ROOT / "assets/sprites/heroes"

SS = 2  # supersampling factor


def rgb(h: str) -> tuple[int, int, int]:
    h = h.lstrip("#")
    return tuple(int(h[i : i + 2], 16) for i in (0, 2, 4))


def shade(c, f):
    return tuple(max(0, min(255, int(v * f))) for v in c[:3])


class Canvas:
    """An RGBA image drawn at SS x size and downsampled on save."""

    def __init__(self, w: int, h: int, ground: tuple[float, float] | None = None):
        self.w, self.h = w, h
        self.img = Image.new("RGBA", (w * SS, h * SS), (0, 0, 0, 0))
        self.d = ImageDraw.Draw(self.img)
        gx, gy = ground if ground else (w / 2, h - 50 if h <= 128 else h - 50)
        self.gx, self.gy = gx, gy

    # -- projection ----------------------------------------------------
    def p(self, x: float, y: float, z: float = 0.0) -> tuple[float, float]:
        """Grid offset (tiles) and height (image px) -> supersampled image point."""
        sx = self.gx + (x - y) * 64
        sy = self.gy + (x + y) * 32 - z
        return (sx * SS, sy * SS)

    def poly(self, pts, fill, outline=None, width=1):
        self.d.polygon(pts, fill=fill, outline=outline, width=width * SS if outline else 0)

    def box(self, cx, cy, fx, fy, z0, h, color, outline=True):
        """Iso box centred at grid (cx, cy), footprint fx x fy tiles, from z0 up h px.
        Returns the face polygons (top, left=+y face, right=+x face)."""
        x0, x1 = cx - fx / 2, cx + fx / 2
        y0, y1 = cy - fy / 2, cy + fy / 2
        top = [self.p(x0, y0, z0 + h), self.p(x1, y0, z0 + h), self.p(x1, y1, z0 + h), self.p(x0, y1, z0 + h)]
        left = [self.p(x0, y1, z0), self.p(x1, y1, z0), self.p(x1, y1, z0 + h), self.p(x0, y1, z0 + h)]
        right = [self.p(x1, y0, z0), self.p(x1, y1, z0), self.p(x1, y1, z0 + h), self.p(x1, y0, z0 + h)]
        ol = shade(color, 0.45) if outline else None
        self.poly(left, shade(color, 0.86), ol)
        self.poly(right, shade(color, 0.70), ol)
        self.poly(top, shade(color, 1.08), ol)
        return top, left, right

    def face_rect_left(self, cx, cy, fx, fy, u0, u1, z0, z1, color, outline=None):
        """A rectangle on the +y face of a box: u runs 0..1 along x across the face."""
        y1 = cy + fy / 2
        xa = cx - fx / 2 + fx * u0
        xb = cx - fx / 2 + fx * u1
        pts = [self.p(xa, y1 + 0.01, z0), self.p(xb, y1 + 0.01, z0), self.p(xb, y1 + 0.01, z1), self.p(xa, y1 + 0.01, z1)]
        self.poly(pts, color, outline)

    def face_rect_right(self, cx, cy, fx, fy, u0, u1, z0, z1, color, outline=None):
        """A rectangle on the +x face: u runs 0..1 along y across the face."""
        x1 = cx + fx / 2
        ya = cy - fy / 2 + fy * u0
        yb = cy - fy / 2 + fy * u1
        pts = [self.p(x1 + 0.01, ya, z0), self.p(x1 + 0.01, yb, z0), self.p(x1 + 0.01, yb, z1), self.p(x1 + 0.01, ya, z1)]
        self.poly(pts, color, outline)

    def ellipse(self, cx, cy, rx, ry, fill, outline=None):
        self.d.ellipse([(cx - rx) * SS, (cy - ry) * SS, (cx + rx) * SS, (cy + ry) * SS], fill=fill, outline=outline, width=SS if outline else 0)

    def line(self, pts, fill, width=1):
        self.d.line([(x * SS, y * SS) for x, y in pts], fill=fill, width=int(width * SS))

    def rect(self, x0, y0, x1, y1, fill, outline=None):
        self.d.rectangle([x0 * SS, y0 * SS, x1 * SS, y1 * SS], fill=fill, outline=outline, width=SS if outline else 0)

    def shadow(self, fx=0.8, fy=0.8, alpha=70):
        x0, x1, y0, y1 = -fx / 2, fx / 2, -fy / 2, fy / 2
        pts = [self.p(x0, y0), self.p(x1, y0), self.p(x1, y1), self.p(x0, y1)]
        self.poly(pts, (0, 0, 0, alpha))

    def save(self, path: Path):
        out = self.img.resize((self.w, self.h), Image.LANCZOS)
        path.parent.mkdir(parents=True, exist_ok=True)
        out.save(path)


def canvas(w: int, up: int) -> Canvas:
    """A canvas tall enough for `up` image px of prop above its ground point."""
    h = max(128, 2 * (up - 14))
    h += h % 2
    return Canvas(w, h, ground=(w / 2, h / 2 + 14))


WHITE = rgb("f2ede4")
GLASS = rgb("9cc4d6")
DARK = rgb("2b2a33")
WARM = rgb("ffd98a")


# ---------------------------------------------------------------------------
# Big city pieces (256 x 256, decor scale 0.5 => two tiles wide)
# ---------------------------------------------------------------------------

def victorian(name: str, body: str, trim: str, accent: str):
    """A narrow painted lady facing +y (screen lower left): bay window, stoop, cornice."""
    c = canvas(256, 250)
    b, t, a = rgb(body), rgb(trim), rgb(accent)
    fx, fy, h = 1.5, 1.4, 150
    c.shadow(1.8, 1.7, 60)
    c.box(0, 0, fx, fy, 0, h, b)
    # Cornice and gable on the front.
    c.box(0, 0.02, fx + 0.12, fy + 0.12, h, 10, t)
    y1 = fy / 2 + 0.07
    gable = [c.p(-fx / 2 - 0.06, y1, h + 10), c.p(fx / 2 + 0.06, y1, h + 10), c.p(0, y1, h + 46)]
    c.poly(gable, shade(a, 0.95), shade(a, 0.5))
    c.ellipse(*[v / SS for v in c.p(0, y1, h + 24)], 6, 6, t)
    # Bay window: a box sticking out of the front, two storeys.
    c.box(0.18, fy / 2 + 0.12, 0.7, 0.26, 40, 92, shade(b, 1.02))
    for z in (50, 96):
        c.face_rect_left(0.18, fy / 2 + 0.12, 0.7, 0.26, 0.12, 0.42, z, z + 30, GLASS, t)
        c.face_rect_left(0.18, fy / 2 + 0.12, 0.7, 0.26, 0.58, 0.88, z, z + 30, GLASS, t)
    # Door and stoop on the left of the front.
    c.face_rect_left(0, 0, fx, fy, 0.05, 0.22, 18, 62, shade(a, 0.7), t)
    for i in range(4):
        c.box(-0.58, fy / 2 + 0.12 + i * 0.07, 0.32, 0.14, 18 - i * 5, 5, rgb("cfc8bb"))
    # Side windows (+x face).
    for z in (40, 92):
        for u in (0.2, 0.6):
            c.face_rect_right(0, 0, fx, fy, u, u + 0.22, z, z + 34, GLASS, t)
    # Trim bands between storeys.
    c.face_rect_left(0, 0, fx, fy, 0, 1, 84, 88, t)
    c.face_rect_right(0, 0, fx, fy, 0, 1, 84, 88, t)
    c.save(CITY / f"{name}.png")


def shopfront(name: str, wall: str, awning: str, sign: str | None = None, glow: bool = False, paw: bool = False, qr: bool = False):
    c = canvas(256, 200)
    w, aw = rgb(wall), rgb(awning)
    fx, fy, h = 1.6, 1.4, 110
    c.shadow(1.9, 1.7, 60)
    c.box(0, 0, fx, fy, 0, h, w)
    c.box(0, 0.02, fx + 0.1, fy + 0.1, h, 8, shade(w, 0.8))
    # Shop window (+y face) and door.
    win = WARM if glow else GLASS
    c.face_rect_left(0, 0, fx, fy, 0.08, 0.62, 10, 62, win, DARK)
    c.face_rect_left(0, 0, fx, fy, 0.7, 0.9, 6, 66, shade(w, 0.45), DARK)
    if glow:
        # Second door at the back of the warm room, seen through the window.
        c.face_rect_left(0, 0, fx, fy, 0.44, 0.56, 16, 52, shade(WARM, 0.75))
    # Awning: a slanted strip above the window.
    y1 = fy / 2
    pts = [c.p(-fx / 2 + 0.05, y1, 72), c.p(fx / 2 - 0.05, y1, 72), c.p(fx / 2 - 0.05, y1 + 0.28, 60), c.p(-fx / 2 + 0.05, y1 + 0.28, 60)]
    c.poly(pts, aw, shade(aw, 0.5))
    for i in range(1, 8):
        u = i / 8
        xa = -fx / 2 + 0.05 + (fx - 0.1) * u
        c.line([tuple(v / SS for v in c.p(xa, y1, 72)), tuple(v / SS for v in c.p(xa, y1 + 0.28, 60))], WHITE + (200,), 2)
    # Upper windows.
    for u in (0.12, 0.42, 0.72):
        c.face_rect_left(0, 0, fx, fy, u, u + 0.16, 82, 104, GLASS, WHITE)
    c.face_rect_right(0, 0, fx, fy, 0.2, 0.5, 30, 70, shade(GLASS, 0.9), WHITE)
    if sign:
        c.face_rect_right(0, 0, fx, fy, 0.6, 0.92, 76, 96, rgb(sign), DARK)
    if paw:
        # Green paw where the green cross was: a pad and four toes on a white disc.
        cx, cy = (v / SS for v in c.p(fx / 2 + 0.02, 0.15, 86))
        c.ellipse(cx, cy, 16, 16, WHITE, DARK)
        g = rgb("2fa84f")
        c.ellipse(cx, cy + 4, 7, 6, g)
        for dx, dy in ((-8, -5), (-3, -10), (3, -10), (8, -5)):
            c.ellipse(cx + dx, cy + dy, 3, 3.5, g)
    if qr:
        cx, cy = (v / SS for v in c.p(-0.2, fy / 2 + 0.02, 36))
        c.rect(cx - 14, cy - 14, cx + 14, cy + 14, WHITE, DARK)
        for i in range(5):
            for j in range(5):
                if (i * 7 + j * 3 + i * j) % 3 == 0:
                    c.rect(cx - 12 + i * 5, cy - 12 + j * 5, cx - 8 + i * 5, cy - 8 + j * 5, DARK)
    c.save(CITY / f"{name}.png")


def palm(name="palm_tree"):
    c = canvas(128, 206)
    gx, gy = c.gx, c.gy
    c.shadow(0.6, 0.6, 60)
    trunk = rgb("8a6d4c")
    # Trunk: a gently curved column of rings.
    pts = []
    for i in range(0, 150, 6):
        x = gx + 6 * math.sin(i / 60)
        y = gy - i
        c.ellipse(x, y, 6, 4, shade(trunk, 0.9 + 0.1 * ((i // 6) % 2)), shade(trunk, 0.5))
        pts.append((x, y))
    top = pts[-1]
    green = rgb("3f8a3a")
    for k in range(9):
        ang = k / 9 * 2 * math.pi
        dx, dy = math.cos(ang), math.sin(ang) * 0.55
        tip = (top[0] + dx * 46, top[1] + dy * 46 + 18)
        mid = (top[0] + dx * 24, top[1] + dy * 24 - 6)
        c.line([top, mid, tip], shade(green, 0.8 + 0.2 * (k % 2)), 6)
    c.ellipse(top[0], top[1], 9, 7, shade(green, 0.7))
    c.save(CITY / f"{name}.png")


def tree(name="street_tree", color="4f8f43"):
    c = canvas(128, 150)
    gx, gy = c.gx, c.gy
    c.shadow(0.8, 0.8, 70)
    c.rect(gx - 4, gy - 54, gx + 4, gy, rgb("6b5038"))
    g = rgb(color)
    for (x, y, r, f) in ((0, -70, 36, 0.8), (-18, -58, 24, 0.9), (18, -58, 24, 0.75), (0, -86, 26, 1.05)):
        c.ellipse(gx + x, gy + y, r, r * 0.9, shade(g, f))
    c.save(CITY / f"{name}.png")


def ferry(name: str, stripe: str):
    c = canvas(256, 130)
    hull = WHITE
    c.box(0, 0, 1.9, 0.8, -6, 22, hull)
    c.face_rect_left(0, 0, 1.9, 0.8, 0, 1, 2, 8, rgb(stripe))
    c.box(-0.1, 0, 1.2, 0.6, 16, 22, shade(hull, 0.97))
    for u in (0.1, 0.3, 0.5, 0.7):
        c.face_rect_left(-0.1, 0, 1.2, 0.6, u, u + 0.14, 22, 32, GLASS)
    c.box(-0.2, 0, 0.5, 0.4, 38, 14, shade(hull, 0.95))
    c.save(CITY / f"{name}.png")


def rocket(name="rocket"):
    c = canvas(128, 210)
    o = int(c.gy - 210)
    c.box(0, 0, 0.9, 0.9, 0, 10, rgb("7b7f87"))
    c.rect(78, 70 + o, 84, 206 + o, rgb("9aa0a8"))  # service tower
    for y in range(76 + o, 206 + o, 14):
        c.line([(78, y), (84, y + 10)], rgb("5b6068"), 1)
    body = WHITE
    c.rect(54, 60 + o, 74, 200 + o, body, shade(body, 0.6))
    c.rect(54, 120 + o, 74, 128 + o, rgb("27303c"))
    c.d.polygon([(54 * SS, (60 + o) * SS), (74 * SS, (60 + o) * SS), (64 * SS, (30 + o) * SS)], fill=shade(body, 0.92), outline=shade(body, 0.6))
    c.d.polygon([(54 * SS, (180 + o) * SS), (44 * SS, (204 + o) * SS), (54 * SS, (200 + o) * SS)], fill=rgb("8a2f2f"))
    c.d.polygon([(74 * SS, (180 + o) * SS), (84 * SS, (204 + o) * SS), (74 * SS, (200 + o) * SS)], fill=rgb("8a2f2f"))
    c.save(CITY / f"{name}.png")


def smoke_trail(name="smoke_trail"):
    c = canvas(128, 224)
    for i in range(40):
        t = i / 40
        x = c.gx + 16 * math.sin(t * 3.2) * t
        y = c.gy - 10 - t * 200
        r = 6 + t * 16
        a = int(200 - 120 * t)
        c.ellipse(x, y, r, r * 0.9, (226, 224, 220, a))
    c.ellipse(c.gx, c.gy - 8, 22, 8, (240, 200, 150, 200))
    c.save(CITY / f"{name}.png")


# ---------------------------------------------------------------------------
# Props (128 x 128 unless noted)
# ---------------------------------------------------------------------------

def prop(name: str, draw, w=128, up=78):
    c = canvas(w, up)
    draw(c)
    c.save(CITY / f"{name}.png")


def robotaxi(c: Canvas):
    c.shadow(1.0, 0.6, 70)
    body = rgb("eef0f2")
    c.box(0, 0, 0.95, 0.5, 6, 16, body)
    c.box(0.02, 0, 0.55, 0.44, 22, 12, shade(GLASS, 0.85))
    c.box(0.02, 0, 0.14, 0.14, 34, 8, rgb("3a3d44"))  # roof sensor
    for x, y in ((-0.3, 0.26), (0.3, 0.26)):
        cx, cy = (v / SS for v in c.p(x, y, 4))
        c.ellipse(cx, cy, 5, 5, DARK)
    c.face_rect_left(0, 0, 0.95, 0.5, 0.0, 1.0, 12, 15, rgb("27a3c9"))


def delivery_bot(c: Canvas):
    c.shadow(0.5, 0.4, 70)
    c.box(0, 0, 0.42, 0.34, 6, 22, rgb("f4f4f1"))
    c.face_rect_left(0, 0, 0.42, 0.34, 0.2, 0.8, 18, 24, rgb("2c7be5"))
    for x in (-0.15, 0.15):
        cx, cy = (v / SS for v in c.p(x, 0.18, 3))
        c.ellipse(cx, cy, 3.5, 3.5, DARK)
    fx, fy = (v / SS for v in c.p(-0.12, -0.1, 28))
    c.line([(fx, fy), (fx, fy - 34)], DARK, 1.2)
    c.d.polygon([(fx * SS, (fy - 34) * SS), ((fx + 12) * SS, (fy - 30) * SS), (fx * SS, (fy - 26) * SS)], fill=rgb("ff7a1a"))


def billboard(c: Canvas):
    for x in (-0.25, 0.25):
        px, py = (v / SS for v in c.p(x, 0))
        c.rect(px - 2, py - 70, px + 2, py, rgb("4a4d55"))
    c.box(0, 0, 1.2, 0.08, 64, 44, rgb("dfe6ee"))
    # A slogan nobody can parse: big bars of type on a gradient.
    for i, (u0, u1, z) in enumerate(((0.08, 0.86, 92), (0.08, 0.62, 80), (0.08, 0.74, 70))):
        c.face_rect_left(0, 0, 1.2, 0.08, u0, u1, z, z + 7, rgb("1d2b4f") if i == 0 else rgb("5b6b8f"))


def planter(c: Canvas):
    c.shadow(0.7, 0.7, 70)
    c.box(0, 0, 0.62, 0.62, 0, 26, rgb("bdb7ad"))
    cx, cy = (v / SS for v in c.p(0, 0, 26))
    g = rgb("6aa36b")
    for dx, dy in ((0, -6), (-6, -2), (6, -2), (-3, -9), (3, -9)):
        c.ellipse(cx + dx, cy + dy, 4, 6, shade(g, 0.9 + (dx % 3) * 0.05))


def planter_sun(c: Canvas):
    planter(c)
    cx, cy = (v / SS for v in c.p(0, 0, 26))
    c.ellipse(cx, cy - 2, 30, 14, (255, 225, 140, 90))


def canopy(c: Canvas):
    c.shadow(1.3, 1.1, 50)
    for x, y in ((-0.55, -0.45), (0.55, -0.45), (0.55, 0.45), (-0.55, 0.45)):
        px, py = (v / SS for v in c.p(x, y))
        c.rect(px - 1.2, py - 50, px + 1.2, py, rgb("8d8f94"))
    top = [c.p(-0.6, -0.5, 50), c.p(0.6, -0.5, 50), c.p(0.6, 0.5, 50), c.p(-0.6, 0.5, 50)]
    c.poly(top, rgb("e2e4e8"), rgb("8d8f94"))
    peak = c.p(0, 0, 62)
    for i in range(4):
        c.poly([top[i], top[(i + 1) % 4], peak], shade(rgb("e2e4e8"), 0.85 + 0.05 * i), rgb("8d8f94"))
    # STOP on the left, FASTER on the right: two placards.
    for x, col in ((-0.3, "c0392b"), (0.32, "27ae60")):
        px, py = (v / SS for v in c.p(x, 0.42, 14))
        c.rect(px - 9, py - 12, px + 9, py, rgb(col), WHITE)
        c.rect(px - 0.8, py, px + 0.8, py + 12, rgb("6b5038"))


def velvet_rope(c: Canvas):
    brass = rgb("c9a24a")
    pts = []
    for x in (-0.45, 0.0, 0.45):
        px, py = (v / SS for v in c.p(x, 0.2))
        c.rect(px - 2, py - 30, px + 2, py, brass)
        c.ellipse(px, py - 31, 3.5, 3.5, shade(brass, 1.15))
        pts.append((px, py - 28))
    for a, b in zip(pts, pts[1:]):
        mid = ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2 + 8)
        c.line([a, mid, b], rgb("9b1b30"), 3)


def folding_table(c: Canvas):
    c.shadow(0.9, 0.5, 60)
    for x, y in ((-0.4, -0.2), (0.4, -0.2), (0.4, 0.2), (-0.4, 0.2)):
        px, py = (v / SS for v in c.p(x, y))
        c.rect(px - 1, py - 22, px + 1, py, rgb("5e6168"))
    c.box(0, 0, 0.9, 0.45, 22, 3, rgb("e9e6df"))
    c.box(0.22, 0, 0.16, 0.16, 25, 18, rgb("9aa1a9"))  # coffee urn
    c.box(-0.2, 0.02, 0.2, 0.14, 25, 5, rgb("c9b38d"))  # a stack of forms


def cat_tree(c: Canvas):
    carpet = rgb("b9a58c")
    c.shadow(0.6, 0.6, 70)
    c.box(0, 0, 0.6, 0.6, 0, 8, carpet)
    c.box(0, 0, 0.14, 0.14, 8, 56, shade(carpet, 0.9))
    c.box(0.05, 0.05, 0.42, 0.42, 34, 6, carpet)
    c.box(-0.05, -0.05, 0.36, 0.36, 62, 6, carpet)


def counter(c: Canvas, with_glass: bool):
    c.shadow(0.9, 0.5, 60)
    c.box(0, 0, 0.9, 0.48, 0, 34, rgb("8b6a4f"))
    c.box(0, 0, 0.96, 0.54, 34, 4, rgb("e8e3da"))
    if with_glass:
        gx, gy = (v / SS for v in c.p(0.3, 0.24, 38))
        c.rect(gx - 3.5, gy - 12, gx + 3.5, gy, (200, 230, 245, 200), (120, 150, 170))


def desk(c: Canvas, mug: str | None):
    """Felix's desk. mug: None, "edge" (the 009 mug at the desk's edge above the keyboard) or
    "keys" (knocked over onto the Enter key, coffee across the keys, the monitor gone green)."""
    c.shadow(0.9, 0.6, 60)
    for x, y in ((-0.4, -0.25), (0.4, -0.25), (0.4, 0.25), (-0.4, 0.25)):
        px, py = (v / SS for v in c.p(x, y))
        c.rect(px - 1.5, py - 28, px + 1.5, py, rgb("3c3f46"))
    c.box(0, 0, 0.9, 0.55, 28, 3, rgb("d7d3cb"))
    c.box(0.05, -0.12, 0.36, 0.06, 31, 22, rgb("22252b"))  # monitor
    c.face_rect_left(0.05, -0.12, 0.36, 0.06, 0.08, 0.92, 34, 51, rgb("3fae6a") if mug == "keys" else rgb("3a6ea5"))
    c.box(0.05, 0.1, 0.4, 0.14, 31, 2, rgb("2e3138"))  # keyboard
    if mug == "edge":
        mx, my = (v / SS for v in c.p(0.18, 0.16, 33))
        c.rect(mx - 4, my - 12, mx + 4, my, WHITE, DARK)
        c.d.arc([(mx + 2) * SS, (my - 10) * SS, (mx + 9) * SS, (my - 3) * SS], -90, 90, fill=DARK, width=SS)
    elif mug == "keys":
        # Coffee across the right end of the keyboard, the mug on its side over Enter.
        spill = [c.p(0.12, 0.06, 33.5), c.p(0.3, 0.07, 33.5), c.p(0.34, 0.2, 33.5), c.p(0.1, 0.19, 33.5)]
        c.poly(spill, (92, 58, 34))
        mx, my = (v / SS for v in c.p(0.2, 0.12, 34))
        c.rect(mx - 7, my - 8, mx + 5, my, WHITE, DARK)
        c.ellipse(mx + 6, my - 4, 2.5, 4, (238, 232, 222), DARK)
        c.d.arc([(mx - 4) * SS, (my - 14) * SS, (mx + 3) * SS, (my - 6) * SS], 180, 360, fill=DARK, width=SS)


def nap_pod(c: Canvas):
    c.shadow(1.0, 0.6, 60)
    shell = rgb("e8eaee")
    c.box(0, 0, 1.0, 0.56, 0, 34, shell)
    cx, cy = (v / SS for v in c.p(0, 0.29, 17))
    c.ellipse(cx, cy, 20, 12, rgb("2a2f3a"))
    c.ellipse(cx - 6, cy - 2, 5, 4, rgb("f2c26b"))  # a photo taped up inside


def whiteboard(c: Canvas, dense: bool):
    for x in (-0.35, 0.35):
        px, py = (v / SS for v in c.p(x, 0))
        c.rect(px - 1.5, py - 30, px + 1.5, py, rgb("7b7f87"))
    c.box(0, 0, 0.95, 0.05, 30, 46, rgb("f6f6f2"))
    ink = rgb("2a4fa0")
    rows = 9 if dense else 3
    for i in range(rows):
        z = 70 - i * (34 / rows)
        w = 0.85 - (i * 0.04 if dense else 0.2 * i)
        c.face_rect_left(0, 0, 0.95, 0.05, 0.08, max(0.15, w), z, z + 1.6, ink)


def screen_window(c: Canvas):
    c.box(0, 0, 1.0, 0.06, 16, 54, rgb("2a2d33"))
    c.face_rect_left(0, 0, 1.0, 0.06, 0.05, 0.95, 20, 66, rgb("6fa8d1"))
    c.face_rect_left(0, 0, 1.0, 0.06, 0.05, 0.95, 20, 32, rgb("2f6f9f"))
    c.face_rect_left(0, 0, 1.0, 0.06, 0.55, 0.85, 31, 36, rgb("8c8f96"))  # a far shore


def drone(c: Canvas):
    cx, cy = (v / SS for v in c.p(0, 0, 40))
    c.ellipse(cx, cy + 42, 16, 6, (0, 0, 0, 60))
    c.rect(cx - 7, cy - 4, cx + 7, cy + 4, rgb("3b3e45"))
    for dx, dy in ((-14, -6), (14, -6), (-14, 6), (14, 6)):
        c.line([(cx, cy), (cx + dx, cy + dy)], rgb("3b3e45"), 2)
        c.ellipse(cx + dx, cy + dy, 7, 2.5, (190, 200, 210, 160))
    c.rect(cx - 5, cy + 5, cx + 5, cy + 13, rgb("c9a46b"))  # a burrito, maybe


def phone_locker(c: Canvas):
    c.shadow(0.8, 0.4, 60)
    c.box(0, 0, 0.8, 0.3, 0, 60, rgb("9aa3ad"))
    for row in range(4):
        for col in range(4):
            u = 0.06 + col * 0.23
            z = 8 + row * 13
            c.face_rect_left(0, 0, 0.8, 0.3, u, u + 0.18, z, z + 10, rgb("c5ccd4"), rgb("5f6873"))


def mailbox(c: Canvas):
    c.box(0, 0, 0.5, 0.2, 20, 36, rgb("8a7a55"))
    for row in range(3):
        for col in range(2):
            c.face_rect_left(0, 0, 0.5, 0.2, 0.1 + col * 0.42, 0.45 + col * 0.42, 26 + row * 10, 33 + row * 10, rgb("c2ae74"), DARK)


def laptop_table(c: Canvas):
    c.shadow(0.7, 0.5, 60)
    for x, y in ((-0.3, -0.18), (0.3, -0.18), (0.3, 0.18), (-0.3, 0.18)):
        px, py = (v / SS for v in c.p(x, y))
        c.rect(px - 1.2, py - 26, px + 1.2, py, rgb("6b5038"))
    c.box(0, 0, 0.7, 0.45, 26, 3, rgb("a5825e"))
    c.box(0, 0.05, 0.3, 0.2, 29, 2, rgb("b8bcc4"))
    c.box(0, -0.06, 0.3, 0.03, 31, 18, rgb("b8bcc4"))
    c.face_rect_left(0, -0.06, 0.3, 0.03, 0.08, 0.92, 33, 47, rgb("dde9f5"))


def blanket(c: Canvas):
    pts = [c.p(-0.55, -0.4), c.p(0.55, -0.4), c.p(0.55, 0.4), c.p(-0.55, 0.4)]
    c.poly(pts, rgb("c0392b"))
    for i in range(1, 5):
        u = -0.55 + 1.1 * i / 5
        c.line([tuple(v / SS for v in c.p(u, -0.4)), tuple(v / SS for v in c.p(u, 0.4))], WHITE, 2)
    for i in range(1, 4):
        v_ = -0.4 + 0.8 * i / 4
        c.line([tuple(v / SS for v in c.p(-0.55, v_)), tuple(v / SS for v in c.p(0.55, v_))], WHITE, 2)


def playground(c: Canvas):
    frame = rgb("d35400")
    a, b = c.p(-0.5, 0, 0), c.p(0.5, 0, 0)
    for base in (a, b):
        bx, by = base[0] / SS, base[1] / SS
        c.line([(bx - 8, by), (bx, by - 50), (bx + 8, by)], frame, 3)
    ta, tb = (a[0] / SS, a[1] / SS - 50), (b[0] / SS, b[1] / SS - 50)
    c.line([ta, tb], frame, 3)
    for t in (0.33, 0.66):
        x = ta[0] + (tb[0] - ta[0]) * t
        y = ta[1] + (tb[1] - ta[1]) * t
        c.line([(x - 4, y), (x - 4, y + 34)], DARK, 1)
        c.line([(x + 4, y), (x + 4, y + 34)], DARK, 1)
        c.rect(x - 6, y + 33, x + 6, y + 36, rgb("2c3e50"))


def dog(c: Canvas):
    fur = rgb("b5793f")
    cx, cy = (v / SS for v in c.p(0, 0))
    c.ellipse(cx, cy, 14, 5, (0, 0, 0, 60))
    c.ellipse(cx, cy - 12, 12, 10, fur, shade(fur, 0.5))
    c.ellipse(cx + 8, cy - 26, 8, 7, fur, shade(fur, 0.5))
    c.ellipse(cx + 13, cy - 24, 4, 3, shade(fur, 0.8))
    c.ellipse(cx + 3, cy - 32, 3, 5, shade(fur, 0.6))
    c.ellipse(cx + 15, cy - 25, 1.5, 1.5, DARK)
    c.line([(cx - 11, cy - 10), (cx - 20, cy - 18)], fur, 3)


def grey_cat(c: Canvas):
    fur = rgb("8c8f96")
    cx, cy = (v / SS for v in c.p(0, 0))
    c.ellipse(cx, cy, 16, 5, (0, 0, 0, 60))
    c.ellipse(cx, cy - 12, 13, 12, fur, shade(fur, 0.5))  # body, sitting
    c.ellipse(cx, cy - 30, 10, 9, fur, shade(fur, 0.5))  # head
    for dx in (-6, 6):
        c.d.polygon([((cx + dx - 4) * SS, (cy - 35) * SS), ((cx + dx + 4) * SS, (cy - 35) * SS), ((cx + dx) * SS, (cy - 45) * SS)], fill=fur, outline=shade(fur, 0.5))
    c.ellipse(cx - 4, cy - 31, 1.6, 1.2, rgb("e0c050"))
    c.ellipse(cx + 4, cy - 31, 1.6, 1.2, rgb("e0c050"))
    c.line([(cx + 12, cy - 4), (cx + 22, cy - 2), (cx + 24, cy - 12)], fur, 3)


def intercom(c: Canvas):
    c.box(0, 0, 0.16, 0.12, 0, 40, rgb("8f959e"))
    c.face_rect_left(0, 0, 0.16, 0.12, 0.1, 0.9, 26, 36, rgb("2b2f36"))
    cx, cy = (v / SS for v in c.p(0, 0.06, 20))
    c.ellipse(cx, cy, 2.5, 2.5, rgb("e74c3c"))


def plaque(c: Canvas):
    c.box(0, 0, 0.5, 0.06, 18, 22, rgb("a0773a"))
    for z in (24, 30, 36):
        c.face_rect_left(0, 0, 0.5, 0.06, 0.12, 0.88, z, z + 2, rgb("e2c27a"))


def lilies(c: Canvas):
    c.box(0, 0, 0.22, 0.22, 0, 30, rgb("bdb7ad"))
    cx, cy = (v / SS for v in c.p(0, 0.1, 22))
    for dx, dy in ((-6, -4), (0, -8), (6, -4), (-3, 0), (4, 1)):
        c.ellipse(cx + dx, cy + dy, 4, 3, WHITE, shade(WHITE, 0.7))
        c.ellipse(cx + dx, cy + dy, 1.2, 1.2, rgb("e0a030"))
    c.line([(cx - 4, cy + 4), (cx + 4, cy + 4)], rgb("2c7be5"), 2)  # the lanyard


def flyers(c: Canvas):
    px, py = (v / SS for v in c.p(0, 0))
    c.rect(px - 2, py - 70, px + 2, py, rgb("5b5e66"))
    for i, (dx, dy, col) in enumerate(((-7, -56, "f9f3c2"), (3, -50, "ffffff"), (-5, -40, "d6ecf5"), (4, -34, "f7d6d6"))):
        c.rect(px + dx - 5, py + dy - 7, px + dx + 5, py + dy + 7, rgb(col), shade(rgb(col), 0.6))


def cardboard_sign(c: Canvas):
    cx, cy = (v / SS for v in c.p(0, 0))
    c.d.polygon([((cx - 16) * SS, (cy - 4) * SS), ((cx + 12) * SS, (cy - 10) * SS), ((cx + 12) * SS, (cy - 30) * SS), ((cx - 16) * SS, (cy - 24) * SS)], fill=rgb("c49a6c"), outline=rgb("7a5a38"))
    c.line([(cx - 10, cy - 18), (cx + 6, cy - 21)], DARK, 2)
    c.rect(cx + 14, cy - 8, cx + 20, cy, WHITE, DARK)  # the cup


def cafe_counter(c: Canvas):
    c.shadow(0.9, 0.5, 60)
    c.box(0, 0, 0.9, 0.48, 0, 34, rgb("3d5a4a"))
    c.box(0, 0, 0.96, 0.54, 34, 4, rgb("e8e3da"))
    c.box(-0.22, -0.05, 0.3, 0.22, 38, 22, rgb("aab0b8"))  # espresso machine
    tx, ty = (v / SS for v in c.p(0.25, 0.12, 38))
    c.rect(tx - 7, ty - 14, tx + 7, ty - 2, DARK)
    c.rect(tx - 5, ty - 12, tx + 5, ty - 4, rgb("f6d58a"))  # the tablet, warm


def gym_window(c: Canvas):
    c.box(0, 0, 1.0, 0.1, 0, 64, rgb("2d2f36"))
    c.face_rect_left(0, 0, 1.0, 0.1, 0.06, 0.94, 10, 56, rgb("4b6b8a"))
    for u in (0.15, 0.45, 0.75):
        c.face_rect_left(0, 0, 1.0, 0.1, u, u + 0.12, 12, 26, rgb("1b1d22"))  # treadmills
    c.face_rect_left(0, 0, 1.0, 0.1, 0.1, 0.5, 58, 62, rgb("ff3c78"))  # neon


def storefront_window(c: Canvas):
    c.box(0, 0, 1.0, 0.1, 0, 64, rgb("e9e4da"))
    c.face_rect_left(0, 0, 1.0, 0.1, 0.06, 0.94, 8, 56, GLASS)
    cx, cy = (v / SS for v in c.p(0, 0.06, 32))
    c.rect(cx - 12, cy - 12, cx + 12, cy + 12, WHITE, DARK)
    for i in range(5):
        for j in range(5):
            if (i * 7 + j * 3 + i * j) % 3 == 0:
                c.rect(cx - 10 + i * 4, cy - 10 + j * 4, cx - 7 + i * 4, cy - 7 + j * 4, DARK)


def sunbeam(c: Canvas):
    pts = [c.p(-0.6, -0.15), c.p(0.4, -0.15), c.p(0.6, 0.35), c.p(-0.4, 0.35)]
    c.poly(pts, (255, 226, 140, 110))


def bay_overlook(c: Canvas):
    px, py = (v / SS for v in c.p(0, 0))
    c.rect(px - 22, py - 20, px + 22, py - 16, rgb("6b6f78"))
    for dx in (-20, 0, 20):
        c.rect(px + dx - 1.5, py - 20, px + dx + 1.5, py, rgb("6b6f78"))


def phone_prop(c: Canvas):
    cx, cy = (v / SS for v in c.p(0, 0))
    c.ellipse(cx, cy, 10, 4, (0, 0, 0, 50))
    c.rect(cx - 5, cy - 4, cx + 5, cy, DARK)
    c.rect(cx - 4, cy - 3.5, cx + 4, cy - 0.5, rgb("ffe7a6"))  # a sunny afternoon, small


def vet_bench(c: Canvas):
    c.shadow(0.9, 0.4, 50)
    c.box(0, 0, 0.9, 0.3, 14, 4, rgb("b88a5a"))
    for x in (-0.35, 0.35):
        c.box(x, 0, 0.06, 0.26, 0, 14, rgb("6b5038"))
    jx, jy = (v / SS for v in c.p(0.15, 0, 18))
    c.rect(jx - 8, jy - 4, jx + 8, jy, rgb("c0392b"))  # a folded jacket


def tablet_stand(c: Canvas):
    px, py = (v / SS for v in c.p(0, 0))
    c.rect(px - 1.5, py - 36, px + 1.5, py, rgb("8d9199"))
    c.rect(px - 10, py - 50, px + 10, py - 34, DARK)
    c.rect(px - 8, py - 48, px + 8, py - 36, rgb("dfe9f3"))


def fire_extinguisher(c: Canvas):
    cx, cy = (v / SS for v in c.p(0, 0))
    c.rect(cx - 5, cy - 22, cx + 5, cy, rgb("c0392b"), shade(rgb("c0392b"), 0.5))
    c.rect(cx - 3, cy - 27, cx + 3, cy - 22, DARK)


def snack_shelf(c: Canvas):
    c.shadow(0.9, 0.4, 60)
    c.box(0, 0, 0.9, 0.3, 0, 56, rgb("d8d4cc"))
    cols = ["e67e22", "e74c3c", "f1c40f", "27ae60", "3498db", "9b59b6"]
    for row in range(3):
        for i in range(6):
            u = 0.06 + i * 0.15
            z = 8 + row * 16
            c.face_rect_left(0, 0, 0.9, 0.3, u, u + 0.11, z, z + 10, rgb(cols[(i + row) % 6]))


def sign_in_desk(c: Canvas):
    c.shadow(0.9, 0.5, 60)
    c.box(0, 0, 0.9, 0.45, 0, 32, rgb("c9ced6"))
    c.box(0, 0, 0.94, 0.5, 32, 3, rgb("eef0f3"))
    sx, sy = (v / SS for v in c.p(0.1, 0.05, 35))
    c.rect(sx - 8, sy - 3, sx + 8, sy + 3, WHITE, DARK)


def couch(c: Canvas):
    c.shadow(1.0, 0.5, 60)
    col = rgb("7a6a8a")
    c.box(0, 0, 1.0, 0.45, 0, 16, col)
    c.box(0, -0.18, 1.0, 0.1, 16, 18, shade(col, 0.95))


def pier_post(c: Canvas):
    c.box(0, 0, 0.18, 0.18, -10, 30, rgb("6b5038"))


# ---------------------------------------------------------------------------
# Lorraine
# ---------------------------------------------------------------------------

SKIN = rgb("f0c9a8")
HAIR = rgb("6b2e1f")
COAT = rgb("c8913a")
SCARF = rgb("2a8c8c")
JEANS = rgb("2f3a56")
SHOE = rgb("f4f1ea")
LINE = rgb("2a1d17")


def lorraine_frame(step: float) -> Image.Image:
    """Lorraine facing the viewer, chibi like the other hero sprites. `step` in -1..1 swings
    the legs for the walk cycle."""
    c = Canvas(128, 128, ground=(64, 116))
    d = c
    cx = 64
    d.ellipse(cx, 116, 20, 5, (0, 0, 0, 70))
    # Legs.
    for side in (-1, 1):
        off = side * step * 5
        x = cx + side * 7
        d.rect(x - 5, 84 + max(0, -off), x + 5, 110 - max(0, off), JEANS, LINE)
        d.ellipse(x + side * 1, 111 - max(0, off), 7, 4, SHOE, LINE)
    # Long coat.
    coat = [(cx - 20, 58), (cx + 20, 58), (cx + 24, 96), (cx - 24, 96)]
    d.d.polygon([(x * SS, y * SS) for x, y in coat], fill=COAT, outline=LINE, width=SS)
    d.line([(cx, 62), (cx, 96)], shade(COAT, 0.6), 1.5)
    for y in (70, 80):
        d.ellipse(cx + 4, y, 1.8, 1.8, shade(COAT, 0.5))
    # Arms.
    for side in (-1, 1):
        sw = -side * step * 4
        x = cx + side * 22
        d.d.polygon([((x - 5) * SS, 60 * SS), ((x + 5) * SS, 60 * SS), ((x + 4 + sw) * SS, 88 * SS), ((x - 4 + sw) * SS, 88 * SS)], fill=shade(COAT, 0.92), outline=LINE)
        d.ellipse(x + sw, 90, 4, 4, SKIN, LINE)
    # Scarf.
    d.rect(cx - 13, 54, cx + 13, 62, SCARF, LINE)
    d.rect(cx + 4, 60, cx + 11, 76, SCARF, LINE)
    # Hair behind the head, long past the shoulders.
    d.ellipse(cx, 34, 24, 24, HAIR, LINE)
    d.rect(cx - 22, 34, cx + 22, 64, HAIR)
    d.line([(cx - 22, 34), (cx - 22, 64)], LINE, 1)
    d.line([(cx + 22, 34), (cx + 22, 64)], LINE, 1)
    # Face.
    d.ellipse(cx, 38, 17, 18, SKIN, LINE)
    # Fringe swept to one side.
    d.d.polygon([((cx - 18) * SS, 30 * SS), ((cx + 16) * SS, 22 * SS), ((cx + 10) * SS, 16 * SS), ((cx - 14) * SS, 18 * SS)], fill=HAIR)
    # Half-closed eyes: she has seen this before.
    for side in (-1, 1):
        ex = cx + side * 7
        d.line([(ex - 4, 39), (ex + 4, 39)], LINE, 2)
        d.line([(ex - 4, 37), (ex + 4, 36.5)], shade(HAIR, 0.8), 1)
    d.line([(cx - 3, 48), (cx + 4, 47)], rgb("a0524a"), 1.5)
    d.ellipse(cx - 11, 44, 3, 1.8, (230, 140, 120, 90))
    d.ellipse(cx + 11, 44, 3, 1.8, (230, 140, 120, 90))
    return c.img.resize((128, 128), Image.LANCZOS)


def lorraine():
    HEROES.mkdir(parents=True, exist_ok=True)
    lorraine_frame(0.0).save(HEROES / "lorraine_idle.png")
    sheet = Image.new("RGBA", (512, 128), (0, 0, 0, 0))
    for i, step in enumerate((0.0, 1.0, 0.0, -1.0)):
        sheet.paste(lorraine_frame(step), (i * 128, 0))
    sheet.save(HEROES / "lorraine_walk.png")


# ---------------------------------------------------------------------------
# Full-screen card pictures (1280 x 720): the video fragments, the end cards, the
# match cut, the striver ad. Shown by `Card(text: ..., image: ...)`.
# ---------------------------------------------------------------------------

CARDS = CITY / "cards"
CW, CH = 1280, 720


def card_canvas(top: str, bottom: str) -> tuple[Image.Image, ImageDraw.ImageDraw]:
    img = Image.new("RGB", (CW, CH))
    d = ImageDraw.Draw(img)
    a, b = rgb(top), rgb(bottom)
    for y in range(CH):
        t = y / (CH - 1)
        d.line([(0, y), (CW, y)], fill=tuple(int(a[i] + (b[i] - a[i]) * t) for i in range(3)))
    return img, d


def glow(img: Image.Image, poly, color, alpha: int, blur: int) -> Image.Image:
    layer = Image.new("RGBA", img.size, (0, 0, 0, 0))
    ImageDraw.Draw(layer).polygon(poly, fill=color + (alpha,))
    layer = layer.filter(ImageFilter.GaussianBlur(blur))
    out = img.convert("RGBA")
    out.alpha_composite(layer)
    return out.convert("RGB")


def vignette(img: Image.Image, strength: int = 150) -> Image.Image:
    mask = Image.new("L", img.size, 0)
    md = ImageDraw.Draw(mask)
    md.ellipse([-CW * 0.15, -CH * 0.25, CW * 1.15, CH * 1.25], fill=255)
    mask = mask.filter(ImageFilter.GaussianBlur(120))
    dark = Image.new("RGB", img.size, (8, 6, 6))
    return Image.composite(img, Image.blend(img, dark, strength / 255), mask)


def card_sun_on_floorboards():
    """Fragment: a patch of sun crossing floorboards, from above."""
    img, d = card_canvas("5a3b26", "4a2f1e")
    for i in range(0, CH + 200, 46):
        d.line([(0, i), (CW, i - 200)], fill=(40, 25, 16), width=3)
        for k in range(6):
            x = (i * 7 + k * 263) % CW
            d.line([(x, i - x * 200 / CW - 23), (x, i - x * 200 / CW + 23)], fill=(46, 29, 18), width=2)
    sun = [(380, 120), (900, 40), (1040, 540), (520, 640)]
    img = glow(img, sun, (255, 214, 140), 150, 18)
    d = ImageDraw.Draw(img)
    # Window mullions crossing the light.
    for t in (0.36, 0.68):
        a = (380 + (900 - 380) * t, 120 + (40 - 120) * t)
        b = (520 + (1040 - 520) * t, 640 + (540 - 640) * t)
        d.line([a, b], fill=(120, 80, 50), width=18)
    d.line([(450, 380), (970, 290)], fill=(120, 80, 50), width=18)
    for k in range(40):
        x, y = 420 + (k * 97) % 560, 120 + (k * 53) % 480
        d.ellipse([x, y, x + 3, y + 3], fill=(255, 236, 200))
    vignette(img).save(CARDS / "fragment_sun.png")


def card_floor_from_low():
    """Fragment: a floor seen from four inches up."""
    img, d = card_canvas("cfc2ad", "8a6a4a")
    horizon = 250
    d.rectangle([0, 0, CW, horizon], fill=(214, 206, 190))
    d.rectangle([0, horizon - 30, CW, horizon], fill=(190, 178, 160))
    # Boards converging on a point far off.
    vx = 760
    for k in range(-14, 26):
        x = vx + k * 140
        d.line([(vx + k * 8, horizon), (x * 3 - vx * 2, CH)], fill=(110, 80, 52), width=3)
    for y in (300, 360, 450, 580):
        d.line([(0, y), (CW, y)], fill=(130, 96, 64), width=2)
    # A chair leg and a table leg, huge and close.
    d.rectangle([150, 0, 230, 650], fill=(70, 52, 38))
    d.rectangle([1010, 0, 1060, 420], fill=(60, 46, 34))
    img = glow(img, [(300, horizon), (980, horizon), (1280, 720), (520, 720)], (255, 220, 150), 90, 30)
    vignette(img, 120).save(CARDS / "fragment_low.png")


def card_grass_eye_height():
    """Fragment: grass at eye height."""
    img, d = card_canvas("bfe0f0", "f7e3b0")
    img = glow(img, [(820, 80), (1000, 80), (1000, 260), (820, 260)], (255, 240, 190), 230, 60)
    d = ImageDraw.Draw(img)
    for k in range(260):
        x = (k * 131) % (CW + 60) - 30
        h = 260 + (k * 89) % 420
        lean = ((k * 37) % 120) - 60
        col = (40 + (k * 13) % 50, 110 + (k * 7) % 70, 40 + (k * 11) % 30)
        d.polygon([(x - 7, CH), (x + 7, CH), (x + lean, CH - h)], fill=col)
    d.rectangle([0, CH - 90, CW, CH], fill=(36, 84, 34))
    vignette(img, 110).save(CARDS / "fragment_grass.png")


def card_smoke_trail():
    """MERITOCRACY: one rocket up clean over Alameda Point."""
    img, d = card_canvas("6f9fcf", "f4d9b8")
    d.rectangle([0, 560, CW, CH], fill=(70, 96, 120))
    d.rectangle([0, 548, CW, 566], fill=(96, 98, 104))
    layer = Image.new("RGBA", img.size, (0, 0, 0, 0))
    ld = ImageDraw.Draw(layer)
    for i in range(120):
        t = i / 120
        x = 640 + 60 * math.sin(t * 2.4) * t + 20 * t
        y = 548 - t * 520
        r = 10 + t * 46
        ld.ellipse([x - r, y - r, x + r, y + r], fill=(238, 236, 232, int(220 - 90 * t)))
    layer = layer.filter(ImageFilter.GaussianBlur(6))
    img = img.convert("RGBA")
    img.alpha_composite(layer)
    d = ImageDraw.Draw(img)
    d.ellipse([624, 10, 640, 30], fill=(255, 250, 230))
    d.rectangle([980, 500, 990, 548], fill=(220, 220, 220))  # the other rocket, still on its pad
    d.polygon([(980, 500), (990, 500), (985, 486)], fill=(220, 220, 220))
    vignette(img.convert("RGB"), 90).save(CARDS / "end_meritocracy.png")


def card_ferry_leaving():
    """MEDIOCRACY: the right ferry leaves; the left one sits empty, ramp down."""
    img, d = card_canvas("e9a86a", "6d6f9a")
    d.rectangle([0, 420, CW, CH], fill=(54, 72, 104))
    for y in range(430, CH, 18):
        d.line([(0, y), (CW, y)], fill=(70, 92, 128), width=2)
    # The pier and the empty ferry, ramp down.
    d.rectangle([0, 470, 330, 500], fill=(110, 84, 60))
    d.polygon([(90, 520), (420, 520), (400, 580), (110, 580)], fill=(236, 232, 224))
    d.rectangle([150, 480, 360, 520], fill=(220, 216, 208))
    d.line([(330, 500), (380, 530)], fill=(90, 70, 50), width=8)
    # The other ferry, far out, leaving a wake.
    d.polygon([(860, 470), (1000, 470), (990, 492), (870, 492)], fill=(240, 236, 228))
    d.rectangle([890, 452, 970, 470], fill=(228, 224, 216))
    for k in range(6):
        d.line([(860 - k * 40, 496 + k * 6), (820 - k * 60, 500 + k * 9)], fill=(200, 210, 225), width=3)
    vignette(img, 90).save(CARDS / "end_mediocracy.png")


def card_mug_on_enter():
    """Felix's keyboard from above: the 009 mug on its side, its weight on the Enter key,
    coffee running out of its mouth across the keys, the monitor's edge gone green."""
    img, d = card_canvas("cfcac0", "b9b3a8")
    ink = (43, 42, 51)
    d.rounded_rectangle([60, 150, 1220, 640], radius=26, fill=(46, 49, 56))
    key = (70, 74, 82)
    for row in range(5):
        y = 180 + row * 88
        for k in range(11):
            x = 90 + k * 84
            d.rounded_rectangle([x, y, x + 70, y + 70], radius=8, fill=key)
    # Enter: tall, on the right, two rows high, with its return arrow.
    d.rounded_rectangle([1020, 268, 1190, 426], radius=10, fill=(92, 96, 106))
    d.line([(1150, 300), (1150, 380), (1070, 380)], fill=(200, 200, 205), width=8)
    d.polygon([(1050, 380), (1078, 362), (1078, 398)], fill=(200, 200, 205))
    # Coffee: puddles running left from the mug's mouth.
    layer = Image.new("RGBA", img.size, (0, 0, 0, 0))
    ld = ImageDraw.Draw(layer)
    for cx, cy, rx, ry in ((870, 360, 90, 60), (790, 400, 80, 50), (720, 380, 60, 36), (840, 450, 70, 40), (660, 410, 40, 24)):
        ld.ellipse([cx - rx, cy - ry, cx + rx, cy + ry], fill=(92, 56, 30, 225))
    layer = layer.filter(ImageFilter.GaussianBlur(4))
    img = img.convert("RGBA")
    img.alpha_composite(layer)
    d = ImageDraw.Draw(img)
    # The mug on its side over Enter: mouth to the left, handle up.
    d.arc([1010, 210, 1110, 300], 180, 360, fill=ink, width=12)
    d.rounded_rectangle([940, 280, 1160, 410], radius=22, fill=(242, 237, 228), outline=ink, width=5)
    d.ellipse([900, 276, 970, 414], fill=(226, 220, 210), outline=ink, width=5)
    d.ellipse([914, 300, 956, 390], fill=(70, 42, 24))
    font = ImageFont.load_default(size=58)
    d.text((1062, 345), "009", fill=ink, font=font, anchor="mm")
    # The edge of the monitor: green.
    d.rectangle([0, 0, 1280, 70], fill=(30, 32, 38))
    d.rectangle([380, 14, 900, 56], fill=(63, 174, 106))
    vignette(img.convert("RGB"), 110).save(CARDS / "mug_on_enter.png")


def card_perch():
    """The match cut: a grey cat in the sunny window of the Perch; Felix's mech passes behind."""
    img, d = card_canvas("2b2a30", "1c1b20")
    win = [360, 80, 920, 560]
    d.rectangle(win, fill=(250, 226, 170))
    # Outside: a hazy yard; the mech walking past, its left arm hanging.
    d.rectangle([360, 400, 920, 560], fill=(214, 196, 150))
    mech = (150, 140, 128)
    d.rectangle([640, 230, 780, 360], fill=mech)
    d.rectangle([660, 190, 750, 232], fill=mech)
    d.rectangle([645, 360, 680, 440], fill=mech)
    d.rectangle([740, 360, 775, 430], fill=mech)
    d.rectangle([785, 240, 815, 380], fill=(128, 118, 108))  # the arm that doesn't work, hanging
    d.rectangle([610, 245, 640, 330], fill=mech)
    d.rectangle([690, 200, 730, 214], fill=(255, 210, 120))
    img = img.filter(ImageFilter.GaussianBlur(3))
    d = ImageDraw.Draw(img)
    # Mullions and sill.
    d.rectangle([636, 80, 644, 560], fill=(60, 50, 44))
    d.rectangle([360, 316, 920, 324], fill=(60, 50, 44))
    d.rectangle([330, 556, 950, 600], fill=(92, 74, 60))
    # The light falling into the room.
    img = glow(img, [(360, 600), (920, 600), (1180, 720), (200, 720)], (255, 214, 140), 120, 20)
    d = ImageDraw.Draw(img)
    # The cat on the sill, a dark shape against the light.
    cat = (70, 70, 76)
    d.ellipse([430, 430, 560, 572], fill=cat)
    d.ellipse([455, 360, 545, 446], fill=cat)
    d.polygon([(462, 384), (478, 336), (498, 372)], fill=cat)
    d.polygon([(502, 372), (522, 336), (538, 384)], fill=cat)
    d.line([(550, 560), (610, 566), (632, 540)], fill=cat, width=14)
    vignette(img, 120).save(CARDS / "perch.png")


def card_striver_ad():
    """The second video: a rooftop at golden hour, quarter-zips, a bell, a leaderboard."""
    img, d = card_canvas("f6c27a", "f19a5c")
    d.rectangle([0, 470, CW, CH], fill=(96, 70, 60))
    d.rectangle([0, 462, CW, 474], fill=(150, 110, 90))
    for k, x in enumerate((180, 300, 420, 560, 700)):
        col = ((52, 60, 84), (70, 80, 70), (60, 60, 64), (84, 64, 70), (50, 70, 96))[k]
        d.rectangle([x, 330, x + 70, 470], fill=col)  # quarter-zips
        d.ellipse([x + 12, 272, x + 58, 330], fill=(90, 64, 52))
        d.rectangle([x + 22, 360, x + 48, 372], fill=(240, 240, 240))  # a lanyard card
    d.ellipse([820, 380, 860, 420], fill=(200, 160, 70))  # the brass bell
    d.rectangle([836, 420, 844, 470], fill=(120, 96, 50))
    # The leaderboard: every name is an animal, so the rows are small pictures.
    d.rectangle([930, 90, 1220, 440], fill=(250, 248, 240))
    for i in range(7):
        y = 112 + i * 46
        d.rectangle([950, y, 990, y + 32], fill=(180, 180, 186))
        d.ellipse([958, y + 6, 982, y + 26], fill=((120, 90, 60), (90, 90, 96), (150, 110, 70), (60, 60, 60), (200, 120, 60), (110, 80, 50), (140, 140, 150))[i])
        d.rectangle([1004, y + 10, 1004 + 180 - i * 18, y + 22], fill=(60, 60, 70))
    vignette(img, 70).save(CARDS / "striver_ad.png")


def card_bay_map():
    """The wall in Felix's room: the Bay as a dark map, green paws blooming out of Mission
    Bay, then blue dots, then orange, then three more colours."""
    img, d = card_canvas("0d1420", "0a0f18")
    land = (34, 40, 50)
    # A rough Bay: the peninsula, the East Bay, the water between.
    d.polygon([(0, 0), (520, 0), (560, 160), (600, 330), (640, 520), (700, 720), (0, 720)], fill=land)
    d.polygon([(760, 0), (1280, 0), (1280, 720), (900, 720), (860, 520), (820, 300), (780, 120)], fill=land)
    d.polygon([(620, 90), (700, 80), (720, 140), (640, 150)], fill=land)  # an island
    for i in range(0, 1280, 64):
        d.line([(i, 0), (i, 720)], fill=(22, 28, 38), width=1)
    for j in range(0, 720, 64):
        d.line([(0, j), (1280, j)], fill=(22, 28, 38), width=1)

    def paw(x, y, r, col):
        d.ellipse([x - r, y - r * 0.8, x + r, y + r * 0.8], fill=col)
        for dx, dy in ((-0.9, -1.1), (-0.3, -1.5), (0.3, -1.5), (0.9, -1.1)):
            d.ellipse([x + dx * r - r * 0.32, y + dy * r - r * 0.32, x + dx * r + r * 0.32, y + dy * r + r * 0.32], fill=col)

    origin = (560, 250)  # Mission Bay
    green = (60, 200, 100)
    for k in range(60):
        ang = k * 2.39996
        rad = 14 * math.sqrt(k) * 4.2
        paw(origin[0] + math.cos(ang) * rad, origin[1] + math.sin(ang) * rad * 0.9, 7 if k else 12, green)
    for (cx, cy, col, n) in (
        (980, 260, (70, 140, 230), 40),
        (900, 560, (240, 150, 50), 36),
        (300, 520, (200, 80, 200), 26),
        (1120, 120, (230, 220, 80), 22),
        (220, 160, (120, 220, 220), 22),
    ):
        for k in range(n):
            ang = k * 2.39996
            rad = 11 * math.sqrt(k) * 3.4
            x, y = cx + math.cos(ang) * rad, cy + math.sin(ang) * rad * 0.9
            d.ellipse([x - 5, y - 5, x + 5, y + 5], fill=col)
    vignette(img, 100).save(CARDS / "bay_map.png")


def cards():
    CARDS.mkdir(parents=True, exist_ok=True)
    card_sun_on_floorboards()
    card_floor_from_low()
    card_grass_eye_height()
    card_smoke_trail()
    card_ferry_leaving()
    card_mug_on_enter()
    card_perch()
    card_striver_ad()
    card_bay_map()


def main():
    CITY.mkdir(parents=True, exist_ok=True)
    victorian("victorian_pink", "e6a8b8", "f6f1e8", "8e4a6a")
    victorian("victorian_blue", "8fb4d9", "f6f1e8", "2f4f7a")
    victorian("victorian_mint", "a8d8bf", "f6f1e8", "3d7a5c")
    victorian("victorian_butter", "f1d98c", "f6f1e8", "9a6a2a")
    victorian("victorian_lavender", "c3b3e0", "f6f1e8", "5d4a8a")
    shopfront("shop_cafe", "d9cbb4", "2f6b4f", sign="2f6b4f")
    shopfront("shop_pharmacy", "e9e7e2", "2fa84f", sign="2fa84f")
    shopfront("shop_vet", "e9e7e2", "2fa84f", glow=True, paw=True)
    shopfront("shop_bank", "cfc6b6", "6b6f78", sign="6b6f78")
    shopfront("shop_bank_vet", "cfc6b6", "2fa84f", glow=True, paw=True)
    shopfront("shop_gym", "35373e", "d6336c", sign="d6336c")
    shopfront("shop_qr", "f1efe9", "9aa1a9", qr=True)
    shopfront("shop_lab_vet", "d0d3d8", "2fa84f", glow=True, paw=True)
    palm()
    tree()
    tree("park_tree", "3d7d3a")
    ferry("ferry_rope", "9b1b30")
    ferry("ferry_table", "2a6db5")
    rocket()
    smoke_trail()
    for entry in [
        ("robotaxi", robotaxi),
        ("delivery_bot", delivery_bot),
        ("billboard", billboard, 120),
        ("planter", planter),
        ("planter_sun", planter_sun),
        ("canopy", canopy, 104),
        ("velvet_rope", velvet_rope),
        ("folding_table", folding_table),
        ("cat_tree", cat_tree),
        ("counter_glass", lambda c: counter(c, True)),
        ("counter", lambda c: counter(c, False)),
        ("desk_mug", lambda c: desk(c, "edge")),
        ("desk_mug_on_keys", lambda c: desk(c, "keys")),
        ("desk", lambda c: desk(c, None)),
        ("nap_pod", nap_pod),
        ("whiteboard", lambda c: whiteboard(c, False), 100),
        ("whiteboard_kf", lambda c: whiteboard(c, True), 100),
        ("screen_window", screen_window),
        ("drone", drone),
        ("phone_locker", phone_locker),
        ("mailbox", mailbox),
        ("laptop_table", laptop_table),
        ("blanket", blanket),
        ("playground", playground),
        ("dog", dog),
        ("grey_cat", grey_cat),
        ("intercom", intercom),
        ("plaque", plaque),
        ("lilies", lilies),
        ("flyers", flyers, 96),
        ("cardboard_sign", cardboard_sign),
        ("cafe_counter", cafe_counter),
        ("gym_window", gym_window),
        ("storefront_window", storefront_window),
        ("sunbeam", sunbeam),
        ("bay_overlook", bay_overlook),
        ("phone", phone_prop),
        ("vet_bench", vet_bench),
        ("tablet_stand", tablet_stand),
        ("fire_extinguisher", fire_extinguisher),
        ("snack_shelf", snack_shelf),
        ("sign_in_desk", sign_in_desk),
        ("couch", couch),
        ("pier_post", pier_post),
    ]:
        name, fn, *up = entry
        prop(name, fn, up=up[0] if up else 78)
    lorraine()
    cards()
    print(f"wrote {len(list(CITY.glob('*.png')))} city sprites and Lorraine")


if __name__ == "__main__":
    main()

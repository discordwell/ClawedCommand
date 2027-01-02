"""Small drawing kit for the cast: furry shapes, jointed parts, frames.

A character is a list of `Part`s, back to front. A pose moves the parts by name.
Each part draws in the 128 by 128 frame, so its joint is a point in that frame.
`render` turns posed parts into one frame with rsvg-convert and puts the thick
dark outline around the whole figure, as the older sprites have it.
"""

import base64
import io
import math
import random
import subprocess
from dataclasses import dataclass, field

import numpy as np
from PIL import Image

INK = "#17120f"
FRAME = 128
SCALE = 6


def _spline(pts, n=10):
    """Closed Catmull-Rom curve through (x, y, fur depth) points."""
    p = [(q[0], q[1], q[2] if len(q) > 2 else 0.0) for q in pts]
    out = []
    for i in range(len(p)):
        a, b, c, d = p[i - 1], p[i], p[(i + 1) % len(p)], p[(i + 2) % len(p)]
        for k in range(n):
            t = k / n
            out.append(
                tuple(
                    0.5
                    * (
                        2 * b[j]
                        + (c[j] - a[j]) * t
                        + (2 * a[j] - 5 * b[j] + 4 * c[j] - d[j]) * t * t
                        + (3 * b[j] - a[j] - 3 * c[j] + d[j]) * t**3
                    )
                    for j in range(3)
                )
            )
    return out


def blob(pts, seed=0, step=4.5, flow=(0.0, 1.0)):
    """Closed path. A point with a third number has fur of that depth there."""
    rnd = random.Random(seed)
    s = _spline(pts)
    area = sum(s[i - 1][0] * s[i][1] - s[i][0] * s[i - 1][1] for i in range(len(s)))
    side = 1 if area > 0 else -1
    # Walk along the outline in even steps.
    walk, run, want = [s[0]], 0.0, step
    for a, b in zip(s, s[1:] + s[:1]):
        run += math.dist(a[:2], b[:2])
        if run >= want:
            walk.append(b)
            want = run + step * rnd.uniform(0.8, 1.25)
    d = f"M{walk[0][0]:.2f},{walk[0][1]:.2f}"
    for a, b in zip(walk, walk[1:] + walk[:1]):
        tx, ty = b[0] - a[0], b[1] - a[1]
        ln = math.hypot(tx, ty) or 1.0
        nx, ny = side * ty / ln, -side * tx / ln
        fur = max(0.0, (a[2] + b[2]) / 2)
        if fur > 0.2:
            fur *= rnd.uniform(0.7, 1.25)
            along = (tx * flow[0] + ty * flow[1]) / ln
            m = 0.5 + 0.45 * along
            x = a[0] + tx * m + nx * fur + flow[0] * fur * 0.7
            y = a[1] + ty * m + ny * fur + flow[1] * fur * 0.7
            d += f"L{x:.2f},{y:.2f}"
        d += f"L{b[0]:.2f},{b[1]:.2f}"
    return d + "Z"


def line(d, width=1.6, color=INK, cap="round"):
    return (
        f'<path d="{d}" fill="none" stroke="{color}" stroke-width="{width}" '
        f'stroke-linecap="{cap}" stroke-linejoin="round"/>'
    )


def fill(d, color, stroke=0.0, extra=""):
    pen = (
        f' stroke="{INK}" stroke-width="{stroke}" stroke-linejoin="round"'
        if stroke
        else ""
    )
    return f'<path d="{d}" fill="{color}"{pen}{extra}/>'


def ellipse(cx, cy, rx, ry, color, stroke=0.0, rot=0.0):
    pen = f' stroke="{INK}" stroke-width="{stroke}"' if stroke else ""
    return (
        f'<ellipse cx="{cx}" cy="{cy}" rx="{rx}" ry="{ry}" fill="{color}"{pen} '
        f'transform="rotate({rot} {cx} {cy})"/>'
    )


def tufts(spots, color, angle=90.0, length=6.0, width=2.0, seed=1):
    """Short pointed locks of fur at the given spots."""
    rnd = random.Random(seed)
    out = ""
    for x, y in spots:
        a = math.radians(angle + rnd.uniform(-14, 14))
        ln = length * rnd.uniform(0.75, 1.2)
        px, py = -math.sin(a) * width / 2, math.cos(a) * width / 2
        ex, ey = x + math.cos(a) * ln, y + math.sin(a) * ln
        out += f"M{x + px:.2f},{y + py:.2f}L{ex:.2f},{ey:.2f}L{x - px:.2f},{y - py:.2f}Z"
    return f'<path d="{out}" fill="{color}"/>'


_clips = 0


def grain(d, dark, light, angle=100.0, seed=1, gap=5.0, length=6.5):
    """Locks of fur all over the box around path `d`, for `cel` to clip."""
    xy = [tuple(map(float, q.split(","))) for q in d[1:-1].split("L")]
    x0, x1 = min(q[0] for q in xy), max(q[0] for q in xy)
    y0, y1 = min(q[1] for q in xy), max(q[1] for q in xy)
    rnd = random.Random(seed)
    spots = [[], []]
    y, row = y0, 0
    while y < y1:
        x = x0 + (row % 2) * gap / 2
        while x < x1:
            spot = (x + rnd.uniform(-1.4, 1.4), y + rnd.uniform(-1.4, 1.4))
            # Light locks on the lit side, dark ones on the other.
            lit = (x - x0) / (x1 - x0 + 1) + rnd.uniform(-0.35, 0.35) > 0.5
            spots[lit].append(spot)
            x += gap
        y += gap * 0.9
        row += 1
    return tufts(spots[0], dark, angle, length, 2.1, seed) + tufts(
        spots[1], light, angle, length, 1.8, seed + 1
    )


def cel(d, shade, base, light=None, shift=(2.6, -2.4), stroke=1.7, inside=""):
    """A flat shaded shape: the shade shows on the side away from the light."""
    global _clips
    _clips += 1
    c = f"c{_clips}"
    s = f'<clipPath id="{c}"><path d="{d}"/></clipPath>' + fill(d, shade)
    s += f'<g clip-path="url(#{c})">'
    s += f'<g transform="translate({shift[0]},{shift[1]})">{fill(d, base)}</g>'
    if light:
        s += (
            f'<g transform="translate({shift[0] * 3.4},{shift[1] * 3.4})">'
            f"{fill(d, light)}</g>"
        )
    s += inside + "</g>"
    if stroke:
        s += fill(d, "none", stroke)
    return s


def picture(img: Image.Image, x, y, w, mirror=False):
    """A cut-out picture, `w` wide, its top left corner at x, y."""
    buf = io.BytesIO()
    img.save(buf, "PNG")
    h = w * img.height / img.width
    b64 = base64.b64encode(buf.getvalue()).decode()
    flip = f' transform="translate({2 * x + w},0) scale(-1,1)"' if mirror else ""
    return (
        f'<image x="{x}" y="{y}" width="{w}" height="{h}"{flip} '
        f'xlink:href="data:image/png;base64,{b64}"/>'
    )


@dataclass
class Part:
    name: str
    joint: tuple
    svg: str
    parent: str = ""
    # Drawn over the finished outline: sparks, swooshes.
    glow: bool = False


@dataclass
class Pose:
    """Per part: (turn in degrees, move x, move y[, size])."""

    moves: dict = field(default_factory=dict)
    show: set = field(default_factory=set)
    # The whole figure to the side, to keep a long weapon in the frame.
    at_x: float = 0.0


def _matrix(parts, pose, name):
    by = {p.name: p for p in parts}
    chain, p = [], by[name]
    while p:
        chain.append(p)
        p = by.get(p.parent)
    s = ""
    for q in reversed(chain):
        mv = pose.moves.get(q.name, (0, 0, 0))
        r, dx, dy = mv[:3]
        k = mv[3] if len(mv) > 3 else 1
        jx, jy = q.joint
        s += f"translate({dx},{dy}) rotate({r} {jx} {jy}) "
        if k != 1:
            s += f"translate({jx},{jy}) scale({k}) translate({-jx},{-jy}) "
    return s


def rasterize(body, wide=FRAME):
    svg = (
        '<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" '
        f'viewBox="0 0 {wide} {FRAME}" width="{wide * SCALE}" height="{FRAME * SCALE}">'
        f"{body}</svg>"
    )
    png = subprocess.run(
        ["rsvg-convert", "--unlimited"], input=svg.encode(), capture_output=True, check=True
    ).stdout
    return Image.open(io.BytesIO(png)).convert("RGBA")


def rim_of(img: Image.Image, width: float, color=(23, 18, 15)):
    """A dark shape `width` frame pixels larger than the figure, to go behind it."""
    r = width * SCALE
    pad = int(r) + 2
    a = np.pad(np.asarray(img)[..., 3].astype(np.int16), pad)
    out = a.copy()
    for ring in (r, r * 0.55):
        for k in range(28):
            dx = round(ring * math.cos(k * math.tau / 28))
            dy = round(ring * math.sin(k * math.tau / 28))
            out = np.maximum(out, np.roll(np.roll(a, dy, 0), dx, 1))
    out = out[pad:-pad, pad:-pad]
    rim = np.zeros((*out.shape, 4), np.uint8)
    rim[..., :3] = color
    rim[..., 3] = out
    return Image.fromarray(rim)


def outline(img: Image.Image, width: float):
    """Put a dark rim behind the figure."""
    base = rim_of(img, width)
    base.alpha_composite(img)
    return base


def shrink(img: Image.Image) -> Image.Image:
    wide = round(img.width / SCALE)
    return img.convert("RGBa").resize((wide, FRAME), Image.LANCZOS).convert("RGBA")


def pieces(parts, rim=1.9, size=0.84, foot=(60, 113), at=(60, 112), wide=160) -> Image.Image:
    """Every part by itself, for the puppets (crates/cc_puppet, `How::Drawn`).

    One column a part, the body last. Below each is its rim: all the rims go
    behind all the parts. What glows has none, and may reach past the frame;
    of a spark the first is enough.
    """
    order = [p for p in parts if p.name not in ("body", "spark2")] + [p for p in parts if p.name == "body"]
    out = Image.new("RGBA", (wide * len(order), FRAME * 2))
    for i, part in enumerate(order):
        img = rasterize(f'<g transform="translate({at[0]},{at[1]}) scale({size}) translate({-foot[0]},{-foot[1]})">{part.svg}</g>', wide)
        out.paste(shrink(img), (wide * i, 0))
        if not part.glow:
            out.paste(shrink(rim_of(img, rim)), (wide * i, FRAME))
    return out


def render(parts, pose, rim=1.9, size=0.84, foot=(60, 113), at=(60, 112)) -> Image.Image:
    """One frame. The figure is drawn `size` large, its `foot` point put `at`."""

    def group(glow):
        return (
            f'<g transform="translate({at[0] + pose.at_x},{at[1]}) scale({size}) '
            f'translate({-foot[0]},{-foot[1]})">'
        ) + "".join(
            f'<g transform="{_matrix(parts, pose, p.name)}">{p.svg}</g>'
            for p in parts
            if p.glow == glow and (not glow or p.name in pose.show)
        ) + "</g>"

    img = outline(rasterize(group(False)), rim)
    if pose.show:
        img.alpha_composite(rasterize(group(True)))
    return shrink(img)


def save(img: Image.Image, path):
    """Write a small PNG: 256 colours of its own, unless that would show."""
    img.save(path, optimize=True)
    subprocess.run(
        ["pngquant", "--quality", "85-99", "--strip", "--force", "--ext", ".png", "--", str(path)],
        stderr=subprocess.DEVNULL,
    )


def sheet(frames) -> Image.Image:
    out = Image.new("RGBA", (FRAME * len(frames), FRAME))
    for i, f in enumerate(frames):
        out.paste(f, (i * FRAME, 0))
    return out

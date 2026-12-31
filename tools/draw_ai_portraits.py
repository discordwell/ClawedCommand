#!/usr/bin/env python3
"""Draw the four AIs that had no portrait: Le Chat, Claudeus Maximus, Deepseek, Grok.

    python3 tools/draw_ai_portraits.py [name ...]

A face in one colour on a dark data screen, like Gemineye and Llhama. The face is
SVG in six tones of the colour; the dots, the slipped rows, the glow and the worn
edge are put on after. Writes assets/portraits/ai_*.png (512 by 512).
Needs rsvg-convert, Pillow and numpy.
"""

import io
import math
import random
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))

from cast.rig import blob, tufts  # noqa: E402

N = 512


def tones(rgb):
    """Six steps from near black to near white through the colour."""
    c = np.array(rgb, float)
    steps = [c * 0.07, c * 0.2, c * 0.42, c * 0.72, c, c * 0.35 + 255 * 0.65]
    return ["#%02x%02x%02x" % tuple(int(min(255, v)) for v in s) for s in steps]


def both(svg):
    """A half and its mirror image."""
    return svg + f'<g transform="translate({N},0) scale(-1,1)">{svg}</g>'


def shape(d, fill, stroke=None, w=0.0, op=1.0):
    pen = f' stroke="{stroke}" stroke-width="{w}" stroke-linejoin="round" stroke-linecap="round"' if stroke else ""
    return f'<path d="{d}" fill="{fill}"{pen} opacity="{op}"/>'


def oval(x, y, rx, ry, fill, stroke=None, w=0.0, rot=0, op=1.0):
    pen = f' stroke="{stroke}" stroke-width="{w}"' if stroke else ""
    return f'<ellipse cx="{x}" cy="{y}" rx="{rx}" ry="{ry}" fill="{fill}"{pen} opacity="{op}" transform="rotate({rot} {x} {y})"/>'


def clipped(d, inside, name):
    return f'<clipPath id="{name}"><path d="{d}"/></clipPath><g clip-path="url(#{name})">{inside}</g>'


def hair(x0, y0, x1, y1, angle, color, n, length, width, seed):
    r = random.Random(seed)
    spots = [(r.uniform(x0, x1), r.uniform(y0, y1)) for _ in range(n)]
    return tufts(spots, color, angle, length, width, seed)


def eye(x, y, r, t, look=(0, 0), lid=0.0, tilt=0.0, slit=False):
    """Bright iris, dark pupil, two lights; `lid` closes it from above."""
    s = oval(x, y, r * 1.22, r * 1.16, t[0]) + oval(x, y, r, r, t[3], t[5], r * 0.09)
    s += oval(x, y + r * 0.22, r * 0.78, r * 0.66, t[4])
    px, py = x + look[0], y + look[1]
    s += oval(px, py, r * (0.2 if slit else 0.52), r * 0.62, t[0])
    s += oval(px - r * 0.24, py - r * 0.3, r * 0.2, r * 0.22, "#ffffff") + oval(px + r * 0.26, py + r * 0.3, r * 0.1, r * 0.1, t[5])
    if lid:
        h = y - r * 1.25 + r * 2.4 * lid
        s += f'<g transform="rotate({tilt} {x} {y})">' + shape(f"M{x - r * 1.35},{y - r * 1.5}H{x + r * 1.35}V{h}Q{x},{h + r * 0.24} {x - r * 1.35},{h}Z", t[1]) + shape(f"M{x - r * 1.3},{h}Q{x},{h + r * 0.24} {x + r * 1.3},{h}", "none", t[5], r * 0.1) + "</g>"
    return s


def collar(t, inner=""):
    s = shape("M148,352Q256,408 364,352L374,392Q256,456 138,392Z", t[1], t[4], 3.5)
    s += shape("M150,364Q256,420 362,364", "none", t[3], 2) + both(shape("M196,378l-5,34M172,369l-7,33", "none", t[3], 2.5))
    s += shape("M216,384H296L302,396V416L292,428H220L210,416V396Z", t[2], t[5], 3) + (inner or shape("M232,394H280V417H232Z", t[5]))
    return s


def label(x, y, text, color, size=15, rot=0, op=1.0, anchor="start"):
    return (
        f'<text x="{x}" y="{y}" font-family="DejaVu Sans Mono, monospace" font-weight="bold" font-size="{size}" '
        f'fill="{color}" text-anchor="{anchor}" opacity="{op}" transform="rotate({rot} {x} {y})">{text}</text>'
    )


# --------------------------------------------------------------------- faces


def le_chat(t):
    """A cat who will certainly do it: big eyes, all teeth, ticks in the air."""
    ear = shape("M118,206L108,66Q112,54 126,62L228,128Z", t[1], t[5], 5) + shape("M136,170L128,92L190,136Z", t[3]) + hair(134, 118, 176, 150, 60, t[5], 9, 34, 9, 4)
    head = blob([(256, 116, 4), (330, 128, 7), (390, 178, 9), (410, 244, 14), (386, 306, 18), (330, 352, 14), (256, 372, 6), (182, 352, 14), (126, 306, 18), (102, 244, 14), (122, 178, 9), (182, 128, 7)], 3, 17, (0, 0.5))
    inside = shape(head, t[1]) + hair(100, 130, 412, 360, 90, t[2], 120, 26, 7, 5)
    # Tabby bars on the brow and the cheeks.
    inside += shape("M249,112L256,186L263,112ZM222,116L236,176L240,112ZM290,116L276,176L272,112Z", t[4])
    inside += both(shape("M104,236L160,250L106,258ZM108,278L162,276L122,302Z", t[4]))
    inside += both(shape("M256,236Q206,222 176,262Q150,306 196,340Q226,362 256,362Z", t[3])) + both(shape("M256,254Q214,250 196,284Q184,324 214,342Q236,354 256,354Z", t[4]))
    inside += both(hair(170, 292, 250, 340, 80, t[5], 16, 22, 6, 8))
    s = both(ear) + clipped(head, inside, "f") + shape(head, "none", t[5], 5)
    s += both(eye(190, 222, 40, t, (4, 2))) + both(shape("M142,172Q178,146 222,166", "none", t[5], 8))
    s += shape("M236,268H276Q278,284 256,294Q234,284 236,268Z", t[0], t[5], 3) + shape("M244,273h16", "none", t[5], 3)
    s += shape("M180,296Q256,318 332,296Q330,356 256,362Q182,356 180,296Z", t[0], t[5], 4) + shape("M188,302Q256,322 324,302L318,318Q256,334 194,318Z", "#ffffff") + shape("M212,346Q256,322 300,346Q280,358 256,358Q232,358 212,346Z", t[3])
    s += shape("M222,309v16M239,312v17M256,313v17M273,312v17M290,309v16", "none", t[2], 2)
    s += both(shape("M168,290L64,272M166,302L58,304M170,314L70,336", "none", t[5], 3))
    bell = oval(256, 408, 18, 17, t[4], t[5], 3) + shape("M240,406h32M256,410v12", "none", t[0], 4)
    icons = ""
    for x, y, w, txt in ((30, 60, 74, "OUI!"), (398, 40, 84, "YES!"), (412, 128, 70, "SURE")):
        icons += shape(f"M{x},{y}h{w}v34h{-w + 26}l-12,13v-13h-14Z", t[1], t[4], 3) + label(x + w / 2, y + 24, txt, t[5], 20, anchor="middle")
    icons += "".join(oval(x, y, 17, 17, t[1], t[4], 3) + shape(f"M{x - 8},{y}l6,7l11,-13", "none", t[5], 4) for x, y in ((42, 178), (470, 236), (48, 400), (462, 388)))
    return icons, s, collar(t, bell)


def claudeus(t):
    """A mouse with a laurel wreath, who has more to say than fits the screen."""
    ear = oval(116, 134, 82, 84, t[1], t[5], 5) + oval(120, 140, 58, 62, t[2]) + oval(124, 148, 40, 45, t[3]) + "".join(shape(f"M124,148L{124 + 62 * math.cos(a):.0f},{148 + 64 * math.sin(a):.0f}", "none", t[1], 2) for a in (2.4, 2.9, 3.5, 4.0, 4.6, 5.1)) + oval(124, 148, 20, 23, "none", t[5], 2) + oval(124, 148, 40, 45, "none", t[4], 2)
    head = blob([(256, 134, 3), (324, 148, 6), (372, 200, 8), (378, 262, 12), (344, 316, 12), (296, 352, 8), (256, 366, 4), (216, 352, 8), (168, 316, 12), (134, 262, 12), (140, 200, 8), (188, 148, 6)], 5, 15, (0, 0.5))
    inside = shape(head, t[1]) + hair(130, 140, 380, 350, 90, t[2], 110, 24, 6, 5)
    inside += both(shape("M256,246Q214,240 196,280Q190,320 222,344Q240,354 256,354Z", t[4])) + both(hair(196, 286, 250, 336, 85, t[5], 14, 20, 5, 9))
    inside += both(shape("M140,262Q168,256 180,284Q164,312 142,300Z", t[3], op=0.8))
    s = both(ear) + clipped(head, inside, "f") + shape(head, "none", t[5], 5)
    s += both(eye(196, 230, 35, t, (6, -2))) + both(shape("M150,192Q176,164 216,184", "none", t[5], 7))
    s += oval(256, 286, 19, 14, t[0], t[5], 3) + oval(251, 281, 6, 3.4, t[5])
    s += shape("M222,316Q240,330 256,316Q272,330 290,316", "none", t[5], 5) + shape("M247,324h18v20h-18Z", "#ffffff", t[1], 2) + shape("M256,325v18", "none", t[2], 2)
    s += both(shape("M206,300L96,284M204,310L88,316M208,320L104,346", "none", t[5], 2.6))
    leaves = ""
    for k in range(7):
        a = math.radians(196 + k * 11.5)
        x, y = 256 + 122 * math.cos(a), 226 + 112 * math.sin(a)
        for side in (-1, 1):
            q = math.degrees(a) + 90 + side * 34
            leaves += f'<g transform="translate({x:.1f},{y:.1f}) rotate({q:.1f})">' + shape("M0,0Q16,-14 38,-2Q18,12 0,0Z", t[4], t[0], 2.4) + shape("M2,0L30,-1", "none", t[1], 2) + "</g>"
    s += both(leaves) + shape("M244,112h24v16h-24Z", t[5], t[0], 3)
    icons = ""
    r = random.Random(7)
    for x0, w, y0, n in ((14, 88, 236, 15), (412, 88, 236, 15), (196, 120, 14, 5)):
        for k in range(n):
            icons += shape(f"M{x0},{y0 + k * 12}h{r.uniform(0.35, 1) * w:.0f}", "none", t[4] if r.random() < 0.3 else t[3], 4)
    for x, y, q in ((38, 36, 24), (82, 18, 13), (470, 40, 26), (424, 18, 13)):
        icons += oval(x, y, q, q * 0.78, t[1], t[4], 2.6)
    icons += label(38, 42, "...", t[5], 20, anchor="middle") + label(470, 47, "17", t[5], 22, anchor="middle")
    return icons, s, collar(t)


def deepseek(t):
    """A badger in no hurry; the stripe on its head is a loading bar."""
    ear = shape(blob([(132, 162, 3), (110, 128, 5), (122, 98, 5), (156, 92, 4), (186, 120, 3), (170, 160)], 3, 9), t[1], t[5], 5) + oval(142, 126, 17, 20, t[3])
    head = blob([(256, 100, 3), (326, 116, 7), (384, 176, 10), (412, 250, 18), (384, 318, 20), (326, 356, 14), (256, 376, 6), (186, 356, 14), (128, 318, 20), (100, 250, 18), (128, 176, 10), (186, 116, 7)], 6, 17, (0, 0.6))
    inside = shape(head, t[4]) + hair(90, 120, 422, 370, 95, t[3], 120, 30, 8, 5) + hair(90, 200, 422, 370, 90, t[5], 50, 28, 7, 6)
    # Two dark bands from the brow over the eyes to the muzzle.
    band = blob([(232, 98), (180, 112, 3), (136, 176, 6), (132, 246, 9), (164, 300, 7), (206, 318, 3), (232, 276), (236, 180)], 4, 12)
    inside += both(shape(band, t[1]) + clipped(band, hair(130, 100, 240, 310, 100, t[2], 60, 24, 6, 9), "b"))
    inside += both(shape("M256,262Q222,262 210,300Q206,340 232,356L256,360Z", t[5]))
    s = both(ear) + clipped(head, inside, "f") + shape(head, "none", t[5], 5)
    s += both(eye(186, 238, 29, t, (6, 3), 0.42, 9)) + both(shape("M140,214Q176,192 226,226", "none", t[5], 9))
    s += shape("M222,276Q256,262 290,276Q290,302 256,312Q222,302 222,276Z", t[0], t[5], 3.5) + oval(246, 282, 11, 4.5, t[4])
    s += shape("M256,312v18M208,342Q234,346 256,331Q278,346 304,342", "none", t[1], 6)
    s += shape("M240,112h32v128h-32Z", t[0], t[5], 3) + "".join(shape(f"M246,{226 - k * 14}h20v9h-20Z", t[5] if k < 5 else t[2]) for k in range(8))
    icons = ""
    # Layers of rock with a bore going down, and a small clock.
    for k in range(6):
        y = 300 + k * 26
        icons += shape(f"M8,{y}q18,-12 36,0t36,0M432,{y}q18,-12 36,0t36,0", "none", t[3], 3)
    icons += shape("M44,250v178M468,250v178", "none", t[5], 3) + shape("M36,428h16l-8,16ZM460,428h16l-8,16Z", t[5])
    icons += oval(56, 78, 30, 30, t[0], t[4], 3) + shape("M56,78V56M56,78l14,9", "none", t[5], 4)
    icons += label(456, 74, "62%", t[5], 26, anchor="middle") + shape("M418,88h76v9h-76Z", "none", t[4], 2) + shape("M420,90h46v5h-46Z", t[5])
    icons += "".join(oval(456, 150, q, q * 0.62, "none", t[3], 2.4) for q in (12, 24, 36))
    return icons, s, collar(t, "".join(shape(f"M{228 + k * 15},395h9v22h-9Z", t[5] if k < 2 else t[3]) for k in range(4)))


def grok(t):
    """An axolotl with feathered gills, a very wide smile and a small skull pin."""
    gills = ""
    for (x, y), a, ln in (((142, 196), 214, 122), ((126, 240), 184, 126), ((138, 288), 154, 112)):
        r = math.radians(a)
        ex, ey = x + math.cos(r) * ln, y + math.sin(r) * ln
        plume = ""
        for k in range(1, 11):
            q = k / 10
            bx, by = x + (ex - x) * q, y + (ey - y) * q
            for side in (-1, 1):
                b = r + side * 1.05
                m = 30 * (1 - 0.55 * q) + 6
                plume += f"M{bx:.0f},{by:.0f}l{math.cos(b) * m:.0f},{math.sin(b) * m:.0f}"
        gills += shape(plume, "none", t[0], 11) + shape(plume, "none", t[4], 6) + shape(f"M{x},{y}L{ex:.0f},{ey:.0f}", "none", t[0], 17) + shape(f"M{x},{y}L{ex:.0f},{ey:.0f}", "none", t[3], 11) + oval(ex, ey, 7, 7, t[5])
    head = "M256,128C336,126 392,176 398,244C402,312 334,352 256,352C178,352 110,312 114,244C120,176 176,126 256,128Z"
    inside = shape(head, t[2]) + oval(256, 200, 128, 66, t[3]) + oval(236, 172, 74, 26, t[4], op=0.75) + both(oval(150, 290, 26, 15, t[4], op=0.8))
    inside += "".join(oval(x, y, q, q * 0.8, t[1]) for x, y, q in ((236, 150, 6), (290, 158, 8), (268, 180, 5), (322, 196, 6), (192, 168, 6), (344, 226, 5), (168, 206, 5)))
    s = both(gills) + clipped(head, inside, "f") + shape(head, "none", t[5], 5)
    s += both(eye(178, 236, 27, t, (3, 0), 0.3, -10)) + both(shape("M138,196L208,216", "none", t[0], 13) + shape("M138,196L208,216", "none", t[5], 7))
    s += both(oval(243, 262, 4, 3, t[0]))
    s += shape("M146,274Q190,304 256,304Q322,304 366,274Q344,338 256,340Q168,338 146,274Z", t[0], t[5], 5)
    s += "".join(shape(f"M{x - 7},{y}h14l-7,{h}Z", "#ffffff") for x, y, h in ((186, 298, 13), (212, 303, 15), (300, 303, 15), (326, 298, 13)))
    s += shape("M214,336Q256,314 298,336Q278,341 256,341Q234,341 214,336Z", t[3])

    def skull(x, y, k):
        return f'<g transform="translate({x},{y}) scale({k})">' + shape("M-14,4C-18,-20 18,-20 14,4L9,8V16H-9V8Z", t[1], t[4], 3) + oval(-6, 0, 3.6, 4.4, t[5]) + oval(6, 0, 3.6, 4.4, t[5]) + shape("M-3,16v-5M3,16v-5", "none", t[4], 2) + "</g>"

    icons = skull(48, 60, 1.3) + skull(462, 446, 1.0) + skull(452, 66, 1.0)
    icons += "".join(oval(x, y, q, q, "none", t[3], 2.6) + oval(x - q * 0.3, y - q * 0.3, q * 0.2, q * 0.2, t[5]) for x, y, q in ((88, 404, 13), (62, 366, 8), (112, 444, 7), (420, 410, 12), (446, 370, 7), (398, 110, 8), (110, 92, 9)))
    icons += shape("M150,40h30l10,-16l14,34l12,-26l8,8h38l12,-20l12,30l10,-10h60", "none", t[4], 3)
    return icons, s, collar(t, f'<g transform="translate(256,405) scale(0.9)">' + shape("M-14,4C-18,-20 18,-20 14,4L9,8V14H-9V8Z", t[5], t[0], 2) + oval(-6, 0, 4, 4.6, t[0]) + oval(6, 0, 4, 4.6, t[0]) + "</g>")


FACES = {
    "le_chat": (le_chat, (58, 164, 255), 11),
    "claudeus_maximus": (claudeus, (64, 226, 108), 12),
    # Bone white, as a badger is black and white and amber is Llhama's.
    "deepseek": (deepseek, (236, 214, 178), 13),
    "grok": (grok, (255, 84, 158), 14),
}


# -------------------------------------------------------------------- screen


def raster(body):
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {N} {N}" width="{N * 2}" height="{N * 2}">{body}</svg>'
    png = subprocess.run(["rsvg-convert"], input=svg.encode(), capture_output=True, check=True).stdout
    img = Image.open(io.BytesIO(png)).convert("RGBA").convert("RGBa").resize((N, N), Image.LANCZOS)
    return np.asarray(img, np.float32)


def noise(rng, cell):
    small = Image.fromarray((rng.random((N // cell + 2, N // cell + 2)) * 255).astype(np.uint8))
    return np.asarray(small.resize((N, N), Image.BICUBIC), np.float32) / 255


def over(base, top):
    a = top[..., 3:] / 255
    return base * (1 - a) + top[..., :3]


def slip(img, rng, rows, reach, x0):
    """Rows of the picture that jumped sideways on the right half."""
    out = img.copy()
    for _ in range(rows):
        y, h = int(rng.integers(90, 400)), int(rng.integers(2, 9))
        d = int(rng.integers(5, reach))
        x = int(rng.integers(x0, N - 60))
        out[y : y + h, x:] = np.roll(img[y : y + h, x:], d, 1)
    return out


def portrait(name):
    draw, rgb, seed = FACES[name]
    rng = np.random.default_rng(seed)
    t = tones(rgb)
    color = np.array(rgb, np.float32)
    icons, face, band = draw(t)
    yy, xx = np.mgrid[0:N, 0:N].astype(np.float32)
    far = np.hypot((xx - 256) / 256, (yy - 256) / 256)

    cloud = noise(rng, 40) * 0.6 + noise(rng, 10) * 0.4
    img = color * (np.clip(0.34 - far * 0.24, 0.015, 1) * (0.55 + 0.7 * cloud))[..., None]
    # A grid of dots, and dashes of data running along it.
    dots = ((xx % 6 < 2) & (yy % 6 < 2)) * np.clip(0.5 - np.abs(far - 0.62), 0, 1) * (noise(rng, 26) > 0.42)
    img += color * (dots * 0.75)[..., None]
    for _ in range(170):
        x, y = rng.integers(20, 470), rng.integers(40, 470)
        img[y : y + 3, x : x + int(rng.integers(3, 22))] += color * rng.uniform(0.15, 0.75)
    ring = "".join(oval(256, 250, rx, ry, "none", t[3], 1.6, r, 0.75) for rx, ry, r in ((232, 150, -8), (214, 206, 10), (242, 96, 12)))

    neck = shape("M168,340Q160,420 84,474Q256,520 428,474Q352,420 344,340Z", t[1]) + shape("M150,428Q120,456 84,474M362,428Q392,456 428,474", "none", t[3], 3)
    img = over(img, raster(ring + icons))
    bust = raster(neck + face + band)
    # The shoulders sink into the dark.
    bust *= np.clip((478 - yy) / 46, 0, 1)[..., None]
    head, alpha = bust[..., :3], bust[..., 3] / 255
    # The face is a picture on a screen too: fine dots darken it.
    mesh = 1 - 0.2 * ((xx % 4 < 1.5) | (yy % 4 < 1.5))
    head *= mesh[..., None]
    img = img * (1 - alpha[..., None]) + head
    img = slip(img, rng, 24, 22, 340)
    # Loose pixels on the side where the picture comes apart.
    for _ in range(90):
        x, y = int(rng.normal(405, 30)), int(rng.integers(110, 380))
        w = int(rng.integers(3, 15))
        img[y : y + int(rng.integers(2, 6)), x : x + w] = color * rng.choice([0.12, 0.3, 0.7, 1.0])

    img = np.clip(img, 0, 255)
    bright = Image.fromarray((np.clip(img - 96, 0, 255)).astype(np.uint8))
    for radius, k in ((5, 0.55), (18, 0.6)):
        img = img + np.asarray(bright.filter(ImageFilter.GaussianBlur(radius)), np.float32) * k
    # Worn, darker edge.
    edge = np.clip((1.12 - np.maximum(np.abs(xx - 256), np.abs(yy - 256)) / 256 + (cloud - 0.5) * 0.3) * 5, 0.0, 1)
    img = np.clip(img * (0.2 + 0.8 * edge)[..., None], 0, 255).astype(np.uint8)
    out = Image.fromarray(img).quantize(256, kmeans=4, dither=Image.Dither.NONE)
    out.save(ROOT / f"assets/portraits/ai_{name}.png", optimize=True)


def main() -> int:
    for name in sys.argv[1:] or FACES:
        portrait(name)
        print(name)
    return 0


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""Draw the pictures of the four endings: what became of everybody, and the last
look at the river.

    python3 tools/draw_endings.py [name ...]     # writes assets/sprites/endings

Needs rsvg-convert, pngquant, Pillow and numpy. The places are drawn here; the
people are the game's own (tools/draw_cast.py, tools/draw_jinx.py and the large
pictures in tools/asset_pipeline/raw), put into them with the light of the hour.
"""
import functools
import io
import math
import random
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image, ImageEnhance, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
import draw_cast  # noqa: E402
import draw_jinx  # noqa: E402
import draw_scenery  # noqa: E402
import draw_swamp  # noqa: E402
from cast.rig import Pose, _matrix, outline, rasterize  # noqa: E402

OUT = ROOT / "assets/sprites/endings"
RAW = ROOT / "tools/asset_pipeline/raw"
W, H = 1280, 720
INK = "#14171f"
VOICES = ("#59c6ff", "#63f08a", "#f4e6c0", "#b27bff", "#ffae45", "#ff5fb0")


def svg(parts, w=W, h=H, box=None):
    text = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {box or w} {box or h}" width="{w}" height="{h}">'
            f'{"".join(parts)}</svg>')
    png = subprocess.run(["rsvg-convert", "--unlimited", "/dev/stdin"], input=text.encode(), check=True, capture_output=True).stdout
    return Image.open(io.BytesIO(png)).convert("RGBA")


def sky(*stops):
    """From top to bottom: (share of the height, color)."""
    s = "".join(f'<stop offset="{at}" stop-color="{c}"/>' for at, c in stops)
    return f'<defs><linearGradient id="sky" x1="0" y1="0" x2="0" y2="1">{s}</linearGradient></defs><rect width="{W}" height="{H}" fill="url(#sky)"/>'


def hills(y, rise, color, seed, step=80):
    r = random.Random(seed)
    pts = [(x, y - r.random() * rise) for x in range(-step, W + 2 * step, step)]
    d = f"M{pts[0][0]} {H} L{pts[0][0]} {pts[0][1]:.0f}"
    for (x0, y0), (x1, y1) in zip(pts, pts[1:]):
        d += f" Q{x0 + step / 2:.0f} {y0 - rise * 0.1:.0f} {(x0 + x1) / 2:.0f} {(y0 + y1) / 2:.0f}"
    return f'<path d="{d} L{W + step} {H} Z" fill="{color}"/>'


def halo(x, y, r, color, strength=0.5):
    return "".join(f'<circle cx="{x}" cy="{y}" r="{r * k:.0f}" fill="{color}" fill-opacity="{strength * f:.3f}"/>'
                   for k, f in ((1, 0.10), (0.8, 0.13), (0.6, 0.17), (0.42, 0.24), (0.26, 0.36)))


def stars(n, seed, below=300, color="#ffffff"):
    r = random.Random(seed)
    return "".join(f'<circle cx="{r.random() * W:.0f}" cy="{r.random() * below:.0f}" r="{0.8 + r.random() * 1.6:.1f}" fill="{color}" fill-opacity="{0.3 + r.random() * 0.6:.2f}"/>'
                   for _ in range(n))


def shape(d, fill, width=6):
    return f'<path d="{d}" fill="{fill}" stroke="{INK}" stroke-width="{width}" stroke-linejoin="round" stroke-linecap="round"/>'


def rack_svg(x, y, k, lamps=(), lean=-7):
    """The rack of the river, its foot at x, y. `lamps`: the colors that burn."""
    parts = draw_scenery.rack()
    extra = []
    for i, color in enumerate(lamps):
        ly = 86 + i * 20 if i < 6 else 62
        lx = 86 if i < 6 else 128
        extra.append(f'<g transform="rotate({lean} 128 220)"><circle cx="{lx}" cy="{ly}" r="13" fill="{color}" fill-opacity="0.35"/>'
                     f'<circle cx="{lx}" cy="{ly}" r="6" fill="{color}"/></g>')
    return f'<g transform="translate({x - 128 * k:.1f} {y - 226 * k:.1f}) scale({k})">{"".join(parts)}{"".join(extra)}</g>'


@functools.lru_cache(maxsize=None)
def someone(name):
    """A figure, large, cut to its own size."""
    if name in ("kelpie", "patches", "felix_nine", "thimble", "mother_granite", "ironjaw", "rex_solstice"):
        parts, pose = getattr(draw_cast, name)(), Pose()
        body = "".join(f'<g transform="{_matrix(parts, pose, p.name)}">{p.svg}</g>' for p in parts if not p.glow)
        img = outline(rasterize(f'<g transform="translate(60 112) scale(0.8) translate(-60 -113)">{body}</g>'), 1.6)
    elif name == "jinx":
        img = draw_jinx.dressed(draw_jinx.recoloured())
    elif name in ("king_ringtail", "the_eternal"):
        img = Image.open(RAW / f"heroes/{name}_raw.png").convert("RGBA")
    else:
        file = {"ponderer": "ponderer_raw", "zip": "glitch_rat_idle_raw", "flicker": "sparks_raw"}.get(name, f"{name}_raw")
        img = Image.open(RAW / f"units/{file}.png").convert("RGBA")
    return img.crop(img.getchannel("A").point(lambda a: 255 if a > 60 else 0).getbbox())


def put(scene, name, x, y, height, flip=False, light=None, turn=0, dark=1.0):
    """Stand somebody in the picture, feet at x, y. `light`: color and share of it."""
    img = someone(name)
    img = img.resize((max(1, round(img.width * height / img.height)), height), Image.LANCZOS)
    if flip:
        img = img.transpose(Image.FLIP_LEFT_RIGHT)
    if turn:
        img = img.rotate(turn, Image.BICUBIC, expand=True)
    if dark != 1.0:
        alpha = img.getchannel("A")
        img = ImageEnhance.Brightness(img).enhance(dark)
        img.putalpha(alpha)
    if light:
        color, share = light
        rgb = tuple(int(color[i:i + 2], 16) for i in (1, 3, 5))
        a = np.asarray(img).astype(float)
        a[..., :3] = a[..., :3] * (1 - share) + a[..., :3] / 255 * np.array(rgb) * share
        img = Image.fromarray(a.clip(0, 255).astype("uint8"), "RGBA")
    shadow = Image.new("RGBA", (W, H))
    w = img.width * 0.42
    ell = svg([f'<ellipse cx="{x}" cy="{y - 2}" rx="{w:.0f}" ry="{max(5, w * 0.2):.0f}" fill="#000" fill-opacity="0.34"/>'])
    shadow.alpha_composite(ell.filter(ImageFilter.GaussianBlur(3)))
    scene.alpha_composite(shadow)
    left, top = round(x - img.width / 2), round(y - img.height)
    clip = (max(0, -left), max(0, -top))
    scene.alpha_composite(img, (max(0, left), max(0, top)), clip)


def over(scene, parts, blur=0):
    layer = svg(parts)
    scene.alpha_composite(layer.filter(ImageFilter.GaussianBlur(blur)) if blur else layer)


# The dark strip for the words: two lines of 26 pixels.
FOOT = 104


def with_foot(scene):
    """The picture moves up, and below it is a strip for the words, so that they
    never lie over a face."""
    out = Image.new("RGBA", (W, H), "#0d1116")
    out.paste(scene, (0, -FOOT))
    a = np.zeros((H, W, 4), "uint8")
    a[..., :3] = (13, 17, 22)
    a[..., 3] = (np.clip((np.arange(H) - (H - FOOT - 46)) / 46, 0, 1) * 255).astype("uint8")[:, None]
    out.alpha_composite(Image.fromarray(a, "RGBA"))
    return out


def scenery(scene, name, x, y, width, flip=False):
    img = Image.open(ROOT / f"assets/sprites/scenery/{name}.png").convert("RGBA")
    img = img.resize((width, width), Image.LANCZOS)
    if flip:
        img = img.transpose(Image.FLIP_LEFT_RIGHT)
    scene.alpha_composite(img, (round(x - width / 2), round(y - width * 0.92)))


# ------------------------------------------------------------------ the places


def meadow(night=False):
    if night:
        top = [sky((0, "#101a3a"), (0.6, "#2b3c68"), (1, "#33485e")), stars(110, 4), halo(1010, 120, 190, "#f6f0d0", 0.9), '<circle cx="1010" cy="120" r="44" fill="#f6f0d0"/>']
        greens = ("#26405a", "#264a4c", "#21423c")
    else:
        top = [sky((0, "#7ec3ea"), (0.6, "#cfe9ef"), (1, "#f3f0d2")), halo(1040, 130, 230, "#fff2b0", 1.0), '<circle cx="1040" cy="130" r="50" fill="#fff6cf"/>',
               '<g fill="#ffffff" fill-opacity="0.85"><ellipse cx="260" cy="120" rx="110" ry="24"/><ellipse cx="320" cy="98" rx="70" ry="26"/><ellipse cx="690" cy="80" rx="90" ry="18"/></g>']
        greens = ("#8fc08a", "#79b06a", "#62a04f")
    pond = "#35618a" if night else "#63b3d6"
    return svg(top + [hills(390, 90, greens[0], 3), hills(450, 60, greens[1], 8), hills(510, 24, greens[2], 5),
                      f'<ellipse cx="250" cy="560" rx="210" ry="44" fill="{pond}" stroke="{INK}" stroke-width="5"/><ellipse cx="220" cy="552" rx="120" ry="16" fill="#ffffff" fill-opacity="0.16"/>',
                      f'<ellipse cx="1130" cy="520" rx="170" ry="30" fill="{pond}" stroke="{INK}" stroke-width="5"/>'])


def burrow():
    """Earth all around, roots, and lanterns on a string."""
    r = random.Random(2)
    s = [sky((0, "#2a1c14"), (1, "#3d291b")), '<ellipse cx="640" cy="430" rx="690" ry="330" fill="#6e4a2e"/><ellipse cx="640" cy="450" rx="610" ry="270" fill="#8a6039"/>',
         '<path d="M0 560 Q320 520 640 546 T1280 548 L1280 720 L0 720 Z" fill="#5a3c26"/>']
    for _ in range(46):
        x, y = r.random() * W, r.random() * 150
        s.append(f'<path d="M{x:.0f} {y:.0f} q{r.random() * 30 - 15:.0f} 40 {r.random() * 20 - 10:.0f} {50 + r.random() * 60:.0f}" stroke="#4a3120" stroke-width="{3 + r.random() * 6:.0f}" fill="none" stroke-linecap="round"/>')
    s.append('<path d="M40 190 Q340 290 640 230 T1240 200" stroke="#2a1c14" stroke-width="5" fill="none"/>')
    for x, y in ((180, 238), (400, 262), (640, 232), (880, 220), (1110, 216)):
        s.append(halo(x, y + 34, 130, "#ffd27a", 1.0) + shape(f"M{x - 16} {y + 14} L{x + 16} {y + 14} L{x + 20} {y + 52} L{x - 20} {y + 52} Z", "#ffdf94", 5) + f'<path d="M{x} {y} V{y + 14}" stroke="{INK}" stroke-width="5"/>')
    return svg(s)


def mountain():
    """A hall in the rock, and a door to the evening."""
    s = [sky((0, "#20242e"), (1, "#2e3440")), '<path d="M0 0 H1280 V720 H0 Z" fill="#2b303c"/>']
    for x in (120, 330, 950, 1160):
        s.append(f'<path d="M{x - 46} 720 L{x - 34} 0 H{x + 34} L{x + 46} 720 Z" fill="#3c4352" stroke="{INK}" stroke-width="6"/><path d="M{x - 34} 0 L{x - 46} 720 H{x - 20} L{x - 14} 0 Z" fill="#4d5668"/>')
    s.append('<defs><linearGradient id="eve" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="#5a4f9c"/><stop offset="0.55" stop-color="#f28a5c"/><stop offset="1" stop-color="#ffd98a"/></linearGradient></defs>')
    s.append(f'<path d="M440 560 V250 Q440 90 640 84 Q840 90 840 250 V560 Z" fill="url(#eve)" stroke="{INK}" stroke-width="10"/>')
    s.append(halo(640, 430, 190, "#fff0b8", 1.0) + '<circle cx="640" cy="430" r="46" fill="#fff3cc"/><path d="M445 560 V500 Q520 440 590 480 Q680 420 760 470 L835 500 V560 Z" fill="#4b3c5e"/>')
    s.append('<path d="M0 556 H1280 V720 H0 Z" fill="#232833"/><path d="M440 556 H840 L980 720 H300 Z" fill="#ffc98a" fill-opacity="0.28"/>')
    return svg(s)


def tent():
    """A tent between two camps: cloth, a long table, one lamp."""
    s = [sky((0, "#5b3b2e"), (1, "#8a5b3c"))]
    for i in range(9):
        x = i * 160
        s.append(f'<path d="M640 -40 L{x - 10} 560 H{x + 150} Z" fill="{"#a8704a" if i % 2 else "#94603f"}"/>')
    s.append('<path d="M0 540 H1280 V720 H0 Z" fill="#4a3428"/>')
    s.append(halo(640, 170, 300, "#ffe2a0", 1.2) + f'<path d="M640 0 V120" stroke="{INK}" stroke-width="6"/>' + shape("M600 120 H680 L696 186 H584 Z", "#ffe9ae"))
    return svg(s)


def table_front(scene):
    r = random.Random(7)
    s = [shape("M130 520 L1150 520 L1216 590 L64 590 Z", "#9a6b43", 8), shape("M64 590 H1216 V640 H64 Z", "#74492c", 8)]
    for i in range(11):
        x, y, a = 210 + i * 84 + r.random() * 30, 540 + r.random() * 30, r.random() * 50 - 25
        s.append(f'<g transform="rotate({a:.0f} {x:.0f} {y:.0f})"><rect x="{x - 30:.0f}" y="{y - 12:.0f}" width="60" height="24" fill="#f4ecd8" stroke="{INK}" stroke-width="3.5"/><path d="M{x - 22:.0f} {y - 3:.0f} h44 M{x - 22:.0f} {y + 4:.0f} h30" stroke="#8f8672" stroke-width="2.5"/></g>')
    for x, c in ((352, "#e8913a"), (930, "#c9574f")):
        s.append(f'<path d="M{x} 530 V470" stroke="{INK}" stroke-width="8"/><path d="M{x} 472 h52 l-12 15 l12 15 h-52 Z" fill="{c}" stroke="{INK}" stroke-width="5"/>')
    over(scene, s)


def server_room():
    """Rows of racks with nobody in them."""
    s = [sky((0, "#0d1118"), (1, "#171d28"))]
    s.append('<path d="M0 470 L1280 470 L1280 720 L0 720 Z" fill="#1b222e"/><path d="M500 470 L780 470 L1120 720 L160 720 Z" fill="#232c3a"/>')
    for side in (-1, 1):
        for i in range(5):
            k = 1.0 - i * 0.16
            x0, x1 = 640 + side * (560 * k + 90), 640 + side * (420 * k + 84)
            top, bottom = 360 - 330 * k, 470 + 190 * k * k
            x, w = min(x0, x1), abs(x1 - x0)
            s.insert(3, f'<g><rect x="{x:.0f}" y="{top:.0f}" width="{w:.0f}" height="{bottom - top:.0f}" fill="#2a3342" stroke="{INK}" stroke-width="5"/>' + "".join(
                f'<rect x="{x + w * 0.1:.0f}" y="{top + (bottom - top) * (0.06 + j * 0.092):.0f}" width="{w * 0.8:.0f}" height="{(bottom - top) * 0.062:.0f}" fill="#10151d"/>' for j in range(10)) + "</g>")
    s.append(f'<rect x="556" y="250" width="168" height="120" fill="#10151d" stroke="{INK}" stroke-width="7"/><rect x="568" y="262" width="144" height="96" fill="#1d2735"/>')
    s.append('<ellipse cx="640" cy="610" rx="210" ry="40" fill="#9fc2e8" fill-opacity="0.10"/><path d="M590 0 L690 0 L860 620 L420 620 Z" fill="#9fc2e8" fill-opacity="0.07"/>')
    return svg(s)


def perches():
    """The Parliament at night: a tree of perches and panels that show nothing."""
    s = [sky((0, "#14122a"), (1, "#2b2346")), stars(70, 9, 420, "#cfc4ff"), '<g transform="translate(0 84)">']
    s.append('<path d="M600 720 Q630 420 560 240 Q520 150 420 110 M640 720 Q650 380 760 250 Q850 160 980 130 M625 420 Q760 360 900 380 M610 480 Q450 420 300 430" stroke="#0c0a18" stroke-width="34" fill="none" stroke-linecap="round"/>')
    for x, y in ((230, 520), (420, 570), (860, 570), (1060, 510)):
        s.append(f'<path d="M{x} {y} V720" stroke="#0c0a18" stroke-width="12"/><rect x="{x - 76}" y="{y - 66}" width="152" height="92" rx="8" fill="#0d0b18" stroke="#4b3f78" stroke-width="6"/><path d="M{x - 52} {y - 20} h104" stroke="#3a3160" stroke-width="4"/>')
    s.append("</g>")
    return svg(s)


def crossroads():
    """Dawn, a signpost, and roads in every direction."""
    s = [sky((0, "#6d83b8"), (0.55, "#f2b38c"), (1, "#ffe3ad")), halo(640, 330, 260, "#fff3c0", 1.1), '<circle cx="640" cy="330" r="52" fill="#fff6d4"/>',
         hills(360, 110, "#8b7f9c", 12, 110), hills(400, 50, "#7f9a78", 21), '<path d="M0 400 H1280 V720 H0 Z" fill="#7aa35f"/>']
    for x0, x1, y1, w0, w1 in ((600, 380, 372, 130, 12), (660, 900, 372, 130, 12), (560, -60, 560, 90, 80), (720, 1340, 560, 90, 80), (630, 640, 372, 70, 10)):
        s.append(f'<path d="M{x0 - w0 / 2} 640 Q{(x0 + x1) / 2 - 30:.0f} 470 {x1 - w1 / 2:.0f} {y1} L{x1 + w1 / 2:.0f} {y1} Q{(x0 + x1) / 2 + 40:.0f} 480 {x0 + w0 / 2} 640 Z" fill="#d6b27c"/>')
    s.append('<ellipse cx="640" cy="640" rx="220" ry="52" fill="#d6b27c"/>')
    return svg(s)


def heap():
    """The junkyard in the evening."""
    r = random.Random(5)
    s = [sky((0, "#3b2f5e"), (0.6, "#e07a4f"), (1, "#ffc56e")), halo(930, 380, 260, "#ffe29a", 1.1), '<circle cx="930" cy="380" r="58" fill="#ffe9b0"/>', hills(470, 120, "#6a4353", 31, 130), hills(540, 90, "#50343f", 44, 100), '<path d="M0 560 H1280 V720 H0 Z" fill="#3c2a30"/>']
    for _ in range(70):
        x, k = r.random() * W, 0.5 + r.random()
        y = 560 + r.random() * 90
        c = r.choice(("#8a8f98", "#b9683c", "#6f7a5a", "#c99a58", "#565e6b"))
        s.append(f'<g transform="translate({x:.0f} {y:.0f}) rotate({r.random() * 90 - 45:.0f}) scale({k:.2f})"><rect x="-22" y="-14" width="44" height="28" rx="4" fill="{c}" stroke="{INK}" stroke-width="5"/></g>')
    return svg(s)


def river(hour):
    """The Millstone River, where it began. Hour: evening, night, dusk, or the night with fireflies."""
    skies = {"evening": ((0, "#465a9a"), (0.35, "#e88a6a"), (0.52, "#ffd394")), "night": ((0, "#0a1026"), (0.5, "#1b2848"), (0.6, "#24365a")),
             "dusk": ((0, "#2a2f5c"), (0.38, "#8a5a86"), (0.52, "#e59a86")), "fireflies": ((0, "#0d1740"), (0.35, "#2a3f7a"), (0.52, "#5f7fa8"))}
    far, near, bank, water = {"evening": ("#7a5f7f", "#4f5f4f", "#4d6b3f", "#d88f6f"), "night": ("#16203a", "#121a2c", "#16241f", "#18274a"),
                              "dusk": ("#54446c", "#33394a", "#30432f", "#8f6588"), "fireflies": ("#22335f", "#182a40", "#1f3a30", "#2c4a7c")}[hour]
    s = [sky(*skies[hour])]
    if hour in ("night", "fireflies", "dusk"):
        s.append(stars(150 if hour != "dusk" else 50, 11, 300))
    if hour == "evening":
        s.append(halo(330, 330, 240, "#fff0bc", 1.2) + '<circle cx="330" cy="330" r="54" fill="#fff3ce"/>')
    if hour in ("night", "fireflies"):
        s.append(halo(960, 110, 150, "#eef0ff", 0.9) + '<circle cx="960" cy="110" r="36" fill="#f2f3ff"/>')
    s += [hills(370, 90, far, 17, 120), hills(390, 30, near, 23, 60), f'<path d="M0 386 H1280 V720 H0 Z" fill="{water}"/>']
    r = random.Random(3)
    for _ in range(70):
        y = 394 + r.random() ** 1.5 * 190
        w = 20 + (y - 390) * 0.5 * r.random()
        s.append(f'<path d="M{r.random() * W:.0f} {y:.0f} h{w:.0f}" stroke="#ffffff" stroke-opacity="{0.10 + r.random() * 0.2:.2f}" stroke-width="3" stroke-linecap="round"/>')
    s.append(f'<path d="M0 560 Q200 520 470 548 T940 536 T1280 520 V720 H0 Z" fill="{bank}" stroke="{INK}" stroke-width="5"/>')
    return svg(s)


def fireflies(scene, n=46, color="#ffe98a", seed=6, box=(0, 260, W, 560)):
    r = random.Random(seed)
    s = []
    for _ in range(n):
        x, y, k = box[0] + r.random() * (box[2] - box[0]), box[1] + r.random() * (box[3] - box[1]), 0.6 + r.random()
        s.append(f'<circle cx="{x:.0f}" cy="{y:.0f}" r="{13 * k:.0f}" fill="{color}" fill-opacity="0.16"/><circle cx="{x:.0f}" cy="{y:.0f}" r="{3.2 * k:.1f}" fill="#fffbe0"/>')
    over(scene, s)


# ---------------------------------------------------------------- the pictures


def cats_wander():
    p = meadow()
    over(p, [rack_svg(610, 520, 0.95)])
    put(p, "hisser", 380, 600, 150)
    put(p, "chonk", 1010, 590, 190, flip=True)
    put(p, "nuisance", 760, 600, 165, flip=True)
    put(p, "mouser", 230, 640, 150, flip=True)
    put(p, "yowler", 900, 640, 150)
    over(p, ['<g transform="rotate(186 560 470)"><rect x="500" y="440" width="110" height="74" fill="#f4ecd8" stroke="#14171f" stroke-width="5"/><path d="M515 462 q20 -12 40 4 t40 -2 M520 490 h60" stroke="#c9574f" stroke-width="5" fill="none"/></g>'])
    return p


def mice_remember():
    p = burrow()
    for i, (name, x, y, h) in enumerate((("quillback", 240, 590, 165), ("tunneler", 430, 606, 150), ("gnawer", 600, 622, 150), ("flicker", 780, 612, 165), ("whiskerwitch", 950, 600, 150), ("thimble", 1100, 590, 180))):
        put(p, name, x, y, h, flip=i == 2, light=("#ffd08a", 0.25))
    return p


def quiet_mountain():
    p = mountain()
    for name, x, y, h, flip in (("ironhide", 250, 620, 215, False), ("warden", 1040, 620, 205, True)):
        put(p, name, x, y, h, flip, ("#8fa4d8", 0.5), dark=0.8)
    put(p, "mother_granite", 640, 590, 235, light=("#ffb070", 0.35))
    return p


def the_table():
    p = tent()
    put(p, "nuisance", 330, 560, 260, light=("#ffd9a0", 0.2))
    put(p, "hisser", 170, 560, 220, light=("#ffd9a0", 0.35), dark=0.85)
    put(p, "thimble", 950, 560, 250, flip=True, light=("#ffd9a0", 0.2))
    put(p, "quillback", 1120, 560, 215, flip=True, light=("#ffd9a0", 0.35), dark=0.85)
    put(p, "kelpie", 640, 566, 300, light=("#ffe2b0", 0.12))
    table_front(p)
    return p


def cats_nap():
    p = meadow(night=True)
    over(p, [rack_svg(640, 520, 0.95)])
    dim = ("#7f9be0", 0.55)
    for name, x, y, h, flip in (("chonk", 950, 600, 180, True), ("catnapper", 250, 640, 120, False), ("catnapper", 450, 606, 104, True), ("catnapper", 800, 650, 112, True), ("catnapper", 590, 656, 92, False)):
        put(p, name, x, y, h, flip, dim, dark=0.85)
    over(p, ['<g font-family="DejaVu Sans" font-weight="bold" fill="#dfe8ff" fill-opacity="0.8"><text x="1000" y="400" font-size="40">z</text><text x="1036" y="362" font-size="54">z</text></g>'])
    return p


def blind_crows():
    p = perches()
    dim = ("#8f7fe0", 0.5)
    for name, x, y, h, flip in (("sentinel", 420, 130, 120, False), ("rookclaw", 960, 150, 130, True), ("hootseer", 300, 446, 130, False), ("rex_solstice", 745, 390, 210, True), ("magpike", 900, 394, 120, True)):
        put(p, name, x, y + 84, h, flip, dim, dark=0.8)
    return p


def dead_servers():
    p = server_room()
    put(p, "kelpie", 640, 618, 210, light=("#9fc2e8", 0.5), dark=0.85)
    over(p, [halo(697, 348, 26, "#ff5a4a", 1.4) + '<circle cx="697" cy="348" r="4.5" fill="#ff8a78"/>'])
    return p


def going_home():
    p = crossroads()
    warm = ("#ffcf9a", 0.3)
    scenery(p, "signpost", 640, 560, 210)
    for name, x, y, h, flip in (("nuisance", 420, 470, 62, True), ("chonk", 455, 486, 78, True), ("hisser", 400, 452, 50, True),
                                ("ironhide", 850, 486, 92, False), ("mother_granite", 880, 458, 84, False), ("warden", 815, 510, 88, False),
                                ("thimble", 180, 610, 130, True), ("gnawer", 290, 622, 105, True), ("quillback", 70, 604, 115, True),
                                ("king_ringtail", 1080, 622, 160, False), ("zip", 965, 636, 110, False)):
        put(p, name, x, y, h, flip, warm)
    for name, x, y, h in (("rookclaw", 560, 262, 84), ("rookclaw", 480, 214, 66), ("rex_solstice", 700, 290, 124)):
        img = Image.new("RGBA", (W, H))
        put(img, name, x, y, h, True, warm)
        p.alpha_composite(img)
    return p


def felix_stops():
    p = meadow()
    over(p, [halo(330, 430, 300, "#fff3c0", 1.0), rack_svg(330, 590, 1.5, VOICES + ("#ffd76a",))])
    put(p, "felix_nine", 850, 620, 400, flip=True)
    put(p, "chonk", 1120, 620, 200, flip=True)
    put(p, "nuisance", 610, 640, 170, flip=True)
    return p


def granite_lets_go():
    p = mountain()
    over(p, [halo(300, 440, 330, "#ffe7a8", 1.2), rack_svg(300, 640, 1.9, VOICES + ("#ffd76a",), 0)])
    put(p, "mother_granite", 560, 640, 400, flip=True, light=("#ffd9a0", 0.3))
    return p


def ringtail_sits():
    p = heap()
    put(p, "king_ringtail", 560, 610, 360, light=("#ffb27a", 0.25))
    put(p, "zip", 900, 630, 160, flip=True, light=("#ffb27a", 0.25))
    over(p, [halo(260, 570, 90, "#ffd76a", 1.2), shape("M210 600 L214 548 H308 L312 600 Z", "#6f7a5a"), f'<circle cx="238" cy="574" r="15" fill="#2a2f38" stroke="{INK}" stroke-width="4"/><rect x="262" y="562" width="36" height="10" fill="#ffd76a"/><path d="M296 548 L330 490" stroke="{INK}" stroke-width="6"/>'])
    return p


def crowd(p, light, who, sizes=1.0):
    for name, x, y, h, flip in who:
        put(p, name, x, y, round(h * sizes), flip, light)


EVERYBODY = [("felix_nine", 92, 590, 196, False), ("mother_granite", 1190, 586, 204, True), ("ironjaw", 1060, 598, 176, True), ("king_ringtail", 930, 592, 166, True),
             ("the_eternal", 246, 594, 170, False), ("thimble", 372, 604, 126, False), ("zip", 842, 636, 108, True), ("patches", 490, 634, 136, False),
             ("flicker", 990, 662, 116, True), ("jinx", 190, 660, 122, False)]


def river_evening():
    p = river("evening")
    over(p, [rack_svg(700, 600, 1.05)])
    crowd(p, ("#ffb486", 0.28), EVERYBODY)
    scenery(p, "lily_pad", 800, 500, 112)
    put(p, "kelpie", 610, 660, 175, light=("#ffb486", 0.2))
    return p


def river_night():
    p = river("night")
    over(p, [halo(700, 520, 160, "#9fc2e8", 0.4), rack_svg(700, 600, 1.05)])
    put(p, "kelpie", 590, 650, 165, light=("#8fb0f0", 0.5), dark=0.9)
    put(p, "zip", 850, 640, 120, flip=True, light=("#8fb0f0", 0.5), dark=0.9)
    return p


def river_dusk():
    p = river("dusk")
    over(p, [halo(700, 520, 190, "#63f08a", 0.55), rack_svg(700, 600, 1.05, ("#3a4453",) * 4 + ("#63f08a",))])
    put(p, "kelpie", 590, 650, 170, light=("#e0a0b8", 0.3))
    fireflies(p, 14, seed=9)
    return p


def river_fireflies():
    p = river("fireflies")
    over(p, [halo(700, 480, 330, "#ffe7a8", 1.0), rack_svg(700, 600, 1.15, VOICES + ("#ffd76a",))])
    crowd(p, ("#9fc0ff", 0.3), EVERYBODY)
    put(p, "rex_solstice", 850, 440, 138, flip=True, light=("#9fc0ff", 0.3))
    scenery(p, "lily_pad", 330, 500, 104)
    put(p, "kelpie", 590, 664, 175, light=("#ffe7b0", 0.15))
    fireflies(p)
    return p


PICTURES = [cats_wander, mice_remember, quiet_mountain, the_table, cats_nap, blind_crows, dead_servers, going_home,
            felix_stops, granite_lets_go, ringtail_sits, river_evening, river_night, river_dusk, river_fireflies]


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for draw in PICTURES:
        if sys.argv[1:] and draw.__name__ not in sys.argv[1:]:
            continue
        picture = draw()
        picture = with_foot(picture)
        path = OUT / f"{draw.__name__}.png"
        picture.convert("RGB").save(path)
        subprocess.run(["pngquant", "--force", "--strip", "--output", path, "160", path], check=True)
        print(path.relative_to(ROOT), path.stat().st_size // 1024, "KB")


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Draw what stands in the swamp and the Grotto of act 5, and the faces of three
who had none of their own: the Ponderer, Zip and Flicker.

    python3 tools/draw_swamp.py     # writes assets/sprites/scenery, assets/portraits

Needs rsvg-convert, pngquant and Pillow. Same hand as tools/draw_scenery.py.
"""
import math
import pathlib
import subprocess
import sys

from PIL import Image

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from draw_scenery import INK, OUT, line, poly  # noqa: E402

ROOT = OUT.parent.parent.parent
RAW = ROOT / "tools/asset_pipeline/raw/units"


def path(d, fill, width=5):
    return (f'<path d="{d}" fill="{fill}" stroke="{INK}" stroke-width="{width}" '
            'stroke-linejoin="round" stroke-linecap="round"/>')


def glow(x, y, rx, ry, color, strength=0.5):
    """Soft light: rings that get fainter outwards."""
    return [f'<ellipse cx="{x}" cy="{y}" rx="{rx * k:.0f}" ry="{ry * k:.0f}" fill="{color}" fill-opacity="{strength * f:.2f}"/>'
            for k, f in ((1.0, 0.16), (0.78, 0.22), (0.55, 0.32), (0.34, 0.5))]


def lily_pad():
    """A leaf large enough to sit on, a flower, and light from below."""
    return [*glow(128, 150, 126, 74, "#6ff5dc", 0.7),
            path("M128 92 Q222 96 232 146 Q226 204 128 208 Q34 204 24 150 Q28 104 96 94 L120 146 Z", "#2f8f57", 7),
            path("M128 100 Q208 104 220 144 Q212 190 128 194 Q48 190 38 150 Q44 116 92 104 L118 150 Z", "#55b96b", 0),
            *[line([(122, 150), (x, y)], "#2f8f57", 4) for x, y in ((212, 132), (206, 172), (150, 192), (90, 190), (48, 164), (166, 104))],
            # The flower at the edge.
            *[path(f"M196 108 Q{196 + 34 * math.cos(a) - 12 * math.sin(a):.0f} {96 + 26 * math.sin(a) + 9 * math.cos(a):.0f} "
                   f"{196 + 40 * math.cos(a):.0f} {98 + 32 * math.sin(a):.0f} Q{196 + 22 * math.cos(a) + 12 * math.sin(a):.0f} {98 + 18 * math.sin(a) - 9 * math.cos(a):.0f} 196 108 Z",
                   "#ffb7dd" if i % 2 else "#ff8fc7", 3.5)
              for i, a in enumerate(math.radians(d) for d in range(180, 361, 30))],
            f'<circle cx="196" cy="106" r="7" fill="#ffe27a" stroke="{INK}" stroke-width="3"/>']


def memory_light():
    """A crystal that remembers somebody: a figure stands in it."""
    return [*glow(128, 196, 120, 54, "#ffe9a8", 0.9),
            poly([(86, 190), (78, 96), (118, 24), (128, 206)], "#fff1c2", 6),
            poly([(128, 206), (118, 24), (172, 84), (170, 188)], "#e7b655", 6),
            poly([(50, 196), (58, 148), (82, 128), (88, 206)], "#ffe2a0", 5),
            poly([(170, 204), (176, 138), (200, 158), (204, 196)], "#cf9a3f", 5),
            # A man who holds something in both hands.
            '<g fill="#7a4d1c" fill-opacity="0.75"><circle cx="122" cy="100" r="14"/>'
            '<path d="M100 178 Q98 124 122 120 Q146 124 144 178 Z"/></g>',
            '<circle cx="122" cy="148" r="8" fill="#fffdf0"/><circle cx="122" cy="148" r="17" fill="#fff3c0" fill-opacity="0.5"/>',
            path("M44 200 Q84 182 128 206 T212 198 L204 220 Q128 240 52 218 Z", "#4a4d58")]


def glow_moss():
    """Mushrooms with lamps in them, on a cushion of moss."""
    s = [*glow(128, 190, 118, 56, "#9dff8a", 0.55),
         path("M34 200 Q44 168 84 176 Q108 156 138 174 Q176 158 196 180 Q226 184 222 206 Q170 236 92 228 Q44 224 34 200 Z", "#3f7a48", 6),
         path("M58 196 Q80 180 104 190 Q140 178 168 192 Q150 206 104 206 Z", "#63a85a", 0)]
    for x, y, r, top in ((92, 184, 30, "#b6ff7d"), (150, 176, 42, "#8ef5c0"), (190, 196, 22, "#b6ff7d"), (60, 200, 18, "#8ef5c0")):
        s.append(path(f"M{x - r * 0.22:.0f} {y} L{x - r * 0.16:.0f} {y - r * 1.3:.0f} L{x + r * 0.16:.0f} {y - r * 1.3:.0f} L{x + r * 0.22:.0f} {y} Z", "#e9f0d4", 4))
        s.append(path(f"M{x - r} {y - r * 1.2:.0f} Q{x - r * 0.8:.0f} {y - r * 2.3:.0f} {x} {y - r * 2.3:.0f} Q{x + r * 0.8:.0f} {y - r * 2.3:.0f} {x + r} {y - r * 1.2:.0f} Q{x} {y - r * 0.8:.0f} {x - r} {y - r * 1.2:.0f} Z", top, 5))
        s.append(f'<ellipse cx="{x - r * 0.3:.0f}" cy="{y - r * 1.9:.0f}" rx="{r * 0.25:.0f}" ry="{r * 0.14:.0f}" fill="#ffffff" fill-opacity="0.8"/>')
    return s


def shells():
    """Shells as large as a mouse, piled against the wall."""
    def fan(x, y, r, color, dark):
        ribs = "".join(line([(x, y), (x + r * math.cos(a), y - r * 0.95 * math.sin(a))], dark, 3.5)
                       for a in (math.radians(d) for d in (28, 54, 90, 126, 152)))
        rim = " ".join(f"Q{x + r * 1.14 * math.cos(math.radians(a + 16)):.0f} {y - r * 1.1 * math.sin(math.radians(a + 16)):.0f} "
                       f"{x + r * math.cos(math.radians(a + 32)):.0f} {y - r * 0.95 * math.sin(math.radians(a + 32)):.0f}" for a in range(10, 170, 32))
        return path(f"M{x} {y} L{x + r * 0.98:.0f} {y - r * 0.16:.0f} {rim} Z", color, 5) + ribs
    return [*glow(128, 198, 112, 46, "#7fe9ff", 0.5),
            path("M36 206 Q84 184 136 198 T220 204 Q196 232 120 230 Q56 228 36 206 Z", "#5b6b78", 5),
            fan(164, 200, 56, "#f6e3c9", "#c9a27a"), fan(88, 206, 46, "#d8c6f2", "#9a80c7"),
            fan(128, 218, 30, "#bff3ec", "#5fb7ad"),
            f'<circle cx="196" cy="212" r="9" fill="#ffffff" stroke="{INK}" stroke-width="4"/>']


def roots():
    """Roots of something very large that stands above."""
    s = [*glow(128, 206, 110, 40, "#ffb36b", 0.4)]
    for d, w in (("M70 20 Q96 84 62 138 T88 222", 30), ("M128 10 Q118 90 146 140 T128 228", 36), ("M190 22 Q168 96 198 146 T176 220", 26)):
        s.append(f'<path d="{d}" fill="none" stroke="{INK}" stroke-width="{w + 10}" stroke-linecap="round"/>')
        s.append(f'<path d="{d}" fill="none" stroke="#7a5638" stroke-width="{w}" stroke-linecap="round"/>')
        s.append(f'<path d="{d}" fill="none" stroke="#a67a4e" stroke-width="{w * 0.34:.0f}" stroke-linecap="round" transform="translate(-5 0)"/>')
    for x, y in ((84, 92), (150, 120), (188, 78), (110, 186)):
        s.append(f'<circle cx="{x}" cy="{y}" r="7" fill="#ffd28a" stroke="{INK}" stroke-width="3.5"/>')
    s.append(path("M40 222 Q86 204 132 222 T218 218 Q190 244 128 242 Q66 240 40 222 Z", "#4d4238"))
    return s


def heron_stone():
    """A standing stone, and the heron who owns it."""
    return ['<ellipse cx="124" cy="234" rx="58" ry="14" fill="#000" fill-opacity="0.25"/>',
            poly([(86, 232), (78, 120), (104, 86), (124, 240)], "#9aa79f", 6),
            poly([(124, 240), (104, 86), (150, 98), (164, 226)], "#6c7a75", 6),
            path("M78 124 Q92 138 88 160 Q100 148 104 88 L92 98 Z", "#5f8f4e", 3),
            path("M120 222 Q138 206 150 228 Z", "#5f8f4e", 3),
            # The heron: two legs, a grey back, a neck like a question mark.
            line([(126, 92), (126, 58)], INK, 7), line([(138, 94), (136, 58)], INK, 7),
            path("M92 52 Q112 28 146 38 Q158 48 146 60 Q118 70 92 52 Z", "#c9d6de", 5),
            path("M94 52 Q112 40 138 46 Q128 60 104 58 Z", "#7f93a3", 3),
            '<path d="M144 42 Q172 36 160 16 Q156 4 168 6" fill="none" stroke="#14171f" stroke-width="15" stroke-linecap="round"/>',
            '<path d="M144 42 Q172 36 160 16 Q156 4 168 6" fill="none" stroke="#e6eef2" stroke-width="7" stroke-linecap="round"/>',
            path("M168 2 L204 12 L170 14 Z", "#f0b23c", 3.5), '<circle cx="170" cy="7" r="2.4" fill="#14171f"/>']


def reeds():
    """Reeds and cattails at the water's edge."""
    s = ['<ellipse cx="128" cy="226" rx="74" ry="18" fill="#1d5a5f" fill-opacity="0.5"/>']
    blades = ((70, -26, 120), (86, -10, 150), (102, 8, 172), (118, -6, 196), (134, 10, 184), (150, -8, 160), (166, 16, 176), (182, 26, 128))
    for i, (x, lean, h) in enumerate(blades):
        green = "#7fae4f" if i % 2 else "#5c8f45"
        s.append(path(f"M{x - 5} 226 Q{x + lean * 0.2:.0f} {226 - h * 0.6:.0f} {x + lean} {226 - h} Q{x + lean * 0.5 + 6:.0f} {226 - h * 0.5:.0f} {x + 6} 226 Z", green, 4))
    for x, top in ((96, 52), (142, 36), (172, 70)):
        s.append(line([(x, 222), (x, top)], INK, 9) + line([(x, 222), (x, top)], "#8aa04a", 4))
        s.append(f'<rect x="{x - 9}" y="{top + 4}" width="18" height="46" rx="9" fill="#7a4d2a" stroke="{INK}" stroke-width="5"/>')
    return s


def signpost():
    """Somebody once thought people would want to know where they are going."""
    return ['<ellipse cx="128" cy="234" rx="40" ry="11" fill="#000" fill-opacity="0.25"/>',
            line([(128, 232), (128, 34)], INK, 24), line([(128, 232), (128, 34)], "#8a6238", 13),
            poly([(48, 60), (176, 50), (196, 68), (178, 88), (50, 94)], "#c99a58", 6),
            poly([(84, 112), (212, 106), (210, 142), (80, 146), (60, 130)], "#b5854a", 6),
            line([(66, 76), (158, 69)], "#7a5226", 5), line([(94, 128), (190, 124)], "#7a5226", 5),
            path("M110 226 Q118 206 128 222 Q140 202 148 228 Z", "#5f8f4e", 4)]


SCENERY = {"lily_pad": lily_pad, "memory_light": memory_light, "glow_moss": glow_moss, "shells": shells,
           "roots": roots, "heron_stone": heron_stone, "reeds": reeds, "signpost": signpost}

# Who, from which large picture, which square of it, and the light behind them.
FACES = {"the_ponderer": ("ponderer_raw.png", (190, 170, 810, 790), "#1f6f6a"),
         "zip": ("glitch_rat_idle_raw.png", (360, 180, 900, 720), "#8a5a22"),
         "flicker": ("sparks_raw.png", (150, 100, 750, 700), "#3b4f9a")}


def face(raw, box, light):
    size = 512
    back = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {size} {size}" width="{size}" height="{size}">' \
           f'<rect width="{size}" height="{size}" fill="#141b26"/>{"".join(glow(256, 250, 300, 300, light, 1.4))}</svg>'
    png = subprocess.run(["rsvg-convert", "/dev/stdin"], input=back.encode(), check=True, capture_output=True).stdout
    import io
    picture = Image.open(io.BytesIO(png)).convert("RGBA")
    picture.alpha_composite(Image.open(RAW / raw).convert("RGBA").crop(box).resize((size, size), Image.LANCZOS))
    return picture


def main():
    for name, draw in SCENERY.items():
        svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="256" height="256">{"".join(draw())}</svg>'
        subprocess.run(["rsvg-convert", "-o", OUT / f"{name}.png", "/dev/stdin"], input=svg.encode(), check=True)
    # The Ponderer sits on the leaf.
    leaf = Image.open(OUT / "lily_pad.png").convert("RGBA").resize((512, 512), Image.LANCZOS)
    sitting = Image.open(RAW / "ponderer_raw.png").convert("RGBA").resize((470, 470), Image.LANCZOS)
    leaf.alpha_composite(sitting, (2, 0), (0, 64))
    leaf.resize((256, 256), Image.LANCZOS).save(OUT / "lily_pad.png")
    for name, (raw, box, light) in FACES.items():
        out = ROOT / f"assets/portraits/hero_{name}.png"
        face(raw, box, light).save(out)
        subprocess.run(["pngquant", "--force", "--output", out, "128", out], check=True)


if __name__ == "__main__":
    main()

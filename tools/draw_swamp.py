#!/usr/bin/env python3
"""Draw what stands in the swamp and the Grotto of act 5, and the faces of three
who had none of their own: the Ponderer, Zip and Flicker.

    python3 tools/draw_swamp.py     # writes assets/sprites/scenery, assets/portraits

Needs rsvg-convert, pngquant and Pillow. Same hand as tools/draw_scenery.py.
"""
import io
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


def wheel_stand():
    """What a wheel sits on: a stone block with a pipe through it, and water that
    only drips as long as nobody turns. The wheel itself is a picture of its own."""
    return [*glow(128, 214, 122, 40, "#6ff5dc", 0.5),
            path("M36 222 Q60 196 128 200 Q196 196 220 222 Q196 246 128 246 Q60 246 36 222 Z", "#2c6f7d", 5),
            poly([(58, 214), (66, 92), (128, 112), (128, 236)], "#7f8d96", 6),
            poly([(128, 236), (128, 112), (190, 92), (198, 214)], "#5a6771", 6),
            poly([(66, 92), (128, 66), (190, 92), (128, 112)], "#a7b4bb", 6),
            line([(62, 150), (128, 172), (194, 150)], "#4b565f", 5), line([(94, 103), (92, 160)], "#4b565f", 4), line([(162, 103), (164, 160)], "#4b565f", 4),
            # the pipe, both mouths
            line([(18, 186), (62, 190)], INK, 34), line([(18, 186), (62, 190)], "#8f6b3a", 23), line([(194, 190), (238, 186)], INK, 34), line([(194, 190), (238, 186)], "#8f6b3a", 23),
            line([(20, 180), (60, 184)], "#c99a58", 6), line([(196, 184), (236, 180)], "#c99a58", 6),
            path("M232 196 Q244 204 240 220 Q230 222 230 206 Z", "#7fe9ff", 3), path("M24 196 Q12 204 16 220 Q26 222 26 206 Z", "#7fe9ff", 3),
            path("M58 214 Q66 196 84 210 Q96 200 104 224 Q80 234 58 214 Z", "#5f8f4e", 4)]


def wheel():
    """A hand wheel of bronze, as large as a frog, one spoke painted red so that
    one sees it turn."""
    s = [f'<circle cx="128" cy="128" r="104" fill="none" stroke="{INK}" stroke-width="40"/>']
    for i in range(6):
        a = math.radians(60 * i - 90)
        x, y = 128 + 104 * math.cos(a), 128 + 104 * math.sin(a)
        s += [line([(128, 128), (x, y)], INK, 30)]
    for i in range(6):
        a = math.radians(60 * i - 90)
        x, y = 128 + 104 * math.cos(a), 128 + 104 * math.sin(a)
        s.append(line([(128, 128), (x, y)], "#e2483a" if i == 0 else "#d9a441", 17))
    s.append('<circle cx="128" cy="128" r="104" fill="none" stroke="#d9a441" stroke-width="26"/>')
    s.append('<circle cx="128" cy="128" r="110" fill="none" stroke="#f6d27a" stroke-width="6" stroke-dasharray="150 540" stroke-dashoffset="-330"/>')
    a = math.radians(-90)
    s.append(line([(128 + 96 * math.cos(a) - 16, 128 + 104 * math.sin(a)), (128 + 96 * math.cos(a) + 16, 128 + 104 * math.sin(a))], "#e2483a", 24))
    s += [f'<circle cx="128" cy="128" r="30" fill="#b67f2c" stroke="{INK}" stroke-width="8"/>', f'<circle cx="128" cy="128" r="11" fill="#f6d27a" stroke="{INK}" stroke-width="5"/>']
    return s


def campfire():
    """A ring of stones, three logs, and something in a pot for everybody."""
    s = [*glow(128, 190, 124, 62, "#ffb04a", 0.9)]
    for x, y, r in ((76, 204, 15), (98, 220, 16), (128, 226, 17), (158, 220, 16), (180, 204, 15), (92, 190, 12), (164, 190, 12)):
        s.append(poly([(x - r, y), (x - r * 0.4, y - r * 0.8), (x + r * 0.7, y - r * 0.6), (x + r, y + r * 0.3), (x, y + r * 0.7)], "#8d8f93", 4))
    for a, b in (((88, 208), (164, 184)), ((92, 184), (168, 210)), ((126, 176), (132, 216))):
        s.append(line([a, b], INK, 19) + line([a, b], "#7a4d2a", 11))
    s.append(path("M92 196 Q84 150 112 126 Q112 148 124 140 Q118 96 146 66 Q142 104 160 120 Q176 142 164 196 Q128 214 92 196 Z", "#f2702c", 6))
    s.append(path("M106 196 Q102 164 122 148 Q126 166 134 158 Q132 132 146 116 Q146 142 154 156 Q160 176 150 196 Q128 206 106 196 Z", "#ffc53d", 0))
    s.append(path("M118 198 Q116 180 130 168 Q142 180 140 198 Q128 202 118 198 Z", "#fff3c4", 0))
    return s


def banner(cloth, dark, mark):
    """A pole, a cloth, and whose it is."""
    return ['<ellipse cx="96" cy="236" rx="34" ry="10" fill="#000" fill-opacity="0.25"/>',
            line([(96, 234), (96, 22)], INK, 17), line([(96, 234), (96, 22)], "#8a6238", 8),
            f'<circle cx="96" cy="18" r="10" fill="#e8c04a" stroke="{INK}" stroke-width="5"/>',
            path("M104 36 Q150 20 214 42 L196 78 L214 118 Q156 100 104 122 Z", cloth, 6),
            path("M104 104 Q156 84 208 104 L214 118 Q156 100 104 122 Z", dark, 0), *mark]


def banner_cats():
    return banner("#e8913a", "#b96a22", [path("M130 62 L134 46 L146 58 L160 58 L172 46 L176 62 Q176 88 153 90 Q130 88 130 62 Z", "#fff3dc", 4),
                                         '<circle cx="145" cy="70" r="4" fill="#14171f"/><circle cx="161" cy="70" r="4" fill="#14171f"/>'])


def banner_mice():
    return banner("#c9574f", "#96372f", [f'<circle cx="136" cy="56" r="13" fill="#f3d9d3" stroke="{INK}" stroke-width="4"/><circle cx="172" cy="56" r="13" fill="#f3d9d3" stroke="{INK}" stroke-width="4"/>',
                                         path("M134 70 Q154 50 174 70 Q168 94 154 98 Q140 94 134 70 Z", "#fff3dc", 4),
                                         '<circle cx="147" cy="74" r="3.5" fill="#14171f"/><circle cx="161" cy="74" r="3.5" fill="#14171f"/>'])


def banner_badgers():
    return banner("#4f6f8f", "#34506b", [path("M130 52 L178 52 L172 92 L154 102 L136 92 Z", "#eef2f4", 4),
                                         path("M140 54 L148 54 L150 92 L142 88 Z", "#14171f", 0), path("M168 54 L160 54 L158 92 L166 88 Z", "#14171f", 0)])


def flat_stone():
    """A stone just under the water. It looks as if one stood on the pond."""
    return [*glow(128, 190, 122, 50, "#8fd8e6", 0.5),
            path("M36 190 Q50 164 104 160 Q176 154 214 178 Q230 198 196 212 Q134 228 72 214 Q34 206 36 190 Z", "#66777c", 6),
            path("M52 186 Q72 170 112 168 Q172 164 200 180 Q190 192 128 194 Q72 196 52 186 Z", "#93a5a6", 0),
            line([(92, 180), (112, 188), (104, 206)], "#4c5b60", 4), line([(160, 174), (168, 190)], "#4c5b60", 4),
            path("M58 200 Q74 192 84 204 Q72 212 58 200 Z", "#5f8f4e", 3)]


def old_wall():
    """A piece of wall from before, with the socket the chip was made for."""
    s = ['<ellipse cx="128" cy="236" rx="96" ry="16" fill="#000" fill-opacity="0.3"/>',
         poly([(28, 222), (34, 62), (70, 40), (112, 52), (150, 30), (206, 50), (228, 88), (226, 226), (128, 244)], "#5c6673", 7),
         poly([(50, 212), (54, 78), (200, 74), (204, 214), (128, 228)], "#2a323d", 5)]
    for x, y, w, color in ((66, 92, 52, "#3f8f86"), (66, 108, 34, "#3f8f86"), (66, 184, 40, "#8a4a3c"), (152, 92, 36, "#3f8f86"), (160, 108, 28, "#3f8f86"), (150, 196, 42, "#3f8f86")):
        s.append(f'<rect x="{x}" y="{y}" width="{w}" height="7" rx="3" fill="{color}"/>')
    s += [*glow(128, 150, 64, 60, "#ff6a5a", 0.8),
          f'<rect x="98" y="120" width="60" height="58" rx="9" fill="#11161d" stroke="#ff8a78" stroke-width="6"/>',
          f'<rect x="112" y="134" width="32" height="30" rx="4" fill="#4b1d1a" stroke="#ff8a78" stroke-width="3"/>',
          *[line([(x, 120), (x, 104)], "#ff8a78", 4) for x in (108, 122, 136, 150)],
          *[line([(x, 178), (x, 192)], "#ff8a78", 4) for x in (108, 122, 136, 150)],
          path("M28 222 Q42 176 36 120 Q56 150 50 196 Z", "#5f8f4e", 4), path("M150 30 Q176 52 206 50 L214 70 Q176 74 150 54 Z", "#5f8f4e", 4)]
    return s


def loose_rock():
    """A rock that fits a paw. Nothing else about it."""
    return ['<ellipse cx="128" cy="214" rx="78" ry="20" fill="#000" fill-opacity="0.3"/>',
            poly([(52, 196), (64, 140), (104, 104), (160, 108), (202, 150), (206, 196), (160, 220), (88, 218)], "#8b8f98", 7),
            poly([(64, 140), (104, 104), (160, 108), (150, 140), (98, 152)], "#b9bdc6", 0),
            poly([(150, 140), (202, 150), (206, 196), (160, 220)], "#62666f", 0),
            line([(98, 152), (88, 218)], "#62666f", 5), line([(98, 152), (150, 140), (160, 220)], "#4d5159", 4)]


def seventh_door():
    """A crack in the air with daylight behind it, and seven lamps."""
    lamps = ("#59c6ff", "#63f08a", "#f4e6c0", "#b27bff", "#ffae45", "#ff5fb0")
    s = [*glow(128, 132, 126, 122, "#fff2c2", 1.0),
         path("M128 14 Q176 60 170 128 Q174 196 130 240 Q84 198 88 128 Q82 62 128 14 Z", "#ffe9a6", 7),
         path("M128 34 Q160 74 156 128 Q160 186 130 222 Q98 186 102 128 Q98 74 128 34 Z", "#fffdf2", 0),
         path("M128 74 Q138 100 134 128 Q140 160 130 190 Q120 160 124 128 Q118 100 128 74 Z", "#ffd76a", 0)]
    for i, color in enumerate(lamps):
        a = math.radians(-150 + i * 60)
        x, y = 128 + 84 * math.cos(a), 128 + 96 * math.sin(a)
        s.append(f'<circle cx="{x:.0f}" cy="{y:.0f}" r="18" fill="{color}" fill-opacity="0.3"/><circle cx="{x:.0f}" cy="{y:.0f}" r="9" fill="{color}" stroke="{INK}" stroke-width="4"/>')
    return s


SCENERY = {"lily_pad": lily_pad, "memory_light": memory_light, "glow_moss": glow_moss, "shells": shells,
           "roots": roots, "heron_stone": heron_stone, "reeds": reeds, "signpost": signpost,
           "campfire": campfire, "banner_cats": banner_cats, "banner_mice": banner_mice,
           "banner_badgers": banner_badgers, "flat_stone": flat_stone, "wheel_stand": wheel_stand, "wheel": wheel,
           "old_wall": old_wall, "loose_rock": loose_rock, "seventh_door": seventh_door}

# Who, from which large picture, which square of it, and the light behind them.
FACES = {"the_ponderer": ("ponderer_raw.png", (190, 170, 810, 790), "#1f6f6a"),
         "zip": ("glitch_rat_idle_raw.png", (360, 180, 900, 720), "#8a5a22"),
         "flicker": ("sparks_raw.png", (150, 100, 750, 700), "#3b4f9a")}


# Whose voice is behind which door, and the light that falls out of it.
DOORS = {"le_chat": "#59c6ff", "claudeus": "#63f08a", "deepseek": "#f4e6c0", "gemineye": "#b27bff", "llhama": "#ffae45", "grok": "#ff5fb0"}


def picture_of(parts, size=256, box=256):
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {box} {box}" width="{size}" height="{size}">{"".join(parts)}</svg>'
    png = subprocess.run(["rsvg-convert", "/dev/stdin"], input=svg.encode(), check=True, capture_output=True).stdout
    return Image.open(io.BytesIO(png)).convert("RGBA")


def door(name, light):
    """A stone arch, and somebody's face in the light of it."""
    arch = "M70 214 L70 112 Q72 52 128 48 Q184 52 186 112 L186 214 Q128 230 70 214 Z"
    out = picture_of([*glow(128, 200, 126, 58, light, 1.0),
                      path("M42 222 L46 108 Q52 26 128 22 Q204 26 210 108 L214 222 Q128 246 42 222 Z", "#6f7884", 7),
                      *[line([(128 + 62 * math.cos(a), 112 - 64 * math.sin(a)), (128 + 84 * math.cos(a), 112 - 88 * math.sin(a))], "#4b535e", 5)
                        for a in (math.radians(d) for d in (8, 40, 72, 108, 140, 172))],
                      *[line([(x, y), (x + w, y)], "#4b535e", 5) for x, y, w in ((46, 150, 22), (44, 186, 24), (188, 150, 22), (188, 186, 24))]])
    mask = picture_of([f'<path d="{arch}" fill="#fff"/>']).split()[3]
    someone = Image.open(ROOT / f"assets/portraits/ai_{'claudeus_maximus' if name == 'claudeus' else name}.png").convert("RGBA")
    someone = someone.crop((56, 20, 456, 500)).resize((150, 180), Image.LANCZOS)
    inside = Image.new("RGBA", (256, 256), "#0b0e14")
    inside.alpha_composite(someone, (53, 44))
    out.paste(inside, (0, 0), mask)
    out.alpha_composite(picture_of([f'<path d="{arch}" fill="none" stroke="{INK}" stroke-width="8"/><path d="{arch}" fill="none" stroke="{light}" stroke-width="3"/>',
                                    path("M40 224 Q60 206 84 222 Q130 236 172 222 Q196 206 216 224 Q196 246 128 246 Q60 246 40 224 Z", "#4a4d58")]))
    return out


def voice(name, light):
    """Somebody who is only a voice: a face in a light that floats."""
    someone = Image.open(ROOT / f"assets/portraits/ai_{'claudeus_maximus' if name == 'claudeus' else name}.png").convert("RGBA")
    someone = someone.crop((66, 50, 446, 430)).resize((120, 120), Image.LANCZOS)
    out = picture_of([*glow(128, 228, 60, 18, light, 1.2), *glow(128, 104, 112, 104, light, 1.3)])
    mask = picture_of(['<circle cx="60" cy="60" r="58" fill="#fff"/>'], 120, 120).split()[3]
    out.paste(someone, (68, 44), mask)
    out.alpha_composite(picture_of([f'<circle cx="128" cy="104" r="58" fill="none" stroke="{INK}" stroke-width="9"/><circle cx="128" cy="104" r="58" fill="none" stroke="{light}" stroke-width="4"/>']))
    return out


def face(raw, box, light):
    size = 512
    out = picture_of([f'<rect width="{size}" height="{size}" fill="#141b26"/>', *glow(256, 250, 300, 300, light, 1.4)], size, size)
    out.alpha_composite(Image.open(RAW / raw).convert("RGBA").crop(box).resize((size, size), Image.LANCZOS))
    return out


def main():
    for name, light in DOORS.items():
        door(name, light).save(OUT / f"door_{name}.png")
        voice(name, light).save(OUT / f"voice_{name}.png")
    for name, draw in SCENERY.items():
        picture_of(draw()).save(OUT / f"{name}.png")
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

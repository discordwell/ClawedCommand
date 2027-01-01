#!/usr/bin/env python3
"""Draw the things a mission puts on its map: the dead server rack of the
prologue, the taser rod beside it, the pillar on the Seekers' border, their
listening posts, the crystals that light their tunnels and the pillars that
hold the roofs up, the signs on the doors of the Rat King's maze, the stone
trees of the Bonewoods with Jinx's perches and glitter, and what LLAMA's
junkyards are made of.

    python3 tools/draw_scenery.py     # writes assets/sprites/scenery/*.png

Needs rsvg-convert. Thick dark outline and flat shades, lit from the top left,
as the buildings are.
"""
import math
import pathlib
import subprocess

OUT = pathlib.Path(__file__).resolve().parent.parent / "assets/sprites/scenery"
INK = "#14171f"


def poly(points, fill, width=5):
    d = " ".join(f"{x},{y}" for x, y in points)
    return (f'<polygon points="{d}" fill="{fill}" stroke="{INK}" '
            f'stroke-width="{width}" stroke-linejoin="round"/>')


def line(points, color, width, cap="round"):
    d = "M" + " L".join(f"{x} {y}" for x, y in points)
    return f'<path d="{d}" fill="none" stroke="{color}" stroke-width="{width}" stroke-linecap="{cap}"/>'


def rack():
    """A cabinet three otters high, half sunk in the mud and leaning."""
    s = ['<ellipse cx="128" cy="222" rx="92" ry="26" fill="#6b5236"/>',
         '<ellipse cx="128" cy="219" rx="78" ry="20" fill="#54402b"/>',
         '<g transform="rotate(-7 128 220)">',
         poly([(70, 60), (134, 86), (134, 226), (70, 200)], "#4b5668"),  # front
         poly([(134, 86), (188, 60), (188, 200), (134, 226)], "#2f3746"),  # side
         poly([(70, 60), (124, 34), (188, 60), (134, 86)], "#67748a")]  # top
    # Six units, one per voice. Their lamps are out but one.
    for i in range(6):
        y = 76 + i * 20
        s.append(poly([(78, y), (126, y + 19), (126, y + 32), (78, y + 13)], "#1d232e", 3))
        lamp = "#53e07a" if i == 4 else "#5a2f2f"
        s.append(f'<circle cx="86" cy="{y + 10}" r="3.2" fill="{lamp}"/>')
        s.append(line([(94, y + 12), (118, y + 22)], "#3b4659", 3))
    # The cracked screen.
    s.append(poly([(80, 190), (124, 207), (124, 216), (80, 199)], "#23404a", 3))
    s.append(line([(144, 100), (178, 84)], "#3f4a5d", 4) + line([(144, 116), (178, 100)], "#3f4a5d", 4))
    # Moss and barnacles from the river.
    s.append('<path d="M70 62 L98 74 Q92 88 86 78 Q80 92 74 76 Z" fill="#5f8f4e"/>')
    s.append('<path d="M150 53 Q160 70 168 62 Q176 74 184 60 L160 48 Z" fill="#5f8f4e"/>')
    for x, y, r in [(150, 190, 7), (163, 180, 5), (156, 170, 4), (176, 188, 5), (76, 186, 4)]:
        s.append(f'<circle cx="{x}" cy="{y}" r="{r}" fill="#cfc6ae" stroke="{INK}" stroke-width="2.5"/>')
        s.append(f'<circle cx="{x}" cy="{y}" r="{r * 0.35}" fill="{INK}"/>')
    s.append("</g>")
    # Cables trail like kelp.
    for d, color in [("M182 120 Q222 150 206 196 T232 232", "#2f7a52"), ("M184 150 Q206 176 190 214 T204 240", "#1f5a66"),
                     ("M74 150 Q36 176 46 210 T24 236", "#2f7a52")]:
        s.append(f'<path d="{d}" fill="none" stroke="{INK}" stroke-width="10" stroke-linecap="round"/>')
        s.append(f'<path d="{d}" fill="none" stroke="{color}" stroke-width="5" stroke-linecap="round"/>')
    s.append('<path d="M56 226 Q92 206 128 228 T204 222 L198 238 Q128 252 60 240 Z" fill="#7a5e3e"/>')
    return s


def rod():
    """A stick with two prongs and a spark between them."""
    return ['<ellipse cx="128" cy="200" rx="74" ry="20" fill="#000" fill-opacity="0.22"/>',
            line([(60, 206), (180, 86)], INK, 30), line([(60, 206), (180, 86)], "#3d4757", 19),
            line([(56, 210), (96, 170)], INK, 38), line([(58, 208), (94, 172)], "#c98a2b", 26),
            line([(172, 94), (196, 46)], INK, 18), line([(172, 94), (196, 46)], "#c8d2dd", 8),
            line([(172, 94), (222, 72)], INK, 18), line([(172, 94), (222, 72)], "#c8d2dd", 8),
            '<path d="M192 40 L214 44 L204 56 L230 62" fill="none" stroke="#fff7b0" stroke-width="12" stroke-linejoin="round"/>',
            '<path d="M192 40 L214 44 L204 56 L230 62" fill="none" stroke="#5fd4ff" stroke-width="6" stroke-linejoin="round"/>']


def pillar():
    """A carved stone with Deepseek's patterns, taller than anything near it."""
    s = ['<ellipse cx="128" cy="232" rx="66" ry="18" fill="#000" fill-opacity="0.25"/>',
         poly([(86, 228), (92, 46), (128, 62), (128, 244)], "#7d8794"),
         poly([(128, 62), (166, 44), (172, 226), (128, 244)], "#565f6d"),
         poly([(92, 46), (126, 14), (166, 44), (128, 62)], "#a3adb9")]
    for y in range(84, 220, 34):
        s.append(poly([(98, y), (110, y + 5), (110, y + 20), (98, y + 15)], "#49d2c4", 2.5))
        s.append(line([(116, y + 6), (122, y + 9), (122, y + 24)], "#49d2c4", 3))
        s.append(line([(138, y + 12), (150, y + 6), (150, y + 20), (162, y + 14)], "#2f9d95", 3))
    s.append('<path d="M84 230 L96 206 L104 236 Z" fill="#6a7340"/><path d="M172 228 L158 206 L150 238 Z" fill="#59623a"/>')
    return s


def mast():
    """A Seekers listening post: a stone foot, an iron mast, a dish and lamps."""
    s = ['<ellipse cx="128" cy="230" rx="62" ry="17" fill="#000" fill-opacity="0.25"/>',
         poly([(84, 214), (92, 176), (128, 190), (128, 238)], "#7d8794"),
         poly([(128, 190), (164, 176), (172, 214), (128, 238)], "#565f6d"),
         poly([(92, 176), (128, 160), (164, 176), (128, 190)], "#a3adb9"),
         line([(128, 176), (128, 60)], INK, 20), line([(128, 176), (128, 60)], "#8a7a56", 10),
         line([(128, 128), (168, 168)], INK, 11), line([(128, 128), (168, 168)], "#6b5c3c", 5),
         line([(128, 128), (90, 168)], INK, 11), line([(128, 128), (90, 168)], "#6b5c3c", 5)]
    # The dish, turned to the sky, with a drop of light in its middle.
    s.append(f'<ellipse cx="116" cy="70" rx="60" ry="34" transform="rotate(-28 116 70)" fill="#5d6873" stroke="{INK}" stroke-width="6"/>')
    s.append('<ellipse cx="110" cy="64" rx="48" ry="25" transform="rotate(-28 110 64)" fill="#96a3ae"/>')
    s.append('<ellipse cx="104" cy="58" rx="28" ry="13" transform="rotate(-28 104 58)" fill="#c4ced6"/>')
    s.append(line([(110, 64), (84, 22)], INK, 11) + line([(110, 64), (84, 22)], "#c98a2b", 5))
    s.append(f'<circle cx="82" cy="20" r="10" fill="#ff7a4a" stroke="{INK}" stroke-width="5"/>')
    for y in (196, 210):
        s.append(poly([(98, y), (112, y + 6), (112, y + 12), (98, y + 6)], "#49d2c4", 2.5))
    return s


def crystals():
    """What gives the badgers light underground."""
    s = ['<ellipse cx="128" cy="214" rx="78" ry="26" fill="#58e0d0" fill-opacity="0.16"/>',
         '<ellipse cx="128" cy="214" rx="54" ry="17" fill="#58e0d0" fill-opacity="0.22"/>']
    for x, h, w, lean in ((94, 74, 15, -16), (166, 62, 14, 18), (112, 118, 19, -5), (146, 96, 17, 8)):
        top = (x + lean, 214 - h)
        s.append(poly([(x - w, 208), (top[0] - w * 0.55, top[1] + 20), top, (x + 2, 218)], "#8ff5e6"))
        s.append(poly([(x + 2, 218), top, (top[0] + w * 0.55, top[1] + 22), (x + w, 208)], "#2f9d95"))
    s.append(poly([(66, 214), (92, 200), (124, 210), (168, 200), (194, 216), (160, 232), (96, 232)], "#4a4d58"))
    return s


def bone_tree(boughs, lean=0):
    """A tree that turned to stone: white, bare, like something's skeleton.
    `boughs` are lists of points from the trunk outwards."""
    s = ['<ellipse cx="128" cy="228" rx="50" ry="14" fill="#000" fill-opacity="0.25"/>']
    trunk = [(108, 232), (117, 160), (112 + lean, 84), (122 + lean, 22), (130 + lean, 84), (138, 158), (150, 232), (128, 224)]

    def bough(points, width):
        """Thick at the trunk and a thorn at the end."""
        left, right = [], []
        for i, (x, y) in enumerate(points):
            (ax, ay), (bx, by) = points[max(i - 1, 0)], points[min(i + 1, len(points) - 1)]
            along = math.hypot(bx - ax, by - ay)
            w = width * (1 - i / (len(points) - 1)) ** 0.8 / 2
            left.append((x - (by - ay) / along * w, y + (bx - ax) / along * w))
            right.append((x + (by - ay) / along * w, y - (bx - ax) / along * w))
        return left + right[::-1]
    shapes = [bough(points, 19 - 2 * i) for i, points in enumerate(boughs)]
    s += [poly(b, INK, 11) for b in shapes] + [poly(trunk, INK, 11)]
    s += [poly(b, "#c3c0cf", 0.1) for b in shapes] + [poly(trunk, "#dedbe4", 0.1)]
    s.append(f'<path d="M134 228 L128 158 L{124 + lean} 84 L{122 + lean} 30 L{130 + lean} 84 L138 158 L150 232 Z" fill="#a9a7b8"/>')
    for y in (110, 146, 188):
        s.append(line([(119, y), (126, y + 7)], "#8d8a9f", 4))
    return s


def perch():
    """A stump with a nest full of what Jinx took."""
    s = ['<ellipse cx="128" cy="206" rx="80" ry="24" fill="#000" fill-opacity="0.25"/>',
         poly([(82, 204), (92, 150), (164, 150), (176, 206), (128, 222)], "#bdbac9"),
         poly([(128, 222), (132, 150), (164, 150), (176, 206)], "#8f8ca3")]
    for x0, y0, x1, y1 in ((48, 140, 128, 166), (208, 138, 120, 168), (60, 156, 190, 150), (70, 128, 184, 164),
                           (196, 124, 74, 160), (54, 126, 150, 158)):
        s.append(line([(x0, y0), (x1, y1)], INK, 15) + line([(x0, y0), (x1, y1)], "#8a6b47", 8))
    for x, y, r, c in ((96, 130, 15, "#ffd23a"), (130, 122, 17, "#6dffd6"), (162, 130, 13, "#ff6fb0"), (114, 142, 10, "#e9eef5")):
        s.append(f'<circle cx="{x}" cy="{y}" r="{r}" fill="{c}" stroke="{INK}" stroke-width="5"/>')
        s.append(f'<circle cx="{x - r * .3}" cy="{y - r * .35}" r="{r * .28}" fill="#fff"/>')
    s.append(line([(50, 158), (206, 156)], INK, 16) + line([(50, 158), (206, 156)], "#a07e55", 9))
    return s


def glitter():
    """One of Jinx's glitter bombs: a tied-up bag that cannot keep it in."""
    s = ['<circle cx="128" cy="140" r="104" fill="#ff8ae0" fill-opacity="0.16"/>',
         '<ellipse cx="128" cy="204" rx="58" ry="17" fill="#000" fill-opacity="0.28"/>',
         f'<path d="M78 200 Q56 134 112 104 L100 74 L128 86 L158 72 L146 104 Q200 134 178 200 Q128 220 78 200 Z" fill="#e0459f" stroke="{INK}" stroke-width="8" stroke-linejoin="round"/>',
         '<path d="M146 108 Q192 136 172 198 Q150 208 128 209 Q166 164 146 108 Z" fill="#a92a78"/>',
         line([(106, 106), (150, 106)], INK, 17), line([(106, 106), (150, 106)], "#ffd23a", 9)]
    star = "M0 -1 L.22 -.22 L1 0 L.22 .22 L0 1 L-.22 .22 L-1 0 L-.22 -.22 Z"
    for x, y, k, c in ((104, 156, 26, "#fff"), (64, 84, 22, "#7ff0ff"), (196, 96, 26, "#ffd23a"), (150, 176, 15, "#ffe9a0"),
                       (206, 176, 15, "#7ff0ff"), (132, 44, 17, "#ffb3ec")):
        s.append(f'<path d="{star}" transform="translate({x} {y}) scale({k})" fill="{c}"/>')
    return s


def box(x, y, w, h, front, side, top, width=5):
    """A box seen from above: `x`, `y` is the lower front corner between both
    sides, `w` how wide each side is, `h` how high it stands."""
    d = w * 0.5
    return [poly([(x - w, y - d), (x, y), (x, y - h), (x - w, y - d - h)], front, width),
            poly([(x, y), (x + w, y - d), (x + w, y - d - h), (x, y - h)], side, width),
            poly([(x - w, y - d - h), (x, y - h), (x + w, y - d - h), (x, y - 2 * d - h)], top, width)]


def washer(x, y, front, side, top, door="#2b6f86", rust=False):
    """One washing machine, 62 wide on each side and 66 high."""
    s = box(x, y, 50, 68, front, side, top)
    cx, cy = x - 25, y - 44
    s.append(f'<ellipse cx="{cx}" cy="{cy + 4}" rx="16" ry="20" fill="#c9d2da" stroke="{INK}" stroke-width="4"/>')
    s.append(f'<ellipse cx="{cx}" cy="{cy + 4}" rx="10" ry="13" fill="{door}"/><path d="M{cx - 5} {cy - 2} q5 -6 9 -2" stroke="#d8f6ff" stroke-width="3" fill="none"/>')
    s.append(line([(x - 42, y - 77), (x - 26, y - 69)], INK, 4) + f'<circle cx="{x - 12}" cy="{y - 64}" r="3.5" fill="#ffb02e"/>')
    if rust:
        s.append(f'<path d="M{x + 10} {y - 60} q14 10 8 24 q12 2 14 16 l12 -6 l0 -44 Z" fill="#a5582f"/>')
        s.append(f'<path d="M{x - 46} {y - 30} q10 2 14 14 l-14 -6 Z" fill="#a5582f"/>')
    return s


def washers(second=False):
    """The border wall: washing machines, welded together with confidence."""
    white, teal, yellow = ("#dfe3e6", "#a8afb6", "#f2f4f5"), ("#7fb3ad", "#55847f", "#a3cfc9"), ("#d9b25a", "#a5823a", "#eccb80")
    s = ['<ellipse cx="128" cy="222" rx="96" ry="26" fill="#000" fill-opacity="0.25"/>']
    low, left, high = (teal, white, yellow) if second else (white, yellow, teal)
    s += washer(178, 204, *left, rust=True) + washer(92, 212, *low, rust=second)
    s += washer(136, 148 if second else 142, *high, door="#3a4250", rust=not second)
    for a, b in (((70, 150), (106, 134)), ((150, 140), (196, 126))):
        s.append(line([a, b], INK, 9) + line([a, b], "#8f6a3a", 4))
    s.append(line([(136, 74), (136, 34)], INK, 8) + line([(136, 74), (136, 34)], "#6b7480", 3))
    s.append(poly([(139, 34), (176, 42), (139, 54)], "#e0662b" if second else "#39a58c", 4))
    return s


def wreck():
    """A car that gave up long ago, without wheels."""
    s = ['<ellipse cx="128" cy="196" rx="104" ry="30" fill="#000" fill-opacity="0.25"/>',
         poly([(28, 158), (34, 128), (132, 176), (132, 208), (44, 172)], "#b35a33"),
         poly([(132, 208), (132, 176), (224, 128), (230, 150), (220, 166)], "#7f3d22"),
         poly([(34, 128), (122, 84), (224, 128), (132, 176)], "#cf7343"),
         poly([(66, 126), (84, 92), (138, 118), (142, 158)], "#3a4250"),
         poly([(142, 158), (138, 118), (186, 96), (198, 130)], "#262c37"),
         poly([(84, 92), (132, 70), (186, 96), (138, 118)], "#dd8a58"),
         poly([(74, 124), (88, 98), (132, 119), (134, 148)], "#7fa9b5", 3),
         line([(92, 104), (112, 136), (104, 118), (124, 128)], "#e6f4f7", 3)]
    for x, y in ((66, 170), (176, 176)):
        s.append(f'<ellipse cx="{x}" cy="{y}" rx="17" ry="19" fill="{INK}"/><ellipse cx="{x}" cy="{y}" rx="7" ry="8" fill="#6b7480"/>')
    s.append('<path d="M40 146 q14 2 18 16 l-16 -6 Z M190 150 q10 -10 24 -10 l2 12 l-22 10 Z" fill="#5c2c18"/>')
    s.append(f'<path d="M150 90 q4 -34 -12 -48 M158 92 q14 -24 30 -28" stroke="{INK}" stroke-width="9" fill="none" stroke-linecap="round"/>'
             '<path d="M150 90 q4 -34 -12 -48 M158 92 q14 -24 30 -28" stroke="#6f9d57" stroke-width="5" fill="none" stroke-linecap="round"/>')
    return s


def tires():
    """Three tires on a heap and one that fell off."""
    s = ['<ellipse cx="128" cy="204" rx="86" ry="24" fill="#000" fill-opacity="0.25"/>']
    for x, y in ((110, 190), (106, 160), (114, 130)):
        s.append(f'<path d="M{x - 52} {y} v14 a52 25 0 0 0 104 0 v-14 Z" fill="#2a2f3a" stroke="{INK}" stroke-width="6"/>')
        s.append(f'<ellipse cx="{x}" cy="{y}" rx="52" ry="25" fill="#4a5160" stroke="{INK}" stroke-width="5"/>')
        s.append(f'<ellipse cx="{x}" cy="{y}" rx="26" ry="12" fill="{INK}"/>')
    s.append(f'<ellipse cx="192" cy="176" rx="34" ry="40" transform="rotate(-14 192 176)" fill="#3a404d" stroke="{INK}" stroke-width="6"/>')
    s.append(f'<ellipse cx="188" cy="176" rx="17" ry="22" transform="rotate(-14 188 176)" fill="#8b8f99" stroke="{INK}" stroke-width="5"/>')
    return s


def stench():
    """A barrel nobody wants to open, and what comes out of it."""
    s = [f'<path d="M{x} {y} q-22 -26 4 -46 q22 -20 2 -44" fill="none" stroke="#9ed04a" stroke-opacity="0.55" stroke-width="{w}" stroke-linecap="round"/>'
         for x, y, w in ((104, 128, 20), (138, 118, 26), (166, 130, 16))]
    s += ['<ellipse cx="128" cy="222" rx="66" ry="18" fill="#000" fill-opacity="0.25"/>',
          f'<path d="M84 128 V208 a44 20 0 0 0 88 0 V128 Z" fill="#c9822c" stroke="{INK}" stroke-width="6"/>',
          '<path d="M136 148 V226 a44 20 0 0 0 36 -18 V128 Z" fill="#93581b"/>',
          f'<path d="M84 156 a44 20 0 0 0 88 0 M84 184 a44 20 0 0 0 88 0" fill="none" stroke="{INK}" stroke-width="5"/>',
          f'<ellipse cx="128" cy="128" rx="44" ry="20" fill="#7fb33a" stroke="{INK}" stroke-width="6"/>',
          '<ellipse cx="120" cy="125" rx="22" ry="8" fill="#b8e668"/>',
          f'<path d="M92 142 q-3 24 4 38 q7 4 8 -8 q2 -20 -2 -26 Z" fill="#7fb33a" stroke="{INK}" stroke-width="4"/>']
    return s


def part(name):
    """A part for King Ringtail's machine, large enough to be read at 44 pixels."""
    def bar(a, b, w, color):
        return [line([a, b], INK, w + 12), line([a, b], color, w)]
    if name == "arm":
        s = bar((52, 196), (118, 120), 34, "#8fa3b5") + bar((118, 120), (186, 92), 30, "#b9c7d3")
        s += [f'<circle cx="118" cy="120" r="24" fill="#e0662b" stroke="{INK}" stroke-width="8"/>']
        for a, b in (((186, 92), (226, 62)), ((186, 92), (236, 100)), ((186, 92), (214, 132))):
            s += bar(a, b, 14, "#dfe6ec")
        return s
    if name == "drill":
        s = [poly([(40, 150), (92, 88), (150, 128), (98, 196)], "#e8b23a", 9)]
        s += [poly([(100, 92), (232, 52), (150, 168)], "#c8d2dd", 9)]
        s += [line([(122, 98), (152, 146)], INK, 7), line([(154, 84), (176, 124)], INK, 7), line([(188, 72), (202, 92)], INK, 7)]
        return s
    if name == "engine":
        s = [poly([(44, 110), (128, 74), (212, 110), (212, 172), (128, 212), (44, 172)], "#7d8794", 9),
             poly([(44, 110), (128, 74), (212, 110), (128, 148)], "#a3adb9", 9), line([(128, 148), (128, 208)], INK, 7)]
        for x in (84, 128, 172):
            s += bar((x, 110), (x + 8, 52), 18, "#e0662b") + [f'<ellipse cx="{x + 8}" cy="48" rx="15" ry="8" fill="{INK}"/>']
        return s
    if name == "horn":
        return [poly([(70, 112), (176, 46), (210, 190), (76, 156)], "#ffb02e", 9),
                f'<ellipse cx="194" cy="118" rx="28" ry="76" transform="rotate(-13 194 118)" fill="#e0662b" stroke="{INK}" stroke-width="9"/>',
                f'<ellipse cx="196" cy="118" rx="11" ry="36" transform="rotate(-13 196 118)" fill="{INK}"/>',
                poly([(40, 110), (72, 108), (78, 160), (46, 160)], "#7d8794", 9)]
    s = bar((90, 56), (70, 132), 28, "#6f9d57") + bar((70, 132), (104, 196), 24, "#8fbf72") + bar((104, 204), (58, 210), 20, "#dfe6ec")
    return s + bar((170, 52), (190, 126), 28, "#6f9d57") + bar((190, 126), (164, 190), 24, "#8fbf72") + bar((164, 200), (214, 206), 20, "#dfe6ec")


def servers():
    """Two cabinets somebody looks after: clean, cool, every lamp lit."""
    s = ['<ellipse cx="128" cy="214" rx="96" ry="28" fill="#53e0d0" fill-opacity="0.2"/>']
    for x, y in ((166, 176), (92, 212)):
        s += box(x, y, 46, 118, "#3b4659", "#27303f", "#5a6a83")
        for i in range(6):
            top = y - 108 + i * 17
            s.append(poly([(x - 41, top - 18), (x - 6, top), (x - 6, top + 10), (x - 41, top - 8)], "#161c27", 2.5))
            for k, lamp in enumerate(("#53e07a", "#53e0d0", "#53e07a" if i % 3 else "#ffd23a")):
                s.append(f'<circle cx="{x - 35 + k * 9}" cy="{top - 10 + k * 4.6}" r="2.8" fill="{lamp}"/>')
        s.append(line([(x + 10, y - 92), (x + 36, y - 105)], "#53e0d0", 4) + line([(x + 10, y - 78), (x + 36, y - 91)], "#3b4659", 4))
    s.append(line([(120, 222), (150, 234), (186, 220), (214, 196)], INK, 9) + line([(120, 222), (150, 234), (186, 220), (214, 196)], "#53e0d0", 4))
    return s


def relay():
    """LLAMA's border radio: a washing machine with a mast of kitchen forks."""
    s = ['<ellipse cx="128" cy="222" rx="70" ry="20" fill="#000" fill-opacity="0.25"/>',
         line([(128, 150), (128, 26)], INK, 15), line([(128, 150), (128, 26)], "#8b95a3", 7)]
    for y, w in ((98, 44), (72, 34), (48, 24)):
        s += [line([(128 - w, y + 8), (128 + w, y - 8)], INK, 11) + line([(128 - w, y + 8), (128 + w, y - 8)], "#d9b25a", 5)]
    s += washer(128, 218, "#dfe3e6", "#a8afb6", "#f2f4f5", door="#e0662b", rust=True)
    s += box(190, 222, 20, 26, "#5a2f2f", "#3c1f1f", "#7d4545", 4)
    s.append(f'<circle cx="180" cy="202" r="6" fill="#ffd23a" stroke="{INK}" stroke-width="3"/>')
    for r in (16, 28):
        s.append(f'<path d="M{132 + r} {24 - r} a{r * 1.4} {r * 1.4} 0 0 1 0 {r * 2}" fill="none" stroke="#ffd23a" stroke-width="5" stroke-linecap="round"/>')
    s.append(f'<circle cx="128" cy="24" r="8" fill="#ff5a3c" stroke="{INK}" stroke-width="4"/>')
    return s


BOUGHS = {
    "bone_tree": ([(118, 150), (70, 108), (44, 62)], [(74, 112), (40, 104)], [(126, 120), (176, 84), (190, 36)], [(176, 84), (216, 74)],
                  [(120, 92), (88, 48)]),
    "bone_tree_2": ([(124, 158), (182, 132), (222, 88)], [(182, 132), (226, 132)], [(118, 116), (66, 82), (58, 34)], [(70, 84), (30, 78)],
                    [(128, 78), (160, 34)]),
    "bone_tree_3": ([(118, 130), (64, 138), (26, 110)], [(128, 142), (186, 110), (196, 62)], [(190, 106), (230, 110)],
                    [(118, 88), (76, 52), (74, 16)]),
}


def cracked_pillar():
    """A timbered roof support that will not hold much longer."""
    crack = "M118 84 L132 112 L116 136 L136 164 L122 196"
    s = ['<ellipse cx="128" cy="230" rx="60" ry="17" fill="#000" fill-opacity="0.25"/>',
         poly([(96, 216), (100, 62), (130, 74), (130, 234)], "#8b8377"),
         poly([(130, 74), (162, 60), (166, 214), (130, 234)], "#645d54"),
         poly([(78, 52), (128, 72), (182, 48), (182, 30), (128, 12), (78, 34)], "#a0764a"),
         poly([(78, 34), (128, 54), (182, 30), (128, 12)], "#c4965f"),
         f'<path d="{crack}" fill="none" stroke="{INK}" stroke-width="11" stroke-linejoin="round"/>',
         f'<path d="{crack}" fill="none" stroke="#e8c25a" stroke-width="3.5" stroke-linejoin="round"/>']
    for x, y, r in ((84, 226, 10), (104, 238, 7), (160, 232, 11), (178, 222, 6)):
        s.append(poly([(x - r, y), (x - r * 0.3, y - r), (x + r * 0.8, y - r * 0.5), (x + r, y + r * 0.4), (x, y + r * 0.7)], "#8b8377", 4))
    return s


def sign(percent, paint):
    """The Rat King writes on every door of his maze how sure he is."""
    return ['<ellipse cx="128" cy="232" rx="52" ry="14" fill="#000" fill-opacity="0.25"/>',
            line([(84, 228), (88, 120)], INK, 20), line([(84, 228), (88, 120)], "#8a6238", 10),
            line([(172, 226), (168, 118)], INK, 20), line([(172, 226), (168, 118)], "#8a6238", 10),
            poly([(30, 64), (222, 46), (228, 138), (36, 152)], "#a9793f", 7),
            poly([(38, 71), (214, 54), (220, 131), (44, 144)], "#c99a58", 0),
            line([(40, 98), (216, 82)], "#a9793f", 4), line([(42, 122), (218, 108)], "#a9793f", 4),
            f'<text x="130" y="122" text-anchor="middle" transform="rotate(-5 130 100)" font-family="DejaVu Sans" '
            f'font-weight="bold" font-size="66" fill="{paint}" stroke="{INK}" stroke-width="7" paint-order="stroke">{percent}%</text>',
            f'<circle cx="46" cy="76" r="5" fill="#dfe6ec" stroke="{INK}" stroke-width="3"/>',
            f'<circle cx="210" cy="62" r="5" fill="#dfe6ec" stroke="{INK}" stroke-width="3"/>']


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for name, parts in {"dead_rack": rack(), "taser_rod": rod(), "border_pillar": pillar(),
                        "sensor_mast": mast(), "crystals": crystals(),
                        "cracked_pillar": cracked_pillar(),
                        "sign_97": sign(97, "#ffe7a0"), "sign_94": sign(94, "#ffb3d9"),
                        "perch": perch(), "glitter": glitter(), "washers": washers(), "washers_2": washers(True),
                        "wreck": wreck(), "tires": tires(), "stench": stench(), "servers": servers(), "relay": relay(),
                        **{f"part_{n}": part(n) for n in ("arm", "drill", "engine", "horn", "legs")},
                        **{name: bone_tree(b, lean) for lean, (name, b) in zip((0, 7, -6), BOUGHS.items())}}.items():
        svg = ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="256" height="256">'
               + "".join(parts) + "</svg>")
        png = OUT / f"{name}.png"
        subprocess.run(["rsvg-convert", "-o", png, "/dev/stdin"], input=svg.encode(), check=True)
        print(png.relative_to(OUT.parent.parent.parent))


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Draw what lies about in King Ringtail's yards (act 4): the wrecks workers
fetch scrap from, mountains of junk, a crane, a fallen dish, the signs of the
three yards, and Zip's prototype in three stages.

    python3 tools/draw_junkyard.py     # writes assets/sprites/scenery/*.png

Needs rsvg-convert. The same pen as tools/draw_scenery.py: a thick dark
outline and flat shades, lit from the top left.
"""
import random
import subprocess

from draw_scenery import INK, OUT, line, poly

FOOT = 214  # where the picture stands


def shade(color, by):
    """Lighter (by > 1) or darker."""
    parts = [min(255, round(int(color[i:i + 2], 16) * by)) for i in (1, 3, 5)]
    return "#" + "".join(f"{p:02x}" for p in parts)


def at(x, y, z, mid=(128, FOOT - 42)):
    """A point of the ground plan (x to the lower right, y to the lower left,
    z up) in the picture."""
    return round(mid[0] + (x - y) * 0.866, 1), round(mid[1] + (x + y) * 0.5 - z, 1)


def box(x, y, z, dx, dy, dz, color, width=5, mid=(128, FOOT - 42)):
    """A box with its near top, left and right faces."""
    p = lambda a, b, c: at(x + a, y + b, z + c, mid)
    return "".join([
        poly([p(0, dy, 0), p(dx, dy, 0), p(dx, dy, dz), p(0, dy, dz)], color, width),
        poly([p(dx, 0, 0), p(dx, dy, 0), p(dx, dy, dz), p(dx, 0, dz)], shade(color, 0.66), width),
        poly([p(0, 0, dz), p(dx, 0, dz), p(dx, dy, dz), p(0, dy, dz)], shade(color, 1.28), width)])


def ground(rx=96, ry=30, cy=FOOT - 8):
    return [f'<ellipse cx="128" cy="{cy}" rx="{rx}" ry="{ry}" fill="#2b2018" fill-opacity="0.33"/>',
            f'<ellipse cx="128" cy="{cy - 2}" rx="{rx * 0.8}" ry="{ry * 0.75}" fill="#4b3a2a" fill-opacity="0.45"/>']


def tyre(cx, cy, r):
    return (f'<ellipse cx="{cx}" cy="{cy}" rx="{r}" ry="{r * 0.58}" fill="#2a2d33" stroke="{INK}" stroke-width="4"/>'
            f'<ellipse cx="{cx}" cy="{cy - r * 0.16}" rx="{r * 0.82}" ry="{r * 0.44}" fill="#454a53"/>'
            f'<ellipse cx="{cx}" cy="{cy - r * 0.16}" rx="{r * 0.42}" ry="{r * 0.22}" fill="{INK}"/>')


def rust(spots):
    return "".join(f'<path d="M{x} {y} q{s * .5} {-s * .55} {s} {-s * .1} q{s * .35} {s * .55} {-s * .25} {s * .6} '
                   f'q{-s * .7} {s * .2} {-s * .75} {-s * .5}Z" fill="#9a4f24" fill-opacity="0.85"/>' for x, y, s in spots)


def car(color="#3f8f93"):
    """A car without wheels or windows, one door gone."""
    s = ground()
    s += [tyre(58, 196, 22), box(-58, -26, 4, 116, 54, 26, color), box(-30, -22, 30, 62, 46, 26, color)]
    p = lambda x, y, z: at(x, y, z)
    # Window holes, the door that is gone, and the lamps.
    s.append(poly([p(-24, 24, 34), p(0, 24, 34), p(0, 24, 51), p(-20, 24, 51)], "#1a2028", 3))
    s.append(poly([p(6, 24, 34), p(28, 24, 34), p(25, 24, 51), p(6, 24, 51)], "#1a2028", 3))
    s.append(poly([p(32, -17, 34), p(32, 19, 34), p(32, 17, 51), p(32, -15, 51)], "#232b36", 3))
    s.append(poly([p(2, 28, 7), p(28, 28, 7), p(28, 28, 28), p(2, 28, 28)], "#14171f", 3))
    s.append(poly([p(58, -18, 12), p(58, -6, 12), p(58, -6, 21), p(58, -18, 21)], "#f0d98a", 3))
    s.append(poly([p(58, 10, 12), p(58, 22, 12), p(58, 22, 21), p(58, 10, 21)], "#1a2028", 3))
    s.append(rust([(66, 158, 26), (104, 190, 20), (178, 186, 22), (120, 112, 22)]))
    s.append(line([at(34, 0, 32), at(52, -2, 40), at(56, 4, 52)], INK, 9) + line([at(34, 0, 32), at(52, -2, 40), at(56, 4, 52)], "#9aa4ad", 4))
    s.append(tyre(196, 204, 19))
    return s


def van():
    """A delivery van on its side of the road, opened like a tin."""
    c = "#b9853a"
    s = ground(100, 32)
    s += [box(-62, -28, 6, 92, 58, 58, c), box(30, -28, 6, 32, 58, 34, shade(c, 0.95))]
    p = lambda x, y, z: at(x, y, z)
    s.append(poly([p(-52, 30, 14), p(-10, 30, 14), p(-10, 30, 56), p(-52, 30, 56)], "#171b22", 4))
    for i, col in enumerate(("#6f7c88", "#9a4f24", "#4f8f5a")):
        s.append(poly([p(-48 + i * 13, 30, 16), p(-37 + i * 13, 30, 16), p(-38 + i * 13, 30, 30 + i * 6), p(-47 + i * 13, 30, 28 + i * 7)], col, 3))
    s.append(poly([p(62, -20, 20), p(62, 22, 20), p(62, 20, 36), p(62, -18, 36)], "#232b36", 3))
    s.append(poly([p(36, 30, 20), p(56, 30, 20), p(54, 30, 36), p(36, 30, 36)], "#232b36", 3))
    s.append(poly([p(-40, -20, 64), p(0, -24, 64), p(4, 4, 64), p(-34, 10, 64)], "#171b22", 4))
    s.append(poly([p(0, -24, 64), p(4, 4, 64), p(16, 8, 86), p(12, -22, 84)], shade(c, 1.2), 4))
    s.append(rust([(54, 150, 24), (150, 196, 22), (176, 150, 18)]))
    s += [tyre(74, 212, 19), tyre(186, 214, 21)]
    return s


def servers():
    """Cabinets out of an old hall: chips for towers."""
    s = ground()
    for x, y, h, c in ((-46, -40, 74, "#55617a"), (-2, -34, 92, "#4a566e"), (-40, 8, 40, "#5f6c86")):
        s.append(box(x, y, 0, 38, 34, h, c))
        for i in range(int(h // 15) - 1):
            a, b = at(x + 4, y + 34, 10 + i * 15), at(x + 34, y + 34, 10 + i * 15)
            s.append(line([a, b], "#1b212b", 8) + f'<circle cx="{a[0] + 5}" cy="{a[1] + 2.5}" r="2.6" fill="{"#63f08e" if i % 3 == 1 else "#7c3434"}"/>')
    s.append(box(20, 16, 0, 42, 32, 20, "#67748a"))
    s.append(poly([at(26, 22, 20), at(56, 22, 20), at(56, 42, 20), at(26, 42, 20)], "#1f7a55", 3))
    for i in range(4):
        s.append(line([at(30 + i * 7, 25, 20), at(30 + i * 7, 39, 20)], "#e8c25a", 3))
    for d, c in (("M70 190 Q40 196 46 222", "#2f7a52"), ("M150 200 Q178 236 206 222", "#c9562f"), ("M186 176 Q220 180 214 206", "#3b6fb0")):
        s.append(f'<path d="{d}" fill="none" stroke="{INK}" stroke-width="9" stroke-linecap="round"/>'
                 f'<path d="{d}" fill="none" stroke="{c}" stroke-width="4.5" stroke-linecap="round"/>')
    return s


PAINTS = ["#7d5a3a", "#9a4f24", "#6f7c88", "#4f6f7a", "#b9853a", "#5f6b4a", "#85584a", "#3f6d77", "#8d8f94"]


def mountain(seed, top=196, half=104):
    """A mountain of junk: plates, boxes, pipes and tyres, piled up."""
    r = random.Random(seed)
    s = ground(116, 34)
    rows = 8
    for row in range(rows):
        share = row / (rows - 1)
        y = FOOT - 2 - (rows - 1 - row) * 0 - (1 - share) * (top - 30)
        wide = half * (0.16 + 0.84 * share)
        n = 2 + round(share * 5)
        for i in range(n):
            x = 128 - wide + (i + 0.5) * 2 * wide / n + r.uniform(-7, 7)
            c = r.choice(PAINTS)
            what = r.random()
            size = r.uniform(17, 27)
            if what < 0.5:
                s.append(box(-size / 2, -size / 2, 0, size, size * r.uniform(.7, 1.3), size * r.uniform(.6, 1.1), c, 4, (x, y - 12)))
            elif what < 0.68:
                s.append(tyre(round(x, 1), round(y - 6, 1), round(size * 0.85, 1)))
            elif what < 0.86:
                w, h, a = size * 1.2, size * 0.7, r.uniform(-0.5, 0.5)
                s.append(poly([(round(x - w), round(y - h * .4 - a * 16)), (round(x + w * .8), round(y - h - 6 + a * 16)),
                               (round(x + w), round(y + a * 10)), (round(x - w * .8), round(y + h * .5 - a * 10))], c, 4))
            else:
                a, b = (round(x - size), round(y)), (round(x + size), round(y - size * r.uniform(.6, 1.6)))
                s.append(line([a, b], INK, 13) + line([a, b], shade(c, 1.2), 6))
    tip = FOOT - 2 - (top - 30) - 34
    s.append(line([(128, tip + 30), (135, tip)], INK, 9) + line([(128, tip + 30), (135, tip)], "#9aa4ad", 4))
    s.append(poly([(135, tip), (165, tip + 8), (137, tip + 20)], "#d8743a", 4))
    return s


def crane():
    """A yard crane with a magnet that has not moved for years."""
    yellow = "#d9a62e"
    s = ground(64, 20)
    s.append(box(-26, -26, 0, 52, 52, 16, "#5b6470"))
    for a, b in (((112, 186), (108, 50)), ((146, 186), (142, 50))):
        s.append(line([a, b], INK, 15) + line([a, b], yellow, 8))
    for i in range(6):
        y = 180 - i * 22
        for a, b in (((112, y), (146, y - 18)), ((146, y), (111, y - 18))):
            s.append(line([a, b], INK, 7) + line([a, b], shade(yellow, .8), 3))
    for a, b in (((70, 62), (238, 34)), ((74, 46), (236, 22))):
        s.append(line([a, b], INK, 14) + line([a, b], yellow, 7))
    for i in range(7):
        x = 84 + i * 22
        s.append(line([(x, 58 - i * 3.6), (x + 11, 41 - i * 3.2)], INK, 6) + line([(x, 58 - i * 3.6), (x + 11, 41 - i * 3.2)], yellow, 3))
    s.append(box(-16, -14, 0, 32, 28, 30, "#c98a2b", 5, (124, 62)))
    s.append(line([(222, 34), (222, 104)], INK, 6) + line([(222, 34), (222, 104)], "#9aa4ad", 2.5))
    s.append(poly([(202, 108), (242, 108), (248, 128), (196, 128)], "#8d2f2f") + poly([(196, 128), (248, 128), (244, 138), (200, 138)], "#c8d2dd", 4))
    return s


def dish():
    """A satellite that came down."""
    s = ground(92, 28)
    s.append(line([(128, 196), (150, 120)], INK, 18) + line([(128, 196), (150, 120)], "#6f7c88", 9))
    s.append(f'<ellipse cx="116" cy="118" rx="84" ry="54" transform="rotate(-32 116 118)" fill="#565f6d" stroke="{INK}" stroke-width="6"/>')
    s.append('<ellipse cx="108" cy="108" rx="72" ry="42" transform="rotate(-32 108 108)" fill="#a3adb9"/>')
    s.append('<ellipse cx="98" cy="98" rx="44" ry="22" transform="rotate(-32 98 98)" fill="#c8d2dd"/>')
    s.append(line([(108, 108), (62, 48)], INK, 11) + line([(108, 108), (62, 48)], "#c98a2b", 5))
    s.append(rust([(128, 92, 34), (70, 136, 26), (150, 120, 22)]))
    s.append(box(-22, 8, 0, 54, 26, 14, "#3b5f8f"))
    return s


def sign(name):
    """A road sign with a yard's name in tape."""
    s = ['<ellipse cx="128" cy="234" rx="44" ry="12" fill="#000" fill-opacity="0.25"/>',
         line([(128, 232), (126, 96)], INK, 20), line([(128, 232), (126, 96)], "#8d8f94", 10),
         poly([(18, 52), (232, 34), (240, 110), (24, 126)], "#e0a92c", 8),
         poly([(30, 62), (222, 46), (229, 101), (35, 115)], "#f2c64a", 0)]
    size = 46 if len(name) < 8 else 36
    s.append(f'<text x="130" y="96" text-anchor="middle" transform="rotate(-4.5 130 84)" font-family="DejaVu Sans" '
             f'font-weight="bold" font-size="{size}" fill="{INK}">{name}</text>')
    s.append(line([(20, 58), (48, 50)], "#cfd6dc", 11) + line([(212, 110), (242, 106)], "#cfd6dc", 11))
    return s


def prototype(stage):
    """Zip's Cloud: a ring of scrap round a heart that lights up."""
    glow = ["#3a4a58", "#4fb7d8", "#aef4ff"][stage]
    s = ground(92, 28)
    if stage:
        s.append(f'<ellipse cx="128" cy="112" rx="{84 + stage * 18}" ry="{84 + stage * 10}" fill="#6fe3ff" fill-opacity="{0.10 + stage * 0.08}"/>')
    s.append(box(-40, -40, 0, 80, 80, 18, "#5b6470"))
    for x in (64, 192):
        s.append(line([(x, 186), (x + (128 - x) * 0.12, 96)], INK, 20) + line([(x, 186), (x + (128 - x) * 0.12, 96)], "#a9793f", 11))
    full = 3.1416 * 2 * 62
    share = (0.55, 0.8, 1.0)[stage]
    for color, width in ((INK, 30), ("#8a94a3", 19), ("#c98a2b", 5)):
        s.append(f'<circle cx="128" cy="108" r="62" fill="none" stroke="{color}" stroke-width="{width}" '
                 f'stroke-dasharray="{full * share:.0f} {full:.0f}" transform="rotate(140 128 108)"/>')
    for i in range((3, 5, 8)[stage]):
        import math
        a = math.radians(150 + i * 45)
        x, y = 128 + 62 * math.cos(a), 108 + 62 * math.sin(a)
        s.append(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="9" fill="{glow}" stroke="{INK}" stroke-width="4"/>')
    s.append(poly([(128, 76), (150, 100), (140, 134), (116, 134), (106, 100)], glow, 5))
    s.append(poly([(128, 76), (150, 100), (128, 106)], shade(glow, 1.25) if stage else "#566a7a", 3))
    for d, c in (("M76 176 Q92 130 116 130", "#2f7a52"), ("M182 176 Q164 140 142 130", "#c9562f"), ("M100 196 Q60 214 30 204", "#3b6fb0")):
        s.append(f'<path d="{d}" fill="none" stroke="{INK}" stroke-width="10" stroke-linecap="round"/>'
                 f'<path d="{d}" fill="none" stroke="{c}" stroke-width="5" stroke-linecap="round"/>')
    for x, y, a in ((84, 64, -30), (172, 72, 34), (150, 164, -8)):
        s.append(f'<rect x="{x - 15}" y="{y - 6}" width="30" height="12" transform="rotate({a} {x} {y})" fill="#cfd6dc" stroke="{INK}" stroke-width="2.5"/>')
    return s


def crater():
    """What a Cragback leaves: a hole with a rim, and what flew out of it."""
    s = ['<g transform="translate(0 48)"><ellipse cx="128" cy="150" rx="112" ry="56" fill="#2b2018" fill-opacity="0.35"/>',
         '<ellipse cx="128" cy="146" rx="92" ry="45" fill="#8a6b48" fill-opacity="0.9"/>',
         '<ellipse cx="128" cy="150" rx="80" ry="37" fill="#4a3626"/>',
         '<ellipse cx="132" cy="156" rx="62" ry="26" fill="#2a1e16"/>',
         '<ellipse cx="136" cy="161" rx="40" ry="14" fill="#17110d"/>']
    r = random.Random(5)
    for i in range(16):
        a = i * 0.39 + r.uniform(-.1, .1)
        import math
        x, y, k = 128 + 98 * math.cos(a), 148 + 49 * math.sin(a), r.uniform(5, 11)
        s.append(poly([(x - k, y), (x - k * .2, y - k), (x + k, y - k * .3), (x + k * .5, y + k * .6)], r.choice(["#8d8f94", "#7d5a3a", "#6b5236"]), 3))
    for x, y in ((100, 158), (150, 168), (126, 150)):
        s.append(f'<circle cx="{x}" cy="{y}" r="4" fill="#ff8a3a"/><circle cx="{x}" cy="{y}" r="9" fill="#ff6a1a" fill-opacity="0.25"/>')
    return s + ["</g>"]


def burnt(seed, top, half):
    """A mountain of junk the day after: black, with embers in it and smoke over it."""
    s = mountain(seed, top, half)
    coal = {c: shade(c, 0.34) for c in PAINTS + [shade(c, .66) for c in PAINTS] + [shade(c, 1.28) for c in PAINTS] + [shade(c, 1.2) for c in PAINTS]}
    s = [p for p in s]
    for i, part in enumerate(s):
        for bright, dark in coal.items():
            part = part.replace(bright, dark)
        s[i] = part.replace("#454a53", "#2a2c31").replace("#d8743a", "#3a2a22")
    r = random.Random(seed)
    for _ in range(15):
        y = r.uniform(FOOT - top + 70, FOOT - 14)
        wide = half * 0.75 * (y - (FOOT - top)) / top
        x = 128 + r.uniform(-wide, wide)
        s.append(f'<circle cx="{x:.0f}" cy="{y:.0f}" r="11" fill="#ff6a1a" fill-opacity="0.28"/><path d="M{x - 5:.0f} {y:.0f} l4 -6 l3 4 l4 -3 l-3 8 z" fill="#ffb347"/>')
    for x, y, k in ((118, FOOT - top + 20, 20), (140, FOOT - top - 2, 26), (122, FOOT - top - 26, 30)):
        s.append(f'<circle cx="{x}" cy="{max(y, 24)}" r="{k}" fill="#3b3735" fill-opacity="0.42"/>')
    return s


def fallen_crane():
    """The crane, since somebody leaned on it."""
    s = crane()
    return ['<ellipse cx="132" cy="206" rx="104" ry="28" fill="#2b2018" fill-opacity="0.33"/>'] + [f'<g transform="translate(-44 6) scale(0.86) rotate(58 128 196)">'] + s[2:] + ["</g>"] + []


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    pictures = {
        "wreck_car": car(), "wreck_van": van(), "wreck_servers": servers(),
        "junk_mountain": mountain(3, 176), "junk_mountain_2": mountain(11, 168, 108), "junk_mountain_3": mountain(21, 130, 112),
        "junk_crane": crane(), "junk_dish": dish(),
        "crater": crater(), "burnt_mountain": burnt(3, 176, 104), "burnt_mountain_2": burnt(21, 130, 112),
        "junk_crane_down": fallen_crane(),
        "sign_north": sign("NORTH"), "sign_east": sign("EAST"), "sign_pit": sign("PIT"),
        "prototype_1": prototype(0), "prototype_2": prototype(1), "prototype_3": prototype(2),
    }
    for name, parts in pictures.items():
        svg = ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="256" height="256">'
               + "".join(parts) + "</svg>")
        subprocess.run(["rsvg-convert", "-o", OUT / f"{name}.png", "/dev/stdin"], input=svg.encode(), check=True)
        print(name)


if __name__ == "__main__":
    main()

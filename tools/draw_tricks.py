#!/usr/bin/env python3
"""Draw what the tricks leave on the map: the two tufts a wall of fur is made of,
the melon and its splash, the buried bomb, the ring of a scream, and in one
strip the signs over somebody a trick works on.

    python3 tools/draw_tricks.py     # writes assets/sprites/tricks/*.png

Needs rsvg-convert. The same pen as tools/draw_scenery.py: a thick dark outline
and flat shades, lit from the top left.
"""
import math
import pathlib
import random
import subprocess

from draw_scenery import INK, line

OUT = pathlib.Path(__file__).resolve().parent.parent / "assets/sprites/tricks"


def path(d, fill, width=5, stroke=INK):
    return (f'<path d="{d}" fill="{fill}" stroke="{stroke}" stroke-width="{width}" '
            'stroke-linejoin="round" stroke-linecap="round"/>')


def circle(x, y, r, fill, width=5, stroke=INK):
    return f'<circle cx="{x}" cy="{y}" r="{r}" fill="{fill}" stroke="{stroke}" stroke-width="{width}"/>'


def ellipse(x, y, rx, ry, fill, opacity=1.0):
    return f'<ellipse cx="{x}" cy="{y}" rx="{rx}" ry="{ry}" fill="{fill}" fill-opacity="{opacity}"/>'


def shaggy(cx, cy, rx, ry, tips, depth, rng, lean=0.0):
    """An outline of locks: a closed path around an oval, tip after tip."""
    points = []
    for i in range(tips * 2):
        a = math.tau * i / (tips * 2)
        out = 1 + (depth * rng.uniform(0.6, 1.3) if i % 2 == 0 else 0)
        bend = lean if i % 2 == 0 else 0
        points.append((cx + rx * out * math.cos(a + bend), cy + ry * out * math.sin(a + bend)))
    d = f"M{points[-1][0]:.1f} {points[-1][1]:.1f}"
    for i, (x, y) in enumerate(points):
        px, py = points[i - 1]
        mx, my = (px + x) / 2, (py + y) / 2
        # Curved inwards, so that a lock comes to a point.
        qx, qy = mx + (cx - mx) * 0.1, my + (cy - my) * 0.1
        d += f" Q{qx:.1f} {qy:.1f} {x:.1f} {y:.1f}"
    return d + "Z"


def tuft(seed, coat, dark, light, extra):
    """A heap of wet fur as wide as a tile, with whatever the cat had eaten."""
    rng = random.Random(seed)
    s = [ellipse(128, 206, 112, 34, "#1c1410", 0.4)]
    s.append(path(shaggy(128, 138, 94, 78, 25, 0.15, rng, 0.1), coat, 7))
    s.append(f'<path d="{shaggy(138, 164, 74, 46, 13, 0.2, rng, 0.07)}" fill="{dark}"/>')
    s.append(f'<path d="{shaggy(106, 106, 46, 30, 11, 0.28, rng, 0.07)}" fill="{light}"/>')
    # Single hairs, all brushed the same way around.
    for _ in range(60):
        a, r = rng.uniform(0, math.tau), math.sqrt(rng.uniform(0.05, 0.9))
        x, y = 128 + 84 * r * math.cos(a), 138 + 68 * r * math.sin(a)
        turn, size = a + 1.9, rng.uniform(20, 38)
        ex, ey = x + size * math.cos(turn), y + size * 0.8 * math.sin(turn)
        color = rng.choice([light, dark, INK, coat])
        s.append(f'<path d="M{x:.1f} {y:.1f} Q{(x + ex) / 2 + 6:.1f} {(y + ey) / 2 - 7:.1f} {ex:.1f} {ey:.1f}" '
                 f'fill="none" stroke="{color}" stroke-width="{rng.choice([3, 4, 5])}" stroke-linecap="round"/>')
    s.append(extra)
    return s


def fish_bone():
    s = [line([(146, 92), (202, 62)], INK, 13)]
    ribs = [(160, 85), (173, 78), (186, 71)]
    s += [line([(x - 7, y - 13), (x + 7, y + 13)], INK, 11) for x, y in ribs]
    s.append(line([(146, 92), (202, 62)], "#f3ead2", 6))
    s += [line([(x - 7, y - 13), (x + 7, y + 13)], "#f3ead2", 5) for x, y in ribs]
    s.append(path("M200 62 L224 40 L226 66 Z", "#f3ead2", 4))
    return "".join(s)


def button():
    return (circle(170, 120, 19, "#4aa3c7") + circle(170, 120, 12, "#3b86a6", 2)
            + "".join(f'<circle cx="{x}" cy="{y}" r="3" fill="{INK}"/>' for x, y in [(166, 116), (174, 124)]))


def melon():
    s = ['<g transform="rotate(-16 128 128)">']
    s.append('<clipPath id="m"><ellipse cx="128" cy="128" rx="104" ry="84"/></clipPath>')
    s.append('<ellipse cx="128" cy="128" rx="104" ry="84" fill="#4f9e3c"/><g clip-path="url(#m)">')
    for i, x in enumerate([-78, -44, -8, 30, 66, 98]):
        w = 15 + 3 * (i % 3)
        zig = " ".join(f"L{128 + x * k + (8 if n % 2 else -8):.0f} {44 + 21 * n}" for n, k in
                       enumerate([0.55, 0.85, 1, 1.06, 1.06, 1, 0.85, 0.55]))
        s.append(f'<path d="M{zig[1:]}" fill="none" stroke="#215f2c" stroke-width="{w}" stroke-linejoin="round"/>')
    s.append('<path d="M24 150 Q128 250 232 130 L240 230 L20 230Z" fill="#14351d" fill-opacity="0.45"/></g>')
    s.append(f'<ellipse cx="128" cy="128" rx="104" ry="84" fill="none" stroke="{INK}" stroke-width="8"/>')
    s.append('<path d="M58 92 Q82 62 120 60" fill="none" stroke="#c9f0a4" stroke-width="12" stroke-linecap="round"/>')
    s.append(line([(226, 110), (246, 92), (240, 78)], INK, 13) + line([(226, 110), (246, 92), (240, 78)], "#8a6a3c", 6))
    return s + ["</g>"]


def splat():
    """Flat on the ground, so half as high as wide."""
    rng = random.Random(4)
    s = ['<g transform="translate(0 64) scale(1 0.5)">']
    s.append(path(shaggy(128, 128, 84, 84, 13, 0.34, rng), "#c81f42", 5, "#7d1230"))
    s.append(f'<path d="{shaggy(124, 122, 62, 62, 11, 0.28, rng)}" fill="#f0486a"/>')
    s.append(f'<path d="{shaggy(114, 110, 30, 30, 9, 0.3, rng)}" fill="#ff8fa3"/>')
    for a in range(0, 360, 40):
        r = rng.uniform(106, 118)
        s.append(circle(128 + r * math.cos(math.radians(a)), 128 + r * math.sin(math.radians(a)), rng.uniform(4, 8),
                        "#f0486a", 2, "#7d1230"))
    s.append("</g>")
    for _ in range(11):
        a, r = rng.uniform(0, math.tau), rng.uniform(14, 62)
        x, y = 128 + r * math.cos(a), 128 + r * 0.5 * math.sin(a)
        s.append(f'<ellipse cx="{x:.0f}" cy="{y:.0f}" rx="5" ry="3.2" fill="{INK}"/>')
    # Three pieces of the rind.
    for x, y, turn in [(70, 120, -30), (176, 110, 28), (142, 158, 4)]:
        s.append(f'<g transform="translate({x} {y}) rotate({turn})">'
                 + path("M-26 0 Q0 26 26 0 Q0 9 -26 0Z", "#4f9e3c", 4)
                 + '<path d="M-20 1 Q0 12 20 1" fill="none" stroke="#eaf7d0" stroke-width="4"/></g>')
    return s


def bomb():
    """Only a mound, and the cap of the thing with its lamp."""
    s = [ellipse(128, 196, 96, 30, "#1c1410", 0.35)]
    s.append(path("M36 196 Q52 158 92 152 Q128 140 166 152 Q206 160 220 196 Q176 216 128 216 Q76 216 36 196Z",
                  "#8b633d", 6))
    s.append(path("M60 184 Q84 162 120 160 Q92 176 84 192Z", "#b98a58", 0, "none"))
    s.append(path("M88 160 Q92 108 128 106 Q164 108 168 160 Q128 176 88 160Z", "#3a4150", 6))
    s.append(path("M100 146 Q104 118 124 116", "none", 7, "#7d879c"))
    s.append(circle(128, 104, 15, "#ff4a38") + circle(123, 99, 4, "#ffd0c4", 0))
    for x, y, r in [(54, 200, 9), (190, 204, 11), (160, 212, 7), (88, 210, 8)]:
        s.append(circle(x, y, r, "#a87a4b", 4))
    return s


# ---------------------------------------------------------------- the signs
# Each 128 wide. On the map they are 20 pixels high: one shape, few colours,
# a rim that holds on every ground.

RIM = 11


def zed():
    return [path("M34 28 L96 28 L96 46 L60 82 L96 82 L96 102 L32 102 L32 84 L68 48 L34 48 Z", "#e6dcff", RIM)]


def mute():
    """Its words are crossed out."""
    s = [path("M28 24 L100 24 Q114 24 114 38 L114 74 Q114 88 100 88 L66 88 L40 112 L42 88 L28 88 Q14 88 14 74 "
              "L14 38 Q14 24 28 24 Z", "#ffffff", RIM)]
    s += [line([(36, 78), (92, 34)], INK, 26), line([(36, 78), (92, 34)], "#ff4a4a", 13)]
    return s


def snail():
    s = [path("M10 104 Q10 90 30 90 L78 90 Q92 90 94 70 L96 52 Q98 42 108 44 Q118 46 116 58 L114 84 Q112 108 88 108 "
              "L16 108 Q10 108 10 104 Z", "#ffe3a8", RIM)]
    s += [line([(100, 46), (94, 24)], INK, 11), line([(112, 46), (116, 24)], INK, 11)]
    s += [circle(54, 62, 36, "#3f9dff", RIM)]
    s.append('<path d="M54 62 Q54 52 62 54 Q72 58 68 70 Q60 82 46 76 Q32 66 40 50 Q50 36 68 42" fill="none" '
             f'stroke="{INK}" stroke-width="8" stroke-linecap="round"/>')
    return s


def sword(blade, shine, grip):
    return [path("M92 10 L116 10 L116 34 L62 88 L38 64 Z", blade, RIM),
            f'<path d="M102 24 L52 74" stroke="{shine}" stroke-width="8" stroke-linecap="round"/>',
            path("M22 62 L34 50 L76 92 L64 104 Z", grip, RIM), path("M40 78 L48 86 L26 112 L14 100 Z", grip, RIM)]


def broken():
    """The point has come off and falls."""
    s = [path("M38 64 L66 36 L74 50 L86 48 L88 62 L62 88 Z", "#d6c8f2", RIM),
         path("M22 62 L34 50 L76 92 L64 104 Z", "#8b6cc4", RIM), path("M40 78 L48 86 L26 112 L14 100 Z", "#8b6cc4", RIM)]
    return s + [path("M90 30 L84 8 L116 12 L120 42 L106 38 L102 28 Z", "#d6c8f2", RIM)]


SHIELD = "M64 10 Q86 24 110 24 Q114 84 64 118 Q14 84 18 24 Q42 24 64 10 Z"


def shield():
    return [path(SHIELD, "#37c98b", RIM), '<path d="M64 24 Q80 34 98 36 Q98 78 64 104 Z" fill="#1d8f63"/>',
            '<path d="M32 40 Q34 62 42 76" fill="none" stroke="#c9ffe4" stroke-width="9" stroke-linecap="round"/>']


def cracked():
    s = [path(SHIELD, "#ff5a48", RIM), '<path d="M64 24 Q80 34 98 36 Q98 78 64 104 Z" fill="#c42f2a"/>']
    return s + [line([(70, 12), (54, 44), (78, 62), (56, 88), (64, 114)], INK, 13)]


def target():
    return [circle(64, 64, 52, "#e2352b", RIM), circle(64, 64, 36, "#fff6e6", 0), circle(64, 64, 20, "#e2352b", 0),
            circle(64, 64, 7, INK, 0)]


def bolt():
    """Somebody else has the remote control."""
    return [circle(64, 64, 52, "#123246", RIM), circle(64, 64, 45, "none", 6, "#39d5f0"),
            path("M76 18 L38 72 L62 72 L50 112 L92 54 L66 54 Z", "#7df3ff", 7)]


def chevrons():
    """Two arrowheads, one after the other."""
    head = "M{0} 22 L{1} 22 L{2} 64 L{1} 106 L{0} 106 L{3} 64 Z"
    return [path(head.format(x, x + 26, x + 56, x + 30), fill, RIM) for x, fill in [(10, "#8fe03a"), (56, "#c6ff5e")]]


def far():
    """A shot that goes over everything."""
    return ['<path d="M18 104 Q34 22 92 34" fill="none" stroke="#14171f" stroke-width="30" stroke-linecap="round"/>',
            path("M74 8 L120 46 L68 72 Z", "#ffb52e", RIM),
            '<path d="M18 104 Q34 22 86 36" fill="none" stroke="#ffb52e" stroke-width="12" stroke-linecap="round" '
            'stroke-dasharray="1 0"/>']


def basket():
    s = ['<path d="M28 62 Q64 -14 100 62" fill="none" stroke="#14171f" stroke-width="20"/>',
         '<path d="M28 62 Q64 -14 100 62" fill="none" stroke="#c98b4a" stroke-width="7"/>']
    s += [circle(x, y, 15, "#ff5a6e", 8) for x, y in [(42, 54), (86, 54), (64, 46)]]
    s.append(path("M14 60 L114 60 L100 112 L28 112 Z", "#e0a860", RIM))
    return s + [line([(30, 84), (98, 84)], "#8a5a28", 8)]


def clock():
    return [circle(64, 64, 52, "#dff7ff", RIM), line([(64, 64), (64, 32)], INK, 12), line([(64, 64), (88, 76)], "#1f9fd0", 12),
            circle(64, 64, 8, INK, 0)]


def eye():
    return [path("M6 64 Q64 4 122 64 Q64 124 6 64 Z", "#ffffff", RIM), circle(64, 64, 25, "#27c4a0", 7),
            circle(64, 64, 10, INK, 0), circle(73, 55, 6, "#ffffff", 0)]


# In the order of `signs::Sign` (cc_client/src/renderer/signs.rs).
SIGNS = [target, bolt, zed, mute, snail, broken, cracked, lambda: sword("#ffb03a", "#fff0c0", "#d9602a"), shield,
         chevrons, far, basket, clock, eye]


def signs():
    """One strip, every sign with 8 pixels of nothing around it."""
    return [f'<g transform="translate({144 * i + 8} 8)">' + "".join(draw()) + "</g>" for i, draw in enumerate(SIGNS)]


def wave():
    """A piece of a ring that runs to the right. White, the game gives the colour."""
    s = []
    for r, width, shine in [(104, 26, 1.0), (72, 15, 0.7), (48, 9, 0.45)]:
        x, y = r * math.cos(math.radians(58)), r * math.sin(math.radians(58))
        d = f"M{110 + x:.1f} {128 - y:.1f} A{r} {r} 0 0 1 {110 + x:.1f} {128 + y:.1f}"
        s.append(f'<path d="{d}" fill="none" stroke="#fff" stroke-width="{width}" stroke-opacity="{shine}" '
                 'stroke-linecap="round"/>')
    return s


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for name, parts in {"fur": tuft(1, "#c9803f", "#8a4f26", "#eab774", fish_bone()),
                        "fur_2": tuft(7, "#8d8177", "#564c47", "#bdb0a2", button()),
                        "melon": melon(), "splat": splat(), "bomb": bomb(), "wave": wave(),
                        "signs": signs()}.items():
        wide, high = (144 * len(SIGNS), 144) if name == "signs" else (256, 256)
        svg = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {wide} {high}" width="{wide}" height="{high}">'
               + "".join(parts) + "</svg>")
        png = OUT / f"{name}.png"
        subprocess.run(["rsvg-convert", "-o", png, "/dev/stdin"], input=svg.encode(), check=True)
        print(png.relative_to(OUT.parent.parent.parent))


if __name__ == "__main__":
    main()

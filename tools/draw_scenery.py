#!/usr/bin/env python3
"""Draw the things a mission puts on its map: the dead server rack of the
prologue, the taser rod beside it, the pillar on the Seekers' border.

    python3 tools/draw_scenery.py     # writes assets/sprites/scenery/*.png

Needs rsvg-convert. Thick dark outline and flat shades, lit from the top left,
as the buildings are.
"""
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


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for name, parts in {"dead_rack": rack(), "taser_rod": rod(), "border_pillar": pillar()}.items():
        svg = ('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 256 256" width="256" height="256">'
               + "".join(parts) + "</svg>")
        png = OUT / f"{name}.png"
        subprocess.run(["rsvg-convert", "-o", png, "/dev/stdin"], input=svg.encode(), check=True)
        print(png.relative_to(OUT.parent.parent.parent))


if __name__ == "__main__":
    main()

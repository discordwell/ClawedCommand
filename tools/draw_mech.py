#!/usr/bin/env python3
"""Draw King Ringtail's mech: six machines that should never have been combined,
one from every side, held together by genius and denial.

    python3 tools/draw_mech.py     # writes assets/sprites/heroes/ringtail_mech_*.png

and the mech in its pieces to assets/puppets/cast/, for crates/cc_puppet.

Needs rsvg-convert and Pillow. It looks down and to the right, as all units do.
"""
import io
import pathlib
import subprocess

from PIL import Image

from draw_junkyard import shade
from draw_scenery import INK, line, poly

ASSETS = pathlib.Path(__file__).resolve().parent.parent / "assets"
OUT = ASSETS / "sprites/heroes"
STEEL, CAT, BADGER, CROW, MOUSE, FROG = "#8a94a3", "#e07b39", "#b08a3c", "#6a4fa0", "#a9794f", "#4f9a63"


def thick(points, color, width):
    return line(points, INK, width + 9) + line(points, color, width)


def joint(x, y, r, color=STEEL):
    return f'<circle cx="{x}" cy="{y}" r="{r}" fill="{color}" stroke="{INK}" stroke-width="5"/>'


def leg(x, y, lift, color):
    """A leg from the hip, and a flat foot."""
    knee, foot = (x + 12, y + 30 - lift * 0.4), (x + 4, y + 64 - lift)
    return (thick([(x, y), knee, foot], color, 17) + joint(*knee, 9)
            + poly([(foot[0] - 20, foot[1]), (foot[0] + 22, foot[1] - 4), (foot[0] + 32, foot[1] + 12), (foot[0] - 20, foot[1] + 16)], shade(color, 0.8)))


def raccoon(x, y):
    """Who sits in it."""
    return "".join([
        poly([(x - 26, y - 14), (x - 22, y - 36), (x - 6, y - 24)], "#5d5750", 4), poly([(x + 26, y - 14), (x + 24, y - 36), (x + 6, y - 24)], "#5d5750", 4),
        f'<ellipse cx="{x}" cy="{y}" rx="29" ry="24" fill="#a39a8e" stroke="{INK}" stroke-width="5"/>',
        f'<path d="M{x - 27} {y - 4} Q{x - 12} {y - 14} {x} {y - 3} Q{x + 12} {y - 14} {x + 27} {y - 4} Q{x + 18} {y + 14} {x + 5} {y + 4} L{x - 5} {y + 4} Q{x - 18} {y + 14} {x - 27} {y - 4}Z" fill="#2c2926"/>',
        f'<circle cx="{x - 11}" cy="{y}" r="5" fill="#ffd95a"/><circle cx="{x + 13}" cy="{y}" r="5" fill="#ffd95a"/>',
        f'<ellipse cx="{x + 2}" cy="{y + 11}" rx="10" ry="7" fill="#e9e2d6"/><circle cx="{x + 3}" cy="{y + 7}" r="4" fill="{INK}"/>'])


SHADOW = '<ellipse cx="128" cy="226" rx="76" ry="20" fill="#000" fill-opacity="0.28"/>'


def parts(step=0.0, arm=0.0):
    """Its pieces, back to front. `step` -1..1 swings the legs, `arm` 0..1 drives
    the drill forward."""
    bob = abs(step) * 5

    def up(*shapes):
        return f'<g transform="translate(0 {-bob})">' + "".join(shapes) + "</g>"

    far_leg = leg(96, 152 - bob, max(0, step) * 20, MOUSE)
    # A crow's antenna, and smoke stacks on its back.
    antenna = up(thick([(84, 84), (62, 22)], CROW, 6) + poly([(62, 22), (36, 30), (54, 50)], CROW, 4) + poly([(70, 48), (42, 62), (66, 72)], shade(CROW, 1.3), 4))
    s = []
    for x in (100, 118):
        s.append(poly([(x, 30), (x + 14, 30), (x + 14, 74), (x, 74)], "#5b6470", 5))
    # The cats' gauntlet, behind.
    gauntlet = up(thick([(82, 104), (48, 126), (40, 152)], CAT, 16) + joint(48, 126, 10), poly([(18, 150), (58, 146), (64, 176), (44, 190), (18, 180)], CAT) + line([(28, 182), (30, 164)], INK, 4) + line([(42, 186), (43, 166)], INK, 4))
    # The hull: plates of everybody's.
    s.append(poly([(78, 74), (158, 62), (184, 92), (180, 152), (134, 172), (82, 158)], STEEL, 6))
    s.append(poly([(78, 74), (110, 69), (112, 166), (82, 158)], shade(CAT, 0.9), 4))
    s.append(poly([(150, 118), (182, 110), (180, 152), (150, 166)], BADGER, 4))
    s.append(poly([(112, 128), (150, 120), (150, 166), (134, 172), (112, 166)], FROG, 4))
    for x, y in ((90, 84), (90, 148), (122, 138), (140, 156), (170, 122), (168, 146)):
        s.append(f'<circle cx="{x}" cy="{y}" r="3.4" fill="{INK}"/>')
    s.append(line([(100, 110), (126, 102)], "#cfd6dc", 11) + line([(146, 140), (170, 132)], "#cfd6dc", 10))
    # The cockpit, its glass pushed up.
    s.append(poly([(108, 72), (176, 62), (172, 104), (116, 114)], "#1f2630", 5))
    pilot = up(raccoon(143, 84))
    visor = up(f'<path d="M104 62 Q138 18 182 52" fill="none" stroke="{INK}" stroke-width="12" stroke-linecap="round"/><path d="M104 62 Q138 18 182 52" fill="none" stroke="#9fe6c0" stroke-width="5" stroke-linecap="round"/>')
    near_leg = leg(146, 158 - bob, max(0, -step) * 20, BADGER)
    # The badgers' drill, in front.
    dx, dy = arm * 20, arm * 12 - bob
    drill = [thick([(176, 108 - bob), (198 + dx * 0.5, 130 + dy), (206 + dx, 142 + dy)], STEEL, 17) + joint(198 + dx * 0.5, 130 + dy, 10)]
    tip = (244 + dx * 0.55, 186 + dy)
    drill.append(poly([(194 + dx, 148 + dy), (222 + dx, 132 + dy), tip], "#c3ccd6"))
    for t in (0.3, 0.58):
        a = (194 + dx + (tip[0] - 194 - dx) * t, 148 + dy + (tip[1] - 148 - dy) * t)
        b = (222 + dx + (tip[0] - 222 - dx) * t, 132 + dy + (tip[1] - 132 - dy) * t)
        drill.append(line([a, b], INK, 4))
    return {"antenna": antenna, "gauntlet": gauntlet, "far_leg": far_leg, "hull": up(*s), "pilot": pilot, "visor": visor, "near_leg": near_leg, "drill": "".join(drill)}


def mech(step=0.0, arm=0.0):
    p = parts(step, arm)
    return [SHADOW, *p.values()]


def picture(shapes):
    svg = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 272 256" width="272" height="256">' + "".join(shapes) + "</svg>"
    png = subprocess.run(["rsvg-convert", "/dev/stdin"], input=svg.encode(), check=True, capture_output=True).stdout
    frame = Image.new("RGBA", (256, 256))
    frame.alpha_composite(Image.open(io.BytesIO(png)).convert("RGBA").resize((248, 233), Image.LANCZOS), (4, 20))
    return frame.resize((128, 128), Image.LANCZOS)


def sheet(frames):
    out = Image.new("RGBA", (128 * len(frames), 128))
    for i, f in enumerate(frames):
        out.alpha_composite(f, (128 * i, 0))
    return out


def pieces():
    """One column a piece, the hull last; a second row for rims, which it has none of."""
    p = parts()
    p["hull"] = p.pop("hull") + p.pop("visor")
    out = Image.new("RGBA", (128 * len(p), 256))
    out.paste(sheet([picture([shape]) for shape in p.values()]), (0, 0))
    return out


if __name__ == "__main__":
    picture(mech()).save(OUT / "ringtail_mech_idle.png")
    pieces().save(ASSETS / "puppets/cast/ringtail_mech.png", optimize=True)

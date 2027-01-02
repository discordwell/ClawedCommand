#!/usr/bin/env python3
"""Draw the parcel that falls in the middle of a skirmish: a cardboard box seen
at the angle of the map, with tape, a paw for a stamp and a corner that took it
badly.

    python3 tools/draw_parcel.py     # writes assets/sprites/resources/parcel.png

Needs rsvg-convert.
"""
import pathlib
import subprocess

OUT = pathlib.Path(__file__).resolve().parent.parent / "assets/sprites/resources/parcel.png"
INK = "#15120f"
EDGE = f'stroke="{INK}" stroke-width="5" stroke-linejoin="round" stroke-linecap="round"'

PAW = "".join(
    f'<ellipse cx="{x}" cy="{y}" rx="3.4" ry="4.4"/>' for x, y in ((-10, -5), (-3.6, -10.5), (3.6, -10.5), (10, -5)))

BODY = f"""
<ellipse cx="66" cy="99" rx="52" ry="20" fill="#000" opacity="0.28"/>
<path d="M12 44 L62 68 L62 114 L12 89 Z" fill="#b57a40" {EDGE}/>
<path d="M62 68 L114 42 L114 84 Q108 84 106 91 L62 114 Z" fill="#8f5c2c" {EDGE}/>
<path d="M12 44 L64 20 L114 42 L62 68 Z" fill="#dca565" {EDGE}/>
<path d="M33 34.5 L84 57 L94 52 L43 29.5 Z" fill="#f3dfae"/>
<path d="M84 57 L94 52 L94 69 L89 66 L84 73 Z" fill="#e2c98c"/>
<path d="M17 49 L57 68.5" stroke="#d99f62" stroke-width="3" stroke-linecap="round"/>
<path d="M88 24 L108 33 L100 40 L79 30 Z" fill="#c48a4d" {EDGE}/>
<g transform="translate(37 84) skewY(25)" fill="#5b3512">{PAW}<path d="M0 -4 Q10 1 7.5 7.5 Q4 11 0 8 Q-4 11 -7.5 7.5 Q-10 1 0 -4 Z"/></g>
<path d="M12 44 L62 68 L62 114 L12 89 Z M62 68 L114 42" fill="none" {EDGE}/>
"""

if __name__ == "__main__":
    svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128">{BODY}</svg>'
    subprocess.run(["rsvg-convert", "-w", "128", "-h", "128", "-o", OUT], input=svg.encode(), check=True)

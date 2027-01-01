#!/usr/bin/env python3
"""Draw the small pictures of the bar that says what the player owns: food,
GPUs, NFTs, room for units, and the raccoons' scrap.

    python3 tools/draw_purse.py     # writes assets/sprites/ui/*.png

Needs rsvg-convert. Drawn on 64, shown at 18 to 20.
"""
import pathlib
import subprocess

OUT = pathlib.Path(__file__).resolve().parent.parent / "assets/sprites/ui"
INK = "#10131a"
EDGE = f'stroke="{INK}" stroke-width="4" stroke-linejoin="round" stroke-linecap="round"'

FOOD = f"""
<path d="M6 32 L20 20 Q26 32 20 44 Z" fill="#5fb7d6" {EDGE}/>
<path d="M16 32 Q32 8 58 32 Q32 56 16 32 Z" fill="#8fdcf2" {EDGE}/>
<path d="M30 21 Q36 32 30 43" fill="none" stroke="#4a9dbd" stroke-width="4"/>
<circle cx="46" cy="29" r="3.6" fill="{INK}"/>"""

PINS = "".join(
    f'<rect x="{x}" y="6" width="5" height="52" fill="#d9b64a"/>'
    f'<rect x="6" y="{x}" width="52" height="5" fill="#d9b64a"/>' for x in (19, 30, 41))
GPU = f"""{PINS}
<rect x="13" y="13" width="38" height="38" rx="5" fill="#2f8f63" {EDGE}/>
<rect x="23" y="23" width="18" height="18" rx="3" fill="#9df0c3" stroke="{INK}" stroke-width="3"/>"""

NFT = f"""
<path d="M32 5 L56 19 L56 45 L32 59 L8 45 L8 19 Z" fill="#a77be8" {EDGE}/>
<path d="M32 5 L56 19 L32 32 L8 19 Z" fill="#cfb0ff" stroke="{INK}" stroke-width="3" stroke-linejoin="round"/>
<path d="M32 32 L32 58" stroke="{INK}" stroke-width="3"/>"""

PAW = "".join(
    f'<ellipse cx="{x}" cy="{y}" rx="6.5" ry="8.5" fill="#f4d9a8" {EDGE}/>'
    for x, y in ((12, 29), (25, 16), (40, 16), (53, 29)))
SUPPLY = f"""{PAW}
<path d="M32 29 Q50 36 47 50 Q42 60 32 53 Q22 60 17 50 Q14 36 32 29 Z" fill="#f4d9a8" {EDGE}/>"""

# What the raccoons have instead of food: a nut and a bent pipe.
SCRAP = f"""
<path d="M12 54 L34 32 Q40 26 50 30" fill="none" stroke="{INK}" stroke-width="17" stroke-linecap="round" stroke-linejoin="round"/>
<path d="M12 54 L34 32 Q40 26 50 30" fill="none" stroke="#c9703a" stroke-width="9" stroke-linecap="round" stroke-linejoin="round"/>
<path d="M25 6 L40 14 L40 31 L25 39 L10 31 L10 14 Z" fill="#c3ccd6" {EDGE}/>
<path d="M25 6 L40 14 L25 22 L10 14 Z" fill="#e6ecf2"/>
<circle cx="25" cy="23" r="7" fill="#4b5668" stroke="{INK}" stroke-width="3.5"/>"""

if __name__ == "__main__":
    OUT.mkdir(parents=True, exist_ok=True)
    for name, body in {"food": FOOD, "gpu": GPU, "nft": NFT, "supply": SUPPLY, "scrap": SCRAP}.items():
        svg = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">{body}</svg>'
        subprocess.run(["rsvg-convert", "-w", "64", "-h", "64", "-o", OUT / f"{name}.png"],
                       input=svg.encode(), check=True)

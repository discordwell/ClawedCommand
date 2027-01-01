#!/usr/bin/env python3
"""Jinx: the Magpike's own large picture in Jinx's colours, with goggles, a
scarf and the stolen chip in the beak. Writes the portrait and the sprites; in
the walk sheet the wings are out, because Jinx flies.

    python3 tools/draw_jinx.py

Needs rsvg-convert, pngquant, Pillow and numpy.
"""
import io
import subprocess
import sys
from pathlib import Path

import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
sys.path.insert(0, str(ROOT / "tools"))
from cast.rig import INK, save, sheet  # noqa: E402

RAW = ROOT / "tools/asset_pipeline/raw/units/magpike_raw.png"
# The square around head and breast in the 1024-pixel original.
HEAD = (462, 272, 862, 672)


def svg(parts, size=1024):
    text = f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1024 1024" width="{size}" height="{size}">{"".join(parts)}</svg>'
    png = subprocess.run(["rsvg-convert", "/dev/stdin"], input=text.encode(), check=True, capture_output=True).stdout
    return Image.open(io.BytesIO(png)).convert("RGBA")


def shape(d, fill, width=11):
    return f'<path d="{d}" fill="{fill}" stroke="{INK}" stroke-width="{width}" stroke-linejoin="round" stroke-linecap="round"/>'


def recoloured():
    """Dark feathers shimmer from violet to green, blue ones turn pink; the
    jewels in the beak go."""
    img = np.asarray(Image.open(RAW).convert("RGBA")).astype(float)
    rgb, alpha = img[..., :3], img[..., 3]
    light = rgb.mean(-1)
    spread = rgb.max(-1) - rgb.min(-1)
    h, w = light.shape
    y, x = np.mgrid[0:h, 0:w]
    shimmer = (0.5 + 0.5 * np.sin(x / 74 + y / 52))[..., None]
    violet, green = np.array([150, 84, 236.0]), np.array([40, 190, 170.0])
    dye = violet * (1 - shimmer) + green * shimmer
    feathers = (light > 34) & (light < 128) & (spread < 62)
    lifted = np.clip(light * 1.25 + 22, 0, 255)[..., None] / 150 * dye
    rgb = np.where(feathers[..., None], lifted * 0.72 + rgb * 0.28, rgb)
    blue = (spread >= 62) & (img[..., 2] > img[..., 0] + 40) & (x < 560)
    rgb = np.where(blue[..., None], np.stack([img[..., 2], img[..., 0] * 0.9 + 30, img[..., 1] * 0.7 + 90], -1), rgb)
    # The jewels hang over nothing but air.
    alpha = np.where((y > 456) & (y < 640) & (x > 706 - np.clip(y - 530, 0, 400) * 0.6), 0, alpha)
    return Image.fromarray(np.dstack([np.clip(rgb, 0, 255), alpha]).astype("uint8"), "RGBA")


def dressed(bird):
    """Goggles on the brow, a scarf, and the chip over the old jewels."""
    bird = bird.copy()
    bird.alpha_composite(svg([
        # the throat where the jewels were
        '<path d="M640 448 L704 450 Q716 500 690 560 L630 560 Z" fill="#4b2f86"/>'
        f'<path d="M700 450 Q718 500 690 560" fill="none" stroke="{INK}" stroke-width="13" stroke-linecap="round"/>',
        '<path d="M652 470 L690 466 L664 500 L686 504 L648 540 Z" fill="#7a4fd0"/>',
        # scarf with an end that blows back
        shape("M566 516 Q500 548 446 614 Q494 614 516 644 Q560 592 616 566 Z", "#d23a2e"),
        shape("M560 500 Q612 560 706 534 L708 582 Q620 622 548 544 Z", "#ef5340"),
        # a yellow eye
        '<ellipse cx="649" cy="414" rx="17" ry="18" fill="#ffd23a"/><circle cx="655" cy="412" r="9" fill="#14171f"/><circle cx="659" cy="407" r="4" fill="#fff"/>',
        # strap and two lenses, pushed up on the brow
        shape("M530 392 Q556 330 622 318 L652 322 L648 350 Q580 352 552 404 Z", "#7a5230", 8),
        f'<ellipse cx="722" cy="356" rx="25" ry="29" fill="#a9711f" stroke="{INK}" stroke-width="9"/>',
        '<ellipse cx="725" cy="355" rx="13" ry="17" fill="#7ff0ff"/>',
        f'<ellipse cx="670" cy="338" rx="35" ry="33" fill="#d2952f" stroke="{INK}" stroke-width="10"/>',
        '<ellipse cx="672" cy="337" rx="21" ry="20" fill="#7ff0ff"/><path d="M660 334 Q664 322 678 322" stroke="#fff" stroke-width="7" fill="none" stroke-linecap="round"/>',
        # the chip on its wire, under the tip of the beak
        f'<path d="M776 448 Q786 462 780 482" stroke="{INK}" stroke-width="15" fill="none" stroke-linecap="round"/><path d="M776 448 Q786 462 780 482" stroke="#e8c04a" stroke-width="6" fill="none"/>',
        '<circle cx="782" cy="524" r="70" fill="#54ffd0" fill-opacity="0.22"/>',
        f'<g transform="rotate(12 782 524)">'
        + "".join(f'<path d="M730 {y} h104" stroke="{INK}" stroke-width="17"/><path d="M730 {y} h104" stroke="#e8c04a" stroke-width="8"/>' for y in (500, 524, 548))
        + f'<rect x="741" y="482" width="82" height="84" rx="10" fill="#123f46" stroke="{INK}" stroke-width="10"/>'
        '<rect x="758" y="500" width="48" height="48" rx="5" fill="#6dffd6"/><rect x="770" y="512" width="24" height="24" fill="#e9fffa"/></g>',
    ]))
    return bird


def wing(angle, far=False):
    """An open wing, turned about the shoulder."""
    tones = ("#57308f", "#3f2170") if far else ("#8d55e8", "#c9f5ee")
    d = "M0 0 Q-60 -150 -250 -262 L-236 -214 L-300 -196 L-262 -160 L-306 -124 L-250 -102 L-276 -58 L-206 -46 L-206 -4 L-130 6 Q-60 40 0 0 Z"
    inner = "M-14 -14 Q-64 -108 -176 -176 L-176 -120 L-200 -86 L-150 -66 L-140 -28 Z"
    x, y = (470, 452) if far else (430, 470)
    return (f'<g transform="translate({x} {y}) rotate({angle}) scale({0.9 if far else 1.0})">'
            + shape(d, tones[0], 13) + shape(inner, tones[1], 6) + "</g>")


def small(img, tilt=0, up=0):
    """One frame of 128: the figure at the size the other heroes have."""
    img = img.rotate(tilt, Image.BICUBIC, center=(512, 560))
    frame = img.crop((60, 150, 960, 1050)).resize((128, 128), Image.LANCZOS)
    out = Image.new("RGBA", (128, 128))
    out.alpha_composite(frame.crop((0, up, 128, 128)))
    return out


def main():
    bird = dressed(recoloured())
    portrait = bird.crop(HEAD).resize((512, 512), Image.LANCZOS)
    portrait.save(ROOT / "assets/portraits/hero_jinx.png")
    heroes = ROOT / "assets/sprites/heroes"
    save(sheet([small(bird)]), heroes / "jinx_idle.png")
    frames = []
    for angle, tilt, up in ((30, 4, 0), (-18, 2, 3), (-74, 0, 5), (-18, 2, 3)):
        flying = svg([wing(angle + 14, far=True)])
        flying.alpha_composite(bird)
        flying.alpha_composite(svg([wing(angle)]))
        frames.append(small(flying, tilt, up))
    save(sheet(frames), heroes / "jinx_walk.png")


if __name__ == "__main__":
    main()

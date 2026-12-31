#!/usr/bin/env python3
"""Ironjaw's portrait: the head and shield of the Ironhide's own large picture,
turned to face like the other heroes. draw_cast.py
takes his head for the map from it.

    python3 tools/draw_ironjaw.py && python3 tools/draw_cast.py ironjaw
"""
from pathlib import Path

from PIL import Image, ImageChops, ImageDraw, ImageFilter

ROOT = Path(__file__).resolve().parent.parent
RAW = ROOT / "tools/asset_pipeline/raw/units/ironhide_raw.png"
LARGE = ROOT / "tools/asset_pipeline/originals/portraits/hero_ironjaw.png"
SMALL = ROOT / "assets/portraits/hero_ironjaw.png"
# The square around head, collar and shield in the 1024-pixel original.
CUT = (268, 262, 688, 682)
RED = (214, 52, 44)


def dyed(img, outline, colour):
    """Dye the grey metal inside an outline; ink and white fur stay."""
    mask = Image.new("L", img.size, 0)
    ImageDraw.Draw(mask).polygon([(x * 2, y * 2) for x, y in outline], fill=255)
    metal = img.convert("L").point(lambda v: 255 if v > 58 else 0).filter(ImageFilter.GaussianBlur(1.2))
    light = img.convert("L").point(lambda v: min(255, int(70 + v * 1.05)))
    dye = Image.merge("RGB", [light.point(lambda v, c=c: v * c // 255) for c in colour]).convert("RGBA")
    dye.putalpha(img.getchannel("A"))
    img.paste(dye, (0, 0), ImageChops.multiply(mask, metal))


def main():
    img = Image.open(RAW).convert("RGBA").crop(CUT)
    img = img.resize((1024, 1024), Image.LANCZOS).transpose(Image.FLIP_LEFT_RIGHT)
    # The oath: collar and shield boss in red, on the only badger who swore it.
    dyed(img, [(112, 300), (252, 330), (258, 402), (130, 368)], RED)
    dyed(img, [(430, 318), (486, 380), (438, 440), (374, 396)], RED)
    LARGE.parent.mkdir(parents=True, exist_ok=True)
    img.save(LARGE)
    img.resize((512, 512), Image.LANCZOS).save(SMALL)


if __name__ == "__main__":
    main()

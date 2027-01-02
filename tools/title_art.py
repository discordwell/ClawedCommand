#!/usr/bin/env python3
"""Make what the page shows before the game is there.

    python3 tools/title_art.py

Writes site/play/kelpie.webp from her portrait and site/play/title.woff2, the
letters of the title and of the page's dialog (claude.js) out of the game's own
font. Needs Pillow, fonttools and brotli.
"""

from pathlib import Path

from fontTools import subset
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
PAGE = ROOT / "site/play"
LETTERS = "".join(map(chr, range(0x20, 0x7F)))


def main() -> None:
    portrait = Image.open(ROOT / "assets/title/kelpie.png").convert("RGBA")
    portrait.save(PAGE / "kelpie.webp", quality=84, alpha_quality=90, method=6)

    options = subset.Options(flavor="woff2", hinting=False, layout_features=[])
    font = subset.load_font(str(ROOT / "assets/fonts/FiraMono-Medium.ttf"), options)
    letters = subset.Subsetter(options)
    letters.populate(text=LETTERS)
    letters.subset(font)
    subset.save_font(font, str(PAGE / "title.woff2"), options)

    for name in ("kelpie.webp", "title.woff2"):
        print(name, (PAGE / name).stat().st_size)


if __name__ == "__main__":
    main()

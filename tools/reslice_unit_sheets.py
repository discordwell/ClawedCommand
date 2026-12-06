#!/usr/bin/env python3
"""Re-slice unit walk/attack sprite sheets so each 128 px frame holds one whole unit.

The client cuts `assets/sprites/units/{slug}_{walk,attack}.png` (512x128) into four 128x128
frames (crates/cc_client/src/renderer/anim_assets.rs). Many generated sheets were not laid out
on that grid: figures straddle frame edges, partial figures hang off the sheet ends, and some
figures are wider than a frame. This tool finds the figures in each sheet and repacks them,
one per frame, centered and standing on the same baseline as the unit's idle sprite.

Sheets whose art cannot be fixed by repacking (dither ghosts, two rows, the wrong creature)
are listed in reslice_unit_sheets.json as "reject" and deleted; the client then shows the
unit's idle sprite for that state. The same file can pin which figures make the frames.

Usage:
    python3 tools/reslice_unit_sheets.py              # rewrite sheets in place
    python3 tools/reslice_unit_sheets.py --dry-run --contact out.png
Sheets it writes carry a PNG text marker and are skipped on later runs, so running it again
changes nothing; the frame picks in the JSON refer to the original, unmarked layout.
"""
import argparse
import glob
import json
import os
import sys

import numpy as np
from PIL import Image, ImageDraw
from PIL.PngImagePlugin import PngInfo
from scipy import ndimage

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
UNITS = os.path.join(ROOT, "assets", "sprites", "units")
OVERRIDES = os.path.join(os.path.dirname(os.path.abspath(__file__)), "reslice_unit_sheets.json")

FRAME = 128
FRAMES = 4
SOLID_ALPHA = 96        # pixels at least this opaque define a figure's shape
MAJOR_FRACTION = 0.12   # a component this big (vs the largest) is a figure, not a fleck
ATTACH_REACH = 24       # px: flecks this close to a figure belong to it
MAX_FIG = FRAME - 6     # widest/tallest figure that fits a frame with a margin
MARKER = "cc-resliced"   # PNG text key written on output; marked sheets are skipped
FLAT_TOP = 0.5          # top row this full (vs figure width) means the art was cropped


def components(alpha):
    """Label 8-connected solid regions. Returns (labels, list of (label, area, x0, x1, y0, y1))."""
    labels, n = ndimage.label(alpha >= SOLID_ALPHA, structure=np.ones((3, 3)))
    out = []
    for i, sl in enumerate(ndimage.find_objects(labels), start=1):
        if sl is None:
            continue
        area = int((labels[sl] == i).sum())
        out.append((i, area, sl[1].start, sl[1].stop, sl[0].start, sl[0].stop))
    return labels, out


def split_wide(mask, x0, x1, pieces):
    """Split columns [x0, x1) into `pieces` spans at the emptiest columns near even cuts."""
    cols = mask[:, x0:x1].sum(axis=0)
    width = x1 - x0
    cuts = [x0]
    for k in range(1, pieces):
        target = width * k // pieces
        lo, hi = max(1, target - width // (2 * pieces)), min(width - 1, target + width // (2 * pieces))
        best = lo + int(np.argmin(cols[lo:hi]))
        cuts.append(x0 + best)
    cuts.append(x1)
    return list(zip(cuts[:-1], cuts[1:]))


def find_figures(rgba):
    """Return figures as boolean masks (same shape as the sheet), left to right."""
    alpha = rgba[:, :, 3]
    labels, comps = components(alpha)
    if not comps:
        return []
    largest = max(c[1] for c in comps)
    majors = [c for c in comps if c[1] >= MAJOR_FRACTION * largest]
    minors = [c for c in comps if c[1] < MAJOR_FRACTION * largest]

    # A major component much wider than a frame is several figures touching: split it.
    spans = []  # (x0, x1, mask)
    for lab, _, x0, x1, _, _ in majors:
        m = labels == lab
        pieces = max(1, round((x1 - x0) / (FRAME * 1.05)))
        if x1 - x0 > FRAME * 1.4 and pieces > 1:
            for a, b in split_wide(m, x0, x1, pieces):
                sub = np.zeros_like(m)
                sub[:, a:b] = m[:, a:b]
                spans.append([a, b, sub])
        else:
            spans.append([x0, x1, m])
    spans.sort(key=lambda s: s[0])

    # A piece that sits mostly within another figure's columns and beside it, not above or
    # below it (a held weapon, a ring of sound), is part of that figure. Pieces stacked
    # under one another are separate figures: a two-row sheet stays two rows.
    def rows(mask):
        ys = np.nonzero(mask.any(axis=1))[0]
        return ys.min(), ys.max() + 1

    merged = []
    for s in sorted(spans, key=lambda s: s[0] - s[1]):  # widest first
        for m in merged:
            overlap = min(m[1], s[1]) - max(m[0], s[0])
            (my0, my1), (sy0, sy1) = rows(m[2]), rows(s[2])
            beside = min(my1, sy1) - max(my0, sy0) >= 0.5 * (sy1 - sy0)
            if overlap >= 0.7 * (s[1] - s[0]) and beside:
                m[2] = m[2] | s[2]
                m[0], m[1] = min(m[0], s[0]), max(m[1], s[1])
                break
        else:
            merged.append(s)
    spans = sorted(merged, key=lambda s: s[0])

    # Attach flecks (sparks, tails, dust) to the nearest figure within reach.
    for lab, _, x0, x1, _, _ in minors:
        cx = (x0 + x1) / 2
        best, dist = None, None
        for s in spans:
            d = 0 if s[0] <= cx <= s[1] else min(abs(cx - s[0]), abs(cx - s[1]))
            if dist is None or d < dist:
                best, dist = s, d
        if best is not None and dist <= ATTACH_REACH:
            best[2] = best[2] | (labels == lab)
            best[0], best[1] = min(best[0], x0), max(best[1], x1)
    return [s[2] for s in spans]


def bbox(mask):
    ys, xs = np.nonzero(mask)
    return xs.min(), xs.max() + 1, ys.min(), ys.max() + 1


def whole_figures(figs, width):
    """Drop figures cut off by the sheet's left or right end."""
    if not figs:
        return []
    widths = [bbox(f)[1] - bbox(f)[0] for f in figs]
    typical = float(np.median(widths))
    keep = []
    for f, w in zip(figs, widths):
        x0, x1, _, _ = bbox(f)
        at_end = x0 <= 1 or x1 >= width - 1
        if at_end and w < 0.8 * typical:
            continue
        keep.append(f)
    return keep


def idle_baseline(slug):
    """Bottom row of the idle sprite's art, so walk/attack frames stand where idle stands."""
    path = os.path.join(UNITS, f"{slug}_idle.png")
    if not os.path.exists(path):
        return FRAME - 8
    a = np.asarray(Image.open(path).convert("RGBA"))[:, :, 3]
    rows = np.nonzero((a >= SOLID_ALPHA).any(axis=1))[0]
    return int(rows.max()) + 1 if len(rows) else FRAME - 8


def plan(name, rgba, override):
    """Decide how to rebuild one sheet. Returns (frames as list of masks or None, note)."""
    if override.get("action") == "reject":
        return None, "reject: " + override.get("reason", "")
    figs = whole_figures(find_figures(rgba), rgba.shape[1])
    if "frames" in override:
        order = override["frames"]
    elif len(figs) >= FRAMES:
        order = list(range(FRAMES)) if len(figs) == FRAMES else None
    elif len(figs) == 3:
        order = [0, 1, 2, 1]
    elif len(figs) == 2:
        order = [0, 1, 0, 1]
    else:
        order = None
    if order is None:
        return None, f"reject: found {len(figs)} whole figures"
    frames = [figs[i] for i in order]
    if sum(cut_off_at_top(f) for f in frames) >= 2:
        return None, "reject: art cut off at the top"
    return frames, f"{len(figs)} figures -> frames {order}"


def cut_off_at_top(mask):
    """True when the figure's top edge is a straight line: the source cropped its head."""
    x0, x1, y0, _ = bbox(mask)
    return mask[y0].sum() > FLAT_TOP * (x1 - x0)


def compose(rgba, frames, baseline):
    """Pack each figure into its own frame at one shared scale.

    The scale fits the typical figure, not the widest: a frame whose breath or beam reaches
    past the frame edge keeps the creature at full size and the effect is clipped. Each
    figure is centered on its mass (the creature, not the effect) and stands on `baseline`.
    """
    boxes = [bbox(m) for m in frames]
    typical_w = float(np.median([b[1] - b[0] for b in boxes]))
    tallest = max(b[3] - b[2] for b in boxes)
    scale = min(1.0, MAX_FIG / typical_w, MAX_FIG / tallest)
    out = Image.new("RGBA", (FRAME * FRAMES, FRAME), (0, 0, 0, 0))
    for i, (m, (x0, x1, y0, y1)) in enumerate(zip(frames, boxes)):
        cut = rgba[y0:y1, x0:x1].copy()
        cut[~m[y0:y1, x0:x1]] = 0  # keep only this figure's pixels
        img = Image.fromarray(cut, "RGBA")
        if scale < 1.0:
            img = img.resize((max(1, round(img.width * scale)), max(1, round(img.height * scale))),
                             Image.LANCZOS)
        cols = (np.asarray(img)[:, :, 3] >= SOLID_ALPHA).sum(axis=0).astype(float)
        center = float((cols * np.arange(len(cols))).sum() / cols.sum()) if cols.sum() else img.width / 2
        bottom = min(baseline, FRAME - 1)
        top = max(1, bottom - img.height)
        cell = Image.new("RGBA", (FRAME, FRAME), (0, 0, 0, 0))
        # alpha_composite needs a non-negative destination; paste via a clipped source box.
        dx = round(FRAME / 2 - center)
        sx0, dx0 = (max(0, -dx), max(0, dx))
        sx1 = min(img.width, FRAME - dx)
        sy1 = min(img.height, FRAME - top)
        if sx1 > sx0 and sy1 > 0:
            cell.alpha_composite(img.crop((sx0, 0, sx1, sy1)), (dx0, top))
        # Clear the frame's edge columns, so nothing in one frame touches the next.
        pixels = np.asarray(cell).copy()
        pixels[:, [0, FRAME - 1], 3] = 0
        out.alpha_composite(Image.fromarray(pixels, "RGBA"), (i * FRAME, 0))
    return out


def figure_masks_with_soft_edges(rgba, frames):
    """Grow each solid mask by 2 px so antialiased edges travel with the figure."""
    grown = []
    for m in frames:
        g = ndimage.binary_dilation(m, iterations=2) & (rgba[:, :, 3] > 0)
        grown.append(g)
    return grown


def contact_sheet(rows, out_path):
    """rows: list of (label, before Image, after Image or None)."""
    h = 146
    sheet = Image.new("RGB", (512 * 2 + 30, h * len(rows)), (20, 20, 20))
    d = ImageDraw.Draw(sheet)
    for r, (label, before, after) in enumerate(rows):
        y = r * h
        d.text((4, y + 2), f"{label}   before | after", fill=(255, 255, 255))
        for c, img in enumerate((before, after)):
            tile = Image.new("RGBA", (512, 128), (60, 70, 60, 255))
            td = ImageDraw.Draw(tile)
            for ty in range(0, 128, 16):
                for tx in range(0, 512, 16):
                    if (tx // 16 + ty // 16) % 2:
                        td.rectangle([tx, ty, tx + 15, ty + 15], fill=(80, 92, 80, 255))
            if img is not None:
                tile.alpha_composite(img)
            else:
                td.text((200, 56), "REJECTED: idle sprite used", fill=(255, 120, 120, 255))
            td = ImageDraw.Draw(tile)
            for x in (0, 127, 128, 255, 256, 383, 384, 511):
                td.line([(x, 0), (x, 127)], fill=(255, 0, 0, 255))
            sheet.paste(tile.convert("RGB"), (c * (512 + 30), y + 16))
    sheet.save(out_path)


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--dry-run", action="store_true", help="report and preview, write nothing")
    ap.add_argument("--contact", help="write a before/after contact sheet (or a prefix, 10 rows per page)")
    ap.add_argument("--only", help="comma-separated sheet names, e.g. chonk_walk,bandit_attack")
    ap.add_argument("--force", action="store_true",
                    help="also process sheets this tool already wrote (only on freshly restored art)")
    args = ap.parse_args()

    overrides = json.load(open(OVERRIDES)) if os.path.exists(OVERRIDES) else {}
    paths = sorted(glob.glob(os.path.join(UNITS, "*_walk.png")) + glob.glob(os.path.join(UNITS, "*_attack.png")))
    only = set(args.only.split(",")) if args.only else None
    rows = []
    for path in paths:
        name = os.path.basename(path)[:-4]
        if only and name not in only:
            continue
        slug = name.rsplit("_", 1)[0]
        source = Image.open(path)
        if source.text.get(MARKER) and not args.force:
            continue
        before = source.convert("RGBA")
        if before.size != (FRAME * FRAMES, FRAME):
            print(f"{name}: unexpected size {before.size}", file=sys.stderr)
            continue
        rgba = np.asarray(before).copy()
        frames, note = plan(name, rgba, overrides.get(name, {}))
        after = None
        if frames is not None:
            frames = figure_masks_with_soft_edges(rgba, frames)
            after = compose(rgba, frames, idle_baseline(slug))
        print(f"{name:30s} {note}")
        rows.append((f"{name}: {note}", before, after))
        if args.dry_run:
            continue
        if after is None:
            os.remove(path)
        else:
            info = PngInfo()
            info.add_text(MARKER, "1")
            after.save(path, optimize=True, pnginfo=info)

    if args.contact:
        if len(rows) <= 12:
            contact_sheet(rows, args.contact)
        else:
            base, ext = os.path.splitext(args.contact)
            for p in range(0, len(rows), 10):
                contact_sheet(rows[p:p + 10], f"{base}_{p // 10}{ext or '.png'}")


if __name__ == "__main__":
    main()

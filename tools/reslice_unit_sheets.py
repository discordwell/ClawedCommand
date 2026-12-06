#!/usr/bin/env python3
"""Re-slice unit walk/attack sprite sheets so each 128 px frame holds one whole unit.

The client cuts `assets/sprites/units/{slug}_{walk,attack}.png` (512x128) into four 128x128
frames (crates/cc_client/src/renderer/anim_assets.rs). Many generated sheets were not laid out
on that grid: figures straddle frame edges, partial figures hang off the sheet ends, and some
figures are wider than a frame. Worse, the pipeline that made them cropped many figures through
the body and sliced others down a side. This tool finds the figures in each sheet, drops the
cut ones and the cut-off slivers of their neighbours, and repacks the rest one per frame,
centered and standing on the same baseline as the unit's idle sprite.

A sheet is deleted when too few whole figures remain, when its finished frames still show a
fault a player would see (frame_faults, mirrored by the client's asset test), or when
reslice_unit_sheets.json lists it as "reject" (dither ghosts, the wrong creature). The client
then shows the unit's idle sprite for that state. The same file can pin which figures make
the frames.

Usage:
    python3 tools/reslice_unit_sheets.py              # rewrite sheets in place
    python3 tools/reslice_unit_sheets.py --dry-run --contact out.png
Sheets it writes carry a PNG text marker and are skipped on later runs, so running it again
changes nothing; the frame picks in the JSON refer to the original, unmarked layout. To redo
the sheets, restore the originals first (git checkout e1d2427 -- assets/sprites/units).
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
CLEAR_ALPHA = 32        # pixels below this opacity count as empty in front of an edge
EDGE_DEPTH = 3          # px of solid art behind an edge pixel, so outlines and poles don't count
CROP_EDGE = 40          # px: a straight top or bottom edge this long is a crop line
SLICE_EDGE = 18         # px: a straight side edge this long is a slice through the art
SLIVER_AREA = 0.15      # a piece smaller than this (vs the frame's largest) may be a sliver...
SLIVER_SIDE = 0.6       # ...when one straight side spans this much of its height...
SLIVER_MIN = 10         # ...and at least this many px
MIN_UNIT = 0.3          # a frame with less art than this (vs the fullest frame) shows no unit
FADE = 16               # px: art wider than the frame fades out over this much of the frame edge


def components(solid):
    """Label 8-connected regions. Returns (labels, list of (label, area, x0, x1, y0, y1))."""
    labels, n = ndimage.label(solid, structure=np.ones((3, 3)))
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
    labels, comps = components(alpha >= SOLID_ALPHA)
    clear = alpha < CLEAR_ALPHA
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

    # Attach flecks (sparks, tails, dust) to the nearest figure within reach. A fleck with
    # one straight side is a piece of a neighbouring figure the source cut off: drop it.
    for lab, _, x0, x1, _, _ in minors:
        if is_sliver(labels == lab, clear):
            continue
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
        cut = [i for i in sorted(set(order)) if figure_fault(figs[i], rgba)]
        if cut:
            return None, f"reject: picked figures {cut} are cut"
        return [figs[i] for i in order], f"{len(figs)} figures -> frames {order}"
    if len(figs) > FRAMES:
        # More figures than frames: two rows, or ghost copies around the unit.
        return None, f"reject: found {len(figs)} whole figures"
    faults = [figure_fault(f, rgba) for f in figs]
    keep = [f for f, fault in zip(figs, faults) if not fault]
    dropped = sorted(set(fault for fault in faults if fault))
    note = f"{len(figs)} figures" + (f", dropped {len(figs) - len(keep)} ({'; '.join(dropped)})" if dropped else "")
    # Too small to be the unit: a projectile or a puff left alone in its frame.
    if keep:
        biggest = max(f.sum() for f in keep)
        keep = [f for f in keep if f.sum() >= MIN_UNIT * biggest]
    order = {0: None, 1: None, 2: [0, 1, 0, 1], 3: [0, 1, 2, 1], 4: [0, 1, 2, 3]}.get(len(keep))
    if order is None:
        return None, f"reject: {len(keep)} whole figures ({note})"
    return [keep[i] for i in order], f"{note} -> frames {order}"


def _shift(a, dy, dx, fill):
    """`a` moved by (dy, dx); cells that move in from outside get `fill`."""
    out = np.full_like(a, fill)
    h, w = a.shape
    out[max(dy, 0):h + min(dy, 0), max(dx, 0):w + min(dx, 0)] = \
        a[max(-dy, 0):h + min(-dy, 0), max(-dx, 0):w + min(-dx, 0)]
    return out


def _longest_run(edge):
    """Longest run of True down any column."""
    best = cur = np.zeros(edge.shape[1], int)
    for row in edge:
        cur = (cur + 1) * row
        best = np.maximum(best, cur)
    return int(best.max(initial=0))


def side_edges(solid, clear, depth):
    """Longest straight edge of `solid` facing right and facing left, in px.

    An edge pixel is solid, has `depth` solid pixels behind it and a clear pixel in front.
    Drawn outlines curve and fade through soft alpha; a crop or a slice leaves a long
    straight hard edge."""
    runs = []
    for d in (1, -1):
        e = solid & _shift(clear, 0, -d, True)
        for k in range(1, depth):
            e &= _shift(solid, 0, d * k, False)
        runs.append(_longest_run(e))
    return runs


def straight_edges(solid, clear):
    """(longest straight side edge, longest straight top or bottom edge), in px."""
    return max(side_edges(solid, clear, EDGE_DEPTH)), max(side_edges(solid.T, clear.T, EDGE_DEPTH))


def is_sliver(piece, clear):
    """True for a piece with one straight hard side over most of its height: the edge of a
    neighbouring figure that the source sheet cut off."""
    ys = np.nonzero(piece.any(axis=1))[0]
    height = ys.max() + 1 - ys.min()
    return max(side_edges(piece, clear, 1)) >= max(SLIVER_MIN, SLIVER_SIDE * height)


def figure_fault(mask, rgba):
    """Why a source figure cannot be a frame (cropped or sliced), or None."""
    clear = rgba[:, :, 3] < CLEAR_ALPHA
    side, flat = straight_edges(mask & (rgba[:, :, 3] >= SOLID_ALPHA), clear)
    if flat >= CROP_EDGE:
        return "cropped"
    if side >= SLICE_EDGE:
        return "sliced"
    return None


def frame_faults(sheet):
    """What a player would see wrong in each frame of a finished 512x128 sheet.

    Mirrored by unit_sheet_frames_each_show_one_whole_unit in
    crates/cc_client/src/renderer/asset_checks.rs: keep the two in step."""
    alpha = np.asarray(sheet)[:, :, 3]
    frames = [alpha[:, i * FRAME:(i + 1) * FRAME] for i in range(FRAMES)]
    areas = [int((a >= SOLID_ALPHA).sum()) for a in frames]
    faults = []
    for i, a in enumerate(frames):
        solid, clear = a >= SOLID_ALPHA, a < CLEAR_ALPHA
        if (a[:, [0, FRAME - 1]] >= CLEAR_ALPHA).any():
            faults.append(f"frame {i}: art on the frame edge")
        side, flat = straight_edges(solid, clear)
        if flat >= CROP_EDGE:
            faults.append(f"frame {i}: cropped ({flat} px straight top or bottom)")
        if side >= SLICE_EDGE:
            faults.append(f"frame {i}: sliced ({side} px straight side)")
        labels, comps = components(solid)
        largest = max((c[1] for c in comps), default=0)
        for lab, area, *_ in comps:
            if area < SLIVER_AREA * largest and is_sliver(labels == lab, clear):
                faults.append(f"frame {i}: sliver of another figure")
                break
        if areas[i] < MIN_UNIT * max(areas):
            faults.append(f"frame {i}: no unit ({areas[i]} px of art vs {max(areas)})")
    return faults


def compose(rgba, frames, baseline):
    """Pack each figure into its own frame at one shared scale.

    The scale fits the typical figure, so the creature keeps its size from frame to frame.
    Each figure is centered on its mass (the creature, not its breath or beam) and stands on
    `baseline`. A figure that would hang over the frame edge is pushed back inside; one
    wider than the frame keeps the creature centered and fades the overhang out over the
    last FADE px, so no frame ends in a straight cut.
    """
    boxes = [bbox(m) for m in frames]
    typical_w = float(np.median([b[1] - b[0] for b in boxes]))
    tallest = max(b[3] - b[2] for b in boxes)
    scale = min(1.0, MAX_FIG / typical_w, MAX_FIG / tallest)
    out = Image.new("RGBA", (FRAME * FRAMES, FRAME), (0, 0, 0, 0))
    ramp = np.minimum(np.arange(FRAME, dtype=float), np.arange(FRAME, dtype=float)[::-1]) / FADE
    for i, (m, (x0, x1, y0, y1)) in enumerate(zip(frames, boxes)):
        cut = rgba[y0:y1, x0:x1].copy()
        cut[~m[y0:y1, x0:x1]] = 0  # keep only this figure's pixels
        img = Image.fromarray(cut, "RGBA")
        if scale < 1.0:
            img = img.resize((max(1, round(img.width * scale)), max(1, round(img.height * scale))),
                             Image.LANCZOS)
        cols = (np.asarray(img)[:, :, 3] >= SOLID_ALPHA).sum(axis=0).astype(float)
        center = float((cols * np.arange(len(cols))).sum() / cols.sum()) if cols.sum() else img.width / 2
        dx = round(FRAME / 2 - center)
        if img.width <= FRAME - 2:
            dx = min(max(dx, 1), FRAME - 1 - img.width)
        top = max(1, min(baseline, FRAME - 1) - img.height)
        wide = Image.new("RGBA", (FRAME + 2 * img.width, FRAME), (0, 0, 0, 0))
        wide.alpha_composite(img, (img.width + dx, top))
        cell = np.asarray(wide.crop((img.width, 0, img.width + FRAME, FRAME))).copy()
        if dx < 1 or dx + img.width > FRAME - 1:
            left, right = dx < 1, dx + img.width > FRAME - 1
            fade = np.where((np.arange(FRAME) < FRAME / 2) & left | (np.arange(FRAME) >= FRAME / 2) & right,
                            np.clip(ramp, 0, 1), 1.0)
            cell[:, :, 3] = (cell[:, :, 3] * fade).astype(np.uint8)
        out.alpha_composite(Image.fromarray(cell, "RGBA"), (i * FRAME, 0))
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
            faults = frame_faults(after)
            if faults:
                after, note = None, f"reject: {'; '.join(faults)} ({note})"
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

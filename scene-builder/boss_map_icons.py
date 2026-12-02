#!/usr/bin/env python3
"""Pack the 36 Slay-the-Spire-2-style Elden Ring boss map portraits into
scene-assets/map-art/boss-icons.rgba (6x6 grid of 192x192 cells = 1152x1152 RGBA).

Each cell is extracted from its source sheet, flood-fill matted from the cell
perimeter against the flat parchment background (#D7C8AA), color-calibrated to
match the warm sepia-ink palette of scene-assets/map-art/icons.rgba, tight-cropped,
and centered into its 192x192 tile.
"""
from collections import deque
from pathlib import Path
import numpy as np
from PIL import Image

ROOT = Path(__file__).resolve().parent.parent
SRC = ROOT / "art-source" / "boss-map-icons"
OUT = ROOT / "scene-assets" / "map-art" / "boss-icons.rgba"
PREVIEW = ROOT / "art-source" / "boss-map-icons" / "preview-on-parchment.png"

COLS = 6
ROWS = 6
CELL = 192

# Order matches map_art.rs::boss_icon_index() (0..35)
ENTRIES = [
    # Sheet A (0..8)
    ("sheet_a.jpg", (0, 0), "“米凯拉的锋刃”玛莲妮亚"),
    ("sheet_a.jpg", (0, 1), "“黄金律法”拉达冈"),
    ("sheet_a.jpg", (0, 2), "“满月女王”蕾娜菈"),
    ("sheet_a.jpg", (1, 0), "“接肢”葛瑞克"),
    ("sheet_a.jpg", (1, 1), "“鲜血君王”蒙格"),
    ("sheet_a.jpg", (1, 2), "“碎星”拉塔恩"),
    ("sheet_a.jpg", (2, 0), "“癫火之王”米德拉"),
    ("sheet_a.jpg", (2, 1), "“穿刺者”梅瑟莫"),
    ("sheet_a.jpg", (2, 2), "“指头之母”梅蒂尔"),
    # Sheet B (9..17) — Row 2 Col 0 replaced by standalone loretta.jpg
    ("sheet_b.jpg", (0, 0), "死之鸟"),
    ("sheet_b.jpg", (0, 1), "“恶兆妖鬼”玛尔基特"),
    ("sheet_b.jpg", (0, 2), "“卡利亚骑士”波尔斯"),
    ("sheet_b.jpg", (1, 0), "“接肢”贵族后裔"),
    ("sheet_b.jpg", (1, 1), "归树看门犬"),
    ("sheet_b.jpg", (1, 2), "拉达冈的红狼"),
    ("loretta.jpg", None,   "禁卫骑士罗蕾塔"),
    ("sheet_b.jpg", (2, 1), "“亚人女王”玛姬"),
    ("sheet_b.jpg", (2, 2), "亚人剑圣翁吉"),
    # Sheet C (18..26)
    ("sheet_c.jpg", (0, 0), "老将欧尼尔"),
    ("sheet_c.jpg", (0, 1), "龙装大树守卫"),
    ("sheet_c.jpg", (0, 2), "“初始之王”葛孚雷（金色幻影）"),
    ("sheet_c.jpg", (1, 0), "“黑刀之首”亚勒托"),
    ("sheet_c.jpg", (1, 1), "“大土龙”席欧朵利克"),
    ("sheet_c.jpg", (1, 2), "“恶兆王”蒙葛特"),
    ("sheet_c.jpg", (2, 0), "融泥骑士"),
    ("sheet_c.jpg", (2, 1), "黄金河马"),
    ("sheet_c.jpg", (2, 2), "祖灵之王"),
    # Sheet D (27..35)
    ("sheet_d.jpg", (0, 0), "老将盖乌斯"),
    ("sheet_d.jpg", (0, 1), "神皮双人组"),
    ("sheet_d.jpg", (0, 2), "神兽舞狮"),
    ("sheet_d.jpg", (1, 0), "“黑剑”玛利喀斯"),
    ("sheet_d.jpg", (1, 1), "“战士”荷莱·露"),
    ("sheet_d.jpg", (1, 2), "“双月骑士”蕾拉娜"),
    ("sheet_d.jpg", (2, 0), "“花蕾圣女”罗米娜"),
    ("sheet_d.jpg", (2, 1), "“狂龙”贝勒"),
    ("sheet_d.jpg", (2, 2), "约定之王拉塔恩"),
]


def find_splits(img: Image.Image):
    """Find optimal 3x3 whitespace valley split lines so protruding weapons never clip into neighbors."""
    arr = np.asarray(img.convert("RGB"), dtype=np.float32)
    h, w, _ = arr.shape
    corners = np.concatenate([
        arr[:8, :8].reshape(-1, 3), arr[:8, -8:].reshape(-1, 3),
        arr[-8:, :8].reshape(-1, 3), arr[-8:, -8:].reshape(-1, 3),
    ], axis=0)
    bg = np.median(corners, axis=0)
    ink = (np.linalg.norm(arr - bg[None, None, :], axis=2) > 22.0).astype(np.float32)

    def best_cut(profile, approx):
        lo = max(0, int(approx - len(profile) * 0.08))
        hi = min(len(profile), int(approx + len(profile) * 0.08))
        window = profile[lo:hi]
        # Prefer zero-ink valleys closest to approx
        min_val = window.min()
        candidates = np.where(window <= min_val + 1e-3)[0] + lo
        return int(candidates[np.argmin(np.abs(candidates - approx))])

    row_profile = ink.sum(axis=1)
    ys = [0, best_cut(row_profile, h / 3.0), best_cut(row_profile, 2 * h / 3.0), h]
    row_xs = []
    for r in range(3):
        band = ink[ys[r]:ys[r + 1], :].sum(axis=0)
        row_xs.append([0, best_cut(band, w / 3.0), best_cut(band, 2 * w / 3.0), w])
    return row_xs, ys


def crop_cell(img: Image.Image, grid_pos, splits=None):
    if grid_pos is None:
        return img.convert("RGB")
    r, c = grid_pos
    row_xs, ys = splits if splits is not None else find_splits(img)
    xs = row_xs[r]
    return img.crop((xs[c], ys[r], xs[c + 1], ys[r + 1])).convert("RGB")


def remove_bg_and_sepia(rgb_img: Image.Image) -> Image.Image:
    arr = np.asarray(rgb_img, dtype=np.float32)
    h, w, _ = arr.shape
    # Sample background color from the 4 corners (5x5 patches)
    corners = np.concatenate([
        arr[:5, :5].reshape(-1, 3),
        arr[:5, -5:].reshape(-1, 3),
        arr[-5:, :5].reshape(-1, 3),
        arr[-5:, -5:].reshape(-1, 3),
    ], axis=0)
    bg = np.median(corners, axis=0)

    # Distance of each pixel from the flat parchment background
    dist = np.linalg.norm(arr - bg[None, None, :], axis=2)

    # Flood-fill exterior background from the cell border
    bg_mask = np.zeros((h, w), dtype=bool)
    thresh = 24.0
    q = deque()
    for x in range(w):
        for y in (0, h - 1):
            if dist[y, x] <= thresh and not bg_mask[y, x]:
                bg_mask[y, x] = True
                q.append((y, x))
    for y in range(h):
        for x in (0, w - 1):
            if dist[y, x] <= thresh and not bg_mask[y, x]:
                bg_mask[y, x] = True
                q.append((y, x))
    while q:
        cy, cx = q.popleft()
        for ny, nx in ((cy - 1, cx), (cy + 1, cx), (cy, cx - 1), (cy, cx + 1)):
            if 0 <= ny < h and 0 <= nx < w and not bg_mask[ny, nx] and dist[ny, nx] <= thresh:
                bg_mask[ny, nx] = True
                q.append((ny, nx))

    # Build smooth alpha: exterior = 0, border transition pixels soft-feathered
    alpha = np.where(bg_mask, 0.0, 255.0).astype(np.float32)
    # Anti-alias 1-pixel fringe adjacent to background
    bg_dilated = bg_mask.copy()
    bg_dilated[1:, :] |= bg_mask[:-1, :]
    bg_dilated[:-1, :] |= bg_mask[1:, :]
    bg_dilated[:, 1:] |= bg_mask[:, :-1]
    bg_dilated[:, :-1] |= bg_mask[:, 1:]
    fringe = bg_dilated & (~bg_mask)
    # Softly ramp alpha on fringe pixels based on distance from bg
    ramp = np.clip((dist - 16.0) / 30.0, 0.0, 1.0) * 255.0
    alpha = np.where(fringe, np.minimum(alpha, ramp), alpha)

    # Unify into warm sepia-ink palette matching icons.rgba (eliminates any blue/orange tint)
    lum = (0.299 * arr[..., 0] + 0.587 * arr[..., 1] + 0.114 * arr[..., 2]) / 255.0
    # Slight S-curve contrast boost for crisp woodcut readability at map scale
    t = np.clip((lum - 0.08) / 0.86, 0.0, 1.0)
    dark = np.array([44.0, 20.0, 6.0], dtype=np.float32)
    light = np.array([242.0, 226.0, 196.0], dtype=np.float32)
    sepia = dark[None, None, :] * (1.0 - t[..., None]) + light[None, None, :] * t[..., None]

    rgba = np.zeros((h, w, 4), dtype=np.uint8)
    rgba[..., :3] = np.clip(sepia, 0, 255).astype(np.uint8)
    rgba[..., 3] = np.clip(alpha, 0, 255).astype(np.uint8)
    return Image.fromarray(rgba, "RGBA")


def fit_tile(icon: Image.Image, size: int = CELL) -> Image.Image:
    alpha = np.asarray(icon.getchannel("A"))
    ys, xs = np.where(alpha > 20)
    if len(xs) == 0:
        return Image.new("RGBA", (size, size), (0, 0, 0, 0))
    crop = icon.crop((int(xs.min()), int(ys.min()), int(xs.max()) + 1, int(ys.max()) + 1))
    pad = int(round(size * 0.04))
    max_dim = size - 2 * pad
    scale = min(max_dim / crop.width, max_dim / crop.height)
    nw, nh = max(1, int(round(crop.width * scale))), max(1, int(round(crop.height * scale)))
    resized = crop.resize((nw, nh), Image.Resampling.LANCZOS)
    tile = Image.new("RGBA", (size, size), (0, 0, 0, 0))
    tile.paste(resized, ((size - nw) // 2, (size - nh) // 2), resized)
    return tile


def main():
    assert len(ENTRIES) == COLS * ROWS
    cache = {}
    splits_cache = {}
    atlas = Image.new("RGBA", (COLS * CELL, ROWS * CELL), (0, 0, 0, 0))
    for idx, (fname, pos, name) in enumerate(ENTRIES):
        if fname not in cache:
            cache[fname] = Image.open(SRC / fname)
            splits_cache[fname] = find_splits(cache[fname]) if pos is not None else None
        cell = crop_cell(cache[fname], pos, splits_cache[fname])
        matted = remove_bg_and_sepia(cell)
        tile = fit_tile(matted, CELL)
        r, c = divmod(idx, COLS)
        atlas.paste(tile, (c * CELL, r * CELL))
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_bytes(atlas.tobytes())
    print(f"Wrote {OUT} ({atlas.width}x{atlas.height}, {OUT.stat().st_size} bytes)")

    # Preview on actual parchment paper.rgba
    paper_path = ROOT / "scene-assets" / "map-art" / "paper.rgba"
    if paper_path.exists():
        paper = Image.frombytes("RGBA", (1024, 1536), paper_path.read_bytes())
        bg = paper.resize(atlas.size, Image.Resampling.BILINEAR)
    else:
        bg = Image.new("RGBA", atlas.size, (215, 200, 170, 255))
    bg.alpha_composite(atlas)
    bg.save(PREVIEW)
    print(f"Wrote preview {PREVIEW}")


if __name__ == "__main__":
    main()

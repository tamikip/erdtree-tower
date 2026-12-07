"""Slice 6 class emblem sheets (4x3) into 72 trait icons 990980+id-1 (160x160 RGBA)."""
import sys, glob
from pathlib import Path
from PIL import Image
raw, assets, prev = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
CLASSES = ["vagabond", "hero", "samurai", "astrologer", "prophet", "confessor"]
BASE = 990980

def runs(profile, n, size):
    """Split along the n-1 widest empty gaps; fall back to an even grid."""
    occ = [v > 0 for v in profile]
    gaps, i = [], 0
    while i < size:
        if not occ[i]:
            j = i
            while j < size and not occ[j]: j += 1
            if i > 0 and j < size: gaps.append((j - i, (i + j) // 2))
            i = j
        else: i += 1
    gaps.sort(reverse=True)
    if len(gaps) >= n - 1:
        cuts = sorted(c for _, c in gaps[:n - 1])
        return [0] + cuts + [size]
    return [round(size * k / n) for k in range(n + 1)]

tiles = []
for ci, cls in enumerate(CLASSES):
    files = sorted(glob.glob(str(raw / f"*-{cls}.png")))
    if not files: print("missing", cls); tiles += [None] * 12; continue
    im = Image.open(files[-1]).convert("RGBA")
    a = im.split()[3].point(lambda v: 255 if v > 40 else 0)
    w, h = im.size
    px = a.load()
    colp = [sum(1 for y in range(0, h, 2) if px[x, y]) for x in range(w)]
    rowp = [sum(1 for x in range(0, w, 2) if px[x, y]) for y in range(h)]
    xs, ys = runs([v if v > 2 else 0 for v in colp], 4, w), runs([v if v > 2 else 0 for v in rowp], 3, h)
    for r in range(3):
        for c in range(4):
            cell = im.crop((xs[c], ys[r], xs[c + 1], ys[r + 1]))
            box = cell.split()[3].point(lambda v: 255 if v > 40 else 0).getbbox()
            if not box: print("empty", cls, r, c); tiles.append(None); continue
            cell = cell.crop(box)
            side = int(max(cell.size) * 1.08)
            sq = Image.new("RGBA", (side, side), (0, 0, 0, 0))
            sq.paste(cell, ((side - cell.width) // 2, (side - cell.height) // 2))
            # 透明像素里藏着 GPT 留下的红黄底色：先清掉几乎透明的像素，再按预乘透明度缩放，避免边缘泛色
            sq.putalpha(sq.split()[3].point(lambda v: 0 if v < 32 else v))
            out = sq.convert("RGBa").resize((160, 160), Image.LANCZOS).convert("RGBA")
            tid = ci * 12 + r * 4 + c + 1
            (assets / f"{BASE + tid - 1}.rgba").write_bytes(out.tobytes())
            tiles.append(out)
    print(cls, "cuts", xs, ys)
sheet = Image.new("RGBA", (12 * 110 + 20, 6 * 130 + 20), (14, 12, 10, 255))
for k, t in enumerate(tiles):
    if t is None: continue
    sheet.alpha_composite(t.resize((96, 96), Image.LANCZOS), (20 + (k % 12) * 110, 20 + (k // 12) * 130))
    sheet.alpha_composite(t.resize((40, 40), Image.LANCZOS), (48 + (k % 12) * 110, 20 + (k // 12) * 130 + 92))
sheet.convert("RGB").save(prev / "traits-sheet.png")
print("done", sum(t is not None for t in tiles))

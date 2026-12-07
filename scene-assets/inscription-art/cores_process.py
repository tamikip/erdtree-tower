"""Crop GPT core icons to their alpha bounds, pad square, write 160x160 straight-RGBA .rgba + previews."""
import sys, glob
from pathlib import Path
from PIL import Image, ImageDraw
raw, assets, prev = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
BASE = 990970
tiles = []
for i in range(1, 11):
    files = sorted(glob.glob(str(raw / f"*-c{i}.png")))
    if not files: print("missing", i); continue
    im = Image.open(files[-1]).convert("RGBA")
    a = im.split()[3].point(lambda v: 255 if v > 24 else 0)
    box = a.getbbox()
    im = im.crop(box)
    side = int(max(im.size) * 1.06)
    sq = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    sq.paste(im, ((side - im.width) // 2, (side - im.height) // 2))
    # 透明像素里藏着 GPT 留下的底色：先清掉几乎透明的像素，再按预乘透明度缩放，避免边缘泛色
    sq.putalpha(sq.split()[3].point(lambda v: 0 if v < 32 else v))
    out = sq.convert("RGBa").resize((160, 160), Image.LANCZOS).convert("RGBA")
    (assets / f"{BASE + i - 1}.rgba").write_bytes(out.tobytes())
    out.save(prev / f"core-{i}.png")
    tiles.append(out)
sheet = Image.new("RGBA", (5 * 200 + 5 * 70, 2 * 200 + 40), (14, 12, 10, 255))
for k, t in enumerate(tiles):
    x, y = (k % 5) * 200 + 20, (k // 5) * 210 + 20
    sheet.alpha_composite(t, (x, y))
    small = t.resize((48, 48), Image.LANCZOS)
    sheet.alpha_composite(small, (1000 + (k % 5) * 70 + 10, y + 56))
sheet.convert("RGB").save(prev / "cores-sheet.png")
print("done", len(tiles))

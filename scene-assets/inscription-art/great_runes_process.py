"""Crop GPT great-rune art to alpha bounds, pad square, write 256x256 straight-RGBA 991060+i .rgba + sheet."""
import sys, glob
from pathlib import Path
from PIL import Image
raw, assets, prev = Path(sys.argv[1]), Path(sys.argv[2]), Path(sys.argv[3])
BASE = 991060
tiles = []
for i, rid in enumerate(range(191, 197)):
    files = sorted(glob.glob(str(raw / f"*-r{rid}.png")))
    if not files: print("missing", rid); continue
    im = Image.open(files[-1]).convert("RGBA")
    im.putalpha(im.split()[3].point(lambda v: 0 if v < 32 else v))
    box = im.split()[3].point(lambda v: 255 if v > 24 else 0).getbbox()
    im = im.crop(box)
    side = int(max(im.size) * 1.06)
    sq = Image.new("RGBA", (side, side), (0, 0, 0, 0))
    sq.paste(im, ((side - im.width) // 2, (side - im.height) // 2))
    out = sq.convert("RGBa").resize((256, 256), Image.LANCZOS).convert("RGBA")
    (assets / f"{BASE + i}.rgba").write_bytes(out.tobytes())
    tiles.append(out)
sheet = Image.new("RGBA", (6 * 280 + 20, 300), (14, 12, 10, 255))
for k, t in enumerate(tiles):
    sheet.alpha_composite(t, (20 + k * 280, 22))
sheet.convert("RGB").save(prev / "great-runes-sheet.png")
print("done", len(tiles))

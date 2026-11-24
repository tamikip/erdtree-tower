#!/usr/bin/env python3
"""武器品质背景贴图（方案 A · 圣环铭刻碑框）处理与映射表生成脚本。

输入：
  - scene-assets/weapon-bg/style-a-atlas.png（1024×1024，2×2 四象限：普通 / 稀有 / 史诗 / 传说）
  - scene-assets/reward-catalog.txt / affix-catalog.txt / affix-v2-catalog.txt
  - scene-assets/reward-details.tsv / affix-details.tsv / affix-v2-details.tsv
  - scene-assets/reward-icons/{icon_id}.rgba（160×160 原版武器图标）

输出：
  - scene-assets/weapon-bg/weapon-bg-{0..3}.rgba（4 张 160×160 RGBA 武器槽品质底图，共 409.6 KB）
  - scene-assets/weapon-bg/preview.png（6 把不同色调实机武器 × 4 品质 + 76×76 缩略栏预览）
  - scene-assets/weapon-bg-icons.tsv（<原图标ID>\t<普通ID>\t<稀有ID>\t<史诗ID>\t<传说ID>）

编号段：50000 起（每个基础图标连续占 4 个 ID：base + tier），严格位于原版上限（~41603）
与爬塔自制图标（65000+ 余烬 / 65100+ 护符 / 65300+ 骨灰）之间的空闲 u16 区间。
"""
from __future__ import annotations

import argparse
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw, ImageFilter

S = 160
ICON_BASE = 50000
ICON_LIMIT = 65000
PREVIEW_WEAPONS = ["10000", "10001", "10324", "10089", "10090", "11204"]

# 方案 A 四档亮度与整体不透明度校准（普通克制耐看，高阶逐级华丽但中心保持暗度衬托武器）
TIER_GAIN = (0.78, 0.92, 0.94, 0.96)
TIER_ALPHA = (210.0, 232.0, 240.0, 248.0)


def split_2x2(path: Path) -> list[Image.Image]:
    im = Image.open(path).convert("RGB")
    w, h = im.size
    hw, hh = w // 2, h // 2
    pad = 4
    return [
        im.crop((0, 0, hw - pad, hh - pad)),
        im.crop((hw + pad, 0, w, hh - pad)),
        im.crop((0, hh + pad, hw - pad, h)),
        im.crop((hw + pad, hh + pad, w, h)),
    ]


def build_bg_tile(quad: Image.Image, tier: int) -> Image.Image:
    im = quad.resize((S, S), Image.LANCZOS).convert("RGBA")
    arr = np.asarray(im, np.float32)
    arr[..., :3] = np.clip(arr[..., :3] * TIER_GAIN[tier], 0, 255)
    yy, xx = np.mgrid[0:S, 0:S]
    edge = np.minimum(np.minimum(xx, S - 1 - xx), np.minimum(yy, S - 1 - yy)).astype(np.float32)
    alpha = np.clip((edge - 1.0) / 5.0, 0.0, 1.0)
    cx = np.maximum(0.0, np.abs(xx - (S - 1) / 2.0) - (S / 2.0 - 9.0))
    cy = np.maximum(0.0, np.abs(yy - (S - 1) / 2.0) - (S / 2.0 - 9.0))
    corner = np.clip((9.0 - np.hypot(cx, cy)) / 3.0, 0.0, 1.0)
    arr[..., 3] = np.clip(alpha * corner * TIER_ALPHA[tier], 0, 255)
    return Image.fromarray(arr.astype(np.uint8), "RGBA")


def composite_weapon(bg: Image.Image, weapon: Image.Image) -> Image.Image:
    out = bg.copy()
    shadow_mask = weapon.getchannel("A").filter(ImageFilter.GaussianBlur(3.2)).point(lambda p: int(p * 0.62))
    shadow = Image.new("RGBA", (S, S), (6, 5, 8, 0))
    shadow.putalpha(shadow_mask)
    out.alpha_composite(shadow, (0, 2))
    out.alpha_composite(weapon)
    return out


def load_rgba(path: Path) -> Image.Image:
    raw = path.read_bytes()
    if len(raw) != S * S * 4:
        raise ValueError(f"Expected {S * S * 4} bytes in {path}, got {len(raw)}")
    return Image.frombytes("RGBA", (S, S), raw)


def collect_weapon_icons(assets: Path) -> list[int]:
    detail_icon: dict[int, int] = {}
    for name in ("reward-details.tsv", "affix-details.tsv", "affix-v2-details.tsv"):
        p = assets / name
        if not p.exists():
            continue
        for line in p.read_text(encoding="utf-8").splitlines():
            cols = line.split("\t")
            if len(cols) >= 2 and cols[0].isdigit() and cols[1].isdigit():
                detail_icon[int(cols[0])] = int(cols[1])

    weapon_icons: set[int] = set()
    for name in ("reward-catalog.txt", "affix-catalog.txt", "affix-v2-catalog.txt"):
        p = assets / name
        if not p.exists():
            continue
        for line in p.read_text(encoding="utf-8").splitlines():
            cols = line.strip().split("|")
            if len(cols) >= 2 and cols[0] == "weapon" and cols[1].isdigit():
                wid = int(cols[1])
                if wid in detail_icon:
                    weapon_icons.add(detail_icon[wid])
                elif len(cols) >= 3 and cols[2].isdigit() and int(cols[2]) in detail_icon:
                    weapon_icons.add(detail_icon[int(cols[2])])

    ordered = sorted(weapon_icons)
    if not ordered:
        raise RuntimeError("No weapon icons discovered from catalogs")
    if ICON_BASE + len(ordered) * 4 > ICON_LIMIT:
        raise RuntimeError(f"Framed icon range overflows {ICON_LIMIT}: count={len(ordered)}")
    missing = [i for i in ordered if not (assets / "reward-icons" / f"{i}.rgba").is_file()]
    if missing:
        raise RuntimeError(f"Missing {len(missing)} base weapon .rgba icons, e.g. {missing[:5]}")
    return ordered


def render_preview(assets: Path, bgs: list[Image.Image], out_path: Path) -> None:
    pad = 12
    cols = 4
    rows = len(PREVIEW_WEAPONS)
    w = pad * (cols + 1) + S * cols
    small = 76
    hud_h = small + 28
    h = pad * (rows + 2) + S * rows + hud_h
    canvas = Image.new("RGBA", (w, h), (18, 17, 15, 255))
    draw = ImageDraw.Draw(canvas)

    for r_idx, wid in enumerate(PREVIEW_WEAPONS):
        wep = load_rgba(assets / "reward-icons" / f"{wid}.rgba")
        for t in range(4):
            x = pad + t * (S + pad)
            y = pad + r_idx * (S + pad)
            draw.rectangle((x - 1, y - 1, x + S, y + S), fill=(26, 24, 21, 255), outline=(58, 53, 45, 255))
            canvas.alpha_composite(composite_weapon(bgs[t], wep), (x, y))

    by = pad + rows * (S + pad) + 14
    draw.line((pad, by - 9, w - pad, by - 9), fill=(62, 56, 46, 255), width=1)
    gap, group_gap = 6, 18
    total_w = 8 * small + 6 * gap + group_gap
    x0 = (w - total_w) // 2
    for g_idx, wid in enumerate(("10001", "10090")):
        wep = load_rgba(assets / "reward-icons" / f"{wid}.rgba")
        for t in range(4):
            sx = x0 + g_idx * (4 * small + 3 * gap + group_gap) + t * (small + gap)
            draw.rectangle((sx - 1, by - 1, sx + small, by + small), fill=(26, 24, 21, 255), outline=(58, 53, 45, 255))
            canvas.alpha_composite(composite_weapon(bgs[t], wep).resize((small, small), Image.LANCZOS), (sx, by))

    canvas.convert("RGB").save(out_path, optimize=True)


def main() -> None:
    ap = argparse.ArgumentParser(description="Build Style A weapon rarity background tiles and icon map.")
    ap.add_argument("--assets", type=Path, default=Path(__file__).resolve().parent.parent / "scene-assets")
    args = ap.parse_args()

    assets: Path = args.assets
    bg_dir = assets / "weapon-bg"
    atlas_path = bg_dir / "style-a-atlas.png"
    if not atlas_path.is_file():
        raise SystemExit(f"Missing master atlas: {atlas_path}")

    quads = split_2x2(atlas_path)
    bgs = [build_bg_tile(q, tier) for tier, q in enumerate(quads)]
    for tier, bg in enumerate(bgs):
        out = bg_dir / f"weapon-bg-{tier}.rgba"
        out.write_bytes(bg.tobytes())

    render_preview(assets, bgs, bg_dir / "preview.png")

    icons = collect_weapon_icons(assets)
    tsv_lines = [
        f"{base}\t{ICON_BASE + i * 4}\t{ICON_BASE + i * 4 + 1}\t{ICON_BASE + i * 4 + 2}\t{ICON_BASE + i * 4 + 3}"
        for i, base in enumerate(icons)
    ]
    tsv_path = assets / "weapon-bg-icons.tsv"
    tsv_path.write_text("\n".join(tsv_lines) + "\n", encoding="utf-8")
    print(
        f"Generated 4 weapon-bg RGBA tiles ({S}x{S}), preview.png, and {len(icons)} weapon icon mappings "
        f"({ICON_BASE}..={ICON_BASE + len(icons) * 4 - 1}) -> {tsv_path}"
    )


if __name__ == "__main__":
    main()

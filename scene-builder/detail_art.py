"""奖励详情页的饰件图集与底纹：把 GPT Image 画的四张原图（frame / ring / stone / parts.png）切好、抠掉黑底，
写出 scene-assets/reward-art/detail-ornaments.rgba（1536×1280）与 detail-stone.rgba（1024×576）。
原图是中性银色，游戏里按品质着色。用法：python detail_art.py <原图目录> <scene-assets>（需要 numpy、opencv）。
图集坐标与 native/src/reward_ui/detail.rs 的 ornament 一致。"""
import sys
from pathlib import Path
import cv2
import numpy as np

src, assets = Path(sys.argv[1]), Path(sys.argv[2])
out = assets / "reward-art"


def read(name):
    return cv2.imread(str(src / f"{name}.png"))[:, :, ::-1].astype(np.float32) / 255


def key(rgb):
    """黑底转透明：亮度决定不透明度，颜色除回去，叠在暗底上与原图一致"""
    lum = rgb.max(2)
    a = np.clip((lum - 0.035) / 0.30, 0, 1)
    color = np.where(a[..., None] > 0, np.clip(rgb / np.maximum(a, 1e-3)[..., None], 0, 1), 0)
    # 着色是相乘，原图的中灰会发闷：提亮中间调，暗部刻痕保留
    grey = np.clip(color.mean(2, keepdims=True) ** 0.72 * 1.18, 0, 1)
    return np.dstack([np.repeat(grey, 3, 2), a])


def fit(im, w, h):
    # 先乘透明度再缩放，边缘不发黑
    p = im.copy(); p[..., :3] *= p[..., 3:]
    p = cv2.resize(p, (w, h), interpolation=cv2.INTER_AREA)
    p[..., :3] /= np.maximum(p[..., 3:], 1e-4)
    return np.clip(p, 0, 1)


frame, ring, parts = key(read("frame")), key(read("ring")), key(read("parts"))
atlas = np.zeros((1280, 1536, 4), np.float32)


def put(im, x, y):
    h, w = im.shape[:2]
    atlas[y:y + h, x:x + w] = im


put(fit(ring, 800, 800), 0, 0)
put(frame[0:320, 0:320], 816, 0)                 # 左上角，其余三角翻转
strip = frame[0:100, 700:764].mean(1, keepdims=True)      # 上边：取中段平均，横向拉伸无接缝
put(np.repeat(strip, 32, 1), 1152, 0)
side = frame[480:544, 0:100].mean(0, keepdims=True)       # 左边
put(np.repeat(side, 32, 0), 1200, 0)
s = parts.shape[1] / 1536
crop = lambda x0, y0, x1, y1: parts[int(y0 * s):int(y1 * s), int(x0 * s):int(x1 * s)]
put(fit(crop(640, 582, 896, 798), 64, 54), 1152, 112)     # 小星
put(fit(crop(400, 260, 1136, 540), 704, 268), 816, 336)   # 尖顶
put(fit(crop(0, 0, 1536, 232), 1536, 232), 0, 816)        # 分隔饰线
put(fit(crop(0, 816, 1536, 1000), 1536, 184), 0, 1064)    # 小节标题饰线
stone = cv2.resize(read("stone"), (1024, 576), interpolation=cv2.INTER_AREA)
stone = np.dstack([np.repeat(stone.mean(2, keepdims=True), 3, 2), np.ones((576, 1024), np.float32)])
for name, im in (("detail-ornaments", atlas), ("detail-stone", stone)):
    data = (im * 255 + 0.5).astype(np.uint8)
    data.tofile(out / f"{name}.rgba")
    cv2.imwrite(str(out / f"{name}.png"), cv2.cvtColor(data, cv2.COLOR_RGBA2BGRA))

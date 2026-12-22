"""击杀结算演出（WIPEOUT）的四个音效：全部用程序合成，不含任何外部素材。

用法：python scene-builder/wipeout_sfx.py <仓库根目录>
需要 numpy。输出 scene-assets/sfx/wipeout-*.wav（44.1 kHz、16 位、单声道）。
对齐的画面时间见 src/wipeout.rs 的 CUES 与 CUTS（每秒 30 帧）：
- hit    击杀那一帧：短促的重击与金属碎裂
- sweep  第 4 帧起：吸气一样的上扬，第 13 帧大低音落下，第 19 帧四色扫完补一下
- cut    换机位前三帧起：断断续续的电子噪声，换机位前一帧落一记低音，之后低音按节奏推到下一次换机位
- end    第 114 帧起：文字明灭的噪声越来越急，第 138 帧最后一声，随画面切黑收掉
"""
from pathlib import Path
import sys, wave
import numpy as np

RATE = 44100
rng = np.random.default_rng(7)


def t(seconds):
    return np.arange(int(seconds * RATE)) / RATE


def noise(n):
    return rng.uniform(-1, 1, n)


def band(x, low, high):
    """频域里直接取一段，边缘放缓"""
    f = np.fft.rfftfreq(len(x), 1 / RATE)
    keep = 1 / (1 + (low / np.maximum(f, 1e-3)) ** 6) / (1 + (f / high) ** 6)
    return np.fft.irfft(np.fft.rfft(x) * keep, len(x))


def boom(seconds, start, stop, decay, drive=2.2):
    """往下掉的低音：start 赫兹落到 stop 赫兹"""
    x = t(seconds)
    f = stop + (start - stop) * np.exp(-x * 22)
    body = np.sin(2 * np.pi * np.cumsum(f) / RATE)
    return np.tanh(body * drive) * np.exp(-x * decay) * np.minimum(x / 0.002, 1)


def crack(seconds, low, high, decay):
    x = t(seconds)
    return band(noise(len(x)), low, high) * np.exp(-x * decay)


def metal(seconds, partials, decay):
    x = t(seconds)
    return sum(np.sin(2 * np.pi * f * x + i) * np.exp(-x * (decay + i * 3)) for i, f in enumerate(partials)) / len(partials)


def stutter(seconds, steps, low, high):
    """每一小格随机响或不响、随机音高的电子噪声"""
    n = int(seconds * RATE)
    out = np.zeros(n)
    size = n // steps
    for i in range(steps):
        x = np.arange(size) / RATE
        level = rng.choice([0.0, 0.5, 1.0], p=[0.25, 0.3, 0.45])
        tone = np.sign(np.sin(2 * np.pi * rng.uniform(140, 1800) * x)) * 0.35 + noise(size) * 0.65
        out[i * size:(i + 1) * size] = tone * level
    return band(out, low, high)


def riser(seconds, low, high):
    """噪声的明亮程度一路往上"""
    n = int(seconds * RATE)
    parts, edge = 24, np.linspace(0, n, 25).astype(int)
    out = np.zeros(n)
    base = noise(n)
    for i in range(parts):
        a, b = max(edge[i] - 400, 0), min(edge[i + 1] + 400, n)
        k = (i + 1) / parts
        piece = band(base[a:b], low * (1 + 3 * k), high * k ** 1.5 + 300)
        window = np.ones(b - a)
        ramp = min(800, (b - a) // 2)
        window[:ramp], window[-ramp:] = np.linspace(0, 1, ramp), np.linspace(1, 0, ramp)
        out[a:b] += piece * window * k ** 2
    return out


def growl(seconds, note):
    """粗糙的低音短音"""
    x = t(seconds)
    saw = sum(np.sin(2 * np.pi * note * k * x) / k for k in range(1, 9))
    return np.tanh(saw * 1.8) * np.minimum(x / 0.004, 1) * np.exp(-x * 7) * np.minimum((seconds - x) / 0.03, 1)


def place(out, at, sound, level=1.0):
    a = int(at * RATE)
    n = min(len(sound), len(out) - a)
    out[a:a + n] += sound[:n] * level


def hit():
    out = np.zeros(int(0.62 * RATE))
    place(out, 0, boom(0.6, 210, 46, 8.5), 1.0)
    place(out, 0, crack(0.09, 900, 9000, 42), 1.5)
    place(out, 0.012, metal(0.5, [1870, 2610, 3490, 4720, 6130], 9), 0.42)
    place(out, 0.05, crack(0.35, 2500, 11000, 14), 0.35)
    return out


def sweep():
    out = np.zeros(int(1.30 * RATE))
    place(out, 0, crack(0.05, 300, 5000, 60), 0.9)
    place(out, 0, riser(0.30, 200, 7000), 1.5)
    place(out, 0.30, boom(0.95, 150, 38, 4.2, 3.0), 1.25)
    place(out, 0.30, crack(0.12, 250, 3500, 30), 0.8)
    place(out, 0.50, boom(0.5, 240, 62, 9), 0.6)
    place(out, 0.50, metal(0.5, [880, 1318, 1760, 2637], 7), 0.22)
    place(out, 0.72, boom(0.55, 90, 41, 6), 0.55)
    return out


def cut():
    out = np.zeros(int(1.15 * RATE))
    place(out, 0, stutter(0.165, 9, 350, 7500), 0.62)
    place(out, 0.135, boom(0.6, 180, 44, 6.5, 2.6), 1.1)
    place(out, 0.135, crack(0.07, 500, 7000, 48), 0.9)
    # 镜头停住的那一秒里，低音按切分节奏继续推着走
    for at, note, level in [(0.36, 49, 0.85), (0.50, 49, 0.55), (0.60, 65, 0.80), (0.80, 41, 0.90)]:
        place(out, at, growl(0.24, note), level)
    return out


def end():
    out = np.zeros(int(1.24 * RATE))
    x = t(0.80)
    place(out, 0, stutter(0.80, 34, 300, 8000) * (0.25 + 0.75 * (x[:int(0.80 * RATE)] / 0.80) ** 1.4), 0.55)
    place(out, 0.35, riser(0.45, 150, 6000), 1.1)
    place(out, 0.80, boom(0.44, 230, 34, 3.6, 3.4), 1.35)
    place(out, 0.80, crack(0.10, 300, 8000, 34), 1.1)
    # 画面切黑时跟着断掉
    tail = np.ones(len(out))
    a = int(1.12 * RATE)
    tail[a:] = np.linspace(1, 0, len(out) - a)
    return out * tail


def main():
    target = Path(sys.argv[1]) / "scene-assets" / "sfx"
    for name, make, peak in [("hit", hit, 0.86), ("sweep", sweep, 0.80), ("cut", cut, 0.72), ("end", end, 0.88)]:
        data = np.tanh(make() * 0.9)
        data[-300:] *= np.linspace(1, 0, 300)
        data *= peak / np.max(np.abs(data))
        with wave.open(str(target / f"wipeout-{name}.wav"), "wb") as f:
            f.setnchannels(1)
            f.setsampwidth(2)
            f.setframerate(RATE)
            f.writeframes((data * 32767).astype("<i2").tobytes())
        rms = 20 * np.log10(np.sqrt(np.mean(data ** 2)))
        print(f"wipeout-{name}.wav {len(data) / RATE:.2f} 秒 平均 {rms:.1f} dB")


if __name__ == "__main__":
    main()

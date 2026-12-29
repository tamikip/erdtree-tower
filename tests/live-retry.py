import ctypes as c
import json
import os
import re
import sys
import time
from pathlib import Path

user = c.WinDLL("user32")
user.FindWindowW.restype = c.c_void_p
user.GetForegroundWindow.restype = c.c_void_p
user.GetWindowThreadProcessId.argtypes = [c.c_void_p, c.POINTER(c.c_ulong)]


def foreground():
    owner = c.c_ulong()
    user.GetWindowThreadProcessId(user.GetForegroundWindow(), c.byref(owner))
    return owner.value


def game_window(pid):
    hwnd = user.FindWindowW(None, "ELDEN RING\u2122")
    owner = c.c_ulong()
    user.GetWindowThreadProcessId(hwnd, c.byref(owner))
    return c.c_void_p(hwnd) if owner.value == pid else None


def launch(root):
    import win32service
    import win32process
    name = root.name
    desktop = win32service.CreateDesktop(name, 0, 0x1ff, None)
    desktop.SetThreadDesktop()
    info = win32process.STARTUPINFO()
    info.lpDesktop = name
    info.dwFlags = 1
    info.wShowWindow = 0
    cmd = r'powershell.exe -NoProfile -ExecutionPolicy Bypass -Command "try { Import-Module $PSHOME\Modules\Microsoft.PowerShell.Utility\Microsoft.PowerShell.Utility.psd1 -ErrorAction Stop; & .\Launch-Preview.ps1 -Loader ME3 *>launch.out } catch { $_ | Out-String | Set-Content launch.err }"'
    if os.environ.get("TOWER_TEST_LOADER") == "YAFSML":
        cmd = cmd.replace("-Loader ME3", "-Loader YAFSML")
    env = os.environ.copy()
    env["PSModulePath"] = str(Path(os.environ["SystemRoot"]) / "System32/WindowsPowerShell/v1.0/Modules")
    win32process.CreateProcess(None, cmd, None, None, False, 0x08000400, env, str(root), info)
    return desktop


scenario = os.environ.get("TOWER_TEST_SCENARIO", "retry")
trio = (75200020, 75300010, 75210000)
targets = {"nightlord":75802010, "dreglord":76100010, "4901":49010010, "7500":75000084,
           "7511":75110010, "7561":75610000, "7600":76000010, "7620":76200000, "7520":75200020}
fx_models = {2500, 9190, 8580, 8500}
targets.update({str(m): (950000074 if m == 2500 else 987000000 + m) for m in fx_models})
npc = targets.get(scenario, 0)
model = int(scenario) if scenario in {str(m) for m in fx_models} else npc // 10000


def checkpoint(s, completed=None):
    if re.search(r"LIVE_TEST title confirm \d+ foreground=true", s):
        return "foreground title input"
    pos = 0
    for stage, pattern in [
        ("boot", r"Title BGM started"),
        ("title", r"LIVE_TEST title confirm \d+ foreground=false"),
        ("waiting for character", r"STATE player=Some\("),
        ("start run", r"LIVE_TEST start seed=1798390521204986900"),
        ("contract", r"LIVE_TEST contract 0"),
        ("gear", r"LIVE_TEST gear 0"),
        ("grant", r"Item grant requested:"),
    ]:
        match = re.compile(pattern).search(s, pos)
        if not match:
            return stage
        pos = match.end()
        if completed is not None:
            completed[stage] = s[s.rfind("\n", 0, match.start()) + 1:match.start()].strip()
    if scenario in targets:
        for stage, pattern in [
            ("finale", "LIVE_TEST nightlord act=4 node=2"),
            ("activate", "LIVE_TEST switch node=2 attempt=1"),
            ("bound", rf"LIVE_TEST bound model={model} npc={npc} hp=[1-9]\d*/[1-9]\d*"),
            ("hit", r"LIVE_TEST strike raw=[1-9]\d* boosted=\d+"),
            ("portal", "LIVE_TEST nightlord portal settle"),
            ("settle", "LIVE_TEST nightlord result Won"),
        ]:
            match = re.compile(pattern).search(s, pos)
            if not match:
                return stage
            pos = match.end()
            if completed is not None:
                completed[stage] = match.group()
        return "pass"
    entry = re.search(r"LIVE_TEST enter node=(\d+) retries=(\d+)", s[pos:])
    if entry:
        node, charges = map(int, entry.groups())
        combat = rf"STATE player=Some\(.*?, false\)\).*?Combat \{{ id: {node} \}}.*?busy=false travelling=false pending=true.*?hp=Some\([1-9]\d*\)"
        events = [
            ("activate", f"LIVE_TEST switch node={node} attempt=1"),
            ("first combat", combat),
            ("force death", f"LIVE_TEST forced death node={node}"),
            ("death", r"STATE player=Some\(.*?, true\)\).*?hp=Some\(0\)"),
            ("consume", rf"TOWER_RETRY item take 1 \(held {charges}, run {charges-1}\)"),
            ("return", rf"TOWER_RETRY automatic return node={node}\b"),
            ("reactivate", f"LIVE_TEST switch node={node} attempt=2"),
            ("second combat", combat)]
        pos += entry.end()
        for stage, pattern in events:
            match = re.compile(pattern).search(s, pos)
            if not match:
                return stage
            pos = match.end()
        else:
            if s[:pos].count("TOWER_RETRY item take") != 1:
                return "wrong retry count"
            return "pass"
    return "route"


def affinity_frame(hwnd, path):
    import win32gui, win32ui
    from PIL import Image
    window = hwnd.value
    x, y, right, bottom = win32gui.GetWindowRect(window)
    w, h = right-x, bottom-y
    dc = win32gui.GetWindowDC(window)
    src = win32ui.CreateDCFromHandle(dc)
    dst = src.CreateCompatibleDC()
    bmp = win32ui.CreateBitmap()
    try:
        bmp.CreateCompatibleBitmap(src, w, h)
        dst.SelectObject(bmp)
        if user.PrintWindow(hwnd, c.c_void_p(dst.GetSafeHdc()), 2):
            image = Image.frombytes("RGB", (w, h), bmp.GetBitmapBits(True), "raw", "BGRX")
            if image.getbbox():
                image.save(path)
    finally:
        dst.DeleteDC()
        src.DeleteDC()
        win32gui.ReleaseDC(window, dc)
        win32gui.DeleteObject(bmp.GetHandle())


def detail_frames(root, hwnd):
    def press(keys):
        path = root / "detail.keys"
        tmp = path.with_suffix(".tmp")
        tmp.write_text(keys, encoding="ascii")
        tmp.replace(path)
        for _ in range(60):
            if not path.exists():
                time.sleep(.6 * (len(keys.split()) - 1) + .85)
                return True
            time.sleep(.05)
        return False

    time.sleep(6)
    for keys in ("10", "1000 1000 8000", "2 8 4000"):
        if not press(keys):
            return "detail input timeout"
        time.sleep(1)
    for i in range(14):
        affinity_frame(hwnd, root / f"scroll-{i:02}.png")
        time.sleep(.75)
    for i, key in enumerate(("4", "8")):
        if not press(key):
            return "detail switch timeout"
        affinity_frame(hwnd, root / f"switch-{i}.png")
        if not i:
            time.sleep(4)
            affinity_frame(hwnd, root / "short.png")
    return "captured" if len(list(root.glob("*.png"))) >= 17 else "missing frames"


def run(root):
    log = root / "tower-preview.log"
    menu_start = None
    frames = iter([1.8, 4.8, 7.8, 12.5])
    capture = next(frames)
    started = time.monotonic()
    deadline = started + (130 if scenario == "affinity" else 360)
    fx_frames = 0
    stage = "boot"
    last = None
    exhausted = None
    low_since = None
    while time.monotonic() < deadline:
        s = log.read_text(encoding="utf-8-sig", errors="replace") if log.exists() else ""
        head = re.search(r"LOG_CONTEXT .*? pid=(\d+) seq=1 ", s)
        if not head or 'log="' not in s:
            if time.monotonic() > started + 90:
                return "incomplete: launcher"
            time.sleep(.2)
            continue
        if f'log="{log}"' not in s:
            return "test package mismatch"
        if re.search(r"HEALTH .*stalled=true", s):
            return "stall"
        pid = int(head[1])
        handle = c.windll.kernel32.OpenProcess(0x100000, False, pid)
        if not handle:
            return "process lost at " + stage
        exited = c.windll.kernel32.WaitForSingleObject(handle, 0) != 258
        c.windll.kernel32.CloseHandle(handle)
        if exited:
            return "process exited at " + stage
        hwnd = game_window(pid)
        if "LIVE_TEST preparation failed" in s:
            return "preparation failed"
        stage = checkpoint(s)
        if model in fx_models and hwnd and "LIVE_TEST bound model=" in s and fx_frames < 36:
            try:
                affinity_frame(hwnd, root / f"boss-{fx_frames:02}.png")
            except Exception as exc:
                print("capture failed", exc)
            fx_frames += 1
        if scenario == "detail" and "LIVE_TEST detail shield" in s:
            if hwnd:
                return detail_frames(root, hwnd)
        if scenario == "affinity" and "LIVE_TEST affinity requested" in s:
            menu_start = menu_start or time.monotonic()
            stage = "affinity menu"
            elapsed = time.monotonic() - menu_start
            if hwnd and elapsed >= capture:
                try:
                    affinity_frame(hwnd, root / f"menu-{capture}.png")
                except Exception as exc:
                    print("capture failed", exc)
                capture = next(frames, float("inf"))
            if elapsed > 14:
                return "pass" if "LIVE_TEST affinity menu open" in s else "menu unconfirmed"
        if scenario in targets:
            if "TOWER_BOSS_GUARD" in s:
                return "boss guard triggered"
            if s.count("LIVE_TEST lethal hp=1 ") >= 3:
                return "repeated lethal hits at 1 HP"
            if scenario == "7520" and stage == "pass":
                for n in trio:
                    for event in ("hit","dead"):
                        if f"LIVE_TEST triad {event} npc={n}" not in s:
                            return f"incomplete: {n} missing {event}"
            if scenario == "7620" and stage == "pass" and "HARMONIA_7V Phase 2" not in s:
                return "incomplete: missing phase 2"
            low = re.search(r"LIVE_TEST combat distance=.* hp=1/", s)
            if low:
                low_since = low_since or time.monotonic()
                tail = s[low.end():]
                if (time.monotonic() - low_since >= 35 and stage == "portal"
                        and tail.count("LIVE_TEST strike") >= 3
                        and re.search(r"LIVE_TEST incoming raw=\d+ boss=true", tail)
                        and len(re.findall(r"LIVE_TEST combat distance=.* hp=1/", tail)) >= 3):
                    return "repeated 1 HP lock"
        if stage == "boot" and time.monotonic() > started + 150:
            return "incomplete: boot"
        if stage in ("pass", "wrong retry count", "foreground title input"):
            return stage
        if stage == "waiting for character" and "LIVE_TEST title confirm 8 " in s:
            exhausted = exhausted or time.monotonic()
            if time.monotonic() - exhausted > 20:
                return "incomplete: " + stage
        status = (stage, foreground() == pid, bool(hwnd and user.IsIconic(hwnd)))
        if last != status:
            with (root / "steps.log").open("a") as out:
                print(time.strftime("%H:%M:%S"), stage, "foreground", status[1], "minimized", status[2], file=out)
            last = status
        time.sleep(.2)
    return "incomplete: " + stage


if __name__ == "__main__":
    root = Path(sys.argv[1])
    if not root.name.startswith("tower-live-") or os.environ.get("TOWER_TEST_ROOT") != str(root):
        sys.exit("Expected isolated test launcher")
    if scenario in ("affinity","detail"):
        user.SetProcessDPIAware()
    desktop = launch(root)
    result = run(root)
    record = {scenario: result, "desktop": root.name}
    log = root / "tower-preview.log"
    trace = ""
    if log.exists():
        trace = log.read_text(encoding="utf-8-sig", errors="replace")
        checkpoint(trace, record.setdefault("completed", {}))
        record["title_foreground"] = re.findall(r"LIVE_TEST title confirm \d+ foreground=(\w+)", trace)
    if scenario in targets:
        record.update(one_hp_samples=len(re.findall(r"LIVE_TEST combat distance=.* hp=1/",trace)),
                      guard="TOWER_BOSS_GUARD" in trace, model=model,npc=npc,hits=trace.count("LIVE_TEST strike"), incoming=trace.count("LIVE_TEST incoming"),
                      lethal_hits=trace.count("LIVE_TEST lethal"), regeneration=bool(re.search(r"LIVE_TEST effects .*\(962003[01],",trace)),
                      assisted=True, skipped_acts=3)
        if scenario == "7520":
            record["members"] = {
                n: {event: trace.count(f"LIVE_TEST triad {event} npc={n}") for event in ("hit", "incoming", "dead")}
                for n in trio
            }
    elif scenario == "detail":
        record.update(frames=sorted(f.name for f in root.glob("*.png")))
    elif scenario == "affinity":
        record.update(menu_open="LIVE_TEST affinity menu open" in trace,
                      frames=[f.name for f in root.glob("menu-*.png")])
    elif result == "pass":
        record.update(title="loaded", contract=0, gear=0, death="forced", retry_consumed=1)
    if trace and result != "test package mismatch" and not result.startswith("process "):
        head = re.search(r"LOG_CONTEXT .*? pid=(\d+) seq=1 ", trace)
        if head and f'log="{log}"' in trace and (hwnd := game_window(int(head[1]))):
            import win32api
            import win32event
            handle = win32api.OpenProcess(0x100000, False, int(head[1]))
            user.PostMessageW(hwnd, 16, 0, 0)
            record["closed"] = win32event.WaitForSingleObject(handle, 45000) == 0
    (root / "result.json").write_text(json.dumps(record), encoding="utf8")
    print(record)
    sys.exit(result not in ("pass", "captured") or not record.get("closed"))

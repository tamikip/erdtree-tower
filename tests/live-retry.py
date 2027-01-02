import ctypes as c
import json
import os
import re
import sys
import time
from pathlib import Path

from camp_trace import camp_failure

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
    if scenario == "4911":
        env["ERDTREE_TOWER_LOG_VERBOSE"] = "1"
    if env.get("TOWER_TEST_HEAP") == "auto":
        env.pop("ERDTREE_TOWER_NATIVE_HEAP", None)
    else:
        env["ERDTREE_TOWER_NATIVE_HEAP"] = "1" if env.get("TOWER_TEST_HEAP") == "game" else "0"
    env["PSModulePath"] = str(Path(os.environ["SystemRoot"]) / "System32/WindowsPowerShell/v1.0/Modules")
    win32process.CreateProcess(None, cmd, None, None, False, 0x08000400, env, str(root), info)
    return desktop


scenario = os.environ.get("TOWER_TEST_SCENARIO", "retry")
camp_scenarios = ("camp", "camp4", "mage4", "battlecamp")
trio = (75200020, 75300010, 75210000)
targets = {"nightlord":75802010, "dreglord":76100010, "4901":49010010, "7500":75000084,
           "7511":75110010, "7561":75610000, "7600":76000010, "7620":76200000, "7520":75200020}
deacons = {9380, 9381, 9382, 9383, 9385, 9386, 9387}
phase_models = {7910: 7900, 8671: 8670}
fx_models = deacons | {3709, 9431, 2500, 9190, 8580, 8500, 9400, 8540} | set(phase_models)
targets.update({str(m): (950000074 if m == 2500 else 987000000 + m) for m in fx_models})
targets["4911"] = 950000228
npc = targets.get(scenario, 0)
model = int(scenario) if scenario.isdecimal() else npc // 10000


def stance_checkpoint(s):
    hits = re.findall(
        rf"STANCE_TRACE hit npc={npc} count=1 prev=Some\(([\d.]+)\).*?raw=([\d.]+) final=([\d.]+).*?broken=false receive=\[(.*)\]", s)
    baseline = False
    for before, raw, final, rates in hits:
        before, raw, final = map(float, (before, raw, final))
        if not rates and before - raw >= 1 and raw == final:
            baseline = True
        if baseline and all(f"({effect}, " in rates for effect in (9620000, 9620001, 9660006, 9660007)):
            if final < raw < before and abs(before - final - 1) < 0.01:
                return "pass"
    return "incomplete: missing stance floor" if baseline else "incomplete: missing stance baseline"


def plague_checkpoint(s):
    actor = re.search(r"LIVE_TEST plague me=(.+) target=(.+)", s)
    before_poison, phase, poison = s.partition("LIVE_TEST plague poison phase")
    if not actor or not phase:
        return "plague: incomplete controls"
    hit = rf"LIVE_TEST plague hit damage=([1-9]\d*) source={re.escape(actor[1])} target={re.escape(actor[2])}"
    baseline, equipped, rot = before_poison.partition("LIVE_TEST plague equipped")
    burst = "WEAPON_MECHANIC plague burst"
    if not equipped or not re.search(hit + r"\n[^\n]*LIVE_TEST plague ms=.*?tier=None .*?status=\[\(\d+, 2, ", baseline) or burst in baseline:
        return "plague: invalid baseline"
    failures = []
    for label, part, state, bonus in [("rot", rot, 5, 450), ("poison", poison, 2, 300)]:
        contact = re.search(hit + rf"\n[^\n]*LIVE_TEST plague ms=.*?tier=Some\(3\).*?status=\[\(\d+, {state}, ", part)
        if not contact:
            failures.append(label + " missing hit on afflicted target")
            continue
        outcome = re.search(rf"{burst} damage=(\d+) remaining_dot=([1-9]\d*) bonus={bonus} max_hp=5000 boss=false fx={label} dispatched=true target={re.escape(actor[2])}", part)
        if not outcome:
            failures.append(label + (" wrong payout" if burst in part else " no detonation"))
            continue
        gap = part[contact.end():outcome.start()]
        if (part.count(burst) != 1 or outcome.start() < contact.end() or "LIVE_TEST plague ms=" in gap
                or "DUMMY_DAMAGE" in gap or int(outcome[1]) != int(outcome[2]) + bonus):
            failures.append(label + " unexpected trigger")
            continue
        meter = re.search(r"DUMMY_DAMAGE .*measured=(\d+)", part[outcome.end():])
        if not meter or int(meter[1]) != min(5000, int(contact[1]) + int(outcome[1])):
            failures.append(label + " meter mismatch")
    if not re.search(hit + r"\n[^\n]*LIVE_TEST plague ms=.*?tier=Some\(3\).*?status=\[\]", poison.partition(burst)[2]):
        failures.append("missing clean follow-up hit")
    return "plague: " + ", ".join(failures) if failures else "pass"


def checkpoint(s, completed=None):
    if re.search(r"LIVE_TEST title confirm \d+ foreground=true", s):
        return "foreground title input"
    if scenario in ("perf-vanilla", "perf-tower", "perf-stock-atlas"):
        if "LIVE_PERF result " in s:
            return "pass"
        return "sampling" if "LIVE_PERF warmup" in s else "boot"
    pos = 0
    for stage, pattern in [
        ("boot", r"Title BGM started"),
        ("title", r"LIVE_TEST title confirm \d+ foreground=false"),
        ("waiting for character", r"STATE player=Some\("),
        ("start run", "LIVE_TEST start seed=" + ("1798599598114742500" if scenario == "battlecamp" else "1798390521204986900")),
        ("contract", "LIVE_TEST contract " + ("2" if scenario == "battlecamp" else "0")),
        ("gear", "LIVE_TEST gear " + ("1" if scenario == "battlecamp" else "0")),
        ("grant", r"Item grant requested:"),
    ]:
        match = re.compile(pattern).search(s, pos)
        if not match:
            return stage
        pos = match.end()
        if completed is not None:
            completed[stage] = s[s.rfind("\n", 0, match.start()) + 1:match.start()].strip()
    if scenario == "orbs":
        if "LIVE_TEST orbs complete" in s:
            bursts = re.findall(r"ARMOR_PREFIX orb burst count=(\d+) dmg=(\d+) authority=true", s)
            if bursts != [("3", "480"), ("7", "1120")]:
                return "orbs: unexpected burst sequence"
            pebbles, _, heal = s.partition("LIVE_TEST orbs urgent heal")
            casts = re.compile(r"ARMOR_PREFIX orb cast .*?before=(\d+/\d+)")
            if casts.findall(pebbles) != [f"{i}/{cap}" for cap in (3, 7) for i in range(cap + 1)]:
                return "orbs: unexpected pebble cast sequence"
            if casts.findall(heal) != ["0/7"]:
                return "orbs: expected one urgent heal cast"
            active = re.search(r"LIVE_TEST orbs ms=(\d+) .* count=1/7 effects=\[\d+", heal)
            if not active:
                return "orbs: missing urgent heal stack"
            cleared = re.search(r"LIVE_TEST orbs ms=(\d+) .* count=0/7 effects=\[\]", heal[active.end():])
            if not cleared or not 19000 <= int(cleared[1]) - int(active[1]) <= 21000:
                return "orbs: expected stacks to expire after 20s"
            for cap in (3, 7):
                if not all(f"count={i}/{cap} " in pebbles for i in range(cap + 1)):
                    return "orbs: missing stack"
                if not re.search(rf"DUMMY_DAMAGE .* measured={cap*160} ", s):
                    return "orbs: missing damage"
            return "pass"
        return "measuring orbs" if "LIVE_TEST orbs ms=" in s else "enter camp"
    if scenario == "plague":
        if "LIVE_TEST plague complete" in s:
            return plague_checkpoint(s)
        return "measuring dummy" if "LIVE_TEST plague ms=" in s else "enter camp"
    if scenario == "battlecamp":
        markers = []
        for i, node in enumerate((0, 5), 1):
            markers.extend([f"LIVE_TEST visit {i} Monster node={node}", f"LIVE_TEST switch node={node} attempt=1",
                            "LIVE_TEST strike raw=", "VICTORY_HEAL class=Samurai", f"LIVE_TEST reward node={node} claim={2-i}"])
        markers.extend(["LIVE_TEST visit 3 Camp node=10", "Native room 10 arrived; event handshake received",
                        "LIVE_TEST portal 3 node=10", "LIVE_TEST camp complete"])
        for i, marker in enumerate(markers):
            idx = s.find(marker, pos)
            if idx < 0:
                return marker
            if completed is not None:
                completed[f"{i+1} {marker}"] = s[s.rfind("\n", 0, idx)+1:idx].strip()
            pos = idx + len(marker)
        return "pass"
    if scenario in ("camp", "camp4", "mage4"):
        if scenario != "camp":
            cls = "Prophet" if scenario == "camp4" else "Astrologer"
            spells = set(re.findall(r"STARTING_SPELL id=(\d+) grants=[012] in_bag=true", s))
            if f"CONTRACT class={cls}" not in s or re.search(r"(?:STARTING_SPELL|LIVE_TEST retained).*in_bag=false", s):
                return "starting spells missing"
            expected = {"6421", "6000", "6990"} if scenario == "camp4" else {"4000", "4070"}
            if not expected <= spells:
                return "starting spells missing"
        visits = ["Shop", "Camp"] if scenario != "camp" else ["Camp", "Shop"] * 4 + ["Camp"]
        for i, kind in enumerate(visits, 1):
            visit = re.search(rf"LIVE_TEST visit {i} {kind} node=(\d+)", s[pos:])
            if not visit:
                return f"visit {i}"
            pos += visit.end()
            for label, marker in [("arrival", f"Native room {visit[1]} arrived; event handshake received"),
                                  ("portal", f"LIVE_TEST portal {i} node={visit[1]}")]:
                idx = s.find(marker, pos)
                if idx < 0:
                    return f"{label} {i}"
                if completed is not None:
                    completed[f"{label} {i}"] = s[s.rfind("\n", 0, idx)+1:idx].strip()
                pos = idx + len(marker)
            if scenario != "camp":
                end = s.find("LIVE_TEST visit ", pos)
                retained = set(re.findall(r"LIVE_TEST retained spell=(\d+) in_bag=true", s[pos:end if end >= 0 else None]))
                if retained != spells:
                    return f"spell retention {i}"
        return "pass" if "LIVE_TEST camp complete" in s[pos:] else "return to map"
    if scenario in targets:
        for stage, pattern in [
            ("room" if model == 3709 else "finale", r"LIVE_TEST page act=2 node=\d+" if model == 3709 else "LIVE_TEST nightlord act=4 node=2"),
            ("activate", r"LIVE_TEST switch node=\d+ attempt=1" if model == 3709 else "LIVE_TEST switch node=2 attempt=1"),
            ("bound", rf"LIVE_TEST bound model={model} npc={npc} hp=[1-9]\d*/[1-9]\d*"),
            ("hit", r"LIVE_TEST strike raw=[1-9]\d* boosted=\d+"),
            *([("phase2", rf"LIVE_TEST bound model={phase_models[model]} npc={987000000 + phase_models[model]} hp=[1-9]\d*/[1-9]\d*"),
               ("phase2 hit", r"LIVE_TEST strike raw=[1-9]\d* boosted=\d+")] if model in phase_models else []),
            ("portal", "LIVE_TEST combat input stopped" if model == 3709 else "LIVE_TEST nightlord portal settle"),
            ("settle", "传送门已激活，交互后领取奖励" if model == 3709 else "LIVE_TEST nightlord result Won"),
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
    atlas = os.environ.get("TOWER_TEST_ATLAS") == "1"
    if os.environ.get("TOWER_TEST_WEAPON"):
        trace = (root / "tower-preview.log").read_text(encoding="utf-8-sig", errors="replace")
        if not re.search(r"LIVE_TEST weapon id=\d+ rolled=\d+ grant=Ok\(\(\)\) held=Some\([1-9]\d*\)", trace):
            return "weapon grant failed"
        for i, keys in enumerate(("10", "1000 1000 8000", "4000", "2", "2", "2", "2", "2")):
            if not press(keys):
                return "weapon detail input timeout"
            time.sleep(1)
            affinity_frame(hwnd, root / f"weapon-{i}.png")
        return "captured"
    selection = "1 1 8 8 4000" if atlas else "2 8 4000"
    for keys in ("10", "1000 1000 8000", selection):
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
    if atlas:
        for keys, label in (("4 4", "scalpel"), ("8 8 8", "shard")):
            if not press(keys):
                return "atlas switch timeout"
            time.sleep(1)
            affinity_frame(hwnd, root / f"{label}.png")
    return "captured" if len(list(root.glob("*.png"))) >= (19 if atlas else 17) else "missing frames"


def check_roll(log):
    samples = re.findall(r"LIVE_TEST roll ms=(\d+) anim=(-?\d+) load=([\d.]+) pos=([-\d.]+),([-\d.]+)", log)
    for cycle in range(4):
        hits = [(int(anim), float(load), float(x), float(z)) for ms, anim, load, x, z in samples
                if int(ms) // 4000 == cycle and 1900 <= int(ms) % 4000 < 3200]
        rolls = [(x, z) for anim, load, x, z in hits if
                 (cycle == 0 and load < .70 and anim in (27100, 27110)) or
                 (cycle > 0 and .70 <= load < 1 and anim == 27120)]
        if len(rolls) < 2:
            return f"missing roll animation {cycle + 1}"
        x0, z0 = rolls[0]
        if max((x-x0)**2 + (z-z0)**2 for x, z in rolls) < 1.0:
            return f"no roll movement {cycle + 1}"
    return "pass"


session_head = re.compile(r"^(?:LOG_CONTEXT )?\d{4}-\d\d-\d\dT\S+ pid=(\d+) seq=1 ", re.M)


def run(root):
    log = root / "tower-preview.log"
    menu_start = None
    frames = iter([1.8, 4.8, 7.8, 12.5])
    capture = next(frames)
    started = time.monotonic()
    deadline = started + (130 if scenario == "affinity" else 360)
    fx_frames = 0
    second_form = False
    stage = "boot"
    last = None
    exhausted = None
    low_since = None
    completed_at = None
    while time.monotonic() < deadline:
        s = log.read_text(encoding="utf-8-sig", errors="replace") if log.exists() else ""
        head = session_head.search(s)
        if not head or 'log="' not in s:
            if time.monotonic() > started + 90:
                return "incomplete: launcher"
            time.sleep(.2)
            continue
        if f'log="{log}"' not in s:
            return "test package mismatch"
        if scenario in camp_scenarios:
            crash = root / "crash-trace.txt"
            trace = crash.read_text(encoding="utf-8-sig", errors="replace") if crash.exists() else ""
            if failure := camp_failure(s[head.start():], trace, head[1]):
                return failure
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
        if scenario in ("camp4", "mage4") and re.search(r"(?:STARTING_SPELL|LIVE_TEST retained).*in_bag=false", s):
            return "spell missing from inventory"
        if "LIVE_TEST preparation failed" in s:
            return "preparation failed"
        stage = checkpoint(s)
        if scenario == "orbs" and hwnd and fx_frames < 1 and "count=7/7 " in s:
            try:
                affinity_frame(hwnd, root / "orbs.png")
            except Exception as exc:
                print("capture failed", exc)
            fx_frames += 1
        if scenario == "plague" and hwnd and os.environ.get("TOWER_TEST_PLAGUE_FRAMES") == "1":
            bursts = s.count("WEAPON_MECHANIC plague burst")
            if fx_frames < bursts * 3:
                try:
                    affinity_frame(hwnd, root / f"plague-{fx_frames:02}.png")
                except Exception as exc:
                    print("capture failed", exc)
                fx_frames += 1
        if model in phase_models and not second_form and f"LIVE_TEST bound model={phase_models[model]} " in s:
            second_form = True
            fx_frames = 0
        if model in fx_models and hwnd and "LIVE_TEST bound model=" in s and fx_frames < (60 if model in deacons or model in (8500, 9400, 8540) else 36):
            try:
                affinity_frame(hwnd, root / f"boss-{'p2-' if second_form else ''}{fx_frames:02}.png")
            except Exception as exc:
                print("capture failed", exc)
            fx_frames += 1
        if scenario == "roll":
            if "LIVE_TEST roll complete" in s:
                return check_roll(s)
            if hwnd and os.environ.get("TOWER_TEST_ROLL_FRAMES") == "1":
                samples = re.findall(r"LIVE_TEST roll ms=(\d+) anim=271[012]0", s)
                if samples and 2220 <= int(samples[-1]) % 4000 < 2600:
                    frame = root / f"roll-{int(samples[-1]):05}.png"
                    if not frame.exists():
                        affinity_frame(hwnd, frame)
        if scenario == "detail" and "LIVE_TEST detail shield" in s:
            if os.environ.get("TOWER_TEST_ATLAS") == "1" and "LIVE_TEST atlas weapons Ok(())" not in s:
                return "atlas item grant failed"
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
            if scenario == "4911" and stage == "pass":
                return stance_checkpoint(s)
            if scenario == "7520" and stage == "pass":
                for n in trio:
                    for event in ("hit","dead"):
                        if f"LIVE_TEST triad {event} npc={n}" not in s:
                            return f"incomplete: {n} missing {event}"
            if scenario == "3709" and stage == "pass":
                opening = s.partition("LIVE_TEST bound model=3709 ")[2].partition("LIVE_TEST strike")[0]
                if os.environ.get("TOWER_TEST_MAELSTROM") == "1":
                    if not all(f"LIVE_TEST vortex bullet={b} " in s for b in (10603112,10603113)):
                        return "incomplete: missing Maelstrom emitter or child"
                    if not re.search(r"LIVE_TEST vortex bullet=10603112 ms=\d+ anim=547045[01]11\b", s):
                        return "incomplete: no Maelstrom emitter on tap release"
                    distances = re.findall(r"LIVE_TEST combat distance=([\d.]+)", opening)
                    if "LIVE_TEST vortex bullet=10603113 " not in opening or not distances or float(distances[-1]) <= 4:
                        return "incomplete: no ranged Maelstrom damage"
                elif not re.search(r"LIVE_TEST incoming raw=[1-9]\d* boss=true", opening):
                    return "incomplete: no High Page attack landed before first strike"
            if scenario == "9431" and stage == "pass" and not re.search(r"LIVE_TEST incoming raw=\d+ boss=true", s):
                return "incomplete: no Corvian attack landed"
            if scenario == "7620" and stage == "pass":
                phase = s.partition("HARMONIA_7V Phase 2")[2]
                if not phase:
                    return "incomplete: missing phase 2"
                samples = re.findall(r"LIVE_TEST combat distance=.* hp=(\d+)/(\d+)", phase)
                if len(samples) < 3 or any(int(hp)*2 > int(cap) for hp, cap in samples[:5]):
                    return "incomplete: short phase 2 or health reset"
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
        if stage == "pass" and model in fx_models and model != 3709:
            returned = s.partition("LIVE_TEST nightlord result Won")[2]
            if not re.search(r"LOAD_TRACE .*stage=room_ready end=true .*player=(?:0b0a0000/alive|Some\(\(185204736, false\)\)) .*grounded=true", returned):
                stage = "return to hub"
            else:
                completed_at = completed_at or time.monotonic()
                if time.monotonic() - completed_at < 3:
                    stage = "hub observation"
        if stage == "pass" and scenario in camp_scenarios:
            completed_at = completed_at or time.monotonic()
            if time.monotonic() - completed_at < 10:
                stage = "post-route observation"
        if stage.startswith(("plague: ", "orbs: ")) or stage in ("pass", "wrong retry count", "foreground title input"):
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
    if scenario in ("affinity","detail","roll","plague","orbs"):
        user.SetProcessDPIAware()
    desktop = launch(root)
    result = run(root)
    record = {scenario: result, "desktop": root.name, "loader": os.environ.get("TOWER_TEST_LOADER", "ME3"),
              "heap": os.environ.get("TOWER_TEST_HEAP", "loader")}
    log = root / "tower-preview.log"
    trace = ""
    if log.exists():
        trace = log.read_text(encoding="utf-8-sig", errors="replace")
        record["plugins"] = re.findall(r"PLUGINS loaded=([^\r\n]+)", trace)
        launch_log = root / "launch.out"
        if launch_log.exists() and record["loader"] == "ME3":
            data = launch_log.read_bytes()
            args = data.decode("utf-16" if data.startswith(b"\xff\xfe") else "utf-8", errors="replace")
            if "ME3 arguments:" in args:
                record["effective_heap"] = "game" if "--no-mem-patchtrue" in "".join(args.split()) else "loader"
        if record["loader"] == "YAFSML":
            config = root / "yafsml.launch.ini"
            if config.is_file():
                ini = config.read_text(encoding="utf-8-sig")
                settings = re.findall(r"(?m)^patch_mem(?:_dedicated_heap)?=([01])$", ini)
                if settings in (["0", "0"], ["1", "1"]):
                    record["effective_heap"] = "game" if settings[0] == "0" else "loader"
        checkpoint(trace, record.setdefault("completed", {}))
        record["title_foreground"] = re.findall(r"LIVE_TEST title confirm \d+ foreground=(\w+)", trace)
    if scenario in targets:
        record["combat_samples"] = re.findall(r"LIVE_PERF fight (.*)", trace)
        record.update(one_hp_samples=len(re.findall(r"LIVE_TEST combat distance=.* hp=1/",trace)),
                      guard="TOWER_BOSS_GUARD" in trace, model=model,npc=npc,hits=trace.count("LIVE_TEST strike"), incoming=trace.count("LIVE_TEST incoming"),
                      lethal_hits=trace.count("LIVE_TEST lethal"), regeneration=bool(re.search(r"LIVE_TEST effects .*\(962003[01],",trace)),
                      assisted=True, skipped_acts=1 if model == 3709 else 3)
        if scenario == "7520":
            record["members"] = {
                n: {event: trace.count(f"LIVE_TEST triad {event} npc={n}") for event in ("hit", "incoming", "dead")}
                for n in trio
            }
    elif scenario in ("perf-vanilla", "perf-tower", "perf-stock-atlas"):
        record["samples"] = re.findall(r"LIVE_PERF result (.*)", trace)
    elif scenario == "roll":
        record.update(samples=re.findall(r"LIVE_TEST roll ms=(.*)", trace),
                      frames=sorted(f.name for f in root.glob("roll-*.png")))
    elif scenario == "detail":
        record.update(frames=sorted(f.name for f in root.glob("*.png")))
    elif scenario == "affinity":
        movie = root / "loader/affinity/KnowYourAffinity.log"
        profile = root / ("yafsml.launch.ini" if record["loader"] == "YAFSML" else "preview.launch.me3")
        config = profile.read_text(encoding="utf-8-sig").replace("\\", "/").lower() if profile.exists() else ""
        record.update(menu_open="LIVE_TEST affinity menu open" in trace,
                      movie_loaded=movie.exists() and b"Movie opened, ours handed over" in movie.read_bytes(),
                      builtin_only=config.count("knowyouraffinity.dll") == 1 and "/loader/affinity/knowyouraffinity.dll" in config and "er_fast_load.dll" not in config,
                      reveals=re.findall(r"LIVE_FADE count=(\d+) reveal=0\.375", trace),
                      frames=[f.name for f in root.glob("menu-*.png")])
        if result == "pass" and not all(record[key] for key in ("movie_loaded", "builtin_only", "reveals")):
            record[scenario] = result = "builtin verification failed"
    elif scenario == "orbs":
        record.update(bursts=re.findall(r"ARMOR_PREFIX orb burst (.*)", trace),
                      meter=re.findall(r"DUMMY_DAMAGE .* measured=(\d+)", trace))
    elif scenario == "plague":
        record.update(contacts=re.findall(r"LIVE_TEST plague hit (.*)", trace),
                      bursts=re.findall(r"WEAPON_MECHANIC plague burst (.*)", trace),
                      meter=re.findall(r"DUMMY_DAMAGE (.*)", trace))
    elif scenario in camp_scenarios:
        record.update(visits=re.findall(r"LIVE_TEST visit (.*)", trace),
                      grants=re.findall(r"STARTING_SPELL (.*)", trace),
                      retained=re.findall(r"LIVE_TEST retained (.*)", trace))
    elif result == "pass":
        record.update(title="loaded", contract=0, gear=0, death="forced", retry_consumed=1)
    if trace and result != "test package mismatch" and not result.startswith("process "):
        head = session_head.search(trace)
        if head and f'log="{log}"' in trace and (hwnd := game_window(int(head[1]))):
            import win32api
            import win32event
            handle = win32api.OpenProcess(0x101000, False, int(head[1]))
            record["close_requested_at"] = time.time()
            user.PostMessageW(hwnd, 16, 0, 0)
            record["closed"] = win32event.WaitForSingleObject(handle, 45000) == 0
            if record["closed"]:
                import win32process
                code = win32process.GetExitCodeProcess(handle) & 0xffffffff
                record["exit_code"] = f"0x{code:08x}"
                record["clean_exit"] = code == 0
    (root / "result.json").write_text(json.dumps(record), encoding="utf8")
    print(record)
    sys.exit(result not in ("pass", "captured") or not record.get("clean_exit"))

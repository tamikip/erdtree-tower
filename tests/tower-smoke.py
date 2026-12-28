"""Read a Tower compact log, or launch an offline ME3 title smoke test."""
import argparse
import datetime as dt
import json
from pathlib import Path
import re
import subprocess
import time


def inspect(text):
    sessions = list(re.finditer(r"^LOG_CONTEXT (\S+) pid=(\d+) seq=1 ", text, re.M))
    if not sessions:
        return {"error": "missing compact session start"}
    head = sessions[-1]
    result = dict(start=head[1], pid=int(head[2]), title=False, health_after_title=0,
                  hub=False, combat_ready=0, waiting_center=[], timeouts=[], stalls=0)
    retry = None
    for line in text[head.end():].splitlines():
        if "Title info applied" in line:
            result["title"] = True
        if result["title"] and "HEALTH render=ok task=ok" in line:
            result["health_after_title"] += 1
        if "HEALTH " in line and "stalled=true" in line:
            result["stalls"] += 1
        if "Native room 0 arrived; event handshake received" in line:
            result["hub"] = True
        if m := re.search(r"TOWER_RETRY automatic return node=(\d+)", line):
            retry = int(m[1])
        if m := re.search(r"LOAD_TRACE elapsed_ms=(\d+) stage=(\w+) end=true", line):
            if m[2] == "combat_ready":
                result["combat_ready"] += 1
            elif m[2] == "waiting_center":
                result["waiting_center"].append(dict(ms=int(m[1]), retry_node=retry))
            elif m[2] != "room_ready":
                result["timeouts"].append(dict(ms=int(m[1]), stage=m[2], retry_node=retry))
            retry = None
    return result


def game_pid():
    output = subprocess.check_output(["powershell.exe", "-NoProfile", "-Command",
        "(Get-Process eldenring -ErrorAction SilentlyContinue).Id; exit 0"], text=True)
    return int(output) if output.strip() else None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("package", type=Path)
    parser.add_argument("--launch", action="store_true", help="start offline ME3, leave game running")
    args = parser.parse_args()
    root = args.package.resolve()
    log = root / "tower-preview.log"
    if args.launch:
        profile = (root / "preview.me3").read_text(encoding="utf-8-sig")
        if game_pid() or not re.search(r"(?m)^start_online\s*=\s*false\s*$", profile):
            parser.error("requires offline profile and no running game")
        start = time.time()
        launcher = subprocess.Popen(["powershell.exe", "-NoProfile", "-ExecutionPolicy",
            "Bypass", "-File", str(root / "Launch-Preview.ps1"), "-Loader", "ME3"],
            cwd=root, creationflags=subprocess.CREATE_NO_WINDOW)
        deadline = time.monotonic() + 180
        pid = None
    while True:
        result = inspect(log.read_text(encoding="utf-8-sig", errors="replace") if log.exists() else "")
        if not args.launch:
            break
        current = game_pid()
        if pid and current != pid:
            result = {"error": "game exited during test", "pid": pid}
            break
        pid = current
        if not pid and launcher.poll() not in (0, None):
            result = {"error": "launcher failed", "code": launcher.returncode}
            break
        if pid and result.get("pid") == pid and dt.datetime.fromisoformat(
                result["start"].replace("Z", "+00:00")).timestamp() >= start:
            if result["stalls"] or result["timeouts"] or result["health_after_title"] >= 3:
                break
        if time.monotonic() >= deadline:
            result = {"error": "no verified title within 180 seconds", "pid": pid}
            break
        time.sleep(3)
    print(json.dumps(result, indent=2))
    if "error" in result or result["health_after_title"] < 3 or result["timeouts"] or result["stalls"]:
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

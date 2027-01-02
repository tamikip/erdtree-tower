"""Offline checks for service-room loading, also used by live-retry."""

from datetime import datetime
import re


_SITES = {0x11B2F1A, 0x251FF2B}
_SESSION = re.compile(r"^(?:LOG_CONTEXT )?(\d{4}-\d\d-\d\dT\S+) pid=(\d+) seq=1 ", re.M)
_ROOM = re.compile(r"Native room (\d+)(?:: [^\r\n,]+, block=([0-9a-f]+)| arrived; event handshake received)"
                   r"|SEAMLESS_SESSION [^\r\n]*?\bprotocol=(\w+)|(?:Hub warp requested once: from=0x2d000000)|BGM start:", re.I)


def _millis(head):
    return int(datetime.fromisoformat(head[1].replace("Z", "+00:00")).timestamp() * 1000)


def camp_failure(log, trace, pid):
    heads = list(_SESSION.finditer(log))
    first = after = None
    if heads:
        index = next((i for i in reversed(range(len(heads))) if int(heads[i][2]) == int(pid)), None)
        if index is None:
            return None
        first = _millis(heads[index])
        end = None
        if index + 1 < len(heads):
            end = heads[index + 1].start()
            after = _millis(heads[index + 1])
        log = log[heads[index].start():end]
    for entry in re.split(r"(?m)^(?=\[unix_ms=\d+\] )", trace):
        if "EXCEPTION " not in entry:
            continue
        when = re.match(r"\[unix_ms=(\d+)\]", entry)
        if first is not None and (not when or int(when[1]) < first or (after is not None and int(when[1]) >= after)):
            continue
        owner = re.search(r"\bpid=(\d+)\b", entry)
        if not owner or int(owner[1]) != int(pid):
            continue
        site = re.search(r"\bsite=eldenring\.exe\+0x([0-9a-f]+)\b", entry, re.I)
        if site and int(site[1], 16) in _SITES:
            return f"camp crash signature 0x{site[1].lower()}"
    waiting = None
    reloading = False
    for event in _ROOM.finditer(log):
        node, block, protocol = event.groups()
        if protocol:
            reloading = protocol in ("WaitReloadWait", "WaitReload", "WaitReload2", "WaitReentryToMap")
        elif event[0].startswith("Hub warp"):
            if reloading:
                return "camp return during session reload"
            waiting = None
        elif block:
            waiting = node if int(block, 16) == 0x2D000000 else None
        elif node:
            if node == waiting:
                waiting = None
        elif waiting is not None:
            return f"camp music before arrival node={waiting}"
    return None

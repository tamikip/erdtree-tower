import unittest

from camp_trace import camp_failure


class CampTraceTest(unittest.TestCase):
    def test_only_the_current_session_and_fault_site_count(self):
        for addr in ("251ff2b", "11b2f1a"):
            crash = f"[unix_ms=9] EXCEPTION site=eldenring.exe+0x{addr} access=write\n  schema=2 pid=22 task_tid=1\n"
            self.assertEqual(camp_failure("", crash, 22), "camp crash signature 0x" + addr)
            self.assertIsNone(camp_failure("", crash + "[unix_ms=10] CRASH_TRACE installed pid=2", 2))
            self.assertIsNone(camp_failure("", crash.replace("site=", "stack="), 22))

    def test_wait_for_the_right_handshake_on_every_visit(self):
        camp = "Native room 12: Camp, block=2d000000\n"
        ready = "Native room 12 arrived; event handshake received\n"
        play = "BGM start: id=1"
        self.assertIsNone(camp_failure(camp + ready + play, "", 1))
        self.assertIsNone(camp_failure(camp + "Native room 0: Hub, block=b0a0000\n" + play, "", 1))
        self.assertEqual(camp_failure(camp + ready + camp + ready.replace("12", "9") + play, "", 1),
                         "camp music before arrival node=12")

    def test_limit_trace_and_music_to_last_session_for_reused_pid(self):
        def head(sec, pid):
            return f"LOG_CONTEXT 1970-01-01T00:00:{sec:02}.000Z pid={pid} seq=1 uptime_ms=0\n"
        def crash(ms):
            return f"[unix_ms={ms}] EXCEPTION site=eldenring.exe+0x251ff2b\n  schema=2 pid=22\n"
        early = "Native room 12: Camp, block=2d000000\nBGM start: id=1\n"
        log = head(1, 22) + early + head(5, 22) + head(8, 33) + early
        self.assertIsNone(camp_failure(log, crash(4999) + crash(8000), 22))
        self.assertIsNone(camp_failure(log, crash(6000), 44))
        self.assertEqual(camp_failure(log, crash(5000), 22), "camp crash signature 0x251ff2b")
        self.assertEqual(camp_failure(log, "", 33), "camp music before arrival node=12")

    def test_camp_departure_during_reload(self):
        reload = "SEAMLESS_SESSION lobby=None protocol=WaitReload2 players=0 host=0\n"
        warp = "Hub warp requested once: from=0x2d000000 target=0x0b0a0000"
        self.assertEqual(camp_failure(reload + warp, "", 22), "camp return during session reload")
        self.assertIsNone(camp_failure(reload + reload.replace("WaitReload2", "Ingame") + warp, "", 22))
        self.assertIsNone(camp_failure(reload + warp.replace("2d000000", "2d010000"), "", 22))

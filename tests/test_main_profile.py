import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'distribution'))
import main_profile as profile


def write(path, data=b'fixture'):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)


class MainProfile(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.stage = Path(tmp.name) / 'stage'
        self.source = Path(tmp.name) / 'source'
        self.native = 'erdtree_tower_preview_v156.dll'
        for name in (self.native, 'tower_transmog.dll', 'Launch-Preview.ps1', 'Tower-Loader.ps1',
                     'loader/bin/me3.exe', 'scene-assets/regulation.bin'):
            write(self.stage / name)
        for name in profile.METADATA:
            write(self.source / name)
        for name in profile.REQUIRED:
            write(self.source / 'scene-assets' / name)
        for root in (self.stage, self.source):
            write(root / 'scene-assets/arenas-resources.txt', b'room.dcx|1|af63dc4c8601ec8c\n')
            write(root / 'scene-assets/room.dcx', b'a')
        write(self.source / 'pack.id', profile.MAIN.encode())
        write(self.source / 'main.sha256', profile.digest(self.stage / 'scene-assets/regulation.bin').encode())

    def test_isolated_main(self):
        for name in ('erdtree_tower_preview_v145.dll', self.native, 'tower-options.ini', 'player.sl2',
                     'scene-assets/YAFSML.log', 'scene-assets/.zz', 'scene-assets/notes.bak'):
            write(self.source / name, b'private')
        profile.stage_main(self.source, self.stage, self.native)
        target = self.stage / 'expansions' / profile.MAIN
        self.assertEqual(list(target.parent.iterdir()), [target])
        self.assertEqual((target / self.native).read_bytes(), b'fixture')
        self.assertTrue((target / 'scene-assets/affix-v2-catalog.txt').exists())
        self.assertFalse(any(f.read_bytes() == b'private' for f in target.rglob('*') if f.is_file()))
        text = (target / 'preview.me3').read_text('utf8')
        for token in ('start_online = false', 'ER_TOWER_ERC.sl2', self.native):
            self.assertIn(token, text)

    def test_wrong_base_or_profile(self):
        for name in ('pack.id', 'main.sha256'):
            path = self.source / name
            original = path.read_bytes()
            write(path, b'wrong')
            with self.assertRaises(ValueError):
                profile.stage_main(self.source, self.stage, self.native)
            write(path, original)

    def test_bad_arena(self):
        write(self.source / 'scene-assets/room.dcx', b'b')
        with self.assertRaisesRegex(ValueError, 'Arena fingerprint'):
            profile.stage_main(self.source, self.stage, self.native)

    def test_incomplete(self):
        write(self.source / 'scene-assets/regulation.bin', b'')
        with self.assertRaisesRegex(ValueError, 'Incomplete'):
            profile.stage_main(self.source, self.stage, self.native)

    def test_compact_paths(self):
        main = f'expansions/{profile.MAIN}/scene-assets/chr/c0010.chrbnd.dcx'
        base = 'scene-assets/chr/c0010.chrbnd.dcx'
        for name in (main, base):
            write(self.stage / name)
        for bad in (main, '../outside.dcx', 'scene-assets/../outside.dcx', 'scene-assets/regulation.bin',
                    'scene-assets/chr/c0000.behbnd.dcx', 'expansions/shs/scene-assets/chr/c0010.chrbnd.dcx'):
            with self.assertRaises(ValueError):
                profile.remove_verified_assets(self.stage, {'Files': [{'Paths': [main, bad]}]})
            self.assertTrue((self.stage / main).is_file())
        with self.assertRaises(ValueError):
            profile.remove_verified_assets(self.stage, {'Files': [{'Paths': [base]}]})
        profile.remove_verified_assets(self.stage, {'Files': [{'Paths': [main, base]}]})
        for name in (main, base):
            self.assertFalse((self.stage / name).exists())
        self.assertTrue((self.stage / 'scene-assets/regulation.bin').is_file())

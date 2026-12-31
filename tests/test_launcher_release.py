from hashlib import sha256
from pathlib import Path
import sys
import tempfile
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'distribution'))
from release_pack import build
from package_launcher import build_update, stage_coop_defaults


class LauncherReleaseTests(unittest.TestCase):
    def test_launcher_only_release_preserves_mod_and_reuses_blobs(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            stage = root / 'old'
            stage.mkdir()
            (stage / 'mod.dll').write_bytes(b'unchanged game content')
            (stage / 'ErdtreeTowerLauncher.exe').write_bytes(b'old launcher')
            old = build(stage, 96, root / 'v96', display_version='1.0.0')
            fresh = root / 'launcher'
            fresh.mkdir()
            (fresh / 'ErdtreeTowerLauncher.exe').write_bytes(b'new launcher')
            (fresh / 'Tower-Loader.ps1').write_bytes(b'loader bridge')
            (fresh / 'loader/yafsml').mkdir(parents=True)
            (fresh / 'loader/yafsml/YAFSML.exe').write_bytes(b'yafsml')
            (fresh / 'loader/affinity').mkdir(parents=True)
            (fresh / 'loader/affinity/KnowYourAffinity.dll').write_bytes(b'affinity')
            result = build_update(fresh, root / 'v96/tower-release.json', 97, '1.1.1', root / 'v97')
            old_mod = next(f for f in old['files'] if f['path'] == 'mod.dll')
            self.assertIn(old_mod, result['files'])
            self.assertEqual(old['blobs'][old_mod['sha256']], result['blobs'][old_mod['sha256']])
            self.assertEqual('1.0.0', result['displayVersion'])
            self.assertEqual('1.1.1', result['launcherVersion'])
            self.assertEqual('launcher', result['updateKind'])
            self.assertEqual(97, result['version'])
            self.assertTrue(any(f['path'] == 'Tower-Loader.ps1' for f in result['files']))
            self.assertTrue(any(f['path'] == 'loader/yafsml/YAFSML.exe' for f in result['files']))
            self.assertTrue(any(f['path'] == 'loader/affinity/KnowYourAffinity.dll' for f in result['files']))

    def test_client_only_preserves_loader_scripts_and_rejects_non_client_changes(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            stage = root / 'stage'
            stage.mkdir()
            (stage / 'Start-Tower.ps1').write_bytes(b'old script')
            (stage / 'ErdtreeTowerLauncher.exe').write_bytes(b'old')
            old = build(stage, 156, root / 'old', channel='beta')
            previous = root / 'old/tower-release.json'
            (stage / 'ErdtreeTowerLauncher.exe').write_bytes(b'new')
            with self.assertRaises(ValueError):
                build_update(stage, previous, 157, '1.9.17', root / 'bad', client_only=True)
            (stage / 'Start-Tower.ps1').unlink()
            result = build_update(stage, previous, 157, '1.9.17', root / 'new', client_only=True)
            self.assertEqual('beta', result['channel'])
            script = next(f for f in old['files'] if f['path'] == 'Start-Tower.ps1')
            self.assertIn(script, result['files'])
            self.assertEqual(old['blobs'][script['sha256']], result['blobs'][script['sha256']])

    def test_launcher_upgrade_replaces_both_coop_defaults(self):
        project = Path(__file__).resolve().parents[1]
        defaults = ('seamless-preset.ini', 'SeamlessCoop/default.ini')
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            stage = root / 'stage'
            (stage / 'SeamlessCoop').mkdir(parents=True)
            (stage / 'ErdtreeTowerLauncher.exe').write_bytes(b'launcher')
            for name in defaults:
                (stage / name).write_bytes(b'[SCALING]\nenemy_health_scaling = 100\n')
            build(stage, 96, root / 'old')
            stage_coop_defaults(project, stage)
            result = build_update(stage, root / 'old/tower-release.json', 97, '1.1.1', root / 'new')
            for name in defaults:
                hashes = [f['sha256'] for f in result['files'] if f['path'] == name]
                self.assertEqual(hashes, [sha256((project / name).read_bytes()).hexdigest()])
                self.assertEqual(result['blobs'][hashes[0]]['tag'], 'v97')

    def test_rejects_non_launcher_payload_and_reused_version(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            stage = root / 'stage'
            stage.mkdir()
            (stage / 'mod.dll').write_bytes(b'game')
            build(stage, 96, root / 'old')
            with self.assertRaises(ValueError):
                build_update(stage, root / 'old/tower-release.json', 97, '1.1.1', root / 'bad')
            (stage / 'mod.dll').unlink()
            (stage / 'ErdtreeTowerLauncher.exe').write_bytes(b'launcher')
            with self.assertRaises(ValueError):
                build_update(stage, root / 'old/tower-release.json', 96, '1.1.1', root / 'bad2')


if __name__ == '__main__':
    unittest.main()

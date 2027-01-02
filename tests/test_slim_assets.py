import hashlib
import importlib.util
import json
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import zlib
from unittest.mock import patch

spec = importlib.util.spec_from_file_location('slim_assets', Path(__file__).resolve().parents[1] / 'distribution/slim_assets.py')
slim = importlib.util.module_from_spec(spec)
with patch.object(sys, 'path', [str(Path(spec.origin).parent), *sys.path]):
    spec.loader.exec_module(slim)


class SlimAssets(unittest.TestCase):
    @staticmethod
    def mock_project(root):
        project = root / 'source/project'
        sf = root / 'work/SoulsFormats/SoulsFormats/SoulsFormats.csproj'
        sf.parent.mkdir(parents=True)
        sf.touch()
        return project

    @staticmethod
    def detail_recipes(command):
        output = Path(command[-3])
        output.mkdir()
        for quality in ('hi', 'low'):
            for suffix in ('dt', 'hd'):
                (output / f'ember-{quality}-{suffix}.patch').write_bytes(b'detail')

    def exercise(self, failure, english=False):
        with tempfile.TemporaryDirectory(prefix='tower-slim-test-') as directory:
            root = Path(directory)
            project, stage, game = self.mock_project(root), root / 'stage', root / 'game'
            (project / 'licenses').mkdir(parents=True)
            (project / 'licenses/bcdec.txt').write_text('license')
            icon_bytes = b'\x12\x34\x56\xff' * 25600
            icon_root = stage / 'scene-assets/reward-icons'
            icon_root.mkdir(parents=True)
            for icon in (123, 456, 990000):
                (icon_root / f'{icon}.rgba').write_bytes(icon_bytes)
            targets=(*slim.TARGETS,slim.ENGLISH_THEME) if english else slim.TARGETS
            low_files = ('menu/low/01_common.tpf.dcx', 'menu/low/01_common.sblytbnd.dcx', 'locales/en-US/menu/low/01_common.tpf.dcx')
            targets += tuple(p for p in low_files if p.endswith('.tpf.dcx'))
            for relative in (*targets, low_files[1]):
                path = stage / 'scene-assets' / relative
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(relative.encode())

            def run(command, **kwargs):
                if command[-1] == 'ember-detail-recipes':
                    self.detail_recipes(command)
                elif command[-1] == 'slim-assets':
                    folder = stage / 'asset-patches'
                    folder.mkdir()
                    manifest = {'Files': [{'Path': p, 'TargetHash': hashlib.sha256(p.encode()).hexdigest()} for p in targets]}
                    for i, entry in enumerate(manifest['Files']):
                        entry['Patch'] = f'file-{i}.patch'
                        data = entry['Path'].encode()
                        encoder = zlib.compressobj(wbits=-15)
                        patch_data = encoder.compress(b'\0' + len(data).to_bytes(4, 'little') + data) + encoder.flush()
                        (folder / entry['Patch']).write_bytes(patch_data)
                    manifest['Icons'] = [{'Id': 123, 'Sha256': hashlib.sha256(icon_bytes).hexdigest()}]
                    (folder / 'manifest.json').write_text(json.dumps(manifest))
                elif 'build' in command:
                    folder = Path(command[-1]); folder.mkdir(exist_ok=True)
                    for name in ('Tower.AssetRestore.exe', 'Tower.AssetRestore.exe.config'):
                        (folder / name).write_bytes(b'helper')
                else:
                    if failure == 'runtime':
                        raise subprocess.CalledProcessError(1, command)
                    for relative in targets:
                        path = Path(command[1]) / 'scene-assets' / relative
                        path.parent.mkdir(parents=True, exist_ok=True)
                        path.write_bytes(b'wrong' if failure == 'hash' else relative.encode())
                    path = Path(command[1]) / 'scene-assets/reward-icons/123.rgba'
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_bytes(b'wrong' if failure == 'icon' else icon_bytes)

            def codec(project, folder):
                folder.mkdir(parents=True)
                path = folder / 'Tower.IconCodec.dll'
                path.write_bytes(b'codec')
                return path

            with patch.object(slim.subprocess, 'run', side_effect=run), patch.object(slim, 'build_icon_codec', side_effect=codec):
                if failure:
                    with self.assertRaises((ValueError, subprocess.CalledProcessError)):
                        slim.prepare(project, stage, game)
                    for relative in targets:
                        self.assertEqual((stage / 'scene-assets' / relative).read_bytes(), relative.encode())
                    self.assertFalse((stage / 'asset-mode.txt').exists())
                    for relative in low_files:
                        self.assertTrue((stage / 'scene-assets' / relative).exists())
                    self.assertEqual((icon_root / '123.rgba').read_bytes(), icon_bytes)
                else:
                    slim.prepare(project, stage, game)
                    for relative in targets:
                        self.assertFalse((stage / 'scene-assets' / relative).exists())
                    self.assertEqual((stage / 'asset-mode.txt').read_text().strip(), 'local-v1')
                    self.assertTrue((stage / 'Tower.AssetRestore.exe').exists())
                    self.assertEqual((stage / 'scene-assets' / low_files[1]).read_bytes(), low_files[1].encode())
                    manifest = json.loads((stage / 'asset-patches/manifest.json').read_text())
                    self.assertEqual({f['Path'] for f in manifest['Files']}, set(targets))
                    self.assertTrue(manifest['EmberDetailIcons'])
                    self.assertEqual(len(list((stage / 'asset-patches').glob('ember-*.patch'))), 4)
                    self.assertFalse((icon_root / '123.rgba').exists())
                    self.assertEqual((icon_root / '456.rgba').read_bytes(), icon_bytes)
                    self.assertEqual((icon_root / '990000.rgba').read_bytes(), icon_bytes)

    def test_removes_only_verified_full_assets(self): self.exercise(None)
    def test_generation_failure_preserves_full_assets(self): self.exercise('runtime')
    def test_wrong_output_hash_preserves_full_assets(self): self.exercise('hash')
    def test_wrong_icon_hash_preserves_full_assets(self): self.exercise('icon')
    def test_english_theme_is_reconstructed_instead_of_shipping_base_assets(self): self.exercise(None,english=True)
    def test_english_reconstruction_failure_preserves_assets(self): self.exercise('hash',english=True)

    def test_fast_compression_state_verification_accepts_valid_and_rejects_tampered(self):
        for tamper in (False, True):
            with tempfile.TemporaryDirectory(prefix='tower-slim-fast-') as directory:
                root = Path(directory)
                project, stage, game = self.mock_project(root), root / 'stage', root / 'game'
                (project / 'licenses').mkdir(parents=True)
                (project / 'licenses/bcdec.txt').write_text('license')
                icon_bytes = b'\x12\x34\x56\xff' * 25600
                icon_root = stage / 'scene-assets/reward-icons'
                icon_root.mkdir(parents=True)
                (icon_root / '123.rgba').write_bytes(icon_bytes)
                for relative in slim.TARGETS:
                    path = stage / 'scene-assets' / relative
                    path.parent.mkdir(parents=True, exist_ok=True)
                    path.write_bytes(b'DCX\x00level6-' + relative.encode())

                def run(command, **kwargs):
                    if command[-1] == 'ember-detail-recipes':
                        self.detail_recipes(command)
                    elif command[-1] == 'slim-assets':
                        folder = stage / 'asset-patches'
                        folder.mkdir()
                        manifest = {
                            'Files': [
                                {
                                    'Path': p,
                                    'DecodedHash': hashlib.sha256((b'decoded-' + p.encode())).hexdigest(),
                                    'TargetHash': hashlib.sha256((b'DCX\x00level6-' + p.encode())).hexdigest(),
                                }
                                for p in slim.TARGETS
                            ],
                            'Icons': [{'Id': 123, 'Sha256': hashlib.sha256(icon_bytes).hexdigest()}],
                        }
                        (folder / 'manifest.json').write_text(json.dumps(manifest))
                    elif 'build' in command:
                        folder = Path(command[-1]); folder.mkdir(exist_ok=True)
                        for name in ('Tower.AssetRestore.exe', 'Tower.AssetRestore.exe.config'):
                            (folder / name).write_bytes(b'helper')
                    else:
                        val = Path(command[1])
                        state_files = []
                        for relative in slim.TARGETS:
                            rebuilt = b'DCX\x00level2-' + relative.encode()
                            path = val / 'scene-assets' / relative
                            path.parent.mkdir(parents=True, exist_ok=True)
                            path.write_bytes(b'DCX\x00tampered' if tamper else rebuilt)
                            state_files.append({
                                'Path': relative,
                                'DecodedHash': hashlib.sha256((b'decoded-' + relative.encode())).hexdigest(),
                                'FileHash': hashlib.sha256(rebuilt).hexdigest(),
                                'CompressionLevel': 2,
                            })
                        (val / 'asset-patches/.restore-state.json').write_text(json.dumps({'Version': 1, 'Files': state_files}))
                        icon_out = val / 'scene-assets/reward-icons/123.rgba'
                        icon_out.parent.mkdir(parents=True, exist_ok=True)
                        icon_out.write_bytes(icon_bytes)

                def codec(project, folder):
                    folder.mkdir(parents=True)
                    path = folder / 'Tower.IconCodec.dll'
                    path.write_bytes(b'codec')
                    return path

                with patch.object(slim.subprocess, 'run', side_effect=run), patch.object(slim, 'build_icon_codec', side_effect=codec):
                    if tamper:
                        with self.assertRaises(ValueError):
                            slim.prepare(project, stage, game)
                    else:
                        slim.prepare(project, stage, game)
                        self.assertEqual((stage / 'asset-mode.txt').read_text().strip(), 'local-v1')

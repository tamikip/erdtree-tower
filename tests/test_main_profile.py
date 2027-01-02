import json
import sys
import tempfile
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'distribution'))
import main_profile as profile


def write(path, data=b'fixture'):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)


class MainFrames(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name)
        self.index = self.root / 'index.json'

    def frames(self, values):
        for i, value in enumerate(values):
            write(self.root / f'{i:05}.zst', value.encode())
        data = {'Frames': [{'Hash': value, 'Size': len(value)} for value in values],
                'Files': [{'Blocks': [{'Source': i, 'Offset': 0, 'Length': 1}
                                      for i in [-2, *range(len(values))]]}]}
        write(self.index, json.dumps(data).encode())
        return [profile.digest(self.root / f'{i:05}.zst') for i in range(len(values))]

    def check(self, values, ids):
        data = json.loads(self.index.read_bytes())
        self.assertEqual([b['Source'] for b in data['Files'][0]['Blocks']], [-2, *ids])
        self.assertEqual({int(p.stem) for p in self.root.glob('*.zst')}, set(ids))
        for value, i in zip(values, ids):
            self.assertEqual(data['Frames'][i]['Hash'], value)
            self.assertEqual((self.root / f'{i:05}.zst').read_text(), value)
        for i in set(range(len(data['Frames']))) - set(ids):
            self.assertEqual(data['Frames'][i]['Size'], 0)

    def test_swap_and_keep_game_sources(self):
        a, b, c = self.frames('abc')
        profile.keep_frame_paths(self.root, {0: b, 1: a, 2: c})
        self.check('abc', [1, 0, 2])

    def test_removed_frames_and_replacement(self):
        a, b, c = self.frames('abc')
        profile.keep_frame_paths(self.root, {0: 'obsolete', 1: c, 2: 'obsolete', 5: b})
        self.check('abc', [0, 5, 1])

    def test_duplicates_prefer_identical_paths(self):
        a, b, _ = self.frames('aba')
        profile.keep_frame_paths(self.root, {0: b, 2: a, 3: a, 4: a})
        self.check('aba', [3, 0, 2])

    def test_no_reordering_preserves_original_index(self):
        a, b = self.frames('ab')
        original = self.index.read_bytes()
        for old in (profile.previous_frames(None), {0: a, 1: b}, {0: 'other'}):
            profile.keep_frame_paths(self.root, old)
            self.assertEqual(self.index.read_bytes(), original)
            self.check('ab', [0, 1])

    def test_previous_index_must_belong_to_release(self):
        a, = self.frames('a')
        manifest = self.root / 'tower-release.json'
        write(manifest, json.dumps({'files': [
            {'path': 'asset-patches/main/index.json', 'sha256': profile.digest(self.index)},
            {'path': 'asset-patches/main/00010.zst', 'sha256': a},
            {'path': 'other/00001.zst', 'sha256': a}]}).encode())
        self.assertEqual(profile.previous_frames(manifest, self.index), {10: a})
        write(self.index, b'wrong index')
        with self.assertRaisesRegex(ValueError, 'previous release'):
            profile.previous_frames(manifest, self.index)

    def test_invalid_block_does_not_move_frames(self):
        a, = self.frames('a')
        data = json.loads(self.index.read_bytes())
        data['Files'][0]['Blocks'][1]['Source'] = 1
        write(self.index, json.dumps(data).encode())
        with self.assertRaisesRegex(ValueError, 'frame reference'):
            profile.keep_frame_paths(self.root, {1: a})
        self.assertEqual(profile.digest(self.root / '00000.zst'), a)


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
        write(self.source / 'scene-assets/affix-v2-catalog.txt',
              b'weapon|201760000|3280000|0|Sword|0\narmor|20000000|40000|0|Helmet|0\n')
        write(self.source / 'scene-assets' / profile.AFFIX_SPECS,
              b'ID\tBaseID\tKind\tTier\tProfile\tMask\tDamageMode\tStars\tEffects\n'
              b'201760000\t3280000\tweapon\t0\t0\t0\t0\t0\t9850130\n'
              b'288435456\t268475456\tarmor\t0\t0\t0\t-1\t0\t9850140\n')
        for root in (self.stage, self.source):
            write(root / 'scene-assets/arenas-resources.txt', b'room.dcx|1|af63dc4c8601ec8c\n')
            write(root / 'scene-assets/room.dcx', b'a')
        write(self.source / 'pack.id', profile.MAIN.encode())
        write(self.source / 'main.sha256', profile.digest(self.stage / 'scene-assets/regulation.bin').encode())

    def test_main_fills_missing_shared_cards_without_copying_equipment(self):
        card = bytes([123]) * (160 * 160 * 4)
        for icon in (990085, 990086, 990100, 2000000):
            write(self.stage / f'scene-assets/reward-icons/{icon}.rgba', card)
        write(self.source / 'scene-assets/reward-icons/990085.rgba', bytes(len(card)))
        write(self.source / 'scene-assets/reward-icons/990100.rgba', b'truncated')
        profile.stage_main(self.source, self.stage, self.native)
        folder = self.stage / 'expansions' / profile.MAIN / 'scene-assets/reward-icons'
        self.assertEqual((folder / '990086.rgba').read_bytes(), card)
        self.assertEqual((folder / '990100.rgba').read_bytes(), card)
        self.assertEqual((folder / '990085.rgba').read_bytes(), bytes(len(card)))
        self.assertFalse((folder / '2000000.rgba').exists())

    def test_isolated_main(self):
        for name in ('erdtree_tower_preview_v145.dll', self.native, 'tower-options.ini', 'player.sl2',
                     'scene-assets/YAFSML.log', 'scene-assets/.zz', 'scene-assets/notes.bak',
                     'scene-assets/other-audit.tsv', 'scene-assets/debug/affix-v2-audit.tsv'):
            write(self.source / name, b'private')
        profile.stage_main(self.source, self.stage, self.native)
        target = self.stage / 'expansions' / profile.MAIN
        self.assertEqual(list(target.parent.iterdir()), [target])
        self.assertEqual((target / self.native).read_bytes(), b'fixture')
        self.assertTrue((target / 'scene-assets/affix-v2-catalog.txt').exists())
        for name in ('convergence-armor-passives.tsv', 'material/allmaterial.matbinbnd.dcx'):
            self.assertEqual((target / 'scene-assets' / name).read_bytes(),
                             (self.source / 'scene-assets' / name).read_bytes())
        self.assertEqual((target / 'scene-assets' / profile.AFFIX_SPECS).read_bytes(),
                         (self.source / 'scene-assets' / profile.AFFIX_SPECS).read_bytes())
        self.assertFalse(any(f.read_bytes() == b'private' for f in target.rglob('*') if f.is_file()))
        text = (target / 'preview.me3').read_text('utf8')
        for token in ('start_online = false', 'ER_TOWER_ERC.sl2', self.native):
            self.assertIn(token, text)

    def test_reject_missing_or_stale_specs(self):
        path = self.source / 'scene-assets' / profile.AFFIX_SPECS
        data = path.read_bytes()
        path.unlink()
        with self.assertRaises(FileNotFoundError):
            profile.stage_main(self.source, self.stage, self.native)
        for stale in (data.replace(b'3280000', b'3280001'), data.replace(b'201760000', b'202440000'),
                      data.splitlines(keepends=True)[0] + data.splitlines(keepends=True)[2]):
            write(path, stale)
            with self.assertRaisesRegex(ValueError, 'affix specification: weapon 201760000'):
                profile.stage_main(self.source, self.stage, self.native)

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

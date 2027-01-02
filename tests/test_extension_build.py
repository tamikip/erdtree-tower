import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'distribution'))
from extension_build import converter_env


class ConverterEnvironment(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root = Path(tmp.name).resolve()
        self.profile = self.root / 'expansions' / 'erte-convergence'
        self.game = self.root / 'Game'
        self.game.mkdir()
        (self.game / 'eldenring.exe').touch()
        (self.game / 'oo2core_6_win64.dll').touch()
        (self.root / 'GamePath.txt').write_text(f'{self.game}\n', encoding='utf-8-sig')

    @patch.object(os, 'environ', {'PATH': 'existing', 'ERDTREE_GAME_DIR': ''})
    def test_bom_path_from_launcher(self):
        self.assertEqual(converter_env(self.profile)['PATH'], str(self.game) + os.pathsep + 'existing')
        self.assertEqual(os.environ['PATH'], 'existing')
        (self.game / 'oo2core_6_win64.dll').unlink()
        self.assertEqual(converter_env(self.profile)['PATH'], 'existing')

    @patch.object(os, 'environ', {'PATH': 'existing', 'ERDTREE_GAME_DIR': 'missing'})
    def test_override_precedence_and_no_partial_game(self):
        self.assertEqual(converter_env(self.profile)['PATH'], 'existing')
        self.assertEqual(converter_env(self.profile, self.game)['PATH'], str(self.game) + os.pathsep + 'existing')
        (self.game / 'eldenring.exe').unlink()
        self.assertEqual(converter_env(self.profile, self.game)['PATH'], 'existing')

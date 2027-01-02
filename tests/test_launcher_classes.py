import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


class LauncherClasses(unittest.TestCase):
    """启动器轮播的职业介绍与游戏里的职业界面（native/src/class_ui.rs 的 ROLES）一致"""

    def test_carousel_details_match_the_in_game_classes(self):
        rust = (ROOT / 'native/src/class_ui.rs').read_text(encoding='utf-8')
        roles = re.findall(r'Role\{name:"([^"]+)",role:"([^"]+)",mechanic:\("([^"]+)","([^"]+)"\),kit:"([^"]+)",bias:"([^"]+)",accent:\((\d+),(\d+),(\d+)\)\}', rust)
        config = (ROOT / 'launcher/ui/js/config.js').read_text(encoding='utf-8')
        details = re.findall(r"detail: \{ name: '([^']+)', role: '([^']+)', mechanic: \['([^']+)', '([^']+)'\], kit: '([^']+)', bias: '([^']+)', accent: 'rgb\((\d+), (\d+), (\d+)\)' \}", config)
        self.assertEqual(len(roles), 8)
        self.assertEqual(details, roles)
        for n in range(1, len(roles) + 1):
            self.assertIn(f"img: 'assets/img/tower-banner-{n}.webp'", config)
            self.assertTrue((ROOT / f'launcher/ui/assets/img/tower-banner-{n}-art.webp').is_file())


class LauncherAssets(unittest.TestCase):
    def test_every_referenced_asset_is_in_the_repo(self):
        """样式、脚本里写到的图片和字体都要有文件（漏提交时页面上会是裂图）"""
        ui = ROOT / 'launcher/ui'
        sources = [ui / 'index.html', *(ui / 'css').glob('*.css'), *(ui / 'js').glob('*.js')]
        missing = {f'{source.name}: {name}' for source in sources
                   for name in re.findall(r'assets/[\w./-]+\.(?:png|svg|webp|woff2|otf|ttf)', source.read_text(encoding='utf-8'))
                   if not (ui / name).is_file()}
        self.assertEqual(missing, set())


if __name__ == '__main__':
    unittest.main()

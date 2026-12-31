import importlib.util
import re
import sys
import unittest
from pathlib import Path

root = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(root / 'scene-builder'))
spec = importlib.util.spec_from_file_location('name_tag_glow', root / 'scene-builder/native_name_tag_glow.py')
tag = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tag)

SOURCE = '''   public dynamic class EnemyTag_ColorText_14 extends MovieClip
   {

      public var Text_0:MovieClip;

      public function EnemyTag_ColorText_14()
      {
         super();
         addFrameScript(0,this.frame1);
      }

      internal function frame1() : *
      {
         stop();
      }
   }
'''


def rust_titles():
    rust = (root / 'src/titles.rs').read_text(encoding='utf-8')
    order = re.search(r'pub const ALL:\[Style;\d+\]=\[([^\]]*)\]', rust).group(1)
    styles = [v.strip().removeprefix('Style::') for v in order.split(',') if v.strip()]
    names = dict(re.findall(r'Style::(\w+)=>"([^"]+)"', re.search(r'pub fn name\(self\)[^}]*\}', rust, re.S).group(0)))
    colors = {k: (int(a, 16), int(b, 16)) for k, a, b in re.findall(r'Style::(\w+)=>\(0x([0-9A-Fa-f]{6}),0x([0-9A-Fa-f]{6})\)', rust)}
    titles = re.findall(r'Title\{id:(\d+),text:"([^"]+)",style:Style::(\w+)', rust)
    return styles, names, colors, titles


class NameTagGlow(unittest.TestCase):
    def test_styles_and_titles_match_the_rust_tables(self):
        styles, names, colors, titles = rust_titles()
        self.assertEqual([name for name, _, _, _ in tag.STYLES], [names[s] for s in styles])
        self.assertEqual([(c, a) for _, c, a, _ in tag.STYLES], [colors[s] for s in styles])
        self.assertEqual(tag.TITLES, [(text, styles.index(style)) for _, text, style in titles])

    def test_titles_use_only_level_one_gb2312(self):
        for text, _ in tag.TITLES:
            for ch in text:
                high = ch.encode('gb2312')[0]
                self.assertTrue(0xB0 <= high <= 0xD7, f'{text}: {ch} may be missing from the native font')

    def test_patch_only_touches_teammate_roles_and_retitles_when_patched_again(self):
        patched = tag.patch_source(SOURCE)
        self.assertIn('addEventListener(flash.events.Event.ENTER_FRAME,this.towerTagUpdate);', patched)
        self.assertIn('this.parent.name.indexOf("RemotePCTag") != 0', patched)
        self.assertIn('this.name != "RoleName"', patched)
        self.assertIn('towerTitleNames.indexOf(text)', patched)
        self.assertNotIn('towerTagLength + 1', patched)
        self.assertNotIn('text.substr', patched)
        self.assertNotIn('getTimer', patched)
        self.assertNotIn('function(', patched.replace('private function', ''))
        # 已打过补丁的 HUD 再跑一次只换称号表：表一样时结果不变，称号改名时只有称号表那一行变
        self.assertEqual(tag.patch_source(patched), patched)
        stale = patched.replace(tag.escape(tag.TITLES[-1][0]), tag.escape('旧称号'))
        self.assertNotEqual(stale, patched)
        self.assertEqual(tag.patch_source(stale), patched)
        with self.assertRaises(ValueError):
            tag.retitle_source(SOURCE)


    def test_upgrades_old_prefix_without_replacing_other_methods(self):
        patched = tag.patch_source(SOURCE)
        start = '      private function towerTagUpdate('
        constructor = patched[patched.index('      public function '):patched.index('      internal function frame1()')]
        legacy = patched.split(start)[0] + constructor + start + 'event:Event) : void { if(this.name != "Name") return; this.towerTitleNames.indexOf(text.substr(0,dot)); }\n' + SOURCE[SOURCE.index('      internal function frame1()'):]
        upgraded = tag.patch_source(legacy)
        self.assertIn('this.name != "RoleName"', upgraded)
        self.assertEqual(upgraded.count('addEventListener('), 1)
        self.assertEqual(tag.patch_source(upgraded), upgraded)
        with self.assertRaises(ValueError):
            tag.patch_source(legacy.replace('internal function frame1', 'function unrelated() {} internal function frame1'))

    def test_shs_uses_its_own_clip_class(self):
        patched = tag.patch_source(SOURCE.replace(tag.CLASS, tag.SHS_CLASS), tag.SHS_CLASS)
        self.assertIn('this.name != "RoleName"', patched)
        self.assertNotIn(tag.CLASS, patched)


if __name__ == '__main__':
    unittest.main()

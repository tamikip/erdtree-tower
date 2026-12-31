"""Animate equipped titles in RemotePCTagN.RoleName.Text_0.Text.
The same class draws names and enemy tags, so restrict the effect to the friendly role instance.
python scene-builder/native_name_tag_glow.py --ffdec <ffdec.jar> --original <dir with 01_000_fe.gfx> --output <new dir> [--java <java>]
Existing name-prefix patches are upgraded in place.
"""
import argparse
import hashlib
import json
import subprocess
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_name_glow as glow  # noqa: E402  (shared GFx tag reader and structural checks)
from native_boss_bar_glow import escape  # noqa: E402

STEM = '01_000_fe'
PACKAGE = '_01_000_FE_fla'
CLASS = 'EnemyTag_ColorText_14'
SHS_CLASS = 'EnemyTag_ColorText_12'
# 名字特效，与 src/titles.rs 的 Style::ALL 同序：(名称, 主色, 亮色, 动画)
# 动画：0 呼吸，1 扫光，2 波动，3 抖动闪烁，4 彩虹渐变
STYLES = [
    ('灰烬', 0xB8B0A0, 0xEDE6D6, 0), ('黄金流光', 0xE8B84C, 0xFFF4C8, 1), ('余火', 0xE86A2C, 0xFFC070, 2),
    ('鲜血', 0xB01E2E, 0xFF5A6A, 3), ('星辉', 0x8C7CFF, 0x7CF0FF, 4), ('寒霜', 0x6CB8F0, 0xE0F6FF, 0), ('月光', 0x9CA8D8, 0xF0F2FF, 1),
]
# 称号与所用特效（src/titles.rs 的 TITLES：文字、Style 序号）
TITLES = [('褪色者', 0), ('登顶者', 1), ('艰难之王', 2), ('长夜之王', 3), ('危机之王', 4), ('百战之身', 5), ('不归之人', 2), ('无尽行者', 6), ('星海来客', 4), ('尽头之王', 1), ('约定之王', 1), ('黑夜之王', 4)]


def members():
    titles = ','.join(escape(text) for text, _ in TITLES)
    kinds = ','.join(str(style) for _, style in TITLES)
    colors = ','.join(f'0x{c:06X}' for _, c, _, _ in STYLES)
    accents = ','.join(f'0x{a:06X}' for _, _, a, _ in STYLES)
    motions = ','.join(str(m) for _, _, _, m in STYLES)
    return f'''
      private var towerTagField:flash.text.TextField;
      private var towerTagText:String = "";
      private var towerTagStyle:int = -1;
      private var towerTagLength:int = 0;
      private var towerTagColor:uint = 0xFFFFFF;
      private var towerTagFilters:Array;
      private var towerTagGlow:flash.filters.GlowFilter;
      private var towerTagFormat:flash.text.TextFormat = new flash.text.TextFormat();
      private var towerTagFrame:Number = 0;
      private var towerTagError:String = "";
      private var towerTitleNames:Array = [{titles}];
      private var towerTitleStyles:Array = [{kinds}];
      private var towerStyleColors:Array = [{colors}];
      private var towerStyleAccents:Array = [{accents}];
      private var towerStyleMotions:Array = [{motions}];

      private function towerTagMix(a:uint, b:uint, k:Number) : uint
      {{
         if(k < 0) k = 0;
         if(k > 1) k = 1;
         var red:int = int(((a >> 16) & 255) + (((b >> 16) & 255) - ((a >> 16) & 255)) * k);
         var green:int = int(((a >> 8) & 255) + (((b >> 8) & 255) - ((a >> 8) & 255)) * k);
         var blue:int = int((a & 255) + ((b & 255) - (a & 255)) * k);
         return uint((red << 16) | (green << 8) | blue);
      }}

      private function towerTagHue(h:Number) : uint
      {{
         h = h - Math.floor(h);
         var r:Number = Math.abs(h * 6 - 3) - 1;
         var g:Number = 2 - Math.abs(h * 6 - 2);
         var b:Number = 2 - Math.abs(h * 6 - 4);
         var red:int = int(Math.max(0,Math.min(1,r)) * 155 + 100);
         var green:int = int(Math.max(0,Math.min(1,g)) * 155 + 100);
         var blue:int = int(Math.max(0,Math.min(1,b)) * 155 + 100);
         return uint((red << 16) | (green << 8) | blue);
      }}

      private function towerTagUpdate(event:flash.events.Event) : void
      {{
         try
         {{
            if(this.name != "RoleName" || this.parent == null || this.parent.name.indexOf("RemotePCTag") != 0) return;
            var holder:flash.display.DisplayObjectContainer = this.getChildByName("Text_0") as flash.display.DisplayObjectContainer;
            if(holder == null) return;
            var field:flash.text.TextField = holder.getChildByName("Text") as flash.text.TextField;
            if(field == null) return;
            if(this.towerTagField != field)
            {{
               this.towerTagField = field;
               this.towerTagStyle = -1;
               this.towerTagColor = field.textColor;
               this.towerTagFilters = field.filters;
               this.towerTagText = "";
            }}
            var text:String = field.text;
            if(text != this.towerTagText)
            {{
               this.towerTagText = text;
               var index:int = this.towerTitleNames.indexOf(text);
               if(this.towerTagStyle < 0)
               {{
                  this.towerTagColor = field.textColor;
                  this.towerTagFilters = field.filters;
               }}
               else if(index < 0)
               {{
                  this.towerTagFormat.color = this.towerTagColor;
                  if(text.length > 0) field.setTextFormat(this.towerTagFormat,0,text.length);
                  field.filters = this.towerTagFilters == null ? [] : this.towerTagFilters;
               }}
               this.towerTagStyle = index < 0 ? -1 : int(this.towerTitleStyles[index]);
               this.towerTagLength = index < 0 ? 0 : text.length;
            }}
            if(this.towerTagStyle < 0 || !this.visible) return;
            var style:int = this.towerTagStyle;
            var main:uint = uint(this.towerStyleColors[style]);
            var accent:uint = uint(this.towerStyleAccents[style]);
            var motion:int = int(this.towerStyleMotions[style]);
            var time:Number = (++this.towerTagFrame) / 30;
            var breath:Number = 0.5 + 0.5 * Math.sin(time * 2.2);
            for(var i:int = 0; i < this.towerTagLength; i++)
            {{
               var k:Number = breath;
               if(motion == 1) k = Math.pow((Math.sin(i * 0.9 - time * 2.6) + 1) * 0.5,6);
               else if(motion == 2) k = 0.5 + 0.5 * Math.sin(time * 3.1 - i * 0.8);
               else if(motion == 3) k = 0.35 + 0.65 * Math.abs(Math.sin(time * 7.3 + i * 1.7) * Math.sin(time * 3.1));
               var color:uint = motion == 4 ? this.towerTagMix(this.towerTagHue(time * 0.15 + i * 0.12),accent,0.25) : this.towerTagMix(main,accent,k);
               this.towerTagFormat.color = color;
               field.setTextFormat(this.towerTagFormat,i,i + 1);
            }}
            if(this.towerTagGlow == null) this.towerTagGlow = new flash.filters.GlowFilter(main,0.5,8,8,1.4,2,false,false);
            this.towerTagGlow.color = motion == 4 ? this.towerTagHue(time * 0.15) : main;
            this.towerTagGlow.alpha = 0.3 + 0.35 * breath;
            this.towerTagGlow.blurX = this.towerTagGlow.blurY = 6 + 4 * breath;
            field.filters = (this.towerTagFilters == null ? [] : this.towerTagFilters).concat([this.towerTagGlow]);
            this.towerTagError = "";
         }}
         catch(error:*)
         {{
            this.towerTagError = String(error);
         }}
      }}
'''


def retitle_source(source):
    """名牌特效已经打过补丁时，只替换称号表（改名或新增称号用），其余脚本不动。"""
    import re
    names = 'private var towerTitleNames:Array = [' + ','.join(escape(text) for text, _ in TITLES) + '];'
    kinds = 'private var towerTitleStyles:Array = [' + ','.join(str(style) for _, style in TITLES) + '];'
    for pattern, line in ((r'private var towerTitleNames:Array = \[[^\]]*\];', names), (r'private var towerTitleStyles:Array = \[[^\]]*\];', kinds)):
        if len(re.findall(pattern, source)) != 1:
            raise ValueError('Unexpected title table in patched name tag class')
        source = re.sub(pattern, lambda _: line, source)
    return source


def patch_source(source, class_name=CLASS):
    anchor = f'      public function {class_name}()'
    frame = 'addFrameScript(0,this.frame1);'
    if 'towerTagUpdate' in source:
        source = retitle_source(source)
        if 'this.name != "RoleName"' in source and 'towerTitleNames.indexOf(text)' in source:
            return source
        start = '      private function towerTagUpdate('
        end = '      internal function frame1()'
        if source.count(start) != 1 or source.count(end) != 1 or 'this.name != "Name"' not in source:
            raise ValueError('Unrecognized name tag update method')
        before, tail = source.split(start)
        old, after = tail.split(end)
        if 'function ' in old or 'towerTitleNames.indexOf(text.substr' not in old:
            raise ValueError('Unexpected legacy name tag method')
        return before + start + members().split(start)[1] + '\n' + end + after
    if source.count(anchor) != 1 or source.count(frame) != 1:
        raise ValueError('Unexpected name tag class; refusing to patch')
    source = source.replace(anchor, members() + '\n' + anchor)
    return source.replace(frame, frame + '\n         addEventListener(flash.events.Event.ENTER_FRAME,this.towerTagUpdate);')


def build(ffdec, original, output, java='java'):
    output.mkdir(parents=True, exist_ok=False)
    (output / 'menu').mkdir()

    def run(*args):
        result = subprocess.run([java, '-Djava.awt.headless=true', '-jar', str(ffdec), *map(str, args)], capture_output=True, text=True, encoding='utf-8', errors='replace')
        with (output / 'build.log').open('a', encoding='utf-8') as log:
            log.write(result.stdout + result.stderr)
        if result.returncode:
            raise RuntimeError('FFDec failed; see build.log')

    src = original / (STEM + '.gfx')
    dst = output / 'menu' / src.name
    with tempfile.TemporaryDirectory(prefix='tower-tag-') as tmp:
        tmp = Path(tmp)
        run('-export', 'script', tmp / 'before', src)
        classes = [name for name in (CLASS, SHS_CLASS) if (tmp / 'before/scripts' / PACKAGE / (name + '.as')).is_file()]
        if len(classes) != 1:
            raise ValueError('Expected exactly one supported name tag class')
        class_name = classes[0]
        relative = Path(PACKAGE) / (class_name + '.as')
        script = tmp / 'before' / 'scripts' / relative
        changed = tmp / 'changed' / relative
        changed.parent.mkdir(parents=True)
        changed.write_text(patch_source(script.read_text(encoding='utf-8-sig'), class_name), encoding='utf-8')
        run('-importScript', src, dst, tmp / 'changed')
        count = glow.verify_tags(src.read_bytes(), dst.read_bytes())
        run('-export', 'script', tmp / 'after', dst)
        for before in (tmp / 'before' / 'scripts').rglob('*.as'):
            rel = before.relative_to(tmp / 'before' / 'scripts')
            after = tmp / 'after' / 'scripts' / rel
            if rel != relative and before.read_bytes() != after.read_bytes():
                raise ValueError(f'Unrelated script changed: {rel}')
        actual = (tmp / 'after' / 'scripts' / relative).read_text(encoding='utf-8-sig')
        required = ('towerTagUpdate', 'GlowFilter', 'this.name != "RoleName"', 'this.parent.name.indexOf("RemotePCTag")', 'towerTitleNames.indexOf(text)')
        if not all(token in actual for token in required) or 'towerTagLength + 1' in actual:
            raise ValueError('Compiled name tag effect missing')
        (output / (STEM + '-name-tag.as')).write_text(actual, encoding='utf-8')
    manifest = {'experimental': True, 'gameVerified': False, 'class': f'{PACKAGE}.{class_name}', 'field': 'RemotePCTagN.RoleName.Text_0.Text',
                'effect': 'Animate the equipped title on the friendly role line, preserving the original name.',
                'files': [{'file': 'menu/' + src.name, 'baseSha256': hashlib.sha256(src.read_bytes()).hexdigest(),
                           'patchedSha256': hashlib.sha256(dst.read_bytes()).hexdigest(), 'tagsVerified': count, 'changedTag': 'DoABC'}]}
    (output / 'manifest.json').write_text(json.dumps(manifest, ensure_ascii=False, indent=2), encoding='utf-8')
    print('Built and structurally verified the player name tag effect.')


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('--ffdec', type=Path, required=True)
    parser.add_argument('--original', type=Path, required=True)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--java', default='java')
    args = parser.parse_args()
    build(args.ffdec.resolve(), args.original.resolve(), args.output.resolve(), args.java)

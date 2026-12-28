"""Build the native item description scroller from the unmodified 02_057 menu."""
import argparse
import hashlib
from pathlib import Path
import subprocess
import tempfile

from native_name_glow import verify_tags

TIMELINE = Path('_02_057_ItemDetailText_fla/MainTimeline.as')
ORIGINAL = 'b5cc5ed95baece7a8f5a98ff4d23a19c9cde196e76adc97c8e7cc70058d7d569'
MEMBERS = """
      private var towerBody:Object = {};
      private var towerSkill:Object = {};

      private function towerScroll(field:TextField, state:Object, limit:int) : void
      {
         if(field.autoSize != "none") field.autoSize = "none";
         if(Math.abs(field.height - limit) > 0.1) field.height = limit;
         var last:int = Math.max(1,field.maxScrollV);
         if(state.field != field || state.content != field.text || state.last != last)
         {
            state.field = field;
            state.content = field.text;
            state.last = last;
            state.tick = 0;
         }
         var line:int = 1;
         if(last > 1)
         {
            var tick:int = state.tick;
            if(tick >= 75) line = Math.min(last,2 + int((tick - 75) / 36));
            state.tick = (tick + 1) % (150 + (last - 2) * 36);
         }
         if(field.scrollV != line) field.scrollV = line;
      }

      private function towerDetailFrame(event:Event) : void
      {
         if(!DetailStatusView || !DetailStatusView.visible || !DetailStatusView.AdjustPosTop)
         {
            towerBody.field = null;
            towerSkill.field = null;
            return;
         }
         var panel:MovieClip = DetailStatusView.AdjustPosTop;
         var body:MovieClip = panel.ItemDetailText;
         var skill:MovieClip = panel.Wep;
         if(!body || !body.ItemDesc) return;
         var split:Boolean = skill && skill.visible && skill.ItemDesc && skill.ItemDesc.visible && skill.ItemDesc.length > 0;
         if(split)
         {
            towerScroll(body.ItemDesc,towerBody,202);
            towerScroll(skill.ItemDesc,towerSkill,176);
         }
         else
         {
            towerSkill.field = null;
            towerScroll(body.ItemDesc,towerBody,397);
         }
      }

"""


def build(ffdec, src, dst):
    original = src.read_bytes()
    if hashlib.sha256(original).hexdigest() != ORIGINAL:
        raise ValueError('Expected original 02_057 menu')
    def run(*args):
        subprocess.run(['java', '-Djava.awt.headless=true', '-jar', ffdec, *args], check=True)

    with tempfile.TemporaryDirectory() as work:
        tmp = Path(work)
        before, after = tmp / 'before/scripts', tmp / 'after/scripts'
        run('-export', 'script', before.parent, src)
        source = (before / TIMELINE).read_text(encoding='utf-8-sig')
        source = source.replace('import flash.display.MovieClip;',
                                'import flash.display.MovieClip;\n   import flash.events.Event;\n   import flash.text.TextField;')
        source = source.replace('      public function MainTimeline()', MEMBERS + '      public function MainTimeline()')
        source = source.replace('super();', 'super();\n         addEventListener(Event.ENTER_FRAME,this.towerDetailFrame);')
        changed = tmp / 'changed' / TIMELINE
        changed.parent.mkdir(parents=True)
        changed.write_text(source, encoding='utf-8')
        out = tmp / src.name
        run('-importScript', src, out, tmp / 'changed')
        verify_tags(original, out.read_bytes())
        run('-export', 'script', after.parent, out)
        for file in before.rglob('*.as'):
            rel = file.relative_to(before)
            if rel != TIMELINE and file.read_bytes() != (after / rel).read_bytes():
                raise ValueError(f'Unexpected script change: {rel}')
        actual = (after / TIMELINE).read_text(encoding='utf-8-sig')
        for marker in ('ENTER_FRAME', 'towerDetailFrame', 'maxScrollV', 'scrollV =', 'towerScroll(', 'addFrameScript'):
            if marker not in actual:
                raise ValueError(f'Missing compiled code: {marker}')
        dst.write_bytes(out.read_bytes())


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ('ffdec', 'src', 'dst'):
        parser.add_argument(name, type=Path)
    build(**vars(parser.parse_args()))

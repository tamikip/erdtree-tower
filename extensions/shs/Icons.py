from pathlib import Path
import sys
import xml.etree.ElementTree as ET
from PIL import Image

work, output = map(Path, sys.argv[1:])
found=set()
for layout in work.glob('*.layout'):
    with Image.open(layout.with_suffix('.dds')) as atlas:
        for tile in ET.parse(layout).getroot():
            key=int(tile.get('name')[-9:-4])
            x,y,w,h=(int(tile.get(k)) for k in ('x','y','width','height'))
            if key in found or (w,h)!=(160,160) or x+w>atlas.width or y+h>atlas.height:
                raise ValueError(key)
            icon=atlas.crop((x,y,x+w,y+h)).convert('RGBA')
            if not icon.getbbox():
                raise ValueError('empty icon '+str(key))
            (output/(str(key)+'.rgba')).write_bytes(icon.tobytes())
            found.add(key)
if found!=set(range(45001,45010)):
    raise ValueError(found)

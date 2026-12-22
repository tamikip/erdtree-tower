from PIL import Image
import sys
from pathlib import Path
folder=Path(sys.argv[1])
items=list(map(int,sys.argv[2:])) or [757,65,2880]
preview=Image.new('RGBA',(480,160*((len(items)+2)//3)),(22,25,30,255))
for i,id in enumerate(items):
    _,w,h=map(int,(folder/f'{id}.txt').read_text().split())
    src=Image.frombytes('RGBA',(w,h),(folder/f'{id}.rgba').read_bytes())
    src.save(folder/f'{id}.png')
    im=src.crop(src.getbbox())
    scale=round(146/max(im.size),3)
    icon=im.resize(tuple(round(n*scale) for n in im.size), Image.Resampling.NEAREST)
    tile=Image.new('RGBA',(160,160))
    tile.paste(icon,((160-icon.width)//2,(160-icon.height)//2))
    dest=folder/str(i)
    dest.mkdir(exist_ok=True)
    (dest/'icon.rgba').write_bytes(tile.tobytes())
    preview.alpha_composite(tile,(i%3*160,i//3*160))
    print(id,len(src.getcolors(65536)),src.getbbox(),len(set(src.getchannel(3).getdata())))
preview.save(folder/'preview.png')

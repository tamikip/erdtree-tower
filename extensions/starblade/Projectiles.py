"""Build the trial atlas from locally supplied projectile and item textures."""
import math,sys
from pathlib import Path
from PIL import Image,ImageFilter

root=Path(sys.argv[1])
dst=Path(sys.argv[2])
dst.mkdir(parents=True,exist_ok=True)
atlas=Image.new('RGBA',(1024,1024))
cells=[]
def read(n,folder=root):
    _,w,h=map(int,(folder/f'{n}.txt').read_text().split())
    return Image.frombytes('RGBA',(w,h),(folder/f'{n}.rgba').read_bytes())
def put(im):
    assert im.getbbox()
    side=max(im.size)
    ratio=116/side
    im=im.resize(tuple(max(1,round(v*ratio)) for v in im.size),Image.Resampling.NEAREST)
    i=len(cells)
    atlas.paste(im,(i%8*128+(128-im.width)//2,i//8*128+(128-im.height)//2))
    cells.append(i)
def frames(n,count):
    im=read(n)
    assert im.height%count==0
    h=im.height//count
    for k in range(count):
        put(im.crop((0,k*h,im.width,(k+1)*h)))

for n in (304,274,636,1001,502,483,484,9,132,451,726,567,568,933,503,12):
    put(read(n))
frames(612,5)
frames(953,5)
frames(321,3)
frames(985,4)
for item in (4956,757,65,2880,1826,3063,3018,4956):
    put(read(item,root/'items'))
chain=read(611)
for top,bottom in [(2,42),(46,64),(68,86),(90,138)]:
    put(chain.crop((0,top,30,bottom)))
frames(997,4)
frames(984,4)
put(read(946))
assert len(cells)==54
# Ten phases of the iridescent light, masked by the original sprite.
blade=atlas.crop((640,768,768,896))
mask=blade.getchannel('A')
glow=mask.filter(ImageFilter.GaussianBlur(3.4))
for k in range(10):
    light=Image.new('RGBA',(128,128))
    for x in range(1,127):
        phase=(x-6)/116-k/10
        wave=(.5+.5*math.cos(math.tau*phase))**4
        rgb=[round(184+70*math.cos(math.tau*(phase+v))) for v in (.48,.16,-.16)]
        for y in range(32,96):
            if mask.getpixel((x,y)):
                tone=blade.getpixel((x,y))[0]/255
                alpha=(88+115*wave)*tone**2
                pixel=tuple(round(c+(255-c)*wave*.7) for c in rgb)
            else:
                alpha=glow.getpixel((x,y))*(.95+wave)*min(1,x/4,(127-x)/4)
                pixel=tuple(rgb)
            light.putpixel((x,y),(*pixel,min(255,round(alpha))))
    i=len(cells)
    atlas.paste(light,(i%8*128,i//8*128))
    cells.append(i)
assert len(cells)==64
(dst/'terra-projectiles.rgba').write_bytes(atlas.tobytes())
atlas.save(dst/'atlas.png')
bg=Image.new('RGBA',atlas.size,'#182432')
bg.alpha_composite(atlas)
bg.resize((640,640),Image.Resampling.NEAREST).save(dst/'inspect.png')

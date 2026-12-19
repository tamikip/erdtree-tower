import hashlib, struct, sys
from pathlib import Path

positions = {
    392: [(-45,113),(-45,12),(-52,-23),(-241,-23),(-153,5),(-300.95,-256.6)],
    402: [(-207.65,-66.65),(-45,113),(-241,-23),(-52,-23),(-45,12)]
         + [(-52+i/20,-23-i/20) for i in range(1,7)],
    449: [(118.75,-36.1),(147.3,-35.8),(147.3,-53.85),(147.3,-71.9),
          (147.3,-71.9),(86.55,10.85),(65,-44)]
}

def matrix(data, pos, mirror):
    bits=''.join(f'{x:08b}' for x in data[:16])
    if bits[0]!='1':
        raise ValueError('Missing scale')
    off=6+2*int(bits[1:6],2)
    shift=off+1 if bits[off]=='0' else off+6+2*int(bits[off+1:off+6],2)
    end=(shift+5+2*int(bits[shift:shift+5],2)+7)//8
    x,y=(round(v*20) for v in pos)
    n=max(abs(x),abs(y)).bit_length()+1
    def signed(v,w):
        return format(v%2**w,'0'+str(w)+'b')
    # Unit scale is implicit except on the mirrored voice icon.
    scale='1'+signed(18,5)+signed(-65536,18)+signed(65536,18) if mirror else '0'
    out=scale+bits[off:shift]+signed(n,5)+signed(x,n)+signed(y,n)
    return int(out.ljust((len(out)+7)//8*8,'0'),2).to_bytes((len(out)+7)//8,'big')+data[end:]

def rewrite(buf, sprite, seen):
    offset=count=0
    out=bytearray()
    while offset+2<=len(buf):
        head=struct.unpack_from('<H',buf,offset)[0]
        offset+=2
        kind,size=head>>6,head&63
        if size==63:
            size=struct.unpack_from('<I',buf,offset)[0]
            offset+=4
        item=buf[offset:offset+size]
        offset+=size
        if kind==39 and sprite is None:
            child=int.from_bytes(item[:2],'little')
            if child in positions:
                item=item[:4]+rewrite(item[4:],child,seen)
        elif sprite and kind==26 and item[0]&4:
            start=3+2*bool(item[0]&2)
            x,y=positions[sprite][count]
            dy=10 if sprite==449 else 60 if sprite==392 and count==5 else -12
            item=item[:start]+matrix(item[start:],(x+32,y+dy),sprite==449 and count==5)
            count+=1
        if head&63==63 or len(item)>=63:
            out+=struct.pack('<HI',kind*64+63,len(item))
        else:
            out+=struct.pack('<H',kind*64+len(item))
        out+=item
        if kind==0:
            break
    if sprite:
        if count!=len(positions[sprite]):
            raise ValueError(sprite)
        seen.add(sprite)
    return out+buf[offset:]

source,target=map(Path,sys.argv[1:3])
data=source.read_bytes()
if hashlib.sha256(data).hexdigest()!='dee09e5fc79c020f6c76aab55276f2501c75f088d8a771ac3049e6ef843314e0':
    raise ValueError('Unsupported SHS HUD')
seen=set()
result=bytearray(data[:22])+rewrite(data[22:],None,seen)
if seen!=set(positions):
    raise ValueError('Missing sprites')
struct.pack_into('<I',result,4,len(result))
if '--verify' in sys.argv:
    if target.read_bytes()!=result:
        raise ValueError('HUD mismatch')
else:
    target.write_bytes(result)

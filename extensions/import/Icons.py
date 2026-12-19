from pathlib import Path
import sys, csv
from PIL import Image
root = Path(sys.argv[1])
icons = root/'reward-icons'
atlas = root/'atlas'
tiles = {}
for row in csv.reader((atlas/'hi.tsv').open(encoding='utf-8-sig'), delimiter='\t'):
    tiles.setdefault(row[1], []).append(row)
for name, entries in tiles.items():
    with Image.open(atlas/('hi-'+name+'.dds')) as sheet:
        for key, _, *coords in entries:
            x,y,w,h=map(int,coords)
            icon=sheet.crop((x,y,x+w,y+h)).convert('RGBA').resize((160,160))
            (icons/f'{2000000+int(key)}.rgba').write_bytes(icon.tobytes())
path=root/'reward-details.tsv'
lines=[]
for line in path.read_text(encoding='utf-8-sig').splitlines():
    row=line.split('\t')
    if len(row)==7 and int(row[1])>=2000000 and not (icons/(row[1]+'.rgba')).exists():
        fallback=int(row[1])-2000000
        print('Original icon unavailable',row[2],fallback)
        if not (icons/f'{fallback}.rgba').exists():
            raise ValueError(f'Missing icon for {row[2]}')
        row[1]=str(fallback)
    lines.append('\t'.join(row))
path.write_text('\n'.join(lines)+'\n',encoding='utf-8')
for file in atlas.glob('*.dds'):
    file.unlink()

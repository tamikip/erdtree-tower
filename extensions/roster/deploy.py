"""Apply only verified roster files, keeping per-file backups and rollback metadata."""
import hashlib,json,os,shutil,sys
from pathlib import Path

def digest(path):
    if not path.exists():return None
    h=hashlib.sha256()
    with path.open('rb') as f:
        for block in iter(lambda:f.read(1024*1024),b''):h.update(block)
    return h.hexdigest()

def update(src,dest,expected):
    dest.parent.mkdir(parents=True,exist_ok=True)
    temp=dest.with_name(dest.name+'.roster-new')
    with temp.open('xb') as out,src.open('rb') as f:shutil.copyfileobj(f,out,1024*1024)
    if digest(temp)!=expected:raise ValueError(temp)
    os.replace(temp,dest)

def paths(stage,pack):
    scene=stage/'scene-assets'
    dll='erdtree_tower_preview_v146.dll'
    table=Path(__file__).with_name('actors.tsv').read_text(encoding='utf8').splitlines()
    actors=[line for line in table if line.split('|')[0] in pack.split('-')]
    if not actors or ('\n'.join(actors)+'\n').encode() not in (stage/dll).read_bytes():raise ValueError('DLL roster mismatch '+pack)
    resources=(scene/'roster-files.txt').read_text(encoding='utf8').splitlines()
    if any(not s.startswith(('chr/','action/script/c','sfx/','script/')) or '..' in s or '\\' in s for s in resources):raise ValueError('Invalid asset')
    for rel in resources+['script/aicommon.luabnd.dcx','regulation.bin','roster-files.txt','roster-warnings.tsv','roster-links.tsv']:
        yield 'scene-assets/'+rel
    for lang in ['zhocn','zhotw','engus']:yield f'scene-assets/msg/{lang}/item_dlc02.msgbnd.dcx'
    for folder,ext in [('map/mapstudio','*.msb.dcx'),('event','*.emevd.dcx')]:
        for f in (scene/folder).glob(ext):yield f.relative_to(stage).as_posix()
    yield dll

def plan(root,stage,backup,pack):
    old=root/pack
    new=stage/pack
    if not old.is_dir() or (old/'pack.id').read_text().strip()!=pack:raise ValueError(old)
    baseline={}
    if (old/'scene-assets/roster-links.tsv').is_file():
        prev=root.parent/'patch-backups'/('roster-v146-mix' if '-' in pack else 'roster-v146-singles')/'roster.json'
        baseline=json.loads(prev.read_text(encoding='utf8'))
        dll='erdtree_tower_preview_v146.dll'
        live=digest(old/dll)
        for version in (2,3,4):
            if baseline.get(pack+'/'+dll,[None,None])[1]==live:break
            manifest=root.parent/'patch-backups'/f'roster-v146-stage{version}'/'roster.json'
            if manifest.is_file():baseline.update(json.loads(manifest.read_text(encoding='utf8')))
        known=stage/'verified-previous.json'
        if known.is_file():baseline[pack+'/'+dll][1]=json.loads(known.read_text(encoding='utf8'))[pack]
        for key in [dll,'scene-assets/roster-links.tsv','scene-assets/regulation.bin','scene-assets/script/aicommon.luabnd.dcx']:
            if digest(old/key)!=baseline[pack+'/'+key][1]:raise ValueError('Unrecognized base: '+key)
    items={}
    for rel in paths(new,pack):
        a,b=old/rel,new/rel
        if not a.resolve().is_relative_to(old.resolve()) or not b.is_file():raise ValueError(rel)
        before,after=digest(a),digest(b)
        if before==after:continue
        if (old/'scene-assets/roster-links.tsv').is_file() and before and baseline.get(pack+'/'+rel,[None,None])[1]!=before:
            raise ValueError('Modified expansion file: '+rel)
        if before and rel.startswith(('scene-assets/chr/','scene-assets/action/','scene-assets/sfx/')):
            if rel not in ('scene-assets/chr/c9300.anibnd.dcx','scene-assets/chr/c9710.anibnd.dcx') or baseline.get(pack+'/'+rel,[None,None])[1]!=before:
                raise ValueError('Conflict: '+rel)
        items[pack+'/'+rel]=[before,after,b.stat().st_size-(a.stat().st_size if before else 0)]
    print(pack,len(items),'files',round(sum(i[2] for i in items.values())/1048576,1),'MiB added')
    return items

def restore(root,backup,items):
    for rel,(before,after,_) in reversed(list(items.items())):
        dst=root/rel
        if not dst.resolve().is_relative_to(root.resolve()):raise ValueError(dst)
        current=digest(dst)
        if current==before:continue
        if current!=after:raise ValueError('Changed after install: '+rel)
        if before:update(backup/rel,dst,before)
        else:dst.unlink()

def main():
    op,installed,staging,save,*packs=sys.argv[1:]
    root,stage,backup=map(Path,(installed,staging,save))
    manifest=backup/'roster.json'
    if op=='rollback':
        restore(root,backup,json.loads(manifest.read_text(encoding='utf8')))
        return
    items={}
    for pack in packs:
        if pack not in ['erte','convergence','erte-convergence-shs','erte-shs','convergence-shs','erte-convergence']:raise ValueError(pack)
        items.update(plan(root,stage,backup,pack))
    expected=stage/'expected-roster.json'
    if expected.is_file() and json.loads(expected.read_text(encoding='utf8'))!=items:raise ValueError('Game or patch changed since build')
    if op=='check':return
    if op!='install' or not items:raise ValueError(op)
    backup.mkdir(parents=True,exist_ok=False)
    manifest.write_text(json.dumps(items,indent=1),encoding='utf8')
    for rel,(before,_,_) in items.items():
        if before:update(root/rel,backup/rel,before)
    done={}
    try:
        for rel,(before,after,size) in items.items():
            if digest(root/rel)!=before:raise ValueError('Modified during installation: '+rel)
            update(stage/rel,root/rel,after)
            done[rel]=[before,after,size]
        for rel,(_,after,_) in items.items():
            if digest(root/rel)!=after:raise ValueError(rel)
    except BaseException:
        restore(root,backup,done)
        raise
    print('Verified',len(items),'files. Backup:',backup)

if __name__=='__main__':main()

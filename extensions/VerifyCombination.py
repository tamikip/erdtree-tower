"""Read back a combined pack before it becomes visible to the launcher."""
import hashlib
import re
import sys
from pathlib import Path
from collections import Counter

codes = {'erte-convergence':'ERC', 'erte-shs':'ERS', 'convergence-shs':'CS', 'erte-convergence-shs':'ECS'}
tags = {'weapon':0,'armor':1,'talisman':2,'sorcery':4,'incantation':4}
player_scripts = {
    'erte':'1f23ba36b0fc5901c1da97ab23869dc41d7eb1cae8fa1960327b4b36b28fe007',
    'shs':'18f3a0f5d7b44ebc98011d83280910a3f7fc110446c52ef6fbaec3ed63297929',
    'erte-shs':'d7a22c43fcaa3bbe371d47fba7c3c2c7d9820c201bfff825a0485d4cff127dcc',
    'convergence-shs':'73a70a76cea78707e4e5d5154727652699de2945418db3d43962b97cbdb87600',
    'erte-convergence':'4774f926bc830ccb33d4d0b3e0ba1094552abc3148321f1787d0e5880e21444f',
    'erte-convergence-shs':'b1a990019f0bb1f62c14f683a585c10cdba7cd96b8ef49e6a00959c7c65ceb9c',
}

def check(ok, reason):
    if not ok:
        raise ValueError(reason)

def read(path):
    return path.read_text(encoding='utf-8-sig').splitlines()

def digest(path):
    return hashlib.sha256(path.read_bytes()).digest()

def verify(base, pack, path):
    parts = pack.split('-')
    primary = base / ('shs' if 'shs' in parts else 'erte')
    if 'erte' in parts and 'convergence' in parts:
        routes = [line.split('\t') for line in read(path/'weapon-routing.tsv')]
        check(routes and len({k for k,_ in routes})==len(routes), 'weapon routing')
    profile = (path/'preview.me3').read_text(encoding='utf-8-sig')
    check(re.findall(r'(?m)^savefile\s*=\s*"(.+)"', profile) == ['ER_TOWER_'+codes[pack]+'.sl2'], 'savefile')
    check('start_online = false' in profile, 'online')
    for item in re.findall(r"""(?m)^path\s*=\s*['"]([^'"]+)['"]""",profile):
        check((path/item).exists(),item)
    script = 'scene-assets/action/script/c0000.hks'
    check(digest(primary/script).hex() == player_scripts[primary.name], 'unsupported primary player script')
    check(digest(path/script).hex() == player_scripts[pack], script)
    for same in ('chr/c0000.behbnd.dcx','menu/01_000_fe.gfx'):
        check(digest(primary/'scene-assets'/same)==digest(path/'scene-assets'/same),same)
    source = Counter()
    for part in parts:
        for line in read(base/part/'changes.tsv'):
            kind, _, name = line.split('|',2)
            source[kind,name] += 1
    changes = read(path/'changes.tsv')
    rows = [line.split('|',2) for line in changes]
    check(Counter((k,n) for k,_,n in rows)==source, 'lost or changed rewards')
    catalog = read(path/'scene-assets/reward-catalog.txt')
    check(not set(changes).difference(catalog), 'missing catalog entry')
    details = {}
    for line in read(path/'scene-assets/reward-details.tsv'):
        fields = line.split('\t')
        check(len(fields)==7, line[:80])
        key = int(fields[0])
        check(key not in details, f'duplicate detail {key}')
        details[key] = fields
    dll = (path/'erdtree_tower_preview_v146.dll').read_bytes()
    check(('\n'.join(catalog)).encode() in dll or ('\r\n'.join(catalog)).encode() in dll or
          (path/'scene-assets/reward-catalog.txt').read_bytes() in dll,'DLL catalog mismatch')
    seen = set()
    for k,raw,name in rows:
        key = int(raw) | (tags[k]<<28)
        check(key not in seen and details[key][2]==name, f'ID or name mismatch {key} {name}')
        seen.add(key)
        icon = path/'scene-assets/reward-icons'/(details[key][1]+'.rgba')
        check(icon.stat().st_size==160*160*4, icon)
    print(pack, len(seen), 'rewards verified, isolated profile, assets and DLL OK')

if __name__=='__main__':
    folder=Path(sys.argv[1])
    if len(sys.argv)==4:
        verify(folder,sys.argv[2],Path(sys.argv[3]))
    else:
        for key in codes:
            verify(folder,key,folder/key)

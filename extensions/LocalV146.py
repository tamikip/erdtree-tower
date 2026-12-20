"""Apply a trusted local v146 overlay to an unpublished conversion."""
import hashlib
import json
from pathlib import Path
import shutil
import sys


DLL = 'erdtree_tower_preview_v146.dll'
TABLES = ('reward-catalog.txt', 'affix-v2-catalog.txt', 'talisman-passives.tsv', 'spell-affix-catalog.txt')


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def ids(path):
    return sorted(tuple(row.split('|')[:2]) for row in path.read_text(encoding='utf-8-sig').splitlines())


def apply(pack, stage):
    if not stage.name.startswith(pack + '.partial-') or Path(pack).name != pack:
        raise ValueError('Unpublished expansion stage required')
    folder = Path(__file__).resolve().parent / 'local-v146' / pack
    manifest = json.loads((folder / 'sha256.json').read_text(encoding='utf-8-sig'))
    if not {DLL, 'scene-assets/regulation.bin'} <= manifest.keys():
        raise ValueError('Incomplete patch')
    for rel, expected in manifest.items():
        if rel not in ('changes.tsv', DLL) and not rel.startswith('scene-assets/'):
            raise ValueError(rel)
        for root in (folder, stage):
            path = root / rel
            if not path.is_file() or path.resolve() != path or not path.is_relative_to(root):
                raise ValueError(rel)
        if digest(folder / rel) != expected:
            raise ValueError(f'Patch checksum mismatch: {rel}')
    for rel in ('changes.tsv', 'scene-assets/reward-catalog.txt'):
        if rel in manifest and ids(folder / rel) != ids(stage / rel):
            raise ValueError(f'Reward ID mismatch: {rel}')
    dll = (folder / DLL).read_bytes()
    for name in TABLES:
        rel = 'scene-assets/' + name
        data = ((folder if rel in manifest else stage) / rel).read_bytes()
        if not data or (data not in dll and data.replace(b'\r\n', b'\n') not in dll):
            raise ValueError(f'DLL table mismatch: {rel}')
    for rel, expected in manifest.items():
        shutil.copyfile(folder / rel, stage / rel)
        if digest(stage / rel) != expected:
            raise ValueError(f'Installed checksum mismatch: {rel}')


if __name__ == '__main__':
    apply(sys.argv[1], Path(sys.argv[2]).resolve())

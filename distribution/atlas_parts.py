"""Store HD menu archives as Git-sized parts outside the player package."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import sys
import tempfile

TARGETS = (
    'menu/hi/01_common.tpf.dcx',
    'locales/en-US/menu/hi/01_common.tpf.dcx',
    'menu/low/01_common.tpf.dcx',
    'locales/en-US/menu/low/01_common.tpf.dcx',
)
PART_SIZE = 64 * 1024 * 1024


def digest(path):
    h = hashlib.sha256()
    with path.open('rb') as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b''):
            h.update(block)
    return h.hexdigest()


def part_path(base, index):
    return base.with_name(f'{base.name}.part{index:03d}')


def split(root, size=PART_SIZE):
    parts = root / 'atlas-parts'
    manifest = {}
    active = [name for name in TARGETS if (root / 'scene-assets' / name).is_file() or not name.startswith('locales/')]
    with tempfile.TemporaryDirectory(dir=root) as tmp:
        stage = Path(tmp)
        for name in active:
            base = stage / name
            base.parent.mkdir(parents=True, exist_ok=True)
            total = hashlib.sha256()
            hashes = []
            with (root / 'scene-assets' / name).open('rb') as stream:
                while block := stream.read(size):
                    total.update(block)
                    hashes.append(hashlib.sha256(block).hexdigest())
                    part_path(base, len(hashes)).write_bytes(block)
            if not hashes:
                raise ValueError(f'Empty atlas: {name}')
            manifest[name] = dict(sha256=total.hexdigest(), parts=hashes)
        (stage / 'manifest.json').write_text(json.dumps(manifest, indent=2) + '\n', encoding='utf-8')
        for name in active:
            base = parts / name
            base.parent.mkdir(parents=True, exist_ok=True)
            count = len(manifest[name]['parts'])
            for index in range(1, count + 1):
                part_path(stage / name, index).replace(part_path(base, index))
            for old in base.parent.glob(base.name + '.part[0-9][0-9][0-9]'):
                if int(old.name[-3:]) > count:
                    old.unlink()
        (stage / 'manifest.json').replace(parts / 'manifest.json')


def restore(root):
    parts = root / 'atlas-parts'
    manifest = json.loads((parts / 'manifest.json').read_text(encoding='utf-8'))
    if not manifest or not set(manifest).issubset(set(TARGETS)) or TARGETS[0] not in manifest:
        raise ValueError('Unexpected HD atlas manifest')
    for name in manifest:
        entry = manifest[name]
        dest = root / 'scene-assets' / name
        old = digest(dest) if dest.is_file() else None
        dest.parent.mkdir(parents=True, exist_ok=True)
        with tempfile.TemporaryDirectory(dir=root) as tmp:
            output = Path(tmp) / dest.name
            total = hashlib.sha256()
            with output.open('wb') as stream:
                for index, expected in enumerate(entry['parts'], 1):
                    part = part_path(parts / name, index)
                    block = part.read_bytes()
                    if hashlib.sha256(block).hexdigest() != expected:
                        raise ValueError(f'Atlas part checksum mismatch: {part}')
                    total.update(block)
                    if old != entry['sha256']:
                        stream.write(block)
            if not entry['parts'] or total.hexdigest() != entry['sha256']:
                raise ValueError(f'Atlas SHA-256 mismatch: {name}')
            if old == entry['sha256']:
                continue
            if digest(output) != entry['sha256']:
                raise ValueError(f'Failed to reconstruct {name}')
            if old is not None:
                backup = root / '.atlas-backups' / old / name
                backup.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(dest, backup)
                if digest(backup) != old:
                    raise RuntimeError(f'Atlas changed during restore: {dest}')
                print(f'Previous atlas backed up to {backup}', file=sys.stderr)
            os.replace(output, dest)
            print(f'Restored {name}')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('action', choices=('split', 'restore'))
    args = parser.parse_args()
    project = Path(__file__).resolve().parents[1]
    if args.action == 'split':
        split(project)
    restore(project)

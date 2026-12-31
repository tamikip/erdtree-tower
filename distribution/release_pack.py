"""Content-addressed update data for the launcher.

Release assets:
  tower-pack-v<N>.bin   blobs (one per distinct file content) that no earlier release has, each raw-deflated or stored
  tower-release.json    the full file list of this version plus, for every file hash, where its blob lives
                        (release tag, pack asset, byte offset, length, method) — older blobs keep pointing at older packs

The launcher compares the latest tower-release.json with the hashes of the installed files and fetches only the missing blobs
with HTTP range requests (GitHub Release downloads answer 206), so skipped versions, partial installs and damaged files all
resolve to the same "download exactly what differs" plan.

Usage: python distribution/release_pack.py <stage dir> <version> <output dir> [--previous <previous tower-release.json>] [--notes <file>]
"""
import argparse
import hashlib
import json
import re
import zlib
import shutil
from pathlib import Path

SCHEMA = 1
MANIFEST = 'tower-release.json'
# Files that belong to the player or to a running session and are never part of a release
PRIVATE = ('tower-install.json', 'GamePath.txt', 'tower-options.ini', 'preview.launch.me3')
PRIVATE_DIRS = ('.tower-update/', 'plugins/', 'config/', 'seamless-entry/')


MAX_PACK = 1900 * 1024**2


def digest(path):
    h = hashlib.sha256()
    with path.open('rb') as stream:
        for chunk in iter(lambda: stream.read(1024**2), b''):
            h.update(chunk)
    return h.hexdigest()


def pack_name(version):
    return f'tower-pack-v{version}.bin'


def write_blob(path, stream, size):
    start = stream.tell()
    with path.open('rb') as src:
        if path.suffix.lower() not in ('.dcx', '.zst') or size < 1024**2:
            compressor = zlib.compressobj(1 if size > 1024**2 else 6, zlib.DEFLATED, -15)
            for chunk in iter(lambda: src.read(1024**2), b''):
                stream.write(compressor.compress(chunk))
            stream.write(compressor.flush())
            if stream.tell() - start < size:
                return 'deflate'
            stream.seek(start)
            stream.truncate()
            src.seek(0)
        shutil.copyfileobj(src, stream, 1024**2)
    return 'store'


def collect(stage):
    files = []
    for path in sorted(p for p in stage.rglob('*') if p.is_file()):
        rel = path.relative_to(stage).as_posix()
        if rel in PRIVATE or rel.startswith(PRIVATE_DIRS):
            raise ValueError(f'Private file in release stage: {rel}')
        files.append({'path': rel, 'size': path.stat().st_size, 'sha256': digest(path)})
    if not files:
        raise ValueError('Empty release stage')
    return files


def build(stage, version, output, previous=None, notes='', display_version='', launcher_version='', channel=''):
    """channel: '' 正式版；'beta' 抢先测试版（启动器选了测试版通道才会读到，只发布到 download/beta/ 指针）"""
    if channel not in ('', 'beta'):
        raise ValueError('channel must be empty or beta')
    if display_version and not re.fullmatch(r'(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)', display_version):
        raise ValueError('Display version must be major.minor.patch')
    if launcher_version and not re.fullmatch(r'(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)', launcher_version):
        raise ValueError('Launcher version must be major.minor.patch')
    stage, output = Path(stage), Path(output)
    output.mkdir(parents=True, exist_ok=True)
    tag = f'v{version}'
    known = {}
    if previous:
        old = json.loads(Path(previous).read_text(encoding='utf-8'))
        if old.get('schema') != SCHEMA:
            raise ValueError('Unsupported previous manifest schema')
        if int(old['version']) >= int(version):
            raise ValueError('Release version must increase')
        known = old['blobs']
    files = collect(stage)
    blobs, packs = {}, []
    pack = output / pack_name(version)
    stream = pack.open('wb')
    try:
        for entry in files:
            sha, size = entry['sha256'], entry['size']
            if sha in blobs:
                continue
            if sha in known:
                blobs[sha] = known[sha]
                continue
            if size > MAX_PACK:
                raise ValueError(f"Single file exceeds pack limit: {entry['path']}")
            if stream.tell() + size > MAX_PACK:
                stream.close()
                packs.append(pack)
                pack = output / f'tower-pack-{tag}-part{len(packs)+1}.bin'
                stream = pack.open('wb')
            offset = stream.tell()
            method = write_blob(stage / entry['path'], stream, size)
            blobs[sha] = {'tag': tag, 'asset': pack.name, 'offset': offset, 'length': stream.tell() - offset,
                          'method': method, 'size': size}
        packs.append(pack)
    finally:
        stream.close()
    volumes = [{'asset': p.name, 'size': p.stat().st_size, 'sha256': digest(p)} for p in packs]
    total = sum(v['size'] for v in volumes)
    # A bilingual Markdown release keeps the default notes readable by older launchers.
    parts = re.split(r'(?im)^#{1,3}[ \t]+English[ \t]*\r?$', notes, maxsplit=1)
    bilingual = len(parts) == 2 and parts[0].strip() and parts[1].strip()
    manifest = {
        'schema': SCHEMA,
        'version': int(version),
        'displayVersion': display_version,
        'launcherVersion': launcher_version,
        'updateKind': 'package',
        'tag': tag,
        'notes': parts[0].rstrip() if bilingual else notes,
        **({'notesEn': parts[1].strip()} if bilingual else {}),
        **({'channel': channel} if channel else {}),
        'files': [{'path': e['path'], 'size': e['size'], 'sha256': e['sha256']} for e in files],
        'blobs': dict(sorted(blobs.items())),
        'pack': volumes[0],
        **({'packs': volumes} if len(volumes) > 1 else {}),
    }
    (output / MANIFEST).write_text(json.dumps(manifest, ensure_ascii=False, indent=1), encoding='utf-8')
    fresh = sum(1 for b in blobs.values() if b['tag'] == tag)
    print(f'{tag}: {len(files)} files, {len(blobs)} blobs ({fresh} new, {total / 1024 / 1024:.1f} MiB pack)')
    return manifest


def read_blob(pack_bytes, blob):
    """Decode one blob from its pack bytes (used by tests and by tools that verify an upload)."""
    raw = pack_bytes[blob['offset']:blob['offset'] + blob['length']]
    data = zlib.decompress(raw, -15) if blob['method'] == 'deflate' else raw
    if len(data) != blob['size']:
        raise ValueError('Blob size mismatch')
    return data


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('stage', type=Path)
    parser.add_argument('version', type=int)
    parser.add_argument('output', type=Path)
    parser.add_argument('--previous', type=Path)
    parser.add_argument('--notes', type=Path)
    parser.add_argument('--display-version', default='')
    parser.add_argument('--beta', action='store_true', help='mark the manifest as an early-access beta')
    args = parser.parse_args()
    build(args.stage, args.version, args.output, args.previous, args.notes.read_text(encoding='utf-8') if args.notes else '', args.display_version, channel='beta' if args.beta else '')

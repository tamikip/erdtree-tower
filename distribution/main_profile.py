"""Stage the already converted default profile without carrying over a local installation."""
import json
import os
import re
import shutil
import subprocess
import tempfile
from pathlib import Path
from verify_release_sources import verify_arenas
from release_pack import digest
from resource_filter import AFFIX_SPECS, BUILD_ONLY, is_audit_report

MAIN = 'erte-convergence'
METADATA = ('pack.id', 'main.sha256', 'changes.tsv', 'remaps.tsv', 'weapon-routing.tsv', 'merge-report.txt')
REQUIRED = ('regulation.bin', 'reward-catalog.txt', 'reward-details.tsv', 'affix-v2-catalog.txt',
            AFFIX_SPECS, 'weapon-instance-ice.tsv', 'convergence-spell-remaps.tsv', 'convergence-armor-passives.tsv',
            'material/allmaterial.matbinbnd.dcx', 'expansion-encounters.tsv',
            'affix-catalog.txt', 'talisman-catalog.txt', 'spell-affix-catalog.txt', 'shop-catalog.txt',
            'armor-prefix-rows.tsv', 'roster.tsv', 'roster-links.tsv', 'arenas-resources.txt', 'action/script/c0000.hks',
            'chr/c0000.behbnd.dcx', 'script/aicommon.luabnd.dcx', 'sfx/sfxbnd_commoneffects.ffxbnd.dcx',
            'menu/hi/00_solo.tpfbdt', 'menu/hi/00_solo.tpfbhd')
ASSET_TYPES = {'.bin', '.bnk', '.dcx', '.gfx', '.hks', '.json', '.mp3', '.otf', '.rgba',
               '.tpfbdt', '.tpfbhd', '.tsv', '.txt', '.wav'}


def check_path(path):
    if path.is_symlink() or getattr(path.stat(), 'st_file_attributes', 0) & 0x400:
        raise ValueError(f'Linked main profile input: {path}')


def verify_affix_specs(assets):
    # The catalog stores local IDs. Armor specs carry the inventory category bit.
    specs = {}
    with (assets / AFFIX_SPECS).open(encoding='utf-8-sig') as rows:
        next(rows, None)
        for line in rows:
            if not line.strip():
                continue
            item, origin, kind, tier, profile, _, mode, _, _ = line.rstrip('\r\n').split('\t')
            flag = 0x10000000 if kind == 'armor' else 0
            key = (kind, int(item) & ~flag)
            if key in specs or not -128 <= int(mode) <= 127:
                raise ValueError(f'Invalid affix specification: {key}')
            specs[key] = (int(origin) & ~flag, int(tier), int(profile))
    with (assets / 'affix-v2-catalog.txt').open(encoding='utf-8-sig') as rows:
        for line in rows:
            if not line.strip():
                continue
            kind, item, origin, tier, _, profile = line.rstrip('\r\n').split('|')
            if specs.pop((kind, int(item)), None) != (int(origin), int(tier), int(profile)):
                raise ValueError(f'Missing or inconsistent affix specification: {kind} {item}')
    if specs:
        raise ValueError(f'Uncatalogued affix specification: {next(iter(specs))}')


def validate(source, base):
    assets = source / 'scene-assets'
    check_path(source)
    check_path(assets)
    for path in [*(source / name for name in METADATA), *(assets / name for name in REQUIRED)]:
        check_path(path)
        if not path.is_file() or not path.stat().st_size:
            raise ValueError(f'Incomplete main profile: {path}')
    if (source / 'pack.id').read_text('utf-8-sig').strip() != MAIN:
        raise ValueError('Expected an erte-convergence main profile')
    if (source / 'main.sha256').read_text('utf-8-sig').strip().lower() != digest(base / 'regulation.bin'):
        raise ValueError('Main profile built against a different base regulation.bin')
    verify_affix_specs(assets)


def stage_main(source, stage, native):
    validate(source, stage / 'scene-assets')
    target = stage / 'expansions' / MAIN
    target.mkdir(parents=True)
    for name in METADATA:
        shutil.copy2(source / name, target / name)
    assets = source / 'scene-assets'
    for path in assets.rglob('*'):
        check_path(path)
        rel = path.relative_to(assets)
        if path.is_dir() or any(part.startswith('.') for part in rel.parts):
            continue
        if (path.suffix.lower() in ('.png', '.py', '.log', '.zz', '.bak', '.pdb')
                or rel.as_posix() in BUILD_ONLY or is_audit_report(rel)
                or path.name.endswith(('-build.json', 'generation.txt'))):
            continue
        if path.suffix.lower() not in ASSET_TYPES or not path.is_file():
            raise ValueError(f'Unexpected main profile asset: {rel}')
        dest = target / 'scene-assets' / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(path, dest)
    # Older conversions predate some tower cards. Never borrow remapped equipment icons.
    for card in (stage / 'scene-assets/reward-icons').glob('990[01][0-9][0-9].rgba'):
        if int(card.stem) > 990104:
            continue
        check_path(card)
        if card.stat().st_size != 160 * 160 * 4:
            raise ValueError(f'Invalid tower card: {card.name}')
        dest = target / 'scene-assets/reward-icons' / card.name
        if not dest.exists() or dest.stat().st_size != card.stat().st_size:
            dest.parent.mkdir(parents=True, exist_ok=True)
            shutil.copy2(card, dest)
    for name in (native, 'tower_transmog.dll', 'Launch-Preview.ps1', 'Tower-Loader.ps1', 'Tower.IconCodec.dll'):
        if name == 'Tower.IconCodec.dll' and not (stage / name).exists():
            continue
        shutil.copy2(stage / name, target / name)
    shutil.copytree(stage / 'loader/bin', target / 'loader/bin')
    if not (target / 'loader/bin/me3.exe').is_file():
        raise ValueError('Missing ME3 loader')
    (target / 'preview.me3').write_text(f"""profileVersion = "v1"
savefile = "ER_TOWER_ERC.sl2"
start_online = false

[[supports]]
game = "eldenring"

[[natives]]
path = '{native}'

[[packages]]
path = 'scene-assets'
""", encoding='utf-8')
    validate(target, stage / 'scene-assets')
    verify_arenas(stage)
    verify_arenas(target)


def previous_frames(previous, index=None):
    files = json.loads(previous.read_bytes())['files'] if previous else []
    if index:
        entry = next((f for f in files if f['path'] == 'asset-patches/main/index.json'), None)
        if not entry or digest(index) != entry['sha256']:
            raise ValueError('Previous main asset index does not match the previous release')
    return {int(match[1]): entry['sha256'] for entry in files
            if (match := re.fullmatch(r'asset-patches/main/([0-9]{5})\.zst', entry['path']))}


def keep_frame_paths(output, previous):
    # Older launchers can reuse identical bytes only at the same relative path.
    if not previous:
        return
    index = output / 'index.json'
    data = json.loads(index.read_bytes())
    frames = data['Frames']
    paths = [output / f'{i:05}.zst' for i in range(len(frames))]
    hashes = [digest(path) for path in paths]
    keep = {i: i for i, sha in enumerate(hashes) if previous.get(i) == sha}
    available = {}
    for i, sha in sorted(previous.items(), reverse=True):
        if i not in keep:
            available.setdefault(sha, []).append(i)
    for i, sha in enumerate(hashes):
        if i not in keep and available.get(sha):
            keep[i] = available[sha].pop()
    free = iter(sorted(set(range(len(frames))) - set(keep.values())))
    ids = [keep[i] if i in keep else next(free) for i in range(len(frames))]
    print(f'Main asset frames retained: {len(keep)}/{len(frames)}')
    if ids == list(range(len(frames))):
        return
    # A removed frame can leave a hole below a retained frame. No block references it.
    ordered = [{'Size': 0, 'Hash': ''}] * (max(ids) + 1)
    for i, target in enumerate(ids):
        ordered[target] = frames[i]
    data['Frames'] = ordered
    for asset in data['Files']:
        for block in asset['Blocks']:
            if block['Source'] >= len(ids):
                raise ValueError('Invalid main asset frame reference')
            if block['Source'] >= 0:
                block['Source'] = ids[block['Source']]
    moved = [(paths[i], output / f'{target:05}.zst') for i, target in enumerate(ids) if i != target]
    with tempfile.TemporaryDirectory(dir=output) as temp:
        for path, dest in moved:
            path.rename(Path(temp) / dest.name)
        for _, dest in moved:
            (Path(temp) / dest.name).rename(dest)
    index.write_bytes(json.dumps(data, ensure_ascii=False, separators=(',', ':')).encode('utf-8'))


def compact(project, stage, game, previous=None, previous_index=None):
    stage, game = stage.resolve(), game.resolve()
    runtime = stage / 'extensions/runtime'
    output = stage / 'asset-patches/main'
    if stage in (project.resolve(), game) or output.exists() or (stage / 'tower-install.json').exists():
        raise ValueError('Use a fresh distribution stage')
    check_path(output.parent)
    frames = previous_frames(previous, previous_index)
    build = ['dotnet', 'build', str(project / 'distribution/MainAssets'), '-c', 'Release',
             '-t:Rebuild', f'-p:SFROOT={runtime}']
    if os.environ.get('TOWER_MAIN_DEPS'):
        build.append(f"-p:TowerDependencies={Path(os.environ['TOWER_MAIN_DEPS']).resolve().as_posix()}/")
    with tempfile.TemporaryDirectory(prefix='tower-main-') as tmp:
        builder, reader = Path(tmp) / 'builder', Path(tmp) / 'reader'
        subprocess.run(build + ['-p:BuildAssets=true', '-o', str(builder)], check=True)
        subprocess.run(build + ['-p:BuildAssets=false', '-o', str(reader)], check=True)
        shutil.copy2(reader / 'MainAssets.dll', runtime)
        hints = [previous_index.resolve()] if previous_index else []
        subprocess.run(['dotnet', builder / 'MainAssets.dll', stage, game, output, *hints], check=True,
                       env=dict(os.environ, PATH=str(runtime) + os.pathsep + os.environ['PATH']))
    keep_frame_paths(output, frames)
    index = output / 'index.json'
    checksum = digest(index)
    subprocess.run([runtime / 'TowerConverter.exe', 'run', 'MainAssets.dll', stage, game, 'verify'],
                   cwd=runtime, check=True)
    if digest(index) != checksum:
        raise ValueError('Asset index changed during verification')
    remove_verified_assets(stage, json.loads(index.read_bytes()))


def remove_verified_assets(stage, catalog):
    roots = (stage / 'scene-assets', stage / 'expansions' / MAIN / 'scene-assets')
    files = set()
    for entry in catalog['Files']:
        for name in entry['Paths']:
            path = stage / name
            if (path in files or path.relative_to(stage).as_posix() != name or '..' in path.parts
                    or not any(path.is_relative_to(root) for root in roots)
                    or path.suffix not in ('.dcx', '.tpfbdt') or path.name == 'c0000.behbnd.dcx'):
                raise ValueError(f'Invalid compact asset: {name}')
            for parent in path.parents:
                if parent == stage:
                    break
                check_path(parent)
            check_path(path)
            if not path.is_file():
                raise ValueError(f'Missing compact asset: {name}')
            files.add(path)
    if not any(path.is_relative_to(roots[1]) for path in files):
        raise ValueError('Empty main asset set')
    for path in files:
        path.unlink()

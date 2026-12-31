"""Stage the already converted default profile without carrying over a local installation."""
import json
import os
import shutil
import subprocess
import tempfile
from pathlib import Path
from verify_release_sources import verify_arenas
from release_pack import digest
from resource_filter import BUILD_ONLY

MAIN = 'erte-convergence'
METADATA = ('pack.id', 'main.sha256', 'changes.tsv', 'remaps.tsv', 'weapon-routing.tsv', 'merge-report.txt')
REQUIRED = ('regulation.bin', 'reward-catalog.txt', 'reward-details.tsv', 'affix-v2-catalog.txt',
            'affix-catalog.txt', 'talisman-catalog.txt', 'spell-affix-catalog.txt', 'shop-catalog.txt',
            'armor-prefix-rows.tsv', 'roster.tsv', 'roster-links.tsv', 'arenas-resources.txt', 'action/script/c0000.hks',
            'chr/c0000.behbnd.dcx', 'script/aicommon.luabnd.dcx', 'sfx/sfxbnd_commoneffects.ffxbnd.dcx',
            'menu/hi/00_solo.tpfbdt', 'menu/hi/00_solo.tpfbhd')
ASSET_TYPES = {'.bin', '.bnk', '.dcx', '.gfx', '.hks', '.json', '.mp3', '.otf', '.rgba',
               '.tpfbdt', '.tpfbhd', '.tsv', '.txt', '.wav'}


def check_path(path):
    if path.is_symlink() or getattr(path.stat(), 'st_file_attributes', 0) & 0x400:
        raise ValueError(f'Linked main profile input: {path}')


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
        if path.suffix.lower() in ('.png', '.py', '.log', '.zz', '.bak', '.pdb') or rel.as_posix() in BUILD_ONLY or path.name.endswith(('-build.json', '-audit.tsv', 'generation.txt')):
            continue
        if path.suffix.lower() not in ASSET_TYPES or not path.is_file():
            raise ValueError(f'Unexpected main profile asset: {rel}')
        dest = target / 'scene-assets' / rel
        dest.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy2(path, dest)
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
    verify_arenas(stage)
    verify_arenas(target)


def compact(project, stage, game):
    stage, game = stage.resolve(), game.resolve()
    runtime = stage / 'extensions/runtime'
    output = stage / 'asset-patches/main'
    if stage in (project.resolve(), game) or output.exists() or (stage / 'tower-install.json').exists():
        raise ValueError('Use a fresh distribution stage')
    check_path(output.parent)
    build = ['dotnet', 'build', str(project / 'distribution/MainAssets'), '-c', 'Release',
             '-t:Rebuild', f'-p:SFROOT={runtime}']
    if os.environ.get('TOWER_MAIN_DEPS'):
        build.append(f"-p:TowerDependencies={Path(os.environ['TOWER_MAIN_DEPS']).resolve().as_posix()}/")
    with tempfile.TemporaryDirectory(prefix='tower-main-') as tmp:
        builder, reader = Path(tmp) / 'builder', Path(tmp) / 'reader'
        subprocess.run(build + ['-p:BuildAssets=true', '-o', str(builder)], check=True)
        subprocess.run(build + ['-p:BuildAssets=false', '-o', str(reader)], check=True)
        shutil.copy2(reader / 'MainAssets.dll', runtime)
        subprocess.run(['dotnet', builder / 'MainAssets.dll', stage, game, output], check=True,
                       env=dict(os.environ, PATH=str(runtime) + os.pathsep + os.environ['PATH']))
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

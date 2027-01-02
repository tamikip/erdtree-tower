"""Build a launcher-only update while preserving the complete Mod manifest."""
import argparse
import json
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import xml.etree.ElementTree as ET

from extension_build import build_converters
from release_pack import build, collect


COOP_DEFAULTS = ('seamless-preset.ini', 'SeamlessCoop/default.ini')
EXPANSION_SCRIPTS = ('Import-MainSave.ps1', 'Select-User.ps1', 'Install-ErteSlim.ps1', 'Install-ConvSlim.ps1', 'InstallGoals.ps1',
                     'goals-erte.dcx', 'goals-combined.dcx', 'Convert-User.ps1', 'Combine-User.ps1', 'Dedupe-ExpansionAssets.ps1')
EXPANSION_PATHS = frozenset('extensions/' + name.lower() for name in EXPANSION_SCRIPTS)


def stage_coop_defaults(project, stage):
    (stage / 'SeamlessCoop').mkdir(exist_ok=True)
    for name in COOP_DEFAULTS:
        shutil.copy2(project / name, stage / name)


def is_client(path):
    name = path.lower()
    return name in ('erdtreetowerlauncher.exe', 'erdtreetowerlauncher.exe.config') or name.startswith('launcher/')


def is_launcher(path):
    name = path.lower()
    return name in EXPANSION_PATHS or name in ('erdtreetowerlauncher.exe', 'erdtreetowerlauncher.exe.config',
                    'start-tower.ps1', 'launch-logged.ps1', 'tower-loader.ps1',
                    'diagnose-startup.ps1', '启动崩溃诊断.cmd',
                    'launch-preview.ps1', 'launch-seamless-tower.ps1', 'start-tower.cmd',
                    'start-solo.cmd', 'start-seamless.cmd',
                    'extensions/runtime/quality.dll', 'extensions/runtime/pools.dll',
                    'extensions/runtime/import.dll', 'extensions/runtime/combine.dll',
                    'extensions/runtime/towerconverter.dll', 'extensions/runtime/mainassets.dll',
                    'extensions/runtime/roster.dll') or name.startswith(('launcher/', 'loader/yafsml/', 'loader/affinity/'))


def build_update(stage, previous, version, launcher_version, output, notes='', *, client_only=False):
    old = json.loads(Path(previous).read_text(encoding='utf-8'))
    if old.get('schema') != 1 or not old.get('files') or not old.get('blobs'):
        raise ValueError('A complete previous release manifest is required')
    if version <= old['version']:
        raise ValueError('Release build number must increase')
    if not re.fullmatch(r'(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)', launcher_version):
        raise ValueError('Invalid launcher version')
    if old.get('launcherVersion') and tuple(map(int, launcher_version.split('.'))) <= tuple(map(int, old['launcherVersion'].split('.'))):
        raise ValueError('Launcher version must increase')
    fresh = collect(Path(stage))
    owned = is_client if client_only else is_launcher
    if any(not owned(f['path']) and (client_only or f['path'] not in COOP_DEFAULTS) for f in fresh):
        raise ValueError('Launcher-only stage contains Mod or unrelated files')
    if not any(f['path'] == 'ErdtreeTowerLauncher.exe' for f in fresh):
        raise ValueError('Missing launcher executable')
    replaced = {f['path'].lower() for f in fresh if f['path'] in COOP_DEFAULTS}
    new_names = {f['path'].lower() for f in fresh}
    retained = [f for f in old['files'] if (not owned(f['path']) or
                (f['path'].lower().startswith('extensions/runtime/') and f['path'].lower() not in new_names))
                and f['path'] != 'SHA256SUMS.txt'
                and f['path'].lower() not in replaced]
    names = [f['path'].lower() for f in old['files']]
    if len(names) != len(set(names)) or any(f['sha256'] not in old['blobs'] for f in old['files']):
        raise ValueError('Invalid previous file list')
    output = Path(output)
    if output.exists():
        raise ValueError('Output already exists; use a new release directory')
    with tempfile.TemporaryDirectory(prefix='tower-launcher-stage-') as tmp:
        staged = Path(tmp)
        shutil.copytree(stage, staged, dirs_exist_ok=True)
        entries = sorted(retained + fresh, key=lambda f: f['path'])
        sums = ''.join(f"{f['sha256']}  {f['path']}\n" for f in entries)
        (staged / 'SHA256SUMS.txt').write_text(sums, encoding='utf-8')
        result = build(staged, version, output, previous, notes, old.get('displayVersion', ''), launcher_version, old.get('channel', ''))
    result['files'] = sorted(result['files'] + retained, key=lambda f: f['path'])
    for entry in retained:
        result['blobs'][entry['sha256']] = old['blobs'][entry['sha256']]
    result['launcherVersion'] = launcher_version
    result['updateKind'] = 'launcher'
    (output / 'tower-release.json').write_text(json.dumps(result, ensure_ascii=False, indent=1), encoding='utf-8')
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--previous', required=True, type=Path, help='Complete latest tower-release.json')
    parser.add_argument('--build-number', required=True, type=int)
    parser.add_argument('--output', required=True, type=Path)
    parser.add_argument('--notes', type=Path)
    parser.add_argument('--client-only', action='store_true', help='Only replace the launcher executable, config and launcher/ directory')
    args = parser.parse_args()
    if args.output.exists():
        parser.error('Output already exists')
    project = Path(__file__).resolve().parents[1]
    csproj = project / 'launcher/Tower.Launcher/Tower.Launcher.csproj'
    version = ET.parse(csproj).findtext('.//Version')
    old = json.loads(args.previous.read_text(encoding='utf-8'))
    if not any(f['path'] == 'SeamlessCoop/ersc.dll' for f in old['files']):
        parser.error('Unified entry requires bundled Seamless: publish a full package update first')
    with tempfile.TemporaryDirectory(prefix='tower-launcher-build-') as tmp:
        root = Path(tmp)
        published = root / 'publish'
        subprocess.run(['dotnet', 'publish', str(csproj), '-c', 'Release', '-o', str(published)], check=True)
        stage = root / 'stage'
        (stage / 'launcher').mkdir(parents=True)
        for name in ('ErdtreeTowerLauncher.exe', 'ErdtreeTowerLauncher.exe.config'):
            shutil.copy2(published / name, stage / name)
        for dll in published.glob('*.dll'):
            if dll.name != 'Microsoft.Web.WebView2.Wpf.dll':
                shutil.copy2(dll, stage / 'launcher' / dll.name)
        shutil.copy2(published / 'runtimes/win-x64/native/WebView2Loader.dll', stage / 'launcher/WebView2Loader.dll')
        shutil.copytree(published / 'launcher/ui', stage / 'launcher/ui')
        shutil.copy2(published / 'launcher/sources.json', stage / 'launcher/sources.json')
        if not args.client_only:
            stage_coop_defaults(project, stage)
            for name in ('Start-Tower.ps1', 'Launch-Logged.ps1', 'Tower-Loader.ps1', 'Diagnose-Startup.ps1', '启动崩溃诊断.cmd'):
                shutil.copy2(project / 'distribution' / name, stage / name)
            for name in ('Launch-Preview.ps1', 'Launch-Seamless-Tower.ps1'):
                shutil.copy2(project / name, stage / name)
            (stage / 'Start-Tower.cmd').write_text(
                '@echo off\n"%SystemRoot%\\System32\\WindowsPowerShell\\v1.0\\powershell.exe" '
                '-NoProfile -ExecutionPolicy Bypass -File "%~dp0Start-Tower.ps1" %*\n', encoding='ascii')
            (stage / 'extensions' / 'runtime').mkdir(parents=True, exist_ok=True)
            for name in EXPANSION_SCRIPTS:
                shutil.copy2(project / 'extensions' / name, stage / 'extensions' / name)
            ext_rt = project / 'extensions' / 'runtime'
            if not ext_rt.is_dir():
                ext_rt = project.parent / 'extensions' / 'runtime'
            has_main = any(f['path'].lower() == 'asset-patches/main/index.json' for f in old['files'])
            build_converters(project, ext_rt, stage / 'extensions/runtime', main_reader=has_main)
            shutil.copytree(project / 'loader/yafsml', stage / 'loader/yafsml')
            shutil.copytree(project / 'loader/affinity', stage / 'loader/affinity', ignore=shutil.ignore_patterns('*.log'))
        release = build_update(stage, args.previous, args.build_number, version, args.output,
                               args.notes.read_text(encoding='utf-8') if args.notes else '', client_only=args.client_only)
        if args.client_only:
            shutil.make_archive(str(args.output / f'ErdtreeTowerLauncher-{version}'), 'zip', stage)
    mirror = args.output / 'mirror/releases'
    for folder in (mirror / 'download' / release['tag'], mirror / 'latest/download'):
        folder.mkdir(parents=True)
        shutil.copy2(args.output / 'tower-release.json', folder / 'tower-release.json')
    for volume in release.get('packs', [release['pack']]):
        shutil.copy2(args.output / volume['asset'], mirror / 'download' / release['tag'] / volume['asset'])
    print(f"Launcher {version}; Mod {release['displayVersion']}; {len(release['files'])} files preserved in full manifest")


if __name__ == '__main__':
    main()

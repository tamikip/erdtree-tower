"""Build the converters consumed by the bundled PowerShell scripts."""
import os
import shutil
import subprocess
import tempfile
from pathlib import Path


def converter_env(profile, game=None):
    env = os.environ.copy()
    if not game:
        game = env.get('ERDTREE_GAME_DIR')
    if not game:
        config = Path(profile).resolve().parents[1] / 'GamePath.txt'
        if config.is_file():
            game = config.read_text(encoding='utf-8-sig').strip()
    if game:
        game = Path(game).resolve()
        if (game / 'eldenring.exe').is_file() and (game / 'oo2core_6_win64.dll').is_file():
            env['PATH'] = str(game) + os.pathsep + env['PATH']
    return env


def build_converters(project, runtime, destination, *, main_reader=False):
    with tempfile.TemporaryDirectory(prefix="tower-converters-") as tmp:
        projects = [project / "extensions" / name.lower() / (name + ".csproj")
                    for name in ("Combine", "Quality", "Pools", "Import", "TowerConverter")]
        if main_reader:
            projects.append(project / "distribution/MainAssets/MainAssets.csproj")
        for csproj in projects:
            name = csproj.stem
            output = Path(tmp) / name
            subprocess.run(["dotnet", "build", str(csproj), "-c", "Release", "-t:Rebuild",
                            f"-p:SFROOT={runtime}", f"-p:TowerMain={project}", "-o", str(output)],
                           check=True)
            shutil.copy2(output / (name + ".dll"), destination / (name + ".dll"))

        roster_work = Path(tmp) / "Roster"
        env = os.environ.copy()
        env["SFROOT"] = str(runtime)
        subprocess.run(
            ["powershell", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File",
             str(project / "extensions" / "roster" / "Prepare.ps1"),
             "-Main", str(project), "-Work", str(roster_work)],
            env=env,
            check=True,
        )
        roster_dll = roster_work / "converter" / "bin" / "Release" / "net10.0" / "Roster.dll"
        if not roster_dll.is_file():
            raise SystemExit(f"Missing built Roster.dll at {roster_dll}")
        shutil.copy2(roster_dll, destination / "Roster.dll")

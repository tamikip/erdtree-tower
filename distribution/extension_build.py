"""Build the converters consumed by the bundled PowerShell scripts."""
import os
import shutil
import subprocess
import tempfile
from pathlib import Path


def build_converters(project, runtime, destination):
    with tempfile.TemporaryDirectory(prefix="tower-converters-") as tmp:
        for name in ("Combine", "Quality", "Pools", "Import"):
            csproj = project / "extensions" / name.lower() / (name + ".csproj")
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

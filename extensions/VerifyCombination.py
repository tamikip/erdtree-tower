"""Use the same verifier for developer builds and player installs."""
import os
from pathlib import Path
import subprocess
import sys

project = Path(__file__).resolve().parent / 'towerconverter'
packs = ('erte-convergence', 'erte-shs', 'convergence-shs', 'erte-convergence-shs')


def verify(base, pack, path):
    tool = project / 'bin/Release/net10.0/TowerConverter.dll'
    subprocess.run(['dotnet', tool, 'verify-combo', base, pack, path], check=True)


if __name__ == '__main__':
    folder = Path(sys.argv[1])
    runtime = os.environ.get('SFROOT') or project.parents[2] / 'extensions/runtime'
    subprocess.run(['dotnet', 'build', project, '-c', 'Release', '-v:q', f'-p:SFROOT={runtime}'], check=True)
    if len(sys.argv) == 4:
        verify(folder, sys.argv[2], Path(sys.argv[3]))
    else:
        for key in packs:
            verify(folder, key, folder / key)

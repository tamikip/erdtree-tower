"""Run with the installation directory as the first argument."""
from pathlib import Path
import tempfile, subprocess, shutil, os, sys

tower = Path(sys.argv[1])
with tempfile.TemporaryDirectory() as temp:
    root = Path(temp)
    folder = root/'EldenRing/123'
    folder.mkdir(parents=True)
    main = root/'expansions/erte-convergence'
    for rel in ('', 'expansions/erte','expansions/convergence','expansions/erte-convergence'):
        (root/rel/'scene-assets').mkdir(parents=True)
        for name in ('reward-catalog.txt','affix-catalog.txt','affix-v2-catalog.txt','spell-affix-catalog.txt','talisman-catalog.txt','shop-catalog.txt','armor-prefix-rows.tsv'):
            shutil.copyfile(tower/rel/'scene-assets'/name,root/rel/'scene-assets'/name)
        if rel:
            shutil.copyfile(tower/rel/'pack.id',root/rel/'pack.id')
    shutil.copyfile(tower/'expansions/erte-convergence/remaps.tsv',main/'remaps.tsv')

    def run(previous, network='Steam', conflict=False):
        result = subprocess.run(['powershell.exe','-NoProfile','-ExecutionPolicy','Bypass','-File',
            Path(__file__).with_name('Import-MainSave.ps1'),root,'erte-convergence',previous,network],
            env=dict(os.environ, APPDATA=temp),stderr=subprocess.PIPE)
        if conflict:
            assert result.returncode and b'EquipParamWeapon' in result.stderr, result.stderr
        elif result.returncode:
            sys.stderr.buffer.write(result.stderr)
            result.check_returncode()

    (folder/'ER0000.ertmpc').write_text('old')
    run('convergence', conflict=True)
    target = folder/'ER0000.ertmpec'
    assert not target.exists()
    original = folder/'ER0000.ertowercoop'
    original.write_text('base')
    rt = Path('seamless-entry/runtime')
    for slot in range(2,11):
        kit = root/rt/'journey-slots'/str(slot)/'tower-1-0.kit'
        kit.parent.mkdir(parents=True)
        kit.write_text(str(slot))
    (root/rt/'tower-1-0.journey').write_text('1 10')
    run('base')
    assert target.read_text() == 'base'
    for item in (root/rt).rglob('tower-*'):
        assert (main/item.relative_to(root)).read_bytes() == item.read_bytes()
    target.write_text('existing')
    run('base')
    assert target.read_text() == 'existing' and original.read_text() == 'base'
    (folder/'ER0000.ertfxe').write_text('erte')
    run('erte','OnlineFix')
    assert (folder/'ER0000.ertfxec').read_text() == 'erte'
    print('PASS')

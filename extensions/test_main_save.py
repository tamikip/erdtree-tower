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

    scripts = Path(__file__).resolve().parent
    (root/'extensions').mkdir()
    shutil.copyfile(scripts/'Import-MainSave.ps1', root/'extensions/Import-MainSave.ps1')
    shutil.copyfile(scripts.parent/'distribution/Start-Tower.ps1', root/'Start-Tower.ps1')
    (root/'eldenring.exe').touch()
    (root/'Launch-Seamless-Tower.ps1').write_text(
        'param([switch]$CheckOnly)\nif (!$CheckOnly) { Write-Output "MOCK_GAME" }')

    def launch(*args, expected=0, message=''):
        error = root/'error.txt'
        error.unlink(missing_ok=True)
        result = subprocess.run(['powershell.exe','-NoProfile','-NonInteractive','-ExecutionPolicy','Bypass',
            '-File', root/'Start-Tower.ps1','-GameDir',root,'-Network','Steam','-ErrorFile',error,*args],
            env=dict(os.environ, APPDATA=temp),capture_output=True)
        reason = error.read_text(encoding='utf-8') if error.exists() else ''
        assert result.returncode == expected, (result, reason)
        assert message in reason and (b'MOCK_GAME' in result.stdout) == (expected == 0), (result, reason)

    target = folder/'ER0000.ertmpec'
    original = folder/'ER0000.ertowercoop'
    (folder/'ER0000.ertmps').write_text('shura')
    (folder/'ER0000.ertfxe').write_text('erte')
    launch()
    assert not target.exists()
    conv = folder/'ER0000.ertmpc'
    conv.write_text('old')
    run('convergence', conflict=True)
    launch(expected=42, message='EquipParamWeapon')
    original.write_text('base')
    launch(expected=42, message='多个旧存档')
    launch('-PreviousProfile','none')
    assert not target.exists() and conv.read_text() == 'old' and original.read_text() == 'base'
    backup = target.with_suffix('.ertmpec.bak')
    backup.write_text('backup')
    launch(expected=1, message='备份档')
    assert backup.read_text() == 'backup' and not target.exists()
    backup.unlink()
    orphan = main/'seamless-entry/runtime/journey-slots/10/tower-1-0.kit'
    orphan.parent.mkdir(parents=True)
    orphan.write_text('existing journey')
    launch(expected=1, message='旅程进度')
    assert orphan.read_text() == 'existing journey' and not target.exists()
    orphan.unlink()
    conv.unlink()
    second = root/'EldenRing/456/ER0000.ertowercoop'
    second.parent.mkdir()
    second.write_text('other account')
    launch(expected=42, message='多个旧存档')
    assert not target.exists() and not second.with_suffix('.ertmpec').exists()
    second.unlink()
    print('Auto migration conflict checks passed')
    rt = Path('seamless-entry/runtime')
    for slot in range(2,11):
        kit = root/rt/'journey-slots'/str(slot)/'tower-1-0.kit'
        kit.parent.mkdir(parents=True)
        kit.write_text(str(slot))
    (root/rt/'tower-1-0.journey').write_text('1 10')
    pending = root/rt/'tower-1-0.party-award'
    pending.write_text('pending')
    launch(expected=42, message='联机奖励')
    assert not target.exists() and not (main/rt/'tower-1-0.journey').exists()
    pending.unlink()
    launch()
    assert target.read_text() == 'base'
    for item in (root/rt).rglob('tower-*'):
        assert (main/item.relative_to(root)).read_bytes() == item.read_bytes()
    target.write_text('existing')
    conv.write_text('old')
    launch()
    run('base')
    assert target.read_text() == 'existing' and original.read_text() == 'base'
    erte = root/'expansions/erte'
    retained = erte.with_name('erte.backup-20261230-112233')
    erte.rename(retained)
    shutil.copytree(retained, erte)
    (retained/'.tower-pruned').touch()
    kit = Path('seamless-entry/onlinefix-runtime/journey-slots/10/tower-1-0.kit')
    (retained/kit).parent.mkdir(parents=True)
    (retained/kit).write_text('retained progress')
    run('auto','OnlineFix')
    assert (main/kit).read_text() == (retained/kit).read_text() == 'retained progress'
    assert (folder/'ER0000.ertfxec').read_text() == 'erte'
    shura = root/'expansions/erte-convergence-shs'
    shutil.copytree(main/'scene-assets', shura/'scene-assets')
    shutil.copyfile(main/'remaps.tsv', shura/'remaps.tsv')
    (shura/'pack.id').write_text(shura.name)
    old_shura = root/'expansions/shs'
    shutil.copytree(root/'scene-assets', old_shura/'scene-assets')
    (old_shura/'pack.id').write_text(old_shura.name)
    launch('-Expansion', shura.name)
    assert (folder/'ER0000.ertmpecs').read_text() == 'shura'
    assert target.read_text() == 'existing'
    print('PASS')

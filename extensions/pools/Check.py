import sys
from collections import Counter
from pathlib import Path


def check(ok, message):
    if not ok:
        raise ValueError(message)


def table(path):
    return [row.split('|') for row in path.read_text(encoding='utf-8-sig').splitlines()]


def verify(pack, folder):
    parts = pack.split('-')
    scene = folder / 'scene-assets'
    runtime = (folder / 'erdtree_tower_preview_v146.dll').read_bytes()
    universal = b'ASSETS_ROOT scene_assets=' in runtime
    for name in ('shop-catalog.txt', 'shop-extras.txt', 'reward-catalog.txt', 'enemy-pools.txt',
                 'boss-pool.txt', 'party-pool-slots.tsv', 'expansion-encounters.tsv'):
        data = (scene / name).read_bytes()
        if universal:
            check(bool(data), 'Empty runtime table: ' + name)
        else:
            check(data and (data in runtime or data.replace(b'\r\n', b'\n') in runtime), 'DLL mismatch: ' + name)
    stock = table(scene / 'shop-catalog.txt')
    extras = table(scene / 'shop-extras.txt')
    for key, group, price, zh, *_ in table(Path(__file__).with_name('supplies.tsv')):
        rows = [r for r in extras if r[1:3] == ['3', key]]
        expected_row = [group, '3', key, price, '1' if group == 'grease' else '-1', zh]
        check(rows == ([expected_row] if 'erte' in parts else []), 'Supply mismatch: ' + key)
    weapons = Counter(r[1] for r in stock if r[0] == '0')
    weapons.update(r[2] for r in extras if r[1] == '0')
    changes = table(folder / 'changes.tsv')
    for kind, key, name in changes:
        if kind == 'weapon':
            check(weapons[key] == (0 if key == '180000' else 1), 'Invalid offer: ' + name)
    check(len(stock) == len({tuple(r[:2]) for r in stock}), 'Duplicate stock')
    expected = [r for r in table(Path(__file__).with_name('encounters.tsv')) if r[0] in parts]
    actors = table(scene / 'expansion-encounters.tsv')
    check(len(actors) == len(expected), 'Encounter count')
    field = table(scene / 'enemy-pools.txt')[281:]
    bosses = table(scene / 'boss-pool.txt')[172:]
    slots = table(scene / 'party-pool-slots.tsv')
    check(len(field) + len(bosses) == len(actors), 'Roster count')
    check([int(r[5]) for r in slots] == list(range(48040000, 48040000 + len(slots))), 'Slot overlap')
    start = 540
    for row, actor in zip(expected, actors):
        origin, act, role, model, source, ai, _, dlc, zh, tw, en = row
        if origin == 'convergence':
            script = scene / 'action' / 'script' / f'c{int(model):04d}.hks'
            check(script.is_file() and script.stat().st_size > 0, f'Missing actor script: {script.name} ({zh})')
        npc = actor[1]
        check(actor == [model, npc, role, zh, en, tw] and model != '8132', 'Wrong actor: ' + zh)
        if role == 'boss':
            entry = next(r for r in bosses if r[3] == model)
            check(entry[0] == act and entry[4:6] == [source, ai] and entry[10] == 'pool' and
                  entry[8].endswith('_dlc') == (dlc == '1') and int(npc) == 950000002 + 2 * int(entry[2]), zh)
        else:
            entry = next(r for r in field if r[2] == model)
            check(entry[:2] == [act, role] and entry[6:] == ['ext', source, ai] and
                  entry[5] == ('dlc' if dlc == '1' else 'party') and int(npc) == 900000000 + int(source), zh)
        for copy in range({'weak': 4, 'elite': 3, 'boss': 1}[role]):
            check(slots[start][:5] == [act, npc, model, ai, str(copy)], 'Party slot: ' + zh)
            start += 1
    check(start == len(slots) <= 600, 'Slot count')
    print(pack, 'verified:', len(field), 'field,', len(bosses), 'bosses,', start, 'party slots')


if __name__ == '__main__':
    verify(sys.argv[1], Path(sys.argv[2]))

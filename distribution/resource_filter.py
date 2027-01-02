"""Audited download exclusions. Keep all source files and unknown runtime assets."""

EMBEDDED = frozenset({
    'affix-details.tsv', 'affix-rarities.tsv',
    'affix-v2-details.tsv', 'affix-v2-rarities.tsv',
    'protected-ash-pools.tsv', 'random-ash-details.tsv', 'random-ash-weapon-rows.txt',
    'custom-spirit-definitions.tsv',
    'reward-rarities.tsv', 'talisman-definitions.tsv', 'talisman-details.tsv', 'talisman-rarities.tsv',
})

BUILD_ONLY = frozenset({
    'inscription-art/cores_process.py', 'inscription-art/great_runes_process.py',
    'inscription-art/traits_slice.py',
    'heretical-rise-start.json', 'vanilla-talisman-quality.tsv',
    'affix-effect-remap.tsv', 'random-ashes.tsv',
    'retired-spell-strip.json', 'reward-art/extra-icons.txt',
    'reward-art/rare-blue-generation.txt', 'reward-art/rarity-generation.txt',
    'reward-art/detail-generation.txt', 'reward-art/detail-ornaments.png', 'reward-art/detail-stone.png',
})

EXCLUSIONS = {**dict.fromkeys(EMBEDDED, 'embedded in the DLL via include_str!'),
              **dict.fromkeys(BUILD_ONLY, 'scene-builder input/output or art-generation notes')}


AFFIX_SPECS = 'affix-v2-audit.tsv'


def is_audit_report(relative):
    path = str(relative).replace('\\', '/')
    return path.endswith('-audit.tsv') and path != AFFIX_SPECS


def include_scene_asset(relative):
    path = str(relative).replace('\\', '/')
    if path.startswith('dance/') and path.lower().endswith('.wav'):
        return path in ('dance/song1.wav', 'dance/song2.wav')
    return path not in EXCLUSIONS and not is_audit_report(path)

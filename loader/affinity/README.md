# Know Your Affinity

An Elden Ring mod: when you put an Ash of War on a weapon, every affinity in the list shows its total attack power, so
you can compare them without adding up the numbers yourself.

- **The total**, and in blue or red the difference from the weapon as it is now.
- **A bar** split by damage type: physical grey-brown, magic blue, fire red, lightning yellow, holy gold. The best in the
  list is full width.
- **A small line** when the damage is split or there is a status effect: "Physical 253   Magic 145   Frost buildup 102".

The numbers come from the game's own calculation, so your stats, grip and unmet requirements count as they do in the
weapon panel. The list uses the grip you had when you opened it: two-hand the weapon first to compare it two-handed. A
bigger total isn't always more damage: an enemy's defences count against each damage type separately.

## Requirements and install
- `eldenring.exe` 2.7.2.0. On any other version the mod changes nothing (its log says which version it found).
- ModEngine 2 or me3, the game offline with Easy Anti-Cheat off.
- Copy the zip's `KnowYourAffinity` folder (in `Game\mods`) into your ModEngine 2 folder, next to `launchmod_eldenring.bat`.
- Add the dll to `external_dlls` in `config_eldenring.toml`, with a comma between it and any already there:
  `external_dlls = [ "KnowYourAffinity\\KnowYourAffinity.dll" ]`

To remove it, take that line out and delete the `KnowYourAffinity` folder. It never changes the game's files or your save.
Names are in the game's language. If something looks wrong, see `KnowYourAffinity.log` in the mod's folder.

## Files (for building it)
- `src/` - the mod. `build.cmd` builds it with Visual Studio 2022, `build.cmd release` packs the zip, `build.cmd test` runs
  the offline tests (they read the installed game's files, none of which are here).
- `tools/` - Python 3: `movie.py` (our fields in the menu; writes `src/RowTags.h`), `attack.py` (the attack power formula).
- `dev/` - a loader that swaps builds while the game runs; never shipped.
- `tests/` - the offline tests; `hooks.cpp` runs our menu file hook beside other mods', in every load order.
- `docs/findings.md` - what we worked out from the game, and how.
- `extern/minhook` - MinHook by Tsuda Kageyu (BSD 2-Clause, `THIRD-PARTY-NOTICES.txt`).

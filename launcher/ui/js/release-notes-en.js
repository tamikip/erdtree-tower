// English player notes for releases that predate bilingual manifests.
window.towerEnglishReleases = {
  v146: `## Journeys and progression
- Keep up to ten journeys per character. Levels, equipment and progress are separate. Account progression is shared. Select a different slot at Roundtable Hold and restart the game. In co-op, suspend together, load matching journeys separately, then regroup.
- All 84 traits now use class-specific loadouts across seven classes. Shared cores remain. The reliquary has new equip animations. Weapon preferences are saved per class and apply next run. Training levels are shared.
- Check flask limits on the build screen and enemy details before battle.

## Balance
- Starsurge now grants 15% per stack for the first two stacks, down from 20%. The base floor drops from 5% to 4%, the cap from 8× to 6×, and the extra explosion from 200% to 150% per hit.
- Jump shots gain 40% instead of 100%. Both arrow buildup effects drop from 40 to 25. Bleeding a frostbitten enemy now deals 25% of maximum HP instead of 8%, or 10% instead of 2% against bosses, then clears frostbite. Frostbite slows actions by 100% for 3s instead of 50% for 10s, with the same 20% damage penalty.
- Spirit kills grant 2% damage and 1% multiplicative damage reduction per stack, down from 3% and 2%. A lone spirit group loses its 2% healing per second but keeps 30% damage and 20% damage reduction.
- Blast merges into Martyr. On death, restore 15/22/30/40% HP and 20% FP to the summoner and deal 10/14/18/25% of maximum HP within 6m, or 1.5/2/2.5/3% against bosses. Swift changes from 20/30/40/55% to 10/15/20/25%. Below 40% HP, Fury changes from 30/40/50/65% to 15/20/25/35%, retaining 2% healing per second.

## Other changes
- Shops stock No Skill for 1,000 runes. Bows and crossbows use separate skill pools. Rune Arcs last until the act ends or you die.
- Added a 500,000 HP training dummy for testing without percentage damage. Simplified event menus and linked dance volume to background music.
- Fixed repeated falls at the invisible bridge, invisible enemies, incomplete boss health bars and missing affix names. Launcher 1.9.6 updates Workshop, troubleshooting, bilingual announcements and diagnostic exports.`,
  v145: `## Before updating
Finish any runs you want to keep on the old version. On first load for each character, unfinished runs, paused runs and reconnect data move to restart-backups. Those runs cannot be resumed. Characters, class mastery, inscriptions, weapon preferences, titles, appearances and history are kept. New journeys can still be paused and resumed.

## Classes and progression
- Deadeye starts with a Black Bow and a unique dagger. Charge a shot for two seconds to spend 5 FP and 25 stamina without consuming an Eye. Three seconds costs 10 FP, 50 stamina and one Eye.
- Deadeye has 12 inscription traits across four tiers. Its Hawkeye oath grants 20/25/30% more damage from at least 10 metres away.
- Choose a Great Rune, learn traits and forge Erdtree Cores in the Journey Archive. Three slots are safe. Each of the two overload slots multiplies damage taken by 1.12. Star Surge stacks up to 8× damage.
- Matching traits now give equal bonuses across classes. Compared with beta, Crimson Flask healing went from 5% to 6% and rune gain from 8% to 6%. Tier III physical attack rose from 2/4/5% to 6%, fire, lightning and holy attack from 3% to 6%, max HP from 5/6% to 7%, and elemental damage reduction from 3% to 4%. Tier IV physical attack went from 8% to 10%, damage reduction from 7% to 6%, discounts from 8% to 10%, and starting runes from 300 to 400.

## Combat and gear
- New primary affixes for weapons and armor replace the old four armor categories. The gauntlet critical-hit recovery effect now triggers once per critical hit.
- There are now 59 embers. Lighter equipment reduces stamina costs by up to 75% with Deadly Dance. Fixed its interaction with heavy armor equip load. A successful foresight dodge grants two seconds of invulnerability. Death Flame deals 25% more damage at or below 30% enemy HP and explodes on a kill.
- Rune Arcs have a 6% base chance in normal combat and chest rooms. Their effects last for that room in this version. Smithing Stone chance in normal and elite battles fell from 15% to 10%.
- Adjusted all three acts’ encounters and spirit hit reactions. The revival ember lets spirits survive at 1 HP and return to full health after five seconds without taking another hit. The iron ball ash summons one spirit. Fixed duplicate spirit refunds blocking rewards.

## Co-op and launcher
- Press T for party chat, Enter to send and Esc to cancel. Combat continues while typing. The host sets co-op rules.
- Launcher 1.9.5 adds the Workshop, custom classes and segmented downloads. The bundle includes a regulation merge tool. All players should restart on the same version with matching gameplay plugins and merged files.`,
  v142: '- Fixed the beta channel switching sources when GitCode returned prerelease records.',
  v141: `- Shared menu atlases retain both graphics settings and languages. Launcher 1.9.4 adds segmented downloads and fixes timeouts while data is arriving.
- Restored the Rune Arc icon, set its drop rate to 6% in combat and chest rooms, and fixed duplicate and delayed rewards. Smithing Stone drops fell from 15% to 10%.
- Disabled the custom rain of arrows ash while keeping the original bow skill. Scarabs now appear only in timed events.
- Fixed shop access, repeated gear rewards, spirit revival records, inscription text and armor icons. Back up saves and match party versions.`,
  v139: '- Corrected the Beta 2 label in Launcher 1.9.3, release history and the bundled wiki. Gameplay is unchanged.',
  v138: `- Inscriptions, Erdtree Cores and Great Runes replace auras.
- Launcher 1.9.2 adds Workshop search, filters, icons and plugin management. Fixed a crash when selecting the seventh class.
- Reworked six speed bonuses for existing gear. Adjusted enemy pools and fixed a loading crash.
- Restored quality icons for 198 spells, 136 ash icons and 50 ember pickup icons. Use the same beta version across the party.`,
  v102: '- Added merchant challenges and shared Bell Bearings. Reduced combat countdowns to three seconds. Adjusted co-op bosses, ember stacking and loading diagnostics. Launcher 1.2.0 adds release history and log shortcuts.',
  v101: '- Fixed co-op spirit refunds, critical-hit rune loss and early corpse cleanup. Smithing Stones stack and carry over. Added shop upgrades and optional aura visuals.',
  v100: '- Disabled the pre-battle floor effect. Fixed twin summons, arena placement, spirit tuning and DLC co-op setup.',
  v99: '- Fixed route controls and missing affinity options. Added Seamless Co-op 2.0.2 support while retaining 2.0.1 compatibility. Includes high-DPI fixes.',
  v98: '- Fixed launcher alignment and clipping on high-DPI displays, refreshed cached assets and added dark scrollbars. The mod stays at 1.1.0.',
  v97: '- Added class mastery and starting talisman selection at Roundtable Hold. Fixed PowerShell launch failures and improved interrupted updates.',
  v96: '- Added a graphical launcher, incremental updates, co-op encounters, new difficulty modifiers, equipment and boss labels, a DPS dummy and spirit refunds.'
};

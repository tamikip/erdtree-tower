use super::{Magic, SoloParamRepository};
use fromsoftware_shared::FromStatic;
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};

const FREE: u8 = 0;
const NONE_ALLOWED: u8 = 19;

// Each list contains the original Magic IDs and persistent effects cleared on a school change.
#[rustfmt::skip]
const SCHOOLS: &[(&[u32], &[i32])] = &[
    (&[ // glint
        4001, 4010, 4020, 4021, 4030, 4070, 4080, 4120, 4130, 4131,
        4140, 4150, 4160, 4170, 4200, 4301, 4302, 4360, 4380, 4381,
        4430, 4440, 4450, 4460, 4470, 4480, 4630, 7040, 7041, 2004300,
        2004320, 2004500, 2004510, 2004520, 2004530,
    ], &[
        1413010, 1413110, 1414000, 1416000, 1417000, 1446000, 1446010, 1447000, 1448010,
    ]),
    (&[ // gravity
        4100, 4110, 4700, 4701, 4702, 4710, 4711, 4712, 4720, 4721,
        4722, 4730, 4731, 4740, 4750, 4760, 4770, 4780, 4790, 4791,
        2004700, 2004710, 2007400, 2007410, 2007420, 2007430, 2007440, 2007450,
    ], &[
        1477000, 1477010, 1477020, 1477100, 1477110, 1477120, 1479000, 1479100, 21740000, 21740001,
        21740002, 21740003, 21740004, 21740005, 21740006, 21740007, 21740008, 21740009, 21740010, 21740011,
        21740012, 21740013, 21740014, 21740015, 21740016, 21740017, 21740018, 21740019, 21740030, 21740031,
        21740032, 21740033, 21740034, 21740035, 21740036, 21740037, 21740038, 21740039, 21740040, 21740041,
        21740042, 21740043, 21740044, 21740045, 21740046, 21740047, 21740048, 21740049, 21740060, 21740061,
        21740062, 21740063, 21740064, 21740065, 21740066, 21740067, 21740068, 21740069, 21740070, 21740071,
        21740072, 21740073, 21740074, 21740075, 21740076, 21740077, 21740078, 21740079,
    ]),
    (&[ // dragonkin
        4370, 4390, 4520, 4530, 4531, 4540, 4550, 4551, 4560, 4570,
        4580, 4581, 4590, 4640, 4641, 4642, 5100, 5110, 5120, 5130,
        5131, 5136, 5140, 5150, 5155, 5160, 5170, 5180, 5190, 6921,
        2004310,
    ], &[
        1458000, 1458100, 1459005, 1459007, 1513000, 1513001, 1513002, 1513005, 1513100, 1513500,
        1513501, 1513502, 1513505, 1514000,
    ]),
    (&[ // magma
        4800, 4801, 4802, 4810, 4811, 4820, 4830, 4840, 4841, 4842,
        4850, 4851, 4852, 4853, 4854, 4860, 4861, 4870, 4871, 4872,
        4880, 4881, 4890, 4891, 7010, 7011,
    ], &[
        1485000, 1485100, 1485210, 1485300, 1485400,
    ]),
    (&[ // storm
        5200, 5201, 5202, 5210, 5211, 5220, 5221, 5222, 5230, 5232,
        5240, 5241, 5242, 5250, 5260, 5261, 5270, 5271, 5280, 5281,
        5282, 5285, 5290, 5291, 5292, 5293, 2007730,
    ], &[
        1521100, 1525000, 1526000, 1526100, 1528000, 1528100, 1528200, 1528500,
    ]),
    (&[ // night
        4040, 4050, 4210, 4220, 4600, 4601, 4602, 4603, 4604, 4605,
        4609, 4610, 4620, 4621, 4650, 4651, 4652, 4660, 4670, 4671,
        4672, 4690, 4691, 6500, 6501, 6510, 6520, 6530,
    ], &[
        1465201, 1466000, 1467000, 1467100, 1467200, 1651000,
    ]),
    (&[ // necro
        5000, 5001, 5002, 5010, 5011, 5012, 5020, 5021, 5022, 5023,
        5030, 5031, 5050, 5060, 5061, 5070, 5080, 5081, 5082, 5090,
        5091, 2005000, 2006200, 2006210, 2006220, 2006230, 2006250, 2006260, 2007020,
    ], &[
        1505003, 1507000, 1508000, 1509000, 1509100, 21626000,
    ]),
    (&[ // frost
        4361, 4400, 4401, 4402, 4403, 4411, 4412, 4413, 4414, 4415,
        4416, 4420, 4421, 4422, 4423, 4424, 4431, 4432, 4490, 4491,
        4492, 4493, 4494, 4495, 7020, 7021,
    ], &[
        1441300, 1441400, 1441500, 1441600, 1449000,
    ]),
    (&[ // aberrant
        4900, 4901, 4910, 4911, 4920, 4921, 4930, 4931, 4932, 4940,
        4941, 4950, 4951, 4960, 4970, 4971, 4972, 4980, 4990, 4991,
        2004900, 2004910, 2004920, 2004930, 2004940, 2006680,
    ], &[
        1492000, 1496001, 1497101, 1497201, 1498000, 1499000, 1499100, 21490000,
    ]),
    (&[ // giantsflame
        6000, 6001, 6010, 6020, 6030, 6031, 6040, 6050, 6060, 6070,
        6080, 6100, 6110, 6111, 6120, 6130, 6140, 6150, 6190, 6191,
        7000, 7001, 7900, 2007800, 2007810, 2007820,
    ], &[
        1605000, 1606000, 1607000, 1608000, 1608003, 1608004, 1790000,
    ]),
    (&[ // fundi
        6400, 6410, 6420, 6422, 6423, 6424, 6610, 6630, 6640, 6641,
        6700, 6701, 6710, 6720, 6730, 6740, 6741, 6750, 6760, 6770,
        6790, 6791, 6792, 6793, 6794, 2006400, 2006670, 2006690, 2006700, 2006710,
    ], &[
        1674000, 1676000, 1676005, 1677000, 1679000, 1679005, 1679100, 1679105, 1679200, 1679205,
        1679300, 1679305, 1679400, 1679405,
    ]),
    (&[ // bestial
        6800, 6801, 6810, 6811, 6820, 6821, 6822, 6830, 6840, 6841,
        6842, 6850, 6851, 6852, 6860, 6861, 6870, 6871, 6890, 6891,
        7060, 7080, 7090, 7500, 7510, 2006650, 2006800, 2007700, 2007710, 2007720,
        2007740, 2007750, 2007760,
    ], &[
        1684000, 1684050, 1684100, 1684150, 1684200, 1684210, 1684220, 1685000, 1685050, 1685100,
        1685200,
    ]),
    (&[ // cult
        5040, 5041, 5042, 5043, 5044, 6900, 6901, 6902, 6903, 6910,
        6920, 6922, 6930, 6931, 6932, 6940, 6941, 6960, 6970, 6971,
        6980, 6981, 6990, 6991, 6992, 6993, 2006900, 2006910, 2006920,
    ], &[
        1504200, 1696000, 1697001, 1697105, 1699001, 1699002, 1699003, 1699004, 1699005, 1699006,
        1699007, 1699008, 1699009, 1699010, 1699011, 1699012, 1699013, 1699014, 1699015, 1699301,
        1699302, 1699303, 1699304, 1699305, 1699306, 1699307, 1699308, 1699309, 1699310, 1699311,
        1699312, 1699313, 1699314, 1699315, 21692000,
    ]),
    (&[ // godskin
        6200, 6201, 6202, 6210, 6211, 6220, 6221, 6222, 6223, 6224,
        6225, 6230, 6231, 6240, 6250, 6260, 6261, 6262, 6270, 6280,
        6290, 6291, 6292, 6293, 7530,
    ], &[
        1625000, 1626000, 1626100, 1626200,
    ]),
    (&[ // frenzy
        7300, 7301, 7310, 7311, 7312, 7320, 7321, 7322, 7323, 7330,
        7331, 7332, 7341, 7350, 7351, 7360, 7361, 7370, 7380, 7381,
        7390, 2007300, 2007310, 2007320, 2007330,
    ], &[
        1733010, 1735000, 1738000, 1738100, 1739000,
    ]),
    (&[ // bloodflame
        6300, 6301, 6302, 6303, 6304, 6311, 6312, 6313, 6314, 6315,
        6320, 6321, 6322, 6323, 6324, 6325, 6350, 6360, 6370, 6371,
        2006300, 2006310, 2006320, 2006330, 2006340, 2006350,
    ], &[
        1630400, 1632000, 1632300, 1632400, 1637000, 1637100,
    ]),
    (&[ // rot
        7030, 7031, 7200, 7201, 7210, 7211, 7212, 7220, 7222, 7230,
        7240, 7241, 7242, 7250, 7251, 7252, 7260, 7270, 7271, 7280,
        7281, 7282, 7283, 7284, 7290, 7291, 7292, 2006660, 2007200, 2007210,
    ], &[
        1723000, 1725000, 1725010, 1725020, 1725100, 1725110, 1725120, 1729000, 1729100, 1729200,
        1729250, 1729260,
    ]),
    (&[ // mystic
        7400, 7401, 7402, 7410, 7413, 7414, 7420, 7421, 7422, 7430,
        7431, 7432, 7440, 7441, 7442, 7450, 7460, 7470, 7471, 7480,
        7481, 7482, 7490, 7491, 7492, 2007600, 2007610,
    ], &[
        1741000, 1741300, 1748000, 1748100, 1748200,
    ]),
];

fn choice(active: &[i32]) -> u8 {
    match active
        .iter()
        .copied()
        .filter(|n| (390_000..=392_500).contains(n) && n % 100 == 0)
        .min()
    {
        Some(id @ 390_700..=392_400) => ((id - 390_600) / 100) as u8,
        Some(_) => NONE_ALLOWED,
        None => FREE,
    }
}

fn blocked(allowed: u8, school: u8) -> bool {
    allowed != FREE && allowed != school
}

struct Catalog {
    rows: Vec<(u32, u8)>,
    effects: HashMap<i32, u8>,
    toggles: Vec<(i32, i32, i32)>,
}

fn remaps(lines: &str, prefix: &str) -> HashMap<u32, u32> {
    lines
        .lines()
        .filter_map(|line| {
            let mut cols = line.strip_prefix(prefix)?.split('\t');
            Some((cols.next()?.parse().ok()?, cols.next()?.parse().ok()?))
        })
        .collect()
}

// Slim builds can omit remaps.tsv. Only recognize the verified Convergence rows.
fn original_spell(id: u32, motion: u8, first: i32) -> Option<u32> {
    match (id, motion, first) {
        (26257, 8, 10453000) => Some(4530),
        (26258, 79, 160000028 | 160000053) => Some(5002),
        (26259, 31, 1607010) => Some(6070),
        _ => None,
    }
}

fn infer_effect_remaps(effects: &mut HashMap<u32, u32>, spell: u32, first: i32) {
    match (spell, first) {
        (6370, 157000011) => {
            effects.entry(1637000).or_insert(157000008);
            effects.entry(1637020).or_insert(157000011);
        }
        (5050, 157000001) => {
            effects.entry(1505003).or_insert(157000004);
        }
        _ => {}
    }
}

impl Catalog {
    fn build(
        moves: &HashMap<u32, u32>,
        effects: &HashMap<u32, u32>,
        variants: impl Iterator<Item = (u32, u32)>,
    ) -> Self {
        let mut rows = HashMap::new();
        let mut buffs = HashMap::new();
        let remap = |id: i32| {
            if id == 0 {
                0
            } else {
                effects.get(&(id as u32)).map_or(id, |&to| to as i32)
            }
        };
        for (i, (spells, cleared)) in SCHOOLS.iter().enumerate() {
            let school = (i + 1) as u8;
            for &id in *spells {
                rows.insert(moves.get(&id).copied().unwrap_or(id), school);
            }
            for &id in *cleared {
                buffs.insert(remap(id), school);
            }
        }
        for (variant, base) in variants {
            if let Some(&school) = rows.get(&base) {
                rows.insert(variant, school);
            }
        }
        Self {
            rows: rows.into_iter().collect(),
            effects: buffs,
            toggles: super::CONVERGENCE_PERMABUFFS
                .iter()
                .map(|&(buff, trigger, greater)| (remap(buff), remap(trigger), remap(greater)))
                .collect(),
        }
    }

    fn load(repo: &SoloParamRepository) -> Self {
        use erdtree_tower::{assets, spell_affixes::VARIANTS};
        let mut moves = remaps(
            assets::optional_pack_text("remaps.tsv"),
            "convergence\tMagic\t",
        );
        let mut effects = remaps(
            assets::optional_scene_text("convergence-spell-remaps.tsv"),
            "SpEffectParam\t",
        );
        for to in [26257, 26258, 26259] {
            if let Some(row) = repo.get::<Magic>(to)
                && let Some(from) = original_spell(to, row.ref_type(), row.ref_id1())
            {
                moves.entry(from).or_insert(to);
            }
        }
        for spell in [6370, 5050] {
            if let Some(row) = repo.get::<Magic>(moves.get(&spell).copied().unwrap_or(spell)) {
                infer_effect_remaps(&mut effects, spell, row.ref_id1());
            }
        }
        Self::build(
            &moves,
            &effects,
            VARIANTS
                .iter()
                .map(|v| (v.item.id & 0x0fff_ffff, v.base & 0x0fff_ffff)),
        )
    }

    fn queue_toggles(&self, allowed: u8, active: &[i32], actions: &mut Vec<(i32, i32, bool)>) {
        for &(buff, trigger, greater) in &self.toggles {
            if !active.contains(&trigger) {
                continue;
            }
            if self.denies(allowed, buff) {
                actions.push((trigger, 0, false));
            } else if active.contains(&buff) {
                actions.push((trigger, buff, false));
            } else if greater == 0 || !active.contains(&greater) {
                actions.push((trigger, buff, true));
            } else {
                actions.push((trigger, 0, false));
            }
        }
    }

    fn toggled(&self, id: i32) -> bool {
        id > 0
            && self
                .toggles
                .iter()
                .any(|&(buff, trigger, greater)| [buff, trigger, greater].contains(&id))
    }

    fn denies(&self, allowed: u8, id: i32) -> bool {
        allowed != FREE
            && self
                .effects
                .get(&id)
                .is_some_and(|&school| blocked(allowed, school))
    }
}

#[derive(Default)]
struct State {
    key: (u64, u8),
    owned: HashSet<u32>,
}

impl State {
    fn switch(
        &mut self,
        player: u64,
        allowed: u8,
        catalog: &Catalog,
        mut set: impl FnMut(u32, i16, i16) -> bool,
    ) {
        for &(id, school) in &catalog.rows {
            if blocked(allowed, school) {
                if set(id, -1, 0) {
                    self.owned.insert(id);
                }
            } else if self.owned.remove(&id) {
                set(id, 0, -1);
            }
        }
        self.key = if allowed == FREE {
            (0, FREE)
        } else {
            (player, allowed)
        };
    }
}

static CATALOG: OnceLock<Catalog> = OnceLock::new();
static STATE: Mutex<Option<State>> = Mutex::new(None);

pub(super) fn configure(repo: &SoloParamRepository) {
    CATALOG.get_or_init(|| Catalog::load(repo));
}

pub(super) fn toggled(id: i32) -> bool {
    CATALOG.get().is_some_and(|catalog| catalog.toggled(id))
}

pub(super) fn sync(player: u64, active: &[i32], actions: &mut Vec<(i32, i32, bool)>) {
    let Some(catalog) = CATALOG.get() else { return };
    let allowed = choice(active);
    sync_school(player, active, actions, catalog, allowed);
    catalog.queue_toggles(allowed, active, actions);
}

fn sync_school(
    player: u64,
    active: &[i32],
    actions: &mut Vec<(i32, i32, bool)>,
    catalog: &Catalog,
    allowed: u8,
) {
    let Ok(mut state) = STATE.lock() else {
        return;
    };
    if state.is_none() && allowed == FREE {
        return;
    }
    let current = state.get_or_insert_with(Default::default);
    if current.key == (player, allowed) || (current.key.1 == FREE && allowed == FREE) {
        return;
    }
    let Ok(repo) = (unsafe { SoloParamRepository::instance_mut() }) else {
        return;
    };
    let (last_player, previous) = current.key;
    current.switch(player, allowed, catalog, |id, was, now| {
        let Some(row) = repo.get_mut::<Magic>(id) else {
            return false;
        };
        if row.max_quantity() != was {
            return false;
        }
        row.set_max_quantity(now);
        true
    });
    for &id in active {
        if catalog.denies(allowed, id) && (player != last_player || !catalog.denies(previous, id)) {
            actions.push((id, 0, false));
        }
    }
    super::super::log(format!(
        "CONVERGENCE_JEWEL school={allowed} restricted={}",
        current.owned.len()
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_listed_jewels_limit_schools() {
        assert_eq!(choice(&[390_010, 390_320, 392_600]), FREE);
        for id in (390_000..=390_600).step_by(100).chain([392_500]) {
            assert_eq!(choice(&[id]), NONE_ALLOWED);
        }
        for i in 1..=18 {
            assert_eq!(choice(&[390_600 + 100 * i]), i as u8);
        }
        assert_eq!(choice(&[392_400, 390_800]), 2);
    }

    #[test]
    fn slim_rancor_bolt_uses_the_dual_or_triple_pack_projectile() {
        for first in [160000028, 160000053] {
            assert_eq!(original_spell(26258, 79, first), Some(5002));
            assert_eq!(original_spell(26258, 113, first), None);
        }
        assert_eq!(original_spell(5002, 113, 10500200), None);
        assert_eq!(original_spell(26258, 79, 10500200), None);
    }

    #[test]
    fn dual_pack_spells_keep_their_own_school_and_their_own_effects() {
        let moves = remaps(
            "erte\tMagic\t4150\t51\nconvergence\tMagic\t4530\t26257\nconvergence\tMagic\t5002\t26258\nconvergence\tMagic\t6070\t26259",
            "convergence\tMagic\t",
        );
        let buffs = remaps(
            "SpEffectParam\t1637000\t157000008\nBullet\t1637000\t99",
            "SpEffectParam\t",
        );
        let c = Catalog::build(
            &moves,
            &buffs,
            [(20_016, 4001), (20_001, 4530), (20_002, 26259)].into_iter(),
        );
        let rows: HashMap<_, _> = c.rows.iter().copied().collect();
        assert_eq!(SCHOOLS.len(), 18);
        assert_eq!(rows.len(), 507 + 2);
        assert_eq!(c.effects.len(), 228);
        for id in [4530, 5002, 6070, 20_001] {
            assert!(!rows.contains_key(&id));
        }
        for (id, school) in [
            (26257, 3),
            (26258, 7),
            (26259, 10),
            (20_016, 1),
            (20_002, 10),
            (6370, 16),
        ] {
            assert_eq!(rows[&id], school);
        }
        assert!(c.denies(1, 157000008));
        assert!(!c.denies(1, 1637000));
        assert!(!c.denies(16, 157000008));
        assert!(!c.denies(FREE, 157000008));
    }

    #[test]
    fn blood_pact_toggles_without_a_jewel_and_leaves_black_flame_alone() {
        let mut inferred = HashMap::new();
        infer_effect_remaps(&mut inferred, 6370, 157000011);
        let explicit = remaps(
            "SpEffectParam\t1637000\t157000008\nSpEffectParam\t1637020\t157000011",
            "SpEffectParam\t",
        );
        for effects in [&explicit, &inferred] {
            let c = Catalog::build(&HashMap::new(), effects, std::iter::empty());
            assert!(c.toggled(157000008) && c.toggled(1414000) && !c.toggled(1637000) && !c.toggled(0));
            let toggle = |active: &[i32]| {
                let mut out = Vec::new();
                c.queue_toggles(choice(active), active, &mut out);
                out
            };
            assert!(toggle(&[1637000, 1637020]).is_empty());
            assert_eq!(toggle(&[157000011]), [(157000011, 157000008, true)]);
            assert_eq!(
                toggle(&[157000011, 157000008]),
                [(157000011, 157000008, false)]
            );
            assert_eq!(toggle(&[392200, 157000011]), [(157000011, 157000008, true)]);
            assert_eq!(toggle(&[390700, 157000011]), [(157000011, 0, false)]);
        }
    }

    #[test]
    fn original_rows_and_remapped_greater_effects_use_their_own_ids() {
        let mut effects = HashMap::from([(1679005, 80000000)]);
        infer_effect_remaps(&mut effects, 6370, 1637020);
        let c = Catalog::build(&HashMap::new(), &effects, std::iter::empty());
        let mut out = Vec::new();
        c.queue_toggles(FREE, &[1637020, 1679010, 80000000], &mut out);
        assert_eq!(out, [(1637020, 1637000, true), (1679010, 0, false)]);
        assert_eq!(c.toggles.len(), 40);
        for &(buff, trigger, greater) in &c.toggles {
            let mut out = Vec::new();
            c.queue_toggles(FREE, &[trigger], &mut out);
            assert_eq!(out, [(trigger, buff, true)]);
            out.clear();
            c.queue_toggles(FREE, &[trigger, buff], &mut out);
            assert_eq!(out, [(trigger, buff, false)]);
            if greater != 0 {
                out.clear();
                c.queue_toggles(FREE, &[trigger, greater], &mut out);
                assert_eq!(out, [(trigger, 0, false)]);
            }
        }
    }

    #[test]
    fn switching_and_removing_do_not_unlock_other_limits() {
        let mut state = State::default();
        let c = Catalog {
            rows: vec![(1, 1), (2, 2), (3, 2), (4, 2), (5, 1), (6, 2)],
            effects: HashMap::new(),
            toggles: Vec::new(),
        };
        let mut vals = [-1, -1, -1, 0, 3, -1, -1];
        for (who, allowed, expected) in [
            (1, 1, [-1, -1, 0, 0, 3, -1, 0]),
            (1, 2, [-1, 0, -1, 0, 3, 0, -1]),
            (2, NONE_ALLOWED, [-1, 0, 0, 0, 3, 0, 0]),
            (2, FREE, [-1, -1, -1, 0, 3, 2, -1]),
        ] {
            if allowed == FREE {
                vals[5] = 2;
            }
            state.switch(who, allowed, &c, |i, before, after| {
                let v = &mut vals[i as usize];
                if *v != before {
                    return false;
                }
                *v = after;
                true
            });
            assert_eq!(vals, expected);
        }
        assert!(state.owned.is_empty());
    }
}

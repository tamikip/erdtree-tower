static class ActionSlots
{
    // Match the equipped hand, since the two mods reuse the same SwordArtsCategory.
    internal sealed record Rule(int Group, int[] Weapons, int[] Offsets, bool Gem = false);
    internal static readonly Rule[] Rules =
    [
        new(601, [20101], [0, 5, 110, 115]),
        new(607, [32219, 50000], [200, 205, 210, 215, 300, 305, 310, 315]),
        new(628, [36200], [0, 5, 10, 15]),
        new(630, [30630], [0, 5]),
        new(631, [24120], [0, 5]),
        new(632, [26632], [0, 5]),
        new(633, [35633], [0, 5]),
        new(635, [31000], [0, 5]),
        new(637, [28758], [0, 5]),
        new(638, [50638], [0, 5, 10, 15]),
        new(639, [23217], [0, 5, 10, 15, 20, 25]),
        new(641, [39641], [0, 5, 10, 15]),
        new(642, [24179], [0, 5]),
        new(643, [30643], [0, 5]),
        new(644, [], [0, 5, 10, 15], Gem: true),
        new(645, [38059], [0, 5]),
        new(647, [28647], [0, 5]),
        new(648, [24000], [0, 5, 10, 15]),
        new(649, [33000], [0, 5]),
        new(677, [50225], [0, 5, 10, 15]),
        new(679, [42221], [0, 5, 10, 15, 20, 25, 1, 6]),
        new(682, [33105], [0, 5]),
        new(683, [20000], [0, 5]),
        new(687, [25149, 60687], [10, 15, 20, 25]),
        new(688, [62688], [0, 5, 10, 15]),
        new(689, [38689], [0, 5, 10, 15]),
        new(719, [22119], [0, 5]),
        new(721, [34000], [50, 51, 52, 53, 56, 57, 60, 62, 65, 67, 70, 72, 75, 77]),
        new(739, [28255, 30065, 58000], [0, 5, 30, 35], Gem: true),
        new(746, [36118], [0, 5]),
        new(747, [38747], [0, 5, 10, 15, 20, 25]),
        new(748, [24107, 25748], [0, 5, 10, 15, 20, 25]),
        new(749, [33000, 35749], [0, 5, 20, 25, 1, 6, 53, 55, 56, 57, 58]),
        new(754, [60000], [0, 5, 10, 15, 20, 25]),
        new(759, [26759], [0, 5]),
        new(762, [32000], [0, 5, 10, 15, 20, 25]),
        new(763, [20103], [0, 5, 10, 15, 20, 25]),
        new(764, [37764], [0, 5]),
        new(798, [27147], [0, 5, 1, 6]),
        new(846, [32753], [0, 5]),
        new(850, [31116], [0, 5]),
        new(857, [61857], [0, 5]),
        new(867, [33867], [0, 5, 1, 6]),
        new(868, [24868], [10, 15, 20, 25]),
        new(871, [31195, 41000], [0, 5, 10, 15], Gem: true),
        new(888, [29888], [0, 5, 10, 15, 20, 25, 1, 6]),
        new(889, [55168], [0, 5]),
        new(890, [25890], [0, 5, 180, 185, 680, 685]),
        new(891, [38271], [0, 5], Gem: true),
        new(895, [58895], [0, 5]),
        new(896, [23110], [0, 5]),
        new(906, [42000], [0, 5]),
        new(907, [25907], [10, 15], Gem: true),
        new(920, [38211], [10, 15, 20, 25]),
        new(921, [20921, 53148], [0, 5]),
        new(943, [28943], [0, 5, 10, 15, 1, 6]),
        new(974, [26974], [10, 15, 20, 25]),
    ];

    internal const int FlailGroup = 998;
    internal static int Destination(int group) => group == 721 ? FlailGroup : group;
    internal static bool Relink(int group, int offset) => group == 749 && offset >= 53 || group == 890 && offset >= 180;

    // The flail needs a private stance. One-shots and combos can use spare selector slots.
    internal static int Target(int group, int offset) => group switch
    {
        601 => (offset >= 110 ? 45800 : 42000) + offset%10,
        607 => 45600 + offset,
        721 => 40000 + offset,
        _ when Relink(group,offset) => 40000 + offset,
        _ => (offset is 1 or 6 or 30 or 35 ? 45900 : 45800) + offset
    };

    internal static int Clip(int group, int offset) => Destination(group)*1000000 +
        (Relink(group,offset) ? 45900 + offset%100 + (offset >= 680 ? 10 : 0) : Target(group,offset));
}

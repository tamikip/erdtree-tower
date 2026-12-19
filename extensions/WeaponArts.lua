-- Tower weapon arts: the same animation ID can belong to unrelated weapons.
do
local towerRoutes = {}
local function route(id, category, mode, ...)
    local byType = towerRoutes[id] or {}
    towerRoutes[id] = byType
    -- Transferable ashes can use other weapons. Exact matches take priority.
    if category == nil then
        byType.default = mode
        return
    end
    local bySpecial = byType[category] or {}
    local keys = {...}
    if #keys == 0 then bySpecial.default = mode end
    for _, special in ipairs(keys) do
        bySpecial[special] = mode
    end
    byType[category] = bySpecial
end

if TOWER_HAS_ERTE then
    route(84, 25, "stance")
    route(84, 26, "stance")
    route(85, 27, "stance")
    route(87, 42, "step")
    route(87, 55, "step")
    route(120, 29, "stance")
    route(121, 29, "stance", 165)
    route(123, 29, "stance", 855)
    route(124, 36, "stance")
    route(124, 37, "stance")
    route(125, 40, "attack", 217)
    route(139, 28, "normal", 255)
    route(139, 30, "normal", 65)
    route(139, 58, "normal", 0)
    route(145, 25, "stance", 126)
    route(153, 23, "stance", 0)
    route(159, 48, "shield", 0)
    route(161, 47, "shield", 0)
    route(164, 47, "shield", 0)
    route(180, 25, "step", 125)
    route(268, 20, "step", 868)
    route(294, 48, "shield", 0)
    route(295, 25, "stance", 131)
    route(298, 25, "step", 270)
    route(307, 25, "stance", 907)
    route(312, 23, "stance", 114)
    route(312, 26, "stance", 0)
    route(338, 23, "stance", 0)
    route(340, 61, "step", 940)
    route(341, 23, "stance", 941)
    route(342, 27, "step", 942)
    route(343, 29, "normal", 943)
    route(347, 28, "normal", 947)
    route(374, 25, "stance")
    route(374, 26, "stance")
    route(375, 29, "stance", 277)
    route(377, 29, "stance", 977)
end

if TOWER_HAS_CONVERGENCE then
    route(28, 36, "normal", 200)
    route(37, 28, "normal", 758)
    route(38, 50, "normal", 638)
    route(47, 28, "normal", 647)
    route(78, 23, "step", 102)
    route(80, 51, "bow", 231)
    route(81, 29, "stance", 646)
    route(87, 25, "normal", 149)
    route(104, 26, "normal", 0)
    route(104, 41, "normal")
    route(109, 49, "shield", 0)
    route(121, 34, "attack", 0)
    route(124, 29, "stance", 724)
    route(139, nil, "deflect")
    route(148, 24, "blend", 107)
    route(159, 26, "normal", 759)
    route(164, 37, "normal", 764)
    route(266, 60, "stance", 866)
    route(267, 33, "blend", 867)
    route(268, 24, "normal", 868)
    route(295, 58, "normal", 895)
    route(307, nil, "normal")
    route(312, 38, "normal", 212)
    route(312, 60, "normal", 0)
    route(326, 45, "bow")
    route(340, 62, "stance", 940)
    route(342, 55, "normal", 0, 246)
    route(343, 28, "normal", 943)
    route(344, 51, "step", 0)
    route(374, 26, "normal", 974)
    route(384, 30, "normal", 0)
end

function TowerArtMode(id, hand)
    local types = towerRoutes[id]
    if not types then return nil end
    hand = hand or c_SwordArtsHand
    local specials = types[env(GetEquipWeaponCategory, hand)]
    if not specials then return types.default end
    return specials[env(GetEquipWeaponSpecialCategoryNumber, hand)] or specials.default or types.default
end
end

function TowerSingleArt(id)
    if env(1116, 102150) == TRUE or env(1116, 102151) == TRUE then
        return false
    end
    if c_SwordArtsHand ~= HAND_RIGHT then return id == 139 and TowerArtMode(id) == "deflect" end
    if id == 268 and TowerArtMode(id) == "step" then return true end
    -- The empty slot may report the default bare hand (weapon 110000), not a missing item.
    local left = env(GetEquipWeaponCategory, HAND_LEFT)
    return left == 0 or left == -1 or (left == 42 and env(345, HAND_LEFT) == 221 and env(326, HAND_LEFT) == 258)
end

function TowerArtCategory(id, idle, category)
    if id == 294 and TowerArtMode(id) == "shield" then return 48 end
    return GetSwordArtsDiffCategory(id, idle, category)
end

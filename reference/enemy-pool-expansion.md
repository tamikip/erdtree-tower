# 怪池扩充（2026-11-28）

用户提供的两份敌人数据表（本体 `全敌人数据.xlsx`、DLC `dlc敌人一周目数据.xlsx`）筛出的 57 只新敌人，写在 `scene-assets/enemy-pools.txt` 末尾（第 7 列 `ext`）。

## 筛选规则

- 排除：怪池与 Boss 池里已有的模型（同模型只取一只）；带引号或名字可辨认的剧情 / 区域 Boss；玩家模组、特殊封印监牢、龙类；马、巨型 / 倒挂 / 魔像等不适合龙王平台的；只会召唤或几乎不动的（蜗牛、唤声船、米兰达花小花等）；纯炮灰小动物与 1 血以下的“怪”；九位编号的人形 NPC；友方阵营；之前特意移出第一幕的奴隶居民、普通狗、庆典舞娘；模型号算出的参数编号撞上其他系统的（活死人小鬼 c7000 → 970000000 是史东薇尔卢恩参数段）；没有基础参数行的两只 DLC 魔法师。
- 参数：与原有怪池相同，复制原版 `模型号×10000` 那一行（表里写的武器变体不一定是这一行，所以名字去掉括号里的武器；同名时保留括号或加“（幽影地）”）。AI 用 `模型号×10000`。
- 分幕：本体按势力（杂兵、矿工、葛瑞克、不死、魔法生物、灵庙等第一幕；卡利亚、火山官邸、癫火、永恒之城等第二幕；王城、法姆亚兹拉、黄金树、巨人等第三幕），DLC 按出现区域（开局～雾谷第一幕，恩西斯城～劳弗第二幕，幽影城、惩罚要塞、隐匿之地、古遗迹后半等第三幕）。
- 普通 / 精英：原版血量本体 ≥ 450、DLC ≥ 1100 为精英。卢恩与原有同幕同档一致。档位由 `enemy-pool-patch` 生成时直接套用 `tower-scaling.txt`（`tower-scaling-patch` 已不能对当前参数整表重跑）。
- 骨灰：借用同族骨灰（`src/rewards.rs` 的 `VARIANT_SPIRITS`）。

各幕数量：第1幕精英 3, 第1幕普通 20, 第2幕精英 1, 第2幕普通 23, 第3幕精英 4, 第3幕普通 6。

## 联机扩展段

- 实体：`48040000 + e`（e < 600，`party-pool-slots.tsv` 按幕连续编号），普通怪 4 份、精英 3 份，共 540 个（新敌人 220 + 变体 218 + 第二批 102）。
- 旗标（原先没有用到的几段）：请求 `45018000+e`、就绪 `45018500+e`；站位 4 位，e < 250 在 `45028000+e×4`，250–449 在 `45019000+(e-250)×4`，450–499 在 `45029000+(e-450)×4`；500–599 的请求 / 就绪 / 站位在 `45027000+` / `45027100+` / `45027200+(e-500)×4`。游戏里缺这些旗标组时扩充敌人自动只在单人出现。
- 站位区域：`48049000+(幕-1)×100+站位`（从同幕原有区域复制）。
- 没有事件守卫替身：扩展敌人不进事件房守卫与「坚持 30 秒」名单。
- 联机资源校验加入 `party-pool-slots.tsv`，协议版本 101→102、同步版本 70→71。

## Windows 上要做

1. `SceneBuilder <游戏目录> <输出> <scene-assets> pool-expansion-patch`：从原版地图取模板，将 540 个扩展槽位按幕放进对应的竞技场，补怪物参数，写三种语言的血条名与预览名（`enemy-pool-names.tsv`）。
2. 把输出里的地图、事件与 `msg/*/menu_dlc02`、`item_dlc02` 覆盖回 scene-assets；`regulation.bin` 已在 Linux 上生成好，内容应与输出一致。
3. `party-placement-audit` 校验联机实体数量（684 + 三张槽位表）。重跑 `pool-expansion-patch` 前请先用上一版地图（旧的 220 个扩展实体旗标布局已改）。
4. 核对三语血条名、词条前缀与预览名。第 1 步已写入这些文本；旧的全量 `text-update` 还会改写装备说明，与 2.5.2 的词条格式不兼容。
5. 可选：`button_font.py` 重新裁结算页黑体（缺 15 个新字时自动退回宋体）。
6. `cargo test --manifest-path native/Cargo.toml`，再实机：单人与双人各打几场，看新敌人 15 秒内刷出、AI 正常、联机两边都出现。日志里扩展旗标组缺失会报「战斗旗标组缺失：4501xxxx/4502xxxx」。

## 名单

| 幕 | 档 | 名字 | 英文 | 模型 | 来源 | 表格分类 / 区域 | 原版血量 | 联机份数 |
|---|---|---|---|---|---|---|---|---|
| 1 | 普通 | 普通活尸 | Wandering Noble | c4300 | 本体 | 杂兵势力类 | 85 | 4 |
| 1 | 普通 | 普通士兵 | Foot Soldier | c4371 | 本体 | 杂兵势力类 | 147 | 4 |
| 1 | 普通 | 强盗 | Bandit | c4377 | 本体 | 杂兵势力类 | 147 | 4 |
| 1 | 普通 | 粪金龟 | Scarab | c4191 | 本体 | 杂兵势力类 | 154 | 4 |
| 1 | 普通 | 雷电羊 | Storm Goat | c6060 | 本体 | 动物 | 82 | 4 |
| 1 | 普通 | 黑色骷髅 | Black Skeleton | c3500 | 本体 | 不死生物 | 148 | 4 |
| 1 | 普通 | 监牢石头虫 | Prison Stoneworm | c4430 | 本体 | 魔法生物 | 174 | 4 |
| 1 | 普通 | 灵庙无头士兵 | Headless Mausoleum Soldier | c4375 | 本体 | 灵庙势力 | 147 | 4 |
| 1 | 普通 | 灵魂蚯蚓 | Spirit Worm | c5110 | DLC | 开局 | 223 | 4 |
| 1 | 普通 | 血肉壶人 | Flesh Jar Man | c5271 | DLC | 喟叹监牢 | 666 | 4 |
| 1 | 普通 | 老鼠 | Rat | c5760 | DLC | 喟叹监牢 | 162 | 4 |
| 1 | 普通 | 大老鼠 | Giant Rat | c5761 | DLC | 喟叹监牢 | 556 | 4 |
| 1 | 普通 | 大壶 | Great Jar Warrior | c5750 | DLC | 喟叹监牢 | 449 | 4 |
| 1 | 普通 | 幽影狗 | Shadow Hound | c5523 | DLC | 塔之镇贝瑞特后方 | 162 | 4 |
| 1 | 普通 | 大幽影人 | Large Shadow Commoner | c5241 | DLC | 塔之镇 | 408 | 4 |
| 1 | 普通 | 恶兵 | Hornsent Brute | c5661 | DLC | 雾谷要塞 | 153 | 4 |
| 1 | 普通 | 石头小恶魔 | Stone Imp | c5870 | DLC | 雾谷地下墓地 | 172 | 4 |
| 1 | 普通 | 死灵法师 | Necromancer | c5880 | DLC | 雾谷地下墓地 | 210 | 4 |
| 1 | 普通 | 史莱姆 | Slime | c5590 | DLC | 雾谷地下墓地 | 275 | 4 |
| 1 | 普通 | 岩浆史莱姆 | Magma Slime | c5500 | DLC | 熔炉管锻造遗迹 | 111 | 4 |
| 1 | 精英 | 大型灰狼 | Large Gray Wolf | c3180 | 本体 | 动物 | 774 | 3 |
| 1 | 精英 | 黑色骷髅（大柴刀） | Black Skeleton (Greatcleaver) | c3060 | 本体 | 不死生物 | 671 | 3 |
| 1 | 精英 | 毒池腐败树灵 | Poison Pool Ulcerated Tree Spirit | c5960 | DLC | 塔之镇 | 2713 | 3 |
| 2 | 普通 | 雷卢卡利亚居民兵 | Raya Lucaria Militia | c4372 | 本体 | 卡利亚势力 | 147 | 4 |
| 2 | 普通 | 黑头罩怪 | Black-Hooded Fiend | c3670 | 本体 | 火山官邸势力 | 162 | 4 |
| 2 | 普通 | 癫火普通小兵 | Frenzied Soldier | c4373 | 本体 | 癫火生物 | 147 | 4 |
| 2 | 普通 | 铁头盔士兵 | Iron Helm Soldier | c5651 | DLC | 双月恩西斯城门前 | 147 | 4 |
| 2 | 普通 | 调香师（幽影地） | Perfumer (Shadow Realm) | c6231 | DLC | 双月恩西斯城门前 | 184 | 4 |
| 2 | 普通 | 普通狗（幽影地） | Hound (Shadow Realm) | c5525 | DLC | 双月恩西斯城 | 162 | 4 |
| 2 | 普通 | 调香师随从 | Perfumer's Attendant | c6233 | DLC | 双月恩西斯城 | 353 | 4 |
| 2 | 普通 | 墓地影子（幽影地） | Tomb Shade (Shadow Realm) | c5513 | DLC | 青蓝海岸 | 305 | 4 |
| 2 | 普通 | 大亚人 | Large Demi-Human | c5720 | DLC | 青蓝海岸 | 534 | 4 |
| 2 | 普通 | 大龙虾 | Giant Lobster | c5630 | DLC | 青蓝海岸 | 876 | 4 |
| 2 | 普通 | 大螃蟹 | Giant Crab | c5640 | DLC | 青蓝海岸 | 357 | 4 |
| 2 | 普通 | 过载雷电羊 | Overcharged Storm Goat | c5850 | DLC | 青蓝海岸 | 448 | 4 |
| 2 | 普通 | 光棱监牢虫 | Prism Prison Worm | c5940 | DLC | 石棺大洞 | 174 | 4 |
| 2 | 普通 | 骷髅（幽影地） | Skeleton (Shadow Realm) | c5600 | DLC | 石棺大洞 | 281 | 4 |
| 2 | 普通 | 海滩大指虫 | Shore Great Fingercreeper | c5550 | DLC | 利亚指头遗迹 | 747 | 4 |
| 2 | 普通 | 熊 | Bear | c5421 | DLC | 幽暗城前平原 | 681 | 4 |
| 2 | 普通 | 亚人混种 | Demi-Human Misbegotten | c6290 | DLC | 古铁陨石锻造遗迹 | 192 | 4 |
| 2 | 普通 | 大亚人混种 | Large Demi-Human Misbegotten | c6291 | DLC | 劳弗下方 | 531 | 4 |
| 2 | 普通 | 狼（幽影地） | Wolf (Shadow Realm) | c5540 | DLC | 河尾洞窟 | 78 | 4 |
| 2 | 普通 | 血怪之首 | Bloodfiend Chief | c5081 | DLC | 河尾洞窟 | 1094 | 4 |
| 2 | 普通 | 红色腐败眷属 | Red Kindred of Rot | c5740 | DLC | 峡谷北方 | 313 | 4 |
| 2 | 普通 | 咒蛙（幽影地） | Curseblade Frog (Shadow Realm) | c5990 | DLC | 蝎河地下墓地 | 338 | 4 |
| 2 | 普通 | 人偶兵（幽影地） | Puppet Soldier (Shadow Realm) | c5570 | DLC | 大教堂区域 | 179 | 4 |
| 2 | 精英 | 山妖巨人 | Troll Giant | c5390 | DLC | 青蓝海岸 | 1901 | 3 |
| 3 | 普通 | 骷髅大兽人 | Skeletal Great Beastman | c5931 | DLC | 龙洞 | 671 | 4 |
| 3 | 普通 | 骷髅兽人 | Skeletal Beastman | c5360 | DLC | 龙洞 | 148 | 4 |
| 3 | 普通 | 恶兆猎人（幽影地） | Omen Hunter (Shadow Realm) | c5980 | DLC | 惩罚要塞 | 429 | 4 |
| 3 | 普通 | 自爆人 | Exploding Commoner | c5511 | DLC | 幽影城积水区 | 376 | 4 |
| 3 | 普通 | 白金之子（幽影地） | Albinauric (Shadow Realm) | c6210 | DLC | 保藏库 | 487 | 4 |
| 3 | 普通 | 血狗 | Blood Hound | c5526 | DLC | 古遗迹后半 | 338 | 4 |
| 3 | 精英 | 法姆亚兹拉的骷髅大兽人 | Farum Azula Skeletal Beastman | c3061 | 本体 | 法姆亚兹拉势力 | 613 | 3 |
| 3 | 精英 | 铁处女 | Iron Maiden | c5970 | DLC | 惩罚要塞 | 1418 | 3 |
| 3 | 精英 | 大树守卫（幽影地） | Tree Sentinel (Shadow Realm) | c6251 | DLC | 隐匿之地 | 1745 | 3 |
| 3 | 精英 | 坠星兽物（幽影地） | Fallingstar Beast (Shadow Realm) | c6310 | DLC | 隐匿之地 | 1893 | 3 |

## 变体（2026-11-29）

同一模型按表格里不同的原版参数行再加 59 种（不同武器 / 打法），写在 `enemy-pools.txt` 末尾，第 8、9 列是原版参数行与 AI 行，塔内参数行为 `900000000 + 原版行`（基础行的写法算出来与原有怪池相同）。AI 取同模型里编号不超过该行的最近一条 AI 行。幕与普通 / 精英跟随怪池里同模型的那只；骨灰按模型借用。

排除：具名 NPC、Boss 档、地区换皮（雪地 X 等）、归类可疑的行；抽取时会被换幕或剔除的模型（恶兆之子、角战士、第二幕结晶人等）的变体。血条名共 251 个（上限 256）。抽怪改为按参数行打乱，变体与基础行各自独立。

| 幕 | 档 | 名字 | 英文 | 原版参数行 | AI | 同模型 |
|---|---|---|---|---|---|---|
| 1 | 普通 | 葛瑞克士兵（剑火把） | Godrick Soldier (Sword & Torch) | 43111110 | 43111100 | 葛瑞克士兵 |
| 1 | 普通 | 葛瑞克士兵（枪盾） | Godrick Soldier (Spear & Shield) | 43114010 | 43114006 | 葛瑞克士兵 |
| 1 | 普通 | 葛瑞克士兵（大剑） | Godrick Soldier (Greatsword) | 43113010 | 43113000 | 葛瑞克士兵 |
| 1 | 普通 | 流刑士兵（火把） | Exile Soldier (Torch) | 30003214 | 30003200 | 流刑士兵 |
| 1 | 普通 | 流刑士兵（直剑） | Exile Soldier (Sword) | 30001014 | 30001010 | 流刑士兵 |
| 1 | 普通 | 流刑士兵（矛） | Exile Soldier (Spear) | 30002014 | 30002010 | 流刑士兵 |
| 1 | 普通 | 雷卢卡利亚士兵（大剑） | Raya Lucaria Soldier (Greatsword) | 43122020 | 43122010 | 雷亚卢卡利亚士兵 |
| 1 | 普通 | 雷卢卡利亚士兵（剑盾） | Raya Lucaria Soldier (Sword & Shield) | 43120020 | 43120020 | 雷亚卢卡利亚士兵 |
| 1 | 普通 | 雷卢卡利亚士兵（战锤） | Raya Lucaria Soldier (Hammer) | 43121120 | 43121100 | 雷亚卢卡利亚士兵 |
| 1 | 普通 | 拉塔恩士兵（直剑） | Radahn Soldier (Sword) | 43140140 | 43140110 | 拉塔恩士兵 |
| 1 | 普通 | 拉塔恩士兵（大剑） | Radahn Soldier (Greatsword) | 43142040 | 43142040 | 拉塔恩士兵 |
| 1 | 普通 | 拉塔恩士兵（战锤） | Radahn Soldier (Hammer) | 43141040 | 43141020 | 拉塔恩士兵 |
| 1 | 普通 | 拉塔恩士兵（矛） | Radahn Soldier (Spear) | 43143040 | 43143021 | 拉塔恩士兵 |
| 1 | 普通 | 罗德尔士兵（剑盾） | Leyndell Soldier (Sword & Shield) | 43130030 | 43130000 | 罗德尔士兵 |
| 1 | 普通 | 罗德尔士兵（战锤） | Leyndell Soldier (Hammer) | 43131030 | 43131000 | 罗德尔士兵 |
| 1 | 普通 | 罗德尔士兵（矛） | Leyndell Soldier (Spear) | 43133030 | 43133000 | 罗德尔士兵 |
| 1 | 普通 | 罗德尔士兵（大剑） | Leyndell Soldier (Greatsword) | 43132030 | 43132000 | 罗德尔士兵 |
| 1 | 普通 | 灵庙无头士兵（剑盾） | Headless Mausoleum Soldier (Sword & Shield) | 43150012 | 43150000 | 灵庙士兵 |
| 1 | 普通 | 灵庙无头士兵（大剑） | Headless Mausoleum Soldier (Greatsword) | 43152052 | 43152000 | 灵庙士兵 |
| 1 | 普通 | 灵庙无头士兵（矛） | Headless Mausoleum Soldier (Spear) | 43153052 | 43153000 | 灵庙士兵 |
| 1 | 普通 | 恶兵（勾剑） | Vulgar Militia (Hook Sword) | 43210026 | 43210000 | 庸兵 |
| 1 | 普通 | 恶兵（锯齿刀） | Vulgar Militia (Serrated Blade) | 43211026 | 43211000 | 庸兵 |
| 1 | 普通 | 恶兵（小镰刀） | Vulgar Militia (Sickle) | 43212020 | 43212000 | 庸兵 |
| 1 | 普通 | 黑色骷髅（双刀） | Black Skeleton (Twin Blades) | 35004012 | 35004010 | 黑色骷髅 |
| 1 | 普通 | 黑色骷髅（镰刀） | Black Skeleton (Scythe) | 35002020 | 35002010 | 黑色骷髅 |
| 1 | 普通 | 法姆亚兹拉的骷髅兽人（弩） | Farum Azula Skeletal Beastman (Crossbow) | 35001172 | 35001021 | 黑色骷髅 |
| 1 | 普通 | 背筐爆破石矿工 | Basket Miner (Explosive Stones) | 43825026 | 43825000 | 矿工 |
| 1 | 普通 | 背筐毒石矿工 | Basket Miner (Poison Stones) | 43826033 | 43826000 | 矿工 |
| 1 | 普通 | 石头小恶魔（大炮） | Stone Imp (Cannon) | 58700481 | 58700020 | 石头小恶魔 |
| 1 | 精英 | 葛瑞克骑士（鲜血斩击） | Godrick Knight (Bloody Slash) | 43510110 | 43510000 | 葛瑞克骑士 |
| 1 | 精英 | 杜鹃骑士（矛） | Cuckoo Knight (Spear) | 43521120 | 43521100 | 杜鹃骑士 |
| 1 | 精英 | 罗德尔骑士（矛） | Leyndell Knight (Spear) | 43531130 | 43531000 | 罗德尔骑士 |
| 1 | 精英 | 罗德尔骑士（古龙书） | Leyndell Knight (Ancient Dragon Incantations) | 43530020 | 43530000 | 罗德尔骑士 |
| 1 | 精英 | 红狮子骑士（矛） | Redmane Knight (Spear) | 43541040 | 43541040 | 红狮子骑士 |
| 1 | 精英 | 灵庙无头骑士（大剑盾） | Headless Mausoleum Knight (Greatsword & Shield) | 43550020 | 43550000 | 灵庙骑士 |
| 1 | 精英 | 重装失乡骑士（戟） | Heavy Banished Knight (Halberd) | 30102172 | 30102100 | 失乡骑士 |
| 1 | 精英 | 重装失乡骑士（双剑） | Heavy Banished Knight (Twin Swords) | 30101172 | 30101100 | 失乡骑士 |
| 1 | 精英 | 红眼失乡骑士（双剑） | Red-Eyed Banished Knight (Twin Swords) | 30101651 | 30101200 | 失乡骑士 |
| 1 | 精英 | 法姆亚兹拉的兽人（落雷） | Azula Beastman (Lightning) | 39703172 | 39703100 | 法姆·亚兹拉兽人 |
| 1 | 精英 | 法姆亚兹拉的兽人（飞镰） | Azula Beastman (Thrown Sickle) | 39702072 | 39702000 | 法姆·亚兹拉兽人 |
| 1 | 精英 | 法姆亚兹拉的大兽人（大弯刀） | Azula Great Beastman (Great Scimitar) | 39701272 | 39701200 | 法姆·亚兹拉兽人 |
| 1 | 精英 | 尊腐骑士（镰刀） | Cleanrot Knight (Scythe) | 38001040 | 38001000 | 尊腐骑士 |
| 2 | 普通 | 人偶兵（直剑） | Puppet Soldier (Sword) | 38501012 | 38501000 | 人偶兵 |
| 2 | 普通 | 人偶兵（长矛） | Puppet Soldier (Spear) | 38502012 | 38502000 | 人偶兵 |
| 2 | 普通 | 人偶兵（弓弩） | Puppet Soldier (Crossbow) | 38500012 | 38500000 | 人偶兵 |
| 2 | 普通 | 祖灵之民战士（大角槌） | Ancestral Follower (Great Horn Hammer) | 33601265 | 33601100 | 祖灵之民 |
| 2 | 普通 | 祖灵之民战士（翼角） | Ancestral Follower (Winged Horns) | 33602265 | 33602100 | 祖灵之民 |
| 2 | 普通 | 卡利亚辉石魔法师 | Carian Glintstone Sorcerer | 37020024 | 37020022 | 辉石魔法师 |
| 2 | 普通 | 调香师弩随从 | Perfumer's Crossbow Attendant | 37030012 | 37030000 | 随从 |
| 2 | 普通 | 烛台拷问官 | Candelabra Inquisitor | 53110190 | 53110010 | 拷问官 |
| 2 | 普通 | 弯弧拷问官 | Curved Inquisitor | 53111090 | 53111010 | 拷问官 |
| 3 | 普通 | 蛇人（熔岩鞭） | Man-Serpent (Lava Whip) | 39501138 | 39500100 | 蛇人 |
| 3 | 普通 | 巨型脑袋蛇人法师 | Large-Headed Man-Serpent Sorcerer | 39504038 | 39504000 | 蛇人 |
| 3 | 普通 | 火焰习武修士（锤） | Fire Monk (Hammer) | 39000020 | 39000000 | 火焰习武修士 |
| 3 | 精英 | 圣树骑士（矛） | Haligtree Knight (Spear) | 43561056 | 43561000 | 圣树骑士 |
| 3 | 精英 | 黑骑士（大锤） | Black Knight (Great Hammer) | 58400080 | 58400010 | 黑骑士 |
| 3 | 精英 | 黑骑士（双头剑） | Black Knight (Twinblade) | 58400390 | 58400090 | 黑骑士 |
| 3 | 精英 | 法姆亚兹拉的骷髅大兽人（柴刀） | Farum Azula Skeletal Beastman (Cleaver) | 30610072 | 30610010 | 法姆亚兹拉的骷髅大兽人 |
| 3 | 精英 | 黑焰习武修士（曲刀） | Blackflame Monk (Curved Sword) | 39011042 | 39011000 | 黑焰习武修士 |

## 恢复停用与第二批（2026-11-29）

恢复：鸟身人偶兵、腐败野狗、血腐野狗、辉石矿工、圣树士兵、圣树小兵、银色泪滴、大型流刑士兵、守墓鸟。新增 29 种（见 CHANGELOG），巨型敌人一律作精英。怪池名字 280 个，超过 256 的部分用血条名第二段（99000000 + 组合 × 64）。

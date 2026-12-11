# 更新记录

## 2026-12-10 铭刻页英文翻译

- 玩家反馈：英文界面下旅程档案最后一页「铭刻」几乎全是中文。新增 `localization/inscriptions-en.json`（338 条）：
  - 72 个职业特质的名字与简介
  - 10 个黄金树核心的名字、分类与各级效果
  - 全部效果描述模板、配装 / 学习 / 锻造的提示与报错
  - 页签（铭刻 Inscriptions、往期旅程、武器偏好、防具幻化）、层级与按键提示
  - 术语沿用已有译法：传承点 Legacy Points，职业名 Oathkeeper / Shadowblade 等
- 翻译器修正：模板的占位值跨过「 · 」时不再算匹配，「A · B」并列句交给按分隔符逐段翻译（原来「物理攻击力 {}%」会把后面几段整个吞进占位值，后半句留成中文）。
- 测试 `every_inscription_text_is_translated`：所有特质、核心、类别和界面上拼出来的句子翻译后都不含中文，以后新增特质漏翻会直接报错。
- 待实测：英文比中文长，个别卡片和说明框可能需要调整排版。

## 2026-12-10 修复：第二次跳跳乐没有发武器

- 玩家反馈：「是男人就下一百层」（癫火跳跳乐）第一次拿到了武器，第二次没有武器。
- 原因：12-08 加的「拿过的装备不再出现」在抽中已拿过的东西时换一件同类型没拿过的（`affixes::substitute_owned`），但不看档次。跳跳乐按种子从传说武器里抽，第二次抽中第一次那把时被换成了普通武器，「试炼奖励必须是传说武器」检查不过，整份奖励直接报错没发。泥头车的传说宝箱同理。
- 现在原本是传说 / 史诗武器的，只在同档里没拿过的武器中换；同档都拿过了就保持原样（宁可重复，也不能不给）。
- 测试：200 个种子下，抽中已拿过的传说武器时都换成另一把传说武器；全部传说武器都拿过时仍发传说武器。

## 2026-12-10 星流引导要先拿到彗星亚兹勒

- 玩家反馈：星流引导（彗星亚兹勒左右瞄准、光束水平）出现太频繁，很多局根本没拿到亚兹勒，这个增益白占奖励位。原来占星师每场普通战斗奖励有 10% 概率出现，直到拿走为止，不看有没有亚兹勒。
- 现在只有本局拿到过彗星亚兹勒（任意前缀；奖励、宝箱、商店拿到的都算，背包同步会记上）才会出现，概率不变（`rewards::COMET_AZUR`）。没有亚兹勒时这个位置照常出别的奖励。
- 测试：没有亚兹勒的局从不出现，有亚兹勒后会出现，已拿过不再出现，带前缀的亚兹勒也算。

## 2026-12-09 移除 11 个防具主词条

- 不再分配：绝境、优雅、处刑、壁垒、残心、见切、疾风；与武器主词条同名的转念、巧手、飞鸿、寸劲只保留武器上的（`ArmorPrefix::retired`，测试保证防具主词条不再和武器主词条重名）。防具主词条按物品编号即时计算、不存档，已经拿到的防具会自动换成同部位其他主词条。
- 枚举与 `ArmorPrefix::ALL` 的顺序保留：`index()` 决定 SpEffectParam 行号（`armor_mechanics.rs`、`ArmorPrefixAssets.cs`），删掉会让后面所有主词条的效果行错位；这 7 个的运行时代码与参数行留着不用。
- 移除后各部位可出的主词条：头 静心 / 血涌 / 背水 / 破绽 / 凝聚 / 狂乱共鸣 / 泡盾（仅传说）；胸 怒意 / 反扑 / 残躯 / 坠星 / 碾压 / 乘势 / 涌流；手 饮血 / 搏命 / 碎骨 / 余裕 / 迸发；腿 回光 / 反震 / 盈满；四部位 鸡尾酒。
- 反震原本放出壁垒的层数，壁垒移除后固定按 1 层（原逻辑「没有壁垒按 1 层」）。
- 测试：每件防具都分到未移除、且属于该部位的主词条；每个部位至少剩 3 个非传说主词条。

## 2026-12-09 单属性 / 缺属性战技改为全属性补正

- 问题：战灰能装在任何武器上，但很多战技的攻击原版只吃部分属性补正，在没有对应属性攻击力的武器上伤害只剩固定值，甚至是 0。分两种：
  - 单属性：古雷电枪 250% 雷 + 75（蓄力 300% + 120），装在雷 0 的蚂蚁头盾上只剩 75。
  - 威力表（虚空蛋黄酱 v1.14）A' 类「只取决于武器某一属性面板」：参数里是「四种元素都有、唯独物理 0」或缺一两种属性，例如唤矛仪式 0/168/168/168/168，纯物理武器打不出伤害。
- 新增 `scene-builder skill-element-correction-patch`（Linux 可运行，`SkillElementCorrectionFix.cs`）。处理范围是 AtkParam_Pc 战技攻击号段（本体 3 亿～4 亿、DLC 7 亿～8 亿）里五种属性补正「有的是 0、其余大于 0 的都相同」的行，把 0 的补成同一个值，固定伤害不变。五种都大于 0 但不同的（如 220/100/100/100/100）不动。回读检查其他参数表逐字节不变、这张表只有这些字段变了，可重复运行。
- 已对 `scene-assets/regulation.bin` 运行，共 66 行（明细见 `reference/skill-element-correction-build.json`），与威力表的 A' / M 单属性条目逐一对上：
  - 古雷电枪（303400000～002）
  - 夜与火的架式：光波 108/162/194%，火焰 800%
  - 掠夺火焰 510%
  - 高举黄金律法 200/300%
  - 吞世 200%
  - 家族怨魂 200/135/145%
  - 圣矛障壁光矛 500%
  - 唤矛仪式 168%
  - 敬请见证 155/85/610/130/100%
  - 月与火的架式（DLC，7000001xx：光波 200/300%、剑身 25～110%、火焰 120～250%）
  - 另有 303401600/601、305000100～120、301100800/801、700000065
- 副作用：混合属性面板的武器用这些战技伤害明显变高（按全部属性攻击力乘倍率）。
- 号段外的单属性行（道具、护符、余烬的固定伤害子弹，武器 7070000 自身的魔力攻击等）不是战灰，不动。
- **待实测**：蚂蚁头盾 + 古雷电枪、纯物理武器 + 唤矛仪式都能打出正常伤害。

## 2026-12-09 大卢恩状态诊断日志

- 反馈「过层后大卢恩记录好像被清了」。查了代码：过层不会改档案馆里选的大卢恩（存在 `.legacy`，只有档案馆和整局结算会写，都是读最新文件再改），不会动大卢恩装备槽（只在回大赐福重置角色、或开局选「不携带」时清），也不会清卢恩弯弧的激活状态（只在回大赐福重置角色时清；原版死亡也会清）。原因还没确认。
- 新增 `GREAT_RUNE` 日志（`legacy::trace_great_rune`）：大卢恩槽位指向的物品、卢恩弯弧激活状态任一变化就记一行，附带当时血量，下次复现时看日志就知道是什么时候、被什么清掉的。

## 2026-12-09 瘟疫爆发：引爆时结清剩余的中毒 / 腐败伤害

- 原来的问题：引爆只扣固定的最大血量百分比（3%～6% / 5%～9%，首领减半），同时把中毒 / 腐败状态删掉。武器中毒（如 `106000`）本身 90 秒、每秒 0.07% + 7，腐败（如 `3311`）90 秒、每秒 0.18% + 15，全程分别约 6.3% + 630、16% + 1350。用武器自带的毒时，触发中毒的那一下就会被引爆，毒条一出来就没了，总伤害反而比不引爆还少，看起来就像词条没生效。
- 现在引爆时按状态的剩余秒数把还没扣完的持续伤害一次结清（每跳「最大血量 × changeHpRate% + changeHpPoint」，与游戏的持续扣血一致，`weapon_rolls::ailment_remaining_damage`），再追加原来的百分比伤害（只有追加部分首领减半）。日志 `WEAPON_MECHANIC plague burst damage=… remaining_dot=… bonus=…`。
- 说明文字（三语）同步修改。测试：剩余伤害按跳数计算、无效计时不结算、任何时刻引爆都不少于让异常自己跑完；Windows 目标类型检查通过。**待实测**：持传说瘟疫爆发武器打中毒 / 腐败的敌人，看血量是否一次掉一大截。

## 2026-12-08 插件可以带自己的美术

插件 API v1 末尾追加三个函数（`struct_size` 变大，旧插件不受影响；新插件用前先检查表大小，C/C++ 有 `TOWER_API_HAS` 宏）：

- `register_image(mod, "mod_id:name", rgba, w, h)`：注册一张 RGBA8 图片，宿主复制像素。每边 1～2048，所有插件合计最多 256 张、64 MiB；图片名必须在插件自己的命名空间下（`plugin_api::validate_image` / `owned_by`）。
- `set_ember_icon(mod, ember_id, image)`：自定义余烬的徽记，奖励卡与构筑面板（C 键）里显示；没设时照旧借用「见切·时隙」的徽记。
- `set_class_art(mod, class_id, image)`：自定义职业卡的立绘，按卡片比例裁切铺满（竖向偏上）；没设或还没上传完时用基础职业的插画。
- 余烬 / 职业也必须是同一个插件注册的。
- 实现：新模块 `native/src/plugin_art.rs` 在渲染线程每帧最多上传 2 张插件图片，渲染器重建时清空重传；奖励卡、构筑面板的图标编号 `0xF0000000 + 序号` 直接取插件贴图（`reward_ui::Panel::icon`），职业卡用 `plugin_art::cover`。只影响爬塔自己画的界面，背包、商店等游戏原生菜单不变；纯外观，不进联机一致性校验。
- SDK：头文件、`examples/hello-ember`（程序生成一枚金色火花徽记和一张立绘，演示检查表大小后调用）、README 同步更新。测试：图片命名空间与尺寸 / 数量 / 总量上限、立绘裁切保持比例且不越界；Windows 目标类型检查通过，示例插件可编译。**待实测**：游戏里奖励卡、构筑面板、职业卡显示插件图片。

## 2026-12-08 合并其他 MOD 的 regulation.bin

游戏只读一份 `regulation.bin`，爬塔的那份在原版上加了几万行参数，和其他改 regulation 的 MOD 直接冲突。现在可以把对方的改动合进爬塔：

- **用法**：把其他 MOD 的 `regulation.bin` 拖到安装目录的 `合并其他MOD的regulation.cmd` 上，约一分钟。结果放在 `<安装目录>/regulation-merge/`（合并后的 `regulation.bin`、`merge-report.txt`、`regulation-merge.json`），不改游戏文件，也不改爬塔自己的文件。`停用regulation合并.cmd` 删掉合并结果。
- **怎么合**（`scene-builder/RegulationMerge.cs`）：以游戏目录里的原版 regulation 为基准做三方合并。MOD 改了、爬塔没改的值用 MOD 的；两边都改了且不一样算冲突，保留爬塔；MOD 新增的行编号没人用就加进去，爬塔已经在用的算冲突；MOD 删掉的原版行不删。报告列出每张表合了多少、冲突明细和跳过的表。
  - 玩家用的工具不带 paramdef（SoulsRandomizers 的 paramdef 不能随包发），按行大小把每 4 字节当一格合并：同一格两边都改了就算冲突，只会多报冲突，不会拼出半个数值。行大小对不上的表（MOD 是别的游戏版本做的）整张跳过。开发用的 scene-builder 有 paramdef 时按真实字段合并，报告里带字段名。
  - 游戏目录里的 regulation 和 MOD 的一模一样时（以前直接覆盖过游戏文件）拒绝合并，提示先在 Steam 验证文件完整性。
- **启动时加载**（`Tower-Loader.ps1` 的 `Add-TowerRegulationPackage`，ME3 与 YAFSML、单人与无缝入口都走）：合并结果作为最后一个资源包盖在爬塔资源上。只有它确实由当前这份爬塔 regulation 合并而来、文件哈希也对得上时才启用；爬塔更新后自动停用，需要重新合并。更新程序只删上一版清单里的文件，不会删掉 `regulation-merge`。
- **发布**：`distribution/RegulationMerge` 发布为自带 .NET 运行时的单文件 `tools/regulation-merge/Tower.RegulationMerge.exe`（约 44 MB，ZSTD 原生库一起打包，`package.py` 自动生成，签名列表已加）。第三方许可见 `licenses/regulation-merge-third-party.txt`；SoulsFormats 依赖的贴图库 DrSwizzler 没有许可证声明，合并用不到，不打进包。
- 测试：`regulation-merge-test` 用旧版 regulation 当原版伪造一个 MOD，分别按 paramdef 和 4 字节两种方式检查「只有 MOD 改的字段合入、新增行加入、占用爬塔编号的行与两边都改的字段保留爬塔、其他表逐字节不变」，都通过。Windows 版 exe 在 wine 下完成过一次完整的合并与停用。**待实测**：在游戏里加载合并后的 regulation，联机时全队需要用同一份合并结果（现在的资源校验不检查 regulation）。

## 2026-12-08 武器名不再出现旧的补正组合；日志记录加载器

- **补正组合不再露出来**：武器的补正组合前缀（如「传说·力气/灵巧·风暴鹰斧」）已换成机制主词条，但游戏文本文件里的名字和说明没改，靠 DLL 在显示时认出是哪一把、再换成主词条。认不出时（背包里同款武器有好几件、仓库或拾取提示等没覆盖的界面、获取弹窗超过 12 秒）会原样显示旧的补正组合。现在认不出时去掉补正组合段，名字显示为「传说·风暴鹰斧」，说明里的「补正组合」行也删掉（`instance_description::without_scaling`）。认得出时照旧显示主词条。
  - 奖励目录（`affixes::CATALOG`）和奖励详情里的武器名也去掉补正组合段，「已获得 X」提示、路线预览、构筑面板的兜底显示不再带旧补正；奖励卡与构筑面板有实例时仍在品质后插入主词条。
  - `weapon_rolls::strip_name_scaling` 只认补正组合段（简繁英的五项属性、全属性，用 `/` 连接），防具类型、主词条、没有中段的旧版名字不受影响；`strip_scaling_line` 删行时把行首、行尾的颜色标签并到相邻行，保持配对。
  - 不改游戏文本文件，不需要在 Windows 上重新生成资源。
- **日志记录加载器**：启动时的模块列表加上 `YAFSML.dll`、`me3_mod_host.dll`，排查读条卡死、闪退时能直接看出玩家用的是哪个加载器（`diagnostics.rs`）。

## 2026-12-08 拿到过的装备、护符、骨灰不再重复出现；战死骨灰补记

- **去重**：同一件武器、防具、护符、魔法 / 祷告、骨灰，本局拿到过一次（不论前缀、品质、骨灰等级），之后普通奖励、精英与 Boss 奖励、宝箱、事件奖励、盲盒、重练炉、商店都不再出现。判断用 `rewards::family`（各变体归到同一个基础编号）和 `rewards::owned_family`；道具、箭矢、消耗品照旧可以重复拿。
  - 抽到已拿过的装备或护符时（`affixes::roll_min`），换成同类型里一件还没拿过的（`affixes::substitute_owned`）；同类全拿过才保持原样。骨灰拿到过任一等级就换成卢恩。
  - 商店里已拿过的东西标为售罄（原来只有法术）。
  - 背包里的武器、防具、护符、骨灰每帧记进本局「已拿到」（原来只记法术），商店买的、宝箱开的、开局自带的都算（`loot::bag_equipment`，武器去掉强化等级与质变，骨灰取基础编号）。
- **战死骨灰补记**：一组骨灰只有在每只成员都被看到倒地时才记进战死名单；如果成员在我们看到之前就被游戏移除（掉出场地、死后立即消失），原来既不返还也不记录，营地「复活骨灰」里找不到。现在战斗结算时，没有任何成员存活的那组都记为战死（`spirits/refund.rs`）。
- 顺带：`spirit_base` / `spirit_level` 改用哈希表，不再每次扫一遍奖励目录。
- **商店进不去**：商店抽到后加的 5 枚余烬（无形之幕、万疫之源、致命舞步、见切·时隙、碎冰裂血）时，因为 `regulation.bin` 里还没有它们的商店收据物品，会提示「缺少商店余烬道具参数，请更新 regulation.bin」并取消进店，玩家在路线图上怎么点都进不去。现在会换成一枚资源齐全的余烬，换不了就标售罄（日志 `SHOP_EMBER missing receipt`）。`shop-ember-receipts` 也扩到全部 50 枚，Windows 上在 `ember-pickup-patch` 之后跑，步骤见 `reference/ember-native-icons-windows.md`。

## 2026-12-07 龙王平台落地闪退（YAFSML）

- 玩家的 4 次闪退里有 3 次崩在 `YAFSML.dll+0x3E50C`。对照 YAFSML v0.11.0 源码，这里是它内置的 mimalloc 在回收跨线程释放链表时发现链表被写坏（`corrupted thread-free list`），有一次被写进去的正是音频文件头 `RIFF`。YAFSML 默认 `patch_mem=1`，会把游戏自己的堆换成 mimalloc，所以这是「内存释放后又被写入」，mimalloc 只是发现它的地方。
- 两次在龙王平台落地的闪退，都发生在「龙王守卫」压掉原版龙王普拉顿桑克斯（c4520）之后 0.2～0.5 秒。守卫原来会给还在加载中的龙强制卸载（`force_unloaded`），可能让游戏在资源读取途中释放了缓冲区。现在守卫只禁用（隐藏、不更新、不受击），不再动加载状态（`native/src/enemies.rs`）。待实测。

## 2026-12-07 补齐 5 枚余烬的专属徽记

- 无形之幕、万疫之源、致命舞步、见切·时隙、碎冰裂血原来借用别的余烬的徽记（奖励卡上和黑刀刺客的身法、鲜血君王的赐福等撞图），现在各有一枚 GPT Image 画的专属徽记，风格沿用现有余烬徽记（暗金浮雕圆盘 + 单一主色光）。
- 「灵唤师的共鸣」原来是程序画的占位徽记（扁平的青色剑与弧线，和其他徽记风格不搭），也换成 GPT Image 画的正式版：金色长剑与身后一道青色灵体，共鸣弧从剑柄向外扩散（`990026`）。
- 图存为 `scene-assets/ember-art/emblems-*.png`，用 `scene-builder/ember_art.py` 切成 `scene-assets/reward-icons/990046`～`990050.rgba`；重跑切图时原有 46 枚逐字节不变。提示词记在 `scene-assets/ember-art/generation.txt`。
- 原生物品图标（背包、宝箱获取弹窗）也改成每枚用自己的：`ember-pickup-patch`（`scene-builder/EmberPickupAssets.cs`）的余烬目录从 45 枚更新到 50 枚（原来少了这 5 枚，生成器会直接报错），图集扩到 51 格，图标号统一为 `65000+序号`，卡利亚剑阵、重咏之威、狩猎印记、百毒淬羽不再借用别的图标；`Ember::icon_index` 同步改成序号本身。图集和文本包要在 Windows 上生成，步骤写在 `reference/ember-native-icons-windows.md`。
- 跑这一步之前游戏照常运行：`native/src/ember_notice.rs` 的图标检查放宽到 65000～65050，旧参数里借用的图标也能显示。

## 2026-12-07 局外养成「铭刻」：职业特质树 + 黄金树核心

- 旅程档案新增「铭刻」分页，参考《恶意不息》1.0 的职业系统，分「职业总览」「特质树」「黄金树核心」三个子页（PgUp / PgDn、LT / RT 切换）。
- **职业特质**（`src/inscription.rs`）：6 个职业各 12 个特质，共 72 个。每个职业分四层：第一到三层各有进攻、防御、通用一个，第四层是 3 个升华特质（数值更高，但升华槽只有 1 个）。特质只有增益，没有负面效果。
  - 某一层要职业熟练度达到 Lv.1 / 3 / 6 / 9 才能学；学一个花 60 / 120 / 180 / 260 传承点。学会后所有职业都能装。
  - 配装按类别分槽：进攻 2、防御 2、通用 1、升华 1。学会时对应类别有空槽会自动装上。
- **黄金树核心**：10 种核心花传承点锻造升级（Lv.1～3），3 个安全槽，另有 2 个超载槽，每超载 1 格本局承伤 +12%。
- 效果写进 `SpEffectParam 9670150/9670151`（两行轮换），只在旅程进行中挂在玩家身上。新增的效果字段：动作精力消耗、战技 / 法术专注消耗、蓝瓶回复量、全部异常抗性；红瓶加成改用圣杯瓶专用倍率，不再影响其他回复。开局卢恩、记忆空格、卢恩弯弧在开局时发放，商店折扣在定价时套用（上限 25%）。
- 黄金树核心图标：10 个核心用 GPT Image 画成法环物品图标风格（宝石或遗物嵌在黄金树根托座里），存为 `scene-assets/reward-icons/990970`～`990979.rgba`（160×160）；提示词和裁切脚本在 `scene-assets/inscription-art/`。贴图缺失时退回程序绘制的切面宝石。
- 特质纹章：72 个特质各有一枚专属纹章（浅金银色浮雕风格），用 GPT Image 按职业画成 6 张 4×3 图集后切开，存为 `scene-assets/reward-icons/990980`～`991051.rgba`；切图时清掉透明像素里的残留底色并按预乘透明度缩放，避免边缘泛红。缺图时退回职业插画。
- 界面：职业总览左侧是当前配装（点击卸下），右侧 6 面职业旗帜显示熟练度和四层学习进度；特质树页按四层排列徽记，外框区分类别（进攻菱形、防御盾形、通用圆环、升华金色星环），右侧是详情、花费和学习 / 装配按钮。
- 大卢恩页改版：6 枚大卢恩做成 3×2 卡片，每枚配 GPT Image 画的卢恩图（`scene-assets/reward-icons/991060`～`991065.rgba`，256×256），选中的卡片带「已选用」角标；「不携带大卢恩」移到标题右侧。方向键在卡片间移动，向上越过第一行选中「不携带」。
- **移除角色光环**：旅程档案去掉「光环」分页（现在 8 个分页），删除光环的选择、存档读写和每帧挂特效的代码（`src/auras.rs`、`native/src/auras.rs`）。旧存档角色身上残留的光环特效（9870001～9870009）和早已不用的倒计时地面特效（9870100）会在进游戏后自动摘掉（`native/src/legacy_effects.rs`）。`regulation.bin` 里的光环特效行没删，已经没有代码会挂它们。百科里的光环介绍一并删除。
- **称号「孤狼」改为「无尽行者」**：原来要带已停用的「孤狼」律法登顶才能拿，现在改为无尽模式打到第 10 幕解锁（这一局死在第 10 幕也算），所有人都能在称号页看到。之前已经解锁的玩家照样保留。队友名牌特效里的称号表跟着换了：`native_name_tag_glow.py` 对已打过补丁的 HUD 只替换称号表，`scene-assets/menu/01_000_fe.gfx` 已在 Linux 上重新生成，其余脚本不变，构建记录在 `reference/native-name-tag-glow-build.json`。
- 其他：处刑者的血宴改为按基础生命线性叠加；苦难律法与无尽模式开关记住上一次的选择；召唤师骨灰词条跨幕不再变化；获得物品弹窗显示实际掷出的词条名。
- 铭刻界面的文字还没有英文翻译，英文界面下会显示中文。

## 2026-12-02 骨灰血量、减伤与后期攻击成长修复

- 新增 `scene-builder/SpiritDurabilityAssets.cs`（`spirit-durability-patch`，幂等更新全部 178 条骨灰成长特效行 `290000/290100/290200` + `+11..+39` `510000000..`，写入 `scene-assets/regulation.bin`）：
  - **填平 `+0..+6` 血量与攻击平台期**：`290000` 系列血量平滑调整为 `+0 1.50× → +5 5.00× → +10 9.00×`（原版 `1.00× → 2.69× → 7.42×`）；攻击平滑调整为 `+0 1.00× → +5 2.45× → +10 4.00×`（原版 `1.00× → 2.00× → 3.80×`）。
  - **修复 `+11..+39` 外推过低**：将原版 `lv10 - lv9` 的微弱线性外推改为带温和复利的平滑成长（`+20` 血 `20.6×`/攻 `7.7×`，`+30` 血 `42.8×`/攻 `13.7×`，`+39` 血 `77.5×`/攻 `22.1×`），适配第三幕后期与无尽模式。
  - **补充全属性基础减伤**：所有骨灰成长特效附加 `+0 28% → +10 35% → +39 45%` 全属性减伤；仿身泪滴（`290200`）仅同步血量与减伤，五项攻击倍率保持原版 `1.0×` 不动。

## 2026-12-02 新增 Boss 强化词条「命定之死的」

- **新增 Boss 词条「命定之死的」**（[src/boss_affixes.rs](file:///home/tamikip/erdtree-tower-darkmod/src/boss_affixes.rs)、[native/src/boss_affixes.rs](file:///home/tamikip/erdtree-tower-darkmod/native/src/boss_affixes.rs)、[BossAffixAssets.cs](file:///home/tamikip/erdtree-tower-darkmod/scene-builder/BossAffixAssets.cs)）：
  - 预算 **2 点**、第一幕起开放、与**吸血的**（及再生的）同属续航互斥组（不同场共存）。
  - Boss 自身生命上限 **-20%** 并缠绕红黑命定之死火焰（`9620110`）。
  - 命中玩家时挂上**弱档命定之死**（克隆原版 `29520` 上限 -5%/20s + `6850` 2s 红黑火灼烧，`9620111`/`9620112`）；勾选苦难律法「词条强化」时升级为**强档命定之死**（克隆原版 `29521` 上限 -20%/20s + `29515` 3s 强效灼烧，`9620113`/`9620114`）。
  - 仅由 Boss 真实命中触发（复用 `leech::Tracker` 伤害观察者 + 0.4s 防多段节流），杜绝灼烧自身循环续杯；已更新 `scene-assets/regulation.bin`、`scene-assets/boss-affix-combos.txt`（追加 53 条组合，冻结既有 0..269 编号）、`fancy_text.rs` 红黑闪烁词条样式及英文翻译。

## 2026-12-02 路线图最终试炼 Boss 专属角色图案

- 为全部 37 场最终试炼（36 个独立 Boss，含 DLC 与神皮双人组）绘制《杀戮尖塔 2》风格的木刻棕墨角色头像，与现有地图羊皮纸及节点图标画风统一。
- 源图存放在 `art-source/boss-map-icons/`，由 `scene-builder/boss_map_icons.py` 自动分格扣底、统一棕墨色调并打包为 `scene-assets/map-art/boss-icons.rgba`（6×6 网格、单格 `192×192`，总计 `1152×1152` RGBA）。
- `native/src/map_art.rs` 与 `native/src/map_ui.rs` 接入专属图案渲染：路线图最终试炼节点直接显示本幕 Boss 的角色图案（尺寸 `94×94`），图例区保留通用王冠，缺失或未映射时自动回退王冠。

## 2026-12-01 防具主词条第二批（11 种机制前缀）

- **新增 11 种防具主词条**（改编自 xp271/darkforge，已获授权；[src/armor_prefix.rs](file:///home/tamikip/erdtree-tower-darkmod/src/armor_prefix.rs)、[native/src/armor_mechanics.rs](file:///home/tamikip/erdtree-tower-darkmod/native/src/armor_mechanics.rs)）：
  - 头盔：狂乱共鸣（周围 15m 敌人每有一种发作中异常受到的伤害 +9~21%）、优雅（战斗中每种手势做满 1 秒叠一层，最多 10 层，20 秒内每层攻击力 +2~5%）、凝聚（施放魔法或祷告生成法球，最多 1~3 颗，每颗法术专注消耗 -5~7%，20 秒不施法散去）
  - 胸甲：壁垒（防住攻击叠层，最多 3~6 层，每层减伤 2~3%，10 秒不防御散去）、坠星（跳跃攻击落地震出冲击波，造成武器攻击力 20~50% 伤害并削韧）、碾压（剥夺原版翻滚无敌，改为翻滚冲撞周围敌人造成武器攻击力 50~100% 伤害并削韧，冷却 1 秒）、乘势（近战命中积势最多 3 层，每层下一次战技攻击力 +6~10%，受伤掉一层，满 3 层战技不被打断）、涌流（每有一颗法球，魔法与祷告攻击力 +6~15%）
  - 臂甲：迸发（法球满后下次施法射出全部法球，每颗对最近敌人造成 60~160 点魔力伤害）
  - 腿甲：反震（防住攻击后防御反击放出全部壁垒，每层对周围造成武器攻击力 10~25% 冲击并削韧，无壁垒按 1 层）、盈满（法球上限 +1~4 颗）
- **特效表更新与避让**：`scene-builder/ArmorPrefixAssets.cs`（`armor-prefix-patch`）将防具主词条特效编号段迁至 `9910000..=9913155`（避开武器词条 `9899500..9899740`，同时自动清理旧 `9897000..` 残留行），共生成 306 条特效并写入 `scene-assets/regulation.bin` 与 `scene-assets/armor-prefix-rows.tsv`。
- 同步将武器词条「渴血」英文名由 `Bloodthirst` 调整为 `Bloodlust`，与防具主词条「饮血」区分。

## 2026-12-01 武器词缀扩充：命中异常、强攻、五个新主词条

- **命中异常**：约三分之一的高级词条近战武器按编号固定带一种命中异常（出血 / 中毒 / 腐败 / 冻伤 45~80，睡眠 / 发狂 50~85，随品质提高）。法杖、圣印记、弓弩不带。运行时把武器一个空闲的命中特效栏（强化表在所有等级都不偏移的那一栏）指到新生成的异常累积行；找不到空栏的武器跳过并记日志。
- **强攻**：按品质 10 / 15 / 20 / 25% 的几率，基础攻击力 +5 / 10 / 15 / 20%（运行时一次性改五项基础攻击力）。
- 两者都按武器变体固定，同一把武器的所有质变、强化等级一样；说明写在主词条下面（原生菜单、奖励卡、构筑面板、英文界面）。
- **新主词条**（改编自 xp271/darkforge，已获授权）：
  - 血狂（近战）：每次出招扣 1% 血量（不会扣死），攻击力每层 +2~5%，最多 10 层；受伤或停手 5 秒清空。
  - 渴血（近战、弓弩）：附近有敌人触发出血后 30 秒内，命中回复 1.5~3% 血量。
  - 瘟疫爆发（仅传说，近战）：命中中毒 / 腐败的敌人时解除并引爆，造成其最大血量 6% / 9% 的伤害（首领减半）。
  - 惊醒（仅传说，近战）：命中睡眠中的敌人时叫醒它，附加 750 点随机异常累积（不含睡眠）。
  - 积蓄（仅传说，近战、弓弩）：跳跃或翻滚后 3 秒内的下一击附加 100~200 点随机异常累积。
- **实现**：异常累积行与血狂叠层行由 `scene-builder/WeaponMechanicAssets.cs`（模式 `weapon-mechanic-patch`，118 行，编号 9899500 / 9899700 起，Linux 可跑，重复运行结果逐字节相同；清单 `scene-assets/weapon-mechanic-rows.tsv`）生成，照原版同类异常的命中行复制，只改累积量；运行时在 `native/src/weapon_mechanics.rs`。扣敌人血只在房主那边做，联机队员的回血、叫醒、积蓄照常。
- 主词条池变大后，已经掉在地上 / 背包里的高级词条武器主词条会重新抽（本分支还没发布，不做兼容）。
- 还没进游戏实测：命中异常与积蓄、惊醒靠特效直接挂累积，需要确认对敌人生效；摘掉睡眠特效后敌人是否立刻起身也要看。

## 2026-12-01 防具主词条取代防具类型（第一批 23 种）

- **取消防具类型**：高级词条防具不再分物理 / 魔法 / 锈蚀 / 艾尔登。运行时把类型给减伤和重量乘的倍率除掉，只剩「原版 × 品质成长」（`dark_mechanics::ensure_neutral_armor`）。
- **防具主词条**（改编自 xp271/darkforge 的防具前缀词条，已获授权；`src/armor_prefix.rs`）：每件高级词条防具按编号固定分到本部位的一个机制前缀，名字里的类型换成前缀名，说明里的「防具类型」两行换成前缀说明（原生菜单、奖励卡、构筑面板、英文界面都改）。第一批 23 种：
  - 头盔：静心、血涌、背水、绝境、泡盾（仅传说）、破绽
  - 胸甲：怒意、转念、反扑、残躯、处刑
  - 臂甲：饮血、搏命、巧手、残心、碎骨、余裕
  - 腿甲：回光、飞鸿、寸劲、见切
  - 四个部位都能出：疾风（多件叠加）、鸡尾酒
- **实现**：增减数值的前缀用新生成的特效行（`scene-builder/ArmorPrefixAssets.cs`，模式 `armor-prefix-patch`，124 行，编号 9897000 起，Linux 可跑；清单 `scene-assets/armor-prefix-rows.tsv`），由 `native/src/armor_mechanics.rs` 按血量、握法、蓄力、静默时间等条件挂上 / 摘下；击杀、近战命中、打崩架势、致命一击在战斗观察里触发；飞鸿、转念、寸劲、巧手、见切与武器词条 / 余烬共用 `dark_mechanics` 的实现，取较强的一方。绝境、搏命分辨不出轻重攻击，改为低于 20% 一档、低于 10% 两档。
- 还没进游戏实测；暗黑里依赖改版玩家动作脚本的狼魂、凌空、浮空、强韧暂不搬，其余（壁垒、反震、坠星、碾压、法球系、猎印系、乘势、狂乱共鸣、优雅、相杀）放第二批。

## 2026-12-01 移除魇化精英

- 删除魇化精英与夺取魇火（`src/nightmare.rs`、`native/src/nightmare.rs`）以及它在每帧同步、战斗观察、顶部提示、动作速度和被动效果里的接入点。普通房、精英房的敌人不再魇化；本局存档里没有它的字段，旧存档不受影响。法器尖端发射点位保留。

## 2026-12-01 营地：强化之后还有强化石时仍可补瓶

- **问题**：身上有两块强化石（营地送一块、自己攒一块）时，先用一块强化武器，营地立刻被当作「服务已用完」结束，剩下那块不能拿来补瓶。
- **修复**（`native/src/runtime.rs`）：用强化石强化或调灵后，只要身上还有强化石，营地不结束，仍可用一块补瓶；补瓶仍是每个营地一次，补完结束营地。强化石用光时和以前一样结束营地、不能再补瓶。营地没能发出免费强化石时的规则不变。

## 2026-12-01 失色战灰：136 个武器固有战技做成战灰（PR #34）

- **内容**（HanserLeezee，PR #34）：136 个固有战技（含 DLC）做成战灰，只能选标准属性、所有武器可装，商店 1200 卢恩；按同等概率进随机战技池，弓类战技只进弓的专属池，盾类战技也进盾的专属池。放战技期间按需借原武器的行为变体、补正和判定点，动作结束即还原（`native/src/ashes.rs`）。
- **图标**：本体 80 个、DLC 56 个全部有专属图标。PR 自带 78 个；其余 58 个（DLC 战技与逆刺血刃、黄金剑技）按同一风格补画，编号 64000～64057（`scene-assets/somber-ash-icons.tsv`）。新模式 `somber-icon-ids` 只写战灰图标编号，Linux 可跑。
- **默认关闭**：月光剑附魔时把右手重击换成暗月大剑月光波（试验）会影响普通武器，默认关，调试台可开。
- **发版前在 Windows 上**：跑 `somber-icon-menu` 把图标加进菜单图集，否则原生背包、商店里图标空白；加图集后 `menu/hi/01_common.tpf.dcx` 超过 100 MB，提交前需 LFS 或其他处理；发版照常跑 `distribution/slim_assets.py`。

## 2026-12-01 减伤小词条放宽

- **数值**（普通 / 稀有 / 史诗 / 传说）：
  - 坚韧（物理承伤）：1 / 1.5 / 2 / 2.5% → **3 / 4 / 5 / 6%**
  - 御元（元素承伤）：2 / 3 / 4 / 5% → **6 / 7 / 8 / 10%**
  - 坚毅（受到的削韧）：5 / 7 / 9 / 11% → **10 / 14 / 18 / 22%**
  - 多件装备带同一条时仍按件乘算叠加。
- **参数**（`scene-builder/AffixDefenseAssets.cs`，新模式 `affix-defense-patch`，Linux 可跑）：改 12 行词条效果和各自 14 份叠加副本（共 180 行、540 个减伤字段），其余字段与其他表逐字节不变；`regulation.bin` 已重新生成。生成器公式同步改在 `AffixAssets`（`LegacyText` 保留旧物理文字，旧文本仍能定位）。
- **说明文字**：`affix-v2-details.tsv`、`affix-details.tsv`、`talisman-passive-details.tsv` 里的数字已改。游戏文本包里防具和旧版词条武器的说明还是旧数字，DLL 读文本时按 `affixes::legacy_defense_text` 换成新数字（只认旧数字，新旧不重合，不会换两次；`native/src/instance_description.rs`）。以后在 Windows 上重新生成文本包时，新数字会直接写进去，这段替换自然不再生效。
- 百科表格同步。

## 2026-12-01 同一个魔法 / 祷告拿到后不再换个前缀又出现

- **原因**：奖励池判断「已拿到」时比的是原版法术编号，可拿到的是带前缀的变体（编号不同），所以同一个法术换个前缀又能抽到。
- **修复**：新增 `spell_affixes::owned`，同一个法术的任何前缀拿到过就算已拥有（`src/spell_affixes.rs`）。普通奖励页、精英与 Boss 奖励（`src/rewards.rs`、`src/elite.rs`）不再出这个法术；法术前缀抽选在非保底时直接不出；宝箱跳过（`native/src/runtime.rs`）；商店里标为售罄（`native/src/native_shop.rs`）。每帧的背包同步把背包里的本职业可用法术也记进本局「已拿到」，商店、宝箱、开局自带的法术都算。
- 加了测试：拿到一个前缀后，其余前缀都算已拥有，奖励页和精英奖励都不再出现。

## 2026-12-01 联机时队友丢下的装备捡起来换了词条（#18）

- **原因**：动态词条装备的词条由「词条身份」决定，没绑定过的装备身份就是拥有者的角色编号 + 背包排序号。本机丢了再捡能保留，是因为本机记着自己丢下的装备；队友丢下的装备到了你背包里是一个新的排序号，你这边没有记录，就按你自己的角色重新随机了。
- **修复**（`src/party_game.rs`、`native/src/card_affixes.rs`、`native/src/party.rs`）：每人把自己最近丢下、还没捡回的动态词条装备（最多 16 件，带序号、物品变体、词条身份）放进联机状态报告；房主汇总全队后用新指令 `Order::Drops` 广播。捡到一件本机没有来历的同变体装备时，先查自己丢的，再查队友丢的（最近丢的优先），沿用丢的人的词条身份并写进本局词条存档；同一件只沿用一次。丢的人自己捡回时不再公布。日志：`CARD_AFFIX bound(teammate_drop)`。
- 没有丢弃时报告不多发任何字段；握手已要求全队爬塔版本一致，新指令不会和旧版本混用。同一变体同时有自己和队友丢下的两件时，先按自己丢的那件算。还没联机实测。

## 2026-12-01 仿身泪滴 +11 以上召出来空手

- **原因**：游戏代码里只有两处拿召唤参数 20700000（原版仿身泪滴）做比较（`eldenring.exe+0x4bc464` 生成召唤物、`+0x4b7a47` 查召唤物所在组），命中才复制召唤者的装备和属性。爬塔调灵把 +11～+39 生成成新的召唤参数行（`SpiritLevelAssets`，1500000000 起），这些行过不了判断，仿身就穿默认装备、手里没武器。+0～+10 仍用 20700000，不受影响。
- **修复**（`native/src/spirits/mimic.rs`、`native/src/spirits.rs`、`native/src/runtime.rs`）：参数就绪后，从 BuddyParam 找出 NPC 参数与 20700000 相同、编号在调灵那一段（1500000000～1599999999）的行，把两处 `cmp`（7 字节）换成跳到旁边的一小段中转：先比 20700000，再逐个比这些行，命中按原来的 `je` 走，否则走原来的下一条。入口用对齐的 16 字节原子写替换，字节对不上就不改并写日志。做法沿用暗黑重铸 `gear/ashes/mimic.rs`（已获授权）。日志：`Mimic Tear copy check extended` / `not extended`。
- 2.7.2.0 与日区 2.7.2.1 两处地址相同；地址偏移时按特征码重定位。还没进游戏实测。

## 2026-11-30 支持日区 1.17.2（eldenring.exe 2.7.2.1）

- **对照结果**：用 `fromsoftware-rs` 自带的 `mapper-profile.toml` 在日区 2.7.2.1 程序（SHA-256 `13315122…6b376`，语言 0x0411）里重新定位 107 个地址：90 个与国际版 2.7.2.0 完全相同，其余 17 个都是只读数据段 `0x2be5000..0x2c0c000` 里的虚表，整体前移 0x10（CSEzTask 系列、CSTaskGroupIns、各输入设备 / 按键分配等）。模组自己写死的函数地址与字节校验（50 处）、崩溃防护的两处现场、装备与背包界面的 5 个虚表（按 RTTI 类名核对）在 2.7.2.1 里全部同址同字节。
- **地址表**（`native/vendor/fromsoftware-rs/crates/eldenring/src/rva/rva_jp_2721.rs`、`rva.rs`）：新增日区 2.7.2.1 一张表，版本识别加上 `(日语, 2.7.2.1)`；国际版 2.7.2.1 仍不认。
- **版本放行**（`native/src/lib.rs`、`distribution/Launch-Tower.ps1`、`Launch-Preview.ps1`）：游戏内识别日区 2.7.2.1 为可支持版本；其他 2.7.2.x 仍在画面上提示不支持。启动前检查放行 2.7.2.0 和 2.7.2.1，T003 提示同步改写。脚本改动发版时需要重新签名。
- 还没在日区游戏里实机跑过；无缝联机 `ersc.dll` 与日区数据包是否和国际版一致也未核实。

## 2026-11-29 非国际版 2.7.2.x 游戏程序直接进入礼拜堂

- **原因**：11-23 起模组的版本检查放行所有 2.7.2.x（记为 `Build272`，原意是兼容日区 2.7.2.1），但底层 `fromsoftware-rs` 只有国际版 2.7.2.0 的函数地址表。其他区域 / 小修订的 exe 在等待游戏系统初始化时取地址表就 panic，初始化线程悄悄停掉：日志停在 `ADAPTATION pre-HP filter ready`，之后只有 `HEALTH … task_stalled=true`，塔的大赐福、房间都没装上，游戏照原版流程把人放进礼拜堂。
- **明确停下并说明**（`native/src/lib.rs`、`native/Cargo.toml`）：识别到这类 exe 时只装界面，在画面上提示「当前游戏程序版本暂不支持……请在 Steam 验证游戏文件」，不再装任何游戏逻辑；日志 `Initialization stopped: game executable file version …, language …` 记下具体文件版本与语言，正常启动时 `Detected game version` 也带上这两项。
- **启动前检查**（`distribution/Launch-Tower.ps1`、`Launch-Preview.ps1`）：只放行文件版本 2.7.2.0，T003 提示改为「只支持 Steam 国际版 1.17.2（2.7.2.0）」；原来写的「含 2.7.2.1」不准确。日区 2.7.2.0 文件版本相同、脚本拦不住，由游戏内提示说明。脚本改动发版时需要重新签名。
- 要支持其他区域 / 修订版本，需要拿到对应的 eldenring.exe 补地址表。

## 2026-11-29 启动器：抢先测试版通道

- **设置 → 更新 → 更新通道：正式版 / 抢先测试版**（`launcher/ui/js/config.js`、`launcher/ui/js/launcher-en.js`、`launcher/Tower.Launcher/HostSettings.cs`、`launcher/Tower.Launcher/TowerHost.cs`）：选测试版时先弹出提醒（bug 多、先备份存档、联机全队同版本），然后检查更新。测试版玩家检查更新时同时看正式版与测试版，测试版更新才装测试版，没有更新的测试版时跟随正式版；版本号旁显示「抢先测试版」。切回正式版时，如果装的测试版比正式版新，提示「退回正式版」，走已有的切换版本流程（保留启动器与存档，先确认）。
- **更新库**（`launcher/Tower.Update/Manifest.cs`、`Sources.cs`、`Updater.cs`、`VersionSwitch.cs`）：清单与安装记录新增可选字段 `channel`（空为正式版、`beta` 为测试版，旧启动器忽略）；镜像、GitHub、阿里云、本地目录四种来源都支持测试版指针 `download/beta/tower-release.json`，读不到时按没有测试版处理。新增 `BetaChannelTests`（正式版玩家看不到测试版、测试版玩家拿到更新的测试版并在正式版追上后回到正式版、安装记录带上通道、拒绝未知通道）；启动器全部 166 个测试通过，Linux 上可编译。
- **发版**（`distribution/package.py --beta`、`release_pack.py`、`upload_r2.py --phase beta`、`distribution/R2-MIRROR.md`）：测试版只发布到 `download/beta/` 指针，不动 `latest`；步骤见 R2-MIRROR.md。

## 2026-11-29 营地小红帽菜单分级、描述改写

- **补瓶进二级菜单**（`native/src/native_talk.rs`）：一级菜单改为「补充圣杯瓶 / 升级骨灰 / 复活骨灰 / 离开」；选「补充圣杯瓶」后再选四种分配，带「返回」回到一级菜单。补瓶选项编号与规则不变（仍是一次篝火服务）。
- **描述**（`scene-builder/RecoveryText.cs`、`examples/event_dialog_text.rs`、`localization/events-en.json`）：「补瓶：红瓶 +2、蓝瓶 +1」等改为「补 2 瓶红瓶、1 瓶蓝瓶」「补 1 瓶红瓶、2 瓶蓝瓶」「补 3 瓶红瓶」「补 3 瓶蓝瓶」；「调灵：用强化石提升骨灰等级」改为「升级骨灰」；「复活骨灰（本局当前等级 +1）」改为「复活骨灰」（菜单项不带括号）；新增「补充圣杯瓶」（30001005）与「返回」（30001006）。英文同步。
- 游戏菜单文字需在 Windows 上重新生成文本包（`RecoveryText` 所在的文本更新与 `event_dialog_text` 输出）后才显示新描述；没更新文本时新的两项会显示为空。

## 2026-11-29 奖励卡说明一行就被截断

- **说明放不下时先缩字号再截断**（`native/src/reward_ui.rs`）：反馈三选一卡片（如杜鹃骑士的骨灰）的说明只显示一行就加了“…”，下面明明还有空位。说明本来按卡片空间自动换行、放不下才在最后一行截断；按设计尺寸应能放三行左右，实机却只算出一行，原因还没在本机复现。现在先依次把说明字号从 0.90 缩到 0.72，能全部放下就不截断；第一次画卡片说明时记一行 `Reward card summary layout: scale=… area=… step=… line=… lines=… font=…`，下次可据此确认是哪个尺寸偏大。

## 2026-11-29 自制骨灰误伤玩家（亚人女王等）

- **原因**：自制骨灰用的是敌人模型的动作，攻击行（AtkParam_Npc）带“对象：友方”（`friendlyTarget`），弹体（Bullet）带“敌我都打”（`isHitBothTeam`）。敌人用时“友方”是别的敌人，骨灰站在玩家一边时就打到了玩家。扫描 98 种自制骨灰，51 种有这类攻击，亚人女王最多（59 个攻击行），熔岩土龙、狂龙贝勒、坠星兽物、腐烂树灵等是敌我都打的弹体。
- **修复**（新增 `scene-builder spirit-friendly-fire-patch`，`scene-builder/SpiritFriendlyFireAssets.cs`，Linux 可运行；`scene-assets/regulation.bin`）：从每只自制骨灰的全部行为出发，沿弹体的命中 / 间隔生成链走完，关掉 79 个有伤害或挂特效的攻击行的 `friendlyTarget`、138 个弹体的 `isHitBothTeam`；既没伤害也没特效的“友方”攻击行不影响人，保留。只改这两个字段，其余参数逐字节不变，可重复运行。
- **副作用**：这些攻击行与弹体与同模型的敌人（含 Boss）共用，敌人版本的范围攻击也不再伤到它自己的同伴；打玩家不变。
- 待实测：亚人女王等骨灰放魔法 / 范围攻击时不再伤到自己和队友。
## 2026-11-29 怪池：恢复 9 种停用敌人，再加 29 种（巨型敌人、圣树士兵全系列等）

- **恢复停用**（`scene-assets/enemy-pools.txt`）：鸟身人偶兵、腐败野狗、血腐野狗、辉石矿工、圣树士兵、圣树小兵、银色泪滴、大型流刑士兵、守墓鸟重新进抽取池（它们一直保留着名字与联机实体）。原先专门断言这些敌人不出现的测试改为断言能抽到。
- **新增 29 种**：圣树士兵（剑盾 / 直剑火把 / 战锤 / 矛 / 大剑）与圣树小兵（自爆矛 / 匕首）；魔像巨人（大弓 / 戟）、巨型拷问官、巨型河马、河马、巨型熊、超巨型指虫、巨型 / 超巨型石头小恶魔（大炮）、巨型骷髅、巨型融泥史莱姆、巨型陆生海鞘、血池巨型乌鸦（巨型敌人一律作精英）；癫火活尸（直剑 / 矛）、狼（白色，大）、长毛狗狗、白金之子（红青蛙，吹笛）、大白金之子（大棍棒）、恶兵（艾拉克河）、梅瑟莫火狗、灵体狮子混种。同模型没有 AI 行的（大白狼、两种白金之子）取同系列最近的 AI 行。骨灰按同族借用（`src/rewards.rs`）。
- **血条名第二段**（`src/boss_affixes.rs`、`native/src/boss_bars.rs`、`scene-builder/AffixTextFix.cs`、`scene-builder/EnemyExpansionAssets.cs`）：怪池名字超过 256 个，带词条的精英血条名第 256 个起放在 99000000 + 组合 × 64，上限 320 个；现在 280 个。
- **联机扩展段扩到 600**（`native/src/enemies.rs`、`scene-builder/PartyEnemyEvents.cs`）：共 540 个实体；第 500–599 号的请求 / 就绪 / 站位旗标在 45027000–45027599（原先空闲）。
- 注意：巨型敌人在龙王平台上可能挤占场地、卡视角，需要实测。

## 2026-11-29 怪池扩充：再加 59 种变体（同模型不同武器 / 打法）

- **变体**（`scene-assets/enemy-pools.txt`、`native/src/enemies.rs`、`scene-builder/EnemyPoolAssets.cs`、`scene-builder/EnemyExpansionAssets.cs`、`scene-builder/TeamAttackAssets.cs`、`scene-builder/TowerScalingAssets.cs`）：怪池表的扩充行可在第 8、9 列写明原版参数行与 AI 行，塔内参数行为 900000000 + 原版行（基础行算出的编号与原来相同，旧怪不受影响）。按表格加入葛瑞克 / 流刑 / 雷卢卡利亚 / 拉塔恩 / 罗德尔 / 灵庙士兵与人偶兵的各种武器、各骑士的矛与特殊招式、重装与红眼失乡骑士、黑骑士、恶兵、骷髅、法姆亚兹拉兽人、矿工、祖灵战士、蛇人、习武修士、拷问官等 59 种（名单见 `reference/enemy-pool-expansion.md`）。幕与档位跟随同模型那只，骨灰按模型借用。抽怪改为按参数行打乱，同一模型的变体各自独立。
- **联机扩展段扩到 500**（`native/src/enemies.rs`、`scene-builder/PartyEnemyEvents.cs`）：变体再占 218 个实体（共 438）；就绪旗标改到 45018500+e，站位旗标增用 45019xxx、45029xxx 两段空闲区。运行时检查 45018/45019/45028/45029 四组旗标都在才在联机里抽扩充敌人。
- 名字（`scene-assets/enemy-pool-names.tsv`、`localization/enemies-en.json`）：59 个变体的英文与繁中名；表格里半角右括号统一为全角。血条名共 251 个（上限 256）。

## 2026-11-28 怪池扩充：57 只新敌人（本体 14、DLC 43），单人与联机都能抽到

- **新敌人**（`scene-assets/enemy-pools.txt`、`scene-assets/regulation.bin`、`scene-assets/team-attack-build.json`）：从两份敌人数据表筛出 57 只怪池与 Boss 池里都没有的敌人（规则与完整名单见 `reference/enemy-pool-expansion.md`），按势力 / 区域分到三幕，原版血量高的作精英。参数沿用原有怪池做法（复制原版基础行、去掉掉落、按池内卢恩），生成时直接套上本幕难度档位，AI 的团队攻击影响力与其他怪池敌人一致。DLC 敌人只在开启 DLC 时出现。
- **联机扩展段**（`native/src/enemies.rs`、`native/src/map_guards.rs`、`scene-assets/party-pool-slots.tsv`、`scene-builder/PartyEnemyEvents.cs`、`scene-builder/EnemyExpansionAssets.cs`、`scene-builder/PartyPlacement.cs`）：原有三幕实体槽只剩 33 个，新敌人放在新的实体段 48040000 起（220 个，普通怪 4 份、精英 3 份），请求 / 就绪 / 站位旗标用原先没有用到的 45018xxx、45028xxx 两组。扩展敌人没有事件守卫替身，不进事件房守卫与「坚持 30 秒」名单。新增 `pool-expansion-patch`（Windows，需要游戏文件）把这些实体与事件放进各竞技场地图并写三种语言的名字。
- **名字与预览**（`scene-builder/MelinaAssets.cs`、`scene-assets/enemy-pool-names.tsv`、`localization/enemies-en.json`）：新名字整组排在血条名与预览名末尾，已有编号不变；预览名超过 312 个后放在空着的 9516000 段（原段之后是护符换购文本）。
- **骨灰**（`src/rewards.rs`）：新敌人借用同族骨灰（捕灵壶抓到时给），例如岩浆史莱姆 → 锻造魔像泰乌尔、铁处女 → 铁少女人偶、大龙虾 → 巨型螯虾。
- **防撞号**（`scene-builder/EnemyPoolAssets.cs`）：怪池参数行已存在但不是怪池自己生成的就报错（这次发现活死人小鬼 c7000 会撞上史东薇尔卢恩的 970000000，已排除）。
- **联机兼容**（`native/src/party_compat.rs`、`src/party_handshake.rs`、`src/party_link.rs`）：资源校验加入新槽位表，协议版本 101→102、同步版本 70→71；新旧版本不能组队。
- **待 Windows**：`pool-expansion-patch`、`party-placement-audit`、`text-update`、native 测试与单人 / 双人实测。

## 2026-11-29 队友名牌上的称号不显示

- **改名牌的时机挪到界面绘制前**（`native/src/name_tags.rs`、`native/src/runtime.rs`、`native/src/lib.rs`）：称号原先在角色物理更新之后（ChrIns_PostPhysics）写进原版友方名牌，但游戏之后在菜单 / HUD 阶段会用原名重新填一遍名牌数据，所以称号一直显示不出来。现在运行时只整理全队称号，改写放进单独的任务 GameFlowStep_Post（菜单阶段之后、ScaleformStep 画界面之前）。每个称号名牌第一次写上时记 `Name tag title applied: 称号·名字`，实测时可据此确认。称号只显示在联机队友的名牌上（游戏不显示自己的名牌）。

## 2026-11-29 护符赐福池扩充到 49 种

- **新增 33 种护符赐福**（`src/elite.rs`、`scene-builder/EliteAssets.cs`、`scene-assets/regulation.bin`）：精英战三选一、宝箱（约 25%）与跑城试炼结算的「护符赐福」原来只有 16 种属性 / 攻击加成。现追加本体 26 种（健壮、免疫、理智角饰品，死王子的脓疮，斑斓项链，大山羊护符，战士壶碎片，大槌、短剑、远箭、硬箭、双头剑护符，蓝色舞娘，调香师护符，古王护符，拉达冈的肖像，龙徽盾与魔力 / 火 / 雷 / 圣 / 珍珠龙徽护符，熔炉鳞、熔炉瘤护符，大盾护符，恩惠露滴护符）与 DLC 7 种（双首龟护符、外在神祇的传说、裂石护符、双手剑护符、锻造术护符、回击 / 贯刺交错树）。只选单一常驻效果、没有副作用的护符；排除与爬塔无关或和已有系统重叠的（粪金龟、面纱、伪装镜、牺牲细枝、诺克史黛拉之月、种子护符等）、带副作用的（对蝎、烙印、源辉石刀、熔炉羽）、骑马才生效的骑枪护符与同一护符的升级版。
- **DLC 护符没有 DLC 时不出**：三处抽取（精英、宝箱、试炼）统一走 `elite::available_buffs`，按 DLC 设置过滤。
- **参数**：新增 `scene-builder elite-buff-patch`（Linux 可运行），只往后追加效果行 9700016–9700048（复制原版护符常驻效果，改为永久、不占类别），已有 16 行编号与内容不变，其余参数逐字节不变；49 种都通过「与原版护符效果一致、单一效果」校验。旧存档里已领的赐福编号不变。
- **百科**（`launcher/ui/wiki/index.html`）：常驻被动效果表补上 33 行与图标。

## 2026-11-28 誓约整体削弱约三成

- **数值**（`src/contracts.rs`、`scene-builder/OathAssets.cs`、`scene-assets/regulation.bin`、`scene-assets/oath-build.json`）：
  - 蓄力、凌空、连击、坚盾、猎手、处刑、血契：I/II/III 级 +35/45/55% → +20/25/30%
  - 秘法：+25/32/40% → +18/23/28%
  - 轻羽：伤害 +20/25/30% → +14/18/21%，精力恢复 +5/6/7 → +4/5/6 点每秒
  - 苦修：胜利恢复最大生命 15/18/20% → 10/12/14%，最大专注 20/23/26% → 14/16/18%
  - 已用 `oath-patch` 在 Linux 上原地改写 30 行誓约效果，其余参数逐字节不变。
- **连击之誓改为加成首次轻攻击**（`scene-builder/OathAssets.cs`、`src/contracts.rs`、`localization/core-en.json`、`scene-assets/regulation.bin`）：原来照抄双刀护符，只加成连段末击（攻击分类 104）；现在加成每段轻攻击连段的第一下（单手、双手、双持），数值同上表（+20/25/30%）。原版没有“第一下轻攻击”的分类，`oath-patch` 给 78 类近战武器轻攻击连段起手（BehaviorParam_PC 判定 000、200、400）对应的 199 行 AtkParam_Pc 补上自定义分类 140，连击之誓三级效果只认 140；这些攻击行都不被其他动作共用，其余攻击参数逐格不变，可重复运行。**自定义分类能否被游戏识别需要实机确认**（装备连击之誓后，第一下轻攻击伤害应比第二下高约 20%，重攻击、战技不变）。
- **选誓约卡片显示实际数值**（`src/contracts.rs`、`tests/oaths.rs`）：新誓约卡片原先用一套旧的固定文案（如「蓄力重攻击伤害 +20%」），与实际 I 级数值不符；现在直接显示 I 级数值，测试保证两者一致。

## 2026-11-28 余烬之焰光环不再挡视野

- **余烬之焰换成单点小火光**（`scene-builder/AuraAssets.cs`、`scene-assets/regulation.bin`、`scene-assets/aura-build.json`、`src/auras.rs`、`launcher/ui/wiki/index.html`、`localization/rules-en.json`）：原来叠的是「火焰赐我力量」的全身火焰和「火焰之罪」包住全身的火圈，越肩视角下挡住大半画面。现在改为「抗火肝脏干」的橙色微光加「带火破露滴」的淡火，两层都只挂在一个点上、不铺满全身，仍是火焰主题。
- **黑焰庇佑的第三层同样去掉「火焰之罪」火圈**，换成黑焰灼烧的小火（第一层黑焰庇佑的身体光效保留）。
- 已用 `aura-patch` 在 Linux 上重新生成：只改这两个光环的复制光效行（9871010、9871012、9871072），效果行与其他参数逐字节不变；特效包 `sfx/sfxbnd_commoneffects.ffxbnd.dcx` 未变。

## 2026-11-28 单人打完立刻走下一个房间时闪退

- **传送前先等骨灰离场**（`native/src/spirits.rs`、`native/src/runtime.rs`）：胜利后骨灰会淡出约 10 秒再由游戏移除；这期间点下一个节点，原先在发起传送的同一帧、从 mod 任务里直接调用原生清除，和切图撞车闪退（实机日志停在 `ASH_DISMISS pre-warp` 之后，下一行就是重新启动）。淡出走完由召唤管理器阶段兜底清除的那次没有问题。现在单人点节点时，若本机还有骨灰在场，先把清除交给召唤管理器自己的阶段执行（与兜底清除同一条路径），等骨灰全部消失再传送，界面提示「等待骨灰退场后出发……」；最多等 3 秒，超时按原流程继续。日志记 `ASH_DISMISS warp hold` / `warp hold released`。联机流程不变。

## 2026-11-28 局外光环：战斗中不挡视野

- **光环战斗中自动隐藏**（`native/src/auras.rs`、`native/src/runtime.rs`）：光环的身体光效和粒子包在角色周围，越肩视角下正好挡在镜头前方。现在敌人出现（单人 / 房主战斗、事件守卫、联机成员的同步战斗、商人挑战）时摘下光环，战斗结束后、领奖、营地、商店和大赐福里自动挂回；队友看到的同步变化。战斗判定与战斗计时共用一处（`current_fight`），不会出现计时在走但光环还挂着的情况。
- **光环页新增「战斗中显示光环」开关**（`native/src/archive_ui.rs`、`localization/ui-en.json`）：默认关闭；打开后战斗中也显示（界面提示可能挡住部分视野）。设置随光环选择一起存在角色存档旁的 `.aura` 文件里，旧文件按默认读取。「无光环」一行的说明改为「不显示任何光效」（地面法阵层早已停用，旧文字不准确）。

## 2026-11-28 联机「跳过本关」队员卡在战斗平台

- **房主跳过本关后定时重发跳过指令**（`native/src/party.rs`）：跳过指令原先只发一次，之后房主进入「非胜利」状态，Victory / Rewards 的自愈重发也不再触发；这一包在 Steam 会话重建等情况下丢失时，队员永远停在战斗平台、什么都做不了。现在跳过生效到下一个房间开始前，房主每 1.5 秒重发同一条跳过指令，队员对同一目标幂等（已处理过的直接忽略），中途重连的队员也能收到。
- **跳过诊断日志**（`native/src/party.rs`、`native/src/runtime.rs`）：房主记 `SKIP_SYNC sent`，队员收到记 `SKIP_SYNC received`；跳过在等前置条件时记 `SKIP waiting`（传送、交易、握手、地块、阶段等），失败记 `SKIP failed`，再遇到卡住可以直接从队员日志看出原因。

## 2026-11-28 律法码粘贴、商店余烬到账与余烬详情图兜底

- **律法码可以从游戏外复制粘贴了**（`native/src/clipboard.rs`、`native/src/lib.rs`、`native/src/law_ui.rs`、`src/law.rs`，#19）：界面库编译时关掉了 Win32 剪贴板，Ctrl+V 只能读到游戏内复制的内容。现接入系统剪贴板（读写 Unicode 文本），粘贴时自动把全角字母数字转成半角，并能从「律法码：XXXXXXX」这类聊天文字里挑出有效的码。
- **修复商店买下余烬后立刻离店，余烬没有生效**（`native/src/native_shop.rs`、`native/src/runtime.rs`，#20）：购买得到的是一张收据道具，原先只在商店房间里兑换，买完马上走门会把收据带走、余烬不生效（如魔力辉剑）。现在每秒检查一次身上和仓库里的余烬收据，任何房间都会补兑换并清掉收据；日志记 `SHOP_EMBER redeemed leftover receipt`。
- **余烬详情图生成失败不再挡住启动**（`distribution/AssetRestore/EmberDetails.cs`，#22）：本机游戏归档与制作补丁时不一致（版本、区域不同等）时，原先报错中止启动。现在删掉这一画质成对的 `00_solo.tpfbdt/.tpfbhd`，游戏改用原版图，详情面板显示原版图片，不影响游玩；`--build-validation` 下仍按错误处理。

## 2026-11-28 战技元素锁改为在词条生成器中处理

- **亵渎圣剑、蕾拉娜的对剑等 12 把「战技只乘原版某一种元素」的武器，高级词条不再换元素**（`scene-builder/AdvancedAffixAssets.cs`、`scene-builder/AffixQualityAssets.cs`、`scene-assets/regulation.bin`、`scene-assets/affix-v2-details.tsv`、`scene-assets/affix-v2-audit.tsv`）：新增 `SkillElementLocked` 名单（亵渎圣剑、黄金律法大剑、玛莉卡的石槌、吞世权杖、家族头连枷、罗泽司的斧、尊腐骑士矛、死亡仪式矛、罗蕾塔的战镰、接肢飞龙、夜与火之剑、蕾拉娜的对剑），生成器与 `affix-quality-patch` 对这些武器固定按原版物理/元素比例出攻击力。已用 `affix-quality-patch` 重写现有 83 个变体（其余参数逐字节不变，重复运行 0 改动），奖励详情里的基础攻击力同步更新。战技伤害回到原版比例，装备说明里的攻击构成也与实际一致。
- **联机领奖被游戏当场拒收时不再中断整队**（`native/src/items.rs`、`native/src/runtime.rs`）：例如联机领取漆黑砥石刀时游戏提示背包已满、物品没有到账，原先会按「领奖中断」停止同步并要求返回大赐福。现在同一帧确认物品没有进入背包或仓库时，撤销领奖记录、保留奖励页，玩家可以改选其他奖励；同时写出 `REWARD_NOT_DELIVERED` 诊断（物品在普通 / 单机重要物品 / 联机重要物品列表里的数量与各列表占用）。
- **死亡后强退留下的已结算进度不再卡住大赐福**（`native/src/hub.rs`、`src/lib.rs`）：进度文件校验失败时，若能确认这局已经结束（文件阶段为倒下 / 登顶，或 `tower-runs.jsonl` 已有同一种子的结算），自动改名为 `*.settled-invalid-N.json` 备份并按没有存档处理；无法确认的仍报错，不会误清进行中的旅程。
- **营地、商店里召唤骨灰（打木桩试伤害）收回后骨灰不再消失**（`native/src/spirits/refund.rs`、`native/src/runtime.rs`）：这类房间没有胜利结算，原先召唤用掉的骨灰永远拿不回来。现在本机召唤物全部离场后，把这期间真正出场过的召唤按原数退还（任何职业），之后再召唤会继续记账；日志记 `ASH_GROUP practice refunds=…`。
- **修复无尽模式联机事件房（宝箱守卫等）报「战斗实体跨幕配置错误」后卡死**（`native/src/enemies.rs`）：第 4 幕起每一波守卫各自从第 1～3 幕怪池随机抽取，联机按波次累加分配地图实体时，因要求整组同幕而直接报错，守卫不出现、传送门不打开、无法暂退。事件房本就为三幕都预置了实体，现取消同幕限制，槽位改按「来源幕 + 怪物」分开计数；新增测试覆盖无尽第 4～12 幕各事件房三波守卫的累加分配。
- **事件守卫兜底：守卫建不起来时不再卡死房间**（`native/src/runtime.rs`）：联机下这一波守卫生成失败，或 90 秒仍未全员加载，改为本波按「无敌人」结算（各人报告就绪、房主直接结算），传送门照常打开；单人下守卫参数缺失、刷怪超时或中途丢失时，同样撤掉这一波并放行，不发胜利奖励。日志分别记 `PARTY_GUARD_FALLBACK`、`SOLO_GUARD_FALLBACK`。
- **记录并提示额外插件**（`native/src/plugins.rs`、`src/party_compat.rs`、`src/party_handshake.rs`）：启动约 20 秒后把从 `plugins` 文件夹加载的 DLL（文件名、哈希前 8 位、路径）写进日志 `PLUGINS loaded=…`；联机握手时一并报给对方，插件和本机不同时提示「队友装了插件 X」「你装了队友没有的插件 Y」。插件不参与一致性检查，不拦截组队；没有插件时消息格式不变，和旧版本互通。
- **启动器「界面渲染」说明改为推荐用法**（`launcher/ui/js/config.js`、`launcher/ui/js/launcher-en.js`）：写明推荐保持游戏内渲染，只在插帧后界面不显示 / 闪烁，或界面鼠标点不动但快捷键正常时改用独立窗口，并注明独立窗口的使用限制与 SteamOS 固定使用游戏内渲染。
- **修复多只自制骨灰召出后卡在某个姿势不动（如玛尔基特一直举着黄金锤）**（`native/src/spirits.rs`）：生成骨灰时友军模板把来源怪物的动作组偏移特效（`spEffectID0` 的 5401～5409）改回了 5400，AI 调用的招式在当前动作组里不存在。旧版生成器只修了之后新生成的骨灰，已有的 16 只仍受影响（法杖看门犬、长枪熔炉骑士、石肤黑王、守墓斗士、鳞片混种、角人祭司、流刑士兵、大型亚人、矿工、小壶、幽影平民、玛利喀斯、玛尔基特、墓地影子等）。现在游戏启动后按定义表在内存里恢复每只骨灰来源怪物的动作组，不改 `regulation.bin`。
- **捕灵壶抓到什么就给什么骨灰：新增 28 只专属骨灰**（`scene-assets/custom-spirit-definitions.tsv`、`src/rewards.rs`、`native/src/enemies.rs`、`native/src/runtime.rs`、`scene-assets/regulation.bin`、`scene-assets/spirit-art/`、`scene-assets/reward-icons/65398-65425.rgba`）：原来按模型对应，同模型或同族的怪会拿到别的角色的骨灰（如抓「恶兆王」蒙葛特得到「恶兆妖鬼」玛尔基特）。现在捕捉时按被抓怪物的原版参数行精确对应，并补齐 28 只只能捕捉获得的骨灰：蒙葛特、亚勒托、欧尼尔、艾隆梅尔、混种圣骑士、混种战士、达瑞威尔、葛孚亚、盖乌斯、梅蒂尔、翁吉、祖灵之王、石肤白王、罪人、死亡仪式鸟、黑剑眷属、腐败守墓斗士、发狂斗士、黑蟹、坠星成兽、雪原山妖、挖石山妖、龙装大树守卫、巨大神谕众使者、大型辉石矿工、连枷南瓜头士兵、腐败树灵、志留亚。参数、联机对齐、灵体外观、图标编号已在本机生成并校验；物品名与游戏菜单图标需在 Windows 上跑 `custom-spirit-patch` 与 `spirit-icon-menu`。生成器顺带改为：定义表改过名字的已有骨灰只更新内部行名、已有行不再重新套用铁球 AI 调整。
- **移除 PR #29 的运行时补丁 `native/src/skill_elements.rs`**：它在游戏读入参数后按原版比例重分配同一批武器的攻击力，现已由生成器直接产出正确数值，不再需要改内存。`SkillDamageFixAssets` 中补齐元素倍率通道的部分对这些武器已变为无效但无害，罗蕾塔的斩击全武器兜底保留。

## 2026-12-01 骨灰词条接到了别的文字上（串号）

- **问题**：骨灰词条的文本钩子只看文本编号，菜单、对话框里编号碰巧和某个骨灰物品相同的文字也被接上骨灰词条，比如商店购买确认框多出一行「激昂：……」。
- **修复**（`native/src/instance_description.rs`）：只在骨灰物品文本表里装饰（同一张表里要有这只骨灰的另一个等级），并且文字本身要是这只骨灰的：名字须以它的名字开头（简 / 繁 / 英），说明里须有召唤、骨灰之类的词。
- **奖励卡**（`src/spirit_affixes.rs`、`native/src/reward_ui.rs`）：判断是不是骨灰时只认道具类别的编号（新增 `roll_item`）。原来按裸编号判断，米凯拉骑士剑（2200000）、手杖剑（2210000）、欧赫宝剑（2220000）和三只 DLC 骨灰同号，作为奖励出现时会显示成骨灰品质并接上骨灰词条。

## 2026-11-23 弓箭流派余烬、无缝联机 Boss 血量缩放修复与奖励优化

- **修复篝火营地补瓶与强化石的 4 处缺陷，并统一 PS 5.1 / PS 7 兼容细节**（`src/lib.rs`、`native/src/flasks.rs`、`native/src/native_talk.rs`、`native/src/rooms.rs`、`native/src/runtime.rs`、`distribution/manual-network/`、`distribution/Tower-Network.ps1`、`distribution/启动崩溃诊断.cmd`、`distribution/AssetDiagnose/Diagnose-Resources.ps1`）：
  - **修复单人「坚持 30 秒」大混战只刷出 2 只精英怪、其余 6 只普通怪被拦住的问题**（`src/encounter.rs`、`native/src/runtime.rs`）：单人事件战默认受 `SOLO_CAP = 2` 限制，而 `survival_roster` 前 2 名恰好是 2 只精英怪，导致后 6 只普通怪在精英倒下前始终无法生成；现为 `Pending` 增加 `all_at_once` 开关（仅单人「坚持 30 秒」置 `true`），经 `encounter::may_spawn_group` 跳过 `SOLO_CAP` 让全部 8 只敌人同场刷新，并在倒计时结束 `retire_group` 时自动撤回尚未落地的挂起调试刷怪请求。
  - **在启动器「问题修复」页与启动崩溃诊断中加入 Windows DLL 并行加载冲突（`MaxLoaderThreads = 1`）一键修复与自动识别**（`launcher/ui/js/app.js`、`launcher/Tower.Launcher/TowerHost.cs`、`distribution/Diagnose-Startup.ps1`、`tests/startup-diagnostics.ps1`）：① 在启动器「设置 → 问题修复」新增「启动未出画面直接闪退 / 崩在 `me3_mod_host.dll`（并行加载冲突）」排障项，提供「一键关闭法环并行加载（推荐）」与「恢复默认」按钮（经 UAC 仅为 `HKLM\...\Image File Execution Options\eldenring.exe` 写入/删除 `MaxLoaderThreads = 1`，只对法环生效、不改其他程序和游戏文件）；② `Diagnose-Startup.ps1` 新增 MOD/游戏目录磁盘文件系统（exFAT/FAT32）自动检测、IFEO `MaxLoaderThreads` 状态输出，以及 `.dmp` 崩在 `me3_mod_host.dll` / `yafsml` 时的自动命中提示。
  - **修复亵渎圣剑、罗蕾塔的斩击及同源失色战技在词条换属性或跨武器挂载时 0 伤害的问题**（`scene-builder/SkillDamageFixAssets.cs`、`scene-builder/Program.cs`、`scene-assets/regulation.bin`）：① 战灰「罗蕾塔的斩击」（`Gem 11800` / `Art 118`）放开全武器挂载后，原版 `BehaviorParam_PC` 仅定义了 5 类长柄武器（`1000`/`1600`/`1700`/`1800`/`1900`）的 `judge 441..444` 而缺失 `variationId = 0` 兜底，导致装在其余 42 类武器上时无判定 0 伤害；现克隆通用 `100..110` 剑身判定点补齐 `BehaviorParam_PC` 与 `AtkParam_Pc` `300000441..300000444`。② 亵渎圣剑（`3140000` 掠夺火焰火浪 `300314902..904` 仅乘 `atkFireCorrection = 510`）、罗蕾塔的战镰（`18100000` `301810905..911` 仅乘物理/魔力）及黄金律法大剑、玛莉卡的石槌、吞世权杖、家族头连枷、罗泽司的斧、风暴鹰斧、尊腐骑士矛、死亡仪式矛、接肢飞龙、夜与火之剑、蕾拉娜的双剑等共 74 条战技攻击行，在高级词条（`affix-v2`）洗掉原元素后会乘 0 失伤；现按原版单/双元素结构补齐缺失的元素倍率通道，确保原版武器伤害 100% 不变且全部高级词条变体均可正常出伤。
  - **在 `Tower.SeamlessGate.dll` 中屏蔽无缝联机 `ersc.dll` 的外部自动查更新请求**（`seamless-gate/update_block.h`、`seamless-gate/interceptor.cpp`、`seamless-gate/CMakeLists.txt`、`seamless-gate/tests.cpp`、`seamless-gate/ersc_fixture.cpp`、`seamless-gate/hook_test.cpp`）：保持原版 `ersc.dll`（2.0.3）二进制与 SHA-256 完全不动，通过 `load_before` 先加载的 `Tower.SeamlessGate.dll` 挂钩 `WS2_32.dll` 的 `getaddrinfo`、`GetAddrInfoW`、`GetAddrInfoExW`、`gethostbyname`、`connect` 与 `WSAConnect`；仅当调用方归属 `ersc.dll`（兼容 WinLicense 动态跳板回溯）且目标非本机回环（放行 `127.0.0.0/8`、`::1`、`localhost` 以保留 `libcurl` 内部 `socketpair`）时立即以 `WSAHOST_NOT_FOUND` / `WSAECONNREFUSED` 快速返回，零等待消除国内玩家启动连 GitHub 查更新卡顿与 `UPDATE_RECOMMENDED` 弹窗，完全不影响游戏本体与 Steam P2P 联机。
  - **修复单人战斗刷怪时遇引擎浮点原点切换导致敌人（如小壶）刷飞 32 米外卡关的问题**（`src/encounter.rs`、`native/src/spawn_guard.rs`、`native/src/runtime.rs`）：龙王圆形平台（`m13_00_00_00`）的浮点原点边界（`z = 328`）恰好落在中心触发圈内；当玩家在 `CSDebugChrCreator` 异步刷怪期间跨过该边界时，引擎会将已有角色平移 `-32m` 但不平移挂起请求里的 `spawn_position`，导致新刷出的敌人落在 `+32m` 外的场地边缘（小壶视野仅 `13m` 因而始终不进战、血条空挂卡关）。现加装双层防护：① `spawn_guard` 记录每次调试刷怪请求的区块局部目标，挂起期间每帧检测浮点原点切换并实时重算 `init_data.spawn_position`（一并覆盖敌人、服务 NPC、粪金龟与木桩）；② `poll_group` 在敌人绑定后 2 秒内复核区块落点，若因同帧竞态仍偏离 `>6m` 水平或 `>4m` 垂直，立刻经 `move_native` 拉回预定刷怪点并记录 `Group enemy spawn-drift corrected` 日志。
  - **开放仪式壶与 DLC 大龟裂壶并提高初始容器至满上限**（`native/src/loadout.rs`、`scene-assets/shop-extras.txt`、`scene-builder/CatalogAssets.cs`、`native/src/native_shop.rs`、`launcher/ui/wiki/index.html`）：① 新旅程开局一次性发放龟裂壶 ×20（`9500`）、仪式壶 ×10（`9501`），开启 DLC 时另发放大龟裂壶 ×10（`2009500`）；② 商店投掷壶池新增 12 种仪式壶（红狮子火焰壶、巨人火火焰壶、古龙雷电壶、圣律壶、结冰壶、诱敌壶、引兽壶、咒血壶、学院魔力壶、腐败壶，及 DLC 红雷壶、永眠壶，基础价 500 卢恩）与 15 种 DLC 大龟裂壶（大火焰壶、大岩石壶、大雷电壶、大粪便壶、大苍蝇壶、大结冰壶、大毒壶、大油壶、大火山壶、大癫火壶、大怨魂壶、大魔力壶、大腐败壶、大燃炉壶、大红雷壶，基础价 700 卢恩），自动受 DLC 开关过滤并完整兼容「行商的无底囊」与「捕灵壶」。
  - **修正余烬「战斗法师」补正描述**（`src/embers.rs`、`native/src/runtime.rs`、`scene-builder/RecoveryText.cs`、`localization/embers-en.json`、`runtime-en.json`、`events-en.json`、`native-en.json`、`launcher/ui/wiki/index.html`）：与 `228f2bb` 的满级反算逻辑对齐，将原「获得智力或信仰 S 补正」等表述修正为「获得智力或信仰补正（普通+25／失色+10 达 S）」，并同步修正铁匠拒绝提示中的旧上限文字（8 把 → 2 把）。
  - **优化常态启动前置脚本耗时并避免重复覆写 DLL**（`distribution/Start-Tower.ps1`、`Launch-Preview.ps1`、`Launch-Seamless-Tower.ps1`、`distribution/Tower-SessionGate.ps1`、`distribution/Tower-Loader.ps1`）：① `Start-Tower.ps1` 正常启动不再先空跑一遍 `-CheckOnly` 再跑正式启动，彻底消除前置校验双跑；② `Launch-Preview.ps1` 移除每次启动对 ~95 MB `eldenring.exe` 的冗余全盘 SHA-256（保留 `FileVersion` 2.7.2.x 校验与运行时特征码校验），并将 ~1,800 个文件与图标校验改为 `List` + 单次 `Directory.GetFiles` 目录枚举 + `manifest.json` 快速提取，消除 PowerShell 5.1 下的 $O(N^2)$ 数组拼接与上千次 `Test-Path`；③ `Launch-Seamless-Tower.ps1` 复用 `Assert-TowerSessionGate` 已校验过的 `ersc.dll` 哈希避免二次读取，且对 `runtime/SeamlessCoop/` 下的 `ersc.dll`、`Tower.SeamlessGate.dll`、`crashpad/`、`locale/` 及启动配置文件改为大小/时间戳/内容变更时才写入（避免每次覆盖 DLL 触发杀软实时复扫卡注入），同时输出 `Launch timing: precheck/restore/setup` 分阶段耗时日志便于排查慢启动。
  - **大幅加速精简包从法环本体提取与本地生成资源**（`distribution/AssetRestore/OodleDcx.cs`、`Program.cs`、`IconRestore.cs`、`RestoreState.cs`、`Recipe.cs`、`distribution/slim_assets.py`、`launcher/Tower.Update.Tests/AssetPreparationTests.cs`）：① 本地 Oodle Kraken 重压由单线程 `Level 6 (Optimal2)` 切换为 `Level 2 (VeryFast)` 并动态回填标准 DCX 头（`compressedSize` 与 `level`，保留 256 KiB 独立 seek chunks），在严格通过 `DecodedHash` 校验的前提下提速约 25–40 倍（`--build-validation` 额外执行回读解压校验）；② 英文菜单贴图（`locales/en-US/menu/hi/01_common.tpf.dcx`）改为与 `Tower-Loader.ps1` 一致的按需生成，中文玩家直接跳过 340 MiB 冗余重建，英文玩家与 `--build-validation` 则复用同源解包缓冲；③ `menu/hi/01_common.tpf.dcx` 解码后的内存图集直接传递给 `IconRestore` 并采用最多 4 线程并行解码 BC7 图标，避免第 3 次读盘解压；④ 新增 `.restore-state.json` 本地校验状态缓存（向后兼容旧版 Level 6 `TargetHash` 文件，老用户更新 0 重建、后续启动毫秒级校验）。
  - **调整 Boss 强化词条预算点数与互斥分组并向后兼容冻结血条组合表**（`src/boss_affixes.rs`、`native/src/boss_affixes.rs`、`scene-assets/boss-affix-combos.txt`、`scene-builder/AffixTextFix.cs`、`launcher/ui/wiki/index.html`）：「吸血的」预算 `1 → 3`、「狂暴的」预算 `1 → 2`、「嫉妒的」预算 `2 → 1`，并将「不屈的」由续航组改归防御组（与铁壁、黄金律法、适应互斥，可与再生/吸血共存）；既有 `0..259` 条血条组合编号完全冻结不变，末尾追加 10 条新增合法组合（`260..269`）并配套 `BAR_MARKER_V6`（`9620102`）版本门控（未运行 `text-update` 前自动回退显示原名，不出现缺失文本）。
  - **恢复 Boss 强化词条「傲慢的」并将触发时间缩短为 5 秒**（`src/boss_affixes.rs`、`native/src/boss_affixes.rs`、`localization/rules-en.json`、`launcher/ui/wiki/index.html`）：从 `RETIRED` 移除 `Affix::Proud` 使其重新加入抽取池（1 点预算、第一幕起、增攻互斥组），触发延迟由 `8s` 下调至 `5s`（攻击 `+20%`，受击清除；苦难律法「词条强化」同步调整为 `4s` 触发、攻击 `+30%`），同步更新英文译文与百科页面（参数行与血条文本均已在成品中保留，无需重打 `regulation.bin`）。
  - **修复联机战斗胜利/领奖指令静默丢失导致的选奖励卡死与传送门软锁**（`src/party_game.rs`、`native/src/party.rs`）：① 客户端 `Link::accept` 收到同 `epoch` 且本机已 `bound` 的 `Order::Rewards` 时，即使此前因 Steam `ISteamNetworkingMessages` 会话静默重建漏收了 `Order::Victory`，也自动补置 `victory = true` 并照常触发复活与领奖（同时记录 `PARTY_VICTORY accepted` / `PARTY_VICTORY implied by rewards` 日志，对重复 `Victory`/`Rewards` 完全幂等）；② 房主侧新增 `1.5s` 低频自愈重发，胜利等待摸门期间持续补发 `Order::Victory`、领奖期间在仍有非房主队员未回到路线图/大赐福时持续补发 `Order::Rewards`（并对 `NetRecovery::peer_retry` 同帧去重），彻底解决存活或战死队友漏收指令引发的传送门软锁与 3 秒炸房。
  - **下调 Boss 强化词条「铁壁的」减伤数值**（`scene-builder/BossAffixAssets.cs`、`scene-assets/regulation.bin`、`src/boss_affixes.rs`、`localization/rules-en.json`、`launcher/ui/wiki/index.html`）：常规「铁壁的」减伤由 `-25%` 调整为 `-20%`（`SpEffectParam[9620010]` 全属性 `DamageCutRate = 0.8`），苦难律法「词条强化」版由 `-35%` 调整为 `-30%`（`SpEffectParam[9620011]` `= 0.7`），并同步更新词条描述、英文译文、百科文档与 `regulation.bin`。
  - **修复带词条精英怪不显示底部血条的问题**（`src/boss_affixes.rs`、`native/src/boss_bars.rs`）：开启苦难律法「精英词条」时，`elite_bar_name` 会把怪池精英的血条名称编号映射至 `98000000+`（`POOL_BAR_NAME_FIRST + combo * 256 + offset`），但 `boss_bars::ours` 漏检了该区间，导致 `boss_bars::sync` 将所有带词条怪池精英全部过滤掉（屏幕上只剩顶部 ImGui 词条横幅，不显示底部 Boss 血条）。现新增 `boss_affixes::pool_bar_name_range()` 并纳入 `boss_bars::ours` 白名单，同时补充单元测试覆盖全部词条组合。
  - **收紧篝火营地铁匠交互判定范围**（`native/src/native_talk.rs`、`scene-builder/NativeAssets.cs`）：营地铁匠（`c3451`）此前使用的 `ActionButtonParam[9500001]` 半径高达 `6.0m` 且 `allowAngle = 180°`，会直接覆盖 `5.0m` 外的综合服务 NPC 并在背对时误触发；现于运行时自动将 `9500001` 收紧至 `radius = 2.2m`、`allowAngle = 90°`（同步更新 `NativeAssets.cs`，无需重打 `regulation.bin`）。
  - **固定篝火营地木桩位置并常驻展示联机中止提示**（`native/src/dummy.rs`、`native/src/party.rs`、`native/src/lib.rs`）：① 篝火营地（`0x2d000000`）木桩改用固定区块坐标 `[-8.0, 0.15, 8.0]`（朝向入口），彻底消除进营地 1 秒内跑动/转视角导致主机木桩刷在场地中间、客机仍在侧边的位置漂移，并放宽纯不死 `SpEffect` 筛选使其命中真实参数行；② 联机因队友出错中止（`TEAMMATE_FAULT`）等致命提示改为顶部常驻显示（不再在读条期间 5.9 秒自动淡出）并明确提示「按 Home 返回大赐福」，避免主机读条落地后误以为卡进无 NPC 空房间。
  - **新增 4 个问号房随机事件（单人 + 联机全支持，无需重打地图/参数包）**（`src/new_events.rs`、`src/events.rs`、`src/embers.rs`、`src/lib.rs`、`native/src/custom_event_ui.rs`、`native/src/loadout.rs`、`native/src/enemies.rs`、`native/src/map_guards.rs`、`native/src/law.rs`、`native/src/native_talk.rs`、`native/src/rooms.rs`、`native/src/event_hosts.rs`、`native/src/debug_menu.rs`、`native/src/runtime.rs`）：① **余烬熔炉**：支持免费投入 1 枚不需要的余烬重新三选一，或支付 `2000` 卢恩灰烬拾遗（销毁旧余烬时自动清理对应叠层与战斗法师改造）；② **骨灰融合炉**：支持免费吞噬 1 只副骨灰使主骨灰直接 `+3`、支付 `1000` 卢恩双灰融魂产出新定制/高阶骨灰（继承最高强化 `+2`），单灰/空手兜底提供炉火淬炼（`1200` 卢恩 `+2`）与唤灵拾遗（`1000` 卢恩随机同级骨灰）；③ **癫火祭坛**：提供「燃尽圣杯」（永久 `-1` 圣杯上限，保底 2 瓶 → 传说词条武器 + 随机护符）、「献血成狂」（当前生命 `-80%` → 余烬三选一 + `2000` 卢恩）、「癫火烙印」（下场战斗易伤 `+35%`、胜后解除 → `3500` 卢恩 + 传说武器）及拒绝离开；④ **「坚持 30 秒」大混战**：房间内同时刷出 8 只敌人（2 精英 + 6 普怪）并顶部实时展示 30 秒倒计时与击杀数，坚持 30 秒或提前全清自动撤敌发奖（`1500 + 250×击杀` 卢恩 + 史诗/传说武器，8/8 全清必得传说武器并额外掉落护符）；同步接入调试菜单事件测试入口，`event_rules` 升至 `7` 保持旧存档完全兼容。
  - **修复篝火营地测伤假人（木桩）的 4 处缺陷**（`native/src/dummy.rs`、`native/src/runtime.rs`）：① 修正生成/重生坐标 `me` 与 `origin` 写反的问题，并在王城竞技场营地约束安全半径（`13.5m`），杜绝重生随玩家漂移或刷进墙体/场外；② 将冻结动画、无限霸体、`team_type = 6` 与禁止掉落卢恩/物品（`chr_flags1c6`）前置到锚定检查之前，并增加 1.5s 锚定兜底；③ 营地期间自动给假人实例挂纯不死 `SpEffect`（`no_dead`）并临时清零 `NpcParam::get_soul`（离场及 `Drop` 自动恢复），单次超高爆发不再把假人打死导致断连段、清异常条或刷卢恩；④ 进营地站稳 `1s` 后再发调试刷怪请求并支持最多 3 次超时重试，同时放开联机营地对星辉术士星涌（`starsurge::fight`）的本地假人触发。
  - **加固启动器系统兼容性**（`launcher/Tower.Launcher/app.manifest`、`App.config`、`Program.cs`、`MainForm.cs`、`NetworkProfile.cs`、`TowerHost.cs`、`LoggedLaunch.cs`）：① 开启 `longPathAware` 与 `.NET 4.8` 长路径开关，解决多层嵌套解压触发 260 字符 `MAX_PATH` 报错；② 将联机环境检查 `ValidateNetwork` 改为进程内 C# 校验（与 `Tower-Network.ps1` 规则完全一致），彻底消除 UI 线程同步等 `powershell.exe` 被杀软扫描卡死的问题；③ WebView2 初始化放宽异常捕获（覆盖权限/共享锁等 `COMException`/`IOException`/`UnauthorizedAccessException`）并切换独立缓存 + `--disable-gpu` 软件渲染重试，新增 `BrowserProcessExited` 自动软渲染重建与过期恢复缓存自动清理；④ `LoggedLaunch` 改为逐行严格 UTF-8 优先 + 系统 ANSI 回退解码，解决 PowerShell 5.1 早期策略报错在中文系统下乱码；⑤ 对被旧注册表改坏的 `.NET` TLS 配置补上 `SecurityProtocolType.Tls12` 兜底（正常 Win10/11 保持 `SystemDefault`）。
  - **隔离联机大赐福「恢复暂停对局」与「开始新旅程」的 4 处混乱隐患**（`src/party_game.rs`、`native/src/hub.rs`、`native/src/party.rs`、`native/src/runtime.rs`、`native/src/steam_messages.rs`）：① 全队一致暂停核对通过（`ResumeReady`）后锁定小红帽为仅允许「继续旅程」，禁止单人点「开始新旅程/固定种子开局」导致装备洗空、幕数错位或沿用旧种子；房主点新开时直接弹出说明并开放二次确认的「全队放弃暂停旅程并重开」按钮（同步归档清档并以全新种子重握）；② 移除 `mixed_hub_journeys` 静默自动触发 `ForceEnd` 清档的逻辑，改为在大赐福明确拦截并展示具体哪位队员持有/缺少暂停档（客机亦可立刻识别种子与房主大厅不一致），保护单人暂停档不被误删，同时允许房主在任意队员持暂停档（含已有客机抢先新开第 1 幕空路线图）时通过二次确认统一重开；③ 联机干净新开态禁止点击「继续旅程」，封堵未暂停本地残留 `.json` 跳过角色重置混入联机；④ 房主在大赐福持有不同种子的暂停档时，对携带旧 `.reconnect` 的客机立刻回发 `ResumeLobby` 转入大赐福协调，不再让客机干等 3 分钟超时。
  - **修复 F6 保存暂退的 3 处失灵问题**（`native/src/lib.rs`、`native/src/suspension.rs`、`native/src/spirits.rs`、`native/src/runtime.rs`、`localization/native-en.json`）：① 移除 `lib.rs` 中残留的「路线图按 F6 直接进入第一个节点」冲突逻辑，路线图按 F6 不再误进下一层顶掉暂退；② 将 `suspension::NOTICE` 正式接入全局顶部提示横幅（等待房间/领奖/分离迷雾/返回大赐福等状态常驻显示，取消与瞬时报错自动淡出，所有界面可见），并过滤文本输入焦点；③ 按 F6 时若场上有本机存活骨灰，`suspend_snapshot` 自动触发 `spirits::dismiss_local_for_suspend` 遣返本机骨灰，不再无限阻塞单人战斗/营地暂退。
  - **修复龙王平台战斗中小概率刷出原版龙王普拉顿桑克斯（`c4520`）的问题**（`native/src/enemies.rs`、`native/src/runtime.rs`）：三幕统一使用的龙王平台（`m13_00_00_00`）为了保留地面碰撞引用仍留有原版 `c4520_9000`，此前仅靠地图 `Event 0` 初始化时一次性关闭，在无缝联机状态重置、复活、客机后进或流式加载竞态时可能被引擎重新启用并在平台正中苏醒。现新增每帧运行时守卫 `enemies::suppress_stray_dragonlord`，在龙王平台（`0x0d000000`）检测到任意非爬塔槽位的 `c4520` 即刻置 `character_disabled` / `force_unloaded` / `disabled_updates` / `disabled_hit` 并清 `force_loaded`（不击杀、不触发原版掉落与卢恩，同时写 `DRAGONLORD_GUARD` 日志）。
  - **修复骨灰「山妖骑士」（及同源的「卡利亚骑士波尔斯」「山妖」）无 AI / 呆站不动的问题**（`native/src/spirits.rs`、`native/src/runtime.rs`、`scene-builder/CustomSpiritAssets.cs`）：`CustomSpiritAssets` 此前用友军模板 `121000000` 覆盖了 `spEffectID0` 与 `spEffectID29`，导致山妖骑士骨灰（`c5391`，`153918037`）与波尔斯骨灰（`c4601`，`146018069`）丢失了 `5401`（`animIdOffset = 1,000,000` 持剑动作组）与 `10144`（山妖骑士专用 AI 状态标记），且 `NpcThinkParam` 沿用了敌人非友军 `logicId = 460000`、`disableLocalSteering = 1` 与仅 `26m / ±35°` 的窄视野。现于运行时自动恢复 `5401` 与 `10144`（写入空闲 `spEffectID15`），并将山妖系列骨灰切换为原版骨灰通用 `logicId = 10000`、`disableLocalSteering = 0`、`eye_dist = 100`、`eye_angX/Y = 180`、`disableDark = 1`（同步修好 `CustomSpiritAssets.cs` 源码，无需重打 `regulation.bin` 即生效）。
  - **修复发狂南瓜头士兵（`c4340`/`c4341`）的旗子残留在场地上的问题**（`native/src/enemies.rs`、`native/src/runtime.rs`）：原版南瓜头士兵甩旗弹体（`BulletParam` `4340192`、`4340602`、`4340612`、`4340622`、`4340632`、`4341192`）落地后会经 `assetNo_Hit` 生成无敌（`hp = -1`）且存活 `300` 秒的旗帜摆件（`AssetEnvironmentGeometryParam` `300001`、`300010..300013`），塔内竞技场跨层复用不重载地图导致旗子长期滞留场地。现于运行时在内存清空这 6 条弹体的 `assetNo_Hit`（保留原有攻击伤害与动作），并将对应 5 个摆件寿命压短至 `5s` 兜底（无需重建 `regulation.bin`）。
  - **修复「鲜血骑士的破势」与「寒霜枷锁」对大多数异常来源漏检失效的问题**（`native/src/embers.rs`、`native/src/frost_shackle.rs`、`native/src/runtime.rs`）：此前 `break_on_bursts` 与 `frost_shackle` 写死了原版固有武器编号段 `6400..=6499` / `6700..=6799`，但《艾尔登法环》中异常发作时挂到敌人身上的是**实际填满异常条的那一行 `SpEffect`**——导致全部**血质变武器（`105000..105300`，3,094 行）**、全部**冷质变武器（`107500..107800`，3,094 行）**、**塔内余烬「鲜血君王的赐福」（`9670010`）/「永冻吐息」（`9670011`）/「百毒淬羽」**、血焰刀刃/蝇群/油脂/癫火祷告/DLC 永眠武器及战技等 **96% 以上的异常来源**均无法触发破势（或寒霜枷锁）；同时此前仅按 `param_id` 去重，1 秒内连续两次出血也会漏判。现改为按 `SpEffectParam` 的 `stateInfo`（`6`/`260`/`436`/`437`）与正数 `attackPower` 判定（自动覆盖全部 928 条发作特效并排除解异常苔药/毒/腐败），并结合 `removal_timer` 回跳与实例数变化识别连续发作；联机时房主亦改为先执行队友 `apply_remote` 再检测发作，消除跨帧延迟。
  - **修复灵庙（及所有动态地面/翻滚瞬间）联机选完下一层时全队炸房的问题**（`native/src/runtime.rs`、`localization/native-en.json`）：此前联机 `Order::Enter` 仅对客机进商店启用平滑等待出发，其余节点（战斗/精英/Boss/营地/事件/宝箱）和房主全部直接调 `request_travel`；而漫步灵庙属于动态实体地面，玩家站着不动时 `standing_on_solid_ground` 也会间歇变 `false`，导致一选完下一层节点立刻触发「请等待角色站稳并退出原版菜单后再出发」并被 `tick_party` 当作致命故障上报房主，3 秒后整队 `TEAMMATE_FAULT` 炸房。现将所有节点、房主与客机统一改为平滑等待出发（站稳即 0 延迟瞬发），并在 `departure_grounded` 中兼容非坠落态的动态碰撞地面（`touching_solid_ground` / `is_touching_ground` 与 1.5s 非坠落兜底）。
  - **修复骨灰连续调灵在界面消失的问题**（`native/src/spirit_tune.rs`、`native/src/native_talk.rs`、`native/src/runtime.rs`）：此前打开调灵菜单时仅保留当前持有等级的下一级，其余等级的 `reinforce_goods_id` 全被写成 `-1`，导致每点一次升级后骨灰立刻从列表消失必须退界面重开；现改为写入完整连续的 `+0..+39` 追赶与递增调灵链，并在调灵界面打开期间实时随新等级刷新其余骨灰追赶目标与 `Run::spirit_peak`，可连续用多块强化石一口气升完。
  - **空瓶（0 瓶）异步补瓶修复**：`Flasks::write` 调用 `ItemGive` 从空瓶切回满瓶时若异步慢帧未即时入包，不再立刻报错回滚为 `0` 导致被 `observe()` 吞瓶，改为进入 `PendingGrant`（最长等待 `5s`），入包后自动清理旧空瓶并恢复快捷栏/随身包包槽位。
  - **营地强化石发放超时防刷屏 & 防误扣**：`GrantStep::Failed` 置位 `allowance_failed` 仅提示一次，且补瓶仅在 `room.allowance_issued == true` 时收回营地免费强化石，不再倒扣玩家自攒的强化石。
  - **营地补瓶对话看门狗**：为小红帽 `state == 2` 增加 `2s` 自动恢复看门狗，避免上游异常中断导致营地全部 NPC 锁死。
  - **封堵单人营地 F6 暂退重复刷强化石**：`Run` 新增向后兼容的 `camp_stone_granted: Option<(u8, usize)>`，读档回到同一篝火不再重复发免费强化石。
  - **独立 A/B 切换工具升级为单入口**（`联机环境切换(A-B).cmd` + `Network-Manual.ps1`）：自动扫描 Steam 游戏目录、支持直接粘贴/拖入路径与带地址栏的新版 `OpenFileDialog`，全链路报错改为可读中文提示；同时将 `启动崩溃诊断.cmd` 统一为系统 PS 5.1 绝对路径、给 `Diagnose-Resources.ps1` 加模块存在判断并为 3 个含中文测试脚本补齐 UTF-8 BOM。

- **联机稳定性防掉线与掉线重连全面升级**（`src/party_reconnect.rs`、`native/src/steam_messages.rs`、`native/src/party.rs`、`native/src/reconnect.rs`、`native/src/suspension.rs`、`native/src/material_award.rs`、`native/src/hub.rs`、`native/src/runtime.rs`、`localization/native-en.json`）：
  - **Steam 通道防断与抗抖动**：`SteamNetworkingMessages::SendMessageToUser` 补齐 `AutoRestartBrokenSession`（`8 | 1 | 32`）自动重连断裂会话；`receive()` 改为有界循环抽干（单帧最多 8×32=256 条消息）防止高强度战斗包堆积；房主侧 `last_seen` 断线宽限由 `2s` 放宽至 `8s`，避免切图卡顿或中继切换引发误判。
  - **软恢复与单人故障隔离**：客机发送瞬时失败不再一错即停队，改为节流重开通道（每 `2s` 一次）并在 `20s` 宽限内软恢复（顶部横幅提示「联机通道波动，正在自动重建连接并恢复同步……」），任一房主回包或发送成功立即清零恢复；房主广播遇单人失败不再中断循环，对该队员独立排队重试关键同步指令并按 `2s` 节流重开通道，若持续不可达超过 `15s`（或汇报超时 `120s`）仅将该队员暂时移出当前同步屏障（保留在 `reconnect.known` 中随时可重连），不再连坐炸掉其余健康队友。
  - **无锁定重连与战斗中队列保活**：同一合法原队员带着新 `nonce` 重试重连时直接替换旧请求，彻底消除「已有重连请求正在确认」的 180 秒死锁；新增 `Message::Queued` 心跳回执，房主打长 Boss 战期间每收到客机重连请求即刷新活跃计时并回执保活，彻底解除 3 分钟硬踢（仅在彻底失联 `45s` 后自动清理），并在房主与客机顶部明确提示合流状态；重连加载时自动将上次闪退遗留的 `party-award` 事务文件归档至 `party-award.interrupted-N`（保留证据、不重复补发），不再永久卡死自动重连。
  - **防房主闪退全队自动检查点**：联机每结算回到路线图（`Phase::Map`）时，房主与客机静默写入独立的 `session.autosave` 检查点（与手动 `F6` 的 `session.paused` 隔离，不影响客机热重连，结算/新局自动清理）；房主闪退重启并在大赐福重开房间后，客机凭旧重连凭据接入时自动收到 `Message::ResumeLobby` 并转入大赐福一致恢复握手，全队可直接从上一已完成节点继续旅程。

- **放宽同版本 `2.7.2.x` 可执行文件校验（兼容日区 / 小修订 `2.7.2.1`）**（`native/src/lib.rs`、`native/src/items.rs`、`native/src/damage.rs`、`native/src/landing_probe.rs`、`native/src/native_shop.rs`、`Launch-Preview.ps1`、`distribution/Launch-Tower.ps1`、`Check-Environment.ps1`）：
  - `SupportedVersion` 不再写死 `LANG_ID_EN + "2.7.2.0"`，改为放行 1.17.2 同系列 `2.7.2.*`（同时支持国际版 `LANG_ID_EN` 与日区版 `LANG_ID_JP`，如 `2.7.2.1`），仍严格拦截 `2.7.1.x` / `2.7.3.x` 等跨版本文件。
  - `items::checked_function` 保留原 RVA 零开销快路径，并在 `2.7.2.1` 发生偏移漂移时对 `≥ 12` 字节特征码在 PE `.text` 段做**严格唯一匹配**回退与缓存（并记录 `RVA_RELOCATED` 日志）；`damage.rs`、`landing_probe.rs`、`native_shop.rs` 的函数内子偏移改为经 `checked_relative` 跟随函数入口偏移同步校验，绝不盲跳。
  - 同步放宽 `Launch-Preview.ps1` 与 `distribution/Launch-Tower.ps1` 的版本号检查为 `2.7.2.*`（不再因非 2.7.2.0 单一 SHA-256 硬拦截 `2.7.2.1`）。

- **新增启动崩溃自动诊断与发射前预检**（`distribution/Tower-Loader.ps1`、`distribution/Diagnose-Startup.ps1`、`distribution/启动崩溃诊断.cmd`、`Launch-Preview.ps1`、`tests/startup-diagnostics.ps1`）：
  - **每次启动自动写入预检日志**（`Tower-Loader.ps1`）：启动 ME3 / YAFSML 前自动向启动器 `stdout.log` 记录游戏目录残留/高危代理 DLL（`dinput8.dll`、`dxgi.dll`、`xaudio2_9.dll` 等）、`AppCompatFlags\Layers` 与 `IFEO` 兼容/防护策略、`sd/` 音频目录状态、管理员权限及常见音效增强/覆盖层/反作弊进程；同时补齐 `Launch-Preview.ps1` 清空 `__COMPAT_LAYER` 与 YAFSML 显式设置 `GameDir` 工作目录。
  - **一键「启动崩溃诊断」工具**（`distribution/启动崩溃诊断.cmd` + `Diagnose-Startup.ps1`）：只读采集游戏目录全部 DLL 与数字签名、注册表兼容/IFEO 项、声卡设备、后台注入进程、ME3/YAFSML/启动器最近日志，并内置轻量 C# Minidump（`MDMP`）解析器直接从最新 `.dmp` 提取异常码、崩溃模块偏移（如 `eldenring.exe+0x1EBCEF9`）与全部非系统第三方加载模块，支持可选的「裸跑 `eldenring.exe` 12 秒二分对照测试」（自动清理临时 `steam_appid.txt`），汇总输出 `startup-diagnostic.txt` 并在顶部高亮疑似原因。

- **隐藏游戏顶部方向指南针并重做顶部提示栏与右上角双计时器 UI**（`scene-builder/native_compass_hide.py`、`scene-assets/menu/01_000_fe.gfx`、`native/src/lib.rs`、`native/src/run_clock.rs`、`localization/ui-en.json`）：
  - **隐藏顶部指南针**：在 HUD 的 `PlayerHUD.PersonalCompass`（`_01_000_FE_fla.Compass_Ani_151`）中保留原生 Scaleform 实例结构不删节点，于构造、关键帧与 `ENTER_FRAME` 持续将自身及子剪辑设为 `visible = false` / `alpha = 0`，避免切图或开关菜单后重新出现，同时完整保留 Boss 词条与队友称号流光效果。
  - **顶部提示栏与战斗信息重做**：修复原战斗顶部 HUD 被 `self.visible` 误遮挡的问题；Boss 词条加配两侧渐隐暗金衬带，Boss 护盾预警与苦难律法限时/超时倒计时改为暗金/赤红脉冲胶囊（粗黑体等宽数字）；顶部状态提示（传送、传送门就绪、捕捉成功、余烬叠层、联机等待等）升级为居中渐隐暗金横幅（按分辨率自适应缩放、自动换行、常规提示 5.9 秒平滑淡出、传送/传送门/等待提示常驻，并自动排在战斗词条下方不重叠）。
  - **右上角双计时器重做与修复**：修复此前 `run_clock::draw` 被误放进 `map_preview` 分支导致局内常驻不显示的问题；改为暗金黑曜石卡片面板（左对齐宋体标签 + 右对齐粗黑体等宽数字、细金边框与左侧强调竖条、战斗中「本场用时」带呼吸金点高亮、「上场用时」转暗灰区分，打开路线图时自动左移避让右侧边栏，并遵守原生 HUD 隐藏状态）。

- **新增无尽模式**（`src/lib.rs`、`src/scaling.rs`、`src/contracts.rs`、`src/themes.rs`、`src/journal.rs`、`src/score.rs`、`src/party_game.rs`、`src/party_reconnect.rs`、`src/merchant.rs`、`src/physick_supply.rs`、`native/src/enemies.rs`、`native/src/scaling.rs`、`native/src/law_ui.rs`、`native/src/hub.rs`、`native/src/run_screen.rs`、`native/src/runtime.rs`、`native/src/map_ui.rs`、`native/src/build_panel.rs`、`scene-builder/TowerScalingAssets.cs`、`scene-assets/regulation.bin`）：
  - **解锁条件**：在旅程档案中完成一次苦难律法 **`≥ 280` 分**的非调试登顶后解锁；开局苦难律法界面顶栏新增「无尽模式」开关（支持鼠标点击或 `Tab` / 手柄 `RB` 切换），联机时由房主经 `Order::Law` 同步全队。
  - **无限攀登与 1–3 幕随机出怪**：开启无尽模式后，击败第 3 幕及之后每幕的 Boss 均可照常领取 Boss 奖励并推进至下一幕（上限第 250 幕）；第 4 幕起普通战、精英战、Boss 战与事件守卫均按种子确定性地从第 1～3 幕敌人池抽取（含联机预置槽位与第 3 幕双王共命兼容），幕间主题同样跨 1～3 幕随机抽取，契约在誓约抽满后安全跳过。
  - **持续数值成长**：第 4 幕起，被抽到的第 1、2 幕敌人自动将档位效果提升至第 3 幕基准（弱怪 `9641120` / 精英 `9641140` / Boss `9641160`），并额外叠加动态写入的 `SpEffectParam[9640020]` 无尽幕数倍率（第 4 幕起每多 1 幕，生命 **`×1.30`**、攻击 **`×1.15`** 复利递增，叠乘在每幕 11 档层内成长之上；商店铃珠猎人同步生效）。
  - **界面与结算**：路线图侧栏显示「第 N 幕 · 无尽」，构筑面板实时展示当前无尽幕数倍率，结算与旅程档案按实际无尽幕数统计层数与 Boss 数。

- **2、3 幕玩家生存体验调优**（`scene-builder/TowerScalingAssets.cs`、`AdvancedAffixAssets.cs`、`BossAffixAssets.cs`、`src/boss_affixes.rs`、`scene-assets/regulation.bin`、`scene-assets/affix-v2-details.tsv`、`localization/`、`launcher/ui/wiki/index.html`）：
  - **压平 2、3 幕敌人攻击曲线（血量不变）**：将 `TowerScalingAssets` 档位攻击系数改为分幕平滑递增——第 1 幕维持 `0.80×`、第 2 幕降至 `0.70×`（幕初 `1.28×/1.60×/1.73×`，幕末 `1.49×/1.86×/2.01×`）、第 3 幕降至 `0.62×`（幕初 `2.01×/2.19×/2.26×`，幕末 `2.34×/2.55×/2.63×`）。
  - **缓解 v2 防具极端零减伤短板**：`物理` / `魔法` 防具的弱项减伤倍率由 `0×` 提升至 `0.45×`，`锈蚀` 防具全减伤倍率由 `0.55×` 提升至 `0.70×`（`艾尔登` 维持 `1.2×`），同步更新 `regulation.bin` 全部 11,648 件 v2 防具、`affix-v2-details.tsv`、中英词条与图鉴（`caption-top-patch` 同步刷新原生防具说明）。
  - **下调高攻击 Boss 词条幅度**：「狂暴的」攻击加成由 `+30%`（强化 `+35%`）降至 **`+20%`**（强化 **`+25%`**），「嫉妒的」攻击加成由 `+30%`（强化 `+45%`）降至 **`+20%`**（强化 **`+30%`**），同步更新 `SpEffectParam`、局内词条描述、英文翻译与离线图鉴。

- **修复 v2 词条近战武器面板爆炸问题**（`scene-builder/AdvancedAffixAssets.cs`、`scene-builder/AffixQualityAssets.cs`、`scene-assets/regulation.bin`、`scene-assets/affix-v2-details.tsv`）：
  - **按原武器实际生效补正计算预算（不再把 5 维补正简单相加灌入单属性）**：对非施法触媒武器改用原武器各伤害类型基础攻击加权的真实有效补正 `EffectiveScalingBudget`（修复多属性混伤武器与冷气/魔力/神圣等质变行把原本分散给不同伤害通道的补正全部浓缩进 1 个属性并全伤害通吃导致的 2～3 倍面板膨胀），同时为单属性补正设原版满级有效上限 `210`（触媒类法杖/圣印记保持原法术补正预算不变）。
  - **移除元素伤害模式的额外 `×1.1` 基础攻击补偿**：因 v2 词条武器的补正属性已覆盖全伤害类型，不再给非物理模式额外叠加 `1.1×` 基础攻击；同步刷新 `regulation.bin` 全部词条武器行与 `affix-v2-details.tsv` 的基础攻击力显示。

- **词条装备与词条护符原生说明改为「词条置顶 + 背景按行截取」**（`scene-builder/AffixTextFix.cs`、`AffixAssets.cs`、`AdvancedAffixAssets.cs`、`TalismanPassiveAssets.cs`、`EquipmentStyleAssets.cs`、`WeaponTraitAssets.cs`、`Program.cs`、`localization/assemble_fmg.py`）：
  - 此前原生道具说明仅对武器（`WeaponCaption`，7 行）做了背景截取，防具（`ProtectorCaption`）与词条护符（`AccessoryCaption`）未截断且词条放在最下方，导致 2,204 件词条防具与 29 件词条护符在商店/背包面板底部被截断。
  - 现统一将彩色词条块（补正组合 / 防具类型与定位 / 词条效果）置顶显示，原版背景故事放在下方并按原生说明框行数上限截取（武器 `7` 行、防具 `12` 行、词条护符 `12` 行，英文按 72 列折行），新增 `caption-top-patch` 补丁命令可一键无损迁移 `zhocn` / `zhotw` / `engus` 三语言 `item_dlc02.msgbnd.dcx`（Windows 端需配合 `oo2core_6_win64.dll` 执行）。

- **余烬职业池与品质调整**（`src/embers.rs`、`native/src/embers.rs`、`scene-builder/EmberAssets.cs`、`scene-assets/regulation.bin`、`launcher/ui/wiki/index.html`）：
  - **坩埚骑士的铁壁、处刑之链**品质由史诗提升为**传说（金色）**（传说总数 13 → 15）。
  - **战技的精粹**调整为**战技伤害 +20%**（`SpEffectParam[9670022]`）、**战技专注消耗 -15%**（`SpEffectParam[9670023]`）与**战技精力消耗 -15%**（运行时在战技释放窗口按余数累计退还），并改为**通用**；**癫火狂热、殉道者的苦修**同步改为**通用**（通用池 16 → 18）。
  - **荆棘之躯、红狮子的不退**设为**守誓骑士 / 狂战士**专属；**处刑之链**扩展至**守誓骑士 / 狂战士 / 影刃**三职业共有。
  - **仿身泪滴的替身**分担比例由 30% 提升至 **50%**，并修复原先仅靠受伤后回血导致易被秒杀、直观体感像未生效的问题：新增 `SpEffectParam[9670051]`（全属性 `DamageCutRate = 0.50`），只要本机有生命 `> 1` 的存活召唤物在场即实时挂在玩家身上，先真正减伤 50% 再将等量伤害扣到召唤物身上（多召唤物自动顺延分担，每只最低留 1 血）。
  - **孤王的契约**调整为单组本机召唤物伤害 **+30%**、减伤 **20%**（`SpEffectParam[9670050]` 同步更新）、每秒回复 **2%** 最大生命；**噬魂者**改为每 **1 魂即 1 层、每层攻击 +0.6%**（旧存档魂点无缝等价）；**战斗法师**单局免费转 S 补正上限调整为 **2 把**（旧存档兼容保留），并修复 S 补正写入过高的问题——不再把 `180.0` 直接写入 +0 基础补正，而是按该武器原版满级（普通 `+25` / 失色 `+10`）对应的 `ReinforceParamWeapon` 补正倍率反算 +0 基础值（`185.0 / max_rate`），使满级时精准落在标准 S 补正（185）并与全游戏武器共享正常强化成长曲线；并统一精简捕灵壶、双生的灵唤铃、卡利亚剑阵、战斗法师、百毒淬羽、鲜血骑士的破势、处刑之链、坩埚骑士的铁壁、寒霜枷锁、噬魂者、处刑者的血宴等卡片说明。
  - **行商的无底囊 (`990027`)、战技的精粹 (`990028`)** 徽记替换为 `gpt-image-2` 正式版并同步离线图鉴。

- **取消武器掉落的职业 70% 倾斜池**（`src/rewards.rs`、`src/elite.rs`、`src/weapon_training.rs`）：普通战奖励、Boss 首格传说武器与兵器研习加权均不再按职业擅长武器类型做 70%/30% 倾斜——未开偏好时全武器池均等随机，开启局外「兵器研习」后直接以均匀基础权重乘以研习倍率（最高 20×）抽取；法师 50% 出法术/祷告与召唤师每页必出骨灰保持不变。

- **局外兵器研习（武器偏好）满级权重由 5× 提高至 20×**（`src/weapon_training.rs`、`tests/weapon_training.rs`、`launcher/ui/wiki/index.html`）：权重公式由 `100 + 80 × 等级`（LV1–5：`1.8× / 2.6× / 3.4× / 4.2× / 5.0×`）上调为 `100 + 380 × 等级`（LV1–5：`4.8× / 8.6× / 12.4× / 16.2× / 20.0×`），局内兵器研习界面动态读取新倍率，仍只影响武器类型相对出率、不提高金紫品质。

- **余烬「寒霜枷锁」减速幅度上调为 50%**（`native/src/frost_shackle.rs`、`src/embers.rs`、`localization/embers-en.json`、`launcher/ui/wiki/index.html`）：敌人触发冻伤后 10 秒内的行动速度倍率由 `0.7`（`-30%`）调整为 `0.5`（`-50%`），减攻 `-20%` 与刷新机制保持不变。

- **新增影刃专属弓弩余烬「狩猎印记」（史诗）与「百毒淬羽」（史诗）**：
  - **狩猎印记**（索引 `44` / 显示物品 `9900044` / 徽记 `990044.rgba`）：使用小弓、长弓、大弓、弩或弩炮命中同一目标累计 `4` 次后标记为「猎物」，房主施加 `SpEffectParam[9670047]`（持续 `12` 秒，全属性受到伤害 `+30%`，联机队友同样受益）；击杀被标记目标时为本机玩家回复 `15%` 最大生命与 `20%` 最大专注；支持联机 `Strike::Mark` 同步。
  - **百毒淬羽**（索引 `45` / 显示物品 `9900045` / 徽记 `990045.rgba`）：弓弩命中时随机附加 `40` 点中毒（`9670012`，复制中毒油脂 `3176`）、猩红腐败（`9670013`，复制腐败油脂 `3311`）、出血（`9670010`）或冻伤（`9670011`）积累（单目标内置冷却 `0.8` 秒，支持联机 `Strike::Venom` 同步）；同时动态统计目标当前存在的不同异常种类（中毒、猩红腐败、冻伤，以及 10 秒内触发的出血/睡眠/发狂），通过两行轮换的箭矢专属增伤 `SpEffectParam[9670048/9670049]`（复制箭矢护符 `321300` 保留 `magicSubCategoryChange1=100`，不影响近战与法术）提供每类 `+15%` 弓弩伤害（最多 4 类 `+60%`）。
  - 同步补充 `scene-builder/BowEmberAssets.cs`、`scene-assets/regulation.bin`、160×160 奖励徽记 `990044/990045.rgba`、中/英文本与启动器离线图鉴（原生拾取弹窗标题 `item_dlc02.msgbnd.dcx` 需在 Windows 端补跑 `bow-ember-patch` 写入）。
- **背包没有法杖或圣印记时不再刷出「记忆扩容」奖励**（`src/rewards.rs`、`src/lib.rs`）：普通战奖励生成「记忆扩容」（`Reward::MemorySlot`）前核验本场胜利快照 `casting_tools`，仅在背包持有法杖或圣印记时才刷出；旧版未过滤的待领奖存档读取时自动迁移。
- **修复无缝联机下 Boss 与 Boss 衍生精英完全吃不到多人血量/伤害/韧性缩放（始终 1.0× 单人血量）的问题**：
  - **数据层**（`scene-builder/BossCoopScalingAssets.cs` 与 `scene-assets/regulation.bin`）：将 `MultiPlayCorrectionParam` 全部 33 个 Boss 行（`300`、`400`、`203000..498000`、`10000300`、`10000400`）的 `bOverrideSpEffect` 统一改为 `1`，让引擎在爬塔联机直接启用角色时自动触发 `ersc.dll` 的 Boss 缩放（此前 `0`/`2` 依赖原版 EMEVD 雾门/血条指令，而爬塔由内存直接绑定血条，导致 `ersc.dll` 从未给 Boss 挂缩放）；同时将「癫火之王」米德拉（`950000304/950000305`）的 `multiPlayCorrectionParamId` 由普通怪档 `10000200` 统一为 Boss 档 `10000300`。
  - **运行时兜底**（`native/src/scaling.rs`、`native/src/runtime.rs`）：联机房主与客机在战斗刷出敌人时核验 Boss 档位敌人是否已挂上无缝缩放效果（`2147200000..2147204000` / `7800..=7882`），若缺失则按人数补挂 `ersc.dll` 注册的对应 Boss 缩放效果（`2147202000+` / `2147203000+`，`spCategory=140` 互斥不叠加），确保单人不变、2~8 人无缝联机下所有 Boss 正常按 `ersc_settings.ini` 缩放且房主与客机最大生命严格同步。

## 2026-11-22 联机与骨灰修复

- **新增星辉术士 / 祷誓者专属余烬「重咏之威」（史诗）**：
  - 施放魔法或祷告时，按法术/祷告基础专注消耗每 `1` 点提供 `+1.5%` 法术与祷告伤害（最高计 `100` 点即 `+150%`；例如 48 专注的猩红艾奥尼亚/米凯拉的光 `+72%`，62 专注的龙王凋亡 `+93%`），且与省蓝效果（祷誓者被动、辉石的余韵）完全兼容不衰减。
  - 通过两行轮换的法术/祷告专属效果 `SpEffectParam[9670045/9670046]`（复制 `330010` 保持 `wepParamChange=3` 不影响近战武器，同时开启 `magParamChange=1` 与 `miracleParamChange=1`）实时改写倍率，施法时短暂锁存 2.5 秒避免切法术丢在飞弹体加成；同步写入 `regulation.bin` 及显示物品 `9900043`（复用 `65023` 原生图标），补充专属徽记 `990043.rgba`、中/英文本与启动器离线图鉴。
- **余烬「灵唤铃的号令」重做为「孤王的契约」**：
  - 保留原有编号与史诗品质（旧存档兼容），效果由单纯常驻 `+20%` 增伤 / `-20%` 减伤重做为：**当场上仅有 1 组本机召唤物时，召唤物伤害 `+35%`、受到的伤害 `-25%`（`SpEffectParam[9670050]` 同步更新写入 `regulation.bin`），且每秒回复 `2%` 最大生命**；使用「双生的灵唤铃」召出第 2 组本机召唤物时立即摘除增益与回血，待其余组阵亡回落至 1 组时自动重新生效。同步更新中/英文本与启动器离线图鉴。
- **新增星辉术士专属余烬「卡利亚剑阵」（史诗）**：
  - 普攻命中敌人时回复 `5%` 最大专注（至少 `4` 点），并有 `30%` 概率召唤原版「卡利亚圆阵」（9 把魔力辉剑自动索敌追击），剑阵内置冷却 `12` 秒。
  - 通过 `SpEffectParam[9670044]` → `BehaviorParam_PC[9670044]` → `Bullet[10430100]` 原生触发（不依赖事先施法或手持法杖，单人/联机均可用），同步写入 [regulation.bin](scene-assets/regulation.bin) 及拾取显示行 `9900042`（复用 `65040` 原生图标），补充专属 160×160 奖励徽记 `990042.rgba`、中/英文本与启动器离线图鉴（原生拾取弹窗标题 `item_dlc02.msgbnd.dcx` 需在 Windows 端补跑 `phalanx-patch` 写入）。
- **修复骨灰缺少白色半透明灵体特效**（`scene-builder/SpiritVisualAssets.cs` 与 `scene-assets/regulation.bin`）：
  - 原先 `SpiritVisualAssets` 使用了超出原版 `1..999` 编号段的 7 位 `PhantomParam` 编号 `9681000`，且 `alpha=0.85`、`diffMulColorA=0.9` 偏实心。现改用未占用的三位编号 **`205`** 并移除旧 `9681000` 行，将 `VFX[57000]`、全部 98 个自制骨灰 `phantomShaderId` 以及 4 个继承视觉覆盖效果统一指向 `205`，调校为明显的白色半透明灵体参数（`alpha=0.55`、`diffMulColorA=0.55`、冰白边缘 `235/245/255`、`glowScale=1.8`），原版与自制骨灰通用。
- **自制骨灰联机防闪退加固（两层防护 + 同场软上限）**：
  - **数据层深度对齐**（`scene-builder/SpiritNetAssets.cs` 与 `scene-assets/regulation.bin`）：除原有的 5 项联机字段外，把全部 98 个自制骨灰的 `NpcParam`（`isSoulGetByBoss`、`disableRespawn`、`sleepCollectorItemLotId_map`、`nameId`）与 `NpcThinkParam`（`backToHomeStuckAct`、`enableNaviFlg_Ladder`、`BackHome_LookTargetTime`、`BackHome_LookTargetDist`、`nonBattleActLife`）全部对齐到原版友军模板 `121000000`，消除 Boss 魂结算、卡死强制回出生点（`backToHomeStuckAct=1`）、爬梯导航、掉落表等从敌人表继承来的隐患。
  - **运行时离场与切图防撞车**（`native/src/spirits/dismissal.rs`、`native/src/spirits.rs`、`native/src/runtime.rs`）：
    - 收紧卡死骨灰强制清理超时：`dismissal.rs` 兜底窗口由原来的 `5s + delay`（约 8 秒）收紧到 `1.5s + min(delay, 1.5s)`（最长 3 秒，与 1.5 秒淡出衔接），减少切图/领奖时僵死自制骨灰滞留时间。
    - 切图/暂退前主动清场与日志取证：传送战斗房、服务房、试炼、暂退回大赐福及传送门结算前调用 `spirits::prepare_warp` / `spirits::log_remaining`，记录场上残留的本机与远程骨灰，关闭召唤点 hook 并立即走原生按主清理 `0x4bba80`；暂退快照在仍有本机召唤组滞留时等待清理完成。
    - `summon_buddy_chr_set` 同场软上限：使用「双生的灵唤铃」多召时，联机限制在 `min(capacity - 4, 8)`，单人限制在 `min(capacity - 2, 24)`，给引擎和队友预留槽位余量，触达上限时给出提示，待部分召唤物阵亡或离场后自动恢复继续召唤。
- **双生的灵唤铃修复并重做（重新启用）**：
  - 取消退役状态，效果重做为**每场战斗可召唤任意数量骨灰同时在场**，胜利时对各组分别判断存活并返还骨灰（实际并发上限受游戏 `summon_buddy_chr_set` 实体槽位限制）。
  - 修复 `Spirits::poll` 在 `SUMMONED_FLAG` 为真时提前返回导致 `BOUND` 被 `begin_frame` 清零、`replacement_clear` 误放行旧组清除的问题，并在 `request` 阶段同步清掉 `player_has_alive_summon`，移除只能多召一次的 `SECOND_ACCEPTED` / `twin_reopened` 限制。
  - 修复 `spirits::refund::pump` 一次提交超过 2 种返还骨灰时触发 `items::give` 2 条上限报错的问题，改为按每批 2 种分批发放并各自记录确认目标。
  - 同步更新中/英余烬文本与启动器离线图鉴（原生拾取弹窗文本 `item_dlc02.msgbnd.dcx` 需在 Windows 端重新打包）。
- **余烬「灵魂收容」改为仅本机召唤物击杀叠层**：玩家本人击杀不再叠层；优先按敌人 `last_hit_by` 判定是否为本机召唤物，若为空则按最近弹体归属（召唤物 / 玩家 / 队友）和最近距离兜底。同步更新中/英文本与启动器离线图鉴。
- **余烬「米凯拉之刃」吸血 8% → 6%**：调整 `src/embers.rs` 的 `LIFESTEAL_PERCENT`（游戏内余烬卡片、英文/繁体模板与启动器离线图鉴同步更新；原生背包里的余烬关键道具说明需在 Windows 端重建文本包同步）。

- **余烬与 Boss 荆棘只认本机召唤物**：`spirits::local_handles` / `local_living_handles` 按 `owner` 与 `!is_remote` 过滤 `SummonBuddyManager.groups`，替换 `embers.rs` 与 `boss_affixes.rs` 里遍历 `summon_buddy_chr_set` 的全部逻辑。队友的远程召唤物不再误触发本机的灵魂共鸣、灵魂收容、灵骸迸裂、击杀/命中归属或 Boss 荆棘反伤；仿身泪滴的替身、灵唤铃的号令、众灵的盛宴只作用在本机召唤物上，号令与盛宴同时覆盖全部在场的本机召唤物。
- **修复骨灰返还后永久卡住暂退保存**：`refund::pump` 确认全部返还到账后清空 `state.ash_refunds`（之前只清了 `ash_guard`，导致单人暂退与联机全队暂退持续报“等待当前交易、领奖或传送完成”）。暂退回大赐福时同步清理骨灰返还状态。
- **补齐联机客机铃珠猎人与联机粪金龟的骨灰返还**：客机在 `sync_merchant_reward` 收到 `phase == 3` 结算时调用 `keep_summoned_ash` 并请求召唤物离场；`tick_party_scarabs` 结算时同样调用 `keep_summoned_ash` 并请求离场；`ash_fighting` 纳入 `EventSync::scarabs_active()`，铃珠猎人击败后的 8 秒尸体停留期不再拖延返还。
- **修复双生的灵唤铃、召唤师再召唤与连战骨灰追踪边界**：
  - 开战前已召唤第一只骨灰时，`SpiritTwin` 不再要求 `SUMMONED_FLAG` 为 `true` 才重开召唤点。
  - 召唤师「群灵」在本机召唤物全部阵亡且 `RESUMMON_ARMED` 时，同步在 `clear_frame` 与 `request` 清掉残留的 `player_has_alive_summon`，避免被原版或联机残留状态拒绝再召唤。
  - 被拒召唤的骨灰退还（`TWIN_REFUND`）改走 `spirits::refund::refund_rejected`，按账本实时库存与已接受使用次数核算，支持战中捕灵壶/商店新拿到的骨灰，也避免 2 份同种骨灰未扣减时多退，并防止退回的骨灰被账本误计为新获得。
  - 上一场已冻结的返还（`ash_guard.is_some()`）在非传送、角色存活时继续推进发放，不再被快速进入下一场的 `ash_fighting` 卡死并阻塞新一场的骨灰追踪。
- **铃珠猎人与粪金龟狩猎开放召唤点**：`summon_scope` 扩展覆盖单人/联机商店铃珠猎人与单人/联机粪金龟狩猎（仍遵守苦难律法「孤狼」）。

## 2026-11-19 舞会：上手更容易

- 普通难度每句拉长到 8 拍（122 BPM 约 4 秒一句，句数减半）；困难保持原来的 4 拍一句。
- 整体降难度：箭头普通 2 → 4 个、困难 4 → 7 个（原来 3 → 6、5 → 9）；判定窗口放宽（完美 ±80 ms、很好 ±150 ms、不错 ±220 ms、勉强 ±300 ms，原来 60 / 110 / 170 / 240）；按错方向键只闪红、这一下不算，已经按对的保留（原来清空重来）；评级线降低（S 85%、A 70%、B 45%，原来 90 / 75 / 50）。
- 箭头一出现就能按，不用等这一句的第一拍（以前提前按会被吞掉，看起来像按键没反应）。
- 名牌下面一直有一行大字提示当前该做什么：「① 依次按方向键：↓ ↑ ↓」（只列还没按的）→「② 箭头按完了！等星星走到爱心，再按 空格」→「② 现在按 空格！」，下面一行写键盘 / 手柄按键。
- 反馈加强：
  - 不加音效（用户不需要），只做画面反馈；跳舞期间也不再播放结算与关闭的界面音效。
  - 画面：玻璃条随拍子发光，轨道走过的部分与刻度点亮，爱心随拍跳动（箭头按完后放大并加一圈呼吸光）；按对的箭头弹跳并放出光圈，按错整排抖动；判定时爱心处炸开光环与星星 / 爱心粒子（越好越大越多），完美时屏幕四边泛粉光，失误时玻璃条抖一下、判定字下坠；每连 5 句中间弹「N COMBO!」；分数滚动上涨、跳动并飘出「+N」。
  - 结算卡片改成粉白圆角卡片 + 金边 + 蕾丝名牌，评级盖章砸下，分数从 0 滚上去，各评价用判定字贴图；「确定」按钮改成粉色胶囊白字。
- 修复：结算卡片「确定」按钮的字叠了一圈深色描边，在金色底上糊成一团。
- 日志记录第一次按方向键的时间与整首按了几次方向键（`DANCE first arrow`、`arrows_pressed=`），方便判断按键是否传进了界面。

## 2026-11-19 舞会小游戏（第一步：能玩的核心）

- 新的节奏小游戏「舞会」（暂名，免费参加），玩法参考经典节奏舞蹈：每一句给一串方向键，按对后在这一句最后一拍（判定点）按空格；按时机评完美 / 很好 / 不错 / 勉强 / 失误，不错以上接连击（每连一句 +2%，最多 +50%），按总分评 S / A / B / C。方向键按错清空这一句，可以重来；太早按空格不算。
- 规则在 `src/dance.rs`（谱面、判定、计分、评级，8 个测试）；舞曲表 `scene-assets/dance-songs.tsv`。每小节一句，保证判定点前至少 1 秒按箭头。
- 画面 `native/src/dance_ui.rs`：顶部舞曲、分数、连击与进度，下方节拍轨道（完美 / 很好窗口高亮、判定点光圈随拍子呼吸）与这一句的箭头，判定弹字，预备段倒数与操作说明，结束后结算卡片。时间以 `sfx::Music`（新增，waveOutGetPosition 读实际播放位置）为准。
- 两首舞曲由用户提供，节拍用 `scene-builder/dance_beats/` 分析：舞曲一 122.00 BPM，截取 62–131 秒（避开 160–205 秒的切分段）；舞曲二截取 134–193 秒，按 87.26 BPM 计（测出的 174.52 是倍速，判定点会落在反拍上）；均从重拍开始、开头 2 小节预备。**音频版权属于原作者：`scene-assets/dance/*.wav` 已加入 .gitignore，不进仓库、不能随公开版本发布。**
- 改成跳舞机的样子：角色在场上真的跳。每句判定后挑一个原版手势动画当舞步（`scene-assets/dance-moves.tsv`，动画编号取自 GestureParam.msgAnimId = 80000 + 手势编号×10）：完美 / 很好做华丽动作（华丽旋转、欢喜跳跃、得意洋洋、打响指……，连击越高越偏向最花的几个），不错做轻快动作，勉强 / 失误做失望；曲终按评级收尾（S 黄金律法全身祷告）。界面把动画编号交给游戏线程，写进 `CSChrEventModule.request_animation_id`（下一帧强制播放），不需要地图事件脚本。
- 界面缩成脚下一条半透明发光条（上面节拍光标与金圈判定区，下面这一句的箭头）+ 顶部舞曲名牌与右上分数，不再压暗画面；跳舞时暂停背景音乐。
- 界面改成粉色梦幻风（用户选定）：GPT Image 生成玻璃条、蕾丝名牌、亮 / 暗宝石箭头、爱心判定点、星星光标与五个判定字贴图（`scene-assets/dance-art/*.rgba`，`native/src/dance_art.rs` 加载；箭头四个方向由同一张旋转得到）。轨道改成玫粉粗线加白晕，没按的箭头压暗，判定字贴图弹在玻璃条上方并带「N COMBO」。贴图缺失时退回纯图形绘制。不再用「癫火」主题，名牌暂写「舞会」，名字待定。
- 发布打包排除 `scene-assets/dance/*.wav`（`resource_filter.include_scene_asset`），即使打包机上放着用户自备的舞曲也不会进公开包。
- 目前只能从调试菜单「界面预览」试跳（不发奖励）。下一步：接进问号房（舞者 NPC、按评级发奖励、对话文字）。

## 2026-11-19 联机选召唤师时给出警告

- 召唤物在联机里容易引发同步问题和闪退（如领奖励时的远程骨灰复制体问题）。选择职业界面里，联机状态下选定「召唤师」后，确认栏上方出现深红色警告横幅：「联机警告：召唤师在联机中容易触发 bug 导致闪退，请慎重选择，并提前告诉队友。」单人不显示，仍可照常选择。
- 运行时每帧把「是否在联机房间 / 已组队」写进 `runtime::IN_PARTY`，界面线程读取。队员之间不同步职业，所以警告只显示给选召唤师的本人。

## 2026-11-19 不拿砥石刀也能质变

- 原因：质变解锁是存在存档里的事件标记（原版事件 1450 在获得砥石刀时设置），而每局开始会清空背包（砥石刀也一起清掉）。`whetblades::sync_owned` 只会给身上有的砥石刀补标记、从不清除，所以角色只要某一局拿到过砥石刀，之后每局都能随意质变。
- 改为双向同步：身上有哪把砥石刀就开它对应的质变，没有的关掉（铁制、灼热、神圣、辉石、漆黑五把，标记与原版事件 1450 一致）。打开换战灰／质变界面前照旧同步，每局开始清空背包后也同步一次。
- 已有的「随意质变」角色在下一局开始或打开换战灰界面时恢复正常；已经质变过的武器不受影响。

## 2026-11-19 篝火营地 NPC 的说法改清楚

- 营地的真实规则是：进营地送一块强化石，「用它强化一次（武器 / 护符 / 调灵）」和「补一次瓶」二选一，补瓶会收回这块石头；升级、换战灰、记忆法术、加点等不限次数。原来的「此处篝火只能选择一项服务」「篝火服务已经用完」让人以为升级也算次数，也没说补瓶和强化互斥。
- 对话菜单（`RecoveryText.CampEntries`，覆盖 NativeAssets 里的旧文字）：
  - 补给 → 「补瓶：红瓶 +2、蓝瓶 +1」等，写明是加次数；「强化武器 / 升阶护符（消耗 1 块强化石）」「提升等级（消耗卢恩）」「调灵：用强化石提升骨灰等级」。
  - 「圣杯瓶状态」→「查看圣杯瓶」，「雾门内的敌人」→「查看即将挑战的敌人」。
  - 「结束本局」→「放弃本局（结算并返回大赐福）」，确认框写明会立即结算、联机全队结束。
  - 补瓶完成 / 不能再补瓶 / 补瓶失败三种结果分开说明，并提示其他服务照常可用。
- 新增两条提示：没有强化石（9500185，原来和"补瓶失败"共用一句「请检查瓶数、武器及背包」）；余烬「帐篷」免费补瓶（9500186，原来会弹出"服务已用完"那句，和实际相反）。
- 铁匠菜单去掉「免费更换战灰／质变」，这项只留在梅琳娜（综合服务）那里，避免两个 NPC 功能重复；铁匠只剩强化武器、升阶护符（战斗法师选项编号不变）。
- 营地顶部的状态提示同步改写。英文词条已补。对话文字在游戏文本包里，需要在 Windows 上重跑 `recovery-text` 生成 `menu_dlc02.msgbnd.dcx`（以及英文文本流程）才会生效。

## 2026-11-19 联机握手失败的提示改成大白话

- 原来的提示面向开发者（「爬塔握手未完成」「尚未收到握手消息」「关键资源不一致：本机 <16 位哈希>」），玩家看不懂也不知道怎么办。现在每条都写「发生了什么 + 该怎么做」：
  - 房主等人：列出「还没有回应」与「正在确认」的队友，并给出三项自查（用爬塔启动器进游戏、版本和房主一样、已回到大赐福）。
  - 队员等房主：说明通常几秒完成，超过半分钟再按三步排查。
  - 版本 / 无缝联机 / 场景资源不一致：告诉玩家去启动器更新或「校验并修复文件」；识别码只保留前 4 位，方便互相核对。
  - 联机设置不一致：写出是哪一项、双方的值（开关显示为开 / 关），提示在启动器联机设置里改成一样。
  - 本机场地文件缺失、身上还有没打完的旅程、暂停旅程未退出旧房间、断线重连需要重新组队、队友游戏出错等也一并改写。
- 提示里的 Steam ID 在显示前换成角色名（「名字」），读不到名字的显示为「玩家（尾号 1234）」（`runtime::player_names`；为此在 vendor 的 `PlayerGameData` 加了 `character_name()`）。
- 判断「断线重连 / 队友出错」改用常量 `party_handshake::RECONNECTED`、`party::TEAMMATE_FAULT`，不再比对中文原文；相关测试同步更新。英文界面下这些动态提示仍显示中文（原来也是）。

## 2026-11-19 联机失败提示与试炼完成界面换新

- 原来「暂时无法开始联机旅程」和史东薇尔突围 / 魔法师塔隐形桥等试炼完成后的「男生女生向前冲 · 挑战完成」共用一个朴素的 ImGui 窗口（宋体、分隔线、默认按钮）。
- 新增 `native/src/notice_ui.rs`，两者改用与苦难律法、选择职业一致的卡片：压暗原画背景与漂移细斜纹、金边暗色面板、左侧强调竖条与圆形徽记（失败红色感叹号、成功金色菱形纹章）、英文小标签 + 大标题 + 装饰线、琥珀色实心按钮（带手柄/键盘提示、右下切角）；入场淡入上浮。
  - 失败：原因放在带红边的嵌入框里，按原文换行，下方小字提示日志位置；确认 / 返回键都能关闭。
  - 试炼完成：标题直接写路线名（如「史东薇尔突围 · 挑战完成」），获得的护符赐福逐行滑入，左侧图标、右侧名称与效果；没有新增时给出说明。
- `run_screen::trial_rewards` 多传路线名；调试菜单新增「界面预览」页，可直接打开两种界面看效果。英文词条已补，字形都在现有字表里。需要在游戏里看一眼实际效果。
## 2026-11-19 同场地换层重置补全（测试）

- 修复免读条换层停留在旧奖励门位置：按实际地图出生区域坐标，用原生同地图位移返回入口，等待站稳及旧门清理确认后才进入下一场准备。
- 奖励门收到显式换层请求后移除门框和传送光效，并重新等待下一次胜利；领取奖励后的门仍保留到换层。
- 显示返回出生点、清门、进场与倒计时提示；重置超时退回完整加载。事件幂等、序列化、无关事件保持及换层状态测试通过，实机待验证。

## 2026-11-19 连续战斗复用已加载场景（测试）

- 同一旅程、同一幕连续进入相同战斗场地时，在角色与全队均在场内站稳、上一战已结束且没有召唤物／弹体残留的条件下，保留当前场景而不请求地图加载。
- 撤下上一场敌人、关闭旧奖励门，沿用入场倒计时和全员准备屏障；龙王场地仍需进入中心圈。中途发生传送时恢复正常入场流程。
- 死亡重试、重连、首次入场、换场地、服务房间及无法确认清场状态的情况保留加载；条件与入场时序测试通过，连续实战及双客户端联机待验证。

## 2026-11-19 移除界面总开关

- 移除 Insert“显示／隐藏爬塔界面”功能及启动器设置，旧 key.overlay 配置自动忽略；地图继续使用 F3，奖励、事件界面按游戏流程显示。

## 2026-11-19 握手提示显示 Steam 昵称

- 游戏内联机握手等待及失败窗口中的队员、房主改为显示当前会话缓存的 Steam 昵称；读取不到时显示“昵称暂不可用”。仅修改显示文本，保留协议身份和诊断日志中的 SteamID。

## 2026-11-19 召唤师复活时返还存活骨灰（测试）

- 玩家死亡时冻结已追踪骨灰的存活记录，避免原生死亡清理把仍存活的召唤物当成阵亡；已经战死的骨灰不返还。
- 确认玩家恢复存活且旅程仍在继续后发放，允许在仍进行的战斗中完成这次返还；死亡与胜利共用一次性返还账本，防止重复领取。
- 死亡清理、同帧骨灰死亡、非召唤师与重复结算测试通过，实际复活及联机表现待实测。

## 2026-11-19 自制骨灰退场淡出（测试）

- 自制骨灰收到原生退场标记、尚未播放原生退场动画时，通过游戏基础透明度渐变补充最多 1.5 秒的淡出，短退场计时同步缩短，不修改原生移除时机或返还判定。
- 本地与远端显示各自依据原生退场标记处理；已有透明度渐变、死亡与原版骨灰不额外处理，取消退场时恢复本补丁持有的显示状态。
- 新增淡出完成、取消、原生动画与既有渐变保护测试；增加开始与实际透明度归零日志，视觉效果与联机表现待实机验证。

## 2026-11-19 手柄奖励确认与高亮一致

- 修复三选一中高亮第二张、按手柄确认却领取第一张的问题：奖励与誓约页面关闭 ImGui 内置导航，统一使用已有的卡片选择状态，避免确认键同时激活另一套焦点。
- 帧级回归测试覆盖默认选择、向右切换、向左循环和确认；保留鼠标卡片点击、详情及领取流程。

## 2026-11-19 自制骨灰退场超时兜底

- 保留战后返还与原版退场请求；本机召唤组全部已请求退场，等待原版延迟再加 5 秒仍未消失时，走游戏原有的按召唤者清理路径。
- 不直接释放角色对象，不清理仍在使用或属于远端的组；新召唤请求、组成员变化或退场取消会重置等待，每个退场组仅尝试一次。
- 计时、混合组、新召唤和双灵／返还相关测试通过；联机与实际退场效果仍需实机验证。

## 2026-11-19 Boss 骨灰测试资源补齐

- 测试资源统一为 98 种自制骨灰，覆盖 +0～+39 的参数、召唤引用与 98 格图集；简体、繁体、英文各补齐 11760 条名称和说明。
- 合入最新友军联机参数与出生布局修正；本机一次读档返回大赐福成功，调试发放新增 Boss 骨灰成功。
- 仍观察到贝勒骨灰穿地，本项只解决资源缺失，不代表所有 Boss 骨灰实战行为已通过验证。

## 2026-11-19 自制骨灰出生布局检查与修正

- 按骨灰对地图／角色碰撞半径的较大值计算召唤位置，保证与玩家中心至少保留半径加 0.75 的距离，同组成员间至少保留直径加 0.5 的距离。
- 覆盖全部自制骨灰及 +0～+39，已有间距合格的编组不动，仅改出生横纵偏移；不改数量、等级、血量、AI 或敌人参数。
- 构建流程加入出生布局修正与独立校验，调试日志扩展至所有自制骨灰。此项解决静态出生重叠风险，不代表所有场地的穿地、AI 和误伤均已实测通过。

## 2026-11-19 联机领奖励闪退：自制骨灰改用原版骨灰的联机设定

- 反馈：联机进传送门、奖励界面出现后约 2 秒闪退，eldenring.exe+0x4b93e2 读空指针（无缝联机线程遍历角色时某个对象的模块为空），崩时队友在场的是自制骨灰「剑狮」；同局胜利时没人倒地、没有双灵。
- 对比全部原版骨灰：原版 106 种的多人修正（-1）、算 PvP 伤害（1）、房主同步（0）、npcType（0）完全一致；98 种自制骨灰沿用了敌人的值（多人修正 100–400 / 10000100–10000300、不算 PvP、13 种房主同步、14 种 npcType=1），45 种还带着金眼掉落几率 5261/5262、约 40 种带爬塔敌人强度档 9641xxx。
- 新增 `SpiritNetAssets`（`spirit-net-patch` / `spirit-net-verify`，Linux 可跑，也接在 `custom-spirit-patch` 后面）：把这些字段统一成原版友军模板 NpcParam 121000000（含 networkWarpDist 72），删掉金眼几率与敌人强度档；模型自己的动作效果不动。regulation.bin 已重新生成，net/visual 两个 verify 通过。
- 是否根治需要联机实测（带自制骨灰打完一场进传送门领奖励）。顺带：骨灰不再吃敌人的强度档倍率，强度只由骨灰自己的等级效果决定。

## 2026-11-18 个别电脑上启动器拉起游戏即崩（hooking system allocator）

- 现象：点「开始游戏 / 加入」约 1–2 秒后 eldenring.exe 0xC0000005，ME3 停在挂钩系统内存分配器，爬塔与无缝 DLL 都还没加载。对方实测：同一条 me3 命令加 `--disable-arxan true`、在带控制台的进程里运行才稳定。
- `Tower-Loader.ps1`：ME3 加上 `--disable-arxan true`（与测试入口 `Launch-Tower.ps1` 一致，`ERDTREE_TOWER_LOADER_STABILITY=0` 可关）；改用 `Start-Process -WindowStyle Hidden` 启动，让 me3 有自己的控制台，不再继承启动器无窗口、重定向输出的 PowerShell。启动日志多记一行 `ME3 arguments:`。
- `Launch-Seamless-Tower.ps1`：启动加载器前清掉继承的 `__COMPAT_LAYER`（退出后恢复），并在启动日志记一行兼容层 / 输出是否重定向 / 大小写重复的环境变量名（只记名字）。
- 待对方电脑实测；脚本改动发版时需要重新签名。

## 2026-11-19 银色巨球骨灰测试修复

- 大型银色泪滴骨灰改为单只召唤，出生横向偏移从三只紧密编组改为 4.5，移除全部 40 级对应的额外召唤条目。
- 仅该骨灰启用角色避让、关闭随从旁观行为，保留原铁球攻击动作与友军阵营；同步单只召唤说明。
- 生成独立参数测试补丁；误伤、穿地与实战攻击仍需实机复测，不作为已验证的完整修复发布。

## 2026-11-18 满月余烬平衡

- 蕾娜拉的满月增伤由 50% 调整为 30%，专注不低于 70% 的触发条件不变，同步效果参数与描述。

## 2026-11-18 启动器地图卡档恢复

- 问题修复页增加「修复地图卡档」：退出游戏后选择角色记录，先备份，再将地图阶段转为原有的暂存格式；下次单独读档返回大赐福后继续原旅程。
- 原旅程记录不改写，游戏侧完整校验后才载入；正在运行、角色重置、待发联机奖励和已有暂存均会阻止覆盖，备份内提供撤销说明。
- 本功能针对选路状态卡住，不承诺修复资源缺失、读条卡死或游戏进程无响应。

## 2026-11-18 F3 爬塔地图开关

- F3 开关爬塔地图，支持在启动器改键；选路阶段可收起再打开。
- 战斗与房间内提供只读路线预览，不提交选路或传送，也不暂停战斗；读条和角色未就绪时不打开。

## 2026-11-18 骨灰固定追平进度等级

- 新生成的奖励与商店骨灰固定取当前进度允许的最高等级，不再随机降级；召唤师保底同样遵守此规则。
- 已拥有该等级的骨灰不会再用低等级版本补发，已有骨灰不直接改写。

## 2026-11-18 恢复 YAFSML 加载器选择

- 启动器恢复 ME3 / YAFSML 选择，保存所选加载器并在重启后保留，不再强制切回 ME3。
- 专属联机入口允许 YAFSML，保留组件哈希校验，以及联机适配组件、无缝、爬塔的同步加载顺序。

## 2026-11-18 本地资源生成并发与报错提示

- 已有资源生成任务占用锁时，后来的资源工具等待并显示进度，完成后重新校验；只对文件锁冲突等待，缺失文件、权限、补丁校验等真实错误仍直接报告。
- 启动器在资源准备中阻止重复启动；统一启动入口增加跨进程互斥，避免多个窗口同时启动同一整合包。
- 本地资源失败时优先显示生成工具的具体原因，不再只显示笼统的英文失败消息。独占句柄随退出释放，残留锁文件不会阻止下次启动。

## 2026-11-18 普通与失色武器统一 3:1 换算

- 失色 +1 按普通 +3 记录等价进度，强化、奖励与商店追平、誓约装备及重练炉共用换算；普通 +6 后强化失色两次，对应普通 +12。
- 普通 +99、失色 +39 上限不变，骨灰沿用原有进度单位和 +39 上限；已有物品等级不直接改写，持有失色武器时会按新比例更新历史进度。

## 2026-11-18 新余烬原生图标语言资源补齐

- 修复英文菜单覆盖资源仍使用旧版 36 格余烬图集的问题，补齐寒霜枷锁、帐篷、捕灵壶、魔力辉剑、由心及物的原生拾取图标。
- 高清、低清菜单同步使用完整余烬图集，保留其他英文贴图和布局；余烬资源生成流程同步更新现有语言覆盖资源，避免只更新通用菜单。

## 2026-11-18 精英房随从遵守精英成双

- 修复精英房的普通强怪随从绕过「精英成双」出场限制：默认等前一只死亡后再出，I 级等前一只半血后再出，II 级同时出场，保留后续出场等待时间。
- 单人、联机房主及客机使用相同规则；普通战斗房分波和 Boss 房编组不变。

## 2026-11-18 商店投掷壶与苔药调整

- 新生成的商店仍随机出售两种不同投掷壶，每种库存由 3 个提高到 10 个，基础单价不变。
- 苔药只保留中毒与腐败，每种仍为 10 个；其他五种从新货单移除，旧货单下架，保留原栏位和购买记录。已保存商店的壶库存不自动补货。

## 2026-11-18 连击触发护符按品质抽取

- 连击触发护符先按旅程进度和来源保底确定品质，再从该品质实际存在、符合去重规则的护符中抽取。只有传说版本的种类不再把普通、稀有或史诗抽签抬成传说。
- 对应品质全部已拥有时，返回原有品质护符分支；允许重复的来源仍可抽取。保留原有触发护符分支比例。
- 增加旅程各阶段的品质分布、来源保底、同品质耗尽与允许重复的回归测试。

## 2026-11-16 荷莱·露共享技能特效

- 荷莱·露的动作依赖葛孚雷 c4720 的共享特效包。将当前公共资源缺少的 23 个原版 FXR、对应清单及地裂模型补入公共特效包，供其在爬塔场地单独出场时使用。
- 保留原有特效字节和编号，校验新增资源依赖；不调整动作、伤害与 Boss 强度。踩地和砸地视觉仍需实机确认。

## 2026-11-16 恢复奖励门上升动画

- 奖励门恢复从地下升起的 24 段动画；保留实体门框、中间传送光效以及龙王场地中心校正，底部光符文保持移除。
- 重载与中断时隐藏全部动画帧，保留原胜利条件和传送门交互事件。

## 2026-11-16 商店铃珠猎人动态难度

- 铃珠猎人改用当前幕的 Boss 强度档位，再按商店所在层数应用普通战斗同款生命／攻击成长。旧版平坦强度存档仍遵循其层数成长开关。
- 单人、联机房主和客机均在开战前应用对应效果，每次生成只处理一次；替换原固定区域强度，避免重复叠加。出现概率和奖励不变。
- 自动联机协议 100，手动协议 69，队友需一起更新。

## 2026-11-16 首波出招保护

- 首波敌人生成绑定后，先等待 1 秒再出招；同批敌人分别从自身绑定时计时。后续波次的等待和出招保护时长保持不变，单人和联机房主共用同一逻辑。
- 联机协议更新为 99／手动协议 68。

## 2026-11-16 读条插画与玩法提示

- 保留原有三张读条插画，加入四张用户提供的插画，共七张轮播；连续读条随机起始图避免重复，保留原生进度条和退出时序。
- 读条提示从 12 条扩展到 42 条，中英文同步。新增捕灵壶、参与击杀、施法增伤、事件房赐福、召唤与补给等提示，修正誓约代价说明。
- 图片、Tip 图集和轮播帧数支持扩展；每屏一条 Tip，每段 240 帧，原生加载完成时正常退出。

## 2026-11-16 通用余烬增伤覆盖法术与祷告

- 修复噬魂者、屠神者、圣杯余响、蕾娜拉的满月、以血还血、灵唤师的共鸣和癫火狂热漏算魔法／祷告增伤：补齐 48 行效果的施法适用标志，原伤害倍率不变。
- 处刑之链、战技的精粹继续仅增强各自指定攻击。`ember-spell-patch` 仅改两个适用标志，并逐字段校验其余参数；完整 `ember-patch` 同步生成正确标志。
- 需要更新 regulation.bin；联机协议 98／手动协议 67，队友需同步更新 DLL 与参数。

## 2026-11-16 联机噬魂者参与击杀

- 噬魂者记录本机玩家及召唤物对每只敌人的伤害贡献，造成过正伤害后，队友击杀也能获得该敌人的魂值；不受命中积累门槛限制，同一条生命只结算一次。
- 屠神者维持精英／Boss 房胜利一层，不要求补刀；参与击杀不额外叠加。其他击杀触发效果维持原规则。
- 自动联机协议 97、手动联机协议 66，队友需一起更新。

## 2026-11-16 事件爆炸死亡与徘徊赐福

- 修复单人三重宝匣爆炸致死时跳过徘徊赐福、直接结算的问题。有赐福时消耗一次并返回原事件房；已触发事件不能重复选择或领奖。无赐福时正常结算，联机爆炸仍至少保留 1 点生命。

## 2026-11-16 移除迅猛词条

- 停用迅猛律法，Boss 与精英不再获得迅猛；旧存档保留的律法位也不再强制加入该词条。
- 保留词条、律法及血条组合编号，避免旧存档和名称错位。自动联机协议升至 96，手动联机协议升至 65，队友需使用同版。

## 2026-11-16 誓约移除负面效果

- 新旧规则、所有等级的誓约只保留增益，已有角色上的旧代价效果会在同步时清理。轻羽的轻负重条件、血契的低血量条件不变。
- 选择卡、构筑面板和图鉴不再显示代价；深化仍赠送圣杯滴露。中英文说明同步调整。
- 处刑之誓取消了用于抵消旧全伤害折扣的倍率补偿，实际致命伤害收益保持原值。更新需同时包含 DLL 与 regulation.bin；下面历史记录中的誓约代价已不再生效。

按日期倒序，新的写在最上面。2026-11-16 之前这些内容放在 README.md 里；更早的条目用一级标题、版本号或日期写在标题后面，格式没有统一，保留原样。

## 2026-11-18 全部自制骨灰的专属图标

- 98 种自制骨灰（第一批 12 种、按怪池补的 44 种、只能捕捉的 42 种 Boss 骨灰）原来都借用相近原版骨灰的图标，现在各有一张：仿原版骨灰图标的半透明灵体形象。gpt-image-2 生成 3×3 图集：`scene-assets/spirit-art/ash-1…7.png`（前 56 种）与 `bossash-1…5.png`（Boss 骨灰），提示词在生成目录的 prompts.json。
- `scene-builder/spirit_art.py` 切成 `reward-icons/65300–65397.rgba`：编号 = 65300 + 定义表行号，与游戏菜单图标编号一致；同时改写 `reward-details.tsv` 的图标列。切图时把形象周围透明度 ≤40 的雾清成完全透明，并去掉不连着主体的小碎块（相邻格子的形象伸过边界留下的）。有一张图集生成时带了白底，已重新生成。
- 新增 scene-builder 模式（照护符重绘图标的做法）：
  - `spirit-icon-patch`：把 98 种骨灰 +0～+39 共 3920 行物品的 `iconId` 改成各自的图标，其他参数逐字节不变；已在 Linux 上跑过并替换 `regulation.bin`。
  - `spirit-icon-menu`：在菜单贴图 `menu/hi|low/01_common` 追加图集 `SB_Icon_TowerSpirits`，背包、快捷栏里才看得到新图标。**需要 Oodle，要在 Windows 上带游戏目录跑**；在这之前游戏里这些骨灰的图标会是空的，发布前务必跑完。
- 奖励卡、调试菜单「新骨灰测试」直接读 `reward-icons`，现在就显示新图标。

## 2026-11-18 捕灵壶：同模型变体给对的骨灰，Boss 池全部补上骨灰

- 检查了所有会出场的怪：普通怪池、精英全部能捕到对应骨灰（火焰战车除外）。Boss 池原来 164 行里只有 97 行给骨灰，并且同一模型的变体会给错：法杖型归树看门犬给的是持剑看门犬，长枪熔炉骑士给的是剑盾熔炉骑士。
- 现在捕捉时同时带上敌人在名单里的位置，按它的 AI 参数段（编号去掉后三位）挑同模型里对应的那种骨灰（`rewards::spirit_for_enemy`）：法杖型看门犬 → 法杖看门犬、长枪熔炉骑士（含志留亚）→ 长枪熔炉骑士。
- Boss 池里属于已有骨灰同类的变体补上对照（`VARIANT_SPIRITS`）：凯丹佣兵 → 凯丹佣兵的骨灰，连枷南瓜头士兵 → 发狂南瓜头士兵，黑蟹 → 巨蟹，巨大神谕众使者 → 大神谕众使者，大型辉石矿工 → 矿工，雪原山妖、挖石山妖 → 山妖，龙装大树守卫 → 大树守卫。
- Boss 池剩下的也补齐了，现在 Boss 池每一种怪捕到都有骨灰（测试逐行检查）：
  - 同类变体再加 3 个：骷髅 → 骸骨民兵，调香师托莉夏 → 原版「调香师托莉夏」，米兰达之花（小花）→ 小米兰达。
  - 新做 42 种 Boss 骨灰（编号 326000–367000，自制骨灰共 98 种）：蕾娜菈、玛利喀斯、玛莲妮亚、玛尔基特（蒙葛特同模型）、拉达冈、老将尼奥、黑夜骑兵、罗蕾塔、神皮贵族、墓地影子、病花米兰达、死龙弗尔桑克斯、蚯蚓脸、卡利亚骑士波尔斯、艾斯缇、卢恩熊、腐烂树灵、龙人士兵、魔像守卫、坠星兽物、接肢贵族后裔、葛孚雷、荷莱·露、碎星拉塔恩、接肢葛瑞克（葛孚亚同模型）、鲜血君王蒙格、黄金树的化身、腐败化身、熔岩土龙、大土龙席欧朵利克、提比亚的唤声船、死之鸟、萨米尔的古英雄，以及 DLC 的黄金河马、融泥骑士、罗米娜、米德拉、狂龙贝勒、梅瑟莫、神兽舞狮、约定之王拉塔恩、蕾拉娜（这 9 种没有 DLC 时不给）。全部传说品质，剧情 Boss 生命 1200、其余 1000，复制 Boss 池里的原版参数与 AI，图标借相近的原版骨灰。
  - 这 42 种**只能用捕灵壶抓到**：定义表第 10 列加了 `capture` 标记（`rewards::capture_only`），不进战斗奖励、宝箱与商店，原有骨灰的出现概率不变，所以旧存档的奖励页也不受影响。调试菜单「新骨灰测试」照常能领。
  - 定义表的标记列改为逗号分隔（`dlc`、`capture`），`rewards::CUSTOM_SPIRITS` 改为结构体。参数与三张奖励表已在 Linux 上生成；物品名文本与地图模型检查同样要在 Windows 上带游戏目录重跑 `custom-spirit-patch`。
  - 待实测：大型 Boss（死龙、土龙、狂龙、黄金河马、碎星拉塔恩等）当骨灰召唤时可能卡地形或 AI 不跟随，需要逐个试；有问题的可以撤掉或换成别的捕捉奖励。
- 与同日远端的骨灰平衡（多只召唤、品质调整、银色灵体外观、螯虾地图模型）合并：
  - 定义表第 11 列（一次召唤几只）对 42 种 Boss 骨灰一律为 1；`SpiritBalanceAssets` 跳过带 `capture` 的行，`custom-spirit-patch` 不再只在正好 56 种时调用平衡/外观/模型补丁。
  - `SpiritVisualAssets` 对全部 98 种生效：Boss 骨灰继承的、自带幻影着色的效果按编号自动换成银色版本（原有 9681000/9681001 不变），已在 Linux 上重新生成并通过 verify。
  - 捕到波尔斯给他自己的骨灰（339000，只能捕捉），不再给山妖骨灰。
  - Windows 上仍需重跑：`custom-spirit-patch`（物品文本、地图检查，会接着跑平衡/外观/模型补丁）与 `spirit-icon-menu`。

## 2026-11-17 捕灵壶说明缩到 4 行

- 原来 5 行、最长一行 20 字，是所有余烬里最长的。改为：「投掷壶命中残血敌人可捕捉 / 30% 生命时 20%，10% 以下必定 / 视为击杀，并获得其骨灰 / Boss 也能捕捉」，数值仍取自常量，规则不变；英文同步。

## 2026-11-17 Boss 词条「荆棘的」：上限改回 100，远程反伤减半

- 一次反弹的上限从 200 改回 100（同一帧打出的伤害合算一次，仍不会致死；`boss_affixes::THORN_CAP`）。
- 远程打的伤害反弹减半：Boss 掉血时，最近 0.7 秒内有自己（或自己召唤物）的弹体落在它 10 米内，就按远程算，反弹量乘 0.5（`THORN_RANGED_PERCENT`）。法术、祷告、弓弩、投掷物，以及会发弹体的战技都算远程；近战照旧按 10%（强化 12%）反弹。
- 词条说明、英文与百科同步修改。测试：近战、远程的反弹量与上限。

## 2026-11-17 启动器右栏：加爱发电链接，按钮下加小字

- 右侧栏在 B 站后面新增「爱发电」按钮（心形里一道闪电的图标），点击用浏览器打开 https://ifdian.net/a/tamikip ，悬停提示「爱发电 · 支持作者」。
- 每个按钮下面加一行小字（QQ群、B站、爱发电、主页、大厅、百科、修复、更新、日志；`config.js` 里 `social` 各项的 `short` 字段），悬停时变金色；完整说明仍在悬停提示里。项与项的间距收紧，九个按钮的整列高度与原来八个相当，不碰到右下角的开始按钮。

## 2026-11-17 修正：死亡复活后蓝瓶变成红瓶

- 原因：存档里只记了圣杯瓶总数（`Run::flasks`），没有记红蓝各几瓶。死亡后重试本层、读档重新绑定角色、律法同步、调试跳转时，`Flasks::restore` 按总数恢复，先把红瓶填满、剩下才给蓝瓶，例如 2 红 3 蓝复活后变成 5 红 0 蓝。
- 存档新增 `Run::flask_blue`（总数里有几瓶蓝瓶），进战斗时的检查点也记一份（`CombatCheckpoint::blue`）。运行时每帧按背包把总数和蓝瓶数一起写回（`Flasks::stamp`）；恢复时按记录分回红蓝，某一色超出容量时多出的给另一色（`flasks::split_total`）。
- 旧存档没有这条记录，第一次恢复仍按先红后蓝；之后每帧都会写上，不再出现。没用到时不写这个字段，旧存档不变。瓶数变少（律法改上限、暂退）时蓝瓶数一起压到总数以内。
- 测试：读档、重试本层后按进场时的红蓝恢复；蓝瓶数超过总数的存档被拒绝；分配规则（容量溢出、旧存档）。

## 2026-11-16 新余烬徽记：寒霜枷锁、帐篷、捕灵壶、魔力辉剑、由心及物

- 四枚新余烬原来借用别的余烬的徽记，现在各有自己的：帐篷（篝火旁的帐篷与圣杯瓶）、捕灵壶（吸进兽魂的投掷壶）、魔力辉剑（掌心上方的辉石剑）、由心及物（晶石之心流向心脏）。gpt-image-2 一次生成 2×2 图集（`scene-assets/ember-art/emblems-late.png`，提示词见同目录 `generation.txt`），`scene-builder/ember_art.py` 切成 `reward-icons/990038–990041.rgba`；图集登记时可以指定起始编号，原有 36 张重新切出来逐字节不变。
- 奖励卡、构筑面板等用新函数 `Ember::emblem_index`（这五枚用自己的编号）。游戏原生的拾取提示仍按 `icon_index` 借用原来的图标：那套图标在菜单贴图里，要在 Windows 上扩充 `EmberPickupAssets` 的图集后才能换。
- 寒霜枷锁也补了自己的徽记（冰霜包裹的镣铐锁住兽爪，`emblems-frostshackle.png` → `reward-icons/990037.rgba`），原来借永冻吐息的。

## 2026-11-16 新余烬：由心及物

传说余烬「由心及物」（通用）：最大生命增加，增加量是最大专注的 3 倍（`embers::MIND_HP_TIMES`）。例如最大专注 100，最大生命 +300。

- 游戏的特效只能按倍率改最大生命，没有加固定值的字段。做法与「战斗法师」相同：两行特效 9670042 / 9670043 轮换，运行时按「不算这枚余烬的最大生命」与当前最大专注算出倍率（`embers::mind_hp_rate`，取到千分之一），写进没挂着的那一行再换上（`native/src/embers.rs` 的 `mind_hp_slot`）。
- 加点、换装备让专注或生命上限变了会自动跟上。为防止游戏还没按新倍率更新最大生命就重算、在两个倍率之间来回换：每次换行后等 1 秒再判断，倍率变化不到 1% 不换。与屠神者、血宴等其他加最大生命的效果相乘时，按它们生效后的生命算。日志 `TOWER_EMBER mind base_hp=… max_fp=… rate=…`。
- 资源：新增 `mind-patch`：特效 9670042、9670043（玩家增益的中性模板，常驻，倍率 1.0、由运行时改写），以及拾取提示的显示物品 9900041（复制「亚兹勒的冥想」的显示行，图标沿用它）；已在 Linux 上替换 `regulation.bin`。**物品名文本要在 Windows 上带游戏目录跑一次 `mind-patch`**。`EmberPickupAssets` 余烬数改为 41。
- 余烬枚举新增变体，联机协议沿用今天的 94 / 64。通用余烬 15 → 16 枚，传说余烬 11 → 12 枚。
- 测试：倍率换算（1000 生命 + 100 专注 → 1.3 倍）。**待实测**：最大生命是否按预期增加，倍率是否稳定不来回跳。

## 2026-11-16 新余烬：魔力辉剑（星辉术士专属）

史诗余烬「魔力辉剑」（星辉术士专属）：魔法命中敌人时，从玩家头顶射出一把辉剑追击那只敌人，每次施法最多一把。

- **辉剑**：直接发原版「魔法辉剑」（MagicParam 4390）的飞行段弹体 10439003（攻击参数 43900、初速 13、带追踪），生成数据里写魔法编号 4390，目标设为被打中的敌人，起点在玩家头顶 2.2 米。
- **认施法**：「星流引导」已经挂着游戏的弹体生成函数（`star_stream`），这里只读不改：本机玩家发出、魔法编号在奖励目录里是「魔法」（不是祷告；含带词条的法术变体）的弹体记为一次施法，150 ms 内的多发（辉剑圆阵、岩石球这类）算同一次。每次施法最多换一把辉剑，4 秒内没打中就作废。
- **认命中**：敌人掉血，且最近 0.7 秒内有自己的弹体落在它 6 米内（沿用联机命中归属的那套弹体记录），再用掉一次施法。辉剑本身直接调用原函数生成、不经过挂钩，不会算成施法，所以不会连锁。
- **生成**：以这次施法的生成数据为模板（其余字段沿用游戏的值），只改弹体、魔法编号、目标、朝向与位置（`native/src/glintblade.rs`）。联机时辉剑是本机玩家的真实弹体，伤害按游戏自己的联机同步结算。日志 `TOWER_EMBER glintblade spawned` / `glintblade: 原因`。
- 资源：新增 `glintblade-patch`（与帐篷共用 `TentAssets.Display`），在 regulation 里加拾取提示用的显示物品 9900040（复制「辉石的余韵」的显示行，图标沿用它），已在 Linux 上替换 `regulation.bin`；**物品名文本要在 Windows 上带游戏目录跑一次 `glintblade-patch`**。`EmberPickupAssets` 余烬数改为 40。
- 余烬枚举新增变体，联机协议沿用今天的 94 / 64。
- 测试：编号、品质、职业；辉剑生成数据只改弹体、魔法、目标、朝向和位置，其余字节与模板一致。**待实测**：辉剑能否正常生成与飞行、伤害是否吃法杖补正（借用魔法编号 4390，没有的话伤害只按攻击参数的基础值）、高度和起点是否合适。

## 2026-11-16 星辉术士增强：击倒敌人回复专注

有玩家反馈法师太弱。主要问题是续航：圣杯瓶现在所有职业都是红 5 蓝 5，Boss 版本生命是原版的 3 倍，法师打一场 Boss 战蓝瓶基本不够用。

- 「星涌」加一条：自己（含自己的召唤物）击倒敌人时回复专注，普通敌人 10%，精英与 Boss 30%（按最大专注，不超过上限；`passives::ASTRO_KILL_FP_PERCENT`）。原有的进入战斗回复一半专注、魔力伤害 +15% 不变。
- 击倒判定复用余烬的那套（`embers::Fight::tick` 新增 `track_kills`，没有余烬时星辉术士也统计击倒）：联机时只算自己和自己召唤物打倒的，队友打倒的不算。日志 `CLASS_PASSIVE starsurge kills=… fp …`。
- 职业选择界面、启动器职业介绍、百科与英文说明同步修改。只改 DLL，不改参数；不影响联机协议。
- 测试：回复量按类型计算、合计不超过上限、其他职业不生效。待实测：击倒后专注条上涨。

## 2026-11-16 新余烬：捕灵壶（召唤师专属）

传说余烬「捕灵壶」（召唤师专属）：用投掷壶捕捉生命低的敌人，捕捉视为击杀，并获得这只怪物的骨灰。

- **概率**：壶命中时，看敌人**命中前**的生命。高于 30% 不能捕捉；30% 时 20%，往下线性升高，10% 及以下必定捕捉（`embers::capture_chance_permille`：20% 时 60%，15% 时 80%）。每只壶只掷一次（扔出后 4 秒内第一次打中自己这边的敌人），这一下直接打死也算捕捉到。Boss 和精英也能捕捉；Boss 大多没有对应的骨灰，捕到只算击杀。
- **认壶**：玩家正在使用的道具（`ChrIns::tae_queued_use_item`）是投掷壶（`goodsUseAnim` 3、42 投掷壶，20 附绳壶，67 重壶）时，记为扔出一只：换成壶、或同一种壶数量变少都算新扔。持有「行商的无底囊」时壶不消耗，连续扔同一种壶只能靠前者，可能漏判；日志 `TOWER_EMBER capture pot thrown` 可以核对。
- **击杀**：捕捉成功时先把敌人压到 1 点生命，再挂上一次性扣满最大生命的特效 9670029（`scene-builder capture-patch`），由游戏自己判定死亡，击杀奖励、余烬叠层照常。联机成员捕捉成功时把请求交给房主执行（`Strike::Capture`），概率在成员这边掷，骨灰发给捕捉的人。
- **骨灰**：按怪物模型找骨灰（`rewards::spirit_for_model`）：怪池里有原版骨灰的用原版（44 种，例如葛瑞克士兵 → 葛瑞克士兵的骨灰），其余用自制骨灰；怪池里只有火焰战车没有骨灰，捕捉只算击杀。等级按当前骨灰等级（与奖励里刷出的同一档）。没有 DLC 时的 DLC 骨灰、律法「孤狼」下不给骨灰。日志 `TOWER_EMBER capture model=… chance=… roll=… caught=…`。
- 资源：`capture-patch` 新增特效 9670029 与拾取提示用的显示物品 9900039（复制「灵唤铃的号令」的显示行，图标沿用它），其他行逐格不变；已在 Linux 上跑过并替换 `scene-assets/regulation.bin`。**物品名文本要在 Windows 上带游戏目录再跑一次 `capture-patch`**（「余烬：捕灵壶 / Ember: Soul Snare Pot」）。`EmberPickupAssets` 余烬数改为 39。
- 余烬枚举与联机里的敌人侧效果都新增了变体，联机协议沿用今天的 94 / 64。传说余烬 10 → 11 枚。
- 名称：最初叫「宝可梦」，为避开商标改为「捕灵壶」（英文 Soul Snare Pot）。
- 测试：概率曲线、编号与职业；怪池每种怪都能找到骨灰（火焰战车除外）。**待实测**：扣血特效是否真的打倒敌人（不行的话敌人会停在 1 点生命，下一击就倒）；`tae_queued_use_item` 在扔壶时的取值；壶的爆炸范围同时打到多只时只算第一只。

## 2026-11-16 怪池补齐骨灰：新增 44 种

怪池（`enemy-pools.txt`，普通、精英与池里的 Boss 级）里现役的怪物，没有原版骨灰或自制骨灰的都补成了骨灰，自制骨灰从 12 种增加到 56 种（编号 282000–325000，每种 +0～+39）。

- 新增：狮子混种、恶兆之子、巨蟹、红狼、鳞片混种、王室幽魂、亚人首领、亚人女王、大型血腐野狗、陆生章鱼、葛瑞克骑士、杜鹃骑士、罗德尔骑士、灵庙骑士、圣树骑士、巨型螯虾、铁少女人偶、巨犬、巨鸦、山妖、石像鬼、大型指虫吸盘怪（DLC）、死骑士（DLC）、角人祭司（DLC）、壶中内脏（DLC）、山妖骑士（DLC）、流刑士兵、大型银色泪滴、腐败祖灵之民、祖灵祭司、腐败祖灵祭司、混种、大神谕众使者、黄金树守卫、死诞者、大型亚人、亚人法师、大型野狗、大型法姆·亚兹拉野狗、庸兵、唤星者、矿工、小壶、幽影平民（DLC）。
- 算作已有骨灰、没有重做的：黑刀刺客（狄希）、熔炉骑士、铃珠猎人、神皮使徒、恶兆猎人（罗洛）、失乡骑士、白金之子弓箭手（勒缇娜）、诺克斯剑士、结晶人、守墓斗士、鲜血贵族、石肤白王（同模型的石肤黑王）、战场魔法师、尊腐骑士、黑焰习武修士、火焰主教、亚兹拉兽人、指虫、归树看门犬、剑狮、猎犬骑士、南瓜头士兵、红狮子骑士、战士壶（壶男的傀儡）、咒剑士、血怪、火焰骑士、蜘蛛蝎、角战士、锻造魔像、黑骑士、小恶魔、祖灵之民、白金之子、堕落调香师、辉石魔法师、随从、腐败眷属、人偶兵、火焰习武修士、蛇人、巨型老鼠、亚人、大型腐败野狗、战鹰、五种士兵、拷问官、人形苍蝇。**火焰战车**是会沿轨道冲撞的机关，没有做成骨灰。
- 数值：普通怪 400–550 生命、史诗；精英 600–900 生命、多数史诗，骑士、巨型怪物与狮子混种为传说。与第一批相同：复制本模组的敌人参数（`900000000+模型×10000`）与原版 AI，改为友方、不掉物品和卢恩，沿用原生骨灰成长；图标借用相近的原版骨灰。说明文字是新写的，英文在 `localization/descriptions-en.json`，名称沿用已有的敌人英文名。
- **DLC 怪物的 6 种骨灰**（定义表第 10 列 `dlc`）算 DLC 物品：选「没有 DLC」或联机队伍里有人没有 DLC 时不出（`rewards::custom_spirit_dlc` → `dlc::is_dlc_item`）。
- 规则：自制骨灰的编号范围改为按定义表的行数计算（`rewards::CUSTOM_SPIRITS`，要求编号按行连续），调试菜单「新骨灰测试」按同样的范围列出全部骨灰。旧存档停在奖励页、奖励是追加之前生成的，读档照旧有效、不重抽（`before_enemy_spirits`）。骨灰奖励池从 96 种变成 140 种，原版骨灰出现得会比原来少。
- 资源：`custom-spirit-patch` 改成可以追加，已生成过的骨灰跳过；没有 Oodle 时（`TOWER_NO_OODLE=1`）只写参数和三张奖励表。已在 Linux 上生成并替换 `regulation.bin`、`reward-catalog.txt`、`reward-details.tsv`、`reward-rarities.tsv`、`custom-spirit-build.json`；定义表改为「编译时嵌入」，不随包发布。
- **要在 Windows 上带游戏目录再跑一次 `custom-spirit-patch`**：(1) 写入 44 × 40 条物品名与说明（`msg/zhocn/item_dlc02.msgbnd.dcx`），在那之前背包、快捷栏里这些骨灰没有名字，奖励卡不受影响；(2) 核对每种怪的模型确实在竞技场地图里（第一批要求这一条，Linux 上读不了地图，没查）。
- 待实测：全部没在游戏里召唤过。体型大的（山妖、山妖骑士、巨蟹、巨犬、狮子混种）可能卡地形，部分怪物原版 AI 不一定会跟随玩家；可以用调试菜单「新骨灰测试」逐个领取试召唤，有问题的再单独调整或撤掉。

## 2026-11-16 新余烬：帐篷

史诗余烬「帐篷」（通用，所有职业都能抽到）：每个篝火可以免费用一次圣杯瓶补给，不占营地服务次数。

- 篝火原来只有一次服务，补瓶、强化武器、换护符三选一。持有帐篷时，在补给 NPC 那里第一次补瓶是免费的：不结束营地服务，不扣营地发的强化石，之后还能再用一次正常服务（强化、换护符，或者再补一次瓶）。先用了强化再找补给 NPC，也能免费补一次。补法和普通补给一样（2 红 1 蓝、1 红 2 蓝、纯红、纯蓝），瓶满时不消耗。
- 规则：`Run::tent_available` / `Run::tent_refill`（`src/lib.rs`）。用过的篝火记在存档 `tent_refill`（幕, 节点），读档、重进不会再给一次；没用过时不写这个字段，旧存档不变。原生：补给 NPC 在服务用完后仍接受这一次补瓶（`Room::tent`），`transact` 里有帐篷时先走免费补给，日志 `Camp refill done: … free=tent`。
- 图标借用「圣杯余响」（奖励卡徽记与拾取提示图标都一样），护符图标同为 5000。没有新特效行。
- 资源：新增 `scene-builder` 模式 `tent-patch`，只在 regulation 里加拾取提示用的显示物品 9900038（复制圣杯余响的显示行 9900009），其他行逐格不变；已在 Linux 上跑过并替换 `scene-assets/regulation.bin`。**物品名文本要在 Windows 上带游戏目录再跑一次 `tent-patch`**（写 `msg/*/item_dlc02.msgbnd.dcx` 的 9900038「余烬：帐篷 / Ember: Tent」），在那之前拾取提示上的名字可能是空的。`EmberPickupAssets` 余烬数改为 38。
- 英文文本加进 `localization/embers-en.json`；繁体按显示时转换，界面字表已包含这些字。
- 余烬枚举新增变体，自动联机协议 93 → 94，手动联机协议 63 → 64，全队需更新到同一版。通用余烬 14 → 15 枚。
- 测试：`tests/rules.rs` 新增两个测试（每个篝火一次、不占服务、先强化后补瓶、瓶满不消耗、存档保留）；`embers` 测试检查编号 38 不与已有余烬冲突。待实测：游戏里先补瓶后还能强化；拾取提示的图标与名字。

## 2026-11-16 传送或换图时撤回挂着的刷怪请求（排查"偶尔卡读条"）

- 玩家反馈游戏内读条偶尔卡住。没有日志，原因还没确认；这一条是从代码里找到的、最符合"偶尔"的隐患，先做保护。
- 单人战斗的敌人、事件房的服务 NPC、粪金龟、木桩都用游戏的调试角色生成器生成：设好请求后，游戏要等模型读完才真正生成，第一次见到的模型要几秒。这期间玩家死亡、快速结算、重试本层或被传走，原来只有粪金龟和木桩会撤回请求，敌人和服务 NPC 的请求一直挂着，会在读新地图时才被游戏处理。`rooms.rs` 里已有注释记录过：刚加载完的竞技场上发刷怪请求，引起过崩溃。
- 新增 `native/src/spawn_guard.rs`：四处生成调用改走 `spawn_guard::spawn`，记下发请求时所在的地图；每帧检查，游戏正在传送、角色不在、或已经不在发请求时的地图，就撤掉请求，日志记 `DEBUG_SPAWN cancelled reason=warp|no_player|map_changed`。只撤自己发出的请求（按 NpcParam 编号核对）；角色死亡本身不撤，免得联机复活后原地的刷怪被误撤。原有的 15 秒生成超时不变。
- 如果更新后还卡读条，请提供卡住那次的 `tower-preview.log`：看最后几条 `LOAD_TRACE` 的阶段和目标地图，有没有 `render_stalled=true`，卡之前有没有 `DEBUG_SPAWN cancelled`。

## 2026-11-16 核心测试从 10 分钟以上缩到 44 秒；读档少算十几遍奖励

- 逐个计时后发现，慢的基本是三个测试：`dlc::without_the_dlc_no_dlc_item_is_ever_drawn`（247 秒）、`rules::complete_runs_remain_valid_at_every_checkpoint`（315 秒）、`rewards::spirit_rewards_stay_within_the_spirit_peak_plus_one`（127 秒）。它们要对几千个种子把每层奖励都生成一遍，在不优化的 debug 编译下比 release 慢约 40 倍。
- `Cargo.toml` 加了 `[profile.test] opt-level = 1`：测试编译开一级优化，整数溢出检查和 debug 断言照旧开着。全部测试程序重新编译约 45 秒；`cargo test` 整体约 44 秒跑完，440 个测试全过。
- `complete_runs_remain_valid_at_every_checkpoint` 的 1000 个种子分到各个 CPU 核心上并行跑，覆盖面不变。
- 读档（`Run::decode`）在奖励页时，原来会把十几个旧版本的奖励生成函数全跑一遍，判断存档里的奖励是不是旧规则生成的。现在先和当前规则比，相同就跳过。release 下平均读档从 371 µs 降到 240 µs，结果不变；游戏里每次读档也跟着变快。

## 2026-11-16 README 改为项目介绍，更新记录移到 CHANGELOG.md

- 原来的 README.md 整篇都是按日期写的更新记录，GitHub 首页看不出这个模组是什么。现在 README.md 只写简介、下载安装、目录结构和协议，原有内容一字不改地移到 CHANGELOG.md（用 `git mv`，历史可追溯）。
- 以后的改动说明写在 CHANGELOG.md 最上面。`GITHUB.md` 里指向 README 的一处引用改为 CHANGELOG.md。

## 2026-11-16 启动器清理崩溃转储；整理大厅样式与编译警告

- 有玩家反馈退出游戏后 C 盘多出 40 GB 的 .dmp。这些文件不是模组写的：Windows 错误报告（WER LocalDumps）被设成完整转储（`DumpType=2`）后，法环每崩一次就写一个几 GB 的文件。
- 启动器新增「设置 → 模组文件 → 崩溃转储 → 检查并清理」。扫描范围：`%LOCALAPPDATA%\CrashDumps`、WER 的 `ReportQueue` / `ReportArchive`、注册表里自定义的 `DumpFolder`，以及 Game 目录本层和下一层。只认文件名或报告文件夹名带 `eldenring`、`start_protected_game.exe`、`me3` 的 `.dmp` / `.hdmp` / `.mdmp`，其他程序的转储不动。游戏运行时不清理。启动器每次打开会扫一次，超过 1 GB 才弹提示。
- 如果 WER 对法环是完整转储，提示里会给一个「改为小转储」按钮：只给 `eldenring.exe` 加专用的 `LocalDumps` 键（`DumpType=1`、`DumpCount=3`），不改其他程序；写 HKLM 需要管理员，会弹 UAC。实现在 `launcher/Tower.Launcher/CrashDumps.cs`，测试是 `CrashDumpsTests`。
- 联机大厅只剩法环风一套样式：原来的明日方舟平面风底层和 `.lobby-er` 覆盖层合并，删掉被覆盖的 229 条声明和看不见的装饰（条形码、描边大字、`lobby-mark`），`pages.css` 少了约 100 行。7 种状态加 11 种悬停的截图和改前逐像素一致。
- native 清掉 3 个常驻编译警告（没用到的 `map_art::icon`、`scarabs::Hunt::{networked,result}`，以及测试里被覆盖的赋值）。启动器有 2 个测试依赖 Windows（PowerShell、文件共享锁），在其他系统上改为跳过。

## 2026-11-16 移除 ERNativeUI 集成

- 删掉游戏「系统 → 游戏选项」里的「黄金树爬塔」原生设置页和原生「按键配置」分组：保存设置、调试菜单、界面音量、DLC 内容、快捷键配置入口、按键绑定，以及之前的事件页面预览（开发）。设置只在启动器里改（写入同一个 `tower-options.ini`，下次启动生效），也可以手改文件。
- 删除 `native/native-settings/`（C++ 提供程序）、`native/src/native_settings.rs`、`native_settings_keys.rs`、`distribution/native_settings_build.py`、`localization/generate_native_settings.py`、`localization/native-settings-en.json` 和 `reference/native-settings.md`；打包、签名、第三方许可（ERNativeUI 一节）里的相关部分一起去掉，发布包里不再有 `native-ui/`（ERNativeUI.dll、tower_native_settings.dll）。
- 快捷键现在完全由 `tower-options.ini` 和 ImGui 读取（默认 Home、Insert、J、C、Delete，启动器里可改）；原来原生页不支持 F1–F12 的限制随之消失。
- 影响：语言选「跟随游戏」时不再向游戏查询语言，模组界面按简体显示，要英文或繁体需在启动器里手动选；启动进度不再有「原生设置已加载」这一步。
- 旧版本留在玩家 `native-ui/` 文件夹里的两个 DLL 不再被加载，可以删除；`reference/native-event-page-research.md` 是历史调研记录，没改。

## 2026-11-16 繁体中文适配

- 启动器设置 → 界面 → 语言新增「繁體中文 / Traditional Chinese」（`tower-options.ini` 里 `language=zh-TW`）。选了以后，模组界面和启动器页面的文字在显示时由简体转成台湾正体，并用台湾用词（软件→軟體、内存→記憶體、鼠标→滑鼠）。
- 转换规则是 OpenCC 的 s2twp（Apache-2.0，许可与说明在 `localization/zh-TW/`），表由 `localization/generate_zh_tw.py` 生成，运行时不加新依赖。游戏内在 `localization::text()` 里转换，存档键、物品编号、联机消息仍是简体原文；启动器页面由 `launcher/ui/js/zh-tw.js` 转换。
- 字体：公用字表里没有繁体字形，另裁了补充字体（`scene-assets/fonts/TowerSerif-TW-Regular.otf`、`TowerTitleSerif-TW-Bold.otf` 各约 2.5 MB，共 2340 个字），只在语言为繁体时合并进正文与标题字体，其他语言包体和字体贴图不变。`generate_zh_tw_fonts.py` 生成，字表变了要重跑。大厅用的宋体子集也加了繁体字形。
- 没覆盖：物品名、说明、对话这些游戏自己从 `msg/zhocn` 读的文本。这部分要在 Windows 上另做一份 `msg/zhotw`，在那之前仍是简体。
- 测试：`localization::to_traditional` 新增测试，检查台湾用词、一对多（发现/頭髮）、占位符和 ASCII 不变。

## 2026-11-15 启动器联机大厅界面重做（法环风）

- 只改界面（`launcher/ui/js/app.js` 的 `renderLobby`、`launcher/ui/css/pages.css` 末尾的大厅样式），宿主消息、按钮动作（`data-lobby`）和各输入框的 id 都不变，开房、加入、房间码、搜索、翻页的逻辑照旧。
- 默认是法环风（对话框带 `lobby-er` 类）：近黑偏暖的面板，上下两道浅金细线；标题居中，下面一条带菱形的金线；全部改用宋体（思源宋体子集）；英文小标签用衬线小型大写。悬停时是原版菜单那种横向淡出的高亮条，上下各一道细金线。房间行前面是菱形，座位用菱形，状态是带菱形的彩色文字；按钮是细金框，主按钮框更亮、带微光。
- 去掉 `lobby-er` 类就是明日方舟式平面风（直角切角、黄色强调、序号），两套样式都留在 CSS 里。
- 宋体用 `launcher/lobby_font.py` 从 `scene-assets/fonts` 的思源宋体子集里再按大厅文字裁出（`launcher/ui/assets/fonts/LobbySerif-*.otf`，各约 180 KB，附 OFL 许可）。改了大厅文字要重跑一次；房间名等动态文字缺字时退回系统宋体。
- 预览截图在工作区 `预览图片/2026-11-15/联机大厅-法环风/`（浏览器里用假数据渲染），方舟风的截图与 GPT 参考图在 `预览图片/2026-11-15/联机大厅-方舟风/`。

## 2026-11-10 联机最后一名队员掉线后房主继续，记录 Steam 连接诊断

- 房主这边最后一名队员离开、无缝房间随之关闭时，房主按一个人继续这局，不再报「无缝会话已退出，队伍同步已暂停」。原来先提示「旅程继续（剩 1 人）」，约 0.5 秒后又被房间关闭停队。队员失去房主仍然暂停。
- 新增 `PARTY_NET` 日志（`native/src/steam_messages.rs`）：联机期间每 30 秒记一次到每名队友的 Steam 连接状态、延迟、连接质量；发送失败、队员离开、无缝房间关闭时额外记下 Steam 给出的断开原因（`end_reason`、`end_debug`），用来区分是网络超时、对方关闭还是无缝联机踢出。
- 起因：一次双人联机两次掉线。第一次是客机自己的无缝会话先结束（落地龙王平台约 10 秒后），17 秒后房主才发送失败（Steam `ConnectFailed`）；第二次是商店里房主先看到客机离开。模组只读取无缝会话状态，不会主动断开，原因在无缝联机或网络层，需要新日志确认。

## 2026-11-10 第一层精英加入狮子混种、黑夜骑兵、混种战士、提比亚的唤声船

- 四个都只当第一幕精英（`scene-assets/elite-only-bosses.txt` 加入序号 33、161、162、163），不进 Boss 房，精英战抽中时一次一只、不显示 Boss 血条。
- **狮子混种**：Boss 池原有条目（序号 33），本来就有联机实体，单人和联机都能抽到。
- **黑夜骑兵 / 混种战士 / 提比亚的唤声船**：新追加条目（序号 161–163，组 126–128，标记 party），保留老将尼奥和死龙的序号 159–160。参数按原版 31500010 / 34600930 / 49500020（AI 31500000 / 34600900 / 49500900）复制，套第一幕强度。生成器补齐第一幕场地的联机实体及对应守卫；使用空闲控制槽 48030294–48030299，逻辑幕仍为第一幕。
- 黑夜骑兵只生成骑手、不带马，按原版"马被打死后"的步战招式打；唤声船召唤骷髅等原版机制可能依赖地图，需要实测。
- 名字（侍从预览、名称编号 9600161–9600163）通过 `text-update` 生成；联机实体通过 `party-dlc-patch` 接 `first-act-elites` 生成。新增敌人的完整 AI 行为仍需实机验证。
- `BossAssets.Verify` 的组数 / 部件数为 129 / 164。

## 2026-11-10 取消 Boss 等级门槛，恶兆妖鬼进第一幕 Boss 房

- Boss 与精英版原来按原版推荐等级设门槛（Boss 35/70/100，精英版 35/60/90），恶兆妖鬼玛尔基特（推荐等级 25）因此从来抽不到。门槛已取消（`native/src/enemies.rs` 的 `boss_eligible`）。
- 取消时不在门槛内的条目（Boss 86 条、精英版 60 条，含没有推荐等级的）冻结在 `scene-assets/boss-excluded.txt`，照旧不抽，各幕 Boss 与精英池保持不变；唯一放进来的是玛尔基特，只当第一幕 Boss，不出精英版。以后想放进或移出某个 Boss，改这个文件即可。
- 玛尔基特本来就有联机预置实体，单人、联机都能抽到。原版二阶段的部分招式靠地图事件触发，在爬塔里可能打不出来，需要实测。

## 2026-11-10 移除狂战士胜利回血

- 狂战士「狂血」去掉"打赢一场战斗回复 8% 生命"，只保留"受到的削韧降低 30%；生命低于一半时受到的伤害降低 15%"。改在 `native/src/passives.rs`，职业选择界面与启动器职业介绍同步。

## 2026-11-10 星辉术士、祷誓者机制差异化

两者原来都是"降低施法专注消耗 15% + 回专注"，太像。改成一个偏爆发、一个偏续航：

| 职业 | 原来 | 现在 |
|---|---|---|
| 星辉术士「星涌」 | 进入战斗时专注回复一半；魔法专注消耗降低 15% | 进入战斗时专注回复一半；**魔力伤害提高 15%** |
| 祷誓者「圣誓」 | 祷告专注消耗降低 15%；打赢一场战斗回复 25% 专注 | 祷告专注消耗降低 15%；**每秒回复 1% 专注**（至少 1 点）；**打赢一场战斗回复 10% 生命** |

- 星辉术士的效果在 SpEffect 9810030（`class-patch`，复制 9600011，`magicAttackRate` 1.15），魔力属性的伤害都会提高，包括法术和附魔力的武器。参数已在 Linux 上重新生成，只替换了这一行。
- 祷誓者的专注回复与胜利回血在 `native/src/passives.rs`：旅程进行中、活着时每秒回复；胜利回血和狂战士的 8% 一样在胜利结算时执行。
- 职业选择界面和启动器职业介绍的说明同步修改。

## 2026-11-10 无 DLC 联机

- 1.6.2 起所有启动都走内置无缝入口，原来"无缝联机一律按有 DLC"的规则让设置里的「没有 DLC」完全失效。现在单人按本机设置运行；联机时按整队决定。
- 联机握手（`src/party_handshake.rs`）里每个队员报告自己是否按「有 DLC」运行，房主在提交会话时定下整队模式：**所有人都有 DLC 才按有 DLC**，只要有一个人没有，整队就按「没有 DLC」运行（DLC 敌人、物品都不出），双方抽到的内容一致。选了「保留 DLC 武器（实验）」在联机里也算没有 DLC。
- 原生 `options::sync_dlc` 每帧按"是否在队伍里、整队模式"切换，切换时写日志 `DLC mode -> none|full`。离开队伍回到本机设置。手动联机没有这一步，仍按有 DLC。
- 启动器：选了「没有 DLC」不再弹警告；「有 DLC」但缺少 DLC.bhd / DLC.bdt 时仍提示，并说明可以改为没有 DLC。设置页提示文字同步修改。
- 联机协议 74 → 75，全队需更新到同一版。

## 2026-11-09 联机远程命中按弹体施放者归属

- 联机客机这边，敌人掉血时常常查不到攻击者（`last_hit_by` 为空），原来一律算给离敌人最近的人，远程法术、祷告、弓箭打远处的敌人会被算给离得近的队友。
- 现在 `native/src/embers.rs` 每帧记录场上玩家发出的弹体（施放者、位置），保留 0.7 秒。查不到攻击者的命中，先看 6 米内最近的弹体是谁发的：本机玩家或本机召唤物发的算自己，队友发的算队友；附近没有弹体才按最近距离兜底。
- 影响所有按命中、击倒结算的余烬（癫火狂热、米凯拉之刃、以血还血、噬魂者、灵魂收容等）。单人与房主不变。日志 `TOWER_EMBER party hit … (bullet)` 表示这一下是按弹体归属的。
- 需要联机实测：客机那边队友的弹体是否带着队友的施放者句柄。

## 2026-11-09 三重宝匣不再放引导 NPC

- 问号房抽到三重宝匣时，命运岔室里不再显示引导 NPC（原来是"百智爵士"基甸·奥夫尼尔，对话只有一句提示），房间里只剩三个箱子，直接开箱即可。联机时赌运事件改成的三重宝匣同样不放 NPC。
- 判定在 `native/src/rooms.rs` 的 `event_menu`：没有试炼、跑城、跳跳乐、泉水、粪金龟、上锁宝箱、赌运和祭坛的事件房即为三重宝匣，此时不再等待、也不显示任何事件 NPC。地图与 `event-hosts.txt` 不变，基甸的实体仍在地图里，只是显示标记保持关闭。
- 删掉了 `event_hosts.rs` 里"每个事件都有不同 NPC"的测试（它遍历的事件表不含重练炉和灵庙，已经和实际事件对不上），连带去掉只被它用到的 `init` 字段。

## 2026-11-09 余烬数值增强

- 噬魂者：每 5 魂一层，每层攻击 +3%；屠神者：每层最大生命 +6%、攻击 +5%。
- 处刑者的血宴：处决击杀小怪 / 精英 / Boss 后，最大生命分别乘 1.02 / 1.05 / 1.10。按敌人类型记录新击杀，旧存档已有点数继续按原来的 1.01^点数保留，界面与实际倍率一致。
- 癫火狂热：仍每次命中 +2%，上限改为 +80%（40 层），受伤清零。前 8 层特效编号保留，新增层放在 9670100–9670131，避开其他余烬效果。
- 鲜血君王的赐福、永冻吐息：每次命中积累 40 点；托普斯的力场：施法减伤 50%；蕾娜拉的满月：专注不低于 70% 时增伤 50%。
- 殉道者的苦修：每失去最大生命的 1%，回复最大专注的 2%。灵骸迸裂：范围伤害改为目标最大生命的 20%，对 Boss 单次上限仍为 1%。众灵的盛宴：召唤物回复 20% 生命，玩家回复 20% 专注。
- 职业限制与品质不变。重新运行 ember-patch 更新参数；无需新增图标或文本。血宴新增按类型计数的存档字段，自动联机协议 74、手动联机协议 49，全队需使用同版 DLL 与 regulation。

# 按键提示改为在启动器里选择（键鼠 / 手柄），不再自动切换 · 2026-11-07

界面里的按键提示原来跟着「最近一次用的设备」切换：碰一下鼠标、摇杆或游戏自己挪光标，提示就在键帽和手柄按键之间来回跳。现在改为固定显示：

- 启动器设置页新增「界面 → 按键提示」：键鼠 / 手柄（默认键鼠），写进 `tower-options.ini` 的 `prompts=keyboard|pad`（`options::Prompts`），下次启动游戏生效；日志 `OPTIONS … prompts=…`。
- 原生 `pad::using_pad` 直接读这个设置；按输入设备自动判断的代码（`pad::update`、`note_pad` / `note_mouse`、`reward_ui::poll_game_devices`）删除。手柄和键鼠的实际操作都不受影响，只是提示的画法固定。
- 不改联机协议。

# 联机「有人选不了路」：地图工具每层回到选路，并记录卡住原因 · 2026-11-07

玩家反馈：联机时有人选不了路，同一个人连续碰到两次。日志（客机，三人，1.6.2 / v107）里两次都是从营地传送门出来、队友已经选好路线之后，这位客机一直没有发出选路请求（日志里没有任何 `ACTION … Enter`，连被拒绝的记录都没有，说明地图界面根本没触发点击），最后房主强制结束本局（10:52、11:12）。两次卡住时状态行与正常选路时完全一样（`ready=true busy=false`、阶段 Map、下一层有可达节点），没有报错。

能让节点全部不可点、又不会出现在现有日志里的，只剩地图工具停在「划线 / 擦除」：这两个模式下节点不能点，而且模式一直保留。这位玩家用手柄，界面导航可能误按到工具栏。

- 每到新的一层（已走过的节点数变化），地图工具自动回到「选路」（`map_ink::new_layer`；切换时日志 `MAP_INK …`）。
- 诊断：同一层的路线图开着 20 秒还没选，记一次当时的条件（`MAP_STALL ready=… selecting=… available=… contract_pending=… pad=…`），再有人卡住可以直接看出是哪一项。
- 不改玩法与联机协议。若仍复现，请发卡住那位的日志，并说明当时节点是灰的、能不能移动光标、工具栏亮的是哪个按钮。

# 修正：1.6.2 统一入口后单人玩家「存档不见了」 · 2026-11-07

1.6.2 只保留统一入口（内置无缝联机），角色存档读 `%APPDATA%\EldenRing\<SteamID>\ER0000.ertowercoop`，爬塔进度读 `seamless-entry\runtime`。原单人入口的角色存档是同一目录下的 `ER_TOWER_PREVIEW.sl2`，爬塔进度（局内进度、旅程档案、传承点、称号与光环解锁等 `tower-*` 文件）在包根目录，统一入口都读不到，只玩过单人的玩家看到的就是角色和进度全没了（文件本身都还在）。

现在 `Launch-Seamless-Tower.ps1` 每次正式启动前（`-CheckOnly` 预检与联机测试入口除外）执行 `Copy-TowerSoloData`：
- 每个 SteamID 目录里有 `ER_TOWER_PREVIEW.sl2`、还没有 `ER0000.ertowercoop` 时，复制一份为 `ER0000.ertowercoop`；已有时不覆盖（玩过无缝联机，或升级后新建过角色），日志里提示。
- 包根目录的 `tower-*` 进度文件复制到 `seamless-entry\runtime`，目标已有同名文件就跳过；日志、会话、大厅、联机奖励记录不复制。
- 只复制、不删除，原文件保留；重复启动不会再改。

已经在 1.6.2 里新建过角色的玩家不会自动替换，需要手动：备份 `ER0000.ertowercoop`，再把 `ER_TOWER_PREVIEW.sl2` 复制并改名为 `ER0000.ertowercoop`（安装教程已写明）。

# 修正：联机队员进龙王圆形平台很慢 · 2026-11-06

玩家反馈：客机进法姆亚兹拉·龙王圆形平台很慢，进竞技场正常。客机日志（v103，第一幕全在龙王平台）里每次 30～120 秒，其中 10～100 秒都卡在 `waiting_center`（已落地、在等「进圈」），服务房间只要 3～5 秒。

原因：龙王平台不是穿雾门开战，而是走进中心 8 米圈开战。「已落位」「已进圈」两个旗标由地图事件判断（`DragonlordArrival`、`DragonlordEntrance`），条件用的是实体 10000；联机时对队员来说 10000 很可能是房主，于是队员要等**房主**走到落位点、走进圈才会触发。日志里客机站在圈附近一直不触发，倒数却在客机离中心约 20 米时开始，与此吻合。竞技场的雾门就在出生点前，房主很快穿过，所以感觉不到。

修复：圈形场地在 DLL 里按**本机角色**的位置判断：已到场、已落地、离中心不超过 8 米（`arenas::inside_circle`、`CIRCLE_RADIUS`），就当作已落位、已进圈，不再只等地图事件。单人和房主行为不变（原来 10000 就是自己）。之后仍要等全员到场才出怪（`waiting_peers`），所以如果是房主自己进圈慢，队员还是会等，但不会再被地图事件卡住。

另外：早期会话里每次还有约 16.6 秒卡在半空（`not_grounded`，停在出生高度 1010.026），后面的会话已降到 2 秒以内，与 `DragonlordArrival` 把出生点降到 1009.726 的修正一致，可能是客机当时还在用旧地图文件。

不改地图与联机协议。待实测：客机走到中心圈内就开始倒数。新版日志的 `LOAD_TRACE` 带 `arrival_flags`，仍慢的话请房主与客机各发一份日志。

# 召唤师「群灵」：召唤物全部阵亡后可以再召唤 · 2026-11-06

召唤师新增被动：本场战斗召唤出的召唤物全部阵亡（或消失）后，召唤点重新开放，可以再用灵唤铃召唤新的骨灰。次数不限，骨灰照常消耗；胜利时还活着的那组照样返还骨灰（返还账本本来就按每次召唤分别记）。原版规则下召唤物死了这一场就不能再召唤。

- 做法与「双生的灵唤铃」同一套：召唤点用过的标记 `SUMMONED_FLAG`，召唤师的召唤物出场过、现在一只都不剩时清掉它（`spirits::resummon_allowed`、`set_resummon`；日志 `TOWER_RESUMMON …`）。刚摇铃、召唤物还没出场时不算阵亡。
- 持有双生的灵唤铃时，再召唤的这一轮也能再召第二只。
- 单人与联机（房主、成员各自的召唤点）都生效；苦难律法「孤狼」的旧旅程照旧不能召唤。职业介绍里的「群灵」说明已更新。
- 不改参数、地图与联机协议。待实测：召唤物死后灵唤铃可以再次使用，召唤出新的骨灰。

# 说明文字按百科手册统一措辞 · 2026-11-06

对照玩家整理的《黄金树爬塔 · 机制图鉴》，意思相同、只是措辞不同的地方，改用手册的说法（数值与效果不变；减号仍用 ASCII 的「-」，原版字体不一定有「−」）：
- Boss 词条「坚毅的」：受到的削韧减半 → 韧性翻倍（`src/boss_affixes.rs`）。
- 苦难律法（`src/law.rs`）：
  - 词条蔓延 I 补「（受本幕上限约束）」；
  - 精英词条补「（按本幕 Boss 预算，额外卢恩为 Boss 的 1/3）」；
  - 节制 III 补「（共各 -2）」；
  - 元素庇护 II 改为「敌人受到四种元素伤害累计 -20%」；
  - 异常耐性 II 改为「七类异常耐性累计 +30%」；
  - 精英成双 I 改为「精英战第一只精英……（默认第一只倒下后才出来）」。
- 词条护符（`talisman-definitions.tsv`、`talisman-details.tsv`，37 个变体）：
  - 龙鳞类改为「受到的物理 / 魔力 / 火 / 雷 / 圣属性伤害降低」，古龙鳞改为「受到的所有元素属性伤害降低」；
  - 轻装死舞、魔力爆破、恶臭挑衅去掉「原包」二字；
  - 风矛「能削减架势」改为「能造成削韧」。

Boss 词条与律法的文字随 DLL 更新；护符的游戏内物品说明需要在 Windows 上跑 `talisman-text-patch`（奖励卡、商店卡片立即生效）。

# 后续波次：等待缩短为 2 秒，出场后 1.5 秒不出招 · 2026-11-06

玩家反馈第一波死后等的那几秒不足以防止第二波贴脸突袭。现在：
- 波间等待 3 秒 → 2 秒（`encounter::WAVE_GAP`）：前一波的条件满足后（例如单人同时在场上限空出来、普通战弱怪清完、精英一只一只上时前一只倒下）再等 2 秒放出下一只。
- 后续波次的敌人绑定上之后 1.5 秒内不出招（`encounter::WAVE_GRACE`，`SpawnGap::later_wave`）：这段时间给它挂上 `disabled_secondary_actions`（禁止攻击、跳跃等动作，仍可移动，与测伤假人同一个开关），到点放开。第一波、同批一起出场的敌人不受影响。联机时由房主这边执行（敌人的 AI 在房主那边）。
- 不改参数、地图与联机协议。待实测：第二波出场的 1.5 秒内确实不攻击，之后正常出招。

# 诊断：联机商店买不了露滴（F013） · 2026-11-06

反馈：单人正常，联机时商店的露滴买不了。商店货单、价格、限购计数在单人和联机里走的是同一套代码，没有专门针对联机的限制；现有日志里也没有联机时露滴上架或购买的记录。可疑点：联机时（无缝联机下即使只有自己一人）游戏把「重要物品」切到一份联机用的列表，里面只有圣杯瓶与露滴的复制品（`loot.rs` 的说明）。结晶露滴（道具类型 10）、圣杯露滴、泪滴幼体、石剑钥匙都是重要物品，联机时买入可能被游戏拒绝，或者进了单机列表、联机列表里看不到。

补了日志：联机进店时记下每个限购道具在背包 / 单机重要物品 / 联机重要物品三份列表里各有几个（`SHOP_STOCK party goods …`）；买下道具时记下它进了哪份列表（`SHOP_STOCK goods slot=… id=… lists=[…]`）。下次复现请发日志，并说明是选不了、提示什么，还是扣了卢恩却没拿到。不改玩法与联机协议。

# 联机：房主可以用种子开局 · 2026-11-06

原来联机时不能输入种子（只能先单人用种子开局再邀请队友）。现在房主可以在大赐福输入种子开局，全队按房主的种子走同一张地图；队员不能自己设种子（会提示「只有房主可以用种子开局，房主设定的种子会同步给全队。」）。

- 房主用种子开局时，先发新指令 `Order::Reseed`，把队伍种子换成它（同一轮次，不重置队伍），房主自己的旅程随后照常对齐到队伍种子（`Link::reseed`、`Hub::take_fixed_seed`）。
- 只在地图阶段、所有人都还在大赐福或刚开的新旅程（第一幕、没走过任何节点）时可以换（`Gate::reseed`）；已经开了新旅程的队员收到后按新种子重排路线（`align_party_start`），还在大赐福的队员开局时自然对齐。有人已经出发时拒绝，房主回到大赐福，提示等队友都回来再开。
- 奖励仍是各人自己的随机数（同一张地图上每个人抽到的奖励不同），只有地图、路线、敌人与事件按房主的种子固定；单人固定种子照旧连奖励一起固定。
- **联机协议 71 → 72，手动联机 46 → 47，全队需要更新。**
- 提示文字 9500105 改了（`MelinaAssets.cs`），**需要在 Windows 上重跑 `melina-patch`**，在那之前队员看到的还是旧提示。

# 诊断：联机营地小红帽被一人用过后别人无法补瓶 · 2026-11-06

反馈：联机时营地的小红帽（补瓶 NPC）被一个人用过之后，其他人用不了。代码里每个人的营地服务状态（`CampInteraction`、`RoomView::completed`、营地强化石）与补瓶判定（`Run::camp`）都只在本机，没找到会被队友用掉的共享状态。现有一份成员日志里，成员在同一营地对小红帽交互三次，前两次没有补上、第三次成功，但「服务已用完 / 已有待处理的请求」这条拒绝路径原来不写日志，看不出前两次为什么被拒。

补了日志：`Camp refill requested: choice=…`、`Camp refill refused: choice=… used=… pending=…`、`Camp refill done: … party=…`、`Camp refill failed: …`。下次复现时请无法补瓶的那位（以及房主）各发一份日志。不改玩法与联机协议。

# 修正：固定种子开局奖励却不一样（F049） · 2026-11-06

大厅里输入同一个种子开局，地图一样，但奖励三选一、商店、宝箱等每次都不同。原因是开局时奖励用的随机数（`Run::new_personal` 的个人奖励种子）每次都另取系统随机数，只有地图用了输入的种子。个人奖励种子本来是为联机准备的（同一张地图上每个队员抽到不同的奖励），单人也走了这条路。

现在输入了固定种子时，个人奖励种子就用这个种子（`native/src/hub.rs`），同一种子、同一职业、做同样的选择，奖励完全相同。固定种子开局本来只在单人时开放（`seeded_start_allowed`），联机与随机开局照旧另取随机数。职业不同、选的奖励不同、职业传承里的武器偏好不同时，后面的奖励本来就会不同。只影响之后新开的旅程；不改存档格式与联机协议。

# 苦难律法移除「孤狼」 · 2026-11-06

苦难律法「孤狼」（无法召唤骨灰，30 分）停用：律法界面与调试菜单不再显示，新开局选不上；律法满分 510 → 480，评级门槛不变。

- 律法按位记在存档、旅程档案与律法码里，节点不能删（后面的编号会错位），所以位置与编号 14 保留，记在 `law::RETIRED`。`Law::toggle` 不再选上它；`Law::parse` 读到带孤狼的旧律法码时去掉这一位，其余照常；`Run::set_law` 开局时也会去掉（大厅里记着的旧律法不会带进新旅程）。
- 已经带着孤狼开局的旅程照旧生效（不能召唤、不出骨灰），读档不受影响；旅程档案里的旧纪录照常显示孤狼与它的分数。
- 称号「孤狼」保留：之前带着孤狼登顶解锁的照样能戴，解锁说明改为「立下「孤狼」登顶（该律法已停用，之前解锁的保留）」，新玩家拿不到。
- 不改联机协议：双方开局都会去掉这一位，房主与成员的律法一致。

# 第三幕移除“圣树骑士”罗蕾塔与混种圣骑士 · 2026-11-06

第三幕的 Boss 战与精英战不再抽到“圣树骑士”罗蕾塔、混种圣骑士（`enemies::encounter_allowed`，做法同铃珠猎人：数据行、名称编号与联机实体都保留）。第一幕的禁卫骑士罗蕾塔不受影响。

联机第三幕唯一的双王组合「卡利亚双骑」（罗蕾塔 + “双月骑士”蕾拉娜）随之停用（`DUAL_PAIRS` 清空，`dual_bosses.rs` 的机制保留，以后可以加别的组合）；蕾拉娜改为和其他 Boss 一样单独出场，单人与联机都能抽到。不改参数、地图与联机协议。

# 第一幕移除大型流刑士兵 · 2026-11-06

第一幕的精英池去掉「大型流刑士兵」（模型 3020）：精英房和普通房里的强敌位置都不再抽到它。做法同凯丹佣兵，在 `enemy-pools.txt` 标 `retired`（不删行，联机实体编号不变），并从第一幕精英的精选名单里去掉。普通的流刑士兵（弱怪）不受影响。不改参数、地图与联机协议。

# 词条护符说明：「承伤降低」改为「受到的伤害降低」 · 2026-11-06

龙鳞类护符原来写「物理承伤降低 2%」，读起来像是承受伤害的能力降低（更容易受伤），意思反了。24 个变体改为：
- 岩龙鳞：受到的物理伤害降低 N%；辉石龙鳞：受到的魔力伤害降低 N%；火龙鳞：受到的火焰伤害降低 N%；雷龙鳞：受到的雷电伤害降低 N%；金龙鳞：受到的神圣伤害降低 N%。
- 古龙鳞原来写「所有元素承伤降低」，核对参数后改为「受到的魔力、火焰、雷电与神圣伤害降低 N%」（`defEnemyDmgCorrectRate` 魔力 / 火 / 雷 / 圣四项，物理不变）。

改了 `talisman-definitions.tsv` 与 `talisman-details.tsv`（奖励卡、商店卡片立即生效）。游戏内物品说明需要在 Windows 上跑新模式 **`talisman-text-patch`**：只按 `talisman-definitions.tsv` 重写这 370 个护符的名称、效果说明与详细说明（`item_dlc02` 的 13 / 23 / 27），不需要原包 regulation，其余文本逐条核对不变；以后改护符措辞都用它。`talisman-affix-patch` 与它共用同一段写文本的代码。数值与效果不变。

# 词条护符重绘图标 · 2026-11-06

词条护符（从 RNG Lands - Ruby 迁来的 109 类、370 个变体）原来借用原版图标，其中不少是法杖、武器、法术的图标，与护符对不上。现在每类护符重绘一张（四个稀有度共用），统一成艾尔登法环风格的护符吊坠，图案按效果设计（例如力量是握锤的拳头、远射是拉开的长弓、各属性龙鳞是对应颜色的鳞片）。

- 图由 OpenAI 兼容接口 gpt-image-2 生成（透明背景，4 列 × 3 行一组，共 9 组 + 1 张单图），提示词在 `scene-assets/talisman-art/generation.txt`，原图在 `scene-assets/talisman-art/talismans-1.png … talismans-10.png`。
- `python scene-builder/talisman_art.py scene-assets` 按 `talisman-definitions.tsv` 里各类第一次出现的顺序切成 `reward-icons/65100.rgba … 65208.rgba`，并改写 `talisman-details.tsv` 的图标列：**奖励卡、宝箱、商店卡片上的护符图标立即换新**。
- 游戏内的物品栏、装备栏图标：
  - 新模式 `talisman-icon-menu`（在菜单贴图 `menu/hi`、`menu/low` 的 `01_common` 追加图集 `SB_Icon_TowerTalismans`，1920×1600，12 列；需要 Oodle，**Windows**）。
  - 新模式 `talisman-icon-patch`（只改 regulation 里这 370 个护符的 `iconId`，其余参数逐字节不变；Linux 上也能跑）。
  - **两个都要在 Windows 上一起跑，先 `talisman-icon-menu` 再 `talisman-icon-patch`。** 只改 `iconId` 而菜单贴图里没有这些图标的话，游戏内图标会是空的，所以这次没有在 Linux 上单独更新 regulation；在那之前游戏内仍显示原包图标，`talisman-affix-verify` 会报图标不一致。
- `talisman-affix-patch` 发现重绘图标都在时直接写新的 `iconId`，以后重新生成护符也不会退回原包图标；`talisman-affix-verify` 多查一项：regulation 的 `iconId` 与奖励卡用的图标一致。
- 不改护符效果、编号与联机协议。

# 第三幕精英：英雄石像鬼改为单只 · 2026-11-06

第三幕精英战抽到英雄石像鬼时，原来是双人组（大剑、双头剑两只一起上），现在只出大剑那一只，地图节点上的名字也改为「英雄石像鬼」（`enemies::SINGLE_ELITES`，在 `boss_roster` 里精英版只保留组里第一只）。参数沿用原来的第三幕精英档位，不改 regulation、地图与联机协议；Boss 版与联机（本来就不抽这一组）不受影响。待实测：第三幕精英房只刷一只石像鬼，打死后正常结算。

# 修正：联机成员的米凯拉之刃不吸血 · 2026-11-06

玩家反馈联机时「米凯拉之刃」不生效。查成员的日志（`tower-preview (21).log`，host=false）：每场战斗第一次命中都记成 `TOWER_EMBER party hit by FieldIns(None) counted=false`，40 场全是这样，从来没有一次 `counted=true` 的命中；击杀则 18 次里 17 次是自己的句柄、正确计入。原因是成员那边房主的敌人的生命来自房主的同步（`ChrSyncHealthUpdate` 只有当前生命与这次的伤害，没有攻击者），非致死的命中 `last_hit_by` 一直是空的，原来的判断 `own.contains(&last_hit_by)` 就把成员自己打的伤害全算成队友的，吸血、狂热叠层、以血还血等按命中结算的余烬在成员身上都不触发。

- **归属兜底**：联机时敌人的 `last_hit_by` 为空，就看离这只敌人最近的是谁：本机玩家或本机召唤物不比队友远，就算自己的（`embers::nearest_is_mine`；队友取 `player_chr_set` 里不是自己、还活着的玩家）。`last_hit_by` 有值时照旧按句柄判断，单人不受影响。近战基本准确；远程法术、弓箭打的会算给离敌人更近的人。
- **吸血按全部伤害算**：原来吸血只累加通过命中判定的那几下（单次掉血 ≥ 3‰ 最大生命、同一只敌人 300 毫秒内只算一次），连段、多段伤害在间隔内的部分都丢了，单人也偏少。现在自己那几只敌人每一帧掉的生命都累加（打死那一下也算，按掉到 0 为止），与描述「造成伤害的 8% 转为生命」一致。命中判定本身（狂热、以血还血等）不变。
- 日志：空句柄时记作 `TOWER_EMBER party hit by FieldIns(None) counted=… (nearest)`，用来核对兜底的归属。
- 已知同样受影响、这次没改：Boss 词条「荆棘」在成员身上也按 `last_hit_by` 判断，所以成员打荆棘 Boss 目前不会被反弹。
- 不改联机协议。待实测：成员持有米凯拉之刃近战打房主那边的敌人能回血；两人贴身打同一只时只有离得近的人吸到。

# 新余烬：疾行者的轻羽 · 2026-11-05

史诗余烬「疾行者的轻羽」（星辉术士、祷誓者、召唤师专属，三个非近战职业）：移动速度提高 20%（`STRIDE_PERCENT`）。游戏没有单独的移动速度参数（移动由动画驱动），所以做法是：当前播放的是走路、奔跑动画时，把本机角色的动作播放速度提到 1.2 倍，攻击、翻滚、施法等其他动作照常（`embers::sync_stride`，与 Boss 词条「迅猛的」同一个字段 `animation_speed`）。走路、奔跑动画的编号段先按魂系列惯例定为去掉动作组后的 20000–24999（`LOCOMOTION`），**需要实测校准**：持有这枚余烬时日志会记下出现过的动画编号（`TOWER_EMBER stride anims: [...]`，最多 40 个），走、跑、冲刺、翻滚、攻击各做一次后把这行发来即可。徽记 `emblems-stride.png` → `reward-icons/990036.rgba`；`EmberPickupAssets` 余烬数 37，需要 Windows 重跑 `ember-pickup-patch`。与前几枚同一批，联机协议同为 71。

# 已移除：疾行者的轻羽

轻羽已退出掉落池及调试列表，移速改写和采样入口已移除。旧存档会清除轻羽，并将匹配旧余烬池的奖励页更新为当前可用奖励。合入 a383ccf 后，使用联机协议 73、手动联机协议 48，以区分仍包含轻羽的上游版本。

# 新余烬：战斗法师 · 2026-11-05

传说余烬「战斗法师」（星辉术士、祷誓者专属）：
- **铁匠**：持有时营地铁匠的菜单多一项「战斗法师：附加 S 补正」，免费二选一：右手武器附加智力 S 补正或信仰 S 补正。只接受近战武器（剑、刀、斧、槌、矛、拳爪鞭等；盾、法杖、圣印记、弓弩、火把、调香瓶不行），已经有任何一项 S 补正（按当前强化等级、原版 S ≥ 175 判断）的不行；同一把再选一次换成另一种；一局最多 8 把（`Run::battlemage`，存档里记武器参数行与补正）。
- **补正怎么生效**：普通武器的智力只加魔法伤害、信仰只加火焰 / 黑焰伤害，所以光改补正值没用。转换时把这把武器原来的属性补正规则复制进预留的专用行（属性补正表 9670000–9670007，`BattlemageAssets`），再让智力或信仰也计入物理伤害，武器改用这一行，智力 / 信仰补正提到 180（S）。都只改本机内存，读档后按存档重新写（`embers::sync_battlemage`）。同一种武器（同一个参数行）的其他副本也一起变。
- **减伤**：受到的伤害降低「智力、信仰较高者 × 0.4%」，最低保留 5%：智力 40 减伤 16%，智力 80 减伤 32%（`battlemage_cut`，特效 9670026/9670027 两行轮换，能力值变了就换）。
- 参数已在 Linux 上依次运行 `ember-patch`（新增 9670026、9670027）与新的 `battlemage-patch`（属性补正表新增 9670000–9670007，复制默认行 10000），其余逐字节未变。**以后从头完整生成 regulation 时也要跑 `battlemage-patch`**。
- **需要在 Windows 上跑 `text-update`**：铁匠菜单的文本 9500180–9500184（`RecoveryText.cs`）；**以及 `ember-pickup-patch`**（余烬数 36）。
- 与前几枚同一批，联机协议同为 71。待实测：转换后用智力 / 信仰高的角色打，物理伤害明显提高、属性页补正显示 S；减伤数值。

# 新余烬：黄金树的恩泽 · 2026-11-05

史诗余烬「黄金树的恩泽」（祷誓者、召唤师专属）：治疗类祷告的回复量提高 50%（`MERCY_HEAL_PERCENT`）。持有时在本机内存里把原版治疗祷告的回复特效（`changeHpPoint` 为负）乘 1.5，不再持有时改回原值（与「行商的无底囊」同一套做法，不改 regulation；日志 `TOWER_EMBER mercy on/off`）。范围共 18 行：急救、治疗、大治疗、王之治疗、黄金树治疗（各含给队友的那一行）、赐福的恩惠、黄金树的赐福、兽性活力，DLC 的远距治疗、小黄金树（`MERCY_HEALS`）；圣杯瓶、道具、武器战技的回复不变。联机时只改自己这边的参数，给队友的治疗在队友那边结算，可能不吃加成。徽记 `emblems-mercy.png` → `reward-icons/990034.rgba`；`EmberPickupAssets` 余烬数 35，需要 Windows 重跑 `ember-pickup-patch`。与前几枚同一批，联机协议同为 71。待实测：用治疗祷告回的血约为原来的 1.5 倍。

# 新余烬：殉道者的苦修 · 2026-11-05

史诗余烬「殉道者的苦修」（星辉术士、祷誓者专属）：受到伤害时回复专注，按两边的上限比例换算——失去最大生命的 1%，回复最大专注的 1%（`MARTYR_FP_PERCENT` 100，即 1:1；`embers::martyr_fp`）。例如一下掉了 20% 的生命，就回复 20% 的专注，不超过专注上限。运行时在战斗中按每帧掉的生命直接补专注（`Fight::tick`），不需要新的参数行。徽记 `emblems-martyr.png` → `reward-icons/990033.rgba`；`EmberPickupAssets` 余烬数 34，需要 Windows 重跑 `ember-pickup-patch`。与前两枚同一批，联机协议同为 71。待实测：挨打后专注条按比例上涨。

# 新余烬：红狮子的不退 · 2026-11-05

史诗余烬「红狮子的不退」（狂战士专属）：生命低于 40% 时，韧性（强韧度）提高 200%。新增特效 9670025：受到的削韧 ×1/3（原版牛羊护符强韧度 +33% 用的就是同一个字段 `toughnessDamageCutRate` 0.75）；`embers::sync` 每帧按当前生命挂上 / 摘掉（`last_stand`）。参数已在 Linux 上 `ember-patch`（只新增 9670025）；徽记 `emblems-laststand.png` → `reward-icons/990032.rgba`；`EmberPickupAssets` 余烬数 33，需要 Windows 重跑 `ember-pickup-patch`。与「处刑者的血宴」同一批，联机协议同为 71。待实测：残血时被小怪连打不再踉跄。

# 新余烬：处刑者的血宴 · 2026-11-05

传说余烬「处刑者的血宴」（通用）：致命一击（背刺、弹反处决、破防处决）击杀敌人时，最大生命提高，在当前最大生命上逐次乘算，不设上限、整局保留。

- 数值：击杀小怪记 1 点、精英 3 点、Boss 5 点，最大生命 = 1.01^点数（`HARVEST_POINTS`、`HARVEST_STEP_PERCENT`）：小怪 +1%，精英约 +3%，Boss 约 +5%；例如 20 点约 +22%，50 点约 +64%，100 点约 +170%。点数只为防浮点溢出在 1000 点封顶（约 2 万倍，正常一局到不了）。
- 判定：沿用「处刑之链」的原生致命一击检测；致命一击后 4 秒内自己（或自己的召唤物）打死的第一只敌人算一次处决击杀，每次致命一击只算一只（`Fight::critical_at`，日志 `TOWER_EMBER harvest critical kill rank=…`）。联机时每个人只算自己的。
- 运行时：叠层余烬同一套做法（`Stacks::harvest`，特效 9670062/9670063 两行轮换，按点数改写最大生命倍率）。与「屠神者」等其他加最大生命的效果相乘。
- 参数已在 Linux 上 `ember-patch`（新增 9670062、9670063，其余逐字节未变）；徽记 `emblems-harvest.png` → `reward-icons/990031.rgba`；`EmberPickupAssets` 余烬数 32，需要 Windows 重跑 `ember-pickup-patch`。
- 余烬枚举新增变体，联机协议 70 → 71。通用余烬 12 → 13 枚，传说余烬 8 → 9 枚。
- 待实测：处决击杀后生命上限变化、提示「余烬「处刑者的血宴」第 N 层：最大生命 +X%」；处决没打死不加。

# 武器奖励卡写上武器种类；双生的灵唤铃说明精简 · 2026-11-05

- 三选一、宝箱等奖励卡上，武器卡的类别后面加上武器种类：「武器 · 直剑」「传说武器 · 大剑」「史诗武器 · 刀」。种类按基础武器编号的百万位判断（与武器偏好同一张表 `weapon_training::TYPES`，词条武器先换回基础武器，`weapon_training::type_name`）；表里没有的种类不加。
- 「双生的灵唤铃」现在只有召唤师抽得到，说明去掉“其他职业：骨灰照常消耗”，改为“胜利时各组存活则返还骨灰”。进行中的旧存档里其他职业若已持有，规则不变（骨灰照常消耗）。

# 余烬分类：通用余烬与职业专属余烬 · 2026-11-05

新开的旅程（余烬规则 3）里，余烬分成通用和职业专属两类：通用余烬所有职业都能抽到，专属余烬只有对应职业抽得到（战斗奖励、精英奖励、宝箱余烬都一样，`Ember::classes`）。

| 类别 | 余烬 | 职业 |
|---|---|---|
| 通用（12） | 无声处刑、米凯拉之刃、荷莱·露的再起、古龙之心、以血还血、圣杯余响、噬神之蛇的饱食、荆棘之躯、死诞之焰、噬魂者、屠神者、行商的无底囊 | 所有职业 |
| 守誓骑士 | 坩埚骑士的铁壁、处刑之链 | 守誓骑士 |
| 狂战士 | 癫火狂热、战技的精粹 | 狂战士 |
| 影刃 | 鲜血君王的赐福、永冻吐息、黑刀刺客的身法、鲜血骑士的破势 | 影刃 |
| 法师 | 托普斯的力场、亚兹勒的冥想、辉石的余韵、蕾娜拉的满月 | 星辉术士、祷誓者 |
| 召唤 | 仿身泪滴的替身、灵骸迸裂、众灵的盛宴、灵唤铃的号令、双生的灵唤铃、灵魂收容、灵唤师的共鸣 | 召唤师 |

- 原来捡到骨灰、法杖的其他职业也能抽到召唤流、法师余烬；新旅程里不再能抽到（骨灰、法杖照常能用）。召唤流、法师余烬原有的“身上要有骨灰 / 法杖圣印记”条件保留。
- 进行中的旧存档（余烬规则 0–2）不按职业限制，照旧。调试菜单里仍可勾选任意余烬。
- 每个职业能抽到的余烬：守誓骑士、狂战士 14 枚，影刃、星辉术士、祷誓者 16 枚，召唤师 19 枚。
- 标注：专属余烬在奖励卡（“本局生效 · 影刃专属”）、构筑面板与旅程档案里注明所属职业（`reward_ui::ember_class_label`），通用余烬不标。

# 新事件：重练炉 · 2026-11-05

问号房新增赌运事件「重练炉」：和守炉人交谈，把右手的词条武器换成**同品质的另一把武器**（基础武器不同、本职业可用，词条组合随机；这局还没拿过的优先）。强化等级保留（普通与失色武器之间按等效等级换算），战灰照搬（与词条重铸台同一套换武器流程）。

- 价格：第一次 1000 卢恩，同一座炉子每重练一次翻倍（1000、2000、4000……，最多 20 次），可以一直换到不想换为止，再从传送门离开。房间上方的提示显示这一次的价格与已重练次数。卢恩不够、右手不是词条武器、没有可换的武器时不扣钱。
- 规则：`events::FURNACE`、`furnace_price`，`Run::resolve_story` 不标记“已用过”，次数记在 `regional_event.reforges`（只在非 0 时写进存档）；换哪一把由 `affixes::furnace` 按种子、节点与次数决定，读档不变。运行时 `weapons::furnace_target` 先校验再扣钱。
- 出现：只在新开的旅程（`event_rules` 5）里出现，和其他问号房事件同权重（新旅程共 11 种，各约 1/11）；进行中的旧旅程不变。和另外三个赌运事件一样只在单人出现（联机时这类事件换成宝箱或祭坛）。死亡重试回来后，用过的重练炉和其他动过的事件一样只能离开。
- 守炉人：暂时借用词条重铸台的 NPC（同一个问号房只会抽到其中一个）；专属 NPC 需要在 Windows 上重新生成地图。
- **需要在 Windows 上跑 `text-update`**：对话菜单的三条文本（9500170 选项、9500171 确认说明、9500172 结果，见 `scene-builder/RecoveryText.cs`）要写进游戏文本，否则菜单里这一项是空白。
- 待实测：交谈后确认重练，右手武器换成同品质的另一把、强化等级正确；连续重练价格翻倍；卢恩不足时提示且不扣钱。

# 修正：联机粪金龟的奖励只给付钱的人 · 2026-11-05

联机时粪金龟由一个人付 500 卢恩开始一波，原来结算时三只里打死几只，奖励全发给付钱的人，真正打死它的队友什么都拿不到。现在按最后一击发：每个人在本机记下自己（或自己的召唤物）打死的那几只（倒下时 `last_hit_by` 是自己，`map_scarabs::Hunt::own_kills`），房主广播结算后各自领自己打死的那几只。付钱的人没打死任何一只就拿不到奖励（一只都没打死时也不退款，和原来一样只有房主中止才退）。不改联机协议。日志 `Party scarab N down: own=…`、`Party scarabs settle: payer=… killed=… mine=…`。单人不受影响。

# 调试菜单：显示敌人韧性、攻击立刻爆条 · 2026-11-05

调试菜单「状态」页（启用调试模式后按调试菜单键打开）新增：
- **显示敌人韧性**：菜单打开时实时显示离你最近的敌人：NPC 参数编号、距离、生命、韧性（失衡条）当前值 / 最大值与恢复计时、霸体（韧度）当前值 / 最大值。可以直接看到出血、冻伤等发作后「鲜血骑士的破势」有没有把韧性压下去。
- **攻击立刻爆条**：开着时每帧把所有敌人的韧性压到 0.001（与破势相同的做法），打中有韧性伤害的攻击就失衡。和无敌、秒杀一样只在单人生效，联机时自动关闭，使用后旅程标记为调试旅程。
- 实现：`debug_menu::tick_enemies`（游戏任务线程每帧调用；只看敌人，跳过本机玩家、其他玩家与召唤物），命令 `Command::InstantBreak`。

# 新余烬：坩埚骑士的铁壁、鲜血骑士的破势 · 2026-11-05

- **坩埚骑士的铁壁**（史诗）：举盾格挡不消耗精力；代价是整局始终超重（不能翻滚，移动变慢）。新增特效 9670024（`EmberAssets`，玩家中性模板）：`guardStaminaMult` 0（原版大盾护符 0.8）、`equipWeightChangeRate` 0.01（最大负重，原版武器库护符 1.15），持有时由 `embers::sync` 常驻挂上。身上完全没有带重量的装备时负重为 0，不算超重。
- **鲜血骑士的破势**（传说）：敌人出血、冻伤、睡眠、发狂发作时压低架势，5 秒内下一次削韧命中触发失衡；Boss 与普通敌人均无触发冷却。毒、腐败、致死不触发；已经失衡或没有有效架势条的敌人不重复压条。只由房主或单人执行；联机时任一在场队员持有也由房主代为执行。日志记录 `TOWER_EMBER breaker` 的发作编号和实际架势变化。
- 参数：已在 Linux 上对 `scene-assets/regulation.bin` 运行 `ember-patch`（只新增 9670024，其余逐字节校验未变，`ember-build.json` 已更新）。
- 徽记：`emblems-bulwark.png`、`emblems-breaker.png`（gpt-image-2 生成，提示词见 `generation.txt`）切成 `reward-icons/990029.rgba`、`990030.rgba`；原有 29 张逐字节不变。
- 宝箱余烬的原生拾取提示：`EmberPickupAssets` 的余烬数改为 31（显示用物品 9900029、9900030），要在 Windows 上重跑 `ember-pickup-patch`。
- 余烬枚举新增变体，联机协议 69 → 70（1.6.1 已用 69 发布，本批「灵唤师的共鸣」「行商的无底囊」「战技的精粹」与这两枚都是之后新增）。传说余烬 7 → 8 枚，通用余烬 18 → 20 枚。
- 待实测：铁壁——格挡时精力不掉、装备负重显示超重且不能翻滚；破势——连续异常发作后下一次削韧命中触发失衡（对照日志的 stance 与实际动作），Boss 无触发冷却。

# 新余烬：战技的精粹 · 2026-11-05

史诗余烬「战技的精粹」：战技伤害 +25%，战技消耗的专注 -50%（`embers::ARTS_ATTACK_PERCENT`、`ARTS_FP_CUT_PERCENT`）。所有职业都可能抽到。

- 参数：新增特效 9670022、9670023（`EmberAssets`），持有即常驻（`embers::sync`，与辉石的余韵同一套做法）。
  - 9670022 战技增伤：复制原版只对战技生效的增伤效果 312310（与护符词条「战技伤害」同一模板，保留它的战技分类标记），五种攻击倍率 1.25。
  - 9670023 专注消耗：玩家模板，只把战技专注消耗倍率 `artsConsumptionRate` 设为 0.5（与原版降低战技消耗的护符同一个字段）。
  - 已在 Linux 上对 `scene-assets/regulation.bin` 运行 `ember-patch`：只新增这两行，其余参数逐字节校验未变；导出核对两行数值无误。
- 与护符、词条的战技增伤和专注消耗降低乘算。法术、祷告的专注消耗不受影响（那是辉石的余韵）。
- 徽记：`scene-assets/ember-art/emblems-arts.png` 切成 `reward-icons/990028.rgba`。**这张目前是程序画的占位图**，正式版提示词见 `generation.txt`。
- 宝箱余烬的原生拾取提示：`EmberPickupAssets` 的余烬数改为 29（显示用物品 9900028、图标 65028），需要在 Windows 上重跑 `ember-pickup-patch`。
- 与「灵唤师的共鸣」「行商的无底囊」同一批改动，联机协议同为 69。通用余烬由 17 枚变为 18 枚。
- 待实测：用同一个战技打同一个敌人，伤害约为原来的 1.25 倍、专注消耗减半。

# 新余烬：行商的无底囊 · 2026-11-05

史诗余烬「行商的无底囊」：飞刀、投掷壶等投掷道具使用后不再消耗。所有职业都可能抽到（商店每次都卖两种飞刀）。

- 范围：按道具参数的使用动作（`EquipParamGoods.goodsUseAnim`）判断，只改普通道具（goodsType 0）里原本会消耗的投掷类：17 飞刀与飞镖（1700–1750）、2 投掷弯刀（1730 等）、3 与 42 投掷壶和抛出的石块碎片（300–670、1760、1830/1840 等）、20 附绳壶（400–510、DLC 2000760）、50 辉石碎片（1690）、67 DLC 双手投出的重壶（2000300–2000690）。以当前 regulation 统计共 70 行。喷洒的香水瓶、祷告用的道具、圣杯瓶、骨灰等不在范围内。
- 运行时：`embers::sync` 发现持有这枚余烬时，在本机内存里把这些行的 `isConsume` 改成 0，并记下改过哪些行；不再持有（旅程结束、读到别的存档）时只把这些行改回 1（`sync_pouch`）。不改 regulation，开关时写日志 `TOWER_EMBER pouch on/off`。
- 投掷壶不消耗时也不会退回龟裂壶（原版是扔出后退回），壶的数量保持不变。
- 联机：道具消耗只在各自本机结算，每个人按自己持有的余烬生效，不影响队友。
- 徽记：`scene-assets/ember-art/emblems-pouch.png` 切成 `reward-icons/990027.rgba`。**这张目前是程序画的占位图**，正式版提示词见 `generation.txt`。
- 宝箱余烬的原生拾取提示：`EmberPickupAssets` 的余烬数改为 28（显示用物品 9900027、图标 65027），需要在 Windows 上重跑 `ember-pickup-patch`。
- 余烬枚举新增变体；与「灵唤师的共鸣」同一批改动，联机协议同为 69（两者都还没发布）。通用余烬（不需要骨灰、法杖）由 16 枚变为 17 枚。
- 待实测：持有后扔飞刀、投掷壶，背包数量不变；旅程结束后恢复正常消耗。

# 新余烬：灵唤师的共鸣 · 2026-11-05

传说余烬「灵唤师的共鸣」：召唤物在场时，你造成的伤害 +40%（`embers::SPIRIT_RESONANCE_PERCENT`）。属于召唤流余烬，只在身上带着骨灰时出现（`Ember::needs_spirit`）。

- 生效条件：本机玩家有活着的召唤物（骨灰召唤物，双生的灵唤铃召出的第二组也算）。召唤物全部倒下或消失就摘掉，再召唤又挂上；战斗结束时随战斗状态一起清掉。只加玩家自己的伤害，召唤物的伤害不变（召唤物增伤是「灵唤铃的号令」）。与其他增伤效果乘算。
- 运行时：`Fight::tick` 每帧按召唤物是否在场算出 `resonance`，`embers::sync` 据此挂上 / 摘掉特效 9670021（与蕾娜拉的满月同一套做法）；开关时写日志 `TOWER_EMBER spirit resonance on/off`。联机成员持有时在自己身上生效，只看自己的召唤物。
- 参数：新增特效 9670021（`EmberAssets`，与以血还血同一个玩家模板：五种攻击倍率 1.4，持续时间 -1 由运行时控制）。已在 Linux 上对 `scene-assets/regulation.bin` 运行 `ember-patch`：只新增这一行，其余参数逐字节校验未变（`ember-build.json` 已更新）。
- 徽记：`scene-assets/ember-art/emblems-resonance.png` 切成 `reward-icons/990026.rgba`；原有 26 张重新切出后逐字节不变。**这张目前是程序画的占位图**，正式版的 gpt-image-2 提示词见 `generation.txt`，生成后覆盖原图、重跑 `ember_art.py` 即可。
- 宝箱余烬的原生拾取提示：`EmberPickupAssets` 的余烬数改为 27（显示用物品 9900026、图标 65026），`ember-pickup-patch` 需要 Oodle，要在 Windows 上重跑一次，否则宝箱开出这枚余烬时原生拾取弹窗会提示缺少显示资源。
- 余烬枚举新增变体，联机协议 68 → 69。传说余烬由 6 枚变为 7 枚。
- 待实测：召唤骨灰后打同一个敌人，伤害数字约为不召唤时的 1.4 倍；召唤物死亡后恢复。

# 修正：武器强化到原版满级后在强化处看不到 · 2026-11-05

解除强化上限后，武器能到普通 +99、失色 +39，但原版强化菜单只认到原版满级（+25 / +10）：到了满级就不再生成“强化”这一项，武器从强化列表里消失。现在满级及以上的武器按满级前一级（+24 / +9）去问原版菜单，拿到原版生成的强化项后把目标改成真正的下一级（照旧追平本局最高等效等级再 +3 / +1）；同一列表里的其他项（换战灰等）的等级改回武器的实际等级（`smith::vanilla_probe`，日志 `Smith offer: ... probe=...`）。到了新的满级（+99 / +39）照旧不再出现。待实测：+25 普通武器、+10 失色武器在营地强化处出现并能强化到 +26 / +11 以上，换战灰不改变等级。

# 修正：无缝联机模式下场地文件校验读到旧文件，单人正常、无缝点节点进不去 · 2026-11-05

无缝联机启动时，模组的日志目录是 `seamless-entry\runtime`（组队时 `party-runtime`），DLL 通过这里的 `scene-assets` 链接核对场地文件；游戏本身则从安装目录的 `scene-assets` 加载。启动脚本原来只在这个链接不存在时创建：安装目录挪过、整个文件夹复制过（链接被复制成了一份旧文件）时，这里一直是旧版文件，于是单人正常，无缝（包括一个人用无缝玩）每次出发都报“场地资源与 DLL 不匹配”，启动器校验也查不出来（只查安装目录）。现在 `Launch-Seamless-Tower.ps1` 每次启动都确认它是指向本安装目录 `scene-assets` 的目录联接：指向别处的链接直接换掉，复制出来的旧文件夹改名为 `scene-assets.stale-时间` 留着，再重新建链接。

# 场地文件不完整时醒目提示，开局先检查一遍 · 2026-11-05

玩家反馈“地图上点战斗节点进不去”：日志里每次出发都是“场地资源与 DLL 不匹配：map/mapstudio/m13_00_00_00.msb.dcx”，整合包里这张图还是旧的（没走启动器更新，或只换了部分文件），原来只在状态栏显示一行，看起来像没反应；联机时队友照常出发，自己留在原地。现在：
- 进游戏后在后台把整合包里的全部场地文件（`scene-assets/arenas-resources.txt` 列出的地图、事件、传送门模型）核对一遍（`arenas::mismatched_resources`，日志 `RESOURCE_CHECK mismatched=[...]`）；有问题时屏幕上方弹出醒目提示 20 秒，列出文件，并说明在启动器里「校验并修复文件」。
- 之后每次因为文件不对出发被拒，再弹一次，出问题的文件排在最前。
- 提示只画不接收输入，任何界面（大赐福、路线图、战斗）下都能看到，不挡操作。

# 修正：召唤师胜利时骨灰没返还（开战前召唤的那次没记上） · 2026-11-05

玩家日志（v105）：每场都是在倒数、敌人还没出现时就召唤了骨灰，这时召唤追踪还没开（`spirits::ACTIVE` 要等敌人出现），这次召唤没被记下；装了召唤追踪时又不走“按场上召唤物补记”的后备，结果胜利时召唤物还活着也是 `ASH_GROUP victory refunds=[]`。现在只要本场还没记到任何召唤、场上有本机的召唤物，就按它补记一次（`spirits::refund::observe`，日志 `ASH_GROUP untracked summon recorded`），胜利时照常返还。和第三方可重复召唤 DLL 无关，原版模组同样会出现。

# Boss 词条「荆棘的」加反弹上限 · 2026-11-05

仍按 Boss 受到伤害的 8%（「词条强化」12%）反弹给打出伤害的玩家，但一次最多扣 100 点生命（同一帧打出的伤害合算一次），仍不会致死（`boss_affixes::THORN_CAP`）。词条说明同步改为“受到伤害的 8% 反弹给你，一次最多 100（不会致死）”。

# 修正：死亡重试回到服务房间后，走传送门卡住 · 2026-11-04

玩家反馈：三选一试炼选泥头车，死亡后（徘徊赐福）回到命运岔室，进传送门后传送门变暗、没有反应。原因是死亡重试回房间时标了“传送中”（`begin_death_retry` / `return_to_retry_room`），战斗节点会在到场后清掉，但事件、营地、商店、宝箱这些服务房间不走战斗传送流程，一直没清：离开房间后路线图既不显示也不能点，看起来像传送门没反应。现在到服务房间时清掉（`request_travel`）。其他死亡重试回服务房间的情况同样修好。

回来后引导者不再对话是有意的：试炼已经选过，按“死亡重试后已结束的事件只能离开”的规则，只能走传送门。

# 内置：死亡不掉卢恩 · 2026-11-04

本机角色活着时常驻原版「祭品树枝」的效果（SpEffect 360700，stateInfo 159：死亡时不掉卢恩），死亡后不会在原地留下卢恩、身上的卢恩保留（死亡重试、联机倒下后也一样）。原版效果只在戴着护符时生效，`native/src/keep_runes.rs` 在内存里把它改为常驻、不显示图标后挂到角色身上；不用戴护符，也就没有护符可碎。不改 regulation，不影响联机同步。待实测：死亡后卢恩不变、地上没有卢恩印记。

# 新快捷键：跳过本关（默认 End） · 2026-11-04

按「跳过本关」键（启动器设置页可改键，`key.skip`；游戏内的按键设置页接口固定 5 个键，不含这一项）：
- **未开打或战斗中**：无需踩到刷怪点或等待敌人生成，场景加载后直接到三选一；已有敌人撤下，不掉击杀卢恩，胜利回复、Boss 词条额外卢恩、精英泪滴和战斗记录保留。最后一幕 Boss 直接结束旅程。
- **服务与事件房间**：营地、商店、宝箱、问号房及挑战可直接离开，不额外领取该房间奖励；奖励页再按一次会放弃本次选择。
- **联机**：仅房主发起，全队同步跳过；迟到的旧刷怪、开战消息不会重新激活已跳过的场景。协议 69（手动 TCP 46），全队需更新。
- **加载与发奖中**：记录请求，等待场景或当前物品事务结束后执行；没有选路、未开始旅程时不会擅自选择下一节点。
- 实现：`skip::Target` / `Run::skip_current`、`runtime::apply_skip`、`Link::skip_node`。核心流程及原生测试通过，实际双机流程仍待验证。

# 修正：战斗里中毒 / 腐败，进地图界面后被毒死 · 2026-11-04

玩家反馈：清怪时身上还有腐败，进入奖励、路线界面后界面关不掉、没法吃药，一直掉血到本局结束。原来异常只在传送到下一场战斗时才清（`ailments::clear`）。现在：
- 敌人全灭判定胜利时先清一次中毒、腐败等异常（单人与房主走这里）。
- 地图、奖励、誓约界面锁住操作期间（不在战斗、房间、传送中），每秒再清一次（`clear_ailments_under_overlay`），联机成员也覆盖；玩家能自由行动时不清，不影响战斗中的异常玩法。
- 待实测：带着腐败清怪，确认进界面后不再掉血。

# 修正：死亡重试后能在事件里重选、再领一次奖 · 2026-11-04

玩家反馈：癫火跳跳乐里死亡（有徘徊赐福）回到涅菲丽那里，还能再对话领 800 卢恩，之后卡住。原因是死亡重试（`Run::retry_floor`）把事件进度整个清空，回到房间重新抽事件：在坑底领了传说武器、离开前死掉，回来还能再领 800 或再跳一次再拿一把；宝箱、赌运、泉水同理。

现在死亡重试时，只要这个事件已经动过（选了试炼、领了奖、开了宝箱、用过赌运或泉水），回来后就是“已结束”（`Progress::settled`）：引导者不再提供选项，传送门直接亮，只能离开。**跳到一半死的也一样**，不能改领 800，也不能重新挑战（三种试炼各有一套进场流程，统一成只能离开最稳，也堵住了“先选挑战看一眼、死了再领 800”）。没动过的事件重试回来照常重新抽。

- 新字段只在为真时写进存档，旧版本读新存档不受影响；联机不走死亡重试，不受影响。
- 测试锁住：领奖 → 死亡重试 → 不能再领；三种试炼半路死亡 → 不能重选；开过宝箱 → 不能再开；没动过的事件 → 照常可选。
- 卡住、门不亮、NPC 消失的部分还没在实机上复现，修完重复领奖后请再看一次是否还会出现。

# 史东薇尔突围中不能再坐火 · 2026-11-04

玩家反馈：跑城时在城里的赐福坐下，之后用返回赐福的道具会传回史东薇尔并卡住（坐火把重生点记到了城里）。现在城里的赐福全部去掉“注册赐福”（地图事件 2009[3] RegisterBonfire），只剩装饰，不能点亮、不能休息：
- `scene-builder/StormveilAssets.cs`：`stormveil-build` 生成时一并去掉，`Verify` 检查不再有注册赐福；新增 `stormveil-grace-patch` 模式，只改已生成的 `event/m10_00_00_00.emevd.dcx`（地图上的符文、侧墙补丁不动）。删指令时同步修正事件参数的指令序号；一个都没找到就报错，不盲改。
- 生成（Windows，需要 Oodle）：`SceneBuilder <游戏目录> <输出暂存目录> <scene-assets 目录> stormveil-grace-patch`，再把输出的 `event/m10_00_00_00.emevd.dcx` 覆盖回 `scene-assets/event/`。日志会列出去掉的每个赐福（事件、旗标、实体）。
- 待实测：城里赐福不再出现“休息”提示；跑城、抵达终点、死亡结算照常。

# 联机：队员中途退出不再废掉整局 · 2026-11-03

原来旅程中无缝联机名单一变（有人退出或掉线），模组就判定“无缝队伍成员已变化”，暂停全队同步，只能回大赐福重新组队，整局作废。现在：
- **队员（非房主）退出**：剩下的人收到提示“X 已退出联机，旅程继续（剩 N 人）”，把他从队伍里去掉（`Link::shrink`、`Gate::remove`），之后出发、开战、胜利、领奖、投票都不再等他，也不再给他发消息。只剩房主一人时就按单人继续。
- 退出的队员自己那边：无缝会话结束，照旧暂停同步。
- **房主退出**、有人中途加入、或名单对不上时，仍按原来的方式暂停同步（房主掌握敌人与流程，队员没法接着打）。
- 不改联机协议，不用全队重新更新。日志 `Party member left mid-run: [...]`。待多客户端实测（尤其是战斗中途、事件波次中途有人退出）。

# 武器强化基准改为本局历史最高 · 2026-11-03

铁匠强化（追平再普通 +3 / 失色 +1）与奖励、宝箱、商店、誓约赠礼的武器等级，原来看“当前背包里最高的等效等级”，把最高的那把卖掉、丢掉或存进仓库，基准就跟着掉下来。现在改为本局历史最高（`Run::weapon_peak`，只升不降）与当前背包最高中较高的那个（`smith::effective_peak`）：
- 运行时每帧把旅程里的记录交给铁匠与发放逻辑；背包里出现更高的武器（强化、拿到奖励）时每秒检查一次，不在战斗流程里就立刻记进存档（日志 `Weapon peak recorded: a -> b`）。
- 战斗胜利时记录取“原记录与当前背包”的较大值，原来直接换成当前背包，会往下掉。
- 骨灰等级本来就用这个记录，规则不变；旧存档没有记录时照旧只看背包。
- 誓约记录武器等级的地方去掉了旧的 +25 / +10 截断。

# 联机大厅（启动器）：开房、找房间，不用再对密码 · 2026-11-03

启动器主按钮下面多了「联机大厅」：
- **开房**：填房间名、人数上限（2–8），可选房间密码（填了就是私密房间）。启动器自动生成这个房间的无缝联机密码写进 `ersc_settings.ini`、切到无缝联机并启动游戏；同时把房间信息写进模组目录的 `tower-lobby.json`。游戏里的 DLL（`native/src/lobby.rs`）读到后用 Steam 大厅公开房间，每 5 秒同步房主名、人数、进度（大赐福 / 第 N 幕）与“房主是否已开启联机”；游戏关掉 Steam 自动解散大厅。
- **找房间**：启动器以艾尔登法环的应用编号临时连上 Steam（`launcher/Tower.Launcher/SteamLobby.cs`，加载游戏目录里的 steam_api64；装了无缝联机时只加载原版 `steam_api64_o.dll`），列出带爬塔标记的房间：房间名、房主、人数、进度、版本；版本不同、已满的不能加入，房主还没用道具开启联机时标“等待房主开启联机”。
- **加入**：启动器写入这个房间的无缝联机密码再启动游戏，进游戏照常用无缝联机的道具加入房主。每个房间密码不同，所以不会连到别人的房间。
- **私密房间**：大厅里只公开一段盐，无缝联机密码 = SHA-256(盐 + ":" + 房间密码) 的前 24 位，不知道房间密码算不出来。
- **对局开始后不能加入**：房主出发后（不在大赐福、旅程没结束）大厅数据标“旅程中”（`started`），启动器里这个房间的加入按钮变灰，点加入时再检查一次；房主回到大赐福后重新开放。中途加入会让队伍状态对不上。
- 普通「开始游戏」会删掉 `tower-lobby.json`，不会意外公开房间；启动游戏前启动器断开自己的 Steam 连接。
- 房间文件格式与大厅数据在 `src/lobby.rs`（`HostRoom`，带校验与测试）。
- **待实测**（Linux 上无法验证 Steam）：启动器连 Steam 后游戏能否正常启动、房主大厅创建与数据同步、列表查询、跨地区可见性。日志：游戏里 `LOBBY room open` / `LOBBY CreateLobby failed`，启动器里“大厅开房 / 大厅加入 / 大厅列表失败”。

# 联机出怪时怪愣几秒：开战屏障加宽限 · 2026-11-03

联机时敌人出现后要等“开战屏障”：每个人在自己的游戏里加载出这场的敌人（预置实体）并汇报，房主收到全员确认后才发开战，在此之前敌人在所有人的游戏里不动、无敌（地图事件等开战标志 45007998 才打开 AI）。只要有一个人加载慢（第一次见到的敌人模型要读资源），全队的怪都愣着。

现在房主本机的敌人就绪后，最多再等队员 1.5 秒（`party_game::ENGAGE_GRACE_MS`）：超时还有人没加载完也先开战（`Gate::engage_within`），慢的队员敌人加载出来时直接是开战状态；胜利仍要等全员确认敌人复制，掉线（没有汇报）的队员不靠宽限开战。队员收到开战时不再要求本机已经就绪（原来会报“收到过期或不适用的战斗指令”）。

宽限带来的两个窗口一并处理：
- 成员判断“这一场的敌人已在本机就绪”原来要求每只都活着；宽限后先开战时，慢的成员加载出来时某只可能已经被打死，永远凑不齐，约 90 秒后整队超时。现在收到开战后，已加载出来但已经死了的也算（`runtime::replica_seen`，开战前仍只认活着的，不会把上一场的尸体算进来）。
- 成员在就绪前不给本机副本挂层数成长、Boss 常驻词条，这段时间打到的敌人偏弱、可能卡 0 血。现在只要这一场已经出怪就给加载出来的副本挂上成长（`member_replicating`），开战后就结算律法与 Boss 词条，不再等就绪；余烬结算仍等就绪。
- 成员就绪时记 `Party replicas ready … s after spawn (fight already engaged)`。

日志：房主开战时记 `PARTY_ENGAGE … all replicas ready X s after spawn`，或 `PARTY_ENGAGE … after the 1500 ms grace … still loading: [队员]`，可以看出是谁、慢了多久。联机协议 63 → 64。待双客户端实测。

# 修正：联机时成员打死的怪经常不给卢恩、站在原地直到消失 · 2026-11-03

现象（玩家反馈）：联机时客机经常杀了怪不给卢恩，被打死的怪站在原地不动，过一会儿才消失。

原因：几项改敌人数值的效果只由房主挂在敌人身上，而这些效果不随网络同步：
- 层数成长（每层生命、攻击递增，`scaling::Growth`，9640001 起）：成员从来不挂，成员那边同一只敌人的最大生命更低。越往后层数差得越多。
- Boss 词条的常驻效果（坚毅、铁壁、狂暴、再生、腐败、迅猛、荆棘）：成员那边的 Boss 少了减伤等效果，成员算出的伤害偏高。

成员打出最后几刀时，本机副本先被打到 0，房主那边的敌人却还活着；副本卡在“生命 0 但没死”的状态，原地不动、也就不在成员本机死亡，卢恩（每个人在自己的游戏里敌人死亡时才发）发不出来，最后被胜利后 8 秒的清扫撤掉（日志 `Party victory: removed … enemies still alive locally`）。

修正：
- 成员在战斗里也给同步过来的敌人挂上同一个层数成长效果（`runtime::member_combat` → `Growth::tick`，已挂着的不重复挂），两边的最大生命一致。
- Boss 词条的常驻效果房主与成员都在本机挂；护盾时机、吸血回血、涅槃复生这些改 Boss 状态的仍只由房主做。
- 诊断：成员本机的敌人生命为 0 却持续 1.5 秒没有死亡时记一次 `TOWER_PARTY member copy at 0 hp without death`（含最大生命、成长层数、是否已挂成长），实测仍出现时据此继续排查。
- 联机协议 62 → 63，全队需更新同版。待双客户端实测。

# Boss 保底武器改为任意武器的传说品质 · 2026-11-03

Boss 奖励页第一格的保底原来只从 9 件传说装备里抽（夜与火之剑、暗月大剑、玛雷家行刑剑、黄金律法大剑、遗迹大剑、剑骸大剑、日蚀钩剑、吞世权杖、古兰桑克斯的雷电，外加几件传说法术／祷告），追忆武器（接肢飞龙、巨人红发鞭等 25 把）和其他武器都不会在这里出现。

新开的旅程（`Run::boss_reward_rules` = 2）改为从全部武器里抽一把，品质固定为传说（`elite::boss_weapon`）：
- 照普通奖励的规则：约七成是职业擅长的类型；有武器偏好时按偏好挑。没拿过的武器优先，全部拿过再放开。DLC 武器照旧看 DLC 设置。
- 其余两格不变，照普通奖励抽。
- 旧旅程（规则 1）不变，停在 Boss 奖励页的存档照常读取。联机协议 61 → 62。

# 读盘画面：只重新生成贴图的参数 · 2026-11-03

`scene-builder/title_textures.py` 新增 `--textures-only`：主菜单恢复原版后，整套转换会因为主菜单里没有主题图而报错；只重新生成读盘贴图时用
`python scene-builder/title_textures.py --textures-only --output <输出目录> --art art-source/theme`，再运行 `title-texture-patch`。
（之前设计的渐变底读盘排版没有并入：1.5.0 已改为提示单独一层轮换显示，排版以那一版为准。）

# 词条武器的品质对基础数值影响加大 · 2026-11-03

武器品质（普通、稀有、史诗、传说）每高一档，武器本身的数值多加一些：

| | 原来每档 | 现在每档 | 传说比普通 |
|---|---|---|---|
| 基础攻击（旧版与新版词条武器） | +4% | **+8%** | 约 +12% → **约 +24%** |
| 属性补正（旧版） | +3% | **+6%** | 约 +9% → **约 +18%** |
| 补正总量（新版，按补正组合分配） | +4% | **+6%** | 约 +12% → **约 +18%** |

随机浮动、新版武器的 ★★（+12%）不变；词条数量与词条数值不变。

- 参数：新增 `scene-builder affix-quality-patch`（Linux 可运行）：按生成器的同一套种子与公式，从原版武器行重新算出全部词条武器（含质变行，共 40056 行）的基础攻击与补正。先用旧系数重算，确认与当前 regulation 完全一致（0 行对不上）再写入新系数；只改这 10 个字段，其余参数逐字节不变，可重复运行。已对 `scene-assets/regulation.bin` 运行（改写 29961 行，普通品质不变）。
- 生成器 `AffixAssets`、`AdvancedAffixAssets` 改用同一组系数（`AffixQualityAssets.AttackStep`、`ScalingStep`），完整重建结果一致。
- 奖励详情页“基础攻击力”的数字同步更新（`affix-details.tsv`、`affix-v2-details.tsv`）。游戏内装备面板直接读参数，不需要改文字。
- 已经在背包里的词条武器立即按新数值生效。

# 解除武器强化上限 · 2026-11-03

武器不再停在原版的 +25（失色 +10）：普通武器最高 +99、失色武器最高 +39（+99 是武器编号个位两位能表示的最高等级；失色每级相当于普通 2.5 级，+39 与普通 +99 同一水平）。

- **参数**：新增 `scene-builder weapon-level-patch`（Linux 可运行）：给每种强化类型往后补等级行，按原版最后一级的增量线性外推攻击与补正倍率（普通 +99 物理攻击倍率约 6.74、力气补正约 2.98；失色 +39 约 6.66）；防御、抗性倍率停在原版满级（盾牌减伤不超过 100%）；素材组沿用“等级号”规律（模组的 700000–700199 都是强化石 ×1）；`maxReinforceLevel`（换算成普通武器的等效等级）按比例外推。原有行逐字节不变，可重复运行。已对 `scene-assets/regulation.bin` 运行：新增 2622 行，记录在 `scene-assets/weapon-level-build.json`。少数只有 +5 的强化类型按同一比例到 +19。
- **等效等级**：仍是“普通等级×2 = 失色等级×5”，原版满级都是 50，现在最高 198（`contracts::MAX_PEAK`）。奖励、宝箱、商店、誓约赠礼的武器照旧追平背包最高等效等级，超过 +25 也照比例换算；骨灰等级仍然最多 +10。
- **铁匠 / 强化**：每次强化仍是“追平背包最高等效等级，再普通 +3、失色 +1”，封顶改为这种强化类型实际有的最高等级（`smith::level_max`，按参数里连续存在的等级行判断；没打补丁的 regulation 自动停在原版满级）。旧存档的强化奖励计数上限同步改为 99。联机协议 60 → 61。
- **需要实机确认**：营地铁匠用的是原版强化菜单（模组改写菜单里的目标等级）。+0～+24 的武器可以直接升过 +25；已经在 +25 的武器，原版菜单是否还会列出“下一级”取决于原版的判断方式——日志里 `Smith offer: … max=99` 表示菜单给出了选项，`Smith bypass: … at max` 表示到了顶。若 +25 的武器在铁匠菜单里没有选项，告诉我，再改成模组自己执行强化。

# 处决时只有敌人不无敌 · 2026-11-02

原版的背刺、弹反处决（以及敌人的抓投）过程中，攻击方和被处决的一方都无敌：动画事件给攻击方挂“投技中攻击方无敌”（TAE 动作 68），给被处决方挂“除投技外无敌”（动作 67），队友、召唤物、其他敌人、法术和余烬的伤害都打不进去。

现在旅程进行中每帧只清掉敌人身上的这两个标志（`native/src/throw_guard.rs`）：
- 你处决敌人时照旧无敌；被处决的敌人会吃到召唤物、队友和其他攻击的伤害。
- 敌人抓投你时，抓你的敌人不再无敌（召唤物、队友能打它），你照旧无敌。
- 我方不清：本机玩家、所有玩家角色（联机队友）、召唤物（骨灰、灵马）。
- 时机：运行时的任务挂在 `ChrIns_PostPhysics`，在动画事件（HavokBehavior）之后、伤害结算（DmgMan）之前，所以清掉的标志在这一帧的伤害结算里不生效。
- 只清投技这两个标志：翻滚无敌、完全无敌（TAE 94）等不动。大赐福、旅程结束后保持原版。
- 第一次清到时写日志 `TOWER_THROW enemy throw invincibility cleared`。需要实机确认：如果被处决的敌人仍然打不动，说明这段动画还用了别的无敌标志，届时再补。

# 誓约深化（II、III 级）削弱 · 2026-11-02

誓约 I 级不变，深化后的 II、III 级增益调低（原来 II、III 级分别约为 I 级的 1.6 倍、2.3 倍，叠到 III 级太强）：

| 誓约 | I | II | III |
|---|---|---|---|
| 蓄力、凌空、连击、坚盾、猎手、处刑 | +35% | +55% → **+45%** | +80% → **+55%**（猎手原为 +75%） |
| 秘法（魔法／祷告伤害） | +25% | +40% → **+32%** | +55% → **+40%** |
| 轻羽（轻负重伤害 / 精力恢复） | +20% / +5 | +30% / +7 → **+25% / +6** | +40% / +10 → **+30% / +7** |
| 血契（生命低于 50% 伤害） | +35% | +55% → **+45%** | +75% → **+55%** |
| 苦修（胜利恢复最大生命 / 专注） | 15% / 20% | 20% / 25% → **18% / 23%** | 25% / 30% → **20% / 26%** |

代价不变（仍不随等级加重）。说明文字的数值在 `src/contracts.rs`（`NARROW`、`MYSTIC`、`FEATHER`、`FEATHER_STAMINA`、`BLOOD`、`ASCETIC`），参数倍率在 `scene-builder/OathAssets.cs`。`oath-patch` 改为可以把已有的誓约行原地换成新数值，已对 `scene-assets/regulation.bin` 运行：只替换了 20 行 II、III 级效果，其余参数校验未变。进行中的旅程立刻按新数值生效。

# 誓约页改成三选一的样式 · 2026-11-02

立下誓约页（`reward_ui::Panel::draw_contract`）照三选一页面重做：
- 不再铺大教堂背景图，透出游戏场景；整体压暗，上下两端与四周再暗一些（与三选一相同），卡片背后加一层柔和暗影，从场景里浮出来。
- 入场：标题淡入并从上方落下一点；卡片依次从下方升起（略微越过再落回）并淡入；按钮与提示随后淡入。
- 选中：金色三层描边、卡面提亮，下方写“已选”；悬停略微抬起。
- 确认 / 跳过：先播 0.45 秒离场动画（选中的卡外扩一圈金光并上浮，其余下沉淡出，跳过时全部淡出），播完再提交；提交后 2 秒内没有切走（提交没生效）就重新显示。
- 按钮改成和三选一一样的纹理按钮：中间“确认誓约”（A / Enter），下方“切换”提示（方向键），左下角“跳过誓约”（B / Esc）。卡面插画、文字与深化角标不变。

# 修复：无声处刑让处决回血回蓝 · 2026-11-02

拿了“无声处刑”（致命一击后 5 秒内精力消耗 -50%）后，每次处决都会回生命和专注。原因：这个余烬照原版暗杀者匕首护符的写法，在玩家身上常驻一个带“处决状态 288”的效果，而原版染红凶刀（处决回血）、染蓝凶刀（处决回蓝）的触发只看玩家身上有没有 288 状态——于是两把凶刀的效果也跟着生效了。

现在不再挂这个常驻效果（旧的会被自动摘掉）。致命一击改由原生处决事件识别（与处刑之链同一个钩子），识别到时直接挂上 5 秒的精力减半效果（9670002，改用玩家增益的中性模板：只有持续时间、精力消耗倍率 0.5 和原来的光效，不带任何回血回蓝、不依赖处决状态）。`ember-patch` 已更新 `scene-assets/regulation.bin`（只替换这一行，校验里加了“不回血回蓝”的检查）。每次生效写日志 `TOWER_EMBER execution relief applied`。

# 宝箱房改为给随机余烬 · 2026-11-02

新开的旅程（`Run::ember_rules` = 2）打开宝箱房的宝箱时，直接得到一枚随机余烬，不再是一件物品：
- 抽法与战斗奖励里的余烬相同：按当前所在层的品质概率掷史诗 / 传说，只出没拿过的；召唤流余烬要带着骨灰、法师余烬要带着法杖或圣印记（`embers::chest_ember`）。同一个宝箱结果固定，读档不会重抽。
- 领取：`Run::claim_chest_ember` 记入余烬并结束节点，屏幕提示“宝箱里是余烬「…」！”，房间显示“获得余烬「…」”，传送门照常开启。
- 能抽的余烬都拿完了，宝箱照旧给物品；已经开始发放的物品（有领取记录）也照旧发完。
- 旧存档（余烬规则 1）的宝箱不变；联机时每个人在自己的旅程里各得一枚。联机协议 59 → 60。

# 解除武器附魔限制 · 2026-11-02

原版里特殊武器（大部分 Boss 武器、剑骸大剑这类）和带魔力、寒气、火焰、雷电、神圣、毒、血、神秘等属性的武器不能涂油，也不能用附魔类祷告、法术（武器参数 `isEnhance` = 0）。现在所有近战武器都能附魔：
- 范围：短剑、直剑、大剑、特大剑、曲剑、大曲剑、刀、双头剑、刺剑、重刺剑、斧、大斧、锤、大锤、连枷、矛、大矛、斧枪、镰刀、拳头、钩爪、鞭子、特大武器，以及 DLC 的格斗、投掷刀、反手剑、轻型大剑、大太刀、兽爪（`WeaponEnchantAssets.Melee`）。弓弩、法杖、圣印记、盾、火把、香水瓶不动。
- 参数：新增 `scene-builder enchant-patch`（Linux 可运行），只把这些武器行的 `isEnhance` 改成 1，刀身光效大小等其他字段不动；校验其余参数文件逐字节不变、近战武器全部可附魔，可重复运行。已对仓库内 `scene-assets/regulation.bin` 运行：武器行 43692 行，近战 31208 行，其中 22570 行原来不能附魔（含词条武器的复制行），构建记录见 `scene-assets/weapon-enchant-build.json`。
- 以后如果重新追加词条武器行（`affix-append` 等会照原版复制 `isEnhance`），需要再跑一次 `enchant-patch`。
- 部分特殊武器的模型没有刀身挂点，附魔后效果照常生效，但刀身光效可能不显示或位置偏。

# 手柄玩家的按键提示不再变回键盘 · 2026-11-01

手柄玩家打开界面时看到的常常是键盘按键（Enter、Esc……）。原因有两个：
- 提示只要看到 ImGui 的光标有位移就切回键盘。平时游戏会自己把光标挪回中间，打开界面时光标还会从无效位置跳到画面中间，这些都被当成了“鼠标在动”。
- 手柄只认 XInput，而且只在界面接管输入时读；PS 手柄（游戏用 libScePad 读）完全识别不到。

现在：
- 鼠标移动改看游戏的 DirectInput 鼠标读数（`reward_ui::poll_game_devices`），游戏自己挪光标不算；ImGui 光标位移只在界面接管输入（游戏挪光标的调用被拦下）时才算，打开界面那一下的大跳变也不算（`pad::cursor_moved`）。键盘按键、鼠标点击照旧切回键盘。
- 每帧读游戏自己的输入设备：键盘、鼠标以外的设备（XInput 手柄、PS 手柄等）有输入且和上一帧不同就切到手柄提示，游戏中操作角色时也会记下，打开界面时直接是手柄键。第一次识别到时写日志 `TOWER_PAD game pad device input seen`。
- 界面里用手柄操作（方向键、确认、返回）仍走 XInput；PS 手柄若不能在界面里操作，需要另外接入。

# 新余烬：黑刀刺客的身法 · 2026-11-01

史诗余烬「黑刀刺客的身法」：翻滚、后撤步与致命一击不消耗精力。所有职业都可能抽到。
- 运行时退还精力（`native/src/embers.rs` 的 `Footwork`）：刚按下闪避键、短按松开（按住超过 0.5 秒是冲刺，不算）、刚进入致命一击（投技状态）时，退还这次动作扣掉的精力——动作开始后 0.6 秒内的第一次扣减，或识别前 0.15 秒内的扣减（扣精力可能比识别早一两帧）。每次动作只退一次，冲刺、普通攻击照常消耗。
- 每场战斗第一次退还时写日志 `TOWER_EMBER footwork refund`，实测时据此确认。
- 不需要新参数（regulation 不变）。徽记 `scene-assets/ember-art/emblems-footwork.png`（gpt-image-2 单独生成，透明背景），切成 `reward-icons/990025.rgba`。

# 商店铃珠猎人显示 Boss 血条 · 2026-11-01

打倒商人后出现的铃珠猎人原来没有 Boss 血条：血条只从战斗流程的敌人名单里收集，铃珠猎人走的是商店房间的事件守卫（`map_guards::Guards::merchant`），没接进去。现在守卫交战开始（就绪倒计时结束）后，活着的铃珠猎人每帧加入 Boss 血条（`Guards::bars`，名称用 Boss 池里的“铃珠猎人”），倒下或退场后自动清掉；联机成员也绑定了这只守卫，同样显示。

# 法师余烬：托普斯的力场、亚兹勒的冥想、辉石的余韵、蕾娜拉的满月 · 2026-11-01

新增四枚法师余烬（亚兹勒的冥想为传说，其余三枚为史诗），只在身上带着法杖或圣印记时出现在奖励里（`embers::carries_catalyst`：星辉术士、祷誓者开局就算；其他职业在上一场胜利时背包里有法杖或圣印记就算，沿用 `Run::casting_tools`）：
- **托普斯的力场**：施放法术或祷告时，受到的伤害降低 35%（`BARRIER_CUT_PERCENT`）。
- **亚兹勒的冥想**：施放法术或祷告时霸体，不会被打断（韧性伤害 ×0；抓投、破防不受影响）。
- **辉石的余韵**：法术与祷告消耗的专注降低 25%（常驻，`GLINTSTONE_FP_PERCENT`）。
- **蕾娜拉的满月**：专注不低于 70% 时，造成的伤害提高 18%（`MOON_*`）。

“施法时”按施法键判断：主手 / 副手的施法输入（含武器上的施法，`magic_r` / `magic_l` / `magic_r2` / `magic_l2`）按住期间，以及松开后 1.2 秒内（`CAST_LINGER_MS`，出招动作放完前）。每场战斗第一次识别到施法时写日志 `TOWER_EMBER cast detected`，实测时据此确认。
- 参数：新增特效 9670016–9670019（`EmberAssets`，与以血还血同一个模板，持续时间 -1 由运行时控制），`ember-patch` 已更新 `scene-assets/regulation.bin`（只新增这四行，其余参数校验未变）。
- 徽记：`scene-assets/ember-art/emblems-mage.png`（gpt-image-2 一次生成，透明背景，提示词见 `generation.txt`），`ember_art.py` 切成 `reward-icons/990021–990024.rgba`；原有 21 张不变。
- 余烬枚举新增变体，联机协议 58 → 59。

# 召唤师「群灵」覆盖房间里的挑战 · 2026-11-01

召唤师胜利时召唤物还活着就补回骨灰，原来只在普通战斗与房间守卫战里生效；铃珠猎人、粪金龟狩猎、史东薇尔突围（男生女生向前冲）、泥头车生存不走普通战斗流程，用掉的骨灰不会补回。现在这四种也算：
- 挑战进行中（商店里铃珠猎人存在时、粪金龟计时期间、突围 / 泥头车进度为 Running 时）和普通战斗一样拍开战时的骨灰快照、记下用掉的骨灰；
- 击败铃珠猎人、狩猎结束、抵达葛瑞克门前、泥头车撑满时间时，召唤物还活着就登记补回，召唤物消失后到账（与普通战斗同一套流程）。
挑战开始前就召唤的骨灰不在快照里，不会补回。是男人就下一百层没有敌人，不涉及。

# 余烬“圣杯余响”改为增益 · 2026-11-01

圣杯余响原来是“喝圣杯瓶时对 4 米内敌人造成其最大生命 3% 的伤害”，改为给自己加增益：喝圣杯瓶后 20 秒内，造成的伤害提高 15%、受到的伤害降低 15%，再喝一口重新计时（`embers::ECHO_*`）。
- 参数：新增特效 9670015（`EmberAssets`，与以血还血同一个模板：攻击倍率 1.15，八种减伤倍率 0.85，持续时间 -1 由运行时控制），`ember-patch` 已更新 `scene-assets/regulation.bin`（只新增这一行，其余参数校验未变）。
- 运行时：喝瓶时记下增益截止时间，`embers::sync` 按时间挂上 / 摘掉（与以血还血相同）；不再算作作用在敌人身上的余烬，联机成员持有时在自己身上生效。品质（史诗）与奖励卡图标不变。

# 敌人“小姓”改名为“随从” · 2026-11-01

第二幕弱怪池里的 c3703（`enemy-pools.txt` 第 35 行）原来的显示名是日文用语“小姓”，改为“随从”。血条名称编号按名字在敌人池里第一次出现的位置算，改名不改位置，编号不变（名字仍唯一，不会让后面的编号错位）。
文字生成（`text-update`，`AffixTextFix`）原来遇到已有名字不一致就报错，现在允许 `PoolRenames` 里登记过的改名：把已有那一条换成新名，其余不一致仍报错。游戏里的血条要在 Windows 上重新跑一次 `text-update` 后才显示新名；战斗记录等直接读敌人池的地方已经是新名。

# 徘徊赐福改成真实道具 · 2026-11-01

徘徊赐福现在是背包里的实物道具（道具 7500110，`scene-builder/RetryItemAssets.cs`）：
- 物品行照强化石的写法：不能丢弃、寄存、掉落，不能在道具栏使用，最多叠 9 个；背包图标借用原版卢恩弧（道具 190）的图标（构建时从参数里读出编号）。
- 原生 `native/src/retry_item.rs`：每 0.5 秒把背包里的数量对齐旅程剩余次数——单人旅程进行中为 `Run::retries`（开局两个，游戏会弹出获得提示；重打本层后少一个），旅程结束、联机或不在旅程里时收回。发放是异步的，发出后等到账或 3 秒再发；收回用游戏自己的移除函数。
- 构建：`retry-item-patch` 只在 regulation 里加这一行（Linux 可运行，已更新 `scene-assets/regulation.bin`，其他参数逐字节校验未变）；`retry-item-text` 写名字与说明（item_dlc02 的 10 / 20 / 24 表，文字文件是 Oodle 压缩，需要在 Windows 上运行）；完整构建在 `NativeAssets` 里一并加入。

# 徘徊赐福：单人旅程死亡后重打本层 · 2026-11-01

单人旅程新增“徘徊赐福”，每局开局 2 个（`erdtree_tower::RETRIES`；联机旅程不使用，路线图也不显示）：
- 死亡时如果还有徘徊赐福，消耗一个，旅程不结束：回到路线图，本层的节点仍可选择、可以重打；生命与圣杯瓶恢复到进入本层时的值（`Run::retry_floor`，房间里没有进场快照时生命回满）。没有剩余时照常结束旅程。
- 覆盖的死亡：战斗中、胜利后进传送门前（这场胜利不算）、房间 / 事件里、出发准备中与传送途中、回大赐福时才发现的死亡；同一次死亡只处理一次（`death_retry`，角色复活后清除），不会连扣或在重打后又被判定结束。
- 敌人照原版留在场上，角色复活后自动撤下（与旅程结束时相同的 lingering 流程）；这场战斗在战斗记录里仍记为失败。
- 路线图右侧信息栏显示剩余数量（实心菱形为剩下的）；旧存档读入时为 0 个。

# 战斗场地的传送门：战斗中隐藏，胜利 1 秒后从场地正中破土而出（需要在 Windows 上重新生成地图） · 2026-10-31

- 位置：主题竞技场（`ArenaAssets`，含龙王场地）与独立战场（`BattlefieldAssets`）的传送门改放到场地正中（原版 Boss 的出生点），不再在场边。营地、商店、宝箱房的传送门不变。
- 出现方式（`scene-builder/PortalReveal.cs`）：传送门开场就关闭（看不见、不能交互）；脚下加一个默认关闭的地面金光特效区域（`AuraFfxAssets.Gold`，龙王场地倒计时用的同一个持续地面特效）。传送门光效事件改成：胜利旗标亮起 → 地面金光亮起 → 0.6 秒后传送门出现 → 挂上原来的传送门光效；旗标熄灭后事件重启，传送门与金光又关掉。
- 时间：原生 DLL 打完怪后亮起传送门的等待从 3 秒改成 1 秒（`reward_delay::PORTAL_DELAY`）。
- 自检：`SceneBuilder ... portal-reveal-test` 按真实事件结构造一份事件，改完写出读回，检查指令顺序与格式；正式生成时竞技场与战场的校验也会检查。
- 需要在 Windows 上用游戏文件重新生成后才生效：主题竞技场用 `arena-build` 模式，独立战场用 `battlefields` 模式（`full-build` 也会重建独立战场）；传送门模型本身不能做位移动画，“钻出来”的效果靠地面金光先亮、传送门随后出现，实机效果需要确认。

# 传说品质奖励卡的光效 · 2026-10-31

三选一里传说品质（品质 3，含传说余烬）的卡加了光效，走克制的路线（第一版的多层亮框、跑马灯光点、十字星芒与外飘火星显得廉价，已去掉）：
- `reward_ui::legendary_bloom`（画在卡面之前）：卡片背后一层暖金辉光，用一层层半透明圆角矩形叠出从边缘向外的平滑渐隐，缓慢呼吸（4 秒一次）。
- `reward_ui::legendary_frame`（画在卡面之后）：常亮的细金边；一段柔光沿金边缓慢滑过（约 6 秒一圈，按到光心的距离平滑衰减，没有光点和硬拖尾）；内沿一层很淡的暖光；物品图标背后一团柔和的暖金圣光；卡面内稀疏的细金尘缓缓上浮、微微闪烁；每 6 秒一道很淡的竖向扫光。
- 每张卡带相位差，整体跟随三选一的弹出 / 收尾淡入淡出。

# 路线图界面优化：右侧信息栏重做 · 2026-10-31

路线图（`native/src/map_ui.rs`）右侧原来是一条 165 像素宽的窄栏：小字写的地区、占满半栏的大号图例、ImGui 默认按钮。改成 236 像素宽的暗色金边信息栏（`map_ui::sidebar`），从上到下：
- 第几幕、主题名（标题字体）与地区，下接装饰线；
- 旅程状态：层数（细进度条）、生命与专注（红 / 蓝细条，原来传进来却没显示的生命专注字符串）、卢恩；
- 两列紧凑图例；
- 地图工具：选路 / 划线 / 擦除改成并排的主题按钮（当前模式金底，`map_ink::toolbar`），下面写当前模式的说明；
- 底部“旅程档案”“构筑”改成档案风格按钮（带手柄 / 键盘按键标签，构筑打开时显示“收起构筑”并高亮）。
鼠标移到图例的某一项上，这一项整行高亮，地图上所有同类型的节点平滑放大约 45%、加金色光圈与脉冲环，其余节点变淡（`map_ui::LEGEND_HOVER`，侧栏先画、路线图同一帧读取）。地图上“当前位置”“最终试炼”改成节点下方的小圆角牌子（深绿 / 深墨底、浅色字），不再把字直接压在纸和图标上。

# 界面打开时也锁住角色移动 · 2026-10-31

三选一等界面打开期间，原来只靠停掉游戏输入轮询（`PadCapture`）拦住按键，角色身上的保护只禁止攻击、跳跃、蹲下等动作（`disabled_secondary_actions`），不禁止移动：一旦输入漏到游戏（例如别的模组把轮询重新打开），在三选一里按左右切换卡片，角色也会跟着走动。现在 `input::ActionGuard` 同时设置 `disabled_movement`，界面关闭 350 毫秒后把两个标志都还原成打开前的状态。路线图、旅程档案等其他覆盖界面同样生效（这些界面打开时本来就不该走动）。

# 修复：召唤师带双生的灵唤铃时补回的是第二个骨灰 · 2026-10-31

召唤师「群灵」胜利时补回这场战斗用掉的骨灰，原来记录“用掉的骨灰”时只要和已记下的不同就会覆盖：双生的灵唤铃召唤第二只时，记录被换成第二个骨灰，于是补回的是第二个、第一个没还（与余烬说明“第二个骨灰照常消耗”正好相反）。现在每场战斗只记第一次召唤用的骨灰、记下后不再改（`runtime::first_used_ash`，带单元测试）：胜利时补回第一个，第二个按余烬说明照常消耗。两只用的是同一种骨灰时，同样只补回一个。

# 三选一奖励的弹出与收尾动画 · 2026-10-31

`native/src/reward_ui.rs` 的三选一奖励加了入场与离场动画（每组奖励出现时播放一次，打开 / 关闭详情不重播）：
- 弹出：背景暗色淡入；三张卡从下方依次升起（间隔 0.08 秒，略微越过再落回）并淡入；领取、详情、切换提示与跳过按钮最后淡入。
- 收尾：领取时选中的卡闪一下金光、外扩一圈光环并上浮淡出，其余两张下沉淡出，按钮与暗色一起淡出（0.45 秒），播完才提交领取；确认放弃时三张一起下沉。动画期间不接受输入。这一页不播放音效。
- 提交后到游戏切走这一页之前不再画；若 2 秒后仍没切走（提交没生效），重新显示并重播入场。
- 卡面贴图、图标、品质名特效与外框都随动画淡入淡出（`oath_art::button_alpha` 让纹理按钮也能半透明）。

# 三选一奖励页不再铺背景图：透出游戏画面 · 2026-10-31

三选一奖励（含奖励详情、跳过确认）的窗口改成透明，不再画大教堂背景图（`oath_art::background`），直接透出游戏画面。为了文字清楚只压一层暗色：整体约 45%，上下两端与左右暗角更暗（底部是按钮），卡片所在的中间最亮；奖励详情文字多，整体压到约 75%。卡面本身不透明，不受背景影响。立下誓约页仍用背景图。

# 按键提示统一：手柄 / 键盘自动切换的按键标签 · 2026-10-31

所有 ImGui 界面的按键提示改用同一套标签（`native/src/pad.rs`），样式与结算页、苦难律法页一致，不再写“[Enter / A]”“Esc / B”这类文字：
- 最后用的是手柄就画手柄键：A / B / X / Y 实心圆、LB·RB / LT·RT / View 圆角条、十字键（要按的方向画出小三角）；用的是键盘或鼠标就画键帽（Enter、Esc、Tab、Space、J、Q / E、PgUp / PgDn、方向键）。第一次连上手柄时直接切到手柄提示；键盘按键、鼠标点击或移动切回键盘提示（路线图上摇杆带动的鼠标移动不算）。键盘上没有对应键、只能点击的操作（跳过奖励、清空律法、复制种子），键盘提示里不画标签。
- `pad::badge` 画单个标签，`pad::hints` 画一行“[键] 说明”的操作提示，`pad::label_in` 给纹理按钮里的文字加标签，`pad::button` 代替 ImGui 默认按钮（沿用当前样式的底色与圆角），`archive_style::button_pad` 是档案风格按钮的带标签版本。
- 覆盖的界面：选择职业（底部提示、确认栏）、苦难律法（返回、旅程档案、清空、开始旅程）、结算页（返回大赐福 / 返回档案、复制种子）、种子输入（操作提示随设备换成手柄或键盘说明、开始与取消按钮）、通知与试炼奖励的确定按钮、旅程档案（各分页底部提示、返回）、武器偏好（升级、启用偏好）、路线图侧栏（档案、构筑）、构筑面板（开关提示）、三选一奖励（领取、详情、左右切换、跳过奖励与确认放弃）、奖励详情（返回、滚动说明）、立下誓约（确认、跳过；跳过按钮从 ImGui 默认的蓝色按钮改成同款纹理按钮）。

# 界面音效换成现成的免费音效 · 2026-10-31

结算页、选择职业、苦难律法用的 17 个界面音效不再自己合成，改用 Kenney（www.kenney.nl）的现成音效包，都是 CC0 授权（可随补丁分发、不要求署名）：
- 原始素材放在 `art-source/sfx-kenney/`（文件名为“包名_原文件名”，内容未改动；出处与授权见该目录的 `License.txt`）。
- `scene-builder/ui_sfx.py <仓库根目录>` 用 ffmpeg 把它们转成 `scene-assets/sfx/*.wav`（44.1 kHz、16 位、单声道），按用途统一平均响度（峰值不超过 -1 dB）；只做格式转换与音量调整。删除了原来的合成脚本 `scene-builder/summary_sfx.py`。
- 对应关系：hover（移动焦点、悬停）← UI Audio rollover2；confirm（选定、确认、选中律法）← Interface confirmation_001；close（取消、返回）← Interface back_002；open（打开页面）← Interface maximize_006（低沉柔和；原来的 open_002 高频太多、刺耳）；tick1–3（分数滚动）← Interface click_002 / 003 / 005（高频较少的轻咔嗒）；lock1–6（每一位停下）← Casino chips-stack-1…6；sweep（高光扫过）← Casino card-slide-2；stamp（评级砸下）← Impact impactBell_heavy_002；record（新纪录）← Interface confirmation_004；total（统计落定）← Interface drop_002。
- 播放方式与音量设置不变（`native/src/sfx.rs`，`tower-options.ini` 的 `sfx=0–100`）。

# 苦难律法页面重做：危机合约式的扁平布局 · 2026-10-31

参考危机合约的合约选择，`native/src/law_ui.rs` 改成深色扁平、琥珀色强调的布局（与结算页同一套配色和黑体）：
- 左边按“敌人 / 我方 / 经济 / 规则”分组，每组左侧是分类色竖条、名字、英文小标签与已选数量；每条律法链一行，坚不可摧、元素庇护、异常耐性三条短链并排一行，疲惫、断念并排一行。律法卡：图标格、名字、分数；选中的整张铺成琥珀色、右下角打勾，前置没满足的变暗，链之间的连线在两端都选中时亮起。悬停时卡片下方出现说明（效果、点击后会怎样、连带的前置）。
- 右边“已选律法”列表：琥珀色分数块、名字、效果（放不下时折成两行），细滚动条。
- 顶栏：返回（B）、旅程档案（键位 / View）、标题、历史最高（大号数字）。底栏：律法码、复制、清空（Y）、当前分数（大号数字，改动后滚动到新值）、评级进度条（老练 / 艰难 / 噩梦 / 危机，当前评级高亮）、琥珀色“开始旅程”按钮（X / Enter）。
- 动画与音效：入场时标题淡入、各行律法卡从左往右依次滑入、已选列表逐行滑入、底栏淡入；选中时卡片闪一下、对勾弹出、列表里那一行从右侧滑入并短暂高亮；选中、取消、清空、手柄移动焦点各有音效。
- 手柄方向键按新的显示位置移动：左右只在同一行里走，上下到最近一行里横向最近的卡片。
- 文字：标题、分类名、按钮与律法码用按 48 像素加载的大标题黑体（只含 ASCII 与这页的标题用字，`fancy_text::HEADING_CHARS`），其余用 26 像素的黑体，都只缩小不放大；黑体子集加入这页的字（`scene-builder/button_font.py` 的 SOURCES 加上 law_ui.rs）。
- Linux 预览：`summary-preview <输出目录> class=1920x1080` 同时录苦难律法的入场、悬停与点击选中。

# 选择职业：入场动画、二次确认与清晰文字 · 2026-10-31

- 入场动画（`native/src/class_ui.rs`）：标题落下、装饰线从中间展开；六张卡从下往上依次升起，插画自上而下显出（前沿一道亮线），落定时边框一闪；卡上文字与底部提示随后淡入，粒子特效也一起淡入。焦点在卡之间平滑抬起，外框按职业色呼吸。
- 二次确认：点击职业或按 Enter / A 只是“选定”——其余卡变暗，选定的卡加金色双框和“已选择”角标，底部升起“以「职业」开始旅程？”与“确认 / 重新选择”两个按钮。再点一次这张卡、点确认或再按 Enter / A 才开始（选定后 0.25 秒内的确认不算，按住 Enter 也不会连发确认）；Esc / B 或方向键取消选定，没有选定时 Esc / B 才返回。确认后选定的卡外扩一圈金光、全屏渐暗，约 0.45 秒后进入苦难律法。移动焦点、选定、确认、取消都有音效。
- 文字不糊：标题与职业名改用 32 像素加载的标题宋体，正文用 20 像素的正文宋体，都只缩小不放大（原来是把 20 像素正文放大到 1.25～1.9 倍）；正文从 16 像素加大到 18 像素。职业机制里的“-25%”改写成“降低 25%”：细横线的减号缩小后不到一像素高，会整个消失（启动器轮播里的介绍同步修改）。
- 结算页的黑体按屏幕密度加载（和正文一样），大号数字按全局缩放换算：之前高分辨率下黑体文字与大数字会按密度变小。
- Linux 预览：`summary-preview <输出目录> class=1920x1080` 按游戏里的方式（按密度加载字体）录选择职业的入场、选定、确认与离场，并渲染一张结算页；光栅化改成双线性采样，与游戏一致。

# 进竞技场不再切换游戏时间 · 2026-10-31

原来每场战斗进竞技场时会把游戏时间切到主题的钟点（龙王场地为 12 点）。联机成员跑在无缝联机下，时间由房主同步，成员自己再改时间会和同步打架，日志里成员进了法姆亚兹拉的地图后在入口上方悬空约 17 秒才落地（商店、服务房间不改时间，所以没有这个问题）。现在进地图不再切换时间，去掉了 `scenery::arena_time`。

# 最后一幕的 Boss 打完不再三选一 · 2026-10-31

第三幕 Boss 胜利后直接登顶（`Run::win_combat` 里直接结束旅程，不再生成奖励页），传送门的提示改成“交互后结束旅程”，交互后照常回大赐福看结算。前两幕的 Boss 仍然三选一。

# 每个职业的默认开局护符不同 · 2026-10-31

原来所有职业默认都带祖灵角，现在每个职业有自己的默认开局护符（`src/legacy.rs` 的 `default_talisman`，都是原版基础护符、强度与祖灵角同档，也不和各自四枚可解锁的护符重复）：

| 职业 | 默认开局护符 |
|---|---|
| 守誓骑士 | 大山羊护符（强韧度） |
| 狂战士 | 钩爪护符（跳跃攻击） |
| 影刃 | 掠夺浮雕坠饰（击倒敌人回复生命） |
| 星辉术士 | 蓝琥珀链坠（专注上限） |
| 祷誓者 | 恩惠露滴护符（缓慢回复生命） |
| 召唤师 | 祖灵角（击倒敌人回复专注） |

职业传承里没换过护符（存的是 0）的，下一局起自动用新的默认护符；已经换成解锁护符的不受影响。进行中的旅程不变。

解锁顺序也按强度从弱到强重排（Lv1 → 3 → 6 → 10）：

| 职业 | Lv1 | Lv3 | Lv6 | Lv10 |
|---|---|---|---|---|
| 守誓骑士 | 曲剑护符 | 大盾护符 | 龙徽盾护符 | 绿龟护符 |
| 狂战士 | 大槌护符 | 咆哮链坠 | 斧护符 | 红羽七刃剑 |
| 影刃 | 硬箭护符 | 染红凶刀 | 短剑护符 | 带翼剑徽章 |
| 星辉术士 | 染蓝凶刀 | 魔法师球护符 | 卡利亚徽章 | 蓝色舞娘 |
| 祷誓者 | 卡利亚徽章 | 古王护符 | 信徒的立誓布 | 献斗盾护符 |
| 召唤师 | 隐身面纱 | 信徒的立誓布 | 龙徽盾护符 | 绿龟护符 |

已经选用的护符如果按新顺序还没解锁，开局时退回这个职业的默认护符，等级够了再选回来。

# 旅程档案：武器偏好与防具幻化页面美化 · 2026-10-31

按概念图重画了这两页，逻辑不变：
- 共用样式 `native/src/archive_style.rs`：暗底金边的按钮（悬停时金色铺底、两端小菱形，不可用时灰掉）、带外发光的卡片、右上角金色角标、带放大镜与结果数的搜索框、页码圆点、菱形等级格、传承点徽记。两页都不再用 ImGui 默认的蓝色按钮与输入框。
- 武器偏好的画法挪到 `native/src/weapon_ui.rs`（`archive_ui` 按返回的动作处理切换分类、选中、升级与开关偏好）：左侧带边框的分类列表（每类配第一种武器的图标、选中项金色左边条），中间武器卡用菱形格表示研习等级、金点表示已启用，右侧详情显示传承点、研习等级、“现在 → 下一级”的权重与进度条，升级按钮在点数不够时灰掉并写还差多少。
- 防具幻化（`native/src/transmog_ui.rs`）：部位切换带代表图标，主题搜索框，防具卡改成图标在上、名字在下，正在用的挂“当前外观”角标；翻页按钮加页码圆点；右侧四个部位的当前外观围着所选部位的放大图，用金线连起来，点部位格就切换到这个部位。
- Linux 预览：结算页预览工具（`/home/tamikip/ui-preview/summary-harness`）也渲染这两页（防具目录按 reward-details.tsv 模拟）。

# 结算页改版：以本局评分为中心 · 2026-10-31

参考危机合约的结算画面，结算页改成扁平、高对比的布局（`native/src/run_screen.rs` 的 `summary_page`）：
- 左边是本局评分的大数字（每一位滚动后停下）和评级方框，下面一行写结果、职业与进度；超过往期最好的一局时显示「新纪录」，否则显示历史最高（如“S · 150”）。余烬与誓约压成一行小图标，方向键或鼠标切换余烬看效果。
- 右边是苦难律法：律法等级（老练、艰难、噩梦、危机）、项数与律法码，接受的律法节点图标网格（多于 18 个时只留图标），下面是旅程统计（层数、Boss、精英、战斗）。
- 评分（`src/score.rs`，按旅程记录算，往期旅程也能算，参考危机合约）：**评分就是苦难律法分数**；评级按走到哪里：S 登顶（三幕全部通关）、A 走到第三幕、B 第二幕、C 第一幕。新纪录先比评级、再比评分。
- 往期最好的一局不算调试旅程；从旅程档案打开的往期结算不显示新纪录。
- **入场动画**（约 3 秒，动画中按确认或点一下跳到结尾，放完后才是关闭）：右侧面板从上往下擦开（边缘一道金线）、律法图标像翻牌一样依次翻开 → 本局评分每一位老虎机式滚动、从左到右减速停下（带回弹、停下时闪亮、格子下闪金线）→ 一道高光扫过数字（只照亮笔画）→ 评级砸下（落点阴影收拢、放大落下越过再回来、闪光、冲击环、八道速度线、十四片金色碎片、左边震动）→ 结果逐字打出、新纪录带回弹弹出并闪白 → 旅程统计逐行落下（背后亮条、数字从 0 涨上去）→ 余烬图标与誓约徽记依次弹出、熟练度逐字打出、底线从中间长出、按钮依次滑入。
- **待机**：背景斜纹缓慢漂移、金尘上浮、四周暗角；评级外圈呼吸发光；高光每 6 秒扫过一次数字；新纪录定时扫过高光；余烬选中下划线平滑滑到选中的图标；按钮悬停时亮色从左往右铺满、字距微张。
- **离场**：确认后一道带金边的斜向暗幕从右往左扫过（0.32 秒）再关闭。
- 笔画字的淡入用不透明的颜色过渡，避免半透明笔画在转角叠出深色块；右侧擦开用底层裁剪栈（`igPushClipRect`），文字也一起被裁。
- **音效**（`native/src/sfx.rs`）：用 Windows 自带的 winmm（waveOut）从内存播放 `scene-assets/sfx/*.wav`，每个音效单独一个输出句柄、由系统混音，最多同时 8 个。打开、滚动的“嗒”（三种轮流）、每一位停下的咔嗒（lock1–6）、高光扫过、评级砸下、旅程统计落定、新纪录、按钮悬停与按下、离场。音效用 Kenney 的 CC0 现成音效（见下方“界面音效换成现成的免费音效”）。音量：`tower-options.ini` 里 `sfx=0–100`（默认 70，0 关闭）。
- Linux 预览：`/home/tamikip/ui-preview/summary-harness`（只编译结算页，其余模块为空实现），`summary-preview <输出目录>` 生成绘制数据，`raster <输出目录> scene-assets` 光栅化为 PNG。

# 商人挑战与铃珠 · 2026-10-30

击倒商店商人会触发铃珠猎人；击败后随机获得武器、防具、护符铃珠中的一种。本局内叠加、联机全队共享，每颗从下一次进店起增加 5 件对应商品。每间店只能挑战一次，当前店库存不刷新。联机需全队仍在商店；其他服务 NPC 保持保护。详见 [商人铃珠机制](reference/merchant-bells.md)。

# 联机兼容性修正（余烬、苦难律法、Boss 词条、战斗记录等） · 2026-10-30

逐项排查了联机（房主与成员）下与单人不一致的地方，能在代码里修的一起修了：

- **作用在敌人身上的余烬对成员也生效**：鲜血君王的赐福、永冻吐息、死诞之焰、荆棘之躯、灵骸迸裂。成员在本机算出要施加的效果（`embers::Strike`：异常积累、按百分比扣血、荆棘反弹，按敌人在名单里的位置指定目标），随每 200 毫秒一次的汇报带上最近 32 条（`Report::strikes`，带序号），房主按序号执行没执行过的（`embers::Fight::apply_remote`）。房主按汇报里成员的余烬核对（`Strike::valid`），没带对应余烬的请求丢弃；荆棘反弹的伤害有上限，对 Boss 照常按最大生命 1% 封顶。
- **余烬只算自己的命中与击倒**：联机时看敌人的 `last_hit_by`，只算本机玩家与本机召唤物的（吸血、癫火、以血还血、噬魂者、灵魂收容、饱食、众灵的盛宴、死诞之焰、出血与冻伤积累都不再吃队友的伤害与击杀）。单人不变。
- **苦难律法「精英成双」联机也生效**：原来联机的敌人一起出，「精英成双 I/II」只加分没效果。现在房主与成员按同一规则（`encounter::may_spawn_paced`、`runtime::member_held`）各自晚一点放出后一只精英的预置实体；房主还在等的精英不算“未绑定”，成员也不等它，开战与胜利照常。
- **苦难律法限时**：成员也有倒计时与超时失血（原来只有房主）。
- **Boss 词条**：成员也显示词条与黄金护盾提示（护盾的时机跟房主：看到 Boss 身上出现护盾效果开始倒计时）；腐败每个人在本机给自己积累；荆棘只把自己（与自己召唤物）打的伤害反弹给自己（原来全队的伤害都反弹给房主）；吸血按全队受到的伤害回血；嫉妒按全队的喝药次数（与律法「嫉妒的世界」相同）。
- **成员的战斗收尾**：成员胜利时也拿 Boss 词条的额外卢恩、也记战斗记录（结算回顾、职业熟练度的精英与 Boss 加成、灵光「30 次 Boss 胜利」都按它算）；全队倒下时房主与成员都记下这场战斗（原来联机的败仗没有记录）。
- **孤狼**：联机成员与联机守卫战也不开放召唤点（原来只有房主与单人检查）。
- **召唤师「群灵」**：联机守卫战胜利时也补回骨灰（守卫战开始时也拍骨灰快照）。
- **竞技场旁的 NPC**：成员开战后也留着（原来只有房主留着）。
- **宝箱爆炸**：联机时不致死（至少留 1 点）。房间里没有战斗胜利，倒下的人等不到救援，全队会卡在这个节点。
- **无缝联机下的重要物品**：灵唤铃、磨刀石等是重要物品，`items()` 在无缝联机下读不到，改用读全部列表的 `loot::count` / `loot::bag_items`：不再每次出发都多发一个灵唤铃；买到的磨刀石记进已获得，商店与奖励不再重复出；事件奖励的“已有不再发”也看得到重要物品。
- 联机协议 42 → 43（汇报多了余烬与敌人侧效果）。

**这次没修（需要实测或 Windows 端的地图）**：
- 联机时在“是男人就下一百层”、风暴城堡、战车事件里倒下的人不会被救起（救援只在战斗胜利后触发，且坠落位置不能直接原地救起）。
- 联机时有人带着石剑钥匙，没钥匙的队员看到的也是上锁的房间（房间布置全队共用）。
- 无缝联机下新开一局时，另一份重要物品列表里上一局的物品可能留着（清背包只清当前列表）。
- 第三幕的英雄石像鬼双人组、事件房里第二波守卫、主题场地、仅单人 Boss、满月女王的联机同步：都需要在 Windows 上补联机实体或重建地图。
- 房主给敌人挂的效果（律法强化、黄金护盾）在成员那边是否同步，影响成员打出的伤害，需要实测。

**待实测**：
- 日志 `TOWER_EMBER party hit/kill by … counted=true/false`（每场战斗各记第一次）。自己的命中应为 `counted=true`、队友的为 `false`；如果自己的命中也是 `false`，说明 `last_hit_by` 在联机下不可靠，联机时余烬会全部失效，需要回报日志。
- 成员带出血余烬时，房主那边敌人应积累出血；被拒的请求记 `TOWER_EMBER member … strike rejected`。
- 「精英成双」：联机精英战第二只精英在第一只倒下（或半血）后才出现，开战、胜利不卡住。
- 成员能看到 Boss 词条与律法倒计时。

# 新余烬：四个叠层余烬（层数不设上限） · 2026-10-30

层数靠战斗里的事件累积，整局保留（存进 `Run::ember_stacks`，旧存档读进来是 0 层），死了这局结束就清零。只记拿到余烬之后的事件。

| 余烬 | 品质 | 叠层方式 | 每层效果 |
|---|---|---|---|
| 噬魂者 | 史诗 | 击倒得魂：小怪 1、精英 3、Boss 10，每 10 魂一层 | 攻击 +2% |
| 处刑之链 | 史诗 | 每次致命一击一层 | 致命一击伤害 +6%（只对致命一击生效） |
| 屠神者 | 传说 | 每赢一场精英战或 Boss 战一层 | 最大生命 +4%、攻击 +2% |
| 灵魂收容 | 史诗（召唤流） | 召唤物在场时击倒敌人一层 | 召唤物伤害 +3%，受到的伤害 ×0.98（逐层乘算，不会到 0） |

- 规则与数值在 `src/embers.rs`（`Stacks`、`Gain`、`stack_rates`）；屠神者在 `Run::win_combat` 里加层，其余由运行时按战斗事件加层。升层时屏幕上方提示，构筑面板显示当前层数与效果。
- 层数不设上限：每种余烬在 `SpEffectParam` 里只有两行（`scene-builder/EmberAssets.cs`，9670060/61、70/71、80/81、90/91），运行时（`native/src/embers.rs`）把当前层数的倍率写进没挂着的那一行、先挂新的再摘旧的，正在生效的那一行不改。
- 处刑之链照原版暗杀者赤红匕首的写法，致命一击时给自己挂一个 1 秒的标记（9670005–07），运行时看到标记出现就加一层；增伤照搬短剑护符的写法（`stateInfo` 367 + `throwAttackParamChange`）。
- 修正：最后一只敌人倒下的那一帧就判定胜利，余烬原来看不到这次击倒（Boss 总是最后倒下，噬魂者拿不到 Boss 的 10 魂，饱食、吸血在最后一击上也不触发）；现在胜利那一帧再结算一次。
- 徽记 990017–990020 由 gpt-image-2 生成（`scene-assets/ember-art/emblems-stack.png`）。联机协议 41 → 42（存档多了层数字段）。
- **待实测**：日志 `TOWER_EMBER stack`；背刺、弹反处决后处刑之链是否加层。

# 联机成员的余烬生效（作用在自己与召唤物身上的） · 2026-10-30

原来余烬的战斗结算只在单人与房主那边运行，成员拿到的余烬除了无声处刑和屠神者都不起作用。现在成员也结算（`runtime::member_embers`）：敌人按地图里的预置实体找（与 Boss 血条相同的找法，倒下的也算，用来判断击倒），只作用在自己与自己的召唤物上。

- 成员生效：米凯拉之刃、荷莱·露的再起、古龙之心、以血还血、癫火狂热、噬神之蛇的饱食、四个叠层余烬、仿身泪滴的替身、众灵的盛宴、灵唤铃的号令、双生的灵唤铃。
- 作用在敌人身上的余烬原先只限房主，后来改为成员算出后交给房主执行（见「联机兼容性修正」）。
- 房主在生命归零时就判定胜利，被处决的敌人在成员那边要等动画播完才倒下：成员收到胜利后继续结算到传送门领奖励为止，加的层数同时记进等传送门时暂存的旅程，不会丢。
- 联机时命中与击倒原先不区分是谁打的，后来改为按敌人的 last_hit_by 只算自己的（见「联机兼容性修正」）。

# 双生的灵唤铃支持联机 · 2026-10-30

去掉了“只限单人”的限制，房主与成员都能召第二只（两者的召唤点都经过 `Spirits::poll`，重新开放召唤点、放开使用检查、被拒时补回骨灰的做法与单人相同）。
- **待实测**：联机时两只召唤物能否同时在场、队友那边能否看到第二只；日志 `TOWER_TWIN`（`alive spirits=2`）。

# 骨灰刷新上限：取骨灰与武器中较高的，不再 +1；用掉也不掉级 · 2026-10-30

- **刷出上限**：奖励与商店里刷出的骨灰最高为“当前骨灰等级”，不再 +1。当前骨灰等级 = max(本局持有过的骨灰最高等级, 武器等价强化等级换算成 +0～+10)（`rewards::spirit_level_now`）。营地调灵仍是升到“当前骨灰等级 +1”，这是提高上限的方式。
- **不会掉回低等级**：持有过的最高等级只升不降，原来只在战斗胜利与调灵时记录；骨灰召唤后会用掉，拿到就用的高等级骨灰可能没被记下。现在领取骨灰奖励时、每场战斗开始时也记录一次（开战快照）。
- 新旅程启用（`Run::spirit_rules` = 1）；上一版的存档为 0，仍按“持有过的最高等级 +1”，待领取的奖励照常读取（`tests/upgrade_compat.rs` 覆盖）。
- 调灵完成提示（9500157）的文字随下次 `recovery-text` 更新。

# 精英房改为一只一只上；苦难律法新增「精英成双 I / II」 · 2026-10-30

- **默认**：精英战里来自精英怪池的精英一只一只上场，前一只倒下后下一只才出来。Boss 池的精英版双人组（如尊腐骑士双人组）、普通房、Boss 房、联机都不变。
- **苦难律法「精英成双 I」**（敌人路线，接在强敌 III 之后，10 分）：前一只精英生命降到一半时，下一只上场。
- **「精英成双 II」**（接在 I 之后，20 分）：两只精英同时上场。
- 实现：`encounter::Pacing`（一只一只／半血／一起）与 `Pacing::waits`，运行时按前面精英的生命判断这只要不要等（`may_spawn_paced`）。
- 图标为新生成的原创图（`art-source/law-icons/pair.png`，提示词同目录），两级共用；`scene-builder/law_icons.py` 重新打包图标集（18 个）。
- **律法改为 64 位记录**：原来 32 个节点正好用满。前 32 个节点的律法码与校验算法不变，旧律法码、旧纪录照常读取（新增测试按旧算法逐个核对）；选了新节点的律法码为 8 位。满律法 510 分。
- 联机协议 41（律法与出怪规则变了，队友需同一版本）。

# 咒剑士不再出现在普通房 · 2026-10-30

第一幕普通房后几层的“强怪”位置不再抽到咒剑士（DLC），与猎犬骑士相同（`native/src/enemies.rs` 的 `NOT_IN_ORDINARY_ROOMS`）；第一幕的精英战照旧会出现。联机协议沿用 40（抽选由各自算出，队友需同一版本）。

# 升级价格改为每 20 级一档 · 2026-10-30

阶梯价格的档位从每 10 级改为每 20 级（`native/src/level_cost.rs` 的 `STEPS`），每级价格不变：

| 本局已升 | 每级 |
|---|---|
| 第 1～20 级 | 1000 |
| 第 21～40 级 | 1500 |
| 第 41～60 级 | 2500 |
| 第 61 级起 | 3500 |

升满 30 级共 35000 卢恩（上一版 50000），升满 60 级共 100000。全局规则，进行中的旅程下次加点就按新价格。

# Boss 词条：腐败改为攻击附带、再生与吸血按幕开放 · 2026-10-30

- **腐败的**：原来是身边 5 米内每秒积累腐败（光环）；现在改为攻击附带猩红腐败：Boss 战里玩家每次受伤积累一次（原版“NPC：猩红腐败”的复制，每次 20；苦难律法“词条强化”时每次两次），同一次攻击的多段伤害 0.4 秒内只算一次。Boss 身上的腐败光效保留。
- **再生的**：第二幕起才会出现；**吸血的**：第三幕起才会出现（`Affix::first_act`）。第一幕的 Boss 不再带这两个，第二幕不带吸血。组合表与血条名称编号不变。
- 进行中的旅程之后的 Boss 立即按新规则；联机协议沿用 40（词条由各自按同一规则算出，队友需同一版本）。

# 第二幕的巨型螯虾改为精英 · 2026-10-30

巨型螯虾（模型 4420）从第二幕小怪移到第二幕精英池：普通战前几层不再出现，精英战与普通战后几层的强怪可以抽到。卢恩按第二幕精英（1100 → 3200，实际 5120），强度档位按第二幕精英（7 → 9）。联机地图里它已有 3 个预置实体，精英一场最多用 2 个，够用。

- 已在 Linux 上对仓库内 regulation 依次运行 `balance-patch`（只改了它的卢恩一格；补丁按文件名找 NpcParam 时兼容反斜杠路径，Linux 上也能跑）与 `tower-scaling-patch`（只换了它的档位效果）。
- 第二幕可抽的小怪从 8 种变成 7 种：前四场普通战的 8 只小怪里会有一种重复一次（测试改为按实际种数核对）。
- 联机队员需要同一份 regulation.bin。

# 全局降低敌人伤害：档位攻击倍率 ×0.8 · 2026-10-30

爬塔敌人（小怪、精英、Boss，共 446 行参数）的强度档位改用爬塔自己的档位效果 9641000 + 档位×10：复制原版区域强度 7000 + 档位×10，**生命倍率不变，五种攻击倍率乘 0.8**（`scene-builder/TowerScalingAssets.cs` 的 `TierAttackScale`）。原版的区域强度行不改，原版地图上的敌人（跑酷、战车试炼等）照旧。

| 档位（用在） | 攻击倍率 原来 → 现在 |
|---|---|
| 2（第一幕小怪、精英） | 1.20 → 0.96 |
| 3（第一幕 Boss） | 1.49 → 1.20 |
| 7 / 9 / 10（第二幕） | 1.83 / 2.28 / 2.47 → 1.46 / 1.82 / 1.98 |
| 12 / 14 / 16（第三幕） | 3.24 / 3.53 / 3.64 → 2.60 / 2.82 / 2.91 |

每层递增（每层攻击 +1.5%）、Boss 词条与苦难律法照旧叠乘。档位效果由 `tower-scaling-patch` 生成，`reference/tower-scaling-report.tsv` 记录档位数值。改系数后重跑同一模式即可。联机队员需要同一份 regulation.bin。

# 商店涨价与升级价格调低 · 2026-10-30

- **商店**：价格随旅程位置从第一幕第 1 层的 100% 线性涨到第三幕最后一层的 **150%**（原来 200%，`SHOP_PRICE_END`）。例如 5000 的商品最后卖 7500（原来 10000），20 的小件最多 30。已生成的货单不变，特殊商品（石剑钥匙、磨刀石、圣杯滴露）每次打开按当前位置重算。
- **升级**：阶梯价格调低（`native/src/level_cost.rs` 的 `STEPS`）：

| 本局已升 | 每级（原来） |
|---|---|
| 第 1～10 级 | 1000（1000） |
| 第 11～20 级 | 1500（2000） |
| 第 21～30 级 | 2500（3500） |
| 第 31 级起 | 3500（5000） |

升满 30 级共 50000 卢恩（原来 65000）。两项都是全局规则，进行中的旅程立即生效。

# 修正：联机时第一幕的满月女王蕾娜菈没有 AI · 2026-10-30

蕾娜菈在 10-28 改为直接生成第二阶段（`c2031`，参数 20310124 / AI 20310100）。单人由 DLL 直接生成，没问题；联机用的是地图里预置的实体（战斗槽 48010299、守卫槽 51010299），这些实体还是一阶段模型 `c2030`，需要在 Windows 上运行 `party-boss-model-sync` 同步，而仓库里的联机地图之后没有更新（v100 也是这样打包的）。模型、动作与参数对不上，联机时她会站着不动。

- 临时修正：`native/src/enemies.rs` 的 `PARTY_UNSYNCED`，联机的 Boss 战暂不抽蕾娜菈（单人照常）；`boss-pool.txt` 的 `party` 标记不动，以后重建联机地图时实体照常追加。
- 彻底修好：在 Windows 上运行 `SceneBuilder <游戏目录> <输出目录> scene-assets party-boss-model-sync`，把输出的 `map/mapstudio/*.msb.dcx` 复制回 `scene-assets/map/mapstudio`，再从 `PARTY_UNSYNCED` 里删掉蕾娜菈。
- 顺带修正原生测试 `appended_bosses_have_party_slots_and_reach_boss_rosters`：只核对第一批追加的 13 个 Boss（序号 153 起的 DLC Boss 另有测试），预览名单的位置按新的追加顺序。
- 日志依据：附件日志是 v99 的联机房主日志，里面没有蕾娜菈这一场；若单人也出现没有 AI，请提供那一场的日志。

# 修正：联机客机的召唤师胜利后不补回骨灰 · 2026-10-29

召唤师「群灵」（胜利时召唤物还活着，这次召唤不消耗骨灰）在房主和单人上正常，客机上从不补回。原因：客机不在本地生成敌人，没有本地的战斗记录，而“开战时拍骨灰快照、记下用了哪个骨灰”以本地战斗记录为前提，客机从没拍过；收到房主胜利的那段处理里也没有补回这一步。

现在客机在已同步上敌人、还没收到胜利的这段时间同样算作战斗中（拍快照、记录用掉的骨灰）；收到胜利时与房主一样执行补回，并让召唤物离场（扣次数若在离场时才发生，离场后补回）。日志 `Spirit ash kept after victory` / `Spirit ash kept after the summon left`。待双客户端实测。

# 强化石：营地强化凭证保留下来，三选一也会出 · 2026-10-29

原来的“营地强化凭证”改为**强化石**（物品 7500100）：

- **可以保留、可以叠放**（最多 99）：每到营地发一块，离开营地不再作废；新旅程开始时清空（原来进大赐福时清空）。
- **三选一奖励**：新旅程的普通战与精英战有 15% 的概率把中间那个奖励换成强化石（`STONE_CHANCE`，余烬仍占最后一个），卡片为史诗（紫色），图标是新生成的紫色强化石（990104）。旧存档没有这项（`Run::stone_rewards`），待领取的奖励照常读取。
- **用法**：营地铁匠强化武器、护符升阶、营地小红帽调灵各用一块；**商店**菜单新增“强化武器”，同样用一块（与营地铁匠相同，低强化武器追上持有武器的最高等效等级）。
- **营地的一次服务**：补瓶会用掉营地发的那块；在营地用掉任意一块强化石（强化、升阶、调灵）也算用掉这次服务（之后不能补瓶）。服务用掉之后，身上还有强化石仍可以在营地继续强化、升阶、调灵。
- **参数**：`smith-stone-patch` 把叠放上限改成 99、背包图标改用原版失色锻造石 [9] 的图标编号 2020（只引用编号）；已在 Linux 上对仓库内 regulation 运行，其他参数不变。完整构建（`SmithAssets.Build`）同步。
- **需要在 Windows 上更新文字**：`SceneBuilder <游戏目录> <输出目录> scene-assets smith-stone-text`，把输出的 `msg/zhocn/item_dlc02.msgbnd.dcx` 复制回 `scene-assets/msg/zhocn`（物品名改成“强化石”与新说明）；未更新前背包里仍叫“营地强化凭证”。商店的“强化武器”沿用已有文字，不需要更新。
- 联机协议 40（奖励种类变了，队友需要同一版本）。

# 三选一卡片：特殊奖励补上图标 · 2026-10-29

武器强化、圣杯扩容、记忆扩容、卢恩四种奖励原来没有图标，卡上只写两个字。现在用原创生成的图标（gpt-image-2 一次生成 2×2 图集 `scene-assets/reward-art/extra-icons.png`，提示词在同目录 `extra-icons.txt`；不复制原版资源），`scene-builder/extra_reward_icons.py` 切成 `reward-icons/990100–990103.rgba`，`native/src/reward_ui.rs` 的 `EXTRA_ICONS` 对应。图标文件缺失时照旧显示两个字。

# 修正：单人死亡时敌人立刻消失 · 2026-10-29

原来判定玩家死亡的同一帧就把这场的敌人关掉，紧接着的本局结算又撤一次，所以“你死了”画面里敌人凭空消失。现在死亡时不撤；本局结算（死亡或通关）时把这场的敌人先留在场上（`Runtime::lingering`），玩家活着（复活回到大赐福，或通关）5 秒后再撤，最多留 15 秒。日志 `Ended run enemies retired after … s`。

# 修正：联机时被处决的最后一只敌人成员拿不到卢恩；敌人死后立刻消失 · 2026-10-29

现象：每场最后一只敌人用处决（背刺、弹反处决）打死时，只有房主拿到卢恩，成员视角里这只敌人直接消失、不掉魂。

原因：房主在敌人生命归零时就判定胜利并通知全队；被处决的敌人要等处决动画播完才真正死亡。成员收到胜利后立刻把这场的敌人实体撤下，敌人在成员的游戏里还没走到死亡，卢恩（每个人在自己的游戏里敌人死亡时才发）就发不出来。普通击杀几乎立即死亡，所以只有处决会出问题。

修正（`native/src/runtime.rs` 的 `finish_victory_cleanup`）：成员收到胜利后不再立即撤下敌人。死掉的敌人留着尸体（死亡动画、倒地、掉卢恩都与单人一致，不再“死了立刻消失”），开始传送离开时才一起撤下；收到胜利 8 秒后仍在本机活着的敌人（与房主不同步）单独撤下，免得在选奖励时打人；换了一场联机则作废，不会撤到新一场的敌人。日志 `Party victory cleanup on departure`、`Party victory: removed … enemies still alive locally`。待双客户端实测。

# 调试菜单：无敌与秒杀 · 2026-10-29

调试菜单（F8）“状态”页新增两个开关：
- **无敌**：敌人打不中玩家，玩家也不会死（生命低于 0 时留 1 点；mod 自己扣的生命，如腐败光环、律法失血，仍会扣但不致死）。
- **秒杀**：玩家每次命中造成 9999999 伤害（含 Boss）。

用的是游戏自带的调试标志（`WorldChrManDbgFlags` 的 `player_no_dead`、`all_no_hit`、`player_exterminate`），由 `debug_menu::apply_cheats` 每帧写入，只在单人生效：联机（含无缝联机）或调试菜单不可用时自动全部关掉。打开或关闭开关会把旅程标记为调试旅程（不计入苦难律法纪录）。待实测确认这几个标志在正式版游戏里生效。

# 余烬「米凯拉之刃」吸血 2% → 8% · 2026-10-29

造成伤害的 8% 转为生命（`src/embers.rs` 的 `LIFESTEAL_PERCENT`，说明文字同步引用）。仍只按命中计算（单次掉血不低于敌人最大生命 0.3%），出血等持续伤害不吸血。品质为传说。

# 余烬分品质（只有史诗与传说） · 2026-10-29

每个余烬按强度定为史诗或传说（`src/embers.rs` 的 `Ember::quality`）。抽余烬时先掷品质，再在这个品质里挑没拿过的；传说的机会按装备品质概率里“传说 : 史诗”的比例换算（`embers::odds`），第一幕开头约 15%，随旅程进度涨到第三幕末约 28%。抽到的品质已经拿完时换另一档。

| 品质 | 余烬 |
|---|---|
| 史诗 | 无声处刑、鲜血君王的赐福、永冻吐息、死诞之焰、古龙之心、以血还血、癫火狂热、圣杯余响、荆棘之躯、仿身泪滴的替身、灵骸迸裂、众灵的盛宴、灵唤铃的号令 |
| 传说 | 荷莱·露的再起、双生的灵唤铃、米凯拉之刃、噬神之蛇的饱食 |

- 奖励卡按品质画卡面与名字颜色（传说整名金色流光），类别写成“余烬 · 史诗／传说”，保留余火色外框；构筑面板里的余烬名也按品质着色。
- 新旅程启用（`Run::ember_rules` = 1）；旧存档为 0，仍等概率，待领取的奖励照常读取。联机协议沿用 39。

# 转阶段 Boss 检查与卡关保险 · 2026-10-29

逐个核对了 Boss 池里会转阶段的 Boss（生成的形态、二阶段的触发方式）：

| 类型 | Boss | 爬塔里的表现 |
|---|---|---|
| 直接用二阶段形态 | 蕾娜菈、荷莱·露、玛利喀斯、米德拉 | 没有转场 |
| 二阶段靠地图事件 | 玛莲妮亚（开花）、拉达冈（艾尔登兽）、约定之王拉塔恩、梅瑟莫、“恶兆之子”蒙格 | 只有第一阶段，打到 0 血正常死亡 |
| 二阶段不在地图事件里（由 AI 或角色自身处理） | 葛瑞克、“鲜血君王”蒙格、蒙葛特、蕾拉娜、罗米娜、神兽舞狮、黄金河马、融泥骑士 | 照常转阶段（待实测） |

依据：敌人随机器（thefifthmatt/SoulsRandomizers 的 `diste/Base/events.txt`、`enemy.txt`）整理的原版地图事件。约定之王拉塔恩与梅瑟莫的一、二阶段是两个独立的敌人实体，一阶段生命降到 65%（拉塔恩，事件 20012811）／50%（梅瑟莫，事件 21012811）时由地图事件换成二阶段实体并播放过场；玛莲妮亚由事件在生命降到 1 时转阶段，“恶兆之子”蒙格在 60% 时由事件转阶段。爬塔用的拉塔恩（52201089）、梅瑟莫（51301099）参数行没有“死亡后消失”（4301），推断是一阶段实体；对应的二阶段大概是 52200089、51300099，可在 Windows 上用 `arena-candidates` 列出 m20_01 / m21_01 的 c5220_9000/9001、c5130_9000/9001 部件参数确认。

- 参数里没有任何带“不能死亡”（`noDead`）的效果，Boss 行也没有常驻锁血；原版的“第一阶段打不死”由地图事件在开战时设置，爬塔不运行这些事件，所以不会卡成打不死。核对用的查询加在本机的参数转储工具里（`nodead` 模式）。
- **卡关保险**（`native/src/dual_bosses.rs` 的 `LockGuard`）：防止 AI 自己在转阶段时把生命锁在 1 点、等事件接手。Boss 房的 Boss 连续 10 秒停在正好 1 点生命：先把生命设为 0；仍被锁回 1 的，再过 10 秒藏起来并标记死亡，让战斗按胜利结束。日志关键字 `TOWER_BOSS_GUARD`，出现时说明那个 Boss 有锁血转阶段，请把日志发回来。只由房主（或单人）执行。

# 同品质的重复词条也叠加 · 2026-10-29

词条是装备的常驻效果（9850000 + 种类×10 + 品质），游戏对同一个效果编号只保留一份：原来两件装备带同一词条、同一品质时只算一次（不同品质本来就会叠加）。现在同品质的重复词条也叠加：

- `scene-builder affix-stack-patch`（`AffixStackAssets.cs`）给 84 个词条效果各复制 10 份数值相同、编号不同的效果（9880000–9889209，份数 n 的编号 = 9880000 + n×1000 + 原编号偏移，n 为 0～9）。其中第 0 份用于补足原版未激活的武器词条。
- 六个武器装备栏与四件防具均计入词条，收起、切换左右手及双手持握不影响加成。`native/src/affix_stack.rs` 按装备件数和原版实际已挂上的效果补足份数，避免重复计算；卸下装备后撤去对应补充效果。构筑面板采用相同的六武器栏范围，背包、箭矢和护符不计入。
- 叠加方式与不同品质相同：百分比类相乘（两件“稀有·各类攻击伤害 +3%”≈ +6.1%），点数类（耐力恢复速度）相加。
- 联机队员需要同一份 regulation.bin 与 DLL；此改动使用协议 74／手动联机 49，避免旧参数版本混连。待实测：可用“活力”（最大生命 +%）在状态栏核对。

# Boss 词条：黄金律法的金光修复，移除傲慢的 · 2026-10-29

- **黄金律法的护盾看不见**：全身光效同一时间只显示优先级最高的一个。护盾原来用的原版黄金壁垒、黄金雷电附加优先级都是 70，与傲慢的白金光、嫉妒的黑焰一样高；Boss 同时带这些词条时，先挂上的一直占着，护盾展开时金光出不来。现在护盾用自己的光效行 9620090、9620091（复制这两个原版光效，只把优先级提到 100、99），原版行不改，玩家自己用黄金誓言等照旧。由 `scene-builder/BossAffixAssets.cs`（`boss-affix-patch`）生成，已在 Linux 上对仓库内 regulation 运行，校验其他光效与效果不变。
- **移除傲慢的**：`src/boss_affixes.rs` 的 `RETIRED`，抽词条时跳过；枚举、组合表与血条名称编号保留（旧组合序号不变），参数行也保留不动。进行中的旅程之后的 Boss 也不再抽到。联机协议沿用 39。

# 移除 Boss 专属数值加强 · 2026-10-30

移除 158 行 Boss 参数上的常驻效果 9640050，以及该效果行；Boss 不再额外获得最大生命 ×1.25、五种攻击力 ×1.10。精英怪与小怪不变。

- `tower-scaling-patch` 会清理旧效果引用和效果行，重复生成不会恢复此加成。
- 原有档位、每层递增、Boss 词条、苦难律法及多人缩放保留。联机队员需要同一份 regulation.bin。

# 移除 Boss：艾斯缇 · 2026-10-29

第二幕 Boss 池去掉艾斯缇（“黑暗弃子”艾丝缇；“黑暗繁星”那只本来就不在池里），第二幕 Boss 战 17 → 16 个选项。做法与铃珠猎人相同：`native/src/enemies.rs` 的 `encounter_allowed` 排除，Boss 战与精英战都抽不到；`boss-pool.txt` 的数据行、名称编号与联机实体保留不动。联机协议沿用 39。

# Boss 池追加 5 个 DLC Boss（已补联机预置，待双端实测） · 2026-10-29

| 幕 | Boss（名称序号） | 原版参数 |
|---|---|---|
| 2 | 融泥骑士（153）、黄金河马（154） | 50200087 / 50100098 |
| 3 | “狂龙”贝勒（155）、约定之王拉塔恩（156）、“穿刺者”梅瑟莫（157） | 51200085 / 52201089 / 51301099 |

- 只当 Boss：精英战与普通战抽不到（同一幕能当 Boss 的组合不进精英战，新增测试锁定）。参数行按原有流程会带一个精英版（编号 +1），不会被用到。
- 第二幕 Boss 战 15 → 17 个选项，第三幕 12 → 15 个（含卡利亚双骑组合）。
- **单人／联机**：第 11 列已改为 `party`；追加第二幕实体 48020296–48020297、第三幕实体 48030209–48030211 及对应守卫实体和激活事件，原有槽位与名称编号不变。龙王平台包含全部新增实体，其他扩展场地按幕同步。全队需更新 DLL、地图、事件与清单（握手 45／传输 28）。
- 参数：已在 Linux 上对仓库内 regulation 运行 `boss-append-patch`（新增 10 行：每个 Boss 一行 Boss 版、一行精英版，其他参数不变）与 `tower-scaling-patch`（区域强度换成第二、三幕档位，与已有 DLC Boss 一致）；`reference/tower-scaling-report.tsv` 同步更新。推荐等级（估计值）追加到 `reference/本体Boss等级与抗性.csv`。
- 侍从的敌人预览名称：这 5 个排在名单最后（`LATE_BOSS_FIRST`，原生与 scene-builder 同步），已有名称编号不变。
- **需要在 Windows 上运行 `text-update`**：补上 NpcName 9600153–9600157 与预览名称；未更新前血条与预览没有名字。`BossAssets.Verify` 的数量改为 123 组、158 个部件；它们不在地图血条事件里（原生 DLL 按句柄绑定血条）。
- **待实测**：单人使用调试生成，联机使用地图预置；两端生成、AI、阶段、死亡结算、重进与观战复活均需验证。原版地图事件驱动的阶段未随本次接入移植；贝勒、拉塔恩的体型和招式也需在龙王平台实测。

# 第三幕 Boss 战：双王共命「卡利亚双骑」（实验） · 2026-10-29

第三幕联机 Boss 战可抽到“圣树骑士”罗蕾塔 + “双月骑士”蕾拉娜同时上场（各有血条，左右各 8 米出生），与每个单只 Boss 机会相同。联机时这两位只成对出现，单机时分别作为单只 Boss 出现。组合表在 `native/src/enemies.rs` 的 `DUAL_PAIRS`。2026-10-30 起组合仅限联机，单机调试也不可选；旧组合测试存档单机进入时回退到普通单 Boss。下列复生机制保留在代码中，但当前联机组合不会启用：

- 两只照常死亡（死亡动画、尸体）。屏幕上不显示规则与倒计时。
- 25 秒内击倒另一只：战斗胜利。
- 超时：在尸体的位置重新生成死掉的那只，生成后生命设为一半，带“重生”词条的光效；之后规则照旧（谁先死，另一只就要在 25 秒内跟上）。复生期间另一只若已倒下，它的倒计时从复生完成时重新算。
- 两只开场生命为 70%（两只满血的第三幕 Boss 同时上场过长）。
- 数值在 `native/src/dual_bosses.rs` 顶部：`WINDOW`（25 秒）、`REVIVE_PERCENT`（50）、`START_PERCENT`（70）。组合抽选在 `native/src/enemies.rs` 的 `boss_roster`，仅联机可抽到。
- 实现：重新生成由运行时把那只敌人的战斗状态重置为“待生成”，`poll_group` 在记下的尸体位置生成并绑定（血条按句柄重新绑定）。两只都死时战斗按原有规则直接胜利。
- 联机用地图里的预置实体，死了不能重新生成：联机时不复生，相当于普通的双 Boss 战。
- 已知问题：复生的那只再被击杀时会再给一次卢恩。
- **待实测**：复生的生成位置（尸体所在处）与血条；日志 `TOWER_DUAL`：fell / rises again / revived / both fell。

# 新余烬：双生的灵唤铃（实验） · 2026-10-29

召唤流余烬（只有身上带着骨灰时才出现）：每场战斗可以再召唤一次骨灰，两只召唤物同时在场；第二个骨灰照常消耗（原先只在单人生效，2026-10-30 起联机也生效）。徽记 990016 由 gpt-image-2 单独生成（`scene-assets/ember-art/emblems-twin.png`，提示词见 generation.txt），`scene-builder/ember_art.py` 切成 160×160。

原版只记一个“当前召唤”，场上有召唤物时骨灰不能用。做法（`native/src/spirits.rs`）：
- 第一只召出来后（召唤点标记 45020968 被原版设上、场上有存活召唤物），把标记清掉一次，召唤点重新登记。
- 第二只召出来之前，在召唤点刷新的同一阶段（使用检查之前）把“有存活召唤物”暂时清掉，让骨灰可用；第二只召出来后（标记再次被设上）或第一只已经不在时，恢复原版规则。
- 召第二只时原版会不会把第一只当成旧召唤收回去还没有实测，所以留了两种实验方式，调试菜单（F8）“余烬”页可切换：“只放开使用”（默认）；“另清空当前召唤”：请求召唤前再把当前召唤的效果、召唤点、骨灰编号清空，让原版按全新召唤处理。
- 日志关键字 `TOWER_TWIN`：场上存活召唤物数量的每次变化、召唤点重新开放、请求召唤时的状态。实测时请把这一段日志发回来：两只同时在场时应看到 `alive spirits=2`。
- 已知限制：仿身泪滴的替身、众灵的盛宴、灵唤铃的号令只作用在其中一只召唤物上；召唤师胜利补回骨灰只补一只（最后在场的那只）。
- **防吞骨灰**：原版在使用前就挡住第二个骨灰，余烬放开这道检查后，扣骨灰与发召唤请求在使用动画里同时发生；请求被原版拒绝时（日志 `TOWER_TWIN second summon rejected`）记下骨灰编号，运行时在 5 秒内把白扣的那个补回（`TOWER_TWIN rejected ash … returned`）。第二只召出来、但原版把第一只收回的情况（第一只的骨灰已正常用掉）还需实测确认，日志里 `alive spirits` 从 1 变 0 再变 1 就是这种情况。

# 第二、三幕停用机动性差的怪 · 2026-10-28

不动或移动很慢的怪在第二、三幕不再抽到（`enemy-pools.txt` 标 `retired`，名称编号与联机实体保留；追加敌人的停用标记写在第 7 列 `party|retired`，与 DLC 的写法相同）：

- 第二幕：泥人、大型腐烂尸体（小怪），米兰达之花（精英）。
- 第三幕：大型腐烂软泥、腐烂尸体（小怪），腐败米兰达之花、巨大神谕众使者、幽影米兰达花（DLC）（精英）。
- 之后第二、三幕各剩 8 种小怪，正好满足“前四场普通战的 8 只小怪各不相同”；精英怪池第二幕 18 种、第三幕 13 种（含 DLC）。
- 新增测试确认这些怪在第二、三幕的普通战与精英战（单人与联机）都抽不到。联机协议沿用 39。

# 同一幕的 Boss 与精英不再重复 · 2026-10-28

原来精英战抽“精英版 Boss”时只看推荐等级的下限，能当 Boss 的组合也会在同一幕作为精英出现（例如第二幕的姬丽卡、葛孚亚、志留亚，第三幕的亚勒托、罗蕾塔）。现在：

- 能当 Boss 的组合只当 Boss，同一幕的精英战不再抽到它们的精英版。精英版 Boss 第二幕 31 组 → 19 组，第三幕 11 组 → 7 组（其中英雄石像鬼双人组仅单人）。
- 这一幕的怪物池里已有同名精英或小怪的，不再作为这一幕的 Boss：第一幕去掉猎犬骑士（14 → 13），第二幕去掉鲜血贵族（16 → 15）。第三幕 Boss 仍为 13 个。
- 代码：`native/src/enemies.rs`（`boss_capable`、`pooled`），新增测试确认每一幕 Boss 与精英、普通战斗的敌人名不重叠。联机协议 38 → 39（敌人抽选变了，队友需要同一版本）。

# 营地调灵：骨灰等级改由骨灰自己决定 · 2026-10-28

原来刷出的骨灰最高等级跟着武器走（武器的等价强化等级 +1），拿到一只好的低级骨灰之后没有办法把它升上去。现在改成跟着骨灰走，并在营地加了调灵。

- **刷新规则**：奖励与商店里的骨灰最高等级 = 本局持有过的骨灰最高等级 +1（最多 +10）。这个记录只升不降：战斗胜利时按背包更新，调灵后立即更新（骨灰召唤后会用掉，所以不只看当前背包）。新开的一局从 0 开始，开局刷出 +0～+1。
- **营地调灵**：营地的小红帽（补瓶 NPC）菜单选择“调灵（强化骨灰）”后打开原版调灵界面。原生界面按临时参数预览并执行 max(自身等级, 持有过的最高等级) + 1（最多 +10），消耗一张营地凭证，卢恩费用为零。关闭菜单恢复参数；快捷栏与随身包更新由原生强化处理，仍需实机验证。
- 调灵和补瓶、强化武器／护符共用营地的一次服务（消耗营地强化凭证）。已经 +10、或者已经持有目标等级的骨灰不在列表里。
- 旧存档：没有骨灰记录的旧旅程继续按武器换算，下一场胜利或调灵时从原来的上限接着记。
- 代码：`src/rewards.rs`（`spirit_cap`、`spirit_tune_target`）、`src/lib.rs`（`Run::spirit_peak`）、`native/src/spirit_tune.rs`（临时参数与恢复）、`native/src/native_talk.rs`（原生事件 136／菜单类型 23）；商店进店时用本局记录与背包里骨灰的最高等级。
- **需要在 Windows 上更新文字**：菜单项与提示（9500155–9500157）在 `scene-builder/RecoveryText.cs`，运行 `SceneBuilder <游戏目录> <输出目录> scene-assets recovery-text`，把输出的 `msg/zhocn/menu_dlc02.msgbnd.dcx` 复制回 `scene-assets/msg/zhocn`。没更新前菜单项显示为空白（仍可选）。
- **待实测**：原生界面的追赶等级预览、确认／取消、只扣一张凭证、不扣铃兰与卢恩、快捷栏更新、关闭与重开、离开营地时的清理以及双端各自的营地次数。

# 主题幕：每幕三个主题 + DLC 主题，只换场景 · 2026-10-28

战斗场地暂时统一到龙王普拉顿桑克斯圆形平台，单机与联机三幕共用；主题抽选及 F8 场地覆盖暂停，16 张地图资源保留。清单、构建方式及待实测项目见 [扩展战斗场地](reference/expanded-arenas.md)。未完成实机和双端联机验收，下文扩展池说明为保留方案。

参考杀戮尖塔 2：每幕有三个可能的主题（地区），每局按这一幕的种子随机选一个（读档不变；联机时全队的幕种子一致，主题也一致）。DLC 模式为“完整”时每幕再多一个幽影地主题参与抽选（联机的无缝入口强制完整模式，全队一致）。这一版只换“场景”，敌人、奖励与数值都不变。

| 幕 | 主题（括号内为战斗场地） |
|---|---|
| 第一幕 | 风暴之门（预言大教堂）、啜泣半岛（第一幕扩展池）、地下河（希芙拉河祖灵猎场）；DLC：幽影之塔（贝鲁拉特） |
| 第二幕 | 月下学院（满月湖面）、腐败之地／永恒之城（第二幕扩展池）；DLC：石棺深渊（石棺巨坑） |
| 第三幕 | 黄金王城／巨人山顶（第三幕扩展池）、圣树与龙之王朝（法姆亚兹拉）；DLC：神门之前（恩尼尔伊利姆） |

- **开幕标题卡**：进入新的一幕（路线图、还没走节点）时全屏显示约 4.5 秒：主题插画、“第二幕”、主题名（浅色字 + 主题色流光）、地区与一句话描述，淡入淡出，不拦截输入。插画是生成的原创图（12 张，前三张沿用加载页插画），源图与提示词在 `art-source/theme/`，`scene-builder/theme_art.py` 转成 `scene-assets/theme-art/<名字>.rgba`（800 × 450），只加载当前主题那一张。
- **路线图**：纸张按主题上色，节点、连线与文字换成主题的墨色，右上角写主题名与地区。
- **竞技场时间**：每场战斗传送时按主题请求一次钟点（例如地下河、月下学院是深夜，黄金王城是正午）。地图光照参数覆盖（`CSWorldAreaBlockSceneDrawParam::override_gparam`）需要实机确认参数编号后再接入。
- **战斗场地（单人／联机测试版）**：主题优先匹配，缺少对应场地时从本幕扩展池按种子选择；DLC 场地需要完整模式。商店、营地、宝箱、问号房保持原地图。旧版诺克史黛拉和王城战场保留资源，但不参与新池。
  - `scene-builder arena-build` 生成地图、事件、`arenas-built.txt` 和 `arenas-resources.txt`，加入对应幕的联机敌人预置及激活事件。原有敌人关闭，受保护地图拒绝重写；详见扩展场地文档。
  - `scene-builder arena-candidates` 按部件名称及已知 Boss 模型扫描候选。场地表第 6–9 栏用于偏移，第 10 栏指定幕。
  - 调试菜单（F8）新增“场地”页：显示本幕主题与场地，可指定下一战的场地；“记下当前位置”把所在地图块与块内坐标、朝向写进日志旁的 `tower-arena-points.txt`，用来校正落地点。
- 代码：`src/themes.rs`（主题表与选择，测试覆盖每幕的基础主题与 DLC 主题都选得到、场地键都在场地表里）、`native/src/scenery.rs`（插画、标题卡、配色、时间）、`native/src/arenas.rs`（场地选择）、`scene-builder/ArenaAssets.cs`（场地生成）。
- **待实测**：标题卡；改时间是否可见；两处旧战场的落地、敌人移动与召唤（v89 时只做过静态校验）；生成场地的落地点、雾门与传送门位置是否落在地面上、敌人生成位置是否合适。

# 修正：换幕后一直发泪滴幼体 · 2026-10-28

进入第二幕（第三幕同理）时会补发一个泪滴幼体：先记下“目标数量 = 当前持有数 + 1”，持有数不够就发一个，达到目标才算发完，否则每 2 秒重试。持有数原来用 `items()` 读，它只读“当前”重要物品列表；无缝联机下（即使只有自己一人）这个列表会切换成联机用的重要物品列表，里面只有圣杯瓶类与露滴的复制品，读不到泪滴幼体，于是发出去的幼体永远“没到账”，每 2 秒再发一个。

- 新增 `loot::held`：普通物品照常累加，重要物品取单机列表与联机列表中较多的那份（复制品两边相同，不会重复计数），再加仓库。泪滴幼体计数、领奖到账核对、按编号计数（磨刀石、石剑钥匙、圣杯露滴等重要物品）与誓约赠礼核对都改用它。
- 保险：同一局同一幕在本次游戏里只发一次泪滴幼体，计数万一再出错也不会一直发；没到账时提示清理背包后重启游戏补发。
- 待实测：无缝联机与纯单机下换幕各只得到一个泪滴幼体。已经多拿的幼体不会收回。

# 联机营地也有测伤假人 · 2026-10-28

测伤假人原来只在单人营地生成。现在联机时也生成：假人用调试生成角色的接口创建，只存在于本机、不同步给队友，所以每个人在营地里各有一个自己的假人，只有自己看得到、打得到，面板只统计自己的伤害；队友的攻击不会落在你的假人上。营地的服务 NPC 用的是地图实体，不占用调试生成接口，不受影响。待实测：无缝联机下本机独有的敌对角色是否引起同步问题或战斗音乐。

# 修正：战技显示“DLC dummy”、武器随机到“无战技” · 2026-10-28

战灰 30900 是原版的“战灰：无技能”（战技 10），原版里很多中盾、大盾本来就用它表示没有战技，中文名是占位的“DLC dummy”。它被误放进了商店的战灰货单（`shop-catalog.txt` 第 403 行“战灰：无战技”），于是也成了随机战灰池的一员：拿到的武器可能随机到“无战技”（真的没有战技），商店也会卖它，详情里战技栏显示“DLC dummy”。

- 随机战灰池与受保护武器的专用池都在运行时排除 30900（`random_ashes::NO_SKILL`），`unrestricted-ashes.txt` 与商店货单里也删掉了这一项。
- 原版本来就没有战技的盾牌，详情的战技栏显示“无，可在铁匠处安装战灰”；已经拿到“无战技”的武器显示“无战技”，到铁匠处换战灰即可。
- 测试：随机池、专用池都不含 30900，商店货单不卖它，所有装备详情里不再出现“DLC dummy”。

# 苦难律法：点后面的节点自动选上前置 · 2026-10-28

原来没解锁的节点点了没反应，要从路线第一个节点依次点过去。现在点任意节点会连同这条路线上还没选的前置节点一起选上（例如直接点「强敌 III」= 强敌 I + II + III，60 分）；悬停提示写明会一起选上哪些前置、合计多少分。取消规则不变：取消一个节点会连带取消它后面的节点。`Law::toggle` 改为选择整条前置路径，新增 `Law::missing_prerequisites`；律法码、联机同步与校验不变。

# 苦难律法专属图标 · 2026-10-28

律法界面与构筑面板的律法节点原来借用原版物品图标（`reward-icons` 里提取的原版贴图），现在换成 17 个专属图标，一条路线一个（I／II／III 共用），全部是按提示词生成的原创图，不复制原版资源：强敌（燃着红眼的裂角盔）、词条蔓延（爬满红色符文的石板）、精英词条（悬在符文上的残冠）、词条强化（火焰缠绕的符文）、坚不可摧（铆钉巨盾）、元素庇护（四色宝石护符）、异常耐性（铁笼里的毒雾瓶）、节制（只剩一滴的裂瓶）、脆弱（金线缠住的碎石心）、孤狼（嚎叫的狼与断裂的灵铃）、疲惫（枯萎的绿叶）、断念（熄灭的断杖）、贫瘠（破钱袋）、奸商（压满卢恩的天平）、吝啬的赐福（将熄的赐福光）、限时（血沙沙漏）、嫉妒的世界（绿眼金面具）。

- 源图（256 像素透明 PNG）与提示词在 `art-source/law-icons/`；`scene-builder/law_icons.py` 裁边、居中后打包成 `scene-assets/law-art/icons.rgba`（5 × 4 格、每格 160 像素）。
- `src/law.rs` 的 `Node::icon`（原版图标编号）改为 `Node::art`（图标集序号）；测试检查 17 格都用上、同一路线共用一个、不同路线不共用。`native/src/law_art.rs` 启动时载入图标集，律法界面与构筑面板都从这里画。

# 修正：「腐败的」词条不积累腐败 · 2026-10-28

「腐败的」词条每秒给 5 米（词条强化 7 米）内的玩家挂一次原版“NPC：猩红腐败”（21001），但这一行原本只能作用于“别人”（`effectTargetSelf` / `effectTargetSelfTarget` 为 0），由原生 DLL 直接挂到玩家自己身上时被游戏忽略，腐败条一点都不涨。更早自建的 9620041 只有积累值、积满后不发作，所以才换成 21001。现在 `boss-affix-patch` 原样复制 21001 为 9620042，只打开这两项：每秒积累 20，积满后照原版发作（180 秒持续扣血，异常类别 10005 与原版腐败共用）。9620041 已删除。已对仓库内 regulation 运行，只改 SpEffectParam、其他行不变；实际积累速度需实机确认。

# 角色光环（外观奖励） · 2026-10-28

局外外观奖励的第二类：身上常驻一个原版增益的身体光效，只有视觉、不加任何数值。按旅程档案解锁（调试旅程不算），每个角色存档自选一个，存在存档旁的 `.aura` 文件；挂特效时同步给联机队友，队友也看得到。

| 光环 | 原版光效 | 解锁 |
|---|---|---|
| 余烬之焰 | 火焰赐我力量 | 默认 |
| 赐福微光 | 赐福之恩 | 完成 5 局 |
| 疾风之息 | 风之结晶露滴 | 抵达第二幕 |
| 刺客暗影 | 刺客的手法 | 抵达第三幕 |
| 鲜血欢愉 | 鲜血君王的欢愉 | 累计击败 30 个 Boss |
| 神圣加护 | 神圣加护 | 登顶 1 次 |
| 黑焰庇佑 | 黑焰庇佑 | 苦难律法 140 分以上登顶 |
| 黄金誓言 | 黄金誓言 | 苦难律法 210 分以上登顶 |
| 黄金雷光 | 黄金雷电 | 苦难律法 280 分以上登顶 |

- **选择**：旅程档案新增第五页“光环”，已解锁的以光环颜色显示，未解锁的写解锁条件；Enter / A 或点击换上，再选一次摘下。
- **参数**：新增 `scene-builder aura-patch`，SpEffect 9870001–9870009 复制中性的 90400 后只改光效、持续时间与类别（不占增益类别、不存档、无图标），校验光效都是挂在身上的常驻光效（不是刀身附魔），可重复运行。已对仓库内 regulation 运行，只改 SpEffectParam、原有行不变。
- **运行时**：`native/src/auras.rs` 每帧给本机角色挂上选用的光环、撤下其他光环；死亡时不处理，复活后重新挂上。
- **待实测**：各光效的实际样子与亮度、与真正的祷告效果同时存在时是否冲突、联机队友能否看到。

# 主菜单与加载页换成手绘插画 · 2026-10-28

v99 的主题原型（几何矢量画）换成四张生成的手绘插画：杀戮尖塔 2 式的粗墨线厚涂，画面里是法环的怪物。主菜单是黄金树缠绕的高塔与守塔的树守、坩埚骑士、黄金树化身；加载页按三幕各一张（废墟庭院的凶兆战士、结晶湖的辉石龙、燃烧王城的火焰巨人），每次加载随机显示一张，提示改放在底部半透明条里。源图与提示词在 `art-source/theme/`，说明见 `reference/title-loading-theme.md`。

- 新增 `scene-builder/gfx_bitmap.py`：把 JPEG 嵌进菜单 GFx（位图、位图填充的全屏矩形、时间轴第 1 帧的命名实例），不需要新增 ActionScript 类；`title_theme.py` 新增 `--art` 与 `--rebase`，已在仓库内的菜单上重建四个文件，旧的两千多行矢量绘制代码去掉。
- 菜单文件变大：两个加载页各约 1.6 MB（各含三张图），主菜单约 0.5 MB。
- 待实测：嵌入位图在游戏 Scaleform 里的显示、原版按钮层级、不同分辨率。

# 称号与队友头顶名牌特效（试验） · 2026-10-28

局外外观奖励的第一步：称号。不加数值，按旅程档案（`tower-runs.jsonl`，调试旅程不算）解锁，每个角色存档自选一个，存在存档旁的 `.title` 文件。

| 称号 | 解锁 | 名字特效 |
|---|---|---|
| 褪色者 | 默认 | 灰烬（呼吸） |
| 登顶者 | 登顶 1 次 | 黄金流光（扫光） |
| 艰难之王 | 苦难律法 140 分以上登顶 | 余火（波动） |
| 长夜之王 | 苦难律法 210 分以上登顶 | 鲜血（抖动闪烁） |
| 危机之王 | 苦难律法 280 分以上登顶 | 星辉（彩虹渐变） |
| 百战之身 | 完成 20 局旅程 | 寒霜（呼吸） |
| 孤狼 | 立下「孤狼」登顶 | 月光（扫光） |

- **选择**：旅程档案新增第四页“称号”（Q / E 或 LB / RB 切换）：已解锁的称号用自己的特效显示，未解锁的显示解锁条件；Enter / A 或点击佩戴，再选一次摘下。
- **显示在原版名牌上**：队友头顶的名字与血条（队友不在画面内或被挡住时改画在屏幕左侧）是原版 HUD 画的，数据在 `CSFeManImp::friendly_chr_tag_displays`。`native/src/name_tags.rs` 每帧按队友的 Steam ID 把显示用的名字改成“称号·名字”，不改存档里的角色名，换称号、摘称号或离队都不会叠加（`titles::decorate` 先去掉已知称号）。
- **HUD 特效**：`scene-builder/native_name_tag_glow.py` 给名牌名字的类 `EnemyTag_ColorText_14` 加每帧脚本，只处理 `RemotePCTagN` 下的 `Name`（敌人名牌与身份文字共用这个类，不受影响）；认出已知称号后逐字着色并加同色柔光，名字本身保持原色。`tests/test_native_name_tag_glow.py` 检查称号、颜色与 `src/titles.rs` 一致，且称号只用 GB2312 一级常用字（原版字体有）。已在仓库内 HUD 上构建，只有脚本块变化、其余 386 个脚本不变，记录在 `reference/native-name-tag-glow-build.json`。
- **联机同步**：称号随队员汇报发给房主（`Report::title`），房主汇总后用 `Order::Titles` 广播；进新节点时还没重新汇报的人沿用上一次的称号。协议版本 37 → 38（同时覆盖奖励传送门“全员进入”），队友需要同一版本。
- **顺带**：Boss 血条 HUD 补丁里的词条表同步改为「不屈的」（`native_boss_bar_glow.py` 新增 `--rebase`，在已打补丁的 HUD 上只替换词条名与颜色三张表）。
- **待实测**：游戏是否每帧用原名覆盖名牌名字（被覆盖时会闪烁或不显示称号，需要改为拦截读取名字的函数）、HUD 特效的实际样子，都需要在 Windows 联机确认。

# Boss 词条「涅槃的」改名「不屈的」 · 2026-10-28

“槃”不在 GB2312 里，原版文本也从没用过，游戏自带的中文字体没有这个字，原版 Boss 血条上的“涅槃的 ×××”因此显示乱码（爬塔自绘界面用的是自己的字体，不受影响）。词条改名为「不屈的」，效果不变；`scene-assets/boss-affix-combos.txt` 已按 `combo_table()` 更新。其余 11 个词条名都只用 GB2312 常用字；Boss 名里的“菈”“·”来自原版文本，原版字体本来就有。

- **需要在 Windows 上运行 `text-update`**：血条上的带词条名称（NpcName 9700000 起）由它按组合表写入，运行后才会显示“不屈的”。没运行之前血条仍是旧名字（乱码）。

# 联机路线图加队员图例 · 2026-10-28

联机时路线图上的投票标记只有颜色和序号（队伍名单按 Steam ID 排序），界面上没有地方写明谁是几号，序号经常和人对不上。现在路线图右上角显示队员图例：每人一行，颜色圆点与标记一致，写序号、Steam 名字（读无缝会话里的 `steam_name`，手动组队配置没有名字时写“队员 N”）、本机标“（你）”，以及是否已选好路线。所有人看到的序号一致（房主广播的投票顺序）。Steam 名字里字体不支持的字符会显示为问号。

# 测伤假人按本幕 Boss 生命结算百分比伤害 · 2026-10-28

假人原来固定 50 万生命。出血、中毒、腐败、冻伤按最大生命的百分比扣血，打在 50 万生命上一次出血就是几万伤害，DPS 严重虚高。现在假人的生命取所在幕单体 Boss 打到幕末的典型生命（档位报告里的中位数约 3100／8100／22800，取宽一些避免一击打空）：第一幕 5000、第二幕 12000、第三幕 30000，仍然每帧补满。百分比伤害因此与打本幕 Boss 时一致；面板多一行写明当前生命与所在幕。一击超过假人生命时照旧按满血计并提示。

# 商店防具按品质定价、新增弩箭 · 2026-10-28

- **防具**：原来一律 1500，现在按词条品质：普通 1500、稀有 2500、史诗 4000、传说 6500。魔法、祷告原本就按原版稀有度卖 3000／5000／8000（货单里的 1800 只是初始值，进店时被覆盖），不变。之后照常乘「奸商」与旅程位置系数。
- **弩箭**：四种抗性肝脏干早已下架、一直显示售罄，这四格改卖弩箭：普通弩箭 ×100（20）、特殊弩箭 ×20（60，雷电／调香师／黑钥／倒刺随机一种）、大弩箭 ×10（100）、特殊大弩箭 ×10（200，雷电／爆炸随机一种）。商店仍是 37 格，格子每次进店由运行时整行写入，不需要改 regulation；已经生成的旧货单不变。

# 商店骨灰按品质与强化等级定价 · 2026-10-28

商店骨灰原来不论品质与等级一律 2000。现在底价按原版品质：普通 2000（51 种）、稀有 3500（24 种）、传说 6000（9 种，如仿身泪滴、“黑刀”狄希）；每级强化再加底价的 10%，+10 为两倍。之后照常乘苦难律法「奸商」与旅程位置系数。例：传说 +6 底价 9600，第三幕最后一层 19200。

# 清理职业重做前的旧职业代码 · 2026-10-28

- **移除旧职业**：`Class` 只保留六个职业（守誓骑士、狂战士、影刃、星辉术士、祷誓者、召唤师）。剑士、盗贼、囚犯、一贫如洗及其被动、开局物品、职业传承护符、商店法杖格都删掉；囚犯的商店八折随之取消。`Class::ALL` 改为 `PLAYABLE`，出身编号查职业统一用 `Class::from_archetype`（编号 1、3、8、9 不再对应职业）。
- **移除旧职业规则**：`class_rules` 0（职业重做前的被动、无武器偏向的奖励池、旧版剑士回血）的分支全部删掉。字段保留以便读取存档，新旧校验只接受 1。旧被动效果 9800000–9800004 不再施加，只在角色身上残留时清掉；regulation 里的参数行没有动。
- **旧存档**：职业重做前的旅程存档（旧职业或 `class_rules` 0）不再继续。进大赐福时由 `Run::retired_save` 识别，改名为 `*.retired-class.json` 备份，按没有存档处理，不会再因为解析失败卡在大赐福；真正损坏的存档仍照常报错。
- **职业传承**：改为逐条读取，旧职业的熟练度跳过，六个职业的熟练度与选用护符保留（旧职业移除后，整体读取会因为一条旧职业失败而清零全部熟练度，所以改成逐条读取）。旅程档案逐行读取，旧职业那几局的记录不再显示。

# 商店价格随旅程位置浮动 · 2026-10-28

商店价格原来全程固定（武器按稀有度 3000／5000／8000、法术 1800、骨灰 2000 等），后期收入是前期的约 3 倍，越往后越便宜。现在在苦难律法「奸商」之后再乘一个位置系数：第一幕第 1 层 100%，按层线性涨到第三幕最后一层 200%（`SHOP_PRICE_END`），约第一幕末 132%、第二幕末 166%。取整到 10，1000 以上取整到 50。

- 进度与词条品质曲线共用 `Run::journey_progress`（幕 × 每幕 16 层）。
- 进店生成货单时定价并随货单保存；石剑钥匙、磨刀石、圣杯滴露这类特殊商品每次打开时按当前位置重算。已经生成的旧货单不变。
- 箭矢、火把等小件也一起浮动（例如 20 → 最多 40）。

# 升级加点改为阶梯价格 · 2026-10-28

原来从职业初始等级起每级固定 1000 卢恩，后期收入翻倍后升级越来越便宜、容易把卢恩全砸进属性。现在按本局已经升了几级分档（不看绝对等级，各职业初始等级不同；开局赠送的 10 点生命力不算升级）：

| 本局已升 | 每级 |
|---|---|
| 第 1～10 级 | 1000 |
| 第 11～20 级 | 2000 |
| 第 21～30 级 | 3500 |
| 第 31 级起 | 5000 |

升满 30 级共 65000 卢恩（原来 30000）。原版升级界面的逐级预览、一次升多级的合计都走同一个价格接口（`native/src/level_cost.rs` 的 `STEPS`），跨档时按每一级各自的价格累加。价格是全局规则，进行中的旧旅程下次加点也按新价格。

# 战斗胜利回复加提示与日志 · 2026-10-28

狂战士“打赢一场战斗回复 8% 生命”、祷誓者回复 25% 专注、苦修之誓的胜利回复原来静默生效，满血或接近满血时看不出来，日志也没有记录。现在四条胜利路径（单人与房主、联机队员、守卫事件、粪金龟事件）统一走 `runtime::heal_victory`：状态栏显示“胜利回复：生命 +N”，日志写 `VICTORY_HEAL class=… hp=前->后/上限`；没有回复时（死亡、或联机本场被复活过）写 `VICTORY_HEAL skipped …`。回复规则本身不变。

# 词条装备品质随层数提高 · 2026-10-28

新开的旅程（`affix_rules` 5）词条武器与防具的品质概率不再固定，按旅程进度（幕 × 每幕 16 层）逐层线性过渡：

| 位置 | 普通 | 稀有 | 史诗 | 传说 |
|---|---|---|---|---|
| 第一幕第 1 层 | 45% | 35% | 17% | 3% |
| 第一幕最后一层 | 37% | 35% | 22% | 6% |
| 第二幕最后一层 | 29% | 34% | 27% | 10% |
| 第三幕最后一层 | 20% | 34% | 33% | 13% |

- 起点、终点在 `affixes::QUALITY_START`／`QUALITY_END`，对累计概率插值，各档逐层单调变化。战斗奖励、宝箱与商店里的词条装备都按当前所在层计算；精英至少史诗、Boss 必定传说的保底不变。护符品质没有改。
- 旧存档（`affix_rules` 4 及以前）沿用固定的 25／35／28／12，读档不变。

# 苦难律法新增「词条强化」 · 2026-10-28

敌人路线的词条一行新增第 32 个节点「词条强化」（20 分，接在“精英词条”之后），选了以后 Boss（以及精英词条下的精英）的词条数值约提高一半：

| 词条 | 原数值 | 词条强化 |
|---|---|---|
| 坚毅的 | 受到的削韧 ×0.5 | ×0.35 |
| 铁壁的 | 受到的伤害 -25% | -35% |
| 狂暴的 | 攻击 +25%，受到的伤害 +10% | 攻击 +35%，受到的伤害 +10% |
| 再生的 | 每秒回复 0.3% | 每秒 0.45% |
| 腐败的 | 5 米内积累腐败 | 7 米内 |
| 嫉妒的 | 喝药后攻击 +30%，10 秒 | +45%，10 秒 |
| 傲慢的 | 8 秒没挨打时攻击 +20% | 6 秒，+30% |
| 黄金律法的 | 每 20 秒护盾 5 秒（-70%） | 每 15 秒 |
| 不屈的 | 首次降到 10% 以下时回复至 40% | 回复至 60% |
| 吸血的 | 每次打中回复 1.5% | 2.5% |
| 荆棘的 | 反弹 8% | 12% |
| 迅猛的 | 动作速度 ×1.2 | ×1.3 |

- 律法总分上限 460 → 480，评级分数线不变。律法以 32 位记录，这是最后一个空位；之前的律法码全部不变，选了新节点的律法码为 8 位。
- 参数：`boss-affix-patch` 新增 6 个强化版效果（原编号 +1：9620001、9620011、9620021、9620031、9620071、9620081，光效与原版相同），已对仓库内 regulation 运行，只改 SpEffectParam、原有行不变。其余数值由运行时计算（`native/src/boss_affixes.rs` 的 `NORMAL`／`STRONG`）。
- 联机：律法由房主同步，Boss 词条由房主计算，全队一致。

# 骨灰等级不超过武器等价强化等级 +1 · 2026-10-28

刷出的骨灰（战斗奖励与商店）原来是 +0～+10 均匀随机，现在最高为“武器等价强化等级 +1”（最多 +10）。等价强化等级与铁匠同一换算：背包里所有武器的最高强化折算成 0–50（普通武器 +25、特殊武器 +10 都算 50），再换成 +0～+10，即 `peak*10/50`。例：普通 +12（折算 24）→ 等价 +4 → 骨灰最高 +5；特殊 +3 → 骨灰最高 +4；刚开局 +0 → 骨灰最高 +1。

- 战斗奖励：胜利时把背包里武器的最高强化记进旅程（`Run::weapon_peak`，与已有的施法工具快照 `casting_tools` 同时记录），奖励按它算，读档不变；奖励页里选了强化武器，要到下一场战斗的奖励才算进去。已领过的同一骨灰同一等级照旧换成其他等级，也不超过上限。
- 商店：进店生成货单时按当时背包计算；已经生成的货单（存在旅程里）不变。
- 旧存档里没有这项记录，上限按 +10，正在等待领取的奖励不会变。

# 满月女王蕾娜菈直接用第二阶段 · 2026-10-28

Boss 池里的蕾娜菈（名称序号 141）原来用的是一阶段（`c2030`，NpcParam 20300124，AI 20300100）：调试生成没有地图事件和学生，一阶段打不出转阶段，只能慢慢磨。现在直接生成第二阶段的满月女王（`c2031`，来源 NpcParam 20310124，AI 20310100），`boss-pool.txt` 与 `party-extra-slots.tsv` 已改。

- **参数**：`boss-append-patch` 现在会重建“来源行已变”的追加 Boss（比较时忽略爬塔改过的生命、掉落、卢恩与区域强度），其他行仍然不动。已对仓库内 regulation 依次运行 `boss-append-patch` 与 `tower-scaling-patch`：只有 950000282／950000283 两行换成二阶段（生命 1703、档位 7030／7020、卢恩 14400／4800 不变），其余 NpcParam 行与其他参数文件逐字节相同。
- **联机地图（需在 Windows 上运行）**：联机用的是预置在地图里的实体（战斗槽 48010299、守卫槽 51010299），模型还是 `c2030`。新增 `scene-builder party-boss-model-sync`：按 `party-extra-slots.tsv` 把这些实体的模型与 AI 同步成 Boss 池里的值，新模型补进地图模型表，旧模型保留，其他部件逐项校验不变。运行 `SceneBuilder <游戏目录> <输出目录> scene-assets party-boss-model-sync`，再把输出的 `map/mapstudio/*.msb.dcx` 复制回 `scene-assets/map/mapstudio`。**同步之前不要发布联机版本**：地图实体仍是一阶段模型，却会读到二阶段的参数。
- **待实测**：二阶段的 NpcParam 借用一阶段的贴图（`normalChangeTexChrId` 2030），单人生成时要看模型贴图是否正常；二阶段的召唤（龙、狼、巨魔等）是否能出现，也需要实机确认。

# 问号房事件权重平均 · 2026-10-28

新开的旅程（`event_rules` 3）九个问号房事件权重相同（`events::EVENT_WEIGHTS` 各 1，合计 9），每个约 11.1%：试炼从 20% 降到 11.1%，三重宝匣、贪欲祭坛、上锁宝箱、粪金龟、泉水、骰子赌徒、盲盒商人、词条重铸台各从 10% 升到 11.1%。没有石剑钥匙时上锁宝箱照旧改为三重宝匣或贪欲祭坛，联机时赌运事件照旧改为二者之一，所以这两种房间的实际出现率会更高。`event_rules` 2 的旧旅程读档沿用旧权重（`EVENT_WEIGHTS_V2`），已经走过和将要进入的房间都不变。

# 联机奖励传送门：全员进入才发奖励 · 2026-10-28

联机战斗胜利后的奖励传送门原来只认房主：房主一摸，全队立刻进奖励页，队友还在捡东西也被拉走。现在每人摸传送门只登记“已进入”（提示“已进入传送门，等待全部队友进入后一起领取奖励。”），队员汇报里新增 `portal`；房主的 `Gate::rewards` 在胜利阶段等每个活着的队员都进入（倒下的不用等，至少一人进入，断线的会一直等）后才广播 `Order::Rewards`，全队一起进奖励页。单人不变。双方需要同一版本：旧版队友不会汇报 `portal`，奖励会一直等。

# 路线图去掉关闭键 · 2026-10-28

选路阶段的路线图原来只有手柄 B 能关（键盘一直关不掉，F10 在路线图打开时不起作用），手柄关掉后没有键能再打开，只能回键盘按 F10。现在 B 也不再关闭路线图，选路阶段路线图常驻，键鼠与手柄一致；构筑面板、档案、奖励页等自己的 B／Esc 关闭不变。`map_ui::draw` 不再返回“关闭”，测试改为 Esc 与 B 都不关路线图。

# 启动器：右侧骑士立绘与轮播修复 · 2026-10-27

- 主页右侧新增残盾守誓骑士立绘（透明背景，`launcher/art/tower-knight.png` 生成后由 `launcher/make_art.py` 转成 `ui/assets/img/tower-knight.webp`，提示词记在 `launcher/knight-generation.txt`）：低饱和油画质感、破旧盔甲、剥落的黄金树盾纹与头顶的黄金树光，贴着右侧社交栏、脚部与顶部渐隐，按钮压在它上面；打开时从右滑入，之后缓慢浮动、光晕呼吸，“减少界面动效”时静止。配置项 `games.tower.heroArt`。
- 活动轮播从来不会自动切换：外壳在搭页面时启动计时器，随后 `mount()` 第一步就把它停掉。改为挂载后再启动；页面因宿主推送重绘时停在原来那张。新增左右切换按钮（鼠标移上才显示），鼠标停在轮播上时暂停，手动切换后重新计时。
- 点击轮播图原来只是用浏览器打开项目主页（六张都一样，浏览器预览里看起来没反应），现在弹出该职业的介绍：插画、定位、专属机制、起手装备、擅长的武器，底部可去项目主页。资料抄自 `native/src/class_ui.rs` 的 `ROLES`，`tests/test_launcher_classes.py` 检查两边一致。
- 去掉外壳的“点主页空白处回 Hub 游戏选择页”（只有一个游戏，这一页多余；立绘不接收点击时，点骑士也会被当成空白跳过去），左上角 logo 改为回到主页。点骑士立绘弹出守誓骑士介绍（`heroSlide`），只认人物不透明的像素，指针移上去变手形并提亮；呼吸光晕改为动画自定义属性 `--hero-glow`，才能与悬停提亮叠加。

# 构筑面板：数值加成统计 · 2026-10-27

构筑面板最上面新增「数值加成」：把角色身上正在生效的所有特效（词条装备与护符的常驻特效、誓约、余烬、苦难律法、职业被动、精英护符赐福，以及临时增益）按项连乘，显示为“物理攻击力 +17.6%”“受到火伤害 -10%”。分组：攻击（五种属性攻击力，`*AttackRate × *AttackPowerRate`）、防御（八种受到伤害、受到的削韧）、属性（生命/专注/精力上限）、消耗（精力、战技/魔法/祷告专注）、回复（红/蓝露滴回复量）、其他（卢恩获取、物品掉落率）。对玩家有利的金色、不利的红色，没变化的项不显示，每秒刷新。

带触发条件的特效不算进常驻总数，只在底下写“另有 N 个带触发条件的效果未计入”：`conditionHp`/`conditionHpRate`（剩余生命高于/低于多少才生效）或 `stateInfo` 非 0（只对致命一击、跳跃攻击等某类攻击生效）。倍率从 SpEffect 参数读取（`native/src/stats.rs`），项目表、合并与格式在 `src/stat_summary.rs`（有测试）。面板角落的开关提示也改为跟随改键。

# 无缝联机版本不再拦截 · 2026-10-27

`Launch-Seamless-Tower.ps1` 原来只认哈希等于 Seamless Co-op 2.0.1 的 `ersc.dll`，无缝联机一更新爬塔的无缝模式就打不开。现在改成放行名单 `$verifiedSeamless`（2.0.1；2.0.2 按用户提供的 `ersc.dll` 加入，哈希 `0A093D84…146E`，文件内写明 `Seamless Co-op v2.0.2`）：名单外的版本照常启动，只给出警告。DLL 里唯一直接依赖 2.0.1 内部代码的是联机复活修复（`seamless_revival.rs`），它自己核对无缝联机的 PE 时间戳与几段函数的哈希，对不上就只记一行 `PARTY_REVIVE unavailable` 并不启用；其余配合只在 2.0.1 上测过。2.0.2 里找不到复活修复用到的定位指令（内部数据布局变了），这项在 2.0.2 上自动关闭，要适配得重新逆向。启动器「联机」页的版本显示与开始游戏时的提醒同步改了；以后验证了新版本，把哈希加进名单随更新发出。联机测试包的 `Launch-PartyTest.ps1` 与诊断脚本仍严格要求 2.0.1。

# 启动器：无缝联机版本与常用设置 · 2026-10-27

启动器 设置 → 联机：

- **版本**：读游戏目录 `SeamlessCoop\ersc.dll`，哈希等于本包验证过的 2.0.1 时显示“本包验证过的版本”，否则显示文件里的版本号并提示“未验证：可以启动，联机复活修复会自动关闭”；没装时提示，并有下载页、打开文件夹、打开配置文件的按钮。
- **联机设置**：联机密码（最多 64 字，不能含 `; # =`、不能为空）、死亡惩罚、允许召唤骨灰、跳过开场动画，以及六项多人缩放（敌人/Boss 的生命、伤害、韧性）。直接改游戏目录的 `ersc_settings.ini`，无缝入口启动时复制它，下次启动生效。只改文件里已经有的项（不同版本字段不完全一样），注释、其他行和 BOM 原样保留，第一次修改前留一份 `ersc_settings.ini.tower-backup`。密码不存进启动器页面的本地存储。
- **由爬塔决定**的三项只显示不让改：存档后缀 `ertowercoop`、关闭入侵、死亡后观战（无缝入口启动时强制设定）。

读写逻辑在 `launcher/Tower.Update/SeamlessSettings.cs`，测试 `SeamlessSettingsTests`（保留其他内容与备份、非法值与爬塔强制项与缺失项被拒、未验证版本与未安装的提示）。

# 修复：F8 调试菜单不能输入中文 · 2026-10-27

调试菜单的筛选框和物品搜索框只收到英文。原因有两层：游戏窗口平时没有输入法上下文，按键直接成了英文字母；就算有，输入法确认的文字要靠系统默认窗口过程转成 `WM_CHAR`，而游戏自己的窗口过程不转发输入法消息，汉字到不了 imgui。

在随项目维护的 hudhook 里补上（`native/vendor/hudhook/src/renderer/ime.rs`，见其 `TOWER_PATCH.md`）：界面需要输入文字时给游戏窗口挂上默认输入法，输完恢复原样（游戏中不会被输入法吞掉按键）；在窗口线程直接读出输入法确认的文字送进 imgui，并去掉结果标记，防止系统再转一份造成重复；只发 `WM_IME_CHAR` 的输入法也支持（含 emoji 这类代理对）；候选框跟着输入框走（`hudhook::set_ime_position`，调试菜单两个输入框已接上）。顺带修掉 `WM_CHAR` 遇到半个代理对时 `unwrap` 崩溃的隐患。全屏独占时输入法候选框可能看不到，建议窗口化或无边框；常用汉字之外的字可能显示为问号（界面字体只收常用字）。

# 修复：召唤师骨灰没死也不退还 · 2026-10-27

召唤师「群灵」（胜利时召唤物还活着，这次召唤不消耗骨灰）原来只在胜利那一刻找“数量为 0 的骨灰”补回 1。两处问题：

- 只写在普通战斗的胜利处理里，三重宝匣、贪欲祭坛等事件房间的守卫战没有；
- 假设召唤时就扣掉骨灰次数。如果游戏是在召唤物离场时才扣，胜利那一刻找不到可补的，随后召唤物被收回、次数变 0，又被每 0.5 秒的清理当成用掉的骨灰删掉——正好是“没死也没还”。

现在两处胜利都走 `keep_summoned_ash`：胜利前 2 秒内召唤物还在也算活着；先补一次，再开 20 秒保护期，期间召唤物离场后才出现的“用掉的骨灰”补回而不是清理（新的一场战斗开始时保护期结束）。两种扣次数的时机都覆盖。日志：`Spirit ash kept after victory`（胜利时补回）、`Spirit ash kept after the summon left`（离场后补回）、`Spirit ash: summon alive at victory, refund waits until it leaves`、`Spirit ash not kept: no living summon at victory`。

# 额外 DLL 插件 · 2026-10-27

启动器 设置 → 插件：「添加 DLL…」（连同同名配置文件、同名文件夹）或「添加插件文件夹…」（整个复制，顶层每个 DLL 登记），列表里可以开关、移除。插件复制进模组目录的 `plugins/`，清单是 `plugins/natives.toml`（ME3 `[[natives]]` 格式，`enabled = false` 表示停用，也可以手动改，手动加的 `load_after` 等选项启用/停用时原样保留）。拒绝 `ersc.dll`、`dinput8.dll`、me3 与爬塔自己的 DLL；添加前提醒插件是第三方程序。

两种启动方式都加载：单人原来直接用随包的 `preview.me3`、没有插件入口，现在 `Launch-Preview.ps1` 有插件时生成 `preview.launch.me3`（随包配置加上插件，绝对路径）再启动；无缝的 `Launch-Seamless-Tower.ps1` 在原有 `custom-natives.toml` 之外再合并 `plugins/natives.toml`，同一个 DLL 只加载一次。停用或文件不见的插件跳过并警告，不拦住启动。两个脚本里的合并函数 `Get-TowerPluginSections` 由 `tests/tower-plugins.ps1` 测试（PowerShell 7，在 Linux 上用 dotnet 全局工具版跑过）。

`plugins/` 和 `preview.launch.me3` 是玩家自己的：打包拒绝、更新清单不能包含、更新器不写不删（`InstallPaths`、`release_pack.py`），也在 `.gitignore` 里。说明见包内“额外DLL插件说明.txt”。

# 黄金树之影 DLC 开关 · 2026-10-27

启动参数 `dlc=`（启动器 设置 → 游戏 → 黄金树之影 DLC），下次启动游戏生效，只对单人生效；无缝联机时 DLL 一律按有 DLC 处理，保证双方抽到同样的敌人和奖励（日志 `OPTIONS` 行会注明）。

| 模式 | DLC 敌人 | DLC 武器 | 其他 DLC 物品（防具、护符、法术、骨灰、结晶露滴、战灰） |
|---|---|---|---|
| `full` 有 DLC（默认） | 有 | 有 | 有 |
| `none` 没有 DLC | 不出 | 不出 | 不出 |
| `weapons` 没有 DLC，保留 DLC 武器（实验） | 不出 | 有（含词条版） | 不出 |

依据：同类“全物品商人”模组 Glorious Merchant 提醒没有 DLC 的玩家避开 DLC 物品（媒体转述可能崩溃），论坛说法不一，所以没有 DLC 时默认全部去掉；`weapons` 用来在没买 DLC 的账号上实测 DLC 武器能不能正常用。

只影响“从池子里挑”：奖励页、精英与 Boss 奖励、宝箱、盲盒、试炼奖励、商店（含附加货架与战灰）、随机战灰、敌人池；已经拿到的物品照常显示和使用，存档校验不看这个开关。哪些物品算 DLC 按编号判断，规则在 `src/dlc.rs`，用 Paramdex 物品名逐段核对过：武器为 DLC 新类别（≥ 60000000）或原类别后半段（如 1500000 Main-gauche），防具 ≥ 3000000，护符 7000–99999（模组自己的随机护符 960100 起不算），道具 ≥ 2000000，战灰 ≥ 100000。每一幕每一档都还留有足够的本体敌人（如第二幕精英 13 种），商店各货架去掉 DLC 后也够数。测试：大批对局的全部抽取在 `none` 下一件 DLC 物品都没有，`weapons` 下只多出 DLC 武器（`dlc::tests`）。

# 启动参数：调试模式与改键 · 2026-10-27

游戏里的 DLL 启动时读模组目录（DLL 所在目录）的 `tower-options.ini`，启动器的 设置 → 游戏 改的就是这个文件，用 `.cmd` 启动也生效，改完下次启动游戏生效。文件是玩家自己的，不在发布清单里，更新不会覆盖或删除（打包与更新器都把它列为私有文件）。

- `debug=1`：调试模式，与放一个 `tower-debug.enable` 效果相同；启动器里关闭时会顺带删掉旧的标记文件。
- `key.settle` 快速结算（原 Home）、`key.overlay` 显示/隐藏爬塔界面（原 F10）、`key.archive` 旅程档案（原 J）、`key.build` 地图界面的构筑面板（原 C）、`key.debug` 调试菜单（原 F8）。可选 F1–F12、Home/End/Insert/Delete/PageUp/PageDown/Pause/ScrollLock、字母、数字和小键盘 Num0–Num9；写错或没写的项用原来的键。界面上的按键提示（档案、构筑、调试窗口标题、结算提示）跟着改。两个功能绑同一个键时启动器会提醒。
- 首页主按钮下面显示当前是单人还是无缝联机模式，点「切换」直接换。

解析在核心库 `src/options.rs`（有测试），DLL 侧 `native/src/options.rs` 只负责找文件和把键名换成 imgui 的键；日志里有一行 `OPTIONS` 记录读到的值。启动器侧 `launcher/Tower.Launcher/TowerOptions.cs` 只改自己认识的行，注释和其他行原样保留。

# 启动器与增量更新 · 2026-10-27

无缝联机默认读取整合包根目录的 `seamless-preset.ini`：普通敌人血量缩放 100%、伤害 20%、削韧抗性 30%；Boss 血量缩放 100%、伤害 20%、削韧抗性 80%。百分比按无缝的额外玩家缩放规则生效，与爬塔幕／层数强化共同作用。默认允许骨灰、关闭入侵，强制死亡观战和关闭死亡减益。启动时只生成爬塔专用配置副本，保留原配置中的联机密码与其他选项；原游戏配置不改写。可编辑预设中的缩放值，所有队员应保持一致；这些是初始平衡建议，尚未完成各人数的实战验证。

启动器 1.1.0 起，主页显示整合包版本，设置页同时显示整合包与启动器版本。打包时指定 `python distribution/package.py --display-version 1.0.0`（首次发布另加 `--first-release`），三段式版本写入清单的 `displayVersion`；内部整数构建号继续用于比较更新和定位增量数据，旧清单仍可读取。

启动过程不弹控制台，独立后台脚本将标准输出、错误输出和退出码写入 `%LOCALAPPDATA%/ErdtreeTowerLauncher/launches/`，关闭启动器不会中断日志采集。失败提示显示错误摘要并带“打开日志”按钮，设置页也可打开日志；60 秒未检测到游戏会提示检查日志。游戏启动后的模组诊断仍查看 `tower-preview.log`，此功能不等于自动识别所有游戏闪退。

模组日志默认采用 `[HH:mm:ss.fffZ] 事件`，时间为 UTC；日期、进程号和计时基准写在 `LOG_CONTEXT` 中，跨天或轮换时补写。正常加载记录地图、阶段、耗时和坐标；超过 10 秒的加载自动展开原始诊断字段。排查时可在启动游戏前设置环境变量 `ERDTREE_TOWER_LOG_VERBOSE=1`，恢复逐行完整时间、序号及加载详情。

包根目录新增 `ErdtreeTowerLauncher.exe`：以后更新只下载内容变化的文件，不用每次重下整包。

- **界面**：基于 hyp-launcher-ui（MIT）的页面外壳，换成爬塔的背景、金色主色、“黄金树爬塔”标题与六职业轮播（标题和轮播图由 `launcher/make_art.py` 从职业插画和项目字体生成），去掉了与本项目无关的内容；「公告」在检查更新后显示最新版本的更新说明（发版时 `--notes` 的内容）。页面在 `launcher/ui`，由 WebView2 加载；下载进度、版本状态、设置值都由宿主推送，页面不再模拟。
- **宿主**：`launcher/Tower.Launcher`（.NET Framework 4.8 WinForms + WebView2，Windows 10/11 自带框架）。开始游戏调用同一个 `Start-Tower.ps1`（单人/无缝联机，隐藏控制台；失败原因经新增的 `-ErrorFile` 参数带回界面）；首次启动从 Steam 库自动找游戏目录；游戏运行时拒绝更新；同时只允许一个启动器。
- **更新方式**：按内容寻址。每个版本在 GitHub Release 上传两个文件：`tower-release.json`（这一版的完整文件清单，以及每个文件内容在哪个版本的数据包、偏移、长度）和 `tower-pack-v<N>.bin`（只含以前所有版本都没有的文件内容，逐个压缩）。启动器读最新清单，与本地文件哈希逐个比较，只用 HTTP Range 分段下载缺的那几段（GitHub 的下载地址返回 206，已实测）。跳过多个版本、半途中断、文件损坏都归结为同一个“补齐差异”计划，不需要版本链。
- **安全**：清单里的路径必须在安装目录内（拒绝 `..`、绝对路径、反斜杠、更新器自己的目录与 `tower-install.json`/`GamePath.txt`）；下载的数据解压后校验 SHA-256 才进暂存区；安装时先写进度记录，每个被替换或删除的文件先挪进本次的备份目录，失败即还原，进程被强杀则下次启动还原。跳转由更新器自己跟随并保留 Range，拒绝从 https 跳到 http。
- **代码**：`launcher/Tower.Update`（更新引擎，netstandard2.0），`launcher/Tower.Update.Tests`（端到端测试：首装、只下变化的文件、跳版本、损坏修复、安装中途失败回滚、强杀后恢复、模拟 GitHub 跳转与分段下载、路径安全、相邻数据合并请求、校验时忽略哈希缓存），`distribution/release_pack.py`（生成清单与数据包，`tests/test_release_pack.py`）。

发版：在 Windows 上照常运行 `python distribution/package.py`，它会额外编译启动器（需要 .NET SDK）、放进包里，并从最新 GitHub Release 取上一版清单生成增量数据。**第一次带启动器的版本**用 `--first-release`（数据包包含全部文件）。把输出的 ZIP、`release-v<N>/tower-release.json`、`release-v<N>/tower-pack-v<N>.bin` 上传到标签为 `v<N>` 的 Release 并设为 latest；**不要删除旧 Release**，新清单里没变的文件仍然指向旧版本的数据包。可用 `--notes <文件>` 附带更新说明。发版前可以把环境变量 `ERDTREE_TOWER_UPDATE_SOURCE` 指向本地目录（`<目录>/latest/tower-release.json` 与 `<目录>/v<N>/tower-pack-v<N>.bin`）先自测。

**国内镜像（阿里云 OSS）**：启动器有两条下载线路，国内镜像与 GitHub。检查更新时同时问两条，取版本最高的一份（同版本按设置里「下载线路」的优先顺序，默认国内镜像），所以镜像忘了传新版本也不会让玩家错过更新；数据下载失败时自动换另一条。镜像地址在 `launcher/sources.json`，现为 `https://eldenring-mods-hz.oss-cn-hangzhou.aliyuncs.com/releases`；这个文件随模组发布，以后改地址也是发个新版本。

1. 存储桶 `eldenring-mods-hz`（杭州）已关闭「阻止公共访问」、读写权限为「公共读」；实测默认域名可匿名读取文件，匿名列目录被拒绝。桶里只放发布文件。建议在费用中心给 OSS 设预算告警，防止被人恶意刷流量。阿里云自 2025-03-20 起不允许**新开通**的账号用默认域名下载中国内地存储桶的文件，本账号不受影响；换账号时若遇到 `PublicEndpointForbidden`，要么绑定已备案的自定义域名，要么改用腾讯云 COS（默认域名可用，地址格式相同即可）。
2. 安装 [ossutil](https://help.aliyun.com/zh/oss/developer-reference/ossutil)，用一个**只能写这个存储桶**的 RAM 子账号运行一次 `ossutil config`。密钥只存在本机 ossutil 的配置里，不进仓库。
3. 发版时 `python distribution/package.py --upload`：打包后把 `dist/mirror-v<N>/releases`（与 GitHub 下载地址同样的目录结构）按顺序传上去（数据包与版本清单先传，`latest` 最后），再自动检查。上传中断可以单独重跑 `python distribution/upload_mirror.py dist/mirror-v<N>`，同样内容覆盖不会出问题（`tests/test_upload_mirror.py`）。不要给存储桶开「禁止覆盖」，`latest` 每次都要覆盖；旧版本的 `download/v<旧版本>/` 不要删，和 GitHub 一样，没变的文件仍然指向旧数据包。
4. 检查脚本也可以单独用：`python distribution/check_mirror.py <线路地址> --expect <N>` 读最新清单，并对每个数据包做一次分段下载与 SHA-256 校验，有问题会说明是没传、版本不对还是不支持分段（`tests/test_check_mirror.py`）。GitHub 线路也能这样检查：`python distribution/check_mirror.py https://github.com/tamikip/erdtree-tower/releases`。

费用按外网下行流量计，以控制台价格为准。增量更新每人每次一般只有几十 MB，全量 ZIP 仍然放网盘或 GitHub。

注意：WebView2 界面、DPI 缩放、启动脚本调用和 Windows 下的文件替换只在 Linux 上编译通过，尚未在 Windows 实机运行；国内镜像的读取与分段下载逻辑有测试（`Tower.Update.Tests` 共 18 项：版本落后的镜像、失败线路换下一条、卡住的线路不拖慢检查、全部连不上时逐条说明原因），真实存储桶在第一次上传后由 `upload_mirror.py` 自动检查分段下载。

# 新增 Boss 与普通怪的多人支持 · 2026-10-27

新增的 13 个追忆／DLC Boss 和 9 种普通怪现已接入单人及多人随机池（标记 `party`）。13 个 Boss 仅出现在 Boss 节点，不加入精英池；仍使用原提交的单阶段角色，原版专属转阶段事件没有移植，双客户端实机表现待验证。

三个竞技场与共享守卫地图追加 40 组实体及加载、开战、卸载事件，共 805 个战斗槽位和 805 个守卫槽位；已有 765 组编号不变。新增普通怪每种 3 个槽位，覆盖现有最多 3 只弱怪的编队；新增 Boss 每种 1 个槽位。英雄石像鬼的跨幕联机迁移不在本次范围。

原有 DLC 小怪一直支持多人；最新平衡更新停用的弱怪仍不抽取。全队需使用同版 DLL、regulation.bin、地图、事件及文字资源（协议 37 / TCP 22）。下方“试验／仅单人”描述为此前版本记录，以上述当前状态为准。

# Boss 血条名字特效（实验）· 2026-10-27

HUD 里 Boss 血条的名字（`BossList.Item_N_0.Name.Text`，最多同时三条）加上动态效果，与屏幕上方的词条行、Boss 身上的光效颜色一致：

- **词条**：名字前缀“狂暴的·黄金律法的 …”里每个词条用自己的颜色（`fancy_text::affix_style` 的主色），在主色与亮色之间缓慢流动；“·”为灰色。只有空格前每一段都是已知词条时才上色，Boss 名里自带的“·”（如“荷莱·露”）不受影响。
- **Boss 名**：在原本颜色与金色之间沿字缓慢流动，一道白金扫光从字上扫过（宽峰，最多提亮到九成）。
- **整行**：细金边、向上飘动的光焰与随呼吸明暗的外圈柔光（光焰与柔光用第一个词条的颜色，没有词条时为暖金色）。不改字体、字号、位置，伤害数字不动。

实现：HUD 文件 `01_000_fe.gfx` 没有主时间轴类，效果挂在每条血条红色血量条（`Current`，类 `_01_000_FE_fla.BossFE_Bar_Ani_40`）的构造函数上，每帧向上两层找到名字。源码 `scene-builder/native_boss_bar_glow.py`（复用 `native_name_glow.py` 的结构校验）：只有脚本块改变、其余 386 个脚本反编译结果不变，记录在 `reference/native-boss-bar-glow-build.json`；`tests/test_native_boss_bar_glow.py` 检查词条名、顺序、颜色与 `src/boss_affixes.rs`、`fancy_text.rs` 一致。由用户提供的原版 HUD 文件构建，放在 `scene-assets/menu/01_000_fe.gfx`。

注意：这会替换整个游戏内 HUD 界面文件，与其他修改 HUD 的模组不能直接叠加；如果游戏每帧都重写名字，特效可能不显示或闪烁，需要实机确认。

# 第二、三幕弱怪池去掉一两刀就倒的小怪，英雄石像鬼移到第三幕 · 2026-10-27

- **弱怪池**：按爬塔里的实际生命（该幕弱怪档位下第一层）划线，第二幕低于 600、第三幕低于 1000 的弱怪停用（`enemy-pools.txt` 标 `retired`，DLC 敌人写在第 7 列 `dlc|retired`），共 24 种；保留名称编号与联机实体，只是不再抽到。
  - 第二幕停用：辉石矿工、亚人法师、银色泪滴、米兰达小花、罪人、血腐野狗、鸟身人偶兵、人偶兵、辉石魔法师、巨蚁、腐烂软泥、咒蛙，DLC 的指虫吸盘怪、守墓鸟、拷问官；保留泥人、祖灵之民、小姓、祖灵祭司、大型腐烂尸体。
  - 第三幕停用：腐败米兰达小花、圣树小兵、法姆·亚兹拉野狗、腐败野狗、腐败信徒、小神谕众使者、大型辉石矿工、调香师、圣树士兵，DLC 的蜘蛛蝎、梅瑟莫士兵；保留腐败眷属、蛇人、堕落调香师、大神谕众使者、火焰习武修士、大型腐烂软泥。
  - 新增 9 种原版敌人（`enemy-pools.txt` 第 6 列为 `party`）：第二幕巨型螯虾、巨型老鼠、大型银色泪滴、大型野狗、腐败祖灵祭司；第三幕腐败祖灵之民、腐烂尸体、大型法姆·亚兹拉野狗、大型腐败野狗。已经补齐多人实体，每种 3 个槽位；侍从预览仍排在名单最后，原有编号不变。每种只放进一幕，避免同一参数使用不同档位。
  - 单人和联机的第二幕弱怪均为 10 种，第三幕均为 10 种。
  - 精英战里搭配的弱怪也从同一个池子抽，一并生效；第一幕不变。
- **英雄石像鬼双人组**：从第二幕移到第三幕，只作为精英出现（做法同坠星成兽），精英版参数改用第三幕精英档位（14）。第三幕地图里没有它们的联机实体，联机时不抽这一组。
- `PartyEnemyAudit` 判断 DLC 敌人改为看第 6 列，兼容新的停用写法。

# 难度曲线：第二、三幕上调 · 2026-10-27

玩家到第二幕时构筑已经成型，第二、三幕基本可以平推。第一幕不变，第二、三幕整体上调，并让精英、Boss 与弱怪拉开档位（`scene-assets/tower-scaling.txt`，档位 N 使用原版区域强度效果 7000+N×10）：

| 幕 | 弱怪 / 精英 / Boss 档位 | 生命倍率 | 攻击倍率 | 相对上一版（生命 / 攻击） |
|---|---|---|---|---|
| 1 | 2 / 2 / 3（不变） | 1.28 / 1.28 / 1.66 | 1.20 / 1.20 / 1.49 | — |
| 2 | 7 / 9 / 10（原 6 / 6 / 7） | 2.41 / 3.25 / 3.70 | 1.83 / 2.28 / 2.47 | 弱怪 +6% / +4%，精英 +43% / +30%，Boss +54% / +35% |
| 3 | 12 / 14 / 16（原 10 / 10 / 11） | 4.84 / 6.56 / 6.88 | 3.24 / 3.53 / 3.64 | 弱怪 +31% / +31%，精英 +77% / +43%，Boss +66% / +36% |

每幕内按层数的递增（每步生命 +3%、攻击 +1.5%，最多 11 步）不变。已对仓库内 regulation 运行 `tower-scaling-patch`：改动 254 行，正好是第二、三幕的全部爬塔敌人行，第一幕与其他参数不变。参数是全局生效的，进行中的旧旅程也会用新档位。

# 试验 Boss：13 个追忆与 DLC Boss · 2026-10-27

Boss 池追加 13 个单部件 Boss（名称序号 140–152），已从 `trial` 改为 `party`，进入单人和多人 Boss 随机池。只用于 Boss 节点，不用于精英节点；专属阶段机制仍需实机验证，也可从调试菜单单人生成检查。

| 幕 | Boss |
|---|---|
| 1 | “接肢”葛瑞克、“满月女王”蕾娜菈（第二阶段本体） |
| 2 | 艾斯缇、“恶兆王”蒙葛特、神兽舞狮（DLC） |
| 3 | “鲜血君王”蒙格、“米凯拉的锋刃”玛莲妮亚（第一阶段）、“黑剑”玛利喀斯、“战士”荷莱·露、“黄金律法”拉达冈；DLC：“双月骑士”蕾拉娜、“花蕾圣女”罗米娜、“癫火之王”米德拉 |

- **为什么是试验**：当初生成 Boss 池时（`tests/prepare-boss-pool.py`）这批追忆 Boss 因“专属阶段、召唤或角色机制”被排除，艾斯缇因“需要专属大型场地”。原版第二阶段多由地图事件触发，爬塔用调试生成、没有这些事件，大概率只有一个阶段；场地适配、AI 与掉落表现都需要实测。DLC Boss 需要安装 DLC。拉塔恩、拉卡德、火焰巨人、普拉顿桑克斯、祖灵之王、弗尔桑克斯、艾尔登兽依赖超大场地或场地机制，没有加入。
- **多人实体**：这 13 个 Boss 标记 `party`，已追加到竞技场及共享守卫地图；侍从预览顺序与名称编号保持不变。`solo` 和 `trial` 标记仍保留给以后尚未移植的敌人。
- **参数**：新增 `scene-builder boss-append-patch`，为还没有参数行的部件补上 950000000 + 序号×2（精英 +1），做法与完整构建相同（复制原版 Boss 行、去掉掉落、按幕给卢恩、生命与卢恩按爬塔倍率），可重复运行；之后运行 `tower-scaling-patch` 换成爬塔档位。档位补丁现在也会替换 DLC 的区域强度（20007000–20007150、20007200–20007350）。已对仓库内 regulation 运行：新增 26 行，原有参数行全部不变，档位已应用。
- **推荐等级**：`reference/本体Boss等级与抗性.csv` 追加 13 行（估计值，决定可进入的幕与精英），抗性未填。
- **名称**（需在 Windows 上运行 `text-update`）：自动补上新 Boss 的名称（NpcName 9600140–9600152）与侍从预览；带词条的血条名称在新组合里按每组合 144 个编号排，序号 144 起放到第三段 9740000 + 组合×64，写好后加入第三个标记（SpEffect 9620097，`boss-affix-patch` 会保留）。未更新前新 Boss 带词条时血条显示原名。
# 苦难律法抗性与经济调整 · 2026-10-27

新增元素庇护 I / II（敌人魔力、火、雷、圣受到伤害 -10% / -20%）和异常耐性 I / II（七种异常触发阈值 +15% / +30%，保留原有免疫）。贫瘠的卢恩惩罚降为 -15% / -30%，奸商涨价降为 +15% / +30%。两档均为累计数值。

旧节点编号及旧律法码兼容，新抗性各 10 分。全队需更新 DLL 与 regulation.bin，当前协议 37 / TCP 22。详情见 `reference/law-resistance-balance.md`。

# HansFix3 修复逻辑移植 · 2026-10-27

合入用户提供补丁的守卫战全队共享、攻击锁恢复、旧旅程重连恢复、场边引导者延迟生成和系统光标钩子修复。凯丹佣兵及雪原山妖暂不再抽取，原有地图实体编号保留。另修复共享守卫结束后剔除队列造成的波次跳号，避免后续甲虫事件被拒绝。

新增 `Start-Seamless-NoAttendant.cmd` 诊断入口。原补丁“满血敌人 60 秒自动判胜”改为默认关闭，必须显式开启 `ERDTREE_TOWER_STALL_VICTORY=1`，且只有单人或房主执行。此移植不等于已根治竞技场闪退；来源与差异见 `reference/HansFix3-integration.md`。所有队员需更新同版（协议 36 / TCP 21）。

# 苦难律法联机支持 · 2026-10-27

联机新旅程由房主选职业后设置苦难律法，客机选职业后自动同步房主规则；全员律法一致才允许路线投票推进。中途发现规则不一致会停止推进，不强行改写进行中的旅程。

敌人强化及削韧抗性由房主施加一次，个人惩罚、奖励和商店限制由各自客户端执行。“嫉妒的世界”计入全队喝药，每次为存活敌人恢复 10% 最大生命，重复或过期上报不重复结算；读图、补满圣杯瓶和换战斗不会误触发。限时从同步开战后开始，客机同步“节制”时会同时更新圣杯瓶上限和实际持有量。

联机协议已更新，所有队员必须使用同一新版 DLL。单人规则保留。自动化测试已覆盖 2–8 人规则确认、过期指令、全律法节点存档和报文往返、喝药计数；尚未进行双客户端实机验证。

# 篝火营地测伤假人 · 2026-10-27

进入篝火营地、NPC 布置好并站稳后，会在玩家前方约 2 米、右侧 8 米处生成一个测伤假人（葛瑞克士兵，用爬塔的敌人参数），面朝玩家；离开营地时撤下。（2026-10-28 起联机时也生成，见下方条目。）

- **假人**：生命 50 万（游戏会把过高生命压至 524287），每次掉血后补满；落地后固定位置、朝向与动画，保留伤害及异常更新，不攻击。血量上限下调不会被当作伤害；万一一击打空血条，按满血量计入，并在 1 秒后于原位置重新生成。
- **统计**：按假人每帧掉的生命计算伤害，出血、中毒等状态伤害也算在内。从第一击开始显示 DPS、总伤害、击数、用时、最近一击与最高一击，停手 4 秒后结算并隐藏面板。DPS = 总伤害 ÷ 用时（不足 1 秒按 1 秒）。按生命比例计算的异常伤害会随假人高血量增大，不代表普通敌人的实战 DPS。
- **数值口径**：伤害按葛瑞克士兵的防御与减伤计算，用于比较不同构筑，不等于对 Boss 的伤害。
- **实现**：`native/src/dummy.rs`，用调试生成角色的接口生成，通过调试标志禁止攻击与移动；统计逻辑 `Meter` 有单元测试。
- **待实机确认**：假人位置是否合适；营地里有敌对角色时是否触发战斗音乐，或影响与营地 NPC 的交互。

# 传说武器金色流光 · 2026-10-27

握在手里的传说品质词条武器，刀身会挂上原版的金色附魔光效，并在两种之间轮换：黄金淬炼（深金）与神圣涂油（淡金白光）。刀身特效、刀身染色和挥砍轨迹的颜色一起变化，只有视觉，不加任何数值。

- **规则**：每种光效停留 1.4 秒，换下一种时上一种多留 0.3 秒，减少断档。左右手分别判断；双手持握时收在背上的那把不发光；换下武器后撤下。近战武器都会发光（含剑骸大剑这类原版不能涂油的特殊武器），火把、盾、法杖、圣印记、弓弩和香水瓶除外；传说武器共 1443 件，其中 1002 件会发光。
- **不影响涂油**：光效不占涂油所在的类别，不会顶掉玩家自己的涂油或武器战技附魔；同一只手已有原版附魔时自动让位，附魔结束后恢复。
- **调试**：调试菜单（F8）物品页最上方可以切换配色（金色流动、金色流动 + 雷光、只用黄金淬炼、只用神圣光、关闭），也可以勾选“预览”，让手上任意近战武器发光，不必先拿到传说武器。
- **实现**：`scene-builder weapon-glow-patch` 在 9830000 段写入 6 条只有视觉的效果（3 种光效 × 左右手），复制中性的 90400，只引用原版附魔光效行（黄金淬炼 8760/8761、神圣涂油 61/5140、雷电涂油 151/5105），可原地重复运行，构建记录见 `scene-assets/weapon-glow-build.json`；原生 DLL 由 `weapon_glow::sync` 按手上武器挂上并轮换。
- **待实机确认**：换色时是否有明显断档、与涂油同时存在时的显示、特殊武器的刀身挂点是否完整、联机时队友是否看得到。

# 问号房事件单独计算概率，赌运事件搬进事件房间 · 2026-10-27

问号节点一律传送到事件房间以后，卡片式的剧情事件在正常流程里已经遇不到。现在移除鲜血祭坛、流浪祈祷者、月光泉、遗弃行囊、禁书抄写员、受伤的铁匠 6 个故事；骰子赌徒、盲盒商人、词条重铸台改为事件房间里的事件：进房间后与 NPC 交谈，打开原版对话菜单（两个选项与“离开”），选项后弹出原版确认框写明价格、规则与概率，确认后结算并弹出结果对话框（骰子输赢、开出装备、重铸完成）；卢恩不足、右手没有词条武器、传说不能精炼等情况会提示且不消耗任何东西。每处只能成交一次，之后从传送门离开。菜单文字（menu 第 33 表 9500130–9500154，`RecoveryText.GambleEntries`）需在 Windows 上运行 `text-update` 写入，未更新前菜单选项显示为空。

新开的旅程（`event_rules` 2）每个问号房按权重表（`events::EVENT_WEIGHTS`，合计 20）单独抽取一个事件，由种子与节点决定，读档不变：

| 事件 | 权重 | 概率 |
|---|---|---|
| 试炼（下一百层／史东薇尔跑酷／战车／领 800 卢恩） | 4 | 20% |
| 三重宝匣 | 2 | 10% |
| 贪欲祭坛 | 2 | 10% |
| 上锁宝箱 | 2 | 10% |
| 粪金龟 | 2 | 10% |
| 泉水 | 2 | 10% |
| 骰子赌徒 | 2 | 10% |
| 盲盒商人 | 2 | 10% |
| 词条重铸台 | 2 | 10% |

- 没有石剑钥匙时，上锁宝箱照旧改为三重宝匣或贪欲祭坛。
- 赌运事件只在单人旅程出现；联机时这一格改为三重宝匣或贪欲祭坛，全队照常一起进房间。
- 旧存档（`event_rules` 0、1）问号房保持原来的 8 格分配，没有赌运事件。
- 修正：字表漏掉了全角空格（U+3000），界面里“持有卢恩　·　…”这类分隔显示成问号；字体已重新生成。另外职业卡底部不再显示借用的原版出身。

# 界面全部改用思源宋体，中文换行 · 2026-10-27

- **正文字体**：界面正文从系统黑体（SimHei）改为思源宋体常规体子集（Tower Serif，`scene-assets/fonts/TowerSerif-Regular.otf`），标题与特效文字继续用粗体（Tower Title Serif）。两套都只加载界面字表里的字形，字体贴图仍是 4096×4096；正文字体文件缺失时退回系统黑体。`scene-builder/title_font.py` 现在同时裁出常规体与粗体：`python scene-builder/title_font.py <NotoSerifCJK-Regular.ttc> <NotoSerifCJK-Bold.ttc> <仓库根目录>`。
- **中文换行**：原来 ImGui 只在空格处换行，中文长句会被硬切，出现单字成行、标点打头。现在所有自动换行的文字（职业卡、构筑面板、结算页、档案、奖励详情、事件、调试菜单等）都按中文规则换行：汉字之间都可以断行，“-25%”这类数字与英文不拆开，“，。；）%”等标点不放在行首，“（《”不留在行尾。
# 原生装备名品质特效：传说为灾厄“燃金”式（实验）· 2026-10-27

其他品质也有特效，品质越低越少（原生详情页与自绘界面一致）：

| 品质 | 字身 | 描边与光晕 | 扫光 | 闪光 | 星光与字后光 |
|---|---|---|---|---|---|
| 传说 | 暗红紫 | 金描边 + 向上火焰 | 有 | 约 3.3 秒一次 | 星光密，字后金光 |
| 史诗 | 暗紫 | 紫描边 + 两道环绕旋转的紫影（灾厄 CosmicPurple） | 有 | 无 | 星光稀疏，字后淡紫光 |
| 稀有 | 蓝色缓慢流动 | 随呼吸明暗的柔和蓝光 | 有，较慢 | 无 | 无 |
| 普通 | 原色 | 无 | 偶尔一道淡扫光 | 无 | 无 |

原生详情页按“传说·／史诗·／稀有·／普通·”前缀的字符编码识别品质，换到另一种品质时重建滤镜，换到没有品质前缀的物品时恢复原样。

自绘界面（奖励卡、奖励详情、构筑面板）见 `fancy_text::quality_name`：传说为 `auric`（火焰副本与 8 方向描边先画、暗红紫字身后画、窄扫光只落在字上、闪光、上升旋转的十字星光、字后柔和的横向光带）；其他品质由 `glyph_pass` 按档位组合光晕、描边、字身与扫光，史诗另加字后光与稀疏星光。补正属性与防具类型保留各自的颜色，体现在描边上（如力气红描边、灵巧绿描边，全属性五色轮转）；其他品质不变。

武器、防具详情页的传说装备名（识别“传说·”前缀）改为参照泰拉瑞亚灾厄模组的稀有度名字做法：灾厄并不靠粒子，而是把同一行字叠画多层做亮色描边与光晕，再加一道窄扫光与偶发闪光。这里用 Scaleform 的文字滤镜与加色混合实现：

- **字身**：逐字配色并缓慢流动。默认“燃金”风格为暗金字身（灾厄的招牌：暗色字身 + 发光描边）；构建时 `--style gold` 改为亮金字身配暗琥珀描边。
- **扫光**：亮度按 ((sin(kx − vt) + 1) / 2) 的 n 次方取峰值，只改字的颜色，字间空隙不发白（早先版本另画了一条斜向亮带，扫过空隙也会发白，已去掉）。普通、稀有字身本来就亮，用 120 次方的窄峰；史诗、传说字身暗，窄峰会让单个字从暗色突然跳亮，改用 24 次方的宽峰（约两个字宽、边缘渐变），最多只提亮到四成多。
- **闪光**（传说）：约每 2 秒有六成机会亮一下（平均约 3.3 秒一次），0.5 秒内渐亮渐暗，主要提亮描边与热光，字身只略微泛白，不抖动。
- **文字滤镜**（接在原有滤镜之后）：金色描边、内层热光、两层向上偏移的投影组成火焰（一层快速闪动，一层左右摆动），外层泛光随呼吸明暗。燃金风格的字身为暗红紫（灾厄燃金的 77,0,33，在相近色间缓慢流动）。
- **字后与字前**：加色混合的椭圆金光；星光照灾厄 CosmicPurple 的做法，位置固定、轮流亮起、上升并旋转的十字光，约每 20 像素宽一颗。旧版的十字星芒、下划线流星、火星与扩散光环已移除。
- 不改属性、字体或字号；切换到非传说装备时清除装饰并恢复原有颜色与滤镜。仅覆盖两份 `scene-assets/menu/02_05*.gfx`，商店左侧列表和道具详情不受影响。它与爬塔自绘界面的动态文字是两套实现。

源码为 `scene-builder/native_name_glow.py`，构建需游戏 GFX 与 JPEXS FFDec 26.4.0：`--ffdec`、`--original`、`--output`，可选 `--style auric|gold`、`--java`。`--rebase` 允许以上一版已打补丁的菜单为输入，先剥离旧的名字特效再写入新的（本版即由仓库内上一版菜单重建）。构建会检查只有脚本块（DoABC）改变、其余脚本反编译结果不变，SHA-256 记录在 `reference/native-name-glow-build.json`（`originalSha256` 为原版菜单，`baseSha256` 为本次输入）。与其他修改相同菜单文件的 UI 模组不能直接叠加。已通过编译与结构校验；效果按 Pillow 近似模拟预览过，尚未实机确认（尤其是加色混合、渐变填充与 `getCharBoundaries` 在 Scaleform 中的表现）。

# 动态文字特效与标题字体 · 2026-10-27

- **动态文字特效**（`native/src/fancy_text.rs`）：把文字拆成逐个字形绘制，每个字单独计算颜色与位置，做出流光、渐变流动、呼吸亮度、波浪、不规则抖动、残影、闪烁等效果，可叠加双层外发光与深色描边。ImGui 的渲染管线固定、不能插入自定义着色器，这里只用绘制列表叠加多层字形实现。
- **Boss 词条行**：屏幕上方的词条改为逐个上色、带动态效果，颜色与 Boss 身上的光效一致：狂暴（红·抖动发光）、黄金律法（金·流光发光）、涅槃（橙金·渐变发光）、嫉妒（紫黑·闪烁发光）、傲慢（白金·流光发光）、迅猛（青绿·残影）、吸血（血红·呼吸发光）、荆棘（暗红·抖动）、腐败（红橙·波浪）、坚毅（石色·呼吸）、铁壁（钢蓝·流光）、再生（绿·呼吸发光）。
- **物品品质特效**：奖励卡、奖励详情与构筑面板里的装备名改用标题字体。传说品质整个名字金色流光加发光（包括传说魔法、祷告）；其他品质只有前缀带特效：史诗紫色呼吸发光、稀有蓝色流光、普通素色描边；名字其余部分用品质色。名字中间的补正组合每个属性各用自己的颜色并缓慢流动（力气赤红、灵巧翠绿、智力蔚蓝、信仰圣金、感应绯紫，斜杠灰色，全属性五色轮转）；防具类型各有样式（物理钢灰流光、魔法蓝色呼吸、锈蚀锈红波动、艾尔登金色流光发光）。传说品质的补正与防具类型保留各自颜色，不被金色覆盖。
- **标题字体**：新增思源宋体粗体子集（Noto Serif CJK SC Bold，SIL OFL 1.1，裁剪后改名为 Tower Title Serif，`scene-assets/fonts/TowerTitleSerif-Bold.otf`，许可见 `licenses/NotoSerifCJK-OFL.txt`），按 32 像素加载，用于带特效的标题文字。由 `scene-builder/title_font.py` 从系统字体裁出 GB2312 汉字与仓库文本中出现的全部字符（7553 个）。
- **字体贴图不变大**：正文黑体与标题宋体都只加载界面字表（`scene-assets/fonts/ui-glyphs.txt`）里的字形，不再加载全部汉字；两套字体加起来仍是 4096×4096 的贴图。缺字表时退回原来的范围。
- **物品名颜色标签测试**：`text-update` 会把爬塔里用不到的原版道具“饶舌头颅”（2207）的名字改成带 `<font color>` 标签的测试文字；F8 调试菜单“战斗”页的“发放颜色标签测试道具”可以领取，在背包里查看名字是彩色还是原样显示标签，用来决定原版菜单的装备名能否加静态颜色（原版菜单由游戏绘制，不能做动态特效）。
- **血条颜色标签测试**：F8 调试菜单“战斗”页新增“血条颜色标签测试”。在 Windows 上运行 `text-update` 后会写入一条带 `<font color>` 标签的测试文字（NpcName 9799999），打开开关后主 Boss 血条显示这条文字，用来确认游戏的血条是否支持颜色标签。

# Boss 词条新增吸血、荆棘、迅猛，黄金护盾更醒目 · 2026-10-27

- 新增 3 种 Boss 词条（新开的旅程生效，进行中的旧存档仍只有最早的 9 种）：
  - **吸血的**（1 点，续航组）：每次打中你，回复其最大生命 1.5%。
  - **荆棘的**（2 点）：受到伤害的 8% 反弹给你，不会致死（由房主计算，联机时只反弹给房主）。
  - **迅猛的**（1 点，增攻组）：动作速度 +20%，出招、收招、移动都更快（运行时把 Boss 的动作播放速度保持在 1.2 倍，由房主计算）。
- **互斥组**：增攻（狂暴、嫉妒、傲慢、迅猛）、续航（再生、涅槃、吸血）、防御（铁壁、黄金律法）各只出一个。
- **血条名称**：组合从 111 个增加到 215 个；最早的 111 个组合序号与名称编号不变，新组合的名称从 9722200 起每个组合 144 个编号（`scene-assets/boss-affix-combos.txt` 只追加）。新组合的名称要在 Windows 上重新运行 `text-update` 生成，生成后写入第二个标记（SpEffect 9620098）；在此之前新组合的血条显示 Boss 原名，屏幕上方照常显示词条。
- **黄金律法的护盾更醒目**：护盾展开时同时挂黄金壁垒、黄金雷电附加、黄金誓言三个原版金色光效（原来只有黄金誓言）；屏幕上方词条下面新增提示，展开前 2 秒橙色显示“黄金护盾即将展开”，展开中金色显示“黄金护盾展开中 · 受到的伤害 -70% · 剩 N 秒”。
- **词条光效**：每个词条叠 2～3 个原版全身光效，颜色互相区分。迅猛（整场）：风之结晶露滴 + 刺客的手法 + 野兽的活力；荆棘（整场）：荆棘斗篷 + 鲜血君王的欢愉 + 荆棘龟裂露滴；吸血（每次回血闪 1.5 秒）：血税 + 吸血龟裂露滴；嫉妒改为黑焰（黑焰庇佑 + 黑焰缠身），傲慢改为白金圣光（王之神圣加护 + 神圣加护），与狂暴的红光、黄金律法的金光区分开。
- `boss-affix-patch` 现在可以原地更新、追加、删除本段效果，保留血条名称标记。

# 职业机制去重、专属起手与构筑面板职业栏 · 2026-10-27

- **与誓约不再重复**：守誓骑士改为“举盾防御时受到的所有伤害 -25%（含物理）、防御耗精 -30%”，复制珍珠盾护符的举盾判定；影刃改为“致命一击后 10 秒内对敌人的伤害 +20%、精力恢复 +5”，复制介错刀的致命一击触发链；狂战士改为“受到的削韧 -30%、生命低于一半时受到的伤害 -15%、胜利回复 8% 生命”。`class-patch` 现在可以原地更新、追加、删除本段效果，共 12 条。
- **专属起手武器**：狂战士右手换成巨斧（战斧挪到右手第二格），召唤师右手换成短剑（另带两份骨灰）。
- **构筑面板**最上方新增“职业”一栏：职业名、定位与机制；旧存档的旧职业显示“沿用原来的职业被动”。
- **联机**：每位玩家各自从梅琳娜开新局并选择职业；开局前仍会检查队伍就绪。

# 职业重做：六个定位明确的职业 · 2026-10-27

- **开局流程**：大赐福“开始新旅程”（或通过种子开始）后先进入“选择职业”界面：六张带插画与动态效果的职业卡，写明定位、机制、起手与擅长；选定后进入苦难律法，再开局。联机时选完职业直接开局。梅琳娜原来的 10 选 1 职业菜单不再列出选项。
- **六个职业**：守誓骑士（流浪骑士）、狂战士（勇者）、影刃（武士）、星辉术士（观星者）、祷誓者（预言家）、召唤师（密使）。括号内为借用的原版出身（属性、外观与起手装备），编号不变，旧存档照常读取；剑士、盗贼、囚犯、一贫如洗不再可选，进行中的旧存档可以照常打完。
- **职业机制**（新开的旅程生效，`scene-builder class-patch` 写入 SpEffect 9810000 段）：守誓骑士防御反击 +30%、防御耗精 -30%；狂战士生命低于一半伤害 +20%、胜利回复 8% 生命；影刃致命一击 +30%、精力恢复 +5；星辉术士进战斗回复一半专注、魔法耗专注 -15%；祷誓者祷告耗专注 -15%、胜利回复 25% 专注；召唤师胜利时召唤物还活着则不消耗骨灰。
- **起手附带**：狂战士多带一把巨斧，召唤师带离群野狼与骸骨民兵的骨灰。
- **奖励与誓约**：武器奖励约七成来自本职业擅长的类型；星辉术士、祷誓者一半的奖励页必有魔法 / 祷告，召唤师每页都有骨灰、商店常备骨灰、召唤流余烬必定可出；每幕第一张誓约按职业倾向。旧存档（`class_rules` 为 0）保持原来的奖励与被动。
- **职业传承**：传承页只列六个职业，开局护符列表按新定位重排。

# 第三幕精英与 DLC 敌人扩充 · 2026-10-27

- 修复多人地图划线在传送、过关读图时丢失：暂时卸载角色不再清空共享笔迹和待同步划线；换幕、结束旅程和切换角色仍清空。
- 修复队友先选“跳过领取 800 卢恩”时，本地 NPC 菜单尚未关闭就结束事件的情况；试炼和跑城的同步决议先关闭对话，再结算或传送，关闭失败时不提交奖励。
- 坠星成兽仅出现在第三幕精英节点，使用第三幕精英数值；坠星兽物保持原有第二幕规则。
- DLC 敌人由 12 种扩充到 20 种：第一幕新增幽影平民、大型蜘蛛蝎；第二幕新增指虫吸盘怪、壶中内脏、锻造魔像、角人祭司；第三幕新增大型指虫吸盘怪、幽影米兰达花。单人和联机使用相同池子。
- 保留原有 732 个战斗实体编号，追加 32 个 DLC 实体及 1 个第三幕坠星成兽实体，并补齐对应守卫事件、AI、血条和预览名称。联机各玩家须一起更新 DLL 和 scene-assets，旧协议会被拒绝。

# 召唤流余烬 · 2026-10-26

- 新增四枚召唤流余烬，只在身上带着骨灰（拿到过任何骨灰奖励）时才会出现在战斗奖励里，没有骨灰时奖励池与之前完全相同：
  - **仿身泪滴的替身**：召唤物在场时，你受到伤害的 30% 改由召唤物承受（召唤物至少留 1 点生命）。
  - **灵骸迸裂**：召唤物倒下或消失时，对 6 米内敌人造成其最大生命 8% 的伤害，对 Boss 最多 1%（联机时由房主计算）。
  - **众灵的盛宴**：敌人倒下时，召唤物回复 15% 生命，你回复 5% 专注。
  - **灵唤铃的号令**：召唤物造成的伤害 +20%，受到的伤害 -20%（新增效果 9670050，挂在召唤物身上）。
- 余烬补丁（`ember-patch`）改为可以向已有的 9670000 段追加新效果；徽记图集新增 `scene-assets/ember-art/emblems-summon.png`，切图脚本输出 990000–990015 共 16 枚徽记。

# 职业传承（局外养成，不加数值）· 2026-10-26

- **每个职业单独计算**：每个角色存档一份 `.legacy` 文件（与旅程存档同目录），按职业记录熟练度经验与选用的开局护符。整局结束时给这一局的职业加经验；调试旅程不计。
- **熟练度经验**：打赢的普通战 8、精英战 20、Boss 按幕 50 / 100 / 150，抵达第二幕 +40、第三幕共 +120，登顶 +150；苦难律法每 2 分再加 1%（最多 +150%）。等级 Lv 0 → 10，第 n 级升下一级需要 100 + 25n 经验，满级共 2125。
- **开局护符**：原来每局固定送的祖灵角改为可选。每个职业在熟练度 Lv 1 / 3 / 6 / 10 各解锁一枚按打法挑选的原版基础护符，强度与祖灵角同档，只是换一种用法（例如武士：献斗剑护符、远箭护符、带翼剑徽章、绿龟护符；观星者：魔法师球护符、卡利亚徽章、蓝色舞娘、染蓝凶刀）。完整列表见 `src/legacy.rs` 的 `talismans`。
- **生效方式**：在大赐福开局时发放选用的护符（重置角色时不再自动发祖灵角），并记进旅程存档；这枚护符不会再作为战斗奖励出现。更换从下一局开始生效，联机共同旅程同样适用。
- **界面**：旅程档案新增“传承”页（Q / E 或 LB / RB 切换）：左侧十个职业的等级与已解锁护符数，右侧选中职业的熟练度进度、下一局的开局护符和五枚可选护符（图标、效果、解锁等级）。方向键或鼠标选择，Enter / A 或点击选用。结算页种子下方显示本局的熟练度增长，解锁新护符时会写出护符名。

# 旅程档案、图鉴与手柄操作 · 2026-10-26

- **旅程档案**：键盘 J、路线图边栏“档案 [J]”、苦难律法界面左上的“旅程档案”按钮，或手柄 View 键打开（战斗中不响应），Q / E 或 LB / RB 切换分页，Esc / B 或再按 J 关闭。
  - **往期旅程**：最近 100 局，每局一行：结果（登顶 / 倒下 / 暂离）、职业与到达位置、律法分与种子、誓约、余烬徽记、多久之前、倒在谁面前。上下键或鼠标选择，Enter / A 打开当时的结算页，Esc / B 回到列表。
  - **图鉴**：誓约、余烬、Boss、词条四类，遇到过的点亮并显示次数（立誓次数与最高等级、获得次数、交手与击败次数、出现在几局），没遇到的显示“？？？”与解锁方式；右侧显示总局数、登顶次数、最远位置与律法最高分。方向键在条目间移动，鼠标悬停同样可以查看。只统计非调试旅程，整局结束后计入。
  - 数据来自启动目录的 `tower-runs.jsonl`：每局结束时追加一行完整的结算记录（`src/journal.rs` 的 `Record`，含职业、结果、位置、总数、圣杯与记忆、律法、誓约、余烬、拿到过的词条和每场战斗），连续重复写入的同一局只算一次。
- **结算页**改为直接渲染这条记录，从档案打开的旧结算页与刚结束时看到的完全一致；余烬面板下方显示选中余烬的效果，左右键或鼠标切换，不再依赖悬停。
- **手柄**：路线图上 Y 开关构筑面板、View 打开档案；右摇杆与 LB / RB 在指针不在面板上时也能滚动构筑面板和档案列表。
- **前缀概率放宽**：新开的旅程（词条规则 4）中普通 / 稀有 / 史诗 / 传说的前缀概率由 45 / 30 / 18 / 7 改为 25 / 35 / 28 / 12；精英、Boss 的品质保底不变。进行中的旧存档继续用原来的概率。

# 构筑显示与结算回顾 · 2026-10-26

- **路线图的构筑面板**：边栏新增“构筑 [C]”按钮（也可按 C 键），在路线图右侧滑出与誓约、律法界面同风格的暗金面板，分区列出已立的誓约（等级徽记、加成与代价）、持有的余烬（徽记图标）、护符赐福、苦难律法（分数、评级、律法码，节点图标悬停看效果），以及当前握在手里的武器与身上防具的词条（图标、按品质着色的名字）。内容过长可以滚动；装备词条由运行时每秒读取一次身上的装备。
- **余烬徽记**：12 种余烬各有一枚专属徽记（`scene-assets/ember-art/`，生成提示词与切图脚本 `scene-builder/ember_art.py` 一并保留），用在奖励页的余烬卡、构筑面板和结算页；徽记文件不全时回退到原版护符图标。余烬卡改用余火色外框与橙红色的类别、标题，与普通奖励区分开。
- **结算页重做**：标题下直接写明终局（倒在哪些敌人面前、第几幕第几层的哪种战斗，或三幕全部通关）；下方三块面板——“旅程”列出节点、战斗、物品总数与三幕各自的战绩（击败的 Boss、战斗与精英场数、倒下的层数），以及圣杯、记忆与苦难律法；“誓约”列出每条誓约的等级、加成与代价；“余烬”以徽记网格展示，悬停看效果。战绩来自每场战斗结束时记入存档旁 `.history` 文件的幕、层、节点类型、胜负与敌人（新开一局时清空，读档继续不丢）。每局结束时另往启动目录的 `tower-runs.jsonl` 追加一行整局数据（种子、职业、结果、到达位置、律法、誓约、余烬与每场战斗），供平衡参考。

# 斗蛐蛐实验 · 2026-10-26

为“看怪物互斗并下注”的事件做的可行性实验，放在调试菜单（F8）的“战斗”页：选红方、蓝方两只敌人和一个阵营值，“设为下一场”后进入任意战斗节点，两只敌人同时出场，蓝方（或勾选后两只都）挂上改阵营的效果。这场战斗中玩家不受伤害；第一只敌人倒下时在状态栏和日志（搜索 BOUT）记下胜者与用时，之后恢复玩家，可以动手清场；120 秒内没有分出胜负也会记下。

改阵营效果复制原版“结晶飞镖·混乱”（SpEffect 6910，阵营 29），持续到战斗结束，阵营值分别为原版用过的 24、26、27、29、30、34（SpEffect 9680000+阵营值），由 scene-builder 的 `bout-patch` 模式加入，可重复运行。实验要确认的是：哪个阵营值能让两只敌人互相攻击、是否会转而追玩家、不同组合的胜负是否稳定。确认可行后再做正式的赌局事件。

# 商店圣杯滴露与钥匙价格 · 2026-10-27

另有独立 30% 概率出售一把尚未获得的质变砥石刀，基础售价 6000 卢恩、库存 1 个，从铁制／灼热／神圣／辉石／漆黑砥石刀中抽取，占用第二种飞刀的槽位。基础砥石小刀仍开局赠送；五把都获得后该槽继续卖飞刀。货单结果固定，重开菜单不重抽；旧货单里已获得的砥石刀显示售罄，其他商品库存不重置。

新货单有 50% 概率出售一个圣杯滴露，基础售价 5000 卢恩，占用原食物槽位，总货架数不变；未抽中时该槽仍出售食物。与石剑钥匙的 20% 出售概率独立，两者可以同时出现。石剑钥匙基础售价降为 2500 卢恩。职业折扣与律法价格修正照常生效。

旧货单再次打开时更新钥匙／滴露价格，保留购买状态和其他商品，不补回售罄库存；圣杯滴露概率用于新生成的货单。

# 品质只看前缀 · 2026-10-26

装备品质与原版武器稀有度分开：新旅程（词条规则 3）抽词条装备时不再以原版稀有度为最低品质，亵渎圣剑这类原版传说装备也会以普通、稀有、史诗、传说任一前缀出现，品质、颜色与游戏内稀有度都以前缀为准。保底改由来源决定：

| 来源 | 最低品质 |
|---|---|
| Boss 奖励 | 三选一，第一张保底传说，其余两张按普通奖励池与品质概率抽取；仍有机会多金 |
| 战车与下行试炼的奖励 | 传说 |
| 精英奖励、上锁宝箱 | 史诗 |
| 普通战与宝箱奖励、商店、盲盒 | 不托底，按前缀概率（普通 45%／稀有 30%／史诗 18%／传说 7%；盲盒按其档次） |

旧旅程（词条规则 2 及以下）仍以原版稀有度为最低品质，待领取的奖励页不变。

# DLC 敌人用于多人

12 种 DLC 敌人现在可进入多人战斗和共享守卫事件。三个竞技场新增 48 个预置战斗实体，事件地图新增 48 个守卫实体；共 732 个战斗槽位及 732 个守卫槽位。原有实体、血条名称和侍从预览编号保持不变。敌人沿用原生地图的请求、加载就绪、战斗启停与卸载确认流程。

联机双方需要安装 DLC 并使用相同版本的 DLL 与 scene-assets。为阻止旧客户端按不同敌人池选怪，自动组队协议升至 33，手动联机协议升至 18。生成器 `party-dlc-patch` 从本机 DLC 归档提取实体模板，在原有多人地图上追加；需在基础多人地图生成后运行。已验证资源引用、实体编号、事件字节码和单人／多人抽选覆盖，尚未进行真实双客户端联机验证。

# 随机词条护符

新增 109 类、370 个品质变体的词条护符，包含属性、伤害、减伤、恢复等被动效果，以及近战命中累计、附近异常状态、击杀、蹲下等触发效果。新开局抽到护符时有 50% 机会替换为词条护符，奖励、宝箱／事件和商店均接入。普通／稀有／史诗／传说采用 45／30／18／7 的基础权重；仅存在高阶版本的类型保留原包品质下限。领取后固定，不占用原版护符编号，需要装备并占用护符栏位才生效。

复用用户提供的 RNG Lands - Ruby 0.7.2 参数机制，共迁移 793 条效果、行为、弹丸、攻击和特效参数，不导入已经移除的 Ruby 法术物品。同稀有度的命中触发护符互斥，其他重复装备限制见护符说明；跨稀有度的最终叠加行为仍由原生效果规则决定。回蓝四阶为 4%／6.5%／10%／14%，按原累计机制触发，不是每次命中直接恢复，也未统一改成 5 秒冷却。

“暴击后增伤”一类的四个变体因入口与效果持续时间未核实，暂未加入。其他效果完成静态参数引用、数值和奖励／商店测试，尚未逐项完成游戏内触发验证。

旧旅程默认保持原奖励规则，需新开旅程启用词条护符池。生成时设置 `ERDTREE_RUBY_SOURCE` 指向用户持有的原包 regulation.bin，再运行 `talisman-affix-patch`；随后运行 `talisman-affix-verify`。原包文件本身不随项目复制，来源哈希及排除项记录在 `talisman-build.json`。

# 词条武器质变名称修复

补齐 34,272 条词条武器的质变名称，覆盖全部品质、补正组合和 DLC 武器。名称复用原版质变名称，并保留品质颜色与星级，例如“稀有·厚重匕首”。原先只有标准版名称，质变后的参数存在但对应名称条目缺失。已有质变武器在下次加载文字资源后也会使用补全名称。

`text-update` 会自动补齐名称，`affinity-name-verify` 检查完整性、颜色标签与重复运行一致性；不修改装备编号、强化、词条或战灰。

# 盾牌与弓弩的随机战灰限制

新获得的盾牌、突刺盾、轻弓、弓、大弓、弩与弩炮按游戏原版参数筛选战灰，保留各自的武器类型及特殊战灰限制。原版不能替换战灰或没有兼容候选的武器保留固有战技。其他武器继续使用完整随机池。

奖励预览、实际发放、契约、开局装备与商店使用同一套筛选。限制只作用于新抽取，不改已获得武器的战灰，也不收回先前开放的手动装配能力。`protected-ash-pools.tsv` 从原版 regulation 生成，不能使用已经放开限制的模组参数作为兼容性依据。


# 修复：腐败、出血、冻伤积满后不发作 · 2026-10-26

Boss 词条“腐败的”与余烬“鲜血君王的赐福”“永冻吐息”给目标挂的是自建的积累效果，复制原版行时把积满后的发作内容（持续时间、扣血、特效）一并清空了：积满后游戏判定为发作、显示“猩红腐败”等状态，但没有任何后续。现改为：

- 腐败的：直接使用原版“NPC：猩红腐败”（SpEffect 21001，每次积累 20），积满后照常持续扣血；自建的 9620041 停用。只改 DLL。
- 余烬的出血、冻伤：复制原版鲜血油脂、冻结油脂的命中效果（3191、3141），保留发作内容，只把积累值改为 12。`ember-patch` 会把旧版的这两行原地替换，可重复运行。

# 赌运事件 · 2026-10-26

（2026-10-27 起三个赌运事件改为事件房间里的事件，见最上方。）

- **骰子赌徒**：押 1000 或 3000 卢恩，赢了翻倍、输了全归赌徒。输赢由种子与节点决定，与押多少无关，读档重来结果不变。
- **盲盒商人**：普通盲盒 2000 卢恩（稀有 65%／史诗 30%／传说 5%），高级盲盒 5000 卢恩（稀有 15%／史诗 55%／传说 30%），随机一件本职业可用的武器或防具。先按概率定品质，再只从能以该品质出现的装备中抽取（奖励装备的最低品质为稀有），本局已拿过的装备会顺延跳过。
- **词条重铸台**：重铸 2000 卢恩，把右手的词条武器换成同一把武器的另一种词条组合，1/5 的概率品质 +1；精炼 6000 卢恩，品质必定 +1（传说品质不能精炼）。强化等级与战灰保留，替换流程与“受伤的铁匠”的武器强化相同：给出新副本、自动装备、移除原武器。右手不是词条武器时不扣卢恩。

事件界面的卡片标题与说明随事件显示。

# 调试菜单 · 2026-10-26

在启动目录（与 tower-preview.log、scene-assets 同一目录）放一个名为 `tower-debug.enable` 的空文件后，游戏中按 F8 打开调试菜单；没有这个文件时 F8 无效。联机时调试命令不会执行。

- **战斗**：按层列出本幕所有节点，点击即可跳到该节点（沿路线图找一条通往它的路径，路径上的节点记为已走过）；指定下一场单人战斗的敌人，可选怪物池里任意敌人（含 DLC，可设 1–4 只）或任意一组 Boss（整组生成），生成后恢复正常抽取。
- **构筑**：直接设置每份誓约的等级（无 / I / II / III）、勾选余烬、按路线勾选苦难律法节点（节制会同步重算圣杯瓶上限）。
- **物品**：按名称或说明搜索可发放的奖励物品，例如“致命一击”“传说·葛孚雷”，点击获得。
- **状态**：切换到第 1、2、3 幕的起点（路线与正常打过去完全一致，生命与圣杯瓶回满）、回满生命专注与圣杯瓶、加卢恩。

改旅程的命令只在路线图界面、没有战斗、传送与领奖时执行；回满、加卢恩、发物品随时可用。用过调试菜单的旅程会标记为调试旅程（存档 `debug` 字段）：誓约进度不再校验，不计入苦难律法最高分，结算页注明“调试旅程”。规则部分位于核心 `debug` 模块并有自动测试。

# 精英战送圣杯滴露，商店不再发壶 · 2026-10-26

精英战胜利后直接获得一个圣杯滴露，与战后奖励三选一无关；单人与联机房主在胜利结算时发放，联机客机在收到胜利消息时发放，发放失败（背包与仓库已满）只记日志，不影响领奖。

商店不再在进店时补满 3 个龟裂壶，也不再卖投掷壶（原版里投掷壶的持有数量受龟裂壶限制，单独停掉龟裂壶会让买到的壶拿不住）。原来卖投掷壶的一格改卖第二种飞刀，货架格数与其余商品位置不变；已保存的商店货单照旧。

# DLC 敌人与更难的小怪 · 2026-10-26

怪物池加入 12 种 DLC 敌人，名称取自游戏内的骨灰与装备名：

| 幕 | 普通怪 | 强敌 |
|---|---|---|
| 第一幕 | 人形苍蝇 | 咒剑士 |
| 第二幕 | 守墓鸟、拷问官 | 火焰骑士、角战士、血怪 |
| 第三幕 | 梅瑟莫士兵、蜘蛛蝎 | 黑骑士、死骑士、山妖骑士 |

强敌也会作为普通战里的“强怪”出现；咒剑士同时加入第一幕的精英战。小怪整体加强：普通怪的统一档位每幕 +1（第一、二、三幕分别为 2、6、10，与精英同档，生命约 +10%、攻击约 +6%）；战鹰、歌唱蝙蝠停用，连同原先在代码里排除的蚯蚓脸、巨型蚯蚓脸，在 enemy-pools.txt 中以 `retired` 标记，名称与联机实体编号保持不变，只是不再抽到。

DLC 小怪以 `dlc` 标记，已经支持多人：竞技场和共享守卫地图均有预置实体，未停用的敌人在单人和联机使用相同池子。参数由 `enemy-pool-patch`、`tower-scaling-patch`、`team-attack-patch` 构建，多人地图由 `party-dlc-patch` 追加，原有实体编号保留。Boss 参数按实际编号段（950000000–950100000）判断，避免把编号更大的 DLC 小怪误判为 Boss。

需要在 Windows 上运行一次 `text-update`：补上 12 种 DLC 敌人的血条名称（NpcName 9610101 起），并更新侍从的敌人预览（menu 第 33 表，DLC 敌人排在 Boss 之后，已有编号不变；与 `melina-patch` 写入的内容一致）。未更新前 DLC 敌人的血条与预览不显示名称。单人调试生成 DLC 模型、DLC 敌人在竞技场里的表现需实机确认。
# 战技提前预览与砥石刀掉率 · 2026-10-26

武器奖励卡片提前显示抽到的战技名称，详情页显示对应说明；契约赠礼同样支持。战灰由旅程种子、幕、奖励节点、选项位置及武器编号共同确定，领取时使用相同结果，读档、切换卡片及打开详情不重抽。其他直接发放渠道继续逐件独立随机。

砥石刀仅有 10% 的机会进入一次奖励的候选类别（最终出现率还受其他类别竞争影响）；宝箱／事件的直接抽取概率从 10% 降至 2%。已拥有的砥石刀继续排除；基础砥石小刀仍在新开局赠送。旧版待领奖存档可迁移至新掉率规则。

# 每件武器独立随机战灰与开局砥石小刀 · 2026-10-26

奖励、宝箱、事件、契约赠礼和开局装备在发放时，为每件武器独立抽取一枚本体或 DLC 战灰（共 116 种）。取消战灰的武器类型限制，专用武器、弓弩、施法工具、盾与 DLC 武器类型也纳入；箭矢、弩箭和空手不参与。同名同品质装备可以获得不同战灰，也可能随机重复。战灰写入原生装备实例，读档不重抽；强化保留已装战灰，手动换战灰不会被覆盖。跨类型组合可能无法正常释放或缺少对应动作，目前只保证参数限制已放开，未逐组合实机验证。

商店每次准备货单时，为每个单件武器槽独立抽取战灰，购买后由游戏保存到该武器实例；商店刷新强化等级不会重抽。武器奖励预览改为“获得时独立随机”，实际结果在领取后的原生装备详情查看。旧武器不追溯重抽，原有质变限制保留，避免专用武器进入不存在的质变参数行。

新开局额外赠送基础砥石小刀；其他五把质变砥石刀仍由奖励池获取。构建时先生成装备及默认战技，再执行 `unrestricted-ashes-patch`，它同时生成随机池、武器行清单及商店所需的 37 行自定义武器参数。

# 装备词条池重做 · 2026-10-26

原来的 12 种装备词条里有 5 种是属性点（力气、灵巧、智力、信仰、感应 +1～+4），第二版词条装备中超过一半至少带一条，而本模组没有能力值门槛，属性点几乎没用。现把这 5 种原地换成新效果，并把词条池扩到 21 种，所有词条装备按新池重新抽取：

| 词条 | 普通 / 稀有 / 史诗 / 传说 |
|---|---|
| 最大生命、最大专注、最大耐力、耐力恢复、各类攻击伤害、法术专注消耗、物理承伤 | 不变 |
| 战技伤害 | +6 / 8 / 10 / 12% |
| 致命一击伤害 | +8 / 11 / 14 / 17% |
| 受到的削韧 | -5 / 7 / 9 / 11% |
| 卢恩获取 | +5 / 8 / 11 / 14% |
| 元素承伤（魔力、火、雷、圣） | -2 / 3 / 4 / 5% |
| 蓄力重攻击伤害 | +6 / 8 / 10 / 12% |
| 跳跃攻击伤害 | +6 / 8 / 10 / 12% |
| 防御反击伤害 | +8 / 10 / 12 / 14% |
| 弓弩伤害 | +5 / 7 / 9 / 11% |
| 魔法伤害 | +4 / 6 / 8 / 10% |
| 祷告伤害 | +4 / 6 / 8 / 10% |
| 防御时精力消耗 | -8 / 11 / 14 / 17% |
| 动作精力消耗 | -3 / 4 / 5 / 6% |
| 圣杯瓶恢复量（红、蓝） | +4 / 6 / 8 / 10% |

只对某类攻击生效的词条复制原版护符行（亚历山大的碎片、短剑护符、斧护符、钩爪护符、曲剑护符、硬箭护符、魔法师块护符、群聚信徒的立誓布、大盾护符），保留其攻击类型过滤。词条数量、品质、名称与装备编号都不变，词条按与完整重建相同的种子在 21 种中抽取，各种词条出现次数大致相同。

由 scene-builder 的 `affix-pool-patch` 模式在 regulation 中改写词条效果行（9850070–9850203）与 20232 个词条变体（54516 行，含 DLC 装备）的常驻效果槽，校验其余参数逐字节不变，可重复运行；同时更新奖励详情（affix-details.tsv、affix-v2-details.tsv）与审计表，并生成 `affix-effect-remap.tsv`（16134 条「旧词条行 → 新词条行」）。完整重建（affix-patch、advanced-affix-patch）使用同一份词条定义，结果一致。

已经获得的词条装备也会变成新词条（存档只记录装备编号）。游戏内背包说明需在 Windows 上重新运行 `text-update`，按对照表改写武器与防具说明末尾的词条行；未更新前背包里仍显示旧的属性点文字，实际效果已是新词条。`affix-text-test` 会检查对照表与奖励详情一致、详情中不再有属性点词条。

# 余烬 · 2026-10-26

新旅程的战斗奖励里会出现「余烬」：没有代价的机制增益，选过的整局生效、不会重复出现。普通战有 1/4 的概率把最后一个奖励换成余烬，精英战必定有一张（替换最后一个奖励）；Boss 与宝箱不出余烬。若立了「吝啬的赐福」，先砍成二选一，再替换剩下的最后一张。共 12 张：

| 余烬 | 效果 |
|---|---|
| 无声处刑 | 致命一击后 5 秒内精力消耗 -50% |
| 鲜血君王的赐福 | 每次命中积累 12 点出血 |
| 永冻吐息 | 每次命中积累 12 点冻伤 |
| 死诞之焰 | 敌人倒下时，对 4 米内其他敌人造成其最大生命 8% 的伤害（对 Boss 最多 1%） |
| 米凯拉之刃 | 造成伤害的 2% 转为生命 |
| 荷莱·露的再起 | 每场战斗一次：生命低于 10% 时回复到 30% |
| 古龙之心 | 精力耗尽时回复 50%，冷却 30 秒 |
| 以血还血 | 受伤后 3 秒内下一次命中伤害 +30% |
| 癫火狂热 | 每次命中攻击 +2%，最多 +16%，受伤时清零 |
| 圣杯余响 | 喝圣杯瓶后 20 秒内，造成的伤害提高 15%、受到的伤害降低 15%（再喝一口重新计时） |
| 噬神之蛇的饱食 | 敌人倒下时补回 1 次红圣杯瓶，每场战斗最多 1 次 |
| 荆棘之躯 | 受到伤害的 40% 反弹给最近的敌人（对 Boss 每次最多 1%） |

运行时数值集中在核心 `embers` 模块，参数类数值在 scene-builder 的 `EmberAssets.cs`。参数效果为 SpEffect 9670000–9670040，由 `ember-patch` 模式加入：无声处刑复制原版染红凶刀的三段触发（常驻 → 致命一击时触发 → 生效），出血与冻伤积累为施加给敌人的一次性效果，以血还血与癫火狂热为玩家增伤，另有一个命中闪光特效。其余效果由 DLL 在战斗中判断：敌人生命下降超过其最大生命的 0.3% 记为一次命中（同一敌人 0.3 秒内只算一次，持续伤害不算），生命归零记为倒下，玩家生命下降记为受伤。余烬造成的伤害最多把敌人打到 1 点生命，不直接击杀。

奖励卡借用原版护符的图标。余烬记录在旅程存档的 `embers` 字段；没有 `ember_rewards` 标记的旧存档不出余烬，待领取的奖励页不变。联机时命中判断会算上队友的攻击；出血、冻伤、死诞之焰、荆棘之躯只由房主计算，客机持有时不生效。无声处刑的触发方式、对调试生成敌人施加异常积累、各项数值手感都需要实机确认。

# 幕间誓约重做 · 2026-10-26

旧誓约每幕只能二选一、进入下一幕即作废，增益只对一类攻击加 20%–30%，附送的装备只有普通、稀有档，后期几乎感觉不到。新旅程改为：

- 誓约整局保留。每幕三选一：两份未立过的新誓约，加一张「深化」卡（已有誓约未满级时出现，优先提供等级最高的那份）。到第三幕可以同时持有三份誓约，也可以把一份升到 III。
- 增益按等级提高，代价固定在 I 级、不随深化加重：
  - 蓄力、凌空、连击、坚盾、猎手、处刑：+35%／+55%／+80%
  - 秘法（魔法和祷告伤害）：+25%／+40%／+55%
  - 轻羽（轻负重时）：伤害 +20%／+30%／+40%，精力恢复 +5／+7／+10 点
  - 血契（生命低于 50%）：伤害 +35%／+55%／+75%
  - 苦修：胜利恢复最大生命 15%／20%／25%、最大专注 20%／25%／30%
- 连击之誓的代价改为受到伤害 +5%；坚盾之誓改为动作精力消耗 +10%（原版参数没有只针对翻滚的精力字段）。其余代价不变。
- 新立誓约的适配装备改为史诗档，强化等级仍按本局最高强化等级追赶；深化不送装备，改送圣杯滴露 ×1。存档先记录「已深化、未发放」，发放成功后才结束，背包满时每 2 秒重试。
- 誓约界面顶部列出已立的誓约与等级，深化卡带金色描边并标明升级前后的等级。

各等级的效果为 SpEffect 9600000+誓约序号×10+3…9 共 32 行，由 scene-builder 的 `oath-patch` 模式复制旧誓约的增益行（保留原版的攻击类型过滤）只改倍率，校验其余参数逐字节不变，可重复运行。旧效果行原样保留：没有 `rules` 字段的旧存档继续使用旧规则（每幕一份、下一幕作废、旧数值）。誓约为每名玩家各自选择，联机不需要同步。数值与各攻击类型的实际加成需实机确认。

# 苦难律法 · 2026-10-26

单人开局前可立下「苦难律法」：大赐福选择开始新局（或以种子开局输入种子后）进入律法界面，沿四条路线（敌人、我方、经济、规则）选择 27 个节点，同一路线须先选前一节点，效果逐级叠加；全部选满 420 分，评级门槛为 70 老练、140 艰难、210 噩梦、280 危机。什么都不选即为普通难度。律法码为 7 位字符，界面内可复制，Ctrl+V 粘贴；手柄方向键移动、A 选择、Y 清空、X 开始、B 返回。分数只用于评级与纪录，不发放额外奖励。

各节点的实际效果：
- 强敌 I／II／III：敌人强度 +1／+2／+4 档，生命 +10%／+21%／+45%，攻击 +6%／+13%／+28%。
- 词条蔓延 I：Boss 词条点数预算 +2；II：按最高的 6 点抽取（第三幕本就是 6 点，组合表上限不变，血条名称全部可用）；精英词条：精英战的敌人按本幕 Boss 预算获得词条，额外卢恩为 Boss 的三分之一。
- 坚不可摧 I／II：敌人受到的削韧 -30%／累计 -44%。
- 节制 I／II／III：红瓶上限 -1；蓝瓶也 -1；红蓝再各 -1（合计 -1／-2／-4），圣杯容量奖励照常叠加。
- 脆弱 I／II／III：受到的伤害 +10%／+20%／+35%。
- 孤狼：战斗中不注册骨灰召唤，奖励与商店不再出现骨灰。
- 疲惫 I／II：精力恢复速度 -9／-18 点（绿龟护符为 +8，约 -20%／-40%）。
- 断念 I／II：魔法、祷告与战技的专注消耗 +25%／+50%。
- 贫瘠 I／II：击杀卢恩、战斗与宝箱奖励中的卢恩、Boss 词条额外卢恩 -25%／-50%；事件与试炼的固定卢恩不变，与文字说明一致。
- 奸商 I／II：商店价格 +30%／+60%，在囚犯折扣之后计算。
- 吝啬的赐福：战斗后的奖励三选一改为二选一（宝箱不受影响）。
- 限时 I／II：每场战斗 3／2 分钟，屏幕上方显示倒计时，超时后每秒失去 2% 最大生命，直到战斗结束。
- 嫉妒的世界：喝圣杯瓶时，场上所有敌人回复 10% 最大生命。

律法保存在旅程存档的 `law` 字段，开局后不能更改；未立律法的存档格式不变，旧旅程不受影响。规则与数值位于核心 `law` 模块并有自动测试。敌人与玩家效果为 SpEffect 9660001–9660050，由 scene-builder 的 `law-patch` 模式加入 regulation，校验其余参数逐字节不变，可重复运行；敌人侧沿用每层递增效果的模板，玩家侧沿用幕间誓约的模板。敌人效果在生成时施加一次，嫉妒的世界与限时由运行时处理。旅程结算页显示律法分数、评级与律法码；登顶时按职业记录最高分（存档目录的 law-best 文件），律法界面右上角显示当前职业的最高纪录。

联机暂不支持：组队时大赐福直接开局，不显示律法界面；已立律法的旅程不能进入联机握手。数值与各项效果（尤其是精力恢复、卢恩倍率与超时失血的参数表现）需实机确认。
# 随机战灰与稀有度文字颜色 · 2026-10-26

3,120 个原生允许更换战灰的词条武器变体，从本体及 DLC 的兼容战灰中获得固定随机默认战技。按原生武器类型与特殊战灰限制筛选，不改动专用武器的战技；随机结果由装备编号确定，同一变体的各质变版本一致，读档与重复生成不会重抽。铁匠仍可免费手动替换战灰，已手动装上的战灰不被覆盖。`random-ashes.tsv` 记录对应战灰与战技，奖励详情显示实际默认战技说明。

装备名称与词条按普通灰白、稀有蓝、史诗紫、传说金着色；原生背包／商店文本使用游戏颜色标签，奖励卡与详情页使用同一色表。数据目录保持纯文字，避免界面显示标签。使用 scene-builder 的 `equipment-style-patch` 在独立暂存目录生成，`dlc-pool-verify` 检查战灰兼容性；重新生成装备参数后应再执行此步骤。

# 砥石刀与免费质变 · 2026-10-26

奖励池加入砥石小刀、铁制／灼热／神圣／辉石／漆黑砥石刀，战斗奖励、宝箱及随机事件均可获得。已领取的小刀会从后续候选中排除。铁匠新增「免费更换战灰／质变」，不消耗卢恩或营地强化凭证，强化机会用完后仍可使用。使用原生战灰界面，质变选项依照持有砥石刀、战灰与武器兼容性解锁，专用武器保留原生限制。

# 武器强化与获得等级 · 2026-10-26

强化目标为当前背包（含已装备武器）的最高等效等级，再加一次强化：普通 +3、失色 +1，分别封顶 +25／+10。普通与失色按满级比例换算，向下取整；例如最高为失色 +6，新获得的普通武器为 +15，强化普通武器则到 +18。奖励、宝箱、事件、契约赠礼与商店武器直接追平当前背包最高等效等级，不额外加一次强化；仓库和历史最高纪录不参与。保留武器的词条、质变和战灰，不能强化的装备与箭矢不变。

# DLC 奖励与商店池 · 2026-10-26

拥有《黄金树幽影》后可使用本版扩展池：新增 106 件武器、145 件防具、39 件护符、12 种魔法、28 种祷告、20 种骨灰及 8 种露滴；商店增加 126 条武器／战灰候选与 11 条配套候选，61 件 DLC 史诗武器进入精英奖励池。DLC 装备追加第一、二版随机词条，共新增 4,172 个变体，保留既有装备编号。敌人与 Boss 池不变。商店停售抗性肝脏干、黄金与白银鸟爪，旧货单保留售罄位置，不重置其他库存。

目录与说明导出会合并本体、DLC 的 FMG 表；增量装备生成使用 `affix-append`、`advanced-affix-append`，完整性检查使用 `dlc-pool-verify`。生成时使用独立暂存目录，完整更新 DLL 与 scene-assets 后生效。

# 实验：敌人轮流进攻 · 2026-10-26

原版敌人 AI（NpcThinkParam）的 `TeamAttackEffectivity`「团队攻击影响力」（0–100）决定团队内同时进攻的人数，数值越大同时进攻的人越少。爬塔弱怪与精英使用的 64 行 AI 原值从 0 到 100 不等，现由 scene-builder 的 `team-attack-patch` 模式统一设为 100，原值记录在 `scene-assets/team-attack-build.json` 以便还原。Boss 使用的 AI 不改，组合 Boss 保持原版设计；与 Boss 共用 AI 的 31 种精英（如失乡骑士、凯丹佣兵）因此未调整。该字段对调试生成器刷出的敌人是否生效尚未确认，需实机观察两只敌人同时在场时是否轮流出手；若无效再改用运行时方案。

# 刷怪方式 · 2026-10-26

单人战斗此前一律「前一只死亡后才生成下一只」，组合 Boss（如双人 Boss）也被拆成逐个出场，普通战的刷怪数量几乎不增加压力。现改为：Boss 战（含组合 Boss 及抽到 Boss 组合的精英战）全部同时出场；普通战先出弱怪，弱怪全部击败后再出强怪；精英战的精英与随从一起出；普通战与精英战同时在场最多 2 只，有敌人死亡后由下一只补位。联机仍全部同时出场。规则位于核心 `encounter::may_spawn` 并有自动测试；原生调试生成器仍逐个提交生成请求，同一批敌人会在极短时间内相继出现。单人难度会因此上升，需结合强度档位实机调整。

# 敌人强度重做 · 2026-10-26

此前搬运的敌人强度取决于其原产地：怪物池敌人沿用模板行，不带区域加成，三幕强度相同；Boss 保留原产地的区域加成，同一幕内从 1 档到 19 档不等，第一幕的大树守卫生命约为凯丹佣兵的 3.7 倍、攻击约 2.5 倍。README 先前记载的「每层生命 +7%」在代码中并未实现。

现由 scene-builder 的 `tower-scaling-patch` 模式统一处理 381 行爬塔敌人参数：去掉原版区域强度效果（7000–7280），按 `scene-assets/tower-scaling.txt` 的「幕 × 弱怪／精英／Boss」档位换成原版第 N 档效果（7000+N×10），不新造数值，保留敌人之间的原版相对强弱。初版档位与三幕竞技场对应：第一幕 1／2／3（宁姆格福、啜泣半岛、史东薇尔），第二幕 5／6／7（安瑟尔河、利耶尼亚、盖利德），第三幕 9／10／11（王城外围、王城、诺克史黛拉）。档位写入参数，由游戏原生生效，联机预放置的敌人同样适用；该参数为全局生效，进行中的旧旅程也会使用新档位。

新旅程另按本幕进度递增：首层 0 档、Boss 层 11 档，每档生命 +3%、攻击 +1.5%（SpEffect 9640001–9640011），敌人生成时施加一次，联机由房主施加；旧旅程不递增。每次运行补丁会生成 `reference/tower-scaling-report.tsv`，列出每个敌人的基础生命、新旧档位、首层与末层的实际生命及攻击倍率，调整平衡只需修改档位表后重新运行。补丁可重复运行，输出逐字节一致；数值手感需实机确认。

# 种子开局界面 · 2026-10-26

「通过种子开始游戏」改为与旅程结算页一致的全屏界面：教堂背景、按分辨率缩放的居中标题、金框种子显示区与贴图数字键盘（1–0、退格、清空），底部为「开始旅程」「取消」。可直接用键盘数字键与小键盘输入，Backspace 退格、Delete 清空、Ctrl+V 粘贴（自动过滤非数字），Enter 开始、Esc 取消；手柄用方向键选择按键，A 按下、Y 退格、X 开始、B 取消。错误以红字显示，打开后 0.35 秒内忽略按键，避免从对话框带入的确认键误输入。已用 1280×720、1920×1080、3440×1440 布局预览检查，实际按键与手柄需实机确认。

# 开源与移除 Ruby 法术 · 2026-10-26

项目以 GPL-3.0-or-later 开源，附加条款见 ADDITIONAL-TERMS.md。RNG Lands - Ruby 的原作者未授予再分发许可，公开版移除了其全部内容：regulation 中的 854 行参数（魔法、弹丸、攻击、特效、视觉特效、行为与道具 7 张表）由 scene-builder 的 `retired-spell-strip` 模式按 `scene-assets/retired-spell-rows.txt` 剔除，并校验其余参数逐行不变；奖励目录、详情、稀有度、译文与原包数据文件及生成器均已删除；文本包中的法术名称、简介与说明由 `text-update` 模式一并删除（需在 Windows 上运行）。`retired-spell-rows.txt` 只保存表名与编号。

新旅程不再出现这些法术。启用过 Ruby 的旧旅程读取时自动关闭该规则：待领取奖励按新奖励池重新生成，已领取记录照常保留，含这些法术的商店货单重新生成。背包中已有的这类法术失去参数，游戏如何处理未经实机确认，建议更新前不要持有，或开始新存档。

# 小怪血条 · 2026-10-26

普通战、精英战中的敌人也显示原生 Boss 血条。原生界面最多 3 条，按「主要 Boss → Boss 组件／精英版 Boss → 精英 → 弱怪」优先，同级按生成顺序；有敌人死亡后由下一只补位。联机客机按同样规则显示。Boss 与精英版 Boss 沿用 NpcName 9600000 起的 Boss 名称；怪物池 101 种敌人使用新增的 NpcName 9610000–9610100，按 enemy-pools.txt 行序去重编号，由 scene-builder 的 `text-update` 模式与武器文本修复一并写入 item_dlc02 文本包（需在 Windows 上运行）。未更新文本包时小怪血条的名称会缺失（具体显示为空白还是占位符需实机确认）。需实机确认多条血条的显示与名称。

带词条的 Boss 战，主要 Boss 血条显示「词条·词条 Boss 名」。111 种合法词条组合（scene-assets/boss-affix-combos.txt，由核心规则生成并有测试校验）与 123 个主要 Boss 预生成为 NpcName 9700000 + 组合序号 × 200 + Boss 序号，同样由 `text-update` 写入；该模式同时在 regulation 中加入 SpEffect 9620099 作为标记，DLL 检测到标记才切换为带词条的名称，未更新时继续显示原名。`text-update` 输出的 regulation.bin 与文本包需一起放回 scene-assets。

# 第二版武器补正修复 · 2026-10-26

修复第二版词条武器属性加成为负、实际攻击力归零的问题：31 条补正组合表 9860001–9860031 生成时未继承原版默认值，补正率覆盖值为 0（原版 -1，不覆盖）、属性影响率为 0%（原版 100%），装备面板显示为「基础值 – 基础值」，命中伤害为 0。现按原版补正表 10000 恢复这两组数值，仅保留各组合的补正开关；由 scene-builder 的 `scaling-correction-fix` 模式修正 regulation 并校验其余参数逐字节不变，生成器同步改为从原版行复制。物品编号不变，已获得的武器更新后即恢复正常伤害。需实机确认面板数值与命中伤害。

# 补正组合汉化与武器说明排版 · 2026-10-26

第二版词条武器的名称与说明中，补正组合由 STR／DEX／INT／FAI／ARC 改为游戏内用语力气／灵巧／智力／信仰／感应，五项齐全显示为「全属性」，例如「史诗·力气/智力·众使者的扇形笛子」。奖励界面使用的 affix-v2-catalog.txt 与 affix-v2-details.tsv 已更新；游戏内文本需在 Windows 上运行 scene-builder 的 `text-update` 模式重写 item_dlc02 文本包：汉化第二版武器名称、简介与说明中的补正组合，并把第一、二版词条武器的游戏内说明压缩到原版上限 7 行，避免与下方战技说明重叠。词条信息完整保留，背景文字按段落截取（4500 件中 3780 件需要截取），奖励界面的详情页仍显示完整背景。该模式校验其他文本逐字不变、名称与目录一致；`affix-text-test` 模式可在不读取游戏文件的情况下检查全部说明的截取结果。物品参数与编号不变，旧旅程已获得的武器同样显示新名称。

# 关卡 BGM 轮换 · 2026-10-26

九张爬塔地图接入100组原生音乐映射，包含本体与 DLC 的阶段变奏：37组探索、6组休息／商店、29组普通战斗、28组精英／Boss。大赐福使用原生圆桌音乐；普通关卡、补给房、精英与 Boss 按类型和旅程种子轮换，跑酷、战车、下落挑战与事件守卫使用战斗音乐。同一关读档、重试及联机队员的选曲保持一致，不受个人奖励种子影响；曲池使用遍历顺序，完整周期后才重复，实际关卡会按幕、层数和事件波次选择位置。

死亡、传送和离场时关闭当前音乐，切歌间隔350毫秒。音乐音量遵循游戏设置；旧旅程也可使用，无需新开存档。新增本地播放事件95050000–95050099，选择标记45020400–45020499；原关卡事件与参数保持不变。合并最新清理版后，211项核心测试、226项原生模块测试及9张地图的音乐事件检查通过，全部曲目的实际听感仍待游戏内验证。更新运行目录时须先退出游戏。

# 大赐福 NPC 地图补齐 · 2026-10-26

补回 `scene-assets/map/mapstudio/m11_10_00_00.msb.dcx`，其中包含旅程接引和职业选择两个地图原生 NPC。此前源码资源遗漏该地图，游戏可启动但大厅 NPC 不会加载。构建与启动前现在检查该文件，新增真实启动预检回归：缺少这张地图必须失败，补齐后通过。更新后需重新加载游戏场景；NPC 是否实际出现仍以游戏内验证为准。

# Boss 词条 · 2026-10-26

新开旅程的三幕 Boss 战带随机词条，由本局种子与节点决定，重试不变，联机全队相同。每幕点数预算为 2／4／6，最多 3 条；防御类（铁壁、黄金律法）与续航类（再生、涅槃）各限一条。地图悬停 Boss 节点可查看词条、效果与额外卢恩，战斗中屏幕上方显示词条名（F10 隐藏界面时不显示），原生血条名称不变。

| 词条 | 点数 | 效果 |
| --- | --- | --- |
| 坚毅的 | 1 | 受到的削韧减半 |
| 铁壁的 | 2 | 受到的伤害 -25% |
| 狂暴的 | 1 | 攻击 +25%，受到的伤害 +10% |
| 再生的 | 2 | 每秒回复 0.3% 最大生命 |
| 腐败的 | 1 | 身边 5 米内每秒积累 20 点腐败 |
| 嫉妒的 | 2 | 玩家喝圣杯瓶后攻击 +30%，持续 10 秒 |
| 傲慢的 | 1 | 8 秒未受伤时攻击 +20%，受伤后清除 |
| 黄金律法的 | 2 | 每 20 秒获得 5 秒护盾，受到的伤害 -70% |
| 涅槃的 | 3 | 生命首次降到 10% 以下时回复至 40%，仅一次 |

每点词条使 Boss 胜利额外获得该幕基础 Boss 卢恩的 15%（第一幕 1350、第二幕 2700、第三幕 4500 每点），战斗胜利时直接计入。效果参数为 SpEffect 9620000–9620095，由 scene-builder 的 `boss-affix-patch` 模式加入；特效沿用原版坚忍、盾牌硬化、火焰赐我力量、赐福之恩与黄金誓言。联机时仅房主对 Boss 施加效果，腐败按各自角色与 Boss 的距离判定。Steam 协议升级为 32、TCP 协议升级为 17，队伍需更新同版补丁。旧旅程不启用 Boss 词条。

规则、预算、互斥、旧存档兼容与联机一致性已有自动测试，参数行已回读校验；原版特效在各 Boss 模型上的显示位置、敌人身上的数值效果、涅槃回血与腐败积累均需实机验证。

# 审查修复 · 2026-10-26

装备词条旅程中，已领取的变体会同时排除对应基础物品，Boss 传说奖励不再重复给已拿过的武器；法杖／圣印补位武器改用节点与槽位独立种子。旧版待领取奖励页面仍可读取并迁移到新规则。

商店货单在进店时写入旅程存档，续玩不会因已购买的法杖、结晶露滴或访问计数变化而换货；旧存档首次续玩时按原规则生成并保存。修正 regulation 中 ShopLineupParam 行顺序（箭矢与苔药行此前排在末尾，原生二分查找可能找不到），由新增的 `shop-order-patch` 模式完成并校验其余参数逐字节不变。

联机领奖：只有真正开始改动游戏后才写入领奖记录，已拥有物品、星流不可用等前置失败不再永久锁住联机；奖励已发放但存档写入失败时保留内存结果并稍后重存，避免重试重复发放。单个队员的异常消息只被忽略并记录，不再中止整队；画布只在变化时发送，发送失败下次重试；TCP 通道合并重复上报、扩大队列，未认证连接 2 秒超时，客机连接失败重试 3 次。客机重启后画图请求编号接续房主确认值。

标题画面按 Home 不再在下次读档时结算旅程；结算失败可再次按 Home 重试。存档读取失败后每 5 秒重试一次，不再每帧读盘。会话仅在内容变化时写入，专注值单独按变化保存。圣杯瓶同步在状态未变时每秒校正一次，骨灰清理每 0.5 秒检查一次，重复错误日志 30 秒内只记一次；换幕泪滴幼体未到账时每 2 秒重试且不阻塞其他流程。

奖励图标改为首次显示时按需加载（每帧最多 6 个），首帧不再读取约 1300 个图标；hudhook 扩容描述符堆时保留旧堆，避免仍在使用的帧访问已释放资源。结算、试炼奖励与队伍提示改为排队显示，不再互相覆盖；结算页加入 0.35 秒防误触。粪金龟在时间结束的同一帧仍会计入击杀。营地强化武器后移除原武器及其战灰副本。地图节点位置每帧只计算一次，未连接手柄的槽位 2 秒内不再轮询。

构建：完整重建须显式指定 `full-build`，未知模式直接退出；去除重复的 9500085 文本；箭矢与抗性商店保存前排序；`game-version-rebase` 允许后续生成器的已知改动；打包与启动器从 preview.me3 读取 DLL 名称，并始终使用当前目录的 DLL 与资源；Build.ps1 复制前清空旧 scene-assets。移除个人路径，party-config 与 GamePath.txt 加入 .gitignore。

战斗节点仍按幕使用宁姆格福、盖利德、王城三处竞技场，与 v89 记录的战场迁移不同，维持现状。

以上为静态审查与自动测试结果：核心 206 项测试通过，原生 DLL 在 Linux 上完成 Windows 目标类型检查，未在 Windows 构建或实机运行。强化移除原武器、图标按需加载、联机重试与 Boss 词条均需实机验证。

# 四类型防具与随机补正武器 · 2026-10-26

新旅程采用第二版词条规则。防具新增「物理／魔法／锈蚀／艾尔登」四类型，与白、蓝、紫、金稀有度独立组合；物理型专注物理防护、魔法型专注元素防护、锈蚀型较轻且防护较低、艾尔登型兼顾两类防护。375 件武器各新增 8 个补正／伤害版本，583 件防具各新增 16 个类型／稀有度版本，共新增 12328 个版本。

武器可出现 STR／FAI、INT／ARC、全属性等补正组合；新增计算表使所选能力值实际参与伤害计算。未质变武器可生成魔力、火焰、雷电、神圣或混合伤害；施法武器保留必要的智力／信仰补正。高数值版本标 ★，极高数值版本标 ★★ 并额外提高基础伤害；与稀有度独立。保留原战技，质变后伤害构成以装备面板为准。

上一版 3832 个词条版本及已有物品参数、文本保持不变；旧旅程继续原规则，新开旅程才启用四类型和新版武器。战后奖励、宝箱、事件、商店均共用新规则。随机战技及 RNG Lands 的完整触发型词条库尚未移植。本次不包含游戏内实测。

# 武器与防具随机词条 · 2026-10-26

新开旅程启用随机词条装备：375 件武器与 583 件防具各有普通、稀有、史诗、传说四个独立版本，共 3832 个版本。武器随机调整基础伤害、原有属性补正与重量；防具随机调整减伤与重量。普通／稀有最多 1 条、史诗最多 2 条、传说最多 3 条附加词条；保留固有效果，空特效槽位不足时减少附加条数。词条包括生命、专注、耐力、耐力恢复、攻击、施法消耗、物理减伤及五项能力值。

战后奖励、商店、实体宝箱、事件和试炼武器奖励接入；界面显示词条与对应稀有度。每个装备版本的词条固定，由旅程种子决定获得版本，重进不重抽；原生稀有度作为下限。原战技、质变、强化路线、营地凭证及无能力值门槛规则保留。初始职业装备与誓约赠送装备继续使用原物品。

旧旅程继续原规则，待领取奖励保持可读；完全退出游戏，从原启动器重进后新开旅程启用。联机队伍需使用同版 DLL 和参数。已通过参数往返、引用、原记录保留及自动回归检查；装备实效、强化／质变操作与联机表现仍需实机验证。

# 黄金树爬塔 · v89 粪金龟事件

新增问号房事件：NPC 处每次支付 1000 卢恩，等待 3 秒后三只粪金龟现身，捕捉时间 3 秒。每击败一只获得一件随机物品，结束后发放；每个事件最多玩 3 次，次数随本局进度保存。准备失败不收费。当前仅更新测试目录，不生成整合包；粪金龟加载、逃跑和击杀表现待实机验证。

三幕战斗分别进入史东薇尔露天庭院、诺克史黛拉地下殿堂、王城黄金树前战场；服务节点保留原房间。同步迁移敌人中心、传送门、引导者与骨灰召唤点，停用场地原生敌人和 Boss 流程。使用原版地形，坐标及事件已静态校验，仍需实测落地、复杂地形上的敌人移动与召唤。

普通怪 62 种，独立强怪 45 种，首领战 105 组。第一幕 28 / 19 / 44，第二幕 18 / 13 / 43，第三幕 16 / 13 / 18，依次为普通怪、独立强怪、首领战。名单按本局种子打乱，重试保持一致。新增 22 组为原版强敌首领战，Boss 版本生命为原版基础值的 3 倍，精英版本保留基础值；再叠加既有楼层成长。

已通过参数、原生事件与自动测试；新增敌人仍待逐个实战验证。

圣杯滴露与洗点弹窗恢复左侧取消、右侧确定；仅右侧确定会执行。

分离 Boss 血条与传送门交互标志，修复战后传送门交互无法领取奖励。

地图右侧新增「选路 / 划线 / 擦除」：选路模式左键拖动地图；划线模式按住左键绘制，松开同步；擦除模式按住左键移除碰到的整条笔迹。所有模式均支持滚轮翻页。房主、客机均可绘制与擦除，Steam 与手动 TCP 联机共用房主确认后的地图标记；换幕、换角色或开始新旅程清空，不写入存档。队伍所有人需更新同版补丁（Steam 协议 30 / TCP 协议 15）。该功能已写入原生代码，后续整合包构建会自动带上。

按本体 Boss 表加入 83 种 Boss／组合战、118 个组件；排除特殊机制与专属大型场地的 49 项，详见 reference/Boss池收录清单.md。精英节点也可抽取本幕 Boss 组合，Boss 关显示原生血条。尚需游戏内逐个验证。

圣杯滴露和洗点确认弹窗仅右侧确定继续执行；左侧取消与关闭均不消耗材料。

战斗与召唤结束后清理数量为 0 的骨灰及快捷栏残留，保留仍有数量的骨灰。

奖励卡片强化选中边框并压暗未选项，增加正文留白，移开装饰区文字；卡面优先显示原生效果、战技及用途，详情保留完整描述。移除领奖界面的旅程状态提示。

移除选项中的括号说明，保留选项名称；效果与消耗不变。

地图悬停首领图标可查看本幕实际 Boss 名称，未到达时也可预览。

祭坛取消免费赠礼，改为献出当前生命 30%、挑战守卫、支付 800 卢恩三选一，每处仅一次。献血不会召怪，挑战不会额外扣血；卢恩不足时不消耗机会。

新幕路线包含 16 个节点（含最终 Boss），普通层横向 4–5 个选择，分叉汇合且不交叉。移除左侧信息、操作教学和未解锁提示；铺设暗色背景，隐藏滚动条但保留滚轮浏览，右侧保留图例和返回按钮。旧存档当前幕保持原路线，下一幕使用新地图。怪物强度按整幕进度折算，保留原有四阶段。

去掉三选一顶部品牌、标题和副标题，保留卡片及操作按钮。

普通（0）灰白、稀有（1）蓝、史诗（2）紫、传说（3+）金；仅传说保留呼吸光效。新增生成的蓝色贴图，掉落率和属性不变。

三选一按原生品质使用银灰／紫色／金色生成贴图，传说卡面每 3.6 秒柔和呼吸发光；文字不闪烁，保留悬停、选中和详情交互。

场景修复：非战斗节点传送门特效跟随可交互条件亮起／熄灭，战斗胜利提示独立触发。更新三张竞技场事件文件后需重启游戏。

商店魔法、祷告与武器按原生品质统一定价：0/1 档 3000、2 档 5000、3 档及以上 8000 卢恩；囚犯再享八折。其他商品价格不变。

详情页改为全屏双栏，保留原生物品数据与完整描述，返回后保留选择并防止误领取。仍为自定义界面，未调用原生菜单。

奖励三选一使用生成的暗金卡面贴图，沿用生成的教堂背景和按钮贴图。保留原生物品图标、描述、详情窗口和原有选择确认逻辑；悬停提亮、选中抬升，精简重复提示和材料说明，长名称自动缩放。卡面原图、RGBA 与提示词位于 scene-assets/reward-art。重启原启动器加载，无新整合包。

# v64 精英史诗奖励

精英第一项奖励改为合并池：136 件本体史诗武器与原传说武器／魔法／祷告按单件等概率抽取，不预设品质比例。保留职业法术筛选、已领取物品排除、护符效果与圣杯滴露选项。Boss 三件传说奖励不变。旧版待领取精英页面可迁移；史诗武器卡片显示对应品质。重启原启动器加载。

# v63 职业被动

流浪骑士初始圣杯滴露 ×1；剑士每场胜利恢复最大生命的 8%（向下取整，含事件守卫，不复活、不超过满血）；预言家七类异常耐受各 +50；囚犯商店全部商品八折；密使受到的魔力、火、雷、圣伤害乘 0.92；一贫如洗初始泪滴幼体 ×5。初始物品仅随初始职业重置发放，旧局读档不补发；重新开局或重选职业后获得。效果不占护符栏位，结束本局或更换职业清除旧效果。78 项原生模块测试通过，参数资源另行校验；游戏内效果待确认。原启动器重启加载，不打新整合包。

# v62 石剑钥匙与上锁宝箱

每间商店独立有 20% 概率出售石剑钥匙，5000 卢恩、限购 1 把，不占结晶露滴的出现机会。问号事件新增上锁宝箱，与原两种事件等概率出现：消耗 1 把石剑钥匙，等概率抽取紫色／传说武器、结晶露滴、圣杯滴露三类中的一件；已拥有的结晶露滴排除，露滴收齐后该类改抽武器。使用原生开箱交互，钥匙不足提示；领取记录避免重试重复扣钥匙。旧存档当前事件不变。已构建和自动验证，原生开箱需游戏内确认；重启原启动器加载，无新整合包。

# v61 誓约贴图界面

二选一誓约界面采用生成的暗金卡面、六种主题插画、教堂背景和按钮贴图。只保留名称、增益、代价与确认操作，移除卡片附注及底部说明。鼠标悬停提亮，选中卡片抬升；保留键盘、手柄导航与防误触确认。PNG 原图及完整生成提示词保存在 scene-assets/oath-art，RGBA 为无损运行格式，不使用程序生成纹理。71 项原生模块测试和 720p／1080p／超宽屏渲染检查通过；需重启原启动器加载，游戏内操作仍需实机确认。

# v60 Boss 传说奖励

三幕 Boss 战奖励均为三个随机传说物品，三选一领取。从本体 9 件传说武器与 7 种传说魔法／祷告中混合抽取，不限职业，同屏不重复，优先未领取物品；未领取池不足三项时用传说武器补足。旧版待领取 Boss 奖励会迁移到新池。沿用原生物品图标和描述，精英奖励保持不变。退出游戏后从原启动器重进加载。

# v59 灵药与结晶露滴

调试台新增「新骨灰测试」页：12 种骨灰可分别领取 +0／+10／+39，也可按等级一次领取全部；每次一份，可重复补充。附带双生灵唤铃、进入大树守卫测试战斗、返回大赐福按钮，并显示当前本机召唤物的名称、生命和距离。领取需要开启调试并开始旅程；实际组队、传送或领奖时不能领取，测试旅程不计正式成绩。

新增 12 种骨灰：大树守卫、持剑看门犬、法杖看门犬、剑盾熔炉骑士、长枪熔炉骑士、铃珠猎人、石肤黑王、鲜血贵族、守墓斗士、火焰主教、剑狮、神皮使徒。每份召唤一个单位，6 种史诗／6 种传说，支持 +0～+39、现有奖励和商店抽取、双骨灰与召唤师存活返还。独立友方参数不改敌方原件、不掉物品和卢恩，采用原生骨灰成长；图标暂时复用现有骨灰图标。自动参数和规则校验已接入，实际跟随、索敌、技能及跨机联机仍需实测。生成命令为 `SceneBuilder <游戏目录> <独立输出目录> <现有scene-assets目录> custom-spirit-patch`，输入需先包含原版骨灰 +39 参数，输出中的参数、文字和三张奖励表需一起同步。

骨灰强化上限现为 +39，与失色武器的上限一致。原生调灵仍消耗一颗强化石，把骨灰提升到“自身等级与本局骨灰等效等级的较大值 +1”，最高 +39；商店和战斗奖励跟随本局等级。84 类本体／DLC 骨灰均补齐 +11～+39 的物品、名称及召唤参数，按各自 +9→+10 的增量延续生命、攻击等成长，保持 +10 的召唤阵容；原有 +0～+10 参数不变。需要所有联机玩家同步更新 DLL 与物品、菜单和参数资源，尚需实机确认高等级召唤与原生调灵。

当前重做规则：新旅程赠送并调配一枚红结晶露滴（恢复半血）；灵药改为可累积消耗品，每次使用消耗一瓶，最多持有 999 瓶。每个商店房首次到达赠送一瓶；普通、精英和 Boss 战斗房胜利后有 25% 概率直接赠送一瓶，不占三选一奖励。领取记录按幕和节点保存，联机每人独立领取，同场掉落判定一致。小红帽只补红蓝瓶；休息和传送不会自动补充灵药。商店露滴出现率为 50%，基础价格 3000 卢恩（原 6000），已取得的露滴不重复出售；幕数和誓约价格修正仍适用。旧存档保留已有物品，初始露滴在新旅程发放。需要配套更新 DLL、regulation.bin 和营地菜单文字，所有联机玩家须更新。

新旅程的初始物资另含 5 个龟裂壶，在职业装备重置时发放，不会随读档重复赠送。每个新商店固定出售两种不同的随机投掷壶，每种限购 3 个，基础单价 350 卢恩；使用独立商品栏，不挤占露滴和骨灰。已保存的商店保留原货单与购买记录，下一家商店应用新规则。

以下为旧版记录：

开局自带空灵药瓶；旧存档缺瓶时补发，重新开局清空配方。服务 NPC 新增原生「调配灵药」。本体 32 枚结晶露滴加入低概率池：普通战斗奖励三选一及商店各有 5% 概率出现一枚，商店售价 6000 卢恩、限购一枚，已取得的露滴排除；精英专属奖励不变。露滴可重复调配使用，营地选择任一补瓶方案同时补满灵药；红蓝瓶已满但灵药空时也可补给，仍消耗一次营地服务。更新后需退出并从原启动器重进，未生成整合包；原生调配及喝药效果仍需实机验证。

# v58 原生抗性精英

宝箱资源修正：普通宝箱与事件三个宝箱转向入口，交互改用原版宝箱正面锚点和范围，提示统一为「打开宝箱」。保留掀盖动画与原有奖励规则。需要退出游戏后重新启动加载资源。

第一幕精英池加入巨蟹，第二幕加入铁少女人偶，第三幕加入石像鬼。保留原版抗性、部位及特效参数，沿用爬塔的生命成长、卢恩和无材料掉落规则；不新增抗性提示或进入确认页面。怪池配置编译进 DLL，更新后需完全退出游戏，再用原启动器进入。未生成新整合包，实际新增怪物战斗仍需实机验证。

# v57 精英奖励与圣杯滴露

精英战后固定三选一：一件未领取的本体传说武器／对应职业的传说魔法或祷告；一种未获得的基础护符赐福；圣杯滴露一枚。传说池包含本体 9 件传说武器与 7 种传说法术，护符赐福池含 16 种原生效果。赐福直接附着角色、不占栏位，持续本局并随旅程存档保存，结束或重新开始后移除；不发放实体护符，普通节点的实体护符仍保留。已集齐某类奖励时，该选项改为 5000 卢恩。

升级／换战灰 NPC 新增圣杯滴露兑换：每次只消耗一枚，同步提升红、蓝瓶恢复量一级，最高 +12；取消、无材料、达到上限时不消耗。不增加瓶数、不补充已用次数，不占篝火服务次数。使用原生确认框与物品替换命令。规则测试、67 项原生模块测试、参数校验和奖励界面绘制检查已通过；实际洗点、扣材料及恢复量仍需重启实机验证。只更新原启动目录，不生成整合包。

# v56 原生洗点

升级、换战灰与记忆法术的服务 NPC 新增「重新分配能力值」。使用原生洗点页面，确认完成后消耗一枚本体泪滴幼体；取消不消耗，不占营地服务次数。商店新增固定商品泪滴幼体，每枚 5000 卢恩，不限购，原有随机商品保留，共 23 件。第二、第三幕开始各赠送一枚；库存目标与领取幕数保存到旅程，重进不会重复发放。旧版第二、第三幕旅程载入时补当前幕的一枚。重启原启动器加载，无需新整合包；原生洗点交互仍需实机确认。

# v51 十个初始职业

职业选择新增剑士、勇者、盗贼、囚犯、密使和一贫如洗，支持全部十个原版职业。新角色识别、圆桌选择、存档继续与重置均接入原版初始属性、装备、法术及随身物品，统一额外赠送 10 点生命力。囚犯使用魔法奖励池与商店法杖保障，密使使用祷告奖励池与圣印保障；这两个职业同观星者、预言家分配 3 红 2 蓝，其余职业 4 红 1 蓝。重启后在圆桌职业 NPC 选择；切换职业会重置本局。

四个可选职业在初始职业属性基础上额外获得 10 点生命力（最高 99），生命上限由原版计算。作为开局赠送属性，不提高角色等级和首次加点费用。开始新局、切换职业、失败或通关重置均从职业原值重新计算，不重复叠加；正在继续的旧旅程不追补。重启原启动器后开始新局生效。

全部骨灰（包含强化等级）启用原生消耗品标记，保持零专注和零生命消耗，关闭休息补充及自动补货。由原版物品使用机制扣除，不叠加手动删除；成功召唤扣除与失败保留仍需实机验证。战后奖励的骨灰候选通过率降为 25%，宝箱和事件物品池的骨灰类别权重为 1、其他五类各 4（骨灰约 4.76%），商店改为 25% 概率出售一份，其余补一种不重复的食物。已有旧版待领取奖励保持可读。退出游戏后用原启动器重启加载。

问号节点传送至实体事件房间，本局种子决定两种事件之一。三重宝匣有三个独立可开箱子：每箱 30% 火药爆炸（原版火焰壶爆炸特效，扣最大生命 30%，可致死）、30% 召来守卫、40% 随机物品。贪欲祭坛通过守坛人的原生对话免费领取一件物品；之后可献出当前生命 30% 再得一件，但会召来精英守卫。守卫有 5 秒准备时间，随幕数与层数增强，击败前不可离开。其余时候可通过传送门离开，未开箱可以放弃。事件结果固定，开箱、赠礼及待击败守卫状态随旅程存档保存，读档不重抽。

已通过规则与原生模块自动测试；实际原生交互、特效和事件战斗需要进游戏验证。完全退出游戏后从原启动器进入，不生成新整合包。

普通、精英及 Boss 战斗节点在准备结束、正式开始战斗时，额外恢复最大专注值的 50%（整数向下取整），不超过上限。通过节点与生成前置校验后只执行一次，传送和倒计时不重复恢复。60 项模块测试通过；重启原启动器加载。

第一、二幕 Boss 奖励结算后（领取或放弃），生命、专注和红蓝圣杯瓶按原容量回满，装备、强化及卢恩保留。普通节点不触发恢复。三幕战斗依次进入宁姆格福、盖利德、王城竞技场，沿用中心刷怪与 5 秒准备，三处均配置战后传送门、BGM、场边服务与对应召唤点。自动测试通过；实际换幕传送及各场地骨灰使用仍需实机验证。完全退出游戏，重启原启动器加载；不生成新整合包。

补给 NPC 提供「2 红 1 蓝」或「1 红 2 蓝」，按各色容量上限补充，与强化、赐福共用一次营地服务；满瓶不消耗机会。保留职业原有红蓝容量分配。完全退出游戏后重启原启动器加载，无需新整合包。

大赐福仅保留开始／继续和职业选择 NPC，移除额外的加点、换战灰与记忆服务 NPC；其他节点的服务保持不变。商店全部武器（包括法杖、圣印）按原生 rarity 分档：0–1 为 3000、2 为 5000、3 及以上为 8000 卢恩，其他商品价格不变。已有旅程下一次布置商店时也使用新价，不重抽商品、不恢复已购买库存。57 项模块测试通过，重启原启动器加载，不生成整合包。

现场确认人偶士兵与圣树士兵骨灰有真实物品、有效装备索引，使用却未进入原生召唤请求函数。核对原生 TalkMan 更新发现，每帧先调用 4B6E80 清空召唤点，再更新对话；原 MOD 仅在 PostPhysics 补回，前置物品检查可能读到空召唤点。现在在原生清空之后同步刷新许可效果并用原生注册函数恢复召唤点，仅限本 MOD 已绑定的当前竞技场战斗、角色存活且未召唤时。保留原生使用判定和使用瞬间日志，死亡、结束、换地图后不恢复。56 项模块测试通过；实际召唤尚需重启实机确认。本次也确认尤拉已正确创建为 PlayerIns，血迹记录已由原生重置函数清空。

返回圆桌前调用已核对 1.17.1 指令的原生血迹数据重置函数，清除旧血迹位置、地图、卢恩及附属记录，涵盖失败、通关、新局和读档返回圆桌；不修改继续游戏时现有的卢恩。停止发送原先仅用于血迹扣除设置的事件请求。实际血迹消失仍需实机确认。

现场已确认真正的人偶士兵骨灰 225000 数量为 1、装备索引有效但召唤失败，因此 v41 的失效图标修复不能代替召唤修复。v42 增加原生使用函数前后的诊断日志，记录使用状态、召唤点、物品及原生返回结果，不改变其判定。需要完全退出游戏、原启动器重启后在战斗中再尝试召唤；此版不宣称骨灰已修好。55 项模块测试通过，不重新打整合包。

现场读取确认：尤拉 c0000 被创建为 EnemyIns，生成参数却使用人形角色初始化；现改用人形创建类型，罗德莉卡同步修正，修古等独立模型仍用原类型。当前角色随身包第二格显示骨灰 224000，但物品句柄为 FFFFFFFF、索引 -1，实际背包没有骨灰，仅有唤魂铃。职业重置此前只清除句柄与索引，遗漏显示编号；现同步清除快捷栏和随身包的失效显示，并兼容修复旧残留，不恢复已清空的上局物品。55 项模块测试通过。已拥有且有效装备的物品保持不变；重新取得并装备真实骨灰后的实际召唤、NPC 外观仍需实机确认。完全退出游戏后从原启动器重启，无需新建存档或下载整合包。

加点、换战灰和记忆法术的服务 NPC 在圆桌、营地、商店、宝箱与战斗场边统一使用职业选择 NPC 的尤拉外观。外观参数按服务职责选择，避免同为 c0000 的罗德莉卡和尤拉混用。补瓶 NPC 移至营地入口左前方，尤拉移至右前方；绑定服务角色时等待加载完成，并排除重复绑定，死亡或失效的绑定会触发恢复。日志显示旧补瓶角色已生成，实际不可见原因尚未完全确认；本版针对加载时序和可见位置处理，需重启后实机复核。53 项模块测试通过。

v38 现场日志确认召唤点注册返回 45020100，但原生使用判定还要求角色具有 stateInfo 373。原生 t000002000 在注册前施加 9530（持续 0.06 秒、stateInfo 373）与 84（持续 1.5 秒）；运行时原先遗漏这两步。v39 在有效战斗且本场未使用骨灰时按原生顺序刷新这两个效果，再注册召唤点，结束后停止刷新。保留独立单场召唤标记。模块及启动器检查通过；实际召唤须完全退出游戏后重启确认，不用新建存档。

问号事件改为全屏三卡选择，补充六种奇遇的剧情、代价、实际护符名称和结果反馈。第三项免费离开，鼠标选中后确认，支持键盘和手柄，入场有防误确认延迟。塔币界面与额外战后塔币发放已取消；事件和货币奖励直接结算角色卢恩，旧存档 gold 字段仅为兼容保留，运行时以角色真实余额覆盖，不兑换旧塔币。事件价格为 500–1200 卢恩，收益为 1200／2000 卢恩。

v37 实机仍无法召唤：实体绑定成功，召唤点编号仍为 0。v38 增加原生注册调用后的即时结果日志，用于区别注册失败和后续清除；骨灰问题尚未解决。完全退出游戏后使用原启动器加载 v38，无需新建存档，不生成整合包。

现场确认未召唤时旧标记 45020110 已被原生竞技场事件 45022220 设为开启，导致跳过召唤点注册。召唤碑参数与运行时统一改用独立标记 45020968，抵达战场并绑定召唤碑后仅初始化一次；后续保留原生单场召唤限制。新增召唤点、区域与使用状态变化日志。资源校验会拒绝旧的冲突标记。需完全退出游戏并用原启动器重启；实机召唤效果待确认，不另打整合包。

修复 v35 将普通战斗错误识别为服务房间、传送后不生成敌人的回归：场边 NPC 改用专用构造入口，战斗节点不再进入服务房间分支。切换角色／存档槽时清空上一角色的运行态，重新绑定新角色的大赐福流程，不再要求为了换角色重启启动器。保留各角色独立的旅程存档，不把旧角色的待处理动作应用到新角色。53 项模块测试通过，实际新角色传送和五秒后刷怪需实机确认。

铁匠改为大赐福修古的模型与参数，补瓶角色为罗德莉卡，商人保留咖列，升级角色为梅琳娜。圆桌旅程接引和职业选择分别使用恩雅与尤拉外观。梅琳娜出现在圆桌、营地、商店、宝箱和战斗场边，提供原版加点、免费更换战灰、免费记忆魔法／祷告；后二者已从铁匠菜单移除。战斗场边坐标为 (-16, 0.1, 10)，等待敌人全部绑定后生成，不计入击杀目标；服务角色无敌、禁用攻击和移动、关闭角色胶囊碰撞。52 项模块测试及原生 NPC／AI／人物初始化参数检查通过，模型姿态、场边位置和交互需实机验证。

v33 实测召唤碑编号仍为 0，区域未激活。v34 在战斗敌人绑定后，通过召唤碑实体调用原生 SetBuddySpawnPoint（与原生召唤碑脚本相同的事件 122），只在本场尚未召唤、玩家存活的战斗阶段执行，记录实体绑定与区域状态，便于实机检查。52 项模块测试通过；尚未确认游戏内实际召唤成功。

营地原生铁匠将选中武器升至背包最高等效等级，再普通 +3、失色 +1，仍消耗一张凭证，分别封顶 +25／+10。旧存档中的强化奖励与事件使用相同规则。原生铁匠预览与提交共用修改后的目标条目，保留游戏原生装备实例、质变和战灰处理。

竞技场召唤碑从依赖原生比赛状态的对话 2100 改用普通区域对话 2000，继续保留召魂铃、每战召唤标记与战后召回。清理圣杯瓶时同步装备栏的物品编号，消除背包已删除而装备界面仍显示的旧瓶子。51 项原生模块测试通过；骨灰召唤、强化预览与实际结果仍需退出游戏后实机验证。未生成整合包。

新路线普通随机楼层的篝火、商店、宝箱各占 10%，合计从约 43% 降至 30%；固定补给分支中的宝箱改为战斗，保留商店分支和 Boss 前的篝火。存档结构升级为 3，结构 1／2 的当前路线保持不变，新局与进入下一幕后采用新分布。

第一幕 Boss 由单一熔炉骑士扩为四选一：熔炉骑士、狮子混种、黑刀刺客、恶兆猎人。仍然每幕一场 Boss 战，同一局同一路径的重试保持一致，不保证连续新局绝不重复。第二、三幕 Boss 保持原配置。新增模型参数与 AI、路线分布和旧存档兼容有离线校验，新增 Boss 的动作及强度仍需实机测试。

开始新局、切换职业，以及失败或通关后恢复初始职业时，随身发放召魂铃。旧存档仍保留进入战斗前检查并补发缺失召魂铃的兼容逻辑。

战后三选一与宝箱共用 1295 件本体物品：375 件武器／盾牌／法杖／圣印记，583 件防具，115 件护符，57 种魔法，101 种祷告，64 种骨灰。物品经过原生参数、中文名称、描述与图标检查，剔除裸身占位条目。宝箱先等概率选类别再选物品，避免防具数量压倒其他类别；战后魔法和祷告仍按职业分配。护符作为原生装备领取，由玩家自行装备。

商店保持每次 22 件商品，扩大抽取池：348 件普通武器与盾牌、18 根法杖、9 个圣印记、91 种战灰、全部上述防具／法术／护符／骨灰，以及 10 种食品、20 种投壶、4 种飞刀暗器。法师和预言家仍保证两件对应施法武器，消耗品维持食品 5、投壶 3、飞刀 20 的库存。新增冻结的旧版目录，用于迁移待领奖存档。保留能力值无门槛、骨灰零消耗与营地单凭证规则。只更新现有启动目录，不生成整合包；大量新增装备的实机使用和平衡仍需测试。

修正原生强化材料筛选：按原生强化路线覆盖武器、盾牌、法杖、圣印记及质变，统一消耗一张营地强化凭证、零卢恩。武器、魔法、祷告取消能力值使用门槛，保留属性补正和法术本身消耗。清场三秒后激活传送门，同时播放原生“敌人已击败”横幅。

战后三选一和宝箱加入 12 种本体骨灰，商店新增一个随机骨灰栏，2000 卢恩、每间限购一份。骨灰全部强化档位不消耗专注值或生命值，战斗入口补发缺少的召魂铃；每场重置竞技场召唤标记，清场时遣返骨灰。旧版待领奖存档兼容迁移。参数和离线测试验证后更新现有启动目录；原生横幅与竞技场骨灰召唤仍需实机确认，不生成整合包。

针对实机强化列表为空：已读到武器与凭证存在，而原版强化资格判断读取的四个类别开关全为 0。营地打开武器强化菜单前显式启用四类，关闭时由原版菜单清理。保留原版武器选择、强化等级上限及单凭证消耗。接口受游戏版本及指令签名检查保护；47 项离线测试通过，列表显示和实际强化仍需重启后实机确认。只更新现有目录，不生成整合包。

v27 修正满瓶与空瓶同时残留：每种颜色保留当前状态的一项，喝空后保留原版补瓶所需的一个空瓶，补充后替换为满瓶；通过原生删除接口清理其他档位的残留，并同步合并快捷栏。数量为零的旧满瓶不再盖过有效条目。反复喝空与补充的离线回归通过，游戏内动画与快捷栏转换仍需实机复测。

每局扩展为三幕，每幕独立生成 12 层路线。第一、二幕 Boss 领奖或放弃奖励后进入下一幕，保留装备、属性、卢恩、护符、已领取物品记录与圣杯瓶余量；只有第三幕 Boss 后才通关返回圆桌。旧版未结束旅程按第一幕继续，旧版已通关旅程仍保持结束状态。地图显示当前幕数。

本体怪物池共 60 种，三个阶段不共用怪物模型。第一幕为 16 弱怪、13 精英、熔炉骑士；第二幕为 8 弱怪、6 精英、铃珠猎人；第三幕为 8 弱怪、6 精英、神皮使徒。普通战前期两只弱怪，中段三只，后段混入精英，最多四只；敌人生命从原参数的 120% 开始，每推进一层增加 7 个百分点，跨幕延续。敌人仍在竞技场中心生成，传送后准备 5 秒，全部击杀才激活传送门。

第一／二／三幕弱怪分别掉落 650／1100／1800 卢恩，精英 1800／3200／5500，Boss 9000／18000／30000；不掉材料。路线推进、旧存档、参数与 AI 存在性已离线验证，新敌人的动作及战斗平衡仍需实机确认。仅更新现有启动目录，不生成整合压缩包。

营地凭证改用低于 0x800000 的有效 Goods 编号，并通过原版删除接口清除旧编号及被截断的残留条目。普通武器的材料组 0 也纳入单凭证强化；未确认凭证到账时不会打开强化或兑换菜单。角色绑定时合并重复圣杯瓶快捷栏，保留其他快捷物品。参数与离线回归已验证，原生强化列表仍需实机复测。

修复营地凭证发放后立即检查、未到账便逐帧重发的问题：每间营地只请求一次，跨帧等待到账；超时停止自动重发，免费服务与补瓶仍可使用。NPC 重建不会重置这次请求。此版只更新现有启动目录，不生成整合压缩包。

地图所有显示的节点都支持悬停放大、发光和相连路径高亮；可达节点显示进入提示，已走节点显示“已走过”，未到达节点显示“尚未解锁”。只有当前可达节点允许点击前进，并有按下缩放及手形指针反馈。分辨率变化后重新定位可达楼层。

原版加点费用改为等差：保留职业初始等级的首次升级价，之后每级多 500 卢恩。例如武士／流浪骑士为 811、1311、1811……；观星者为 757、1257、1757……。原版升级界面逐级预览、一次升多级的合计费用共用同一计算入口。升级 NPC 不占营地服务次数。价格接口只支持启动器核实的游戏版本，接口加载失败会阻止从营地打开加点。

营地铁匠提供原版武器强化、护符兑换、更换战灰、记忆魔法／祷告菜单。每个营地发放一份不能出售、丢弃或存放的强化凭证；武器强化或护符兑换消耗它，补瓶也会收回它，离开营地失效。取消菜单不消耗；免费换战灰和记忆法术不受次数限制。护符仅兑换原版同系列 ＋１／＋２，共 25 项；没有对应上位的护符不参与，换得护符后自行装备。

三处房间统一指定传送点与默认玩家出生点：玩家在中心一侧 10 米，传送门在对面 12 米，中心战斗区域在两者之间；敌人在中心散开并面朝玩家。宝箱在玩家这一侧距中心 2 米，朝向入口，开箱动作完成后一次性发奖，再解锁离场。营地 NPC 分列两侧，正中保留通道。

地图改为左侧角色状态、中央羊皮纸路线、右侧图例。加入生成的羊皮纸纹理与独立节点图标，实际节点和连线仍由旅程数据绘制。新局第一层开放三个战斗入口；选择后只可沿连接路线前进。后续楼层在两条、三条分支之间汇合与展开，终点只有一个 Boss。路径采用短虚线，绿色表示已走路线，金色表示可前进方向；滚轮查看整张地图，新的旅程自动定位到入口。

新局使用存档结构版本 2，旧版结构版本 1 的旅程按原图继续，不重写已选路线。要体验三入口和唯一 Boss，请在大厅开始新局。保留旧版分支意味着继续旧旅程时仍可能看到旧地图的三个 Boss 节点。已检查不同分辨率的离线 UI 绘制和路线可达性；实际游戏中的显示与鼠标交互仍需复测。

战后三选一改为全屏羊皮纸卡片，使用原版物品图标与中文描述。点击只选中卡片，再点击“领取奖励”确认；A/D 或方向键切换，Enter 确认，Tab 查看详情，Esc 关闭。XInput 手柄使用方向键切换、A 确认、Y 详情、B 关闭；详情可用鼠标滚轮或上下方向键滚动。放弃奖励也需确认，移除奖励阶段 F6 直接跳过。保留现有输入隔离与关闭后的 350 毫秒动作保护。

62 件奖励物品均带本体原文与图标；武器详情包含背景描述、原生战技、属性要求、重量和 +0 基础攻击力。没有把基础值当作角色实际伤害；角色属性补正、强化及状态后的精确数值仍以装备菜单为准。强化奖励使用绘制的铁锤符号。界面按效果图布局实现，未把效果图当成静态背景；游戏画面保留在暗色遮罩后。已离线检查 720p、1080p、超宽屏绘制，实际游戏输入仍需复测。

战斗准备结束后播放本体战斗 BGM，战斗胜利、死亡或离场时停止。当前各类战斗使用同一首本体音乐，音量遵循游戏音乐设置；实际播放仍需实机验证。

战后三选一不再提供武器强化，三个位置从护符、武器、防具及职业法术类别中抽取；类别耗尽时使用货币兜底。观星者可抽魔法，预言家可抽祷告；流浪骑士和武士不抽法术。战利品实物进入背包或仓库，玩家自行装备或记忆。同一局已领取的新物品不再出现在战后选项；从商店等其他途径已学会的法术若被抽到，会提示选择其他奖励。旧版待领奖状态载入时更新为新奖励池。

商店关闭名称与图标覆盖，直接显示原版商品信息。路线、奖励、事件及 NPC 菜单开启期间禁用角色攻击等动作，原生菜单保留鼠标和手柄输入，关闭后延迟 350 毫秒恢复角色动作。这些输入与商品显示修复仍需实机验证。

大厅两个服务 NPC 移至圆桌另一侧并拉开距离，避开壁炉旁的竞技场雕像交互区；位置与交互需游戏内验证。

修复 v16 仍显示缺失文本的问题：当前游戏使用 menu_dlc02.msgbnd.dcx 和 item_dlc02.msgbnd.dcx。现在基于已安装游戏的新版原始文本包添加 MOD 文本，保留其中全部原有文本表；启动检查与资源验证均使用新版路径。本 MOD 仍仅使用本体玩法内容，不要求购买 DLC。游戏内显示仍需验证。

修复职业、开始/继续、篝火与商人对话选项显示 `?EventTextForTalk?`：选项写入 EventTextForTalk 文本表，传送门提示仍使用 ActionButtonText。资源验证按文本表名称检查全部菜单与提示。

坐火后检测动态 NPC 是否被卸载或替换，清理失效对话绑定并在角色站稳后重新生成服务 NPC；保留旅程、商店库存及篝火服务使用标记。此恢复流程仍需游戏内验证。

合并返回大赐福与职业重置后的重载：等待原版复活加载结束、角色站稳后先完成职业重置，再只提交一次返回传送，不再到圆桌后二次重载。到达后连续站稳 2 秒再启用服务；60 秒仍未完成则停止自动重试并记录日志。此流程仍需实机验证。

新角色进入可操作阶段后转入大赐福。启程 NPC 提供开始新局、继续旅程；职业 NPC 提供流浪骑士、观星者、预言家、武士。失败或通关后回大厅，清空本局背包、仓库、卢恩、强化和赐福，并按所选职业恢复等级、属性、装备、法术与初始道具。选职业及开始新局也会重置当前旅程，角色外观保留。这些原生流程仍需实机验证。

仅本体、单人离线；使用独立 ER_TOWER_PREVIEW.sl2 存档。支持已核实的 eldenring.exe 文件版本 2.7.2.0；SDK 地址和原生接口已重新映射，regulation 版本为 11730034。

## 这版的交互

- 点击篝火、宝箱、商店节点后传送至对应房间，使用游戏自己的交互键或手柄提示，不再弹出自定义 NPC 面板。
- 篝火补给 NPC：原生对话选择补充 2 瓶，上限 5 瓶，优先补红瓶。铁匠：在原版强化界面自选一件武器 +1，或原版兑换界面选择同系列上位护符。补瓶、武器强化、护符兑换三项共用一次机会。
- 篝火新增第三位升级 NPC：打开原版升级加点菜单，使用实际卢恩，不消耗补瓶/强化的服务次数，可重复交互。
- 营地武器强化由原版界面修改选中武器，保留装备状态与战灰，普通 +25、特殊 +10 封顶；战后三选一不再提供强化。
- 宝箱：原生“打开”提示、开启动画和物品发放事件；每个宝箱随机给一件实际物品，同一节点不会重复发放。
- 商人：原生对话进入游戏原生购买菜单，使用**原版卢恩**，原生界面负责付款、库存和物品详情。
- 传送门：使用原生“进入爬塔路线”提示。结束 NPC 对话仍留在房间，必须与传送门交互才打开路线图。F10 不会绕过房间流程。
- 房间地形复用三处本体竞技场，模型引用本体 NPC、铁匠、宝箱和传送门。

## 原生随机商店

每个商店节点选出 21 项限购商品：魔法 3、祷告 3、防具 3、武器 5、消耗品 3、战灰 2、原版护符 2。观星者的 5 件武器中包含 2 根法杖，预言家包含 2 个圣印记，仍遵守原版属性要求。消耗品分别抽取一种食物、投壶、飞刀，库存分别为 5、3、20，标价为单件价格；进店补足 3 个龟裂壶以容纳投壶。

同一商店的货单在进入时确定，重新交谈不会刷新库存。下一个商店换一批；新的一局使用新的种子。原版已拥有的唯一法术、背包上限等限制仍由游戏原生购买界面处理。

赐福奖励改为发放原版护符实物，进入背包后由玩家自行装备才生效，开放全部 4 个护符栏位。重复选择同一路线的赐福会获得该路线下一件护符，保留之前的护符；不再自动施加被动效果。旧旅程的赐福转换为对应护符，发放记录随旅程保存，出售后不会自动补发。商店直接购买护符，不增加赐福路线等级。武器、战灰和祷告也按原版要求装备和使用。

本次只将商店货币改为卢恩；现有事件、战斗附加奖励中的塔币仍用于旅程事件，在地图侧栏单独显示。地图顶栏显示角色实际卢恩。

## 路线与战斗

地图采用羊皮纸底色、墨线图标、错落节点和弯曲虚线路径；金色标记表示当前可前往的节点，墨绿表示已走过。支持滚动查看十二层路线，会定位到当前可达层。

保留怪物、精英、篝火、商店、事件、宝箱和 Boss 七类节点。弱怪池 12 种、强怪池 13 种；Boss 暂为熔炉骑士。战斗传送后站稳才开始 5 秒准备，敌人在竞技场中心约 3 米范围内分散生成，与玩家站位无关。确认整组全部死亡后等待 3 秒激活传送门，交互后才显示奖励；缺失、生成失败不算击杀，死亡优先于结算。

普通战：首层 1 弱怪，2–3 层 1–2 弱怪，4–6 层 2 弱怪，7–9 层 1 强怪加 2 弱怪，10 层以后 2 强怪加 2 弱怪。精英战依阶段从 1 强怪递增至 2 强怪加 2 弱怪，每场最多 4 只。生命按每层增加基础值的 7% 调整；第 12 层为 1.77 倍。这是待实机平衡的初版，不代表每个个体的实际战力严格相同。

爬塔敌人使用独立 NPC 参数，关闭物品掉落表，死亡时仅掉卢恩：弱怪每只基础 500、强怪 1500、Boss 7500，由原版结算及倍率处理。战后传送门奖励继续保留。原版升级菜单、卢恩结算与无材料掉落仍需实机验证。

六种分支事件及八类三级赐福继续可用。开局圣杯瓶总量 5，记录实际消耗；传送不会免费恢复生命、专注或瓶数。仅支持流浪骑士、武士、观星者、预言家。

## 启动和游戏内复测

1. 完全退出游戏，保持 Steam 运行。
2. 运行 release-preview/Launch-Preview.cmd；项目根目录的同名启动器也可用。完整解压 ZIP 时运行其中的 Launch-Preview.cmd。
3. 进入独立存档后等待转入大赐福，与两个新增 NPC 交互选职业、开始或继续。升级此版首次进入时，没有对应旅程记录的角色会按初始职业重置。
4. 篝火：选择不同槽位的武器强化；取消不扣次数，成功一次后不能再强化或补瓶。确认换战灰、记忆法术仍可使用；护符兑换消耗旧护符与一次服务，检查新护符可正常装备。升级 NPC 连升多级时检查差价每级增加 500。
5. 宝箱：确认原生打开提示、动画和背包物品；再次交互不应重复领奖。
6. 商人：确认进入原生商店、使用卢恩扣款、限购库存、赐福实际效果，以及下个商店的货单变化。
7. 三种房间都要通过传送门回到路线图；键鼠、手柄交互键由游戏原生设置决定。

默认游戏目录：F:\SteamLibrary\steamapps\common\ELDEN RING\Game。
启动器 -CheckOnly 只检查文件和游戏版本，不启动游戏。
日志位于 release-preview/tower-preview.log，包含房间初始化、事件握手和商店货单。
tower-槽位-角色编号.json 保存旅程，配套 .class、.fp 文件保存职业选择和专注；.reset 是未完成重置标记。保留这些文件才能从大厅继续。旧 tower-session.json 不自动迁移。中断战斗重开同一节点，待领取奖励保持原选项；商店续玩不刷新库存。实体背包仍由游戏独立存档保存。

## 验证边界

已完成核心和原生层自动测试、地图/事件/对话二进制回读、商店及宝箱参数回读、启动器兼容检查。原生对话触发、购买菜单实际显示、宝箱动画、碰撞及完整连续通关仍需游戏内复测，不能把编译和数据校验等同于实机验证。

当前中文新增文本针对游戏简体中文语言包。原生购买界面的平衡价格、NPC 动作和场景装饰仍可后续调整。大厅重置、大赐福落点、多怪 AI、死亡回程与连续通关尚未实机验证。

## 构建

Build.ps1 -Offline 运行测试、构建 DLL 并更新 release-preview。scene-assets 包含必要的参数、原生对话、中文文本、地图和事件覆盖，不能只替换 DLL。

DX12 命令队列关联修复已固定在 native/vendor/hudhook，native/Cargo.toml 直接使用该目录，构建标识包含其源码。Build.ps1 会运行队列关联及打包回归检查。
distribution/package.py、package-party-test.py 和 package-completion-patch.py 打包前均通过 native_build.py 从当前源码重新构建 DLL，校验修复存在后才入包；构建失败停止打包，不能复用历史 stage 或 release-preview 的旧 DLL。源码修复随下一次完整包发布。

圣杯瓶恢复量升级复用背包和快捷栏同步路径，升级前重新确认剩余次数、按实际容量限制并清理旧条目，成功后才消耗圣杯滴露。空瓶不补次数，扩容后的 6～9 次也不会被日常同步压回 5 次；不再通过重复 ReplaceTool 调用执行升级。

路线图和契约界面读取游戏线程发布的状态副本，点击通过单条队列交给游戏线程处理，不等待覆盖联机轮询的运行时锁。角色、种子或选择阶段变化时丢弃旧点击。已开始旅程的玩家收到新的队友选路投票后会重新打开路线／契约界面；仍在大厅时需要自己开始旅程，不会中断原生 NPC 菜单。

每家行商固定供应抗魔、抗火、抗雷、抗圣肝脏干，以及中毒、出血、冻伤、催眠、腐败、死亡、发狂苔药，每种库存 10 个，基础单价 300 卢恩，沿用职业折扣。商店扩展到 37 个商品槽位，新增库存使用独立标记。完整包从当前项目复制场景资源，联机包同时重新生成资源校验清单。

修改场景和原生数据后，用 scene-builder 从本机游戏重新生成 scene-assets。工具依赖 work/SoulsFormats、work/UXM 和参数定义；原始提取缓存只保存在 work/scene-cache。参数顺序为 `<游戏目录> <输出目录> <缓存目录> <模式>`，完整重建须显式使用 `full-build` 模式；缺少或拼错模式时工具只打印用法并以非零码退出，不写任何文件。发布包无需 .NET 或解包工具。

更新奖励文本或图标时，运行 scene-builder 的 reward-assets 模式导出到工作目录，再用 scene-builder/reward_icons.py 将该目录中的文本和图集转换到 scene-assets（需要 Pillow）。仅包含奖励池内的资源；不要将整个源图集打入发布包。tests/render_reward_preview.py 可将自动测试输出的 ImGui 绘制数据转为布局预览。

不修改游戏安装目录的原始文件，所有覆盖通过 Mod Engine 3 加载。依赖说明见 THIRD_PARTY_NOTICES.md 与 licenses/。
# 黄金树爬塔 · v52 幕间契约

每幕开始从两份契约中选择一份，增益与代价绑定，持续整幕且不占护符栏位；下一幕排除上一幕选中的契约，旧效果移除，失败或通关后清除。候选和领取进度写入旅程存档，重进不重抽。现有旧存档在回到路线图后补选当前幕契约，新局从第一幕开始选择。

| 契约 | 增益 | 代价 |
| --- | --- | --- |
| 蓄力之誓 | 蓄力重攻击伤害 +20% | 战技伤害 -20% |
| 凌空之誓 | 跳跃攻击伤害 +25% | 战技专注消耗 +25% |
| 连击之誓 | 连续攻击最后一击伤害 +30% | 受到伤害 +10% |
| 坚盾之誓 | 防御反击伤害 +30% | 动作精力消耗 +20% |
| 秘法之誓 | 魔法、祷告伤害 +20% | 魔法、祷告专注消耗 +20% |
| 猎手之誓 | 弓弩射击伤害 +30% | 战技伤害 -20% |

契约效果复用原版护符的攻击分类，未采用尚未确认的双持专属、普攻专属或仅翻滚耗精限制。选择后免费领取一件适配装备（三选一，也可放弃）；按照领取时背包最高等效强化等级向下折算，普通 +25 对应失色 +10。秘法赠礼附带基础攻击法术，猎手赠礼附带 30 支对应弹药，均需自行装备，法术需记忆。地图左侧悬停契约名称可查看效果。

规则、跨幕存档、原生参数及多分辨率界面测试已通过；伤害数值与原生发放仍需实机确认。退出游戏后使用原启动器重启，直接更新现有目录，不生成整合包。

# 黄金树爬塔 · v53 随机护符仅基础版

战后奖励、随机商店、宝箱与实体事件奖励排除 25 种名称带 ＋1／＋2 的护符。铁匠升级仍可取得强化版本，已持有护符保留；旧存档尚未领取的战后奖励自动迁移到新候选。规则、随机掉落、商店和旧奖励读档测试通过。完全退出游戏后使用原启动器重启加载，不生成新整合包。

# 黄金树爬塔 · v54 关闭悬浮黑框

关闭场景准备、传送后战斗倒计时和战斗状态的自定义黑框提示。地图、契约及战后奖励页面继续显示，倒计时与战斗流程照常执行。完全退出游戏后使用原启动器重启加载。

# 黄金树爬塔 · v55 宝箱动作与爆炸

普通宝箱和事件三宝箱统一使用原版 AEG099_630 宝箱对应的 60080 掀盖动作，替换 60210 动作。事件爆炸在箱子中心与周围 8 个位置播放原版火焰壶特效，外圈半径 3 米；玩家伤害按箱子中心半径 5 米球形范围结算一次，保持最大生命 30% 的伤害，范围外不扣血。概率不变，不造成重复叠加伤害。自动测试及资源验证通过，动作与扩展特效需实机确认。完全退出游戏后通过原启动器重启加载。

# RNG Lands Ruby 法术接入（已移除）

曾接入 RNG Lands - Ruby 的 101 种法术。因原作者未授予再分发许可，公开版已移除全部相关参数、文本与资源，见「开源与移除 Ruby 法术」。

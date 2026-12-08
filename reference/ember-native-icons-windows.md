# 余烬原生物品图标：Windows 打包步骤

背包、宝箱获取弹窗里显示的是余烬的「原生物品图标」，和奖励卡上的徽记是两套：

- 奖励卡徽记：`scene-assets/reward-icons/990000+序号.rgba`，DLL 直接读，换文件即生效。
- 原生物品图标：`EquipParamGoods` 里余烬显示物品 `9900000+序号` 的 `iconId = 65000+序号`，图本身要打进菜单图集 `SB_Icon_TowerEmbers`（`menu/hi|low/01_common.tpf.dcx` + `01_common.sblytbnd.dcx`）。图集和文本包是 Oodle 压缩的，只能在 Windows 上生成。

现在 51 个序号（990000～990050，其中 990036 是已移除的「疾行者的轻羽」，只占位）都有自己的徽记。生成器 `scene-builder/EmberPickupAssets.cs`（`ember-pickup-patch`）已改为：

- 余烬目录 50 枚（`Ember::ALL`），最后 5 枚依次是无形之幕、万疫之源、致命舞步、见切·时隙、碎冰裂血；
- 每枚用自己的图标 `65000+序号`，不再借用（原来卡利亚剑阵、重咏之威、狩猎印记、百毒淬羽借用 65040 / 65023 / 65025 / 65001）；
- 图集 51 格（8 列 × 7 行，160×160）。

没跑这一步之前，游戏照常运行：这 9 枚在背包里还是旧的借用图标，后 5 枚的宝箱获取弹窗没有原生显示物品（DLL 记日志后跳过弹窗）。`native/src/ember_notice.rs` 的图标检查放宽到 65000～65050，新旧参数都能用。

## 步骤

在仓库根目录（生成器要读 `src/embers.rs`，还会调用 `cargo run --example ember_item_text` 导出三语描述）：

```powershell
git pull
dotnet run --project scene-builder -c Release -- "<游戏 Game 目录>" "<输出目录>" scene-assets ember-pickup-patch
```

`<输出目录>` 用一个新的空目录。成功时会依次打印：

- `hi: 51 native icons verified, existing resources preserved`、`low: …`
- `50 display-only goods and names generated; no inventory grant configured`
- `zhocn / zhotw / engus: verified 50 ember descriptions`

生成器会回读检查：其他物品参数、其他贴图和布局逐字节不变，图集和布局写入后能原样读回。

把输出目录里的这些文件覆盖回 `scene-assets/`：

| 输出文件 | 内容 |
|---|---|
| `regulation.bin` | 余烬显示物品 9900000～9900050 及新图标号 |
| `menu/hi/01_common.tpf.dcx`、`menu/hi/01_common.sblytbnd.dcx` | 高画质菜单图集 |
| `menu/low/01_common.tpf.dcx`、`menu/low/01_common.sblytbnd.dcx` | 低画质菜单图集 |
| `locales/*/menu/{hi,low}/01_common.*` | 其他语言界面的同一图集（有 `scene-assets/locales` 时才会生成） |
| `msg/{zhocn,zhotw,engus}/item_dlc02.msgbnd.dcx` | 余烬名与描述 |

## 第二步：商店余烬收据（shop-ember-receipts）

商店卖余烬时，实际上架的是「收据」物品（编号 = 显示物品编号 & 0x7FFFFF），买下后再换成余烬。收据是从显示物品复制出来的，所以要在上一步之后跑，并且用上一步覆盖回 `scene-assets` 之后的文件做输入：

```powershell
dotnet run --project scene-builder -c Release -- "<游戏 Game 目录>" "<另一个空输出目录>" scene-assets shop-ember-receipts
```

成功时打印 `Verified 50 distinct ember receipts and all three languages`，再把输出目录里的 `regulation.bin` 和 `msg/*/item*.msgbnd.dcx` 覆盖回 `scene-assets/`。

没跑这一步时，商店抽到无形之幕、万疫之源、致命舞步、见切·时隙、碎冰裂血这 5 枚，DLL 会把它换成一枚资源齐全的余烬（日志 `SHOP_EMBER missing receipt`）；以前会提示「缺少商店余烬道具参数」并且整个商店进不去。

## 注意

- 失色战灰的 `somber-icon-menu` 也改 `01_common`。两个都要跑时，按顺序跑，第二个用第一个覆盖回 `scene-assets` 之后的文件作输入。
- `menu/hi/01_common.tpf.dcx` 已经超过 GitHub 单个文件 100 MB 的上限，提交前用 LFS 或其他方式处理；发版照常跑 `distribution/slim_assets.py`。
- 进游戏检查：背包「重要物品」里余烬图标，以及宝箱开出无形之幕等 5 枚时的获取弹窗。日志里不应再出现「缺少余烬原生显示资源」。

图集内容预览：`预览图片/2026-12-07/ember-emblems/native-ember-atlas-preview.png`（按 65000+序号排列）。

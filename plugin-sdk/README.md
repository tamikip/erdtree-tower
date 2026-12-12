# Erdtree Tower Plugin SDK (v1)

通过导出 C ABI (`erdtree_tower_api_v1.h`)，第三方开发者可以用 C / C++ / Rust 编写安全、无侵入的增量扩展 DLL，放进 `plugins/` 目录即可自动加载。

## 1. 插件入口

宿主在启动时会自动扫描 `plugins/` 目录下已加载的 DLL；只要你的 DLL 导出：

```c
__declspec(dllexport) int32_t erdtree_tower_plugin_init(const TowerPluginApiV1 *api);
```

宿主就会自动传入 `const TowerPluginApiV1 *api` 并调用一次。你也可以随时通过 `GetProcAddress(GetModuleHandleW(L"erdtree_tower_preview.dll"), "erdtree_tower_plugin_api_v1")` 主动获取接口表。

## 2. 作用域与联机一致性

调用 `api->register_mod(&desc)` 时必须声明作用域：

- `TOWER_SCOPE_CLIENT_ONLY (0)`：纯客户端插件（HUD、镜头、帧率等）。联机时仅提示队友，不拦截组队。
- `TOWER_SCOPE_GAMEPLAY (1)`：玩法扩展（新职业、新余烬、新 Boss 词条、商店/事件或战斗机制）。联机握手时强制校验全队加载的 `id@version` 列表完全一致。

## 3. 已开放的扩展维度（v1）

- **内容注册**：`register_ember`、`register_class`、`register_boss_affix`、`register_event`、`register_shop_item`
- **文本注入**：`register_fmg_text`（通过叶级 FMG Hook 注入，无需修改 `msgbnd.dcx`）
- **自定义美术**：`register_image`、`set_ember_icon`、`set_class_art`（v1 追加，见下文）
- **生命周期回调**：`on_tick`、`on_run_start`、`on_room_enter`、`on_room_clear`、`on_damage_hit`、`on_player_dodge`
- **线程安全游戏动作**：`give_item`、`apply_player_speffect`、`remove_player_speffect`、`show_notice`、`grant_custom_ember`、`has_custom_ember`、`get_custom_state`、`set_custom_state`、`query_run_snapshot`

### 自定义美术（v1 追加）

使用前检查接口表大小。C/C++ 用 `TOWER_API_HAS(api, set_class_art)`，Rust 在读取新增字段前先通过原始指针检查 `struct_size`。

| 函数 | 作用 |
|---|---|
| `register_image(mod, "mod_id:name", rgba, w, h)` | 注册一张 RGBA8 图片（`w*h*4` 字节，行优先、无填充、非预乘 alpha）。宿主会复制像素，调用后可以释放。每边 1～2048 像素；所有插件合计最多 256 张、64 MiB。PNG 请自己解码。 |
| `set_ember_icon(mod, ember_id, image)` | 自定义余烬的徽记：奖励卡、构筑面板（C 键）里显示。建议 160×160 透明底，和自带徽记一致。没设时借用「见切·时隙」的徽记。 |
| `set_class_art(mod, class_id, image)` | 自定义职业卡的立绘：按卡片比例裁切铺满（约 220×210，竖向偏上保留，人物脸放在上三分之一）。建议 512×512 以上。没设时用基础职业的插画。 |

- 图片名、余烬、职业都必须属于你自己的插件（`mod_id:` 开头），余烬 / 职业要先注册。
- 返回 `TOWER_OK`；`TOWER_ERR_NOT_FOUND`（余烬、职业或图片不存在）；`TOWER_ERR_DUPLICATE`（图片名已用）；`TOWER_ERR_VALIDATION`（不在自己的命名空间、尺寸或总量超限）。
- 图片只用于爬塔自己画的界面。背包、商店等游戏原生菜单里的图标来自游戏的菜单图集，插件改不了。
- 贴图在渲染线程上按需上传（每帧最多 2 张），刚启动的头几帧可能先显示默认图。

### 自定义职业的装备与核心机制

先用 `TOWER_SCOPE_GAMEPLAY` 注册插件，再用 `register_class` 注册职业。以下接口追加在 v1 表尾，旧插件仍按基础职业起手并继承被动。新版插件应先检查 `TOWER_API_HAS(api, get_custom_class_id)`。

| 接口 | 用途 |
|---|---|
| `set_class_rules(mod, id, &rules)` | 设置下一局的穿戴和继承规则。只接受当前插件在自己命名空间注册的职业。 |
| `register_class_hooks(mod, id, &hooks)` | 只在玩家使用该职业的旅程内派发回调。每个职业可注册一组，重复注册返回 `TOWER_ERR_DUPLICATE`。 |
| `get_custom_class_id(buf, len)` | 读取当前旅程职业 ID。使用 65 字节缓冲区，成功返回不含结尾零的字节数，基础职业或无活动职业返回 `TOWER_ERR_NOT_FOUND`。 |

下面的配置让已注册职业使用长剑和流浪骑士套装，关闭基础职业被动。

```c
if (!TOWER_API_HAS(api, get_custom_class_id)) return TOWER_ERR_VALIDATION;
TowerClassRulesV1 rules = {0};
rules.flags = TOWER_CLASS_REPLACE_KIT | TOWER_CLASS_DISABLE_BASE_PASSIVE;
rules.weapons[1] = 2000000;
for (int i = 0; i < 4; ++i) rules.armor[i] = 660000 + 100 * i;
int rc = api->set_class_rules(mod, id, &rules);
if (rc != TOWER_OK) return rc;
TowerHooksV1 hooks = {0};
hooks.on_room_clear = my_class_clear;
return api->register_class_hooks(mod, id, &hooks);
```

- `TOWER_CLASS_REPLACE_KIT` 替换出身装备、法术和职业赠品。圣杯瓶、灵药及通用必需品保留。`starting_items` 仍额外发到背包，最多 16 项，使用带类别位的物品 ID。
- `rules` 中使用原始参数 ID，0 表示留空。同一类槽位不要重复填写相同 ID。武器依次填左一、右一、左二、右二、左三、右三，防具依次为头、胸、手、腿。弹药依次为箭一、弩箭一、箭二、弩箭二，数量填在对应的 `ammo_count`，每格 1 到 99。法术从第一格连续填写，合计最多占两格记忆。
- 替换装备时，非零 `starting_talisman` 会直接佩戴。填 0 时沿用基础职业的传承护符，按原规则发到背包。设置 `TOWER_CLASS_NO_TALISMAN` 可跳过开局护符。
- `TOWER_CLASS_DISABLE_BASE_PASSIVE` 单独控制职业战斗被动。出身属性、奖励偏好、传承与铭刻仍使用基础职业。`passive_name` 和 `passive_desc` 用于展示，实际机制由回调实现。
- 用 `set_custom_state` 和 `get_custom_state` 读写本局成长，键名用自己的插件前缀。写入在当帧回调结束后生效，随下一次旅程存档保存。读档会重新进入旅程，避免在开局回调中无条件覆盖已有进度。全局回调仍对全部职业生效，同一奖励只绑定一次。

## 4. 示例插件

完整 Rust `cdylib` 模板见 `examples/hello-ember/`。示例 1.1.0 要求宿主已支持职业接口。卢恩行者穿戴流浪骑士套装、长剑与红琥珀链坠，每通过三个战斗房额外获得一枚卢恩弯弧。示例还保留了全局的黄金火花余烬。

```bash
cd plugin-sdk/examples/hello-ember
cargo build --release --target x86_64-pc-windows-msvc
```

将生成的 `hello_ember_plugin.dll` 放入启动器的 `plugins/` 文件夹即可生效。

## 5. 上架启动器「创意工坊」

启动器「创意工坊」会自动从 GitHub 拉取符合以下专属标识的扩展仓库并支持一键安装/更新/卸载：

1. 给你的 GitHub 仓库添加专属 Topic：**`erdtree-tower-mod`**
2. 在仓库根目录放置清单文件 **`erdtree-tower-mod.json`**（示例见 `examples/hello-ember/erdtree-tower-mod.json`）：
   ```json
   {
     "id": "author.my_mod",
     "name": "我的爬塔扩展",
     "description": "一句话简介",
     "author": "AuthorName",
     "version": "1.0.0",
     "scope": "gameplay",
     "api_version": 1,
     "asset": "my_mod.zip"
   }
   ```
3. 在 GitHub Releases 发布包含 `.dll` 或 `.zip` 的最新版本，启动器即可自动识别并提供一键安装。

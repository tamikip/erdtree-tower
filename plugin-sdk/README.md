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

这三项排在接口表末尾，旧版宿主没有。使用前先检查表大小：C/C++ 用 `TOWER_API_HAS(api, register_image)`，Rust 比较 `api.struct_size` 与字段偏移（示例里的 `has_art_api`）。

| 函数 | 作用 |
|---|---|
| `register_image(mod, "mod_id:name", rgba, w, h)` | 注册一张 RGBA8 图片（`w*h*4` 字节，行优先、无填充、非预乘 alpha）。宿主会复制像素，调用后可以释放。每边 1～2048 像素；所有插件合计最多 256 张、64 MiB。PNG 请自己解码。 |
| `set_ember_icon(mod, ember_id, image)` | 自定义余烬的徽记：奖励卡、构筑面板（C 键）里显示。建议 160×160 透明底，和自带徽记一致。没设时借用「见切·时隙」的徽记。 |
| `set_class_art(mod, class_id, image)` | 自定义职业卡的立绘：按卡片比例裁切铺满（约 220×210，竖向偏上保留，人物脸放在上三分之一）。建议 512×512 以上。没设时用基础职业的插画。 |

- 图片名、余烬、职业都必须属于你自己的插件（`mod_id:` 开头），余烬 / 职业要先注册。
- 返回 `TOWER_OK`；`TOWER_ERR_NOT_FOUND`（余烬、职业或图片不存在）；`TOWER_ERR_DUPLICATE`（图片名已用）；`TOWER_ERR_VALIDATION`（不在自己的命名空间、尺寸或总量超限）。
- 图片只用于爬塔自己画的界面。背包、商店等游戏原生菜单里的图标来自游戏的菜单图集，插件改不了。
- 贴图在渲染线程上按需上传（每帧最多 2 张），刚启动的头几帧可能先显示默认图。

## 4. 示例插件

完整 Rust `cdylib` 模板见 `examples/hello-ember/`（含程序生成的余烬徽记与职业立绘）：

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

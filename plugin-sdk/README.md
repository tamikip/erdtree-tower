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
- **生命周期回调**：`on_tick`、`on_run_start`、`on_room_enter`、`on_room_clear`、`on_damage_hit`、`on_player_dodge`
- **线程安全游戏动作**：`give_item`、`apply_player_speffect`、`remove_player_speffect`、`show_notice`、`grant_custom_ember`、`has_custom_ember`、`get_custom_state`、`set_custom_state`、`query_run_snapshot`

## 4. 示例插件

完整 Rust `cdylib` 模板见 `examples/hello-ember/`：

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

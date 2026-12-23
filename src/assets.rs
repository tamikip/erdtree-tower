//! 运行时资源表加载：游戏启动时优先从当前安装/拓展包的 `scene-assets/` 与包根目录读取文本配置，
//! 找不到或单元测试未登记目录时回退到编译期默认基础表，从而让同一份 DLL 直接适配基础版与任意拓展包组合。
use std::{
    path::{Path, PathBuf},
    sync::OnceLock,
};

static ASSET_ROOTS: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();

/// 在 DLL 启动最早期（任何数据表 LazyLock 初始化之前）登记当前包的 `scene-assets` 目录与包根目录。
pub fn init(scene_assets: PathBuf, pack_root: PathBuf) {
    let _ = ASSET_ROOTS.set((scene_assets, pack_root));
}

pub fn scene_assets_dir() -> Option<&'static Path> {
    ASSET_ROOTS.get().map(|(assets, _)| assets.as_path())
}

pub fn pack_root_dir() -> Option<&'static Path> {
    ASSET_ROOTS.get().map(|(_, root)| root.as_path())
}

fn read_utf8_leaked(path: &Path) -> Option<&'static str> {
    let text = std::fs::read_to_string(path).ok()?;
    let clean = match text.strip_prefix('\u{feff}') {
        Some(rest) => rest.to_owned(),
        None => text,
    };
    Some(Box::leak(clean.into_boxed_str()))
}

/// 读取 `scene-assets/<name>`；运行时若磁盘存在则读磁盘并缓存为 `&'static str`，否则回退到内置基础表。
pub fn scene_text(name: &str, fallback: &'static str) -> &'static str {
    if let Some(dir) = scene_assets_dir()
        && let Some(text) = read_utf8_leaked(&dir.join(name))
    {
        return text;
    }
    fallback
}

/// 读取可选扩展文件 `scene-assets/<name>`（如 `expansion-encounters.tsv`）；不存在则返回空串。
pub fn optional_scene_text(name: &str) -> &'static str {
    scene_text(name, "")
}

/// 读取包根目录下的可选文件（如 `changes.tsv`）；优先包根目录，其次 `scene-assets/`，不存在则返回空串。
pub fn optional_pack_text(name: &str) -> &'static str {
    if let Some(root) = pack_root_dir()
        && let Some(text) = read_utf8_leaked(&root.join(name))
    {
        return text;
    }
    if let Some(dir) = scene_assets_dir()
        && let Some(text) = read_utf8_leaked(&dir.join(name))
    {
        return text;
    }
    ""
}

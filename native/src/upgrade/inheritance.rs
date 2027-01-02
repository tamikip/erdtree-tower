use erdtree_tower::legacy::Legacy;
use std::{
    fs,
    io::{self, Write},
    path::Path,
    sync::Once,
};

pub(super) fn apply(owner: (u32, i32)) {
    static FIRST_ROLE: Once = Once::new();
    if !(0..10).contains(&owner.1) {
        return;
    }
    FIRST_ROLE.call_once(|| {
        let Ok(payload) = std::env::var("ERDTREE_TOWER_LEGACY_V1") else {
            return;
        };
        let target = crate::hub::path(owner, "legacy");
        match install(&target, &payload) {
            Ok(()) => {
                crate::log(format!("TOWER_INHERIT owner={owner:?} imported"));
                crate::suspension::notice("已继承旧角色的职业养成与铭刻。");
            }
            Err(error) => {
                crate::log(format!("TOWER_INHERIT owner={owner:?} skipped: {error}"));
                crate::suspension::notice(if error.kind() == io::ErrorKind::AlreadyExists {
                    "当前角色已有爬塔记录，已跳过继承。请重启后选择空白角色。"
                } else {
                    "未能继承局外养成，原存档已保留。"
                });
            }
        }
    });
}

fn install(target: &Path, payload: &str) -> io::Result<()> {
    let root = target.parent().unwrap();
    let prefix = format!("{}.", target.file_stem().unwrap().to_string_lossy());
    for slot in 1..=10 {
        let dir = if slot == 1 {
            root.to_owned()
        } else {
            root.join("journey-slots").join(slot.to_string())
        };
        if !dir.try_exists()? {
            continue;
        }
        for item in fs::read_dir(dir)? {
            let name = item?.file_name();
            if let Some(ext) = name.to_string_lossy().strip_prefix(&prefix) {
                if matches!(ext, "v260-ready" | "class" | "fp") {
                    continue;
                }
                return Err(io::Error::new(
                    io::ErrorKind::AlreadyExists,
                    "character already has tower data",
                ));
            }
        }
    }
    // Re-encode known progression fields only, using the normal game migrations.
    let parsed: Legacy = serde_json::from_str(payload).map_err(io::Error::other)?;
    let legacy = Legacy::decode(payload);
    if legacy.classes.is_empty()
        || legacy.classes.len() != parsed.classes.len()
        || legacy.classes.iter().enumerate().any(|(i, (class, _))| {
            !erdtree_tower::Class::PLAYABLE.contains(class)
                || legacy.classes[..i].iter().any(|(c, _)| c == class)
        })
    {
        return Err(io::Error::other("invalid legacy classes"));
    }
    let bytes = serde_json::to_vec(&legacy).map_err(io::Error::other)?;
    let tmp = root.join(format!(".inherit-{}.tmp", std::process::id()));
    let mut file = fs::File::create_new(&tmp)?;
    let result = (|| {
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        // MoveFileW never replaces an existing record, including on volumes without hard links.
        use std::os::windows::ffi::OsStrExt;
        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn MoveFileW(from: *const u16, to: *const u16) -> i32;
        }
        let wide = |p: &Path| p.as_os_str().encode_wide().chain([0]).collect::<Vec<_>>();
        let (from, to) = (wide(&tmp), wide(target));
        if unsafe { MoveFileW(from.as_ptr(), to.as_ptr()) } == 0 {
            return Err(io::Error::last_os_error());
        }
        Ok(())
    })();
    let _ = fs::remove_file(tmp);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_inherit_meta_for_empty_character() {
        let root = std::env::temp_dir().join(format!(
            "tower-inherit-{}",
            crate::party::random_entropy().unwrap()
        ));
        let slot = root.join("journey-slots/8");
        fs::create_dir_all(&slot).unwrap();
        let target = root.join("tower-6-27.legacy");
        let text = r#"{"classes":[["Hero",{"xp":1200,"talisman":2040}]],"great_rune":191,"inventory":[123],"run":{"hp":1}}"#;
        for bad in ["{}", "null", r#"{"classes":[["Unknown",{}]]}"#] {
            assert!(install(&target, bad).is_err());
        }
        let other = root.join("tower-6-28.legacy");
        fs::write(&other, "unchanged").unwrap();
        let busy = slot.join("tower-6-27.paused");
        fs::write(&busy, "run").unwrap();
        assert!(install(&target, text).is_err());
        assert!(!target.exists());
        fs::remove_file(busy).unwrap();
        for extension in ["v260-ready", "class", "fp"] {
            fs::write(target.with_extension(extension), "marker").unwrap();
        }
        install(&target, text).unwrap();
        let saved = fs::read_to_string(&target).unwrap();
        assert!(!saved.contains("inventory") && !saved.contains("\"run\""));
        let legacy = Legacy::decode(&saved);
        assert_eq!(legacy.get(erdtree_tower::Class::Hero).xp, 1200);
        assert_eq!(legacy.great_rune, 191);
        assert!(install(&target, &text.replace("1200", "7")).is_err());
        assert_eq!(fs::read_to_string(target).unwrap(), saved);
        assert_eq!(fs::read_to_string(other).unwrap(), "unchanged");
        fs::remove_dir_all(root).unwrap();
    }
}

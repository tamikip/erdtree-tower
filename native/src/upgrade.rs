use std::{fs,io,path::Path};

const RUN:&[&str]=&["json","paused","autosave","pause-tmp","reconnect","reconnect-tmp","party-award","fp","fp-tmp","timer","affix-rolls","tmp","reset"];
const META:&[&str]=&["legacy","history","law-best","law-last","title","cosmetics","appearance","class","summary.json"];

// 每个角色在 2.6.0 正式版首次载入时迁移一次。旧局只改名归档，不解析旧版房间或奖励。
fn archive(save:&Path)->io::Result<Option<std::path::PathBuf>> {
    let marker=save.with_extension("v260-ready");
    if marker.try_exists()? {
        if !marker.is_file(){return Err(io::Error::other("invalid upgrade marker"));}
        return Ok(None);
    }
    let root=save.parent().ok_or_else(||io::Error::other("missing save directory"))?;
    let mut runs=Vec::new();
    let mut meta=Vec::new();
    for ext in RUN.iter().chain(META) {
        let file=save.with_extension(ext);
        if !file.try_exists()? {continue;}
        if !fs::symlink_metadata(&file)?.is_file(){return Err(io::Error::other("invalid tower record"));}
        if RUN.contains(ext){runs.push(file);}else{meta.push(file);}
    }
    if runs.is_empty(){fs::File::create_new(marker)?;return Ok(None);}
    let stamp=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(io::Error::other)?.as_nanos();
    let parent=root.join("restart-backups");
    fs::create_dir_all(&parent)?;
    if !fs::symlink_metadata(&parent)?.is_dir(){return Err(io::Error::other("invalid backup directory"));}
    let backup=parent.join(format!("2.6.0-{}-{stamp}",save.file_stem().unwrap().to_string_lossy()));
    fs::create_dir(&backup)?;
    for file in meta {
        let dest=backup.join(file.file_name().unwrap());
        fs::copy(&file,&dest)?;
        if fs::read(&file)?!=fs::read(&dest)? {return Err(io::Error::other("backup verification failed"));}
    }
    let mut moved=Vec::new();
    let result=(||{
        for file in runs {
            let dest=backup.join(file.file_name().unwrap());
            fs::rename(&file,&dest)?;
            moved.push((file,dest));
        }
        fs::File::create_new(marker)?;
        Ok(())
    })();
    if let Err(error)=result {
        for (file,dest) in moved.into_iter().rev(){
            if !file.try_exists()? {fs::rename(dest,file)?;}
        }
        return Err(error);
    }
    Ok(Some(backup))
}

mod inheritance;

pub fn prepare(owner:(u32,i32))->io::Result<()> {
    super::hub::journey::bind(owner)?;
    inheritance::apply(owner);
    if let Some(folder)=archive(&super::hub::path(owner,"json"))? {
        super::log(format!("TOWER_UPGRADE 2.6.0 owner={owner:?} backup={}",folder.display()));
        super::suspension::notice("已保留局外养成，旧版旅程已归档，请从大赐福开启新旅程。");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn upgrade_archives_only_old_run_once() {
        let tmp=std::env::temp_dir().join(format!("tower-upgrade-{}-{}",std::process::id(),super::super::party::random_entropy().unwrap()));
        fs::create_dir(&tmp).unwrap();
        let save=tmp.join("tower-1-7.json");
        for ext in RUN.iter().chain(META){fs::write(save.with_extension(ext),ext).unwrap();}
        for file in ["tower-2-7.json","tower-runs.jsonl","ER0000.ertowercoop","tower-1-7.custom.json"]{
            fs::write(tmp.join(file),"keep").unwrap();
        }
        let backup=archive(&save).unwrap().unwrap();
        for ext in RUN {
            assert!(!save.with_extension(ext).exists());
            assert_eq!(fs::read_to_string(backup.join(save.with_extension(ext).file_name().unwrap())).unwrap(),*ext);
        }
        for ext in META{assert_eq!(fs::read_to_string(save.with_extension(ext)).unwrap(),*ext);}
        for file in ["tower-2-7.json","tower-runs.jsonl","ER0000.ertowercoop","tower-1-7.custom.json"]{
            assert_eq!(fs::read_to_string(tmp.join(file)).unwrap(),"keep");
        }
        fs::write(&save,"new run").unwrap();
        assert!(archive(&save).unwrap().is_none());
        assert_eq!(fs::read_to_string(&save).unwrap(),"new run");
        fs::remove_dir_all(tmp).unwrap();
    }
    #[test]
    fn failed_backup_never_discards_progress(){
        let tmp=std::env::temp_dir().join(format!("tower-backup-{}",super::super::party::random_entropy().unwrap()));
        fs::create_dir(&tmp).unwrap();
        let save=tmp.join("tower-2-8.json");
        fs::write(&save,"old run").unwrap();
        fs::write(tmp.join("restart-backups"),"blocked").unwrap();
        assert!(archive(&save).is_err());
        assert_eq!(fs::read_to_string(&save).unwrap(),"old run");
        assert!(!save.with_extension("v260-ready").exists());
        fs::remove_dir_all(tmp).unwrap();
    }
}

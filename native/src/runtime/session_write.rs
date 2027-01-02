use std::{
    collections::HashMap,
    fs, io::{self,Write}, path::{Path,PathBuf},
    sync::{Arc,LazyLock,Mutex,atomic::{AtomicU64,Ordering},mpsc},
};

static NEXT:AtomicU64=AtomicU64::new(1);
static CACHE_EPOCH:AtomicU64=AtomicU64::new(0);
pub(super) fn cache_epoch()->u64 { CACHE_EPOCH.load(Ordering::Acquire) }
type Revisions=HashMap<PathBuf,Arc<Mutex<u64>>>;
static REVISIONS:LazyLock<Mutex<Revisions>>=LazyLock::new(Default::default);
static LAST_FP:Mutex<Option<(PathBuf,i32,u64)>>=Mutex::new(None);
static QUEUE:LazyLock<mpsc::SyncSender<Snapshot>>=LazyLock::new(||{
    let (tx,rx)=mpsc::sync_channel::<Snapshot>(16);
    let _=std::thread::Builder::new().name("tower-disk-flush".into()).spawn(move||{
        while let Ok(job)=rx.recv(){job.flush_background();}
    });
    tx
});

struct Snapshot {path:PathBuf,bytes:Vec<u8>,revision:u64}
fn committed(path:&Path)->Arc<Mutex<u64>> {
    REVISIONS.lock().unwrap_or_else(|e|e.into_inner()).entry(path.into()).or_default().clone()
}
impl Snapshot {
    fn new(path:PathBuf,bytes:Vec<u8>)->Self {
        Self {path,bytes,revision:NEXT.fetch_add(1,Ordering::Relaxed)}
    }
    fn write(&self)->io::Result<()> {
        let version=committed(&self.path);
        let mut last=version.lock().unwrap_or_else(|e|e.into_inner());
        // A synchronous checkpoint or reset can overtake queued snapshots.
        if self.revision<=*last {return Ok(());}
        let tmp=self.path.with_extension(if self.path.extension().is_some_and(|ext|ext=="fp") {"fp-tmp"}else{"tmp"});
        let mut file=fs::File::create(&tmp)?;
        file.write_all(&self.bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(tmp,&self.path)?;
        *last=self.revision;
        Ok(())
    }
    fn persist(&self)->io::Result<()> {
        match self.write(){
            Err(e) if matches!(e.kind(),io::ErrorKind::Interrupted|io::ErrorKind::NotFound)
                ||matches!(e.raw_os_error(),Some(32|33))=>self.write(),
            result=>result,
        }
    }
    fn persist_periodic(&self)->io::Result<()> {
        self.persist().inspect_err(|_| {
            if self.path.extension().is_some_and(|ext|ext=="json") {
                CACHE_EPOCH.fetch_add(1,Ordering::Release);
            }
            let mut last=LAST_FP.lock().unwrap_or_else(|e|e.into_inner());
            if last.as_ref().is_some_and(|v|v.2==self.revision){*last=None;}
        })
    }
    fn flush_background(self) {
        if let Err(error)=self.persist_periodic(){
            super::super::log(format!("Session background write failed: {error}"));
        }
    }
    fn enqueue(self){
        if let Err(mpsc::TrySendError::Full(job)|mpsc::TrySendError::Disconnected(job))=QUEUE.try_send(self) {
            job.flush_background();
        }
    }
}

pub(crate) fn checked(path:PathBuf,bytes:Vec<u8>)->Result<(),String> {
    let job=Snapshot::new(path,bytes);
    job.persist().map_err(|e|e.to_string())?;
    if job.path.extension().is_some_and(|ext|ext=="json") {
        CACHE_EPOCH.fetch_add(1,Ordering::Release);
    }
    Ok(())
}
pub(super) fn periodic(path:PathBuf,bytes:Vec<u8>){Snapshot::new(path,bytes).enqueue();}
pub(super) fn fp(path:PathBuf,fp:i32){
    let mut last=LAST_FP.lock().unwrap_or_else(|e|e.into_inner());
    if last.as_ref().is_some_and(|(p,v,_)|*p==path&&*v==fp){return;}
    let job=Snapshot::new(path.clone(),fp.to_string().into_bytes());
    *last=Some((path,fp,job.revision));
    drop(last);
    job.enqueue();
}
pub(crate) fn reset(path:PathBuf)->Result<(),String>{
    for file in [path.with_extension("fp"),path] {
        let version=committed(&file);
        let mut last=version.lock().unwrap_or_else(|e|e.into_inner());
        match fs::remove_file(&file){
            Err(e) if e.kind()!=io::ErrorKind::NotFound=>return Err(e.to_string()),
            _=>*last=NEXT.fetch_add(1,Ordering::Relaxed),
        }
        let mut saved=LAST_FP.lock().unwrap_or_else(|e|e.into_inner());
        if saved.as_ref().is_some_and(|v|v.0==file){*saved=None;}
    }
    CACHE_EPOCH.fetch_add(1,Ordering::Release);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture()->PathBuf{
        let dir=std::env::temp_dir().join(format!("tower-session-{}-{}",std::process::id(),NEXT.fetch_add(1,Ordering::Relaxed)));
        fs::create_dir(&dir).unwrap();
        dir
    }
    #[test]
    fn delayed_save_cannot_undo_award_or_recreate_reset(){
        let dir=fixture();let path=dir.join("slot.json");
        let stale=Snapshot::new(path.clone(),vec![1]);
        let fp=Snapshot::new(path.with_extension("fp"),vec![2]);
        let other=Snapshot::new(dir.join("other.json"),vec![3]);
        checked(path.clone(),vec![4]).unwrap();
        for job in [stale,fp,other]{job.persist().unwrap();}
        assert_eq!(fs::read(&path).unwrap(),[4]);
        assert_eq!(fs::read(path.with_extension("fp")).unwrap(),[2]);
        let stale=Snapshot::new(path.clone(),vec![5]);
        let stale_fp=Snapshot::new(path.with_extension("fp"),vec![6]);
        reset(path.clone()).unwrap();
        stale.persist().unwrap();stale_fp.persist().unwrap();
        assert!(!path.exists()&&!path.with_extension("fp").exists());
        assert_eq!(fs::read(dir.join("other.json")).unwrap(),[3]);
        checked(path.clone(),vec![7]).unwrap();
        assert_eq!(fs::read(&path).unwrap(),[7]);
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn failed_periodic_flush_invalidates_unchanged_run() {
        let dir=fixture();let path=dir.join("actor/slot.json");
        let before=cache_epoch();
        assert!(Snapshot::new(path.clone(),vec![1]).persist_periodic().is_err());
        assert_ne!(before,cache_epoch());
        fs::create_dir(dir.join("actor")).unwrap();
        Snapshot::new(path.clone(),vec![1]).persist_periodic().unwrap();
        assert_eq!(fs::read(&path).unwrap(),[1]);
        let saved=cache_epoch();
        reset(path.clone()).unwrap();
        assert_ne!(saved,cache_epoch());
        assert!(!path.exists());
        fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn racing_writers_commit_latest_and_surface_io_errors(){
        let dir=fixture();let path=dir.join("slot.json");
        let jobs:Vec<_>=(0..12).map(|id|Snapshot::new(path.clone(),vec![id;8192])).collect();
        std::thread::scope(|s|{for job in jobs{s.spawn(move||job.persist().unwrap());}});
        assert_eq!(fs::read(&path).unwrap(),vec![11;8192]);
        assert!(!path.with_extension("tmp").exists());
        assert!(checked(dir.join("absent/slot.json"),vec![0]).is_err());
        fs::remove_dir_all(dir).unwrap();
    }
}

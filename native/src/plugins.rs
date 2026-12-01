//! 额外插件（启动器「添加插件」放进 plugins 文件夹、由加载器一起加载的第三方 DLL）。
//! 只用来记录和提示：写进日志方便排查，联机握手时告诉队友谁装了什么；不参与一致性检查，不拦截组队。
use std::ffi::c_void;
use std::sync::OnceLock;

unsafe extern "system" {
    fn GetCurrentProcess()->*mut c_void;
    fn K32EnumProcessModules(process:*mut c_void,modules:*mut *mut c_void,size:u32,needed:*mut u32)->i32;
    fn GetModuleFileNameW(module:*mut c_void,path:*mut u16,size:u32)->u32;
}

/// 路径里有一层叫 plugins 的文件夹、且是 .dll 的模块才算插件
fn is_plugin(path:&str)->bool {
    let lower=path.replace('/',"\\").to_ascii_lowercase();
    lower.ends_with(".dll")&&lower.split('\\').rev().skip(1).any(|part|part=="plugins")
}
fn fingerprint(bytes:&[u8])->String {
    let mut hash:u64=0xcbf29ce484222325;
    for &b in bytes {hash=(hash^u64::from(b)).wrapping_mul(0x100000001b3);}
    format!("{:08x}",hash>>32)
}
fn scan()->Vec<String> {
    let mut modules=vec![std::ptr::null_mut();1024];let mut needed=0u32;
    let process=unsafe {GetCurrentProcess()};
    if unsafe {K32EnumProcessModules(process,modules.as_mut_ptr(),(modules.len()*std::mem::size_of::<*mut c_void>()) as u32,&mut needed)}==0 {return Vec::new();}
    let count=(needed as usize/std::mem::size_of::<*mut c_void>()).min(modules.len());
    let mut found=Vec::new();
    for &module in &modules[..count] {
        let mut buffer=[0u16;1024];
        let len=unsafe {GetModuleFileNameW(module,buffer.as_mut_ptr(),buffer.len() as u32)} as usize;
        let path=String::from_utf16_lossy(&buffer[..len.min(buffer.len())]);
        if !is_plugin(&path) {continue;}
        let name=path.rsplit(['\\','/']).next().unwrap_or(&path).to_string();
        let hash=std::fs::read(&path).map_or_else(|_|"unknown".into(),|b|fingerprint(&b));
        found.push((format!("{name}:{hash}"),path));
    }
    found.sort();found.dedup();
    crate::log(format!("PLUGINS loaded={}",if found.is_empty(){"[]".to_string()}else{found.iter().map(|(entry,path)|format!("{entry} ({path})")).collect::<Vec<_>>().join(", ")}));
    found.into_iter().map(|(entry,_)|entry).take(32).collect()
}
/// 本次进程加载的插件（第一次调用时扫描并写日志，之后复用）
pub fn loaded()->&'static [String] {
    static LIST:OnceLock<Vec<String>>=OnceLock::new();
    LIST.get_or_init(scan)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_dlls_inside_a_plugins_folder_count() {
        assert!(is_plugin(r"D:\ErdtreeTower\plugins\fps\fps.dll"));
        assert!(is_plugin(r"D:\ErdtreeTower\Plugins\overlay.DLL"));
        assert!(!is_plugin(r"D:\ErdtreeTower\plugins\notes.txt"));
        assert!(!is_plugin(r"D:\ErdtreeTower\erdtree_tower_preview.dll"));
        assert!(!is_plugin(r"C:\Windows\System32\plugins.dll"));
        assert_eq!(fingerprint(b"abc").len(),8);
    }
}

//! 系统剪贴板：imgui-sys 编译时关掉了 Win32 默认剪贴板（IMGUI_DISABLE_WIN32_FUNCTIONS），
//! 不设后端时 ImGui 只有自己的内部剪贴板，游戏里复制的能粘贴，从 QQ / 浏览器复制的律法码、种子却粘不进来。
use std::ffi::c_void;
use hudhook::imgui::ClipboardBackend;

#[link(name="user32")]
unsafe extern "system" {
    fn OpenClipboard(owner:*mut c_void)->i32;
    fn CloseClipboard()->i32;
    fn EmptyClipboard()->i32;
    fn GetClipboardData(format:u32)->*mut c_void;
    fn SetClipboardData(format:u32,memory:*mut c_void)->*mut c_void;
}
unsafe extern "system" {
    fn GlobalAlloc(flags:u32,bytes:usize)->*mut c_void;
    fn GlobalLock(memory:*mut c_void)->*mut c_void;
    fn GlobalUnlock(memory:*mut c_void)->i32;
    fn GlobalFree(memory:*mut c_void)->*mut c_void;
}
const CF_UNICODETEXT:u32=13;
const GMEM_MOVEABLE:u32=0x0002;

/// 打开剪贴板（被别的程序占用时重试几次）
fn open()->bool {
    for _ in 0..5 {if unsafe {OpenClipboard(std::ptr::null_mut())}!=0 {return true;}std::thread::sleep(std::time::Duration::from_millis(5));}
    false
}
pub struct System;
impl ClipboardBackend for System {
    fn get(&mut self)->Option<String> {
        if !open() {return None;}
        let text=(||{
            let handle=unsafe {GetClipboardData(CF_UNICODETEXT)};
            if handle.is_null() {return None;}
            let data=unsafe {GlobalLock(handle)} as *const u16;
            if data.is_null() {return None;}
            let mut len=0usize;
            while len<1<<20&&unsafe {*data.add(len)}!=0 {len+=1;}
            let text=String::from_utf16_lossy(unsafe {std::slice::from_raw_parts(data,len)});
            unsafe {GlobalUnlock(handle)};
            Some(text)
        })();
        unsafe {CloseClipboard()};
        text
    }
    fn set(&mut self,value:&str) {
        let wide:Vec<u16>=value.encode_utf16().chain(Some(0)).collect();
        if !open() {return;}
        unsafe {
            EmptyClipboard();
            let memory=GlobalAlloc(GMEM_MOVEABLE,wide.len()*2);
            if !memory.is_null() {
                let target=GlobalLock(memory) as *mut u16;
                if target.is_null() {GlobalFree(memory);}
                else {
                    std::ptr::copy_nonoverlapping(wide.as_ptr(),target,wide.len());
                    GlobalUnlock(memory);
                    // 成功后内存归系统所有；失败才自己释放
                    if SetClipboardData(CF_UNICODETEXT,memory).is_null() {GlobalFree(memory);}
                }
            }
            CloseClipboard();
        }
    }
}

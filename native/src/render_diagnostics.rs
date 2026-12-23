use hudhook::tracing::{self,Event,Metadata,Subscriber,span,field::{Field,Visit}};
use std::{collections::HashMap,sync::{Mutex,atomic::{AtomicU64,Ordering}},time::{Duration,Instant}};

#[derive(Default)]
struct Gate {sites:HashMap<usize,Instant>}
impl Gate {
    fn admit(&mut self,key:usize,now:Instant)->bool {
        if let Some(last)=self.sites.get_mut(&key) {
            if now.duration_since(*last)<Duration::from_secs(30){return false;}
            *last=now;return true;
        }
        if self.sites.len()>=1024{return false;}
        self.sites.insert(key,now);true
    }
}
#[derive(Default)]
struct Sink {gate:Mutex<Gate>,span:AtomicU64}
struct Fields(String);
impl Visit for Fields {
    fn record_debug(&mut self,field:&Field,value:&dyn std::fmt::Debug) {
        use std::fmt::Write;
        let _=write!(self.0," {}={value:?}",field.name());
    }
}
impl Subscriber for Sink {
    fn enabled(&self,meta:&Metadata<'_>)->bool {meta.target().starts_with("hudhook")}
    fn new_span(&self,_:&span::Attributes<'_>)->span::Id {span::Id::from_u64(self.span.fetch_add(1,Ordering::Relaxed)+1)}
    fn record(&self,_:&span::Id,_:&span::Record<'_>) {}
    fn record_follows_from(&self,_:&span::Id,_:&span::Id) {}
    fn enter(&self,_:&span::Id) {}
    fn exit(&self,_:&span::Id) {}
    fn event(&self,event:&Event<'_>) {
        let meta=event.metadata();
        if !self.enabled(meta){return;}
        let Ok(mut gate)=self.gate.try_lock() else{return;};
        if !gate.admit(meta as *const _ as usize,Instant::now()){return;}
        drop(gate);
        let mut fields=Fields(String::new());event.record(&mut fields);
        super::log(format!("DX12_TRACE {} {}:{}{}",meta.level(),meta.target(),meta.line().unwrap_or(0),fields.0));
    }
}
pub fn enabled()->bool {
    std::env::var("ERDTREE_TOWER_RENDER_DIAGNOSTIC").as_deref()==Ok("1")
        ||super::LOG_PATH.parent().is_some_and(|p|p.join("render-diagnostic.flag").is_file())
}
pub fn install() {
    if enabled() {
        match tracing::subscriber::set_global_default(Sink::default()) {
            Ok(())=>super::log("DX12 diagnostic tracing enabled; repeated call sites limited to once per 30 seconds"),
            Err(e)=>super::log(format!("DX12 diagnostic tracing unavailable: {e}")),
        }
    }
}
/// 启动时记一次：每块显卡的型号、显存、驱动，以及接着的显示器开没开 HDR
pub fn adapters() {
    use hudhook::windows::{core::Interface,Win32::Graphics::Dxgi::{*,Common::DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020}};
    let factory:IDXGIFactory1=match unsafe {CreateDXGIFactory1()} {Ok(f)=>f,Err(e)=>{super::log(format!("GPU list unavailable: {e}"));return;}};
    for index in 0..8 {
        let Ok(adapter)=(unsafe {factory.EnumAdapters1(index)}) else{break};
        let Ok(desc)=(unsafe {adapter.GetDesc1()}) else{continue};
        let driver=unsafe {adapter.CheckInterfaceSupport(&IDXGIDevice::IID)}.map_or_else(|_|"?".into(),|v|driver(v));
        let displays:Vec<_>=(0..8).map_while(|i|unsafe {adapter.EnumOutputs(i)}.ok()).map(|output|{
            let hdr=output.cast::<IDXGIOutput6>().and_then(|o|unsafe {o.GetDesc1()}).map(|d|(d.ColorSpace==DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020,d.MaxLuminance));
            match hdr {Ok((true,peak))=>format!("HDR({peak:.0} nits)"),Ok(_)=>"SDR".into(),Err(_)=>"?".to_owned()}
        }).collect();
        super::log(format!("GPU index={index} name=\"{}\" vendor={:04x} vram={}MB driver={driver} displays=[{}]",name(&desc.Description),desc.VendorId,desc.DedicatedVideoMemory>>20,displays.join(", ")));
    }
}
fn name(text:&[u16])->String {String::from_utf16_lossy(&text[..text.iter().position(|c|*c==0).unwrap_or(text.len())]).trim().to_owned()}
fn driver(v:i64)->String {format!("{}.{}.{}.{}",v>>48&0xffff,v>>32&0xffff,v>>16&0xffff,v&0xffff)}
fn format_name(format:i32)->String {match format {10=>"RGBA16F".into(),24=>"RGB10A2".into(),28|29=>"RGBA8".into(),87|91=>"BGRA8".into(),other=>format!("DXGI_FORMAT({other})")}}
/// 同进程里会碰画面的其他东西：插帧、画质 Mod、录像与悬浮窗
pub fn companions()->String {
    const NAMES:[&str;17]=["ReShade64.dll","ERSS-FG.dll","ERSS2.dll","OptiScaler.dll","SpecialK64.dll","sl.interposer.dll","sl.dlss_g.dll","nvngx_dlssg.dll","amd_fidelityfx_dx12.dll","amd_fidelityfx_framegeneration_dx12.dll",
        "libxess_fg.dll","GameOverlayRenderer64.dll","RTSSHooks64.dll","DiscordHook64.dll","graphics-hook64.dll","nvapi64.dll","amdxc64.dll"];
    let found:Vec<_>=NAMES.into_iter().filter(|name|super::diagnostics::loaded(name).is_some()).collect();
    format!("modules=[{}]",found.join(", "))
}
/// 每次 Present：画面的尺寸、格式、HDR 或显卡变了就记一行
pub fn present(frame:&hudhook::PostFrame) {
    use hudhook::windows::{core::Interface,Win32::Graphics::Dxgi::*};
    type Seen=(usize,u64,u32,i32,hudhook::Signal,Option<bool>);
    static SEEN:Mutex<Option<Seen>>=Mutex::new(None);
    let desc=unsafe {frame.target.GetDesc()};
    let now=(frame.device.as_raw() as usize,desc.Width,desc.Height,desc.Format.0,frame.signal,hudhook::hdr());
    let Ok(mut seen)=SEEN.lock() else{return};
    if seen.replace(now)==Some(now) {return;}
    let gpu=unsafe {CreateDXGIFactory1::<IDXGIFactory4>()}.and_then(|f|unsafe {f.EnumAdapterByLuid::<IDXGIAdapter1>(frame.device.GetAdapterLuid())}).and_then(|a|unsafe {a.GetDesc1()}).map_or_else(|e|format!("? ({e})"),|d|name(&d.Description));
    let switch=match hudhook::hdr() {None=>"not seen",Some(true)=>"on",Some(false)=>"off"};
    super::log(format!("RENDER_TARGET {}x{} format={} signal={:?} hdr_switch={switch} gpu=\"{gpu}\" {}",desc.Width,desc.Height,format_name(desc.Format.0),frame.signal,companions()));
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn driver_version_reads_like_the_control_panel() {assert_eq!(driver(32<<48|15<<16|6094),"32.0.15.6094");}
    #[test]
    fn trace_gate_is_bounded_and_preserves_distinct_stages() {
        let mut gate=Gate::default();let now=Instant::now();
        assert!(gate.admit(0,now));assert!(!gate.admit(0,now+Duration::from_secs(29)));
        assert!(gate.admit(1,now));assert!(gate.admit(0,now+Duration::from_secs(30)));
        for key in 2..1024 {assert!(gate.admit(key,now));}
        assert!(!gate.admit(1024,now));assert!(gate.admit(1,now+Duration::from_secs(31)));
    }
}

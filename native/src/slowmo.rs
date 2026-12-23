//! 见切·时隙触发时的画面：轻微的子弹时间（画面褪成灰白、四周带一点拖影、角色身上荡开一圈波纹）。
//! 减速本身在 dark_mechanics；这里只管画面，在界面之前画一遍。只在「游戏内渲染」下有，「独立窗口」只减速、没有画面变化。
use std::{sync::{Mutex,OnceLock},time::{Duration,Instant}};
use eldenring::cs::{CSCam,CSCamera,WorldChrMan};
use erdtree_tower::wipeout::{Shot,screen};
use fromsoftware_shared::FromStatic;
use windows::{core::{Interface,Result},Win32::{Foundation::RECT,Graphics::{Direct3D::*,Direct3D12::*,Dxgi::Common::*}}};
use crate::wipeout_gpu::{READ,barrier,compile,pipeline,root,texture};

const IN:f32=0.12;const OUT:f32=0.30;const RIPPLE:f32=0.55;
#[derive(Clone,Copy)]
struct Pulse {began:Instant,ended:Option<Instant>,beat:Instant,center:[f32;2]}
#[derive(Default)]
struct State {pulse:Option<Pulse>,armed:Option<Instant>}
static STATE:Mutex<State>=Mutex::new(State{pulse:None,armed:None});

/// 强度（0–1）与波纹进度（0–1）；None = 已经完全淡出
fn strength(since:f32,ended:Option<f32>)->Option<(f32,f32)> {
    let fade=ended.map_or(1.0,|e|1.0-e/OUT);
    let k=(since/IN).clamp(0.0,1.0);
    (fade>0.0).then(||(k*k*(3.0-2.0*k)*fade.min(1.0),(since/RIPPLE).clamp(0.0,1.0)))
}

/// 每帧（游戏任务线程）。active：正在减速；armed：带着这枚余烬，先把显存备好
pub fn drive(world:&WorldChrMan,active:bool,armed:bool) {
    let Ok(mut state)=STATE.lock() else{return};let now=Instant::now();
    if armed {state.armed=Some(now);}
    match (&mut state.pulse,active) {
        (Some(p),true) if p.ended.is_none()=>p.beat=now,
        (_,true)=>state.pulse=Some(Pulse{began:now,ended:None,beat:now,center:center(world).unwrap_or([0.5,0.55])}),
        (Some(p),false)=>{p.beat=now;p.ended.get_or_insert(now);},
        _=>{}
    }
}
/// 角色胸口在画面里的位置（0 到 1）
fn center(world:&WorldChrMan)->Option<[f32;2]> {
    let p=world.main_player.as_ref()?.chr_ins.modules.physics.position;
    let camera=unsafe {CSCamera::instance()}.ok()?;let cam:&CSCam=&camera.pers_cam_1;let m=&cam.matrix;
    let view=Shot{eye:[m.3.0,m.3.1,m.3.2],forward:[m.2.0,m.2.1,m.2.2],..Default::default()};
    let [x,y,z]=screen(&view,[p.0,p.1+1.1,p.2],cam.fov,cam.aspect_ratio);
    (z>0.2&&x.abs()<1.2&&y.abs()<1.2).then_some([0.5+x*0.5,0.5-y*0.5])
}

static SHADERS:OnceLock<(Vec<u8>,Vec<u8>)>=OnceLock::new();
fn shaders(source:&str)->std::result::Result<(Vec<u8>,Vec<u8>),String> {
    let source=format!("{}{source}",hudhook::HDR_HLSL);
    Ok((compile(&source,"vs_main","vs_5_0")?,compile(&source,"ps_main","ps_5_0")?))
}
pub fn install() {
    std::thread::spawn(|| {
        match shaders(include_str!("slowmo.hlsl")) {
            Ok(shaders)=>{let _=SHADERS.set(shaders);},
            Err(error)=>crate::log(format!("SLOWMO shaders failed: {error}")),
        }
    });
}

struct Veil {device:usize,format:DXGI_FORMAT,size:(u32,u32),signature:ID3D12RootSignature,pso:ID3D12PipelineState,views:ID3D12DescriptorHeap,grab:ID3D12Resource}
impl Veil {
    unsafe fn new(device:&ID3D12Device,shaders:&(Vec<u8>,Vec<u8>),size:(u32,u32),format:DXGI_FORMAT)->Result<Self> {unsafe {
        let signature=root(device)?;let pso=pipeline(device,&signature,&shaders.0,&shaders.1,format)?;
        let grab=texture(device,size.0,size.1,format,false,READ)?;
        let views:ID3D12DescriptorHeap=device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC{Type:D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,NumDescriptors:4,Flags:D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,NodeMask:0})?;
        let (base,step)=(views.GetCPUDescriptorHandleForHeapStart().ptr,device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize);
        for i in 0..4 {device.CreateShaderResourceView(&grab,None,D3D12_CPU_DESCRIPTOR_HANDLE{ptr:base+i*step});}
        Ok(Self{device:device.as_raw() as usize,format,size,signature,pso,views,grab})
    }}
    /// target 进出都处于 RENDER_TARGET 状态
    unsafe fn draw(&self,f:&hudhook::PostFrame,constants:&[f32;32]) {unsafe {
        let list=f.list;let (w,h)=self.size;
        list.ResourceBarrier(&[barrier(f.target,D3D12_RESOURCE_STATE_RENDER_TARGET,D3D12_RESOURCE_STATE_COPY_SOURCE),barrier(&self.grab,READ,D3D12_RESOURCE_STATE_COPY_DEST)]);
        list.CopyResource(&self.grab,f.target);
        list.ResourceBarrier(&[barrier(f.target,D3D12_RESOURCE_STATE_COPY_SOURCE,D3D12_RESOURCE_STATE_RENDER_TARGET),barrier(&self.grab,D3D12_RESOURCE_STATE_COPY_DEST,READ)]);
        list.SetDescriptorHeaps(&[Some(self.views.clone())]);list.SetGraphicsRootSignature(&self.signature);list.SetPipelineState(&self.pso);
        list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);list.OMSetRenderTargets(1,Some(&f.view),false,None);
        list.RSSetViewports(&[D3D12_VIEWPORT{Width:w as f32,Height:h as f32,MaxDepth:1.0,..Default::default()}]);
        list.RSSetScissorRects(&[RECT{left:0,top:0,right:w as i32,bottom:h as i32}]);
        list.SetGraphicsRoot32BitConstants(0,32,constants.as_ptr().cast(),0);
        list.SetGraphicsRootDescriptorTable(1,self.views.GetGPUDescriptorHandleForHeapStart());
        list.DrawInstanced(3,1,0,0);
    }}
}
#[derive(Default)]
struct Render {veil:Option<Veil>,trash:Vec<(u32,Veil)>,failed:bool}
static RENDER:Mutex<Render>=Mutex::new(Render{veil:None,trash:Vec::new(),failed:false});

/// 每次 Present（界面之前）
pub fn present(f:&hudhook::PostFrame) {
    let now=Instant::now();
    let (armed,pulse)=STATE.lock().map_or((false,None),|s|(s.armed.is_some_and(|t|now-t<Duration::from_secs(5)),s.pulse));
    let Ok(mut render)=RENDER.lock() else{return};let render=&mut *render;
    render.trash.retain_mut(|(left,_)|{*left-=1;*left>0});
    if !armed&&render.veil.is_none() {return;}
    let desc=unsafe {f.target.GetDesc()};let size=(desc.Width as u32,desc.Height);
    let stale=render.veil.as_ref().is_some_and(|v|v.device!=f.device.as_raw() as usize||v.format!=f.format||v.size!=size);
    if stale||!armed {if let Some(v)=render.veil.take() {render.trash.push((8,v));}render.failed=false;}
    if armed&&render.veil.is_none()&&!render.failed&&let Some(shaders)=SHADERS.get() {
        match unsafe {Veil::new(f.device,shaders,size,f.format)} {
            Ok(v)=>render.veil=Some(v),
            Err(error)=>{render.failed=true;crate::log(format!("SLOWMO gpu failed: {error} size={size:?} format={:?}",f.format));},
        }
    }
    // 击杀演出自己接管整个画面，还要拍照，不能叠上去
    if crate::wipeout::covering() {return;}
    let (Some(veil),Some(p))=(&render.veil,pulse) else{return};
    // 游戏线程停更（读取画面等）也当作结束
    let ended=p.ended.or_else(||(now.saturating_duration_since(p.beat)>Duration::from_millis(500)).then_some(p.beat));
    let Some((amount,ripple))=strength(now.saturating_duration_since(p.began).as_secs_f32(),ended.map(|e|now.saturating_duration_since(e).as_secs_f32())) else{return};
    let mut c=[0.0;32];c[..6].copy_from_slice(&[amount,size.0 as f32/size.1 as f32,ripple,f.signal.code(),p.center[0],p.center[1]]);
    unsafe {veil.draw(f,&c);}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_look_eases_in_holds_and_fades_out() {
        assert_eq!(strength(0.0,None),Some((0.0,0.0)));
        let (a,r)=strength(0.06,None).unwrap();assert!((a-0.5).abs()<0.01&&r>0.0&&r<0.2);
        assert_eq!(strength(1.5,None),Some((1.0,1.0)));
        let (a,_)=strength(2.15,Some(0.15)).unwrap();assert!((a-0.5).abs()<0.01);
        assert_eq!(strength(2.31,Some(0.31)),None);
    }
}

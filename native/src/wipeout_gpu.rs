//! 击杀演出的 GPU 部分：在游戏 Present 之前，用同一条命令列表抓下画面、算出人物遮罩、画上合成好的画面。
//! 只依赖 windows 与核心库的 Look，方便在本机单独出图验证（不碰游戏内存）。
use std::mem::ManuallyDrop;
use windows::{core::{Error,PCSTR,Result,HRESULT},Win32::{Foundation::RECT,Graphics::{
    Direct3D::{Fxc::D3DCompile,ID3DBlob,ID3DInclude,D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST},Direct3D12::*,Dxgi::Common::*}}};

/// 编译好的着色器（可以在后台线程准备）
pub struct Shaders {plain:Vec<u8>,copy:Vec<u8>,mask_vs:Vec<u8>,mask:Vec<u8>,glow:Vec<u8>,show_vs:Vec<u8>,show:Vec<u8>,cards:Vec<u8>}
const SOURCE:&str=include_str!("wipeout.hlsl");
pub fn compile(source:&str,entry:&str,target:&str)->std::result::Result<Vec<u8>,String> {
    let (name,model)=(format!("{entry}\0"),format!("{target}\0"));
    let (mut code,mut errors):(Option<ID3DBlob>,Option<ID3DBlob>)=(None,None);
    let bytes=|b:&ID3DBlob|unsafe {std::slice::from_raw_parts(b.GetBufferPointer().cast::<u8>(),b.GetBufferSize())}.to_vec();
    let result=unsafe {D3DCompile(source.as_ptr().cast(),source.len(),None,None,None::<&ID3DInclude>,PCSTR(name.as_ptr()),PCSTR(model.as_ptr()),0,0,&mut code,Some(&mut errors))};
    match (result,code) {
        (Ok(()),Some(code))=>Ok(bytes(&code)),
        (result,_)=>Err(format!("{entry}: {result:?} {}",errors.map(|e|String::from_utf8_lossy(&bytes(&e)).into_owned()).unwrap_or_default())),
    }
}
impl Shaders {
    pub fn compile()->std::result::Result<Self,String> {Self::from_source(&format!("{}{SOURCE}",hudhook::HDR_HLSL))}
    pub fn from_source(source:&str)->std::result::Result<Self,String> {
        let c=|entry,target|compile(source,entry,target);
        Ok(Self{plain:c("vs_plain","vs_5_0")?,copy:c("ps_copy","ps_5_0")?,mask_vs:c("vs_mask","vs_5_0")?,mask:c("ps_mask","ps_5_0")?,
            glow:c("ps_glow","ps_5_0")?,show_vs:c("vs_show","vs_5_0")?,show:c("ps_show","ps_5_0")?,cards:c("ps_cards","ps_5_0")?})
    }
}

/// 抓图的去处：四个机位的正常图（1–4，0 = 击杀瞬间）、染色标记、隐藏人物
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Slot {Shot(usize),Marker,Hidden}
/// 这一次 Present 要做的事，按字段顺序执行
#[derive(Default)]
pub struct Job {
    pub capture:Option<Slot>,
    /// 给第几个机位算遮罩：（机位，敌人的框，角色的框），框 = 中心与半宽高（占屏）
    pub mask:Option<(usize,[f32;4],[f32;4])>,
    /// 标记与隐藏两张是不是只画了人物、没有场景
    pub alone:bool,
    /// 画第几个机位、画面参数（与 wipeout::Look 相同的 32 个数）
    pub show:Option<(usize,[f32;32])>,
    /// 后台缓冲的信号（hudhook::Signal::code）
    pub signal:f32,
}

pub const READ:D3D12_RESOURCE_STATES=D3D12_RESOURCE_STATES(D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE.0|D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE.0);
const FORMAT:DXGI_FORMAT=DXGI_FORMAT_R8G8B8A8_UNORM;
const CONSTANTS:u32=32;
/// 贴图编号：0–4 画面，5 标记，6 隐藏，7–10 遮罩，11–14 光晕，15 总览
const MARKER:usize=5;const HIDDEN:usize=6;const MASK:usize=7;const GLOW:usize=11;const SHEET:usize=15;const TEXTURES:usize=16;
/// 描述符表（每张 4 个）：0–4 合成，5–8 遮罩，9–12 光晕，13 抓图，14 起逐张单看
const T_MASK:usize=5;const T_GLOW:usize=9;const T_GRAB:usize=13;const T_ONE:usize=14;const TABLES:usize=T_ONE+SHEET;
/// 总览图每格的大小（5 行 × 4 列：正常、标记、隐藏、遮罩）
const CELL:(u32,u32)=(480,270);

fn fail(text:&str)->Error {Error::new(HRESULT(0x8000_4005_u32 as i32),text)}
pub fn barrier(res:&ID3D12Resource,from:D3D12_RESOURCE_STATES,to:D3D12_RESOURCE_STATES)->D3D12_RESOURCE_BARRIER {
    D3D12_RESOURCE_BARRIER{Type:D3D12_RESOURCE_BARRIER_TYPE_TRANSITION,Flags:D3D12_RESOURCE_BARRIER_FLAG_NONE,Anonymous:D3D12_RESOURCE_BARRIER_0{
        Transition:ManuallyDrop::new(D3D12_RESOURCE_TRANSITION_BARRIER{
            // 只借用指针，不增减引用计数（ManuallyDrop，不会被释放）
            pResource:unsafe {std::mem::transmute_copy(res)},Subresource:D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,StateBefore:from,StateAfter:to})}}
}
fn heap(kind:D3D12_HEAP_TYPE)->D3D12_HEAP_PROPERTIES {D3D12_HEAP_PROPERTIES{Type:kind,CreationNodeMask:1,VisibleNodeMask:1,..Default::default()}}
pub unsafe fn texture(device:&ID3D12Device,w:u32,h:u32,format:DXGI_FORMAT,target:bool,state:D3D12_RESOURCE_STATES)->Result<ID3D12Resource> {
    let desc=D3D12_RESOURCE_DESC{Dimension:D3D12_RESOURCE_DIMENSION_TEXTURE2D,Width:u64::from(w),Height:h,DepthOrArraySize:1,MipLevels:1,Format:format,
        SampleDesc:DXGI_SAMPLE_DESC{Count:1,Quality:0},Layout:D3D12_TEXTURE_LAYOUT_UNKNOWN,
        Flags:if target {D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET}else{D3D12_RESOURCE_FLAG_NONE},..Default::default()};
    let clear=D3D12_CLEAR_VALUE{Format:format,Anonymous:D3D12_CLEAR_VALUE_0{Color:[0.0;4]}};
    let mut out:Option<ID3D12Resource>=None;
    unsafe {device.CreateCommittedResource(&heap(D3D12_HEAP_TYPE_DEFAULT),D3D12_HEAP_FLAG_NONE,&desc,state,target.then_some(&clear as *const _),&mut out)?;}
    out.ok_or_else(||fail("CreateCommittedResource"))
}
unsafe fn buffer(device:&ID3D12Device,size:u64,kind:D3D12_HEAP_TYPE,state:D3D12_RESOURCE_STATES)->Result<ID3D12Resource> {
    let desc=D3D12_RESOURCE_DESC{Dimension:D3D12_RESOURCE_DIMENSION_BUFFER,Width:size,Height:1,DepthOrArraySize:1,MipLevels:1,Format:DXGI_FORMAT_UNKNOWN,
        SampleDesc:DXGI_SAMPLE_DESC{Count:1,Quality:0},Layout:D3D12_TEXTURE_LAYOUT_ROW_MAJOR,..Default::default()};
    let mut out:Option<ID3D12Resource>=None;
    unsafe {device.CreateCommittedResource(&heap(kind),D3D12_HEAP_FLAG_NONE,&desc,state,None,&mut out)?;}
    out.ok_or_else(||fail("CreateCommittedResource"))
}
fn pitch(width:u32,bytes:u32)->u32 {(width*bytes).div_ceil(D3D12_TEXTURE_DATA_PITCH_ALIGNMENT)*D3D12_TEXTURE_DATA_PITCH_ALIGNMENT}
fn whole(res:&ID3D12Resource)->D3D12_TEXTURE_COPY_LOCATION {
    D3D12_TEXTURE_COPY_LOCATION{pResource:unsafe {std::mem::transmute_copy(res)},Type:D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,Anonymous:D3D12_TEXTURE_COPY_LOCATION_0{SubresourceIndex:0}}
}
fn linear(res:&ID3D12Resource,w:u32,h:u32,format:DXGI_FORMAT,bytes:u32)->D3D12_TEXTURE_COPY_LOCATION {
    D3D12_TEXTURE_COPY_LOCATION{pResource:unsafe {std::mem::transmute_copy(res)},Type:D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,Anonymous:D3D12_TEXTURE_COPY_LOCATION_0{
        PlacedFootprint:D3D12_PLACED_SUBRESOURCE_FOOTPRINT{Offset:0,Footprint:D3D12_SUBRESOURCE_FOOTPRINT{Format:format,Width:w,Height:h,Depth:1,RowPitch:pitch(w,bytes)}}}}
}

/// 一次演出用到的全部显存资源；演出结束、GPU 用完之后整个丢掉
pub struct Gpu {
    device:ID3D12Device,signature:ID3D12RootSignature,
    copy:ID3D12PipelineState,mask:ID3D12PipelineState,glow:ID3D12PipelineState,show:ID3D12PipelineState,cards:ID3D12PipelineState,
    views:ID3D12DescriptorHeap,targets:ID3D12DescriptorHeap,view_step:usize,target_step:usize,
    textures:Vec<ID3D12Resource>,grab:ID3D12Resource,word:ID3D12Resource,upload:ID3D12Resource,word_size:(u32,u32),word_ready:bool,
    readback:Option<ID3D12Resource>,
    /// 游戏画面尺寸、抓图的工作尺寸
    pub size:(u32,u32),pub work:(u32,u32),
}
impl Gpu {
    /// size：后台缓冲尺寸；view：它的颜色格式（与界面渲染一致）；word：大字距离场（宽、高、每像素两字节）
    pub unsafe fn new(device:&ID3D12Device,shaders:&Shaders,size:(u32,u32),view:DXGI_FORMAT,word:(u32,u32,&[u8]),sheet:bool)->Result<Self> {unsafe {
        // 4K 缩到 2560 宽，省显存；画面本来就在抖动撕裂，看不出差别
        let scale=(2560.0/size.0 as f32).min(1.0);let work=((size.0 as f32*scale).round() as u32,(size.1 as f32*scale).round() as u32);
        let small=((work.0/4).max(1),(work.1/4).max(1));
        let signature=root(device)?;
        let pso=|vs:&[u8],ps:&[u8],format|pipeline(device,&signature,vs,ps,format);
        let (copy,mask,glow,show,cards)=(pso(&shaders.plain,&shaders.copy,FORMAT)?,pso(&shaders.mask_vs,&shaders.mask,FORMAT)?,pso(&shaders.plain,&shaders.glow,FORMAT)?,pso(&shaders.show_vs,&shaders.show,view)?,pso(&shaders.plain,&shaders.cards,view)?);
        let views:ID3D12DescriptorHeap=device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC{Type:D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV,NumDescriptors:(TABLES*4) as u32,Flags:D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE,NodeMask:0})?;
        let targets:ID3D12DescriptorHeap=device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC{Type:D3D12_DESCRIPTOR_HEAP_TYPE_RTV,NumDescriptors:TEXTURES as u32,..Default::default()})?;
        let view_step=device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV) as usize;
        let target_step=device.GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV) as usize;
        let mut textures=Vec::with_capacity(TEXTURES);
        for i in 0..if sheet {TEXTURES}else{SHEET} {
            let (w,h)=if i==SHEET {(CELL.0*4,CELL.1*5)}else if i>=GLOW {small}else{work};
            textures.push(texture(device,w,h,FORMAT,true,READ)?);
        }
        let grab=texture(device,size.0,size.1,view,false,READ)?;
        let word_texture=texture(device,word.0,word.1,DXGI_FORMAT_R8G8_UNORM,false,D3D12_RESOURCE_STATE_COPY_DEST)?;
        let row=pitch(word.0,2);let upload=buffer(device,u64::from(row*word.1),D3D12_HEAP_TYPE_UPLOAD,D3D12_RESOURCE_STATE_GENERIC_READ)?;
        let mut at=std::ptr::null_mut();upload.Map(0,None,Some(&mut at))?;
        for y in 0..word.1 as usize {
            let line=&word.2[y*word.0 as usize*2..][..word.0 as usize*2];
            std::ptr::copy_nonoverlapping(line.as_ptr(),at.cast::<u8>().add(y*row as usize),line.len());
        }
        upload.Unmap(0,None);
        let readback=sheet.then(||buffer(device,u64::from(pitch(CELL.0*4,4)*CELL.1*5),D3D12_HEAP_TYPE_READBACK,D3D12_RESOURCE_STATE_COPY_DEST)).transpose()?;
        let base=targets.GetCPUDescriptorHandleForHeapStart().ptr;
        for (i,t) in textures.iter().enumerate() {device.CreateRenderTargetView(t,None,D3D12_CPU_DESCRIPTOR_HANDLE{ptr:base+i*target_step});}
        let gpu=Self{device:device.clone(),signature,copy,mask,glow,show,cards,views,targets,view_step,target_step,textures,grab,word:word_texture,upload,word_size:(word.0,word.1),word_ready:false,readback,size,work};
        let t=|i:usize|(&gpu.textures[i],FORMAT);let letters=(&gpu.word,DXGI_FORMAT_R8G8_UNORM);
        // 第 0 张（击杀瞬间）没有遮罩，绑第一个机位的占位，着色器里 masked=0 不会用到
        for s in 0..5 {let m=s.max(1)-1;gpu.table(s,[t(s),t(MASK+m),t(GLOW+m),letters]);}
        for s in 0..4 {gpu.table(T_MASK+s,[t(s+1),t(MARKER),t(HIDDEN),letters]);gpu.table(T_GLOW+s,[t(MASK+s),letters,letters,letters]);}
        gpu.table(T_GRAB,[(&gpu.grab,view),letters,letters,letters]);
        for i in 0..SHEET {gpu.table(T_ONE+i,[t(i),letters,letters,letters]);}
        Ok(gpu)
    }}
    unsafe fn table(&self,index:usize,items:[(&ID3D12Resource,DXGI_FORMAT);4]) {unsafe {
        let base=self.views.GetCPUDescriptorHandleForHeapStart().ptr+index*4*self.view_step;
        for (i,(res,format)) in items.into_iter().enumerate() {
            self.device.CreateShaderResourceView(res,Some(&D3D12_SHADER_RESOURCE_VIEW_DESC{Format:format,ViewDimension:D3D12_SRV_DIMENSION_TEXTURE2D,Shader4ComponentMapping:D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING,
                Anonymous:D3D12_SHADER_RESOURCE_VIEW_DESC_0{Texture2D:D3D12_TEX2D_SRV{MipLevels:1,..Default::default()}}}),D3D12_CPU_DESCRIPTOR_HANDLE{ptr:base+i*self.view_step});
        }
    }}
    fn target(&self,i:usize)->D3D12_CPU_DESCRIPTOR_HANDLE {D3D12_CPU_DESCRIPTOR_HANDLE{ptr:unsafe {self.targets.GetCPUDescriptorHandleForHeapStart()}.ptr+i*self.target_step}}
    unsafe fn pass(&self,list:&ID3D12GraphicsCommandList,pso:&ID3D12PipelineState,table:usize,target:D3D12_CPU_DESCRIPTOR_HANDLE,area:(u32,u32,u32,u32),constants:&[f32;32]) {unsafe {
        let (x,y,w,h)=area;
        list.OMSetRenderTargets(1,Some(&target),false,None);
        list.RSSetViewports(&[D3D12_VIEWPORT{TopLeftX:x as f32,TopLeftY:y as f32,Width:w as f32,Height:h as f32,MinDepth:0.0,MaxDepth:1.0}]);
        list.RSSetScissorRects(&[RECT{left:x as i32,top:y as i32,right:(x+w) as i32,bottom:(y+h) as i32}]);
        list.SetPipelineState(pso);
        list.SetGraphicsRoot32BitConstants(0,CONSTANTS,constants.as_ptr().cast(),0);
        list.SetGraphicsRootDescriptorTable(1,D3D12_GPU_DESCRIPTOR_HANDLE{ptr:self.views.GetGPUDescriptorHandleForHeapStart().ptr+(table*4*self.view_step) as u64});
        list.DrawInstanced(3,1,0,0);
    }}
    /// 画进自己的一张贴图（前后切换状态）
    unsafe fn draw_into(&self,list:&ID3D12GraphicsCommandList,pso:&ID3D12PipelineState,table:usize,to:usize,area:Option<(u32,u32,u32,u32)>,constants:&[f32;32]) {unsafe {
        let res=&self.textures[to];let desc=res.GetDesc();
        list.ResourceBarrier(&[barrier(res,READ,D3D12_RESOURCE_STATE_RENDER_TARGET)]);
        self.pass(list,pso,table,self.target(to),area.unwrap_or((0,0,desc.Width as u32,desc.Height)),constants);
        list.ResourceBarrier(&[barrier(res,D3D12_RESOURCE_STATE_RENDER_TARGET,READ)]);
    }}
    /// 录制这一帧的命令。target 进出都处于 RENDER_TARGET 状态，view 是它的渲染目标视图。
    /// sheet：顺手把抓到的图缩小拼进总览（排查用）
    pub unsafe fn record(&mut self,list:&ID3D12GraphicsCommandList,target:&ID3D12Resource,view:D3D12_CPU_DESCRIPTOR_HANDLE,job:&Job) {unsafe {
        let sheet=self.readback.is_some();
        list.SetDescriptorHeaps(&[Some(self.views.clone())]);
        list.SetGraphicsRootSignature(&self.signature);
        list.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        if !self.word_ready {
            self.word_ready=true;let (w,h)=self.word_size;
            list.CopyTextureRegion(&whole(&self.word),0,0,0,&linear(&self.upload,w,h,DXGI_FORMAT_R8G8_UNORM,2),None);
            list.ResourceBarrier(&[barrier(&self.word,D3D12_RESOURCE_STATE_COPY_DEST,READ)]);
        }
        let none=[0.0;32];
        let cell=|column:usize,row:usize|(column as u32*CELL.0,row as u32*CELL.1,CELL.0,CELL.1);
        if let Some(slot)=job.capture {
            list.ResourceBarrier(&[barrier(target,D3D12_RESOURCE_STATE_RENDER_TARGET,D3D12_RESOURCE_STATE_COPY_SOURCE),barrier(&self.grab,READ,D3D12_RESOURCE_STATE_COPY_DEST)]);
            list.CopyResource(&self.grab,target);
            list.ResourceBarrier(&[barrier(target,D3D12_RESOURCE_STATE_COPY_SOURCE,D3D12_RESOURCE_STATE_RENDER_TARGET),barrier(&self.grab,D3D12_RESOURCE_STATE_COPY_DEST,READ)]);
            let to=match slot {Slot::Shot(s)=>s,Slot::Marker=>MARKER,Slot::Hidden=>HIDDEN};
            let mut c=none;c[0]=job.signal;
            self.draw_into(list,&self.copy,T_GRAB,to,None,&c);
            if sheet&&slot==Slot::Shot(0) {self.draw_into(list,&self.copy,T_ONE,SHEET,Some(cell(0,4)),&none);}
        }
        if let Some((shot,foe,player))=job.mask {
            let mut c=none;c[2]=self.work.0 as f32/self.work.1 as f32;c[15]=f32::from(u8::from(job.alone));c[16..20].copy_from_slice(&foe);c[24..28].copy_from_slice(&player);
            self.draw_into(list,&self.mask,T_MASK+shot-1,MASK+shot-1,None,&c);
            self.draw_into(list,&self.glow,T_GLOW+shot-1,GLOW+shot-1,None,&c);
            if sheet {for (column,item) in [shot,MARKER,HIDDEN,MASK+shot-1].into_iter().enumerate() {self.draw_into(list,&self.copy,T_ONE+item,SHEET,Some(cell(column,shot-1)),&none);}}
        }
        if let Some((shot,look))=&job.show {
            // look[3] = 图卡编号，小于 0 是正片
            let pso=if look[3]>=0.0 {&self.cards}else{&self.show};
            let mut look=*look;look[0]=job.signal;
            self.pass(list,pso,*shot,view,(0,0,self.size.0,self.size.1),&look);
        }
    }}
    /// 把总览复制到可读内存；等 GPU 做完再调用 sheet()
    pub unsafe fn copy_sheet(&self,list:&ID3D12GraphicsCommandList)->bool {unsafe {
        let Some(readback)=&self.readback else{return false};
        let res=&self.textures[SHEET];
        list.ResourceBarrier(&[barrier(res,READ,D3D12_RESOURCE_STATE_COPY_SOURCE)]);
        list.CopyTextureRegion(&linear(readback,CELL.0*4,CELL.1*5,FORMAT,4),0,0,0,&whole(res),None);
        list.ResourceBarrier(&[barrier(res,D3D12_RESOURCE_STATE_COPY_SOURCE,READ)]);
        true
    }}
    /// 总览图：宽、高、RGB
    pub unsafe fn sheet(&self)->Result<(u32,u32,Vec<u8>)> {unsafe {
        let (w,h)=(CELL.0*4,CELL.1*5);let row=pitch(w,4) as usize;let mut at=std::ptr::null_mut();
        let readback=self.readback.as_ref().ok_or_else(||Error::from_hresult(HRESULT(0x80004005u32 as i32)))?;
        readback.Map(0,None,Some(&mut at))?;
        let mut out=Vec::with_capacity((w*h*3) as usize);
        for y in 0..h as usize {for p in std::slice::from_raw_parts(at.cast::<u8>().add(y*row),w as usize*4).chunks_exact(4) {out.extend_from_slice(&p[..3]);}}
        readback.Unmap(0,None);
        Ok((w,h,out))
    }}
}

pub unsafe fn root(device:&ID3D12Device)->Result<ID3D12RootSignature> {unsafe {
    let range=D3D12_DESCRIPTOR_RANGE{RangeType:D3D12_DESCRIPTOR_RANGE_TYPE_SRV,NumDescriptors:4,BaseShaderRegister:0,RegisterSpace:0,OffsetInDescriptorsFromTableStart:0};
    let params=[
        D3D12_ROOT_PARAMETER{ParameterType:D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS,Anonymous:D3D12_ROOT_PARAMETER_0{Constants:D3D12_ROOT_CONSTANTS{ShaderRegister:0,RegisterSpace:0,Num32BitValues:CONSTANTS}},ShaderVisibility:D3D12_SHADER_VISIBILITY_ALL},
        D3D12_ROOT_PARAMETER{ParameterType:D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE,Anonymous:D3D12_ROOT_PARAMETER_0{DescriptorTable:D3D12_ROOT_DESCRIPTOR_TABLE{NumDescriptorRanges:1,pDescriptorRanges:&range}},ShaderVisibility:D3D12_SHADER_VISIBILITY_ALL}];
    let sampler=D3D12_STATIC_SAMPLER_DESC{Filter:D3D12_FILTER_MIN_MAG_MIP_LINEAR,AddressU:D3D12_TEXTURE_ADDRESS_MODE_CLAMP,AddressV:D3D12_TEXTURE_ADDRESS_MODE_CLAMP,AddressW:D3D12_TEXTURE_ADDRESS_MODE_CLAMP,
        ComparisonFunc:D3D12_COMPARISON_FUNC_ALWAYS,BorderColor:D3D12_STATIC_BORDER_COLOR_TRANSPARENT_BLACK,ShaderVisibility:D3D12_SHADER_VISIBILITY_ALL,..Default::default()};
    let desc=D3D12_ROOT_SIGNATURE_DESC{NumParameters:2,pParameters:params.as_ptr(),NumStaticSamplers:1,pStaticSamplers:&sampler,Flags:D3D12_ROOT_SIGNATURE_FLAG_NONE};
    let mut blob:Option<ID3DBlob>=None;
    D3D12SerializeRootSignature(&desc,D3D_ROOT_SIGNATURE_VERSION_1_0,&mut blob,None)?;
    let blob=blob.ok_or_else(||fail("D3D12SerializeRootSignature"))?;
    device.CreateRootSignature(0,std::slice::from_raw_parts(blob.GetBufferPointer().cast::<u8>(),blob.GetBufferSize()))
}}
pub unsafe fn pipeline(device:&ID3D12Device,signature:&ID3D12RootSignature,vs:&[u8],ps:&[u8],format:DXGI_FORMAT)->Result<ID3D12PipelineState> {unsafe {
    let code=|b:&[u8]|D3D12_SHADER_BYTECODE{pShaderBytecode:b.as_ptr().cast(),BytecodeLength:b.len()};
    let mut desc=D3D12_GRAPHICS_PIPELINE_STATE_DESC{pRootSignature:std::mem::transmute_copy(signature),VS:code(vs),PS:code(ps),
        SampleMask:u32::MAX,PrimitiveTopologyType:D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE,NumRenderTargets:1,SampleDesc:DXGI_SAMPLE_DESC{Count:1,Quality:0},
        RasterizerState:D3D12_RASTERIZER_DESC{FillMode:D3D12_FILL_MODE_SOLID,CullMode:D3D12_CULL_MODE_NONE,DepthClipEnable:true.into(),..Default::default()},..Default::default()};
    desc.RTVFormats[0]=format;desc.BlendState.RenderTarget[0].RenderTargetWriteMask=D3D12_COLOR_WRITE_ENABLE_ALL.0 as u8;
    device.CreateGraphicsPipelineState(&desc)
}}

use std::sync::atomic::{AtomicUsize,Ordering};
use hudhook::{RenderContext,imgui::{DrawListMut,ImColor32,TextureId}};
static TEXTURES:[AtomicUsize;ASSETS.len()]=[const {AtomicUsize::new(usize::MAX)};ASSETS.len()];
fn texture(index:usize)->Option<TextureId> {Some(TEXTURES[index].load(Ordering::Relaxed)).filter(|&id|id!=usize::MAX).map(TextureId::new)}
/// scene-assets 下的贴图（不含扩展名）与尺寸；职业插画放在 class-art，其余在 oath-art
/// HansFix 死瞳（6）与愚者（7）的插画各自单独一张（512 × 512，和图集里每格一样大）
/// 最后两张是详情页的饰件图集与石纹（中性银色，按品质着色），所有雕花按钮也用它们
pub const ASSETS:[(&str,u32,u32);10]=[("oath-art/cards",1254,1254),("oath-art/background",1672,941),("oath-art/button",2172,724),("class-art/classes",1536,1024),("class-art/deadeye",512,512),
    ("inscription-art/reliquary",1672,941),("inscription-art/amber",380,363),("class-art/fool",512,512),
    ("reward-art/detail-ornaments",1536,1280),("reward-art/detail-stone",1024,576)];
pub fn reliquary()->Option<(TextureId,TextureId)> { Some((texture(5)?,texture(6)?)) }
pub fn initialize(renderer:&mut dyn RenderContext) {
    for (index,(name,w,h)) in ASSETS.into_iter().enumerate() {
        TEXTURES[index].store(usize::MAX,Ordering::Relaxed);
        let path=crate::LOG_PATH.with_file_name("scene-assets").join(format!("{name}.rgba"));
        match std::fs::read(path) {
            Ok(data) if data.len()==w as usize*h as usize*4=>match renderer.load_texture(&data,w,h) {
                Ok(id)=>TEXTURES[index].store(id.id(),Ordering::Relaxed),
                Err(e)=>crate::log(format!("Oath texture upload failed: {name}: {e:?}")),
            },
            _=>crate::log(format!("Oath texture missing or invalid: {name}")),
        }
    }
}
pub fn ready()->bool {(0..4).all(|i|texture(i).is_some())}
/// 这个职业有没有插画：前六个在图集里，死瞳（6）与愚者（7）要单独那张载入成功
pub fn has_class_art(index:usize)->bool {ready()&&(index<6||index==6&&texture(4).is_some()||index==7&&texture(7).is_some())}
fn image(draw:&DrawListMut<'_>,index:usize,min:[f32;2],max:[f32;2],uv:([f32;2],[f32;2]),light:u8) {image_alpha(draw,index,min,max,uv,light,255);}
fn image_alpha(draw:&DrawListMut<'_>,index:usize,min:[f32;2],max:[f32;2],uv:([f32;2],[f32;2]),light:u8,alpha:u8) {
    let Some(id)=texture(index) else{return;};
    draw.add_image(id,min,max).uv_min(uv.0).uv_max(uv.1).col(ImColor32::from_rgba(light,light,light,alpha)).build();
}
pub fn background(draw:&DrawListMut<'_>,size:[f32;2]) {
    let ratio=size[0]/size[1];let native=1672.0/941.0;
    let uv=if ratio>native {let d=(1.0-native/ratio)*0.5;([0.0,d],[1.0,1.0-d])}else{let d=(1.0-ratio/native)*0.5;([d,0.0],[1.0-d,1.0])};
    image(draw,1,[0.0,0.0],size,uv,255);
}
/// 誓约卡插画：3 列 × 2 行图集中的第 kind 幅，可以半透明（入场 / 离场动画用）
pub fn card_alpha(draw:&DrawListMut<'_>,kind:usize,min:[f32;2],max:[f32;2],light:u8,alpha:u8) {
    let kind=kind%6;
    let col=(kind%3) as f32;let row=(kind/3) as f32;
    image_alpha(draw,0,min,max,([(col+0.005)/3.0,(row+0.003)/2.0],[(col+0.995)/3.0,(row+0.997)/2.0]),light,alpha);
}
/// 职业插画：3 列 × 2 行图集中的第 index 幅，按目标区域的宽高比从顶部裁切（人物在画面上部）；zoom 大于 1 时向中心推近
pub fn class_art(draw:&DrawListMut<'_>,index:usize,min:[f32;2],max:[f32;2],light:u8,zoom:f32) {
    let aspect=(max[0]-min[0])/(max[1]-min[1]).max(1.0);
    // 每格是正方形：宽于方形时裁掉上下，否则裁掉左右
    let (w,h)=if aspect>=1.0 {(1.0,1.0/aspect)}else{(aspect,1.0)};
    let (w,h)=(w/zoom.max(1.0),h/zoom.max(1.0));
    let (u,v)=((1.0-w)*0.5,(1.0-h)*0.3);
    if index==6 {image(draw,4,min,max,([u,v],[u+w,v+h]),light);return;}
    if index==7 {image(draw,7,min,max,([u,v],[u+w,v+h]),light);return;}
    let (col,row)=((index%3) as f32,((index/3)%2) as f32);
    image(draw,3,min,max,([(col+u)/3.0,(row+v)/2.0],[(col+u+w)/3.0,(row+v+h)/2.0]),light);
}
pub fn button(draw:&DrawListMut<'_>,min:[f32;2],max:[f32;2],light:u8) {button_alpha(draw,min,max,light,255);}
/// 饰件图集与石纹
pub fn ornaments()->Option<(TextureId,TextureId)> {Some((texture(8)?,texture(9)?))}
/// 图集里的小雕星：x、y、宽、高
pub const STAR:[f32;4]=[1152.0,112.0,64.0,54.0];
pub const ATLAS:[f32;2]=[1536.0,1280.0];
/// 暖金，按钮的默认颜色
pub const METAL_GOLD:[f32;4]=[1.0,0.83,0.50,1.0];
/// 同 button，可以半透明（入场 / 离场动画用）
pub fn button_alpha(draw:&DrawListMut<'_>,min:[f32;2],max:[f32;2],light:u8,alpha:u8) {button_metal(draw,min,max,light,alpha,METAL_GOLD);}
/// 石纹底、双细线、两端雕星的按钮，metal 为金属颜色。light：240 以上为悬停，150 以下为不可用。
/// 新素材缺失时退回原来的整张贴图
pub fn button_metal(draw:&DrawListMut<'_>,min:[f32;2],max:[f32;2],light:u8,alpha:u8,metal:[f32;4]) {
    if let Some((atlas,stone))=ornaments() {
        let (hover,disabled)=(light>=240,light<150);let fade=f32::from(alpha)/255.0;
        let metal=if disabled {let g=(metal[0]+metal[1]+metal[2])/3.0*0.62;[g,g,g,1.0]}else{metal};
        let color=|c:[f32;3],a:f32|ImColor32::from_rgba((c[0]*255.0) as u8,(c[1]*255.0) as u8,(c[2]*255.0) as u8,(a*fade*255.0) as u8);
        let glow=|a:f32|color([metal[0],metal[1],metal[2]],a);
        let (w,h)=(max[0]-min[0],max[1]-min[1]);let unit=h/46.0;let thin=unit.max(1.0);
        let line=if hover{1.0}else if disabled{0.5}else{0.78};
        draw.add_rect(min,max,color([0.028,0.027,0.025],0.96)).filled(true).build();
        // 取底纹左上较亮的一条，按比例裁切不压扁
        let warm=[0,1,2].map(|i|0.35+0.65*metal[i]);
        draw.add_image(stone,min,max).uv_min([0.02,0.12]).uv_max([0.30,(0.12+0.28*h/w.max(1.0)*1024.0/576.0).min(1.0)]).col(color(warm,if hover{0.72}else if disabled{0.35}else{0.48})).build();
        let middle=(min[0]+max[0])*0.5;let (lit,clear)=(glow(if hover{0.24}else if disabled{0.0}else{0.05}),glow(0.0));
        draw.add_rect_filled_multicolor(min,[middle,max[1]],clear,lit,lit,clear);
        draw.add_rect_filled_multicolor([middle,min[1]],max,lit,clear,clear,lit);
        draw.add_rect(min,max,glow(line)).thickness(1.3*thin).build();
        let p=4.0*unit;draw.add_rect([min[0]+p,min[1]+p],[max[0]-p,max[1]-p],glow(0.32*line)).thickness(0.8*thin).build();
        // 窄按钮（种子键盘）不带雕星
        if w<h*3.0 {return;}
        let (sw,cy)=(h*0.40,(min[1]+max[1])*0.5);let sh=sw*STAR[3]/STAR[2];
        for x in [min[0],max[0]] {
            draw.add_image(atlas,[x-sw,cy-sh],[x+sw,cy+sh]).uv_min([STAR[0]/ATLAS[0],STAR[1]/ATLAS[1]]).uv_max([(STAR[0]+STAR[2])/ATLAS[0],(STAR[1]+STAR[3])/ATLAS[1]]).col(glow(if disabled{0.6}else{1.0})).build();
        }
        return;
    }
    image_alpha(draw,2,min,max,([0.0,0.20],[1.0,0.80]),light,alpha);
}
#[cfg(test)]
pub fn preview(){for (i,t) in TEXTURES.iter().enumerate(){t.store(if i<5||i==7 {200000+i}else{200010+i},Ordering::Relaxed);}}
#[test]
fn generated_texture_dimensions_are_valid() {
    for (name,w,h) in ASSETS {
        let bytes=std::fs::read(format!("../scene-assets/{name}.rgba")).unwrap();
        assert_eq!(bytes.len(),w as usize*h as usize*4);
    }
}

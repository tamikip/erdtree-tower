//! 奖励详情页：左侧图标与数值（攻击力 / 减伤画成条），右侧词条、战技与物品说明分节显示。
//! 坐标按 1600×900 画布乘 scale；说明先整段翻译再拆行（翻译表按整段收录）。
use super::*;
use hudhook::imgui::DrawListMut;

const GOLD:[f32;4]=[0.91,0.79,0.53,1.0];
const INK:[f32;4]=[0.90,0.87,0.79,1.0];
const MUTED:[f32;4]=[0.66,0.63,0.56,1.0];
const BRIGHT:[f32;4]=[1.0,0.93,0.72,1.0];
const WIDTH:f32=1360.0;
const LEFT:f32=420.0;

/// 饰件图集与底纹（scene-builder/detail_art.py 生成）。素材是中性银色，按品质着色；缺失时退回线条画法
#[derive(Clone,Copy)]
pub(super) struct Art {pub ornaments:TextureId,pub stone:TextureId}
use crate::oath_art::{ATLAS,STAR};
/// 图集里的位置：x、y、宽、高
type Cell=[f32;4];
const RING:Cell=[0.0,0.0,800.0,800.0];
const CORNER:Cell=[816.0,0.0,320.0,320.0];
const EDGE_TOP:Cell=[1160.0,0.0,16.0,100.0];
const EDGE_LEFT:Cell=[1200.0,8.0,100.0,16.0];
const CREST:Cell=[816.0,336.0,704.0,268.0];
const DIVIDER:Cell=[0.0,816.0,1536.0,232.0];
/// 小节标题：左端的花饰，和右边渐隐的长线（横向可拉伸）
const FLOURISH:Cell=[0.0,1064.0,236.0,184.0];
const LINE:Cell=[236.0,1064.0,1290.0,184.0];
impl Art {
    fn sprite(&self,draw:&DrawListMut<'_>,cell:Cell,min:[f32;2],max:[f32;2],flip:[bool;2],color:ImColor32) {
        let (mut a,mut b)=([(cell[0]+0.5)/ATLAS[0],(cell[1]+0.5)/ATLAS[1]],[(cell[0]+cell[2]-0.5)/ATLAS[0],(cell[1]+cell[3]-0.5)/ATLAS[1]]);
        for k in 0..2 {if flip[k] {std::mem::swap(&mut a[k],&mut b[k]);}}
        draw.add_image(self.ornaments,min,max).uv_min(a).uv_max(b).col(color).build();
    }
    /// 以 center 为中心、宽 width 画一件饰物，高度按原比例
    fn centered(&self,draw:&DrawListMut<'_>,cell:Cell,center:[f32;2],width:f32,color:ImColor32) {
        let (w,h)=(width*0.5,width*0.5*cell[3]/cell[2]);
        self.sprite(draw,cell,[center[0]-w,center[1]-h],[center[0]+w,center[1]+h],[false;2],color);
    }
    /// 雕花边框：四角不变形，四边拉伸；边框的外线落在 min..max 上，星芒略微伸出去
    fn frame(&self,draw:&DrawListMut<'_>,min:[f32;2],max:[f32;2],k:f32,color:ImColor32) {
        let (out,side,band)=(36.0*k,320.0*k,100.0*k);
        let (x0,y0,x1,y1)=(min[0]-out,min[1]-out,max[0]+out,max[1]+out);
        for (right,bottom) in [(false,false),(true,false),(false,true),(true,true)] {
            let (x,y)=(if right{x1-side}else{x0},if bottom{y1-side}else{y0});
            self.sprite(draw,CORNER,[x,y],[x+side,y+side],[right,bottom],color);
        }
        self.sprite(draw,EDGE_TOP,[x0+side,y0],[x1-side,y0+band],[false,false],color);
        self.sprite(draw,EDGE_TOP,[x0+side,y1-band],[x1-side,y1],[false,true],color);
        self.sprite(draw,EDGE_LEFT,[x0,y0+side],[x0+band,y1-side],[false,false],color);
        self.sprite(draw,EDGE_LEFT,[x1-band,y0+side],[x1,y1-side],[true,false],color);
    }
}
/// 金属的颜色：品质色里掺一点白，保住高光。传说的文字色偏黄绿，乘到灰色金属上发闷，换成暖金
fn metal(tier:usize)->[f32;4] {
    if tier>=3 {return crate::oath_art::METAL_GOLD;}
    let c=rarity_color(tier);[c[0]*0.86+0.14,c[1]*0.86+0.14,c[2]*0.86+0.14,1.0]
}

#[derive(Clone,Debug,PartialEq)]
pub(super) struct Bar {pub label:&'static str,pub value:f32,pub percent:bool,color:[f32;3]}
/// 从属性文字里拆出来的数值条、键值与备注
#[derive(Clone,Debug,Default,PartialEq)]
pub(super) struct Stats {pub bars:Vec<Bar>,pub facts:Vec<(String,String)>,pub notes:Vec<String>}

const ELEMENTS:[(&str,&str,[f32;3]);5]=[("物理","物理",[0.80,0.79,0.76]),("魔力","魔力",[0.42,0.62,0.98]),("火","火焰",[0.98,0.50,0.25]),("雷","雷电",[0.98,0.84,0.34]),("","神圣",[0.98,0.92,0.66])];
fn element(label:&str)->Option<(&'static str,[f32;3])> {
    if label=="圣"||label=="神圣" {return Some((ELEMENTS[4].1,ELEMENTS[4].2));}
    ELEMENTS[..4].iter().find(|e|label==e.0||label==e.1).map(|e|(e.1,e.2))
}
fn bars(line:&str)->Option<Vec<Bar>> {
    let parts:Vec<_>=line.split('\u{3000}').filter(|p|!p.trim().is_empty()).collect();
    if parts.len()<5 {return None;}
    parts.iter().map(|part| {
        let (label,value)=part.trim().rsplit_once(' ')?;
        let (label,color)=element(label.trim_end_matches("减伤"))?;
        Some(Bar{label,value:value.trim_end_matches('%').parse().ok()?,percent:value.ends_with('%'),color})
    }).collect()
}
/// info 里已经有的行不再重复
pub(super) fn stats(text:&str,info:&str)->Stats {
    let mut out=Stats::default();
    for line in text.lines().map(str::trim).filter(|l|!l.is_empty()) {
        if let Some(found)=bars(line) {out.bars=found;continue;}
        // “基础攻击力（……）：”是下面一行数值的标题，数值条自带标题
        if line.ends_with('：') {continue;}
        if info.lines().any(|l|l.trim()==line)||line.starts_with("主词条：") {continue;}
        match line.split_once('：') {
            Some((key,value)) if key.chars().count()<=10=>out.facts.push((key.into(),value.into())),
            _=>out.notes.push(line.into()),
        }
    }
    out
}
/// “效果”一节的内容：补正组合在左侧属性里；没有词条的防具简介就是属性原文，也不重复写
pub(super) fn effects(info:&str,stats:&str)->String {
    let info=info.strip_prefix(stats).filter(|_|!stats.trim().is_empty()).unwrap_or(info);
    info.lines().filter(|l|!l.trim_start().starts_with("补正组合：")).collect::<Vec<_>>().join("\n").trim().to_owned()
}
/// 物品说明里去掉“效果”一节已经写过的行
pub(super) fn lore(caption:&str,info:&str)->String {
    let known:Vec<_>=info.lines().map(str::trim).filter(|l|!l.is_empty()).collect();
    let mut out:Vec<&str>=Vec::new();
    for line in caption.lines() {
        if known.contains(&line.trim()) {continue;}
        if line.trim().is_empty()&&out.last().is_none_or(|l|l.trim().is_empty()) {continue;}
        out.push(line);
    }
    out.join("\n").trim().to_owned()
}
/// 战技名与说明（都已翻译）；变身形态的四个技能没有总名，返回空名字
pub(super) fn skill(text:&str)->(String,String) {
    let translated=crate::i18n::t(text.trim());
    let lines:Vec<_>=translated.lines().collect();
    if text.lines().next().is_some_and(|l|l.contains('：')) {return (String::new(),translated.clone());}
    let repeated=text.trim().lines().nth(1).is_some_and(|l|l.starts_with("战技："));
    let body=lines.iter().skip(if repeated{2}else{1}).copied().collect::<Vec<_>>().join("\n");
    (lines.first().copied().unwrap_or("").to_owned(),body.trim().to_owned())
}
/// 一行拆成普通文字与数值（“+12%”“-4”“30 秒”里的数字），数值用亮色
pub(super) fn numbers(line:&str)->Vec<(bool,&str)> {
    let mut out=Vec::new();let mut start=0;let mut number=false;let mut previous=' ';
    let chars:Vec<(usize,char)>=line.char_indices().collect();
    for (i,&(at,ch)) in chars.iter().enumerate() {
        let next=chars.get(i+1).is_some_and(|c|c.1.is_ascii_digit());
        let inside=ch.is_ascii_digit()&&(number||!previous.is_ascii_alphabetic())
            ||number&&(ch=='%'||ch=='.'&&next)
            ||!number&&matches!(ch,'+'|'-')&&next&&!previous.is_ascii_alphanumeric();
        if inside!=number {if at>start {out.push((number,&line[start..at]));}start=at;number=inside;}
        previous=ch;
    }
    if start<line.len() {out.push((number,&line[start..]));}
    out
}
fn color(c:[f32;4],a:f32,ui:&Ui)->ImColor32 {ImColor32::from_rgba((c[0]*255.0) as u8,(c[1]*255.0) as u8,(c[2]*255.0) as u8,(a.clamp(0.0,1.0)*ui.clone_style().alpha*255.0) as u8)}
fn diamond(draw:&DrawListMut<'_>,x:f32,y:f32,r:f32,color:ImColor32) {
    draw.add_polyline(vec![[x,y-r],[x+r,y],[x,y+r],[x-r,y]],color).filled(true).build();
}
/// 在窗口内坐标 (x,y) 起画一段换行文字，返回高度；highlight 时数字用亮色
fn paragraph(ui:&Ui,x:f32,y:f32,width:f32,text:&str,ink:[f32;4],highlight:bool)->f32 {
    let step=ui.text_line_height()*1.28;let measure=|t:&str|ui.calc_text_size(t)[0];
    let lines=crate::fancy_text::wrap_lines(text,width,measure);
    let mut down=0.0;
    for line in &lines {
        // 空行只留半行
        if line.trim().is_empty() {down+=step*0.45;continue;}
        let mut at=x;
        for (number,part) in if highlight {numbers(line)}else{vec![(false,line.as_str())]} {
            ui.set_cursor_pos([at,y+down]);ui.text_colored(if number{BRIGHT}else{ink},part);at+=measure(part);
        }
        down+=step;
    }
    down
}
/// 小节标题：左端花饰，金字压在向右渐隐的雕线上方
fn heading(ui:&Ui,art:Option<Art>,x:f32,y:f32,width:f32,text:&str,scale:f32)->f32 {
    ui.set_window_font_scale(scale*1.12);
    let text=label(text);let size=ui.calc_text_size(&text);
    let origin=ui.window_pos();let (ox,oy)=(origin[0]-ui.scroll_x()+x,origin[1]-ui.scroll_y()+y);
    let used={
        let draw=ui.get_window_draw_list();
        if let Some(art)=art {
            // 原图里雕线在第 88 行；花饰按 k 缩小，长线只在横向拉伸
            let k=0.235*scale;let line=oy+size[1]+4.0*scale;let (top,bottom)=(line-88.0*k,line+96.0*k);let end=FLOURISH[2]*k;
            let c=color(metal(3),0.92,ui);
            art.sprite(&draw,FLOURISH,[ox,top],[ox+end,bottom],[false;2],c);
            art.sprite(&draw,LINE,[ox+end,top],[ox+width,bottom],[false;2],c);
        } else {
            let cy=oy+size[1]*0.5;diamond(&draw,ox+6.0*scale,cy,5.0*scale,color(GOLD,0.95,ui));
            let (from,to)=(ox+80.0*scale+size[0],ox+width);
            if to>from {draw.add_rect_filled_multicolor([from,cy],[to,cy+1.0_f32.max(scale)],color(GOLD,0.5,ui),color(GOLD,0.0,ui),color(GOLD,0.0,ui),color(GOLD,0.5,ui));}
        }
        size[1]+24.0*scale
    };
    ui.set_cursor_pos([x+62.0*scale,y]);ui.text_colored(GOLD,&text);
    ui.set_window_font_scale(scale);
    used
}
/// 一页详情的内容
pub(super) struct Page<'a> {
    pub title:String,pub category:String,pub tier:usize,pub icon:Option<TextureId>,
    pub info:String,pub caption:&'a str,pub stats:&'a str,pub skill:&'a str,
    /// 词条装备：每行是一条独立词条，逐条列出；其他奖励的说明是一整段
    pub listed:bool,
    /// 直接生效、不进背包的奖励
    pub run_only:bool,
    /// 变身形态：技能与连段另有小节名
    pub form:bool,
}
impl Page<'_> {
    /// 只有一段效果、没有其他内容：效果用大一号的字
    fn brief(&self)->bool {self.caption.trim().is_empty()&&self.stats.trim().is_empty()&&self.skill.trim().is_empty()}
}
/// 面板随内容变高，到 MAX_HEIGHT 为止，再长就滚动
const MIN_HEIGHT:f32=500.0;
const MAX_HEIGHT:f32=748.0;
/// 左栏数值从这里开始
const STATS_TOP:f32=380.0;
/// 右栏文字从这里开始：上面是名字、类别与分隔饰线
const TEXT_TOP:f32=162.0;
const RING_Y:f32=196.0;
pub(super) struct Frame {pub top:f32,pub bottom:f32,/** 下一帧该用的高度（画布坐标） */pub height:f32,/** 内容放不下，可以滚动 */pub scrolls:bool}
/// 英文翻译表里有些词是句中用的小写，作标签时首字母大写
fn label(text:&str)->String {
    let text=crate::i18n::t(text);let mut c=text.chars();
    c.next().map_or(String::new(),|first|first.to_uppercase().chain(c).collect())
}
/// 上下沿是屏幕像素，按钮画在下沿之外；height 是上一帧量出的高度
pub(super) fn draw(ui:&Ui,page:&Page,art:Option<Art>,selected:usize,scale:f32,scroll:f32,fresh:bool,height:f32)->Frame {
    let size=ui.io().display_size;let time=ui.time() as f32;
    // 光晕与底色用金属色，文字仍用品质色
    let tint=rarity_color(page.tier);let glow=metal(page.tier);let s=scale;
    let left=(size[0]-WIDTH*s)*0.5;let right=left+WIDTH*s;
    let height=height.clamp(MIN_HEIGHT,MAX_HEIGHT);
    // 下面留出按钮，面板整体略微靠上；高度变化时上下一起收
    let top=size[1]*0.5-(height*0.5+22.0)*s;let bottom=top+height*s;
    let middle=left+LEFT*s;let x0=40.0;let wide=WIDTH-LEFT-x0*2.0;
    let center=[left+LEFT*0.5*s,top+RING_Y*s];
    {
        let draw=ui.get_window_draw_list();let thin=1.0_f32.max(s);
        // 品质色的外发光
        for ring in (1..=10).rev() {
            let d=ring as f32*4.0*s;
            draw.add_rect([left-d,top-d],[right+d,bottom+d],color(glow,0.018,ui)).filled(true).rounding(d).build();
        }
        draw.add_rect([left,top],[right,bottom],color([0.028,0.027,0.025,1.0],0.985,ui)).filled(true).build();
        if let Some(art)=art {
            // 底纹按品质着色，上下按面板高度裁切，不拉扁
            let m=metal(page.tier);let warm=[0.35+0.65*m[0],0.35+0.65*m[1],0.35+0.65*m[2],1.0];
            draw.add_image(art.stone,[left,top],[right,bottom]).uv_min([0.0,0.0]).uv_max([1.0,(height/MAX_HEIGHT).min(1.0)]).col(color(warm,0.92,ui)).build();
        }
        // 左栏一层品质色，图标背后一团柔光
        let (c,d)=(color(glow,0.10,ui),color(glow,0.0,ui));
        draw.add_rect_filled_multicolor([left,top],[middle,bottom],c,d,d,c);
        let breath=0.85+0.15*(time*1.5).sin();
        for ring in (1..=16).rev() {draw.add_circle(center,ring as f32*9.5*s,color(glow,0.022*breath,ui)).filled(true).num_segments(56).build();}
        let half=(top+bottom)*0.5;
        draw.add_rect_filled_multicolor([middle,top+40.0*s],[middle+thin,half],color(GOLD,0.0,ui),color(GOLD,0.0,ui),color(GOLD,0.42,ui),color(GOLD,0.42,ui));
        draw.add_rect_filled_multicolor([middle,half],[middle+thin,bottom-40.0*s],color(GOLD,0.42,ui),color(GOLD,0.42,ui),color(GOLD,0.0,ui),color(GOLD,0.0,ui));
        // 史诗、传说：左栏里稀疏上浮的光尘
        if page.tier>=2 {
            for n in 0..if page.tier>=3{16u32}else{9} {
                let r=|k:u32|{let mut v=n.wrapping_mul(0x9E37_79B1)^k.wrapping_mul(0x85EB_CA77);v^=v>>15;v=v.wrapping_mul(0x2C1B_3C6D);v^=v>>12;(v&0xffff) as f32/65535.0};
                let life=(time*(0.04+0.04*r(1))+r(2)).fract();let fade=(std::f32::consts::PI*life).sin();
                let (x,y)=(left+(40.0+(LEFT-80.0)*r(3)+(time*0.6+n as f32).sin()*6.0)*s,center[1]+(190.0-380.0*life)*s);
                draw.add_circle([x,y],3.6*s,color(glow,0.12*fade,ui)).filled(true).build();
                draw.add_circle([x,y],(0.8+0.8*r(4))*s,color(BRIGHT,0.8*fade,ui)).filled(true).build();
            }
        }
        if let Some(art)=art {
            let silver=color(metal(page.tier),1.0,ui);
            art.centered(&draw,RING,center,356.0*s,silver);
            art.centered(&draw,CREST,[(left+right)*0.5,top-17.0*s],176.0*s,silver);
            art.frame(&draw,[left,top],[right,bottom],0.37*s,silver);
        } else {
            draw.add_rect([left,top],[right,bottom],color(tint,0.75,ui)).thickness(1.4*s).build();
            for (x,y) in [(left,top),(right,top),(left,bottom),(right,bottom)] {diamond(&draw,x,y,7.0*s,color(tint,1.0,ui));}
            draw.add_circle(center,138.0*s,color(tint,0.55,ui)).thickness(1.4*s).num_segments(72).build();
        }
        if let Some(texture)=page.icon {
            let r=98.0*s;draw.add_image(texture,[center[0]-r,center[1]-r],[center[0]+r,center[1]+r]).col(color([1.0;4],1.0,ui)).build();
        }
    }
    // 名字、类别与分隔饰线
    {
        let font=crate::fancy_text::title_font().map(|f|ui.push_font(f));
        ui.set_window_font_scale(s*if font.is_some(){1.28}else{1.9});
        // 右边留给候选小图标
        let mut px=ui.current_font_size();let room=(wide-270.0)*s;
        let width=crate::fancy_text::measure(&page.title,px);if width>room {px*=room/width;}
        let origin=ui.window_pos();
        crate::fancy_text::quality_name(crate::fancy_text::Layer::Window,origin[0]+middle+x0*s,origin[1]+top+(40.0+(41.0-px/s).max(0.0)*0.5)*s,px,&page.title,[tint[0],tint[1],tint[2],ui.clone_style().alpha],page.tier,0.0,time);
        if let Some(font)=font {font.pop();}
        ui.set_window_font_scale(s*0.98);
        ui.set_cursor_pos([middle+x0*s,top+91.0*s]);ui.text_colored(MUTED,crate::i18n::t(&page.category));
        if let Some(art)=art {art.centered(&ui.get_window_draw_list(),DIVIDER,[middle+(x0+wide*0.5)*s,top+134.0*s],wide*0.86*s,color(metal(page.tier),0.95,ui));}
    }
    let parsed=stats(page.stats,&page.info);
    let column=LEFT-88.0;
    let _clear=ui.push_style_color(StyleColor::ChildBg,[0.0;4]);
    let _bar=[ui.push_style_color(StyleColor::ScrollbarBg,[0.0;4]),ui.push_style_color(StyleColor::ScrollbarGrab,[0.55,0.47,0.30,0.55]),
        ui.push_style_color(StyleColor::ScrollbarGrabHovered,[0.75,0.64,0.40,0.8]),ui.push_style_color(StyleColor::ScrollbarGrabActive,[0.9,0.78,0.5,0.9])];
    let _narrow=ui.push_style_var(StyleVar::ScrollbarSize(6.0*s));
    let _pad=ui.push_style_var(StyleVar::WindowPadding([0.0,0.0]));
    // 子窗口的字号会再乘父窗口的字号：父级固定成常数，不然大屏上字偏大、小屏上偏小
    ui.set_window_font_scale(1.14);
    ui.set_cursor_pos([left+44.0*s,top+STATS_TOP*s]);
    let roll=|ui:&Ui| {
        if fresh {ui.set_scroll_y(0.0);}
        else if scroll!=0.0 {ui.set_scroll_y((ui.scroll_y()+scroll*80.0*s).clamp(0.0,ui.scroll_max_y()));}
    };
    let (mut stats_height,mut scrolls)=(0.0,false);
    ui.child_window(format!("reward-stats-{selected}")).size([(column+12.0)*s,(height-STATS_TOP-50.0)*s]).build(|| {
        ui.set_window_font_scale(s);roll(ui);
        let mut y=0.0;
        if !parsed.bars.is_empty() {
            let percent=parsed.bars[0].percent;
            y+=heading(ui,art,0.0,y,column*s,if percent{"减伤"}else{"基础攻击力"},s);
            let full=parsed.bars.iter().map(|b|b.value).fold(if percent{10.0}else{150.0},f32::max);
            for bar in &parsed.bars {
                ui.set_window_font_scale(s*0.9);let h=ui.text_line_height();let dim=bar.value<=0.0;
                ui.set_cursor_pos([0.0,y]);ui.text_colored(if dim{[0.42,0.40,0.36,1.0]}else{INK},label(bar.label));
                let value=if percent {format!("{}%",bar.value)}else{format!("{}",bar.value)};
                ui.set_cursor_pos([column*s-ui.calc_text_size(&value)[0],y]);ui.text_colored(if dim{[0.42,0.40,0.36,1.0]}else{BRIGHT},&value);
                let origin=ui.window_pos();let draw=ui.get_window_draw_list();let oy=origin[1]-ui.scroll_y()+y+h*0.5;
                let (from,to)=(origin[0]+84.0*s,origin[0]+(column-58.0)*s);let half=4.5*s;
                // 凹槽：暗底、细边，填充一端亮，末端一颗小菱形
                draw.add_rect([from,oy-half],[to,oy+half],color([0.0,0.0,0.0,1.0],0.55,ui)).filled(true).build();
                draw.add_rect([from,oy-half],[to,oy+half],color(GOLD,if dim{0.12}else{0.34},ui)).thickness(1.0_f32.max(s)).build();
                if !dim {
                    let inset=2.0*s;let end=from+inset+(to-from-inset*2.0)*(bar.value/full).clamp(0.03,1.0);let c=[bar.color[0],bar.color[1],bar.color[2],1.0];
                    draw.add_rect_filled_multicolor([from+inset,oy-half+inset],[end,oy+half-inset],color(c,0.35,ui),color(c,1.0,ui),color(c,1.0,ui),color(c,0.35,ui));
                    diamond(&draw,end,oy,5.5*s,color(c,1.0,ui));diamond(&draw,end,oy,2.6*s,color([1.0;4],0.9,ui));
                }
                y+=h+5.0*s;
            }
            y+=7.0*s;
        }
        let mut facts=parsed.facts.clone();
        if page.run_only {facts.push(("持续".into(),"本局生效".into()));}
        for (key,value) in &facts {
            ui.set_window_font_scale(s*0.9);
            let (key,value)=(label(key),crate::i18n::t(value));let h=ui.text_line_height();
            let origin=ui.window_pos();let oy=origin[1]-ui.scroll_y()+y;
            ui.get_window_draw_list().add_line([origin[0],oy+h+5.0*s],[origin[0]+column*s,oy+h+5.0*s],color(GOLD,0.14,ui)).thickness(1.0_f32.max(s)).build();
            ui.set_cursor_pos([0.0,y]);ui.text_colored(MUTED,&key);
            let (kw,vw)=(ui.calc_text_size(&key)[0],ui.calc_text_size(&value)[0]);
            // 值太长（变身形态的羁绊说明等）时另起一行
            if kw+vw+16.0*s<=column*s {ui.set_cursor_pos([column*s-vw,y]);ui.text_colored(INK,&value);y+=h+11.0*s;}
            else {y+=h+9.0*s;y+=paragraph(ui,0.0,y,column*s,&value,INK,true)+8.0*s;}
        }
        ui.set_window_font_scale(s*0.8);
        for note in &parsed.notes {y+=paragraph(ui,0.0,y+2.0*s,column*s,note,MUTED,false)+6.0*s;}
        stats_height=y/s;scrolls|=ui.scroll_max_y()>0.0;
        ui.set_cursor_pos([0.0,y-2.0*s]);ui.dummy([1.0,1.0]);
    });
    ui.set_cursor_pos([middle+x0*s,top+TEXT_TOP*s]);
    let mut text_height=0.0;
    ui.child_window(format!("reward-text-{selected}")).size([(wide+18.0)*s,(height-TEXT_TOP-26.0)*s]).build(|| {
        ui.set_window_font_scale(s);
        roll(ui);
        let mut y=2.0*s;
        let info=crate::i18n::t(page.info.trim());
        if !info.is_empty() {
            y+=heading(ui,art,0.0,y,wide*s,"效果",s);
            let rows:Vec<&str>=if page.listed {info.lines().map(str::trim).filter(|l|!l.is_empty()).collect()}else{vec![info.as_str()]};
            for row in rows {
                ui.set_window_font_scale(s*if page.brief(){1.25}else{1.05});
                let (text_x,text_w)=(42.0*s,(wide-60.0)*s);
                let lines=crate::fancy_text::wrap_lines(row,text_w,|t|ui.calc_text_size(t)[0]).len() as f32;
                let step=ui.text_line_height()*1.28;let h=lines*step+16.0*s;
                let origin=ui.window_pos();let oy=origin[1]-ui.scroll_y()+y;
                {
                    let draw=ui.get_window_draw_list();let (c,d)=(color(glow,0.13,ui),color(glow,0.02,ui));
                    let (x1,thin)=(origin[0]+wide*s,1.0_f32.max(s));
                    draw.add_rect_filled_multicolor([origin[0],oy],[x1,oy+h],c,d,d,c);
                    // 上下两条从左往右渐隐的细线，行首一颗雕星
                    for at in [oy,oy+h-thin] {draw.add_rect_filled_multicolor([origin[0],at],[x1,at+thin],color(glow,0.50,ui),color(glow,0.0,ui),color(glow,0.0,ui),color(glow,0.50,ui));}
                    let cy=oy+8.0*s+ui.text_line_height()*0.5;
                    if let Some(art)=art {art.centered(&draw,STAR,[origin[0]+19.0*s,cy],30.0*s,color(metal(page.tier),1.0,ui));}
                    else {diamond(&draw,origin[0]+19.0*s,cy,4.5*s,color(tint,1.0,ui));}
                }
                paragraph(ui,text_x,y+8.0*s,text_w,row,tint,true);
                y+=h+7.0*s;
            }
            y+=14.0*s;
        }
        if !page.skill.trim().is_empty() {
            let (name,body)=skill(page.skill);
            y+=heading(ui,art,0.0,y,wide*s,if page.form{"形态技能"}else{"战技"},s);
            if !name.is_empty() {ui.set_window_font_scale(s*1.18);ui.set_cursor_pos([20.0*s,y]);ui.text_colored(BRIGHT,&name);y+=ui.text_line_height()+9.0*s;}
            ui.set_window_font_scale(s*0.95);
            if !body.is_empty() {y+=paragraph(ui,20.0*s,y,(wide-34.0)*s,&body,INK,true);}
            y+=20.0*s;
        }
        let text=lore(page.caption,&page.info);
        if !text.is_empty() {
            y+=heading(ui,art,0.0,y,wide*s,if page.form{"出招表"}else{"物品说明"},s);
            ui.set_window_font_scale(s*0.92);
            y+=paragraph(ui,20.0*s,y,(wide-34.0)*s,&text,[0.76,0.73,0.66,1.0],false)+10.0*s;
        }
        text_height=y/s;scrolls|=ui.scroll_max_y()>0.0;
        ui.set_cursor_pos([0.0,y-2.0*s]);ui.dummy([1.0,1.0]);
        // 下面还有内容：底边压一层渐隐，提示可以滚动
        if ui.scroll_y()<ui.scroll_max_y()-2.0 {
            let (p,w)=(ui.window_pos(),ui.window_size());let dark=[0.045,0.043,0.04,1.0];
            ui.get_window_draw_list().add_rect_filled_multicolor([p[0],p[1]+w[1]-46.0*s],[p[0]+wide*s,p[1]+w[1]],color(dark,0.0,ui),color(dark,0.0,ui),color(dark,0.96,ui),color(dark,0.96,ui));
        }
    });
    ui.set_window_font_scale(s);
    Frame{top,bottom,height:(stats_height+STATS_TOP+54.0).max(text_height+TEXT_TOP+32.0).clamp(MIN_HEIGHT,MAX_HEIGHT),scrolls}
}
/// 详情页的返回按钮：跟着品质着色
pub(super) fn back_button(ui:&Ui,tier:usize,pos:[f32;2],size:[f32;2],scale:f32)->bool {
    ui.set_window_font_scale(scale);
    textured_button_metal(ui,"返回",Some(crate::pad::BACK),pos,size,INK,metal(tier))
}
/// 面板右上角的候选小图标：当前这张描亮，点击切换；返回点到的序号
pub(super) fn tabs(ui:&Ui,art:Option<Art>,icons:&[(Option<TextureId>,usize)],selected:usize,top:f32,scale:f32)->Option<usize> {
    let size=ui.io().display_size;let right=(size[0]+WIDTH*scale)*0.5-76.0*scale;let side=58.0*scale;let gap=16.0*scale;
    let mut x=right-(side+gap)*icons.len() as f32+gap;let y=top+42.0*scale;let mut clicked=None;
    for (i,(icon,tier)) in icons.iter().enumerate() {
        let (min,max)=([x,y],[x+side,y+side]);
        ui.set_cursor_pos(min);if ui.invisible_button(format!("reward-tab-{i}"),[side,side]) {clicked=Some(i);}
        let on=i==selected;let lit=if on{1.0}else if ui.is_item_hovered(){0.85}else{0.5};
        let tint=rarity_color(*tier);let draw=ui.get_window_draw_list();
        if on {for ring in (1..=5).rev() {let d=ring as f32*2.2*scale;draw.add_rect([min[0]-d,min[1]-d],[max[0]+d,max[1]+d],color(tint,0.07,ui)).filled(true).rounding(d).build();}}
        draw.add_rect(min,max,color([0.03,0.029,0.026,1.0],1.0,ui)).filled(true).build();
        draw.add_rect_filled_multicolor(min,max,color(tint,0.30*lit,ui),color(tint,0.30*lit,ui),color(tint,0.05*lit,ui),color(tint,0.05*lit,ui));
        if let Some(texture)=icon {let p=5.0*scale;draw.add_image(*texture,[min[0]+p,min[1]+p],[max[0]-p,max[1]-p]).col(color([1.0;4],lit,ui)).build();}
        draw.add_rect(min,max,color(tint,lit,ui)).thickness(if on{1.8}else{1.0}*scale).build();
        let p=3.5*scale;draw.add_rect([min[0]+p,min[1]+p],[max[0]-p,max[1]-p],color(tint,0.3*lit,ui)).thickness(0.8*scale).build();
        if on&&let Some(art)=art {art.centered(&draw,STAR,[(min[0]+max[0])*0.5,max[1]],24.0*scale,color(metal(*tier),1.0,ui));}
        x+=side+gap;
    }
    clicked
}
#[cfg(test)]
#[path="detail_tests.rs"]
mod tests;

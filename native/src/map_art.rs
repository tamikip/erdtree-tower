use std::sync::atomic::{AtomicUsize,Ordering};
use hudhook::{RenderContext,imgui::{TextureId,DrawListMut,ImColor32}};
use erdtree_tower::NodeKind;
static PAPER:AtomicUsize=AtomicUsize::new(usize::MAX);
static ICONS:AtomicUsize=AtomicUsize::new(usize::MAX);
static BOSS_ICONS:AtomicUsize=AtomicUsize::new(usize::MAX);
const BOSS_COLS:usize=6;
const BOSS_ROWS:usize=6;
const BOSS_CELL:f32=192.0;
const BOSS_ATLAS_W:f32=BOSS_COLS as f32*BOSS_CELL;
const BOSS_ATLAS_H:f32=BOSS_ROWS as f32*BOSS_CELL;

fn texture(slot:&AtomicUsize)->Option<TextureId> {Some(slot.load(Ordering::Relaxed)).filter(|&id|id!=usize::MAX).map(TextureId::new)}
pub fn initialize(renderer:&mut dyn RenderContext) {
    for (name,width,height,target) in [
        ("paper",1024,1536,&PAPER),
        ("icons",1254,1254,&ICONS),
        ("boss-icons",1152,1152,&BOSS_ICONS),
    ] {
        target.store(usize::MAX,Ordering::Relaxed);
        let path=crate::LOG_PATH.with_file_name("scene-assets").join("map-art").join(format!("{name}.rgba"));
        match std::fs::read(path) {
            Ok(data) if data.len()==width as usize*height as usize*4=>match renderer.load_texture(&data,width,height) {
                Ok(id)=>target.store(id.id(),Ordering::Relaxed),
                Err(e)=>crate::log(format!("Map art upload failed: {name}: {e:?}")),
            },
            _=>crate::log(format!("Map art missing: {name}")),
        }
    }
}
/// 按主题幕的纸色给纸张贴图上色（乘色）
pub fn paper_tinted(draw:&DrawListMut<'_>,min:[f32;2],max:[f32;2],tint:ImColor32)->bool {
    let Some(id)=texture(&PAPER) else{return false;};
    draw.add_image(id,min,max).col(tint).build();true
}
pub fn icon_scaled(draw:&DrawListMut<'_>,p:[f32;2],kind:NodeKind,alpha:f32,zoom:f32)->bool {
    let Some(id)=texture(&ICONS) else{return false;};
    let index=match kind {NodeKind::Monster=>0,NodeKind::Elite=>1,NodeKind::Camp=>2,NodeKind::Shop=>3,NodeKind::Chest=>4,NodeKind::Event=>5,NodeKind::Boss=>6};
    let boxes=[[33.0,308.0,313.0,599.0],[347.0,279.0,611.0,618.0],[674.0,286.0,905.0,624.0],[984.0,324.0,1215.0,606.0],[28.0,740.0,316.0,1001.0],[397.0,713.0,572.0,998.0],[630.0,679.0,934.0,1017.0]];
    let b=boxes[index];let size=if kind==NodeKind::Boss{78.0}else{49.0}*zoom;
    let ratio:f32=(b[2]-b[0])/(b[3]-b[1]);let width=size*ratio.min(1.0);let height=size/ratio.max(1.0);
    draw.add_image(id,[p[0]-width*0.5,p[1]-height*0.5],[p[0]+width*0.5,p[1]+height*0.5])
        .uv_min([b[0]/1254.0,b[1]/1254.0]).uv_max([b[2]/1254.0,b[3]/1254.0]).col(ImColor32::from_rgba(255,255,255,(alpha*255.0) as u8)).build();true
}

/// 最终试炼 Boss 在 `boss-icons.rgba`（6×6，每格 192×192）中的编号，顺序与 `scene-builder/boss_map_icons.py` 一致
pub fn boss_icon_index(name:&str)->Option<usize> {
    match name {
        "“米凯拉的锋刃”玛莲妮亚"=>Some(0),
        "“黄金律法”拉达冈"=>Some(1),
        "“满月女王”蕾娜菈"=>Some(2),
        "“接肢”葛瑞克"=>Some(3),
        "“鲜血君王”蒙格"=>Some(4),
        "“碎星”拉塔恩"=>Some(5),
        "“癫火之王”米德拉"=>Some(6),
        "“穿刺者”梅瑟莫"=>Some(7),
        "“指头之母”梅蒂尔"=>Some(8),
        "死之鸟"=>Some(9),
        "“恶兆妖鬼”玛尔基特"=>Some(10),
        "“卡利亚骑士”波尔斯"=>Some(11),
        "“接肢”贵族后裔"=>Some(12),
        "归树看门犬"|"归树看门犬（法杖型）"|"归树看门犬（雷电型）"|"归树看门犬（火焰型）"=>Some(13),
        "拉达冈的红狼"=>Some(14),
        "禁卫骑士罗蕾塔"|"“圣树骑士”罗蕾塔"=>Some(15),
        "“亚人女王”玛姬"=>Some(16),
        "亚人剑圣翁吉"=>Some(17),
        "老将欧尼尔"=>Some(18),
        "龙装大树守卫"=>Some(19),
        "“初始之王”葛孚雷（金色幻影）"=>Some(20),
        "“黑刀之首”亚勒托"=>Some(21),
        "“大土龙”席欧朵利克"=>Some(22),
        "“恶兆王”蒙葛特"=>Some(23),
        "融泥骑士"=>Some(24),
        "黄金河马"=>Some(25),
        "祖灵之王"=>Some(26),
        "老将盖乌斯"=>Some(27),
        "神皮双人组"=>Some(28),
        "神兽舞狮"=>Some(29),
        "“黑剑”玛利喀斯"=>Some(30),
        "“战士”荷莱·露"=>Some(31),
        "“双月骑士”蕾拉娜"=>Some(32),
        "“花蕾圣女”罗米娜"=>Some(33),
        "“狂龙”贝勒"=>Some(34),
        "约定之王拉塔恩"=>Some(35),
        _=>None,
    }
}

/// 在路线图最终试炼节点绘制对应 Boss 的专属角色头像（杀戮尖塔 2 风格木刻棕墨）
pub fn boss_icon_scaled(draw:&DrawListMut<'_>,p:[f32;2],boss_name:&str,alpha:f32,zoom:f32)->bool {
    let Some(id)=texture(&BOSS_ICONS) else{return false;};
    let Some(index)=boss_icon_index(boss_name) else{return false;};
    let (row,col)=(index/BOSS_COLS,index%BOSS_COLS);
    let u0=(col as f32*BOSS_CELL)/BOSS_ATLAS_W;
    let v0=(row as f32*BOSS_CELL)/BOSS_ATLAS_H;
    let u1=((col+1) as f32*BOSS_CELL)/BOSS_ATLAS_W;
    let v1=((row+1) as f32*BOSS_CELL)/BOSS_ATLAS_H;
    let half=47.0*zoom;
    draw.add_image(id,[p[0]-half,p[1]-half],[p[0]+half,p[1]+half])
        .uv_min([u0,v0]).uv_max([u1,v1]).col(ImColor32::from_rgba(255,255,255,(alpha*255.0) as u8)).build();
    true
}

#[cfg(test)]
pub fn preview(){PAPER.store(100000,Ordering::Relaxed);ICONS.store(100001,Ordering::Relaxed);BOSS_ICONS.store(100002,Ordering::Relaxed);}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_final_boss_has_a_map_portrait() {
        let names = [
            "死之鸟","“恶兆妖鬼”玛尔基特","“卡利亚骑士”波尔斯","“接肢”贵族后裔",
            "归树看门犬（法杖型）","拉达冈的红狼","禁卫骑士罗蕾塔","“亚人女王”玛姬",
            "归树看门犬（雷电型）","“接肢”葛瑞克","“满月女王”蕾娜菈","亚人剑圣翁吉","老将欧尼尔",
            "龙装大树守卫","“初始之王”葛孚雷（金色幻影）","“黑刀之首”亚勒托","“大土龙”席欧朵利克",
            "“恶兆王”蒙葛特","融泥骑士","黄金河马","“碎星”拉塔恩","祖灵之王","“指头之母”梅蒂尔",
            "老将盖乌斯","神皮双人组","神兽舞狮","“鲜血君王”蒙格","“米凯拉的锋刃”玛莲妮亚",
            "“黑剑”玛利喀斯","“战士”荷莱·露","“黄金律法”拉达冈","“双月骑士”蕾拉娜",
            "“花蕾圣女”罗米娜","“癫火之王”米德拉","“狂龙”贝勒","约定之王拉塔恩","“穿刺者”梅瑟莫",
        ];
        for n in names {
            let idx = boss_icon_index(n).unwrap_or_else(|| panic!("missing boss map portrait for {n}"));
            assert!(idx < BOSS_COLS * BOSS_ROWS);
        }
    }
}

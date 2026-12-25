use eldenring::cs::{EquipParamGoods, MapItemMan, SoloParamRepository};
use fromsoftware_shared::FromStatic;
use std::{collections::HashMap, ffi::c_void, sync::{LazyLock, Mutex}};

#[link(name = "kernel32")]
unsafe extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
}

/// 已重定位的 RVA 缓存（同 1.17.2 的 2.7.2.1 / 日版等存在偏移漂移时避免重复扫描）
static RELOCATED: LazyLock<Mutex<HashMap<usize, usize>>> = LazyLock::new(Default::default);

/// 解析当前主模块 PE 里的 `.text` 代码段范围 (start_rva, length)
unsafe fn pe_text_range(base: usize) -> Option<(usize, usize)> {
    let dos = unsafe { std::slice::from_raw_parts(base as *const u8, 0x40) };
    if &dos[0..2] != b"MZ" { return None; }
    let pe_off = u32::from_le_bytes(dos[0x3c..0x40].try_into().ok()?) as usize;
    let nt = unsafe { std::slice::from_raw_parts((base + pe_off) as *const u8, 0x18) };
    if &nt[0..4] != b"PE\0\0" { return None; }
    let sections = u16::from_le_bytes(nt[6..8].try_into().ok()?) as usize;
    let opt_size = u16::from_le_bytes(nt[20..22].try_into().ok()?) as usize;
    let table = base + pe_off + 24 + opt_size;
    for i in 0..sections {
        let hdr = unsafe { std::slice::from_raw_parts((table + i * 40) as *const u8, 40) };
        if &hdr[0..5] == b".text" {
            let vsize = u32::from_le_bytes(hdr[8..12].try_into().ok()?) as usize;
            let vaddr = u32::from_le_bytes(hdr[12..16].try_into().ok()?) as usize;
            if vsize > 0 { return Some((vaddr, vsize)); }
        }
    }
    None
}

/// 在给定字节切片内查找含通配符特征码的唯一匹配：Ok(Some(off)) 唯一命中，Ok(None) 未命中，Err(()) 命中不止一处
pub(crate) fn find_unique_pattern(haystack: &[u8], pattern: &[Option<u8>]) -> Result<Option<usize>, ()> {
    if pattern.is_empty() || haystack.len() < pattern.len() {
        return Ok(None);
    }
    let anchor = pattern.iter().enumerate().find_map(|(i, b)| b.map(|v| (i, v)));
    let mut found = None;
    let end = haystack.len() - pattern.len();
    for i in 0..=end {
        if let Some((off, byte)) = anchor
            && haystack[i + off] != byte
        {
            continue;
        }
        if pattern.iter().enumerate().all(|(j, p)| p.is_none_or(|b| haystack[i + j] == b)) {
            if found.is_some() {
                return Err(());
            }
            found = Some(i);
        }
    }
    Ok(found)
}

/// 在当前主模块所有可执行 PE 段内查找唯一匹配特征码的地址（支持通配符 None）
pub(crate) fn aob_scan_unique(pattern: &[Option<u8>]) -> Result<usize, String> {
    if pattern.is_empty() {
        return Err("特征码为空".into());
    }
    let base = unsafe { GetModuleHandleW(std::ptr::null()) } as usize;
    if base == 0 {
        return Err("游戏模块未就绪".into());
    }
    let dos = unsafe { std::slice::from_raw_parts(base as *const u8, 0x40) };
    if &dos[0..2] != b"MZ" {
        return Err("PE DOS 头无效".into());
    }
    let pe_off = u32::from_le_bytes(dos[0x3c..0x40].try_into().map_err(|_| "PE 偏移无效")?) as usize;
    let nt = unsafe { std::slice::from_raw_parts((base + pe_off) as *const u8, 0x18) };
    if &nt[0..4] != b"PE\0\0" {
        return Err("PE NT 头无效".into());
    }
    let sections = u16::from_le_bytes(nt[6..8].try_into().map_err(|_| "节数量无效")?) as usize;
    let opt_size = u16::from_le_bytes(nt[20..22].try_into().map_err(|_| "可选头大小无效")?) as usize;
    let table = base + pe_off + 24 + opt_size;
    let mut hit = None;
    for s in 0..sections {
        let hdr = unsafe { std::slice::from_raw_parts((table + s * 40) as *const u8, 40) };
        let characteristics = u32::from_le_bytes(hdr[36..40].try_into().unwrap_or([0; 4]));
        if characteristics & 0x2000_0000 == 0 {
            continue;
        }
        let vsize = u32::from_le_bytes(hdr[8..12].try_into().unwrap_or([0; 4])) as usize;
        let vaddr = u32::from_le_bytes(hdr[12..16].try_into().unwrap_or([0; 4])) as usize;
        if vsize < pattern.len() {
            continue;
        }
        let mem = unsafe { std::slice::from_raw_parts((base + vaddr) as *const u8, vsize) };
        match find_unique_pattern(mem, pattern) {
            Ok(Some(off)) => {
                if hit.is_some() {
                    return Err("特征码命中不止一处".into());
                }
                hit = Some(base + vaddr + off);
            }
            Ok(None) => {}
            Err(()) => return Err("特征码命中不止一处".into()),
        }
    }
    hit.ok_or_else(|| "未找到特征码".into())
}

/// 在给定字节切片内查找唯一匹配；返回 None 表示未命中或命中多处（存在歧义，拒绝盲跳）
fn find_unique(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    if needle.is_empty() || haystack.len() < needle.len() { return None; }
    let first = needle[0];
    let mut found = None;
    let mut i = 0;
    let end = haystack.len() - needle.len();
    while i <= end {
        if haystack[i] == first && &haystack[i..i + needle.len()] == needle {
            if found.is_some() { return None; }
            found = Some(i);
        }
        i += 1;
    }
    found
}

pub fn checked_function(rva: usize, expected: &[u8]) -> Result<usize, String> {
    let base = unsafe { GetModuleHandleW(std::ptr::null()) } as usize;
    if base == 0 {
        return Err("游戏模块未就绪".into());
    }
    let direct = base + rva;
    if unsafe { std::slice::from_raw_parts(direct as *const u8, expected.len()) } == expected {
        return Ok(direct);
    }
    // 2.7.2.1 等同版本小修订若有轻微偏移漂移：仅对 ≥12 字节特征码在 .text 内做唯一匹配回退
    if expected.len() >= 12 {
        if let Ok(cache) = RELOCATED.lock()
            && let Some(&cached_rva) = cache.get(&rva)
        {
            let addr = base + cached_rva;
            if unsafe { std::slice::from_raw_parts(addr as *const u8, expected.len()) } == expected {
                return Ok(addr);
            }
        }
        if let Some((text_rva, text_len)) = unsafe { pe_text_range(base) } {
            let text = unsafe { std::slice::from_raw_parts((base + text_rva) as *const u8, text_len) };
            // 先在原 RVA 附近 ±256 KB 搜索，未命中再扫完整 .text 段（两种范围都必须严格唯一命中）
            let rel_center = rva.saturating_sub(text_rva).min(text_len);
            let win_start = rel_center.saturating_sub(0x40000);
            let win_end = (rel_center + 0x40000).min(text_len);
            let matched = find_unique(&text[win_start..win_end], expected)
                .map(|off| text_rva + win_start + off)
                .or_else(|| find_unique(text, expected).map(|off| text_rva + off));
            if let Some(found_rva) = matched {
                if let Ok(mut cache) = RELOCATED.lock() {
                    if cache.insert(rva, found_rva).is_none() {
                        let delta = found_rva as isize - rva as isize;
                        super::log(format!("RVA_RELOCATED 0x{rva:x} -> 0x{found_rva:x} (delta={delta:+#x})"));
                    }
                }
                return Ok(base + found_rva);
            }
        }
    }
    Err(format!("游戏接口版本不匹配（RVA 0x{rva:x}），未修改游戏状态"))
}

/// 同一函数内部的子偏移校验：跟随函数入口的重定位偏移并逐字节核验
pub fn checked_relative(anchor_rva: usize, anchor_addr: usize, target_rva: usize, expected: &[u8]) -> Result<usize, String> {
    let delta = target_rva as isize - anchor_rva as isize;
    let addr = anchor_addr.checked_add_signed(delta).ok_or_else(|| "游戏接口偏移溢出".to_string())?;
    if unsafe { std::slice::from_raw_parts(addr as *const u8, expected.len()) } != expected {
        return Err(format!("游戏接口内部偏移不匹配（target 0x{target_rva:x}），未修改游戏状态"));
    }
    Ok(addr)
}

pub fn give_flasks(red: bool, blue: bool) -> Result<(), String> {
    let params = unsafe { SoloParamRepository::instance() }.map_err(|_| "物品参数未就绪")?;
    if params.get::<EquipParamGoods>(1000).is_none()
        || params.get::<EquipParamGoods>(1050).is_none()
    {
        return Err("未找到本体圣杯瓶参数".into());
    }
    let entries: Vec<_> = [(red, 0x400003e8), (blue, 0x4000041a)]
        .into_iter()
        .filter(|e| e.0)
        .map(|(_, id)| (id, 1, -1))
        .collect();
    give(&entries)
}

pub fn give(entries: &[(i32, i32, i32)]) -> Result<(), String> {
    if entries.is_empty() {
        return Ok(());
    }
    if entries.len() > 2 || entries.iter().any(|(_, qty, _)| *qty <= 0) {
        return Err("无效物品请求".into());
    }
    let manager = unsafe { MapItemMan::instance_mut() }.map_err(|_| "物品系统未就绪")?;
    // Verified against the launcher's SHA-256-pinned 2.7.2.0 executable and CT ItemGive ABI.
    let expected = [
        0x40, 0x55, 0x56, 0x57, 0x41, 0x54, 0x41, 0x55, 0x41, 0x56, 0x41, 0x57,
    ];
    let function = checked_function(0x5618b0, &expected)?;
    let mut items = [0i32; 9];
    for &(id, qty, gem) in entries {
        let offset = 1 + items[0] as usize * 4;
        items[offset..offset + 4].copy_from_slice(&[id, qty, -1, gem]);
        items[0] += 1;
    }
    let mut output = [0u32; 8];
    let give: unsafe extern "C" fn(*mut MapItemMan, *const i32, *mut u32, i32) =
        unsafe { std::mem::transmute(function) };
    unsafe {
        give(manager, items.as_ptr(), output.as_mut_ptr(), 0);
    }
    super::log(format!("Item grant requested: {entries:?}"));
    super::spell_affixes::granted(entries);
    Ok(())
}

fn reward_name(id:u32)->Option<&'static str> {
    if let Some(reward)=erdtree_tower::rewards::lookup(id) {
        return Some(reward.name);
    }
    let base=if id>>28==0 {id/100*100} else {id};
    if erdtree_tower::new_events::is_naidan_item(base) {
        return Some(if id>>28==0 {"泰拉瑞亚武器"} else {"泰拉瑞亚护符"});
    }
    None
}
fn reward_item(id:u32)->Result<(eldenring::cs::ItemId,&'static str),String> {
    use eldenring::cs::{ItemCategory,ItemId};
    let name=reward_name(id).ok_or("未知奖励物品")?;
    let category=match id>>28 {0=>ItemCategory::Weapon,1=>ItemCategory::Protector,2=>ItemCategory::Accessory,4=>ItemCategory::Goods,_=>return Err("无效奖励类型".into())};
    let param=id&0x0fffffff;
    let item=ItemId::new(category,param).map_err(|e|e.to_string())?;
    let check=if category==ItemCategory::Weapon {ItemId::new(category,param/100*100).map_err(|e|e.to_string())?} else {item};
    let params=unsafe {SoloParamRepository::instance()}.map_err(|_|"奖励物品参数未就绪")?;
    if params.get_equip_param(check).is_none(){return Err("奖励物品参数不存在".into());}
    Ok((item,name))
}
fn held(data:&eldenring::cs::PlayerGameData,item:eldenring::cs::ItemId)->u64 {super::loot::held(data,|e|same_reward_item(e,item))}
pub fn same_reward_item(a:eldenring::cs::ItemId,b:eldenring::cs::ItemId)->bool {
    a.category()==b.category()&&if a.category()==eldenring::cs::ItemCategory::Weapon {a.param_id()/100==b.param_id()/100}else{a==b}
}
pub fn check_reward(data:&eldenring::cs::PlayerGameData,id:u32)->Result<u64,String> {
    let (item,name)=reward_item(id)?;let before=held(data,item);
    if id==erdtree_tower::rewards::RUNE_ARC {
        let params=unsafe {SoloParamRepository::instance()}.map_err(|_|"奖励物品参数未就绪")?;
        let goods=params.get::<EquipParamGoods>(item.param_id()).ok_or("卢恩弯弧参数不存在")?;
        let limit=i32::from(goods.max_num())+i32::from(goods.max_repository_num());
        if limit>0 && before>=limit as u64 {return Err(format!("{name}的背包和仓库数量已满，请选择其他奖励"));}
    } else if item.category()==eldenring::cs::ItemCategory::Goods&&before>0 {return Err(format!("已拥有{name}，请选择其他奖励"));}
    Ok(before)
}
pub fn check_stack_reward(data:&eldenring::cs::PlayerGameData,param_id:u32,name:&str)->Result<u64,String> {
    let params=unsafe {SoloParamRepository::instance()}.map_err(|_|"奖励物品参数未就绪")?;
    let goods=params.get::<EquipParamGoods>(param_id).ok_or_else(||format!("{name}参数不存在，请更新完整启动包"))?;
    let before=stack_count(data,param_id);
    let limit=i32::from(goods.max_num())+i32::from(goods.max_repository_num());
    if limit>0 && before>=limit as u64 {
        return Err(format!("{name}的背包和仓库数量已满，请选择其他奖励"));
    }
    Ok(before)
}
pub fn give_reward(data:&mut eldenring::cs::PlayerGameData,id:u32)->Result<(),String> {
    super::card_affixes::grant(data,id,None,|data|give_reward_with_ash(data,id,-1))
}
pub fn give_reward_with_ash(data:&mut eldenring::cs::PlayerGameData,id:u32,gem:i32)->Result<(),String> {
    give_at_level(data,id,gem,None)
}
pub(crate) fn give_at_level(data:&mut eldenring::cs::PlayerGameData,id:u32,gem:i32,level:Option<u8>)->Result<(),String> {
    let before=check_reward(data,id)?;
    let granted=match level {Some(level)=>id+u32::from(level),None=>super::smith::reward_id(data,id)?};
    super::random_ashes::give(&[(granted as i32,1,gem)])?;
    if held(data,reward_item(id)?.0)<=before {
        let bag=&data.equipment.equip_inventory_data.items_data;
        let used=|entries:&[fromsoftware_shared::MaybeEmpty<eldenring::cs::EquipInventoryDataListEntry>]|{use fromsoftware_shared::NonEmptyIteratorExt;entries.iter().non_empty().filter(|e|e.quantity>0).count()};
        let goods=(id>>28==4).then(||super::loot::goods_lists(data,id&0x0fffffff));
        super::log(format!("REWARD_NOT_DELIVERED id={id} granted={granted} goods(normal,key,multi)={goods:?} used(key,multi,normal)=({}/{},{}/{},{}/{})",
            used(bag.key_entries()),bag.key_entries().len(),used(bag.multiplay_key_entries()),bag.multiplay_key_entries().len(),used(bag.normal_entries()),bag.normal_entries().len()));
        return Err(format!("{NOT_DELIVERED}，请检查容量后选择其他奖励"));
    }
    Ok(())
}
/// 奖励在同一帧确认没有进入背包或仓库（游戏拒收）：没有任何物品发出，联机时可安全撤销领奖记录、改选其他奖励
pub const NOT_DELIVERED:&str="奖励未进入背包或仓库";

#[test]
fn reward_confirmation_counts_weapon_levels_but_keeps_affixes_affinity_and_spirits_distinct() {
    use eldenring::cs::{ItemId,ItemCategory};
    let weapon=|id|ItemId::new(ItemCategory::Weapon,id).unwrap();
    assert!(same_reward_item(weapon(160001215),weapon(160001200)));
    assert!(!same_reward_item(weapon(160001215),weapon(160001300)));
    assert!(!same_reward_item(weapon(160001215),weapon(160011200)));
    assert!(!same_reward_item(weapon(160001215),ItemId::new(ItemCategory::Protector,160001215).unwrap()));
    assert!(!same_reward_item(ItemId::new(ItemCategory::Goods,2200006).unwrap(),ItemId::new(ItemCategory::Goods,2200000).unwrap()));
    let wanted=weapon(160001200);
    let inventory=[weapon(160001203),weapon(160001215),weapon(160011215)];
    assert_eq!(inventory.iter().filter(|&&id|same_reward_item(id,wanted)).count(),2);
}

pub fn give_stack(data:&mut eldenring::cs::PlayerGameData,id:u32)->Result<(),String> {
    let count=|data:&eldenring::cs::PlayerGameData|super::loot::held(data,|e|e.category()==eldenring::cs::ItemCategory::Goods&&e.param_id()==id);
    let before=count(data);give(&[((0x40000000|id) as i32,1,-1)])?;
    if count(data)<=before{return Err("材料未进入背包或仓库，请清理容量后重试".into());}Ok(())
}

pub fn stack_count(data:&eldenring::cs::PlayerGameData,id:u32)->u64 {
    super::loot::held(data,|e|e.category()==eldenring::cs::ItemCategory::Goods&&e.param_id()==id)
}

#[test]
fn find_unique_accepts_only_single_match() {
    let hay = b"xxABCDEFGHIJKLyy";
    assert_eq!(find_unique(hay, b"ABCDEFGHIJKL"), Some(2));
    assert_eq!(find_unique(hay, b"ZZZZZZZZZZZZ"), None);
    let dup = b"ABCDEFGHIJKL__ABCDEFGHIJKL";
    assert_eq!(find_unique(dup, b"ABCDEFGHIJKL"), None);
}
#[test]
fn reward_name_accepts_naidan_weapons_and_charms() {
    for weapon in erdtree_tower::new_events::NAIDAN_WEAPONS {
        assert_eq!(reward_name(weapon), Some("泰拉瑞亚武器"));
        assert_eq!(reward_name(weapon + 5), Some("泰拉瑞亚武器"));
    }
    for charm in erdtree_tower::new_events::NAIDAN_CHARMS {
        assert_eq!(reward_name(0x2000_0000 | charm), Some("泰拉瑞亚护符"));
    }
    assert_eq!(reward_name(0x2000_0000 | 999_999), None);
    assert_eq!(reward_name(123_456), None);
}

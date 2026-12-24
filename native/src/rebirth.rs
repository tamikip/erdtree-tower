use eldenring::cs::{EquipParamGoods,ItemCategory,PlayerGameData,SoloParamRepository};
use fromsoftware_shared::FromStatic;
pub const TEAR:i32=8185;
/// 泪滴幼体的持有数量（背包 + 仓库）。它是重要物品，必须用 loot::held 读：items() 在无缝联机下读不到它，
/// 换幕发放时会以为没发到、每 2 秒再发一个
pub fn count(data:&PlayerGameData)->u64 {
    super::loot::held(data,|item|item.category()==ItemCategory::Goods&&item.param_id()==TEAR as u32)
}
/// 背包 + 仓库的泪滴幼体是否已达到参数上限（已满时游戏会静默拒收，换幕发放应直接结清而非卡死重试）
pub fn at_capacity(data:&PlayerGameData)->bool {
    let Ok(params) = (unsafe { SoloParamRepository::instance() }) else { return false; };
    let Some(goods) = params.get::<EquipParamGoods>(TEAR as u32) else { return false; };
    let limit = i32::from(goods.max_num()) + i32::from(goods.max_repository_num());
    limit > 0 && count(data) >= limit as u64
}

// 已移除功能留下的常驻特效：角色光环（9870001～9870009）与倒计时地面特效（9870100）。
// 旧存档里的角色可能还挂着这些特效，每帧检查一次，在身上就摘掉。
use eldenring::cs::{ChrIns,ChrInsExt};

const RETIRED:[i32;10]=[9870001,9870002,9870003,9870004,9870005,9870006,9870007,9870008,9870009,9870100];

pub fn strip(chr:&mut ChrIns) {
    let present:Vec<i32>=chr.special_effect.entries().map(|e|e.param_id).filter(|id|RETIRED.contains(id)).collect();
    for id in present {chr.remove_speffect(id);}
}

use std::sync::atomic::{AtomicUsize,Ordering};
use eldenring::cs::{ChrIns,FieldInsHandle};

const SITE:usize=0x448b34;
const SIGNATURE:&[u8]=&[0x41,0x8b,0x96,0x28,0x02,0x00,0x00,0x45,0x0f,0xb6,0xcc];
static ORIGINAL:AtomicUsize=AtomicUsize::new(0);
static AFTER_ORIGINAL:AtomicUsize=AtomicUsize::new(0);
static FILTER:AtomicUsize=AtomicUsize::new(0);
pub(super) static DEATHFLAME_ACTIVE:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
pub(super) static CONVERGENCE_ACTIVE:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
pub(super) static SHIELD_PARRY_ACTIVE:std::sync::atomic::AtomicBool=std::sync::atomic::AtomicBool::new(false);
pub static TRAINING_UNDYING_PLAYER:AtomicUsize=AtomicUsize::new(0);
/// HansFix 死瞳专属余烬：在上面的过滤之后再改一次伤害，可以加，也可以减到 0（静默之瞳）
static DEADEYE_FILTER:AtomicUsize=AtomicUsize::new(0);
static OBSERVER:AtomicUsize=AtomicUsize::new(0);
/// HansFix 死瞳的标记血量：和上面的观察者各占一格，互不覆盖
static DEADEYE_OBSERVER:AtomicUsize=AtomicUsize::new(0);
static LINES:AtomicUsize=AtomicUsize::new(0);
static TRACE:std::sync::LazyLock<bool>=std::sync::LazyLock::new(||std::env::var("ERDTREE_TOWER_DAMAGE_TRACE").as_deref()==Ok("1"));

#[derive(Clone,Copy,Debug)]
pub struct Hit {
    pub attacker:Option<FieldInsHandle>,
    pub target:FieldInsHandle,
    pub target_address:usize,
    pub hp_before:i32,
    /// Physical, magic, fire, lightning, holy; attack power before native defense calculation.
    pub power:[f32;5],
    pub percent:[f32;5],
    /// Native final HP damage, after defense and other native modifiers.
    pub damage:i32,
    /// HansFix 死瞳：这一下的行为编号（数据包 +0x38；射击是 105VVVVJJJ 这类，见 deadeye_ids）与攻击编号（+0x40）
    pub behavior:i32,
    pub atk:i32,
}
impl Hit {
    pub fn pure_type(&self)->Option<usize> {pure_type(self.power,self.percent)}
}
/// The callback must not access or mutate engine objects. None leaves damage unchanged.
pub type Filter=fn(&Hit)->Option<i32>;
pub fn set_filter(filter:Option<Filter>) {FILTER.store(filter.map_or(0,|f|f as usize),Ordering::Release);}
/// 死瞳专属余烬的过滤：返回新的伤害（0 到原来的 20 倍），None 不改
pub fn set_deadeye_filter(filter:Option<Filter>) {DEADEYE_FILTER.store(filter.map_or(0,|f|f as usize),Ordering::Release);}
fn ids(packet:usize)->(i32,i32) {unsafe {(((packet+0x38) as *const i32).read_unaligned(),((packet+0x40) as *const i32).read_unaligned())}}
pub type Observer=fn(&Hit);
pub fn set_observer(observer:Option<Observer>) {OBSERVER.store(observer.map_or(0,|f|f as usize),Ordering::Release);}
pub fn set_deadeye_observer(observer:Option<Observer>) {DEADEYE_OBSERVER.store(observer.map_or(0,|f|f as usize),Ordering::Release);}
fn pure_type(power:[f32;5],percent:[f32;5])->Option<usize> {
    if power.iter().chain(&percent).any(|v|!v.is_finite()||*v<0.0){return None;}
    let mut present=(0..5).filter(|&i|power[i]>0.0||percent[i]>0.0);
    let first=present.next()?;
    present.next().is_none().then_some(first)
}
fn reduced(original:i32,requested:Option<i32>)->i32 {
    requested.filter(|&value|original>0&&value>=1&&value<=original).unwrap_or(original)
}
unsafe extern "C" fn before_hp(module:usize,packet:usize,hp:i32,attacker:usize) {
    let _=std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        unsafe {before_hp_filters(module,packet,hp,attacker)};
        // HansFix 惜别泪滴：所有减伤（含适应）算完之后，若这一下仍会致死就留 1 点生命
        if module!=0&&packet!=0&&hp>0 {
            let target=unsafe {((module+8) as *const usize).read_unaligned()};
            let value=unsafe {((packet+0x228) as *const i32).read_unaligned()};
            #[cfg(feature="live-test")]
            let value={let v=super::live_test::adjust(target,attacker,value);if v!=value{unsafe{((packet+0x228) as *mut i32).write_unaligned(v)};}v};
            let protected=if value>0&&super::shadow_embers::ward(target) {0}else if value>0 {super::fool::protect_player(target,hp,value)} else {value};
            if protected!=value {unsafe {((packet+0x228) as *mut i32).write_unaligned(protected)};}
            let value=protected;
            if value>0&&let Ok(Some(v))=std::panic::catch_unwind(||super::tears::lethal(target,hp,value)) {
                unsafe {((packet+0x228) as *mut i32).write_unaligned(v)};
            }
            let undying=TRAINING_UNDYING_PLAYER.load(Ordering::Acquire);
            if undying!=0&&target==undying {
                let cur=unsafe {((packet+0x228) as *const i32).read_unaligned()};
                if cur>=hp {
                    unsafe {((packet+0x228) as *mut i32).write_unaligned(hp.saturating_sub(1))};
                }
            }
            #[cfg(feature="live-test")]
            if value>0&&value>=hp && super::live_test::is_target(target) {
                let final_damage=unsafe {((packet+0x228) as *const i32).read_unaligned()};
                super::log(format!("LIVE_TEST lethal hp={hp} damage={final_damage}"));
            }
        }
    }));
}
unsafe fn before_hp_filters(module:usize,packet:usize,hp:i32,attacker:usize) {
    let filter=FILTER.load(Ordering::Acquire);
    let deadeye=DEADEYE_FILTER.load(Ordering::Acquire);
    let deathflame=DEATHFLAME_ACTIVE.load(Ordering::Acquire);
    let convergence=CONVERGENCE_ACTIVE.load(Ordering::Acquire);
    let shield_parry=SHIELD_PARRY_ACTIVE.load(Ordering::Acquire);
    let revival=super::spirits::revival::ACTIVE.load(Ordering::Acquire);
    let possess=super::possess::active();
    let phantom=super::fool::phantom_active();
    let puppet=super::fool_puppet::active();
    let ending_debuff=super::ending_relics::damage_active();
    if module==0||packet==0||hp<=0||filter==0&&deadeye==0&&!deathflame&&!convergence&&!shield_parry&&!revival&&!possess&&!phantom&&!puppet&&!ending_debuff&&!*TRACE&&!super::oath::active()&&!super::shadow_embers::active()&&!super::charms::filtering() {return;}
    let target=unsafe {((module+8) as *const *const ChrIns).read_unaligned()};
    let Some(chr)=(unsafe {target.as_ref()}) else{return;};
    let value=unsafe {((packet+0x228) as *const i32).read_unaligned()};
    if attacker!=0 && value>0 {
        let by=unsafe {((attacker+8) as *const FieldInsHandle).read_unaligned()};
        let attacker_entity=unsafe {(*(attacker as *const ChrIns)).event_entity_id};
        // 联机变身零友伤保护：
        // 1) 远程视觉镜像（fool_puppet，含尚未绑定/待清扫的 PUPPET_ENTITY_TAG）纯展示，绝不对队友或敌人造成任何伤害；
        // 2) 本地附身容器与愚者幻影对玩家/队友/友方灵体（team_type 0/1/2/3/4/5/19/26/47）一律零友伤（兜底 HitAll 招式与爆炸子弹）。
        if attacker_entity == super::fool_puppet::PUPPET_ENTITY_TAG as u32 || (puppet && super::fool_puppet::is_puppet(by)) {
            unsafe {((packet+0x228) as *mut i32).write_unaligned(0)};
            return;
        }
        let from_friendly_summon = (possess && super::possess::active_vessel_handle() == Some(by))
            || (phantom && super::fool::is_phantom(by));
        if from_friendly_summon && matches!(chr.team_type, 0 | 1 | 2 | 3 | 4 | 5 | 19 | 26 | 47) {
            unsafe {((packet+0x228) as *mut i32).write_unaligned(0)};
            return;
        }
    }
    if super::oath::active()&&attacker!=0&&super::oath::watching(chr.field_ins_handle) {
        super::oath::incoming(chr,value,unsafe {(packet as *const [f32;5]).read_unaligned()});
    }
    if shield_parry&&attacker!=0 {
        let by=unsafe {((attacker+8) as *const FieldInsHandle).read_unaligned()};
        if std::panic::catch_unwind(||super::dark_mechanics::intercept_shield_parry(target as usize,by,value)).unwrap_or(false) {
            unsafe {((packet+0x228) as *mut i32).write_unaligned(0)};
            return;
        }
    }
    if possess&&attacker!=0 {
        let by=unsafe {((attacker+8) as *const FieldInsHandle).read_unaligned()};
        if std::panic::catch_unwind(||super::possess::intercept_assist_parry(target as usize,by,value)).unwrap_or(false) {
            unsafe {((packet+0x228) as *mut i32).write_unaligned(0)};
            return;
        }
    }
    if value<=0 {return;}
    let hit=Hit{attacker:if attacker==0 {None}else{Some(unsafe {((attacker+8) as *const FieldInsHandle).read_unaligned()})},
        target:chr.field_ins_handle,target_address:target as usize,hp_before:hp,
        power:unsafe {(packet as *const [f32;5]).read_unaligned()},
        percent:unsafe {((packet+0x1e8) as *const [f32;5]).read_unaligned()},damage:value,behavior:ids(packet).0,atk:ids(packet).1};
    let request=if filter==0 {None}else{
        let callback:Filter=unsafe {std::mem::transmute(filter)};
        std::panic::catch_unwind(||callback(&hit)).ok().flatten()
    };
    let mut damage=reduced(value,request);
    if super::shadow_embers::active() {damage=super::shadow_embers::damage(&hit,chr,damage);}
    if deathflame {damage=super::embers::deathflame_hit(&hit,chr.modules.data.max_hp,damage);}
    if convergence {damage=super::embers::convergence_hit(&hit,damage);}
    if revival&&let Some(v)=super::spirits::revival::damage(&hit,damage) {damage=v;}
    damage=super::charms::damage(&hit,damage);
    if possess {damage=super::possess::scale_damage(&hit,damage);}
    if phantom {damage=super::fool::scale_phantom_damage(&hit,damage);}
    if ending_debuff {damage=super::ending_relics::scale_damage(&hit,damage);}
    if deadeye!=0 {
        let callback:Filter=unsafe {std::mem::transmute(deadeye)};
        let hit=Hit{damage,..hit};
        if let Some(v)=std::panic::catch_unwind(||callback(&hit)).ok().flatten() {damage=v.clamp(0,damage.saturating_mul(20));}
    }
    if super::oath::active() {damage=super::oath::damage(&hit,chr,damage);}
    if damage!=value {unsafe {((packet+0x228) as *mut i32).write_unaligned(damage)};}
    if *TRACE&&LINES.fetch_add(1,Ordering::Relaxed)<256 {
        super::log(format!("DAMAGE_HIT target={} model={} hp={} power={:?} percent={:?} pure={:?} final={} applied={damage}",
            hit.target,chr.npc_id,hp,hit.power,hit.percent,hit.pure_type(),value));
    }
}

fn has_observer(observer:usize,deadeye:usize)->bool {observer!=0||deadeye!=0}
fn nightlord_wraith(atk:i32)->bool {matches!(atk,7580480|7580481)}
fn trace_wraith(chr:&ChrIns,behavior:i32,atk:i32,damage:i32) {
    static COUNT:AtomicUsize=AtomicUsize::new(0);
    if !nightlord_wraith(atk)||COUNT.fetch_add(1,Ordering::Relaxed)>=48 {return;}
    let time=&chr.modules.time_act;
    let (anim,elapsed)=time.anim_queue.get(time.read_idx as usize).map_or((-1,0.),|a|(a.anim_id,a.play_time));
    super::log(format!("WRAITH_HIT target={} model={} behavior={behavior} atk={atk} damage={damage} anim={anim} elapsed={elapsed:.3} chr_invincible={}",
        chr.field_ins_handle,chr.npc_id,chr.chr_flags1c5.is_invincible()));
}
unsafe extern "C" fn after_hp(module:usize,packet:usize,hp:i32,attacker:usize) {
    let _=std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let (observer,deadeye)=(OBSERVER.load(Ordering::Acquire),DEADEYE_OBSERVER.load(Ordering::Acquire));
        if module==0||packet==0||hp<=0 {return;}
        let target=unsafe {((module+8) as *const *const ChrIns).read_unaligned()};
        let Some(chr)=(unsafe {target.as_ref()}) else{return};
        let damage=hp.saturating_sub(chr.modules.data.hp);
        if damage<=0 {return;}
        let attacker_handle=if attacker==0 {None}else{Some(unsafe {((attacker+8) as *const FieldInsHandle).read_unaligned()})};
        #[cfg(feature="live-test")]
        if super::live_test::plague::active() && chr.npc_param_id==81320000 {
            super::log(format!("LIVE_TEST plague hit damage={damage} source={} target={}",attacker_handle.map_or_else(||"none".into(),|h|h.to_string()),chr.field_ins_handle));
        }
        if let Some(by)=attacker_handle {
            super::weapon_mechanics::record_plague_hit(by,chr);
            let (handle,stance)=(chr.field_ins_handle,chr.modules.super_armor.sa_durability);
            let _=std::panic::catch_unwind(||super::stance_floor::on_hit(by,handle,stance));
        }
        let _=std::panic::catch_unwind(||super::possess::record_coop_hit(attacker_handle,chr.event_entity_id,damage,chr.modules.data.hp<=0));
        let _=std::panic::catch_unwind(||super::dark_mechanics::observe_reckless_hit(attacker_handle,chr.field_ins_handle));
        let (behavior,atk)=ids(packet);
        trace_wraith(chr,behavior,atk,damage.min(hp));
        super::dark_mechanics::soul_tether::hit(attacker_handle,chr.field_ins_handle,atk,damage.min(hp),chr.modules.data.hp<=0);
        super::charms::observe(attacker_handle,chr.field_ins_handle,atk);
        if chr.modules.data.hp<=0&&atk==super::charms::prism::ID {super::charms::prism::kill(attacker_handle,chr.field_ins_handle);}
        let _=std::panic::catch_unwind(||super::plugin_host::on_damage_hit(chr.field_ins_handle,attacker_handle,damage,hp));
        if attacker_handle.is_none()||!has_observer(observer,deadeye) {return;}
        let hit=Hit{attacker:attacker_handle,
            target:chr.field_ins_handle,target_address:target as usize,hp_before:hp,damage,
            power:unsafe {(packet as *const [f32;5]).read_unaligned()},
            percent:unsafe {((packet+0x1e8) as *const [f32;5]).read_unaligned()},behavior,atk};
        for f in [observer,deadeye] {
            if f==0 {continue;}
            let callback:Observer=unsafe {std::mem::transmute(f)};
            let _=std::panic::catch_unwind(||callback(&hit));
        }
    }));
}

macro_rules! entry_point {($name:ident,$callback:ident,$original:ident)=>{
#[unsafe(naked)]
unsafe extern "C" fn $name() {
    core::arch::naked_asm!(
        "pushfq","sub rsp, 0xc8",
        "mov [rsp+0x20], rax","mov [rsp+0x28], rcx","mov [rsp+0x30], rdx",
        "mov [rsp+0x38], r8","mov [rsp+0x40], r9","mov [rsp+0x48], r10","mov [rsp+0x50], r11",
        "movdqu [rsp+0x60], xmm0","movdqu [rsp+0x70], xmm1","movdqu [rsp+0x80], xmm2",
        "movdqu [rsp+0x90], xmm3","movdqu [rsp+0xa0], xmm4","movdqu [rsp+0xb0], xmm5",
        "mov rcx, r15","mov rdx, r14","mov r8d, ebx","mov r9, rsi","call {}",
        "movdqu xmm0, [rsp+0x60]","movdqu xmm1, [rsp+0x70]","movdqu xmm2, [rsp+0x80]",
        "movdqu xmm3, [rsp+0x90]","movdqu xmm4, [rsp+0xa0]","movdqu xmm5, [rsp+0xb0]",
        "mov rax, [rsp+0x20]","mov rcx, [rsp+0x28]","mov rdx, [rsp+0x30]",
        "mov r8, [rsp+0x38]","mov r9, [rsp+0x40]","mov r10, [rsp+0x48]","mov r11, [rsp+0x50]",
        "add rsp, 0xc8","popfq","jmp qword ptr [rip+{}]",
        sym $callback,sym $original);
}
};}
entry_point!(entry,before_hp,ORIGINAL);
entry_point!(after_entry,after_hp,AFTER_ORIGINAL);
const AFTER_SITE:usize=0x448b80;
const AFTER_SIGNATURE:&[u8]=&[0x41,0x8b,0x96,0x28,0x02,0x00,0x00,0x49,0x8b,0xcf];
/// 挂钩点：原样的指令，或已经被别的模组（无缝联机 2.0.3 晚于本模组启动时）先挂上一个 5 字节 jmp、后面的字节原样——
/// 这种就叠在它前面挂（MinHook 的跳板会接着跳进它的钩子，见 spirits::seamless_hook 的测试）。
/// 以前一律当「偏移不匹配」放弃：那次启动里伤害过滤、伤害观察全没装上（死瞳标记被打中不积累、余烬的伤害加成不生效、接触伤害不换算）
fn hook_site(func:usize,rva:usize,signature:&[u8])->Result<usize,String> {
    let delta=rva as isize-0x4489f0isize;
    let address=func.checked_add_signed(delta).ok_or("游戏接口偏移溢出")?;
    let entry=unsafe {std::slice::from_raw_parts(address as *const u8,signature.len())};
    if entry==signature {return Ok(address);}
    if entry[0]==0xe9&&entry[5..]==signature[5..] {
        let target=address.wrapping_add(5).wrapping_add_signed(i32::from_le_bytes(entry[1..5].try_into().unwrap_or_default()) as isize);
        super::log(format!("DAMAGE_HIT hook site {rva:x} already jumps to {target:x}{}; chaining in front of it",module_of(target)));
        return Ok(address);
    }
    Err(format!("游戏接口内部偏移不匹配（target 0x{rva:x}，bytes={entry:02x?}），未修改游戏状态"))
}
fn module_of(address:usize)->String {
    #[link(name="kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleExW(flags:u32,name:*const u16,module:*mut usize)->i32;
        fn GetModuleFileNameW(module:usize,name:*mut u16,size:u32)->u32;
    }
    let mut module=0usize;
    // FROM_ADDRESS | UNCHANGED_REFCOUNT
    if unsafe {GetModuleHandleExW(0x4|0x2,address as *const u16,&mut module)}==0 {return " (not in a module)".into();}
    let mut name=[0u16;260];
    let n=unsafe {GetModuleFileNameW(module,name.as_mut_ptr(),260)} as usize;
    let path=String::from_utf16_lossy(&name[..n.min(260)]);
    format!(" ({}+{:x})",path.rsplit('\\').next().unwrap_or(&path),address-module)
}
pub unsafe fn install()->Result<(),String> {
    use hudhook::mh::{MhHook,MH_EnableHook};
    // Validate the containing function, owner accessor and HP-deduction call as well as the hook site.
    let func=super::items::checked_function(0x4489f0,&[0x4c,0x8b,0xdc,0x55,0x53,0x56,0x57,0x41,0x56,0x41,0x57,0x49,0x8d,0x6b,0x88,0x48,0x81,0xec,0x48,0x01,0,0])?;
    super::items::checked_relative(0x4489f0,func,0x448a3c,&[0x83,0xf8,0x01,0x75,0x24,0x48,0x8b,0xcb,0x48,0x8b,0xf3])?;
    super::items::checked_relative(0x4489f0,func,0x448a65,&[0x33,0xf6])?;
    super::items::checked_relative(0x4489f0,func,0x448b6c,&[0xf7,0xda,0xf3,0x0f,0x11,0x4c,0x24,0x28,0x88,0x4c,0x24,0x20,0x49,0x8b,0xcd,0xe8])?;
    let address=hook_site(func,SITE,SIGNATURE)? as *mut std::ffi::c_void;
    let after=hook_site(func,AFTER_SITE,AFTER_SIGNATURE)? as *mut std::ffi::c_void;
    let hook=unsafe {MhHook::new(address,entry as *mut std::ffi::c_void)}.map_err(|e|format!("Damage hook: {e:?}"))?;
    ORIGINAL.store(hook.trampoline() as usize,Ordering::Release);
    let after_hook=unsafe {MhHook::new(after,after_entry as *mut std::ffi::c_void)}.map_err(|e|format!("Damage observer hook: {e:?}"))?;
    AFTER_ORIGINAL.store(after_hook.trampoline() as usize,Ordering::Release);
    unsafe {MH_EnableHook(after)}.ok().map_err(|e|format!("Damage observer enable: {e:?}"))?;
    unsafe {MH_EnableHook(address)}.ok().map_err(|e|format!("Damage hook enable: {e:?}"))?;
    super::log("DAMAGE_HIT pre/post-HP interfaces installed; callbacks unset; channel order physical/magic/fire/lightning/holy");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn wraith_diagnostics_only_accept_enemy_impact_and_explosion_attacks() {
        for id in [7580480,7580481] {assert!(nightlord_wraith(id));}
        for id in [7580479,7580482,7580499,275800480,900051610,900051616] {assert!(!nightlord_wraith(id));}
    }
    #[test]
    fn deadeye_observes_hits_without_a_leech_tracker() {
        assert!(has_observer(0,1));
        assert!(has_observer(1,0));
        assert!(has_observer(1,1));
        assert!(!has_observer(0,0));
    }
    #[test]
    fn mixed_percent_and_invalid_channels_never_become_pure() {
        for i in 0..5 {
            let mut pure=[0.0;5];pure[i]=0.01;
            assert_eq!(pure_type(pure,[0.0;5]),Some(i));
            assert_eq!(pure_type([0.0;5],pure),Some(i));
            for j in 0..5 {if i!=j {let mut extra=[0.0;5];extra[j]=1.0;assert_eq!(pure_type(pure,extra),None);}}
        }
        for value in [f32::NAN,f32::INFINITY,-1.0] {assert_eq!(pure_type([value,1.0,0.0,0.0,0.0],[0.0;5]),None);}
        assert_eq!(pure_type([0.0;5],[0.0;5]),None);
    }
    #[test]
    fn filters_can_only_reduce_positive_damage_without_healing_or_immunity() {
        for request in [None,Some(-1),Some(0),Some(101),Some(i32::MAX)] {assert_eq!(reduced(100,request),100);}
        assert_eq!(reduced(100,Some(50)),50);assert_eq!(reduced(1,Some(1)),1);
        assert_eq!(reduced(0,Some(1)),0);assert_eq!(reduced(-10,Some(1)),-10);
    }
}

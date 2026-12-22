use crate::Run;

/// 本幕进度对应的递增档：首层 0，Boss 层 GROWTH_STEPS；仅新旅程启用
pub const GROWTH_STEPS:u8=11;
/// 无尽模式第 4 幕起每多一幕的敌人倍率（叠乘在第 3 幕基准与层内成长之上）：生命 ×1.18、攻击 ×1.08
pub const ENDLESS_HP_STEP:f32=1.18;
pub const ENDLESS_ATK_STEP:f32=1.08;
/// 写入游戏引擎 SpEffectParam 的安全上限：
/// - 原始 maxHpRate 过高会超过法环血量上限，导致 Boss 出场右半段血条直接为空；超出部分改由全属性减伤承担，保持等效血量不变。
/// - attackPowerRate 过高叠加律法/词条后会导致伤害计算溢出变成 0。
pub const ENDLESS_MAX_HP_RATE:f32=12.0;
pub const ENDLESS_MAX_ATK_RATE:f32=15.0;
/// 返回无尽模式第 4 幕及之后的额外幕数总倍率 (effective_hp_rate, attack_power_rate)；1–3 幕返回 None
pub fn endless_rates(act:u8)->Option<(f32,f32)> {
    if act<=3 {return None;}
    let extra=i32::from(act-3);
    Some((ENDLESS_HP_STEP.powi(extra).min(1000.0),ENDLESS_ATK_STEP.powi(extra).min(ENDLESS_MAX_ATK_RATE)))
}
/// 将无尽模式总倍率拆分为写入 SpEffectParam 的安全值：(max_hp_rate, damage_cut_rate, attack_power_rate)
pub fn endless_effect_params(act:u8)->Option<(f32,f32,f32)> {
    let (total_hp,atk)=endless_rates(act)?;
    let hp_rate=total_hp.min(ENDLESS_MAX_HP_RATE);
    let cut_rate=(hp_rate/total_hp).clamp(0.01,1.0);
    Some((hp_rate,cut_rate,atk))
}
pub fn growth_step(run:&Run,node:usize)->u8 {
    if run.scaling_rules==0 {return 0;}
    let (Some(node),Some(last))=(run.nodes.get(node),run.nodes.iter().map(|n|n.layer).max()) else{return 0};
    if last==0 {return 0;}
    ((node.layer.min(last)*usize::from(GROWTH_STEPS)+last/2)/last) as u8
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Class,NodeKind};
    #[test]
    fn growth_rises_through_the_act_and_peaks_at_the_boss() {
        for seed in 0..50 {
            let run=Run::new(seed,Class::Samurai);
            let boss=run.nodes.iter().position(|n|n.kind==NodeKind::Boss).unwrap();
            assert_eq!(growth_step(&run,boss),GROWTH_STEPS);
            for id in run.start_nodes() {assert_eq!(growth_step(&run,id),0);}
            for (a,b) in run.nodes.iter().enumerate().flat_map(|(a,n)|n.next.iter().map(move|b|(a,*b))) {assert!(growth_step(&run,a)<=growth_step(&run,b));}
        }
    }
    #[test]
    fn old_runs_keep_flat_enemy_strength() {
        let mut run=Run::new(3,Class::Samurai);let boss=run.nodes.iter().position(|n|n.kind==NodeKind::Boss).unwrap();
        let mut json:serde_json::Value=serde_json::from_str(&run.encode().unwrap()).unwrap();json.as_object_mut().unwrap().remove("scaling_rules");
        let old=Run::decode(&json.to_string()).unwrap();assert_eq!(growth_step(&old,boss),0);
        run.scaling_rules=0;assert_eq!(growth_step(&run,boss),0);
    }
    #[test]
    fn endless_unlocks_after_any_real_summit() {
        use crate::journal::{Outcome,Record};
        let run=Run::new(7,Class::Samurai);
        let lost=Record{result:Outcome::Dead,act:3,..Record::new(&run,vec![],vec![],0)};
        assert!(!crate::endless_unlocked(&[])&&!crate::endless_unlocked(std::slice::from_ref(&lost)));
        let won=Record{result:Outcome::Won,..lost.clone()};assert!(won.law.is_empty());
        assert!(crate::endless_unlocked(std::slice::from_ref(&won)),"a summit without any law is enough");
        assert!(!crate::endless_unlocked(&[Record{debug:true,..won}]));
        let old_endless=Record{endless:true,act:5,..lost.clone()};
        assert!(crate::endless_unlocked(&[old_endless]),"older endless runs that passed act 3 count");
        assert!(!crate::endless_unlocked(&[Record{endless:true,..lost}]),"dying in act 3 of an endless run does not");
    }
    #[test]
    fn endless_rates_match_the_published_table() {
        let near=|act:u8,hp:f32,atk:f32|{let (h,a)=endless_rates(act).unwrap();assert!((h/hp-1.0).abs()<0.03&&(a/atk-1.0).abs()<0.03,"act {act}: {h} {a}");};
        near(5,1.39,1.17);near(10,3.19,1.71);near(20,16.7,3.70);
    }
    #[test]
    fn endless_rates_and_multi_act_progression_work_past_act_three() {
        assert_eq!(endless_rates(1),None);
        assert_eq!(endless_rates(2),None);
        assert_eq!(endless_rates(3),None);
        let (hp4,atk4)=endless_rates(4).unwrap();
        assert!((hp4-ENDLESS_HP_STEP).abs()<1e-5 && (atk4-ENDLESS_ATK_STEP).abs()<1e-5);
        let (hp6,atk6)=endless_rates(6).unwrap();
        assert!(hp6>hp4 && atk6>atk4);
        let (raw_hp,cut,atk)=endless_effect_params(60).unwrap();
        assert_eq!(raw_hp,ENDLESS_MAX_HP_RATE);
        assert!(cut>0.01 && cut<0.02,"deep endless splits overflow HP into damage cut");
        assert!((raw_hp/cut-1000.0).abs()<1.0,"effective HP stays 1000x");
        assert_eq!(atk,ENDLESS_MAX_ATK_RATE);

        let mut run=Run::new(42,Class::Samurai);
        run.enable_contracts();
        run.set_endless(true).unwrap();
        run.validate().unwrap();
        for expected_act in 1..=30u8 {
            assert_eq!(run.act,expected_act);
            if run.contract_pending() {
                let seed=run.reward_seed();
                let class=run.class;
                let c=run.contract.as_mut().unwrap();
                if c.options()>0 {
                    c.choose(0,seed,class).unwrap();
                    if c.deepened {c.finish_deepen().unwrap();}
                    else {c.skip_gift().unwrap();}
                } else {
                    c.skip().unwrap();
                }
            }
            let _theme=crate::themes::for_run(&run);
            assert!(crate::party_game::act_seed(run.initial_seed.unwrap_or(run.seed),run.act).is_ok());
            assert!(run.physick_supply.queue(run.act,0));
            run.physick_supply.complete();
            let boss=run.nodes.iter().position(|n|n.kind==NodeKind::Boss).unwrap();
            run.debug_jump(boss).unwrap();
            run.enter(boss).unwrap();
            run.win_combat().unwrap();
            assert!(matches!(run.phase,crate::Phase::Reward{id,..} if id==boss));
            run.claim_reward(0).unwrap();
            assert_eq!(run.phase,crate::Phase::Map);
            assert_eq!(run.act,expected_act+1);
            let restored=Run::decode(&run.encode().unwrap()).unwrap();
            assert_eq!(restored,run);
        }
        // 30 幕后所有誓约已满级，契约自动完成不卡流程
        assert!(!run.contract_pending());
        let rec=crate::journal::Record::new(&run,vec![],vec![],0);
        assert!(rec.endless && rec.act==31);
        let score=crate::score::Score::of(&rec);
        assert_eq!(score.rank(),'S');
        assert_eq!(score.bosses,30);
        assert_eq!(score.floors,3*crate::score::FLOORS+27*crate::DEEP_FLOORS as u32+1);
    }
}

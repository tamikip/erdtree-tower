use serde::{Deserialize,Serialize};
use crate::RuleResult;

pub const RULES:[(&str,&str,i32);10]=[
    ("allow_invaders","允许入侵",1),("death_debuffs","死亡惩罚",1),("allow_summons","允许召唤",1),("always_spectate_on_death","死亡观战",1),
    ("enemy_health_scaling","敌人生命缩放",1000),("enemy_damage_scaling","敌人伤害缩放",1000),("enemy_posture_scaling","敌人削韧抗性缩放",1000),
    ("boss_health_scaling","Boss 生命缩放",1000),("boss_damage_scaling","Boss 伤害缩放",1000),("boss_posture_scaling","Boss 削韧抗性缩放",1000),
];
#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub struct Compatibility {
    pub tower_build:String,pub seamless_version:String,pub seamless_hash:String,pub assets:String,pub rules:[i32;10],
    /// 额外加载的纯客户端插件（文件名:哈希前 8 位）。只用来提示，不参与一致性检查；没有插件时不写入消息，和旧版本互通
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub plugins:Vec<String>,
    /// 通过插件 API 注册的玩法扩展 Mod（`mod_id@version`，按字典序排序）。联机时强校验全队一致；为空时不写入消息，兼容旧版本
    #[serde(default,skip_serializing_if="Vec::is_empty")]
    pub gameplay_mods:Vec<String>,
    /// 本机轻量环境诊断摘要（如 `pack=convergence;lang=zhocn;me3=1`），仅写入双方日志辅助联机排障，不参与一致性拦截；为空时不写入，兼容旧版本
    #[serde(default,skip_serializing_if="String::is_empty")]
    pub diag:String,
}
impl Compatibility {
    pub fn validate(&self)->RuleResult<()> {
        if [&self.tower_build,&self.seamless_hash,&self.assets].iter().any(|s|s.len()!=16||!s.bytes().all(|b|b.is_ascii_hexdigit()))
            ||self.seamless_version.is_empty()||self.seamless_version.len()>24||!self.seamless_version.bytes().all(|b|b.is_ascii_digit()||b==b'.')
            ||self.rules.iter().zip(RULES).any(|(&v,(_,_,max))|v<0||v>max)
            ||self.plugins.len()>32||self.plugins.iter().any(|p|p.is_empty()||p.chars().count()>96||p.chars().any(char::is_control))
            ||self.gameplay_mods.len()>64||self.gameplay_mods.iter().any(|m|m.is_empty()||m.chars().count()>96||m.chars().any(char::is_control))
            ||self.diag.len()>192||self.diag.chars().any(char::is_control){return Err("本机的爬塔联机信息异常。请在启动器里点「校验并修复文件」，然后重启游戏。".into());}
        Ok(())
    }
    pub fn check(&self,other:&Self)->RuleResult<()> {
        self.validate()?;other.validate()?;
        // 识别码只留前 4 位，方便玩家互相核对、也方便排查，不把整串哈希丢给玩家
        let short=|code:&str|code.chars().take(4).collect::<String>();
        if self.tower_build!=other.tower_build {
            return Err(format!("你和队友的爬塔版本不同。请所有人在启动器里更新到同一个最新版本，然后重启游戏。（版本码：你 {}，对方 {}）",short(&self.tower_build),short(&other.tower_build)));
        }
        if self.seamless_version!=other.seamless_version {
            return Err(format!("你和队友的无缝联机版本不同（你 {}，对方 {}）。请大家都使用爬塔自带的无缝联机：在启动器里点「校验并修复文件」，然后重启游戏。",self.seamless_version,other.seamless_version));
        }
        if self.seamless_hash!=other.seamless_hash {
            return Err(format!("你和队友的无缝联机文件不一样，可能有人替换过 ersc.dll。请所有人在启动器里点「校验并修复文件」，然后重启游戏。（文件码：你 {}，对方 {}）",short(&self.seamless_hash),short(&other.seamless_hash)));
        }
        if self.assets!=other.assets {
            return Err(format!("你和队友的爬塔场景资源不一致，可能有人的文件缺失或被改动过。请所有人在启动器里点「校验并修复文件」，然后重启游戏。（资源码：你 {}，对方 {}）",short(&self.assets),short(&other.assets)));
        }
        if self.gameplay_mods!=other.gameplay_mods {
            let show=|list:&[String]|if list.is_empty(){"无".to_string()}else{list.join("、")};
            return Err(format!("你和队友加载的玩法扩展 Mod 不一致（你：{}，对方：{}）。玩法扩展需要全队安装相同版本，请同步 plugins 文件夹后重启游戏。",show(&self.gameplay_mods),show(&other.gameplay_mods)));
        }
        // 无缝联机规则设置（rules）允许队友之间不同，组队时统一以房主为准，不再拦截握手
        Ok(())
    }
}
/// 无缝设置提示：队员与房主的 ersc_settings.ini 规则不同时提示以房主为准（不拦截组队）
pub fn rules_notice(host:&Compatibility,guest:&Compatibility)->Option<String> {
    let mut diffs=Vec::new();
    for (index,(_,label,max)) in RULES.iter().enumerate() {
        let (h,g)=(host.rules[index],guest.rules[index]);
        if h==g {continue;}
        let shown=|v:i32|if *max==1 {if v==1{"开".to_string()}else{"关".to_string()}}else{v.to_string()};
        diffs.push(format!("{label}：你 {} / 房主 {}",shown(g),shown(h)));
    }
    if diffs.is_empty() {return None;}
    Some(format!("你的无缝联机设置与房主不同（{}），本局以房主设置为准。",diffs.join("；")))
}
/// 插件提示：对方装的插件和本机不同时列出来（插件不影响组队，只帮大家知道出问题时先查哪里）
pub fn plugin_notice(peer:u64,mine:&Compatibility,theirs:&Compatibility)->Option<String> {
    let name=|p:&String|p.split(':').next().unwrap_or(p).to_string();
    let only_theirs:Vec<_>=theirs.plugins.iter().filter(|p|!mine.plugins.contains(p)).map(name).collect();
    let only_mine:Vec<_>=mine.plugins.iter().filter(|p|!theirs.plugins.contains(p)).map(name).collect();
    if only_theirs.is_empty()&&only_mine.is_empty() {return None;}
    let mut parts=Vec::new();
    if !only_theirs.is_empty() {parts.push(format!("队友 {peer} 装了插件：{}",only_theirs.join("、")));}
    if !only_mine.is_empty() {parts.push(format!("你装了队友没有的插件：{}",only_mine.join("、")));}
    Some(format!("{}。插件不影响组队，但遇到闪退或数值不同步时请先关掉插件再试。",parts.join("；")))
}
pub fn parse_rules(text:&str)->RuleResult<[i32;10]> {
    let mut found=[None;10];
    for line in text.trim_start_matches('\u{feff}').lines() {
        let line=line.split([';','#']).next().unwrap_or("").trim();
        let Some((key,value))=line.split_once('=') else{continue;};
        let Some(index)=RULES.iter().position(|(name,_,_)|*name==key.trim()) else{continue;};
        let (_,label,max)=RULES[index];
        if found[index].is_some(){return Err(format!("联机设置文件里「{label}」写了两次。请在启动器里重新保存一次联机设置，然后重启游戏。"));}
        let value=value.trim().parse::<i32>().ok().filter(|v|(0..=max).contains(v)).ok_or_else(||format!("联机设置「{label}」的数值无效。请在启动器里重新保存一次联机设置，然后重启游戏。"))?;
        found[index]=Some(value);
    }
    let mut values=[0;10];
    for (i,entry) in found.into_iter().enumerate(){values[i]=entry.ok_or_else(||format!("联机设置里缺少「{}」。请在启动器里重新保存一次联机设置，然后重启游戏。",RULES[i].1))?;}
    Ok(values)
}

//! 登顶时的选择：第 3 幕 Boss 倒下、进入传送门之后，选结算还是继续深入（见 Run::descend）。
//! 单人由玩家自己选；联机等全员进入传送门后由房主选，结果随开奖指令发给全队。

/// 一次登顶的选择进度
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq)]
pub struct Choice {asked:bool,picked:Option<bool>}
impl Choice {
    /// 可以开奖了：返回要不要继续深入；登顶还没选时返回 None，并开始询问。不是登顶的场次直接开奖
    pub fn resolve(&mut self,at_summit:bool)->Option<bool> {
        if !at_summit {return Some(false);}
        self.asked|=self.picked.is_none();
        self.picked
    }
    /// 正在等玩家选
    pub fn waiting(&self)->bool {self.asked&&self.picked.is_none()}
    /// 已经选好的答案
    pub fn answer(&self)->Option<bool> {self.picked}
    /// 玩家选好了（true 为继续深入）；没在询问时不理会
    pub fn pick(&mut self,descend:bool) {if self.waiting() {self.picked=Some(descend);}}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rewards_wait_for_the_choice_only_at_the_summit() {
        let mut normal=Choice::default();
        assert_eq!(normal.resolve(false),Some(false));assert!(!normal.waiting());
        for descend in [false,true] {
            let mut choice=Choice::default();
            choice.pick(true);assert!(!choice.waiting(),"nothing was asked yet");
            assert_eq!(choice.resolve(true),None);assert!(choice.waiting());
            assert_eq!(choice.resolve(true),None,"asking again does not skip the question");
            choice.pick(descend);assert!(!choice.waiting());
            choice.pick(!descend);assert_eq!(choice.resolve(true),Some(descend),"the first answer stands");
        }
    }
}

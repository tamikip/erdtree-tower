use serde::{Deserialize,Serialize};

#[derive(Clone,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LarvalGift {
    delivered_act:u8,
    target:Option<u64>,
}
impl Default for LarvalGift {
    fn default()->Self {Self{delivered_act:1,target:None}}
}
impl LarvalGift {
    pub fn pending(&self,act:u8)->bool {(2..=3).contains(&act)&&self.delivered_act<act}
    pub fn begin(&mut self,count:u64)->u64 {*self.target.get_or_insert(count.saturating_add(1))}
    pub fn complete(&mut self,act:u8,count:u64)->bool {
        if !self.pending(act)||!self.target.is_some_and(|target|count>=target){return false;}
        self.delivered_act=act;self.target=None;true
    }
    /// 玩家背包与仓库的泪滴幼体均已达上限时直接结清本幕发放，避免每帧卡死重试。
    pub fn complete_capped(&mut self,act:u8)->bool {
        if !self.pending(act){return false;}
        self.delivered_act=act;self.target=None;true
    }
    /// 推进到第 4 幕起不再补发前 3 幕的换幕幼体，清除挂起的目标计数以通过读档校验。
    pub fn clear_pending(&mut self) {
        self.target=None;
    }
    pub fn valid(&self,act:u8)->bool {
        (1..=act).contains(&self.delivered_act)&&self.target.is_none_or(|t|t>0&&t<=u32::MAX as u64&&self.pending(act))
    }
}

#[cfg(test)]
mod tests {
    use super::LarvalGift;

    #[test]
    fn complete_capped_marks_pending_act_delivered_and_clears_target() {
        let mut gift = LarvalGift::default();
        assert!(gift.pending(2));
        assert_eq!(gift.begin(699), 700);
        assert!(!gift.complete(2, 699));
        assert!(gift.complete_capped(2));
        assert!(!gift.pending(2));
        assert!(gift.valid(2));
        assert!(gift.pending(3));
    }
}

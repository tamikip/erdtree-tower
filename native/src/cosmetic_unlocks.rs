use erdtree_tower::{journal::Record,titles};

#[derive(Default)]
pub struct Unlocks {titles:Vec<u8>}
impl Unlocks {
    pub fn load(owner:(u32,i32))->Self {
        Self::parse(&std::fs::read_to_string(super::hub::path(owner,"cosmetics")).unwrap_or_default())
    }
    fn parse(text:&str)->Self {
        let mut result=Self::default();
        for line in text.lines() {
            let Some((kind,ids))=line.trim().split_once('=') else{continue;};
            for id in ids.split(',').filter_map(|s|s.trim().parse::<u8>().ok()) {
                match kind {
                    "titles" if titles::lookup(id).is_some()=>result.titles.push(id),
                    _=>{},
                }
            }
        }
        result
    }
    pub fn title(&self,id:u8,records:&[Record])->bool {
        titles::lookup(id).is_some()&&(self.titles.contains(&id)||titles::unlocked(id,records))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_grants_unlock_only_valid_cosmetics_without_run_records() {
        let grants=Unlocks::parse("titles=2,7,0,255,bad\nauras=5,9,255\nunknown=3");
        assert!(grants.title(2,&[])&&grants.title(7,&[]));
        assert!(!grants.title(3,&[])&&!grants.title(255,&[]));
        assert!(!grants.title(0,&[]));
    }
    #[test]
    fn no_grants_preserve_normal_unlocks() {
        let grants=Unlocks::parse("invalid");
        for title in titles::TITLES.iter() {assert_eq!(grants.title(title.id,&[]),titles::unlocked(title.id,&[]));}
    }
}

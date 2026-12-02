use erdtree_tower::{embers::Ember, localization::{to_traditional, translate_en}};
use std::collections::BTreeMap;

fn main() {
    if std::env::args().nth(1).as_deref()==Some("--shop") {
        let rows: Vec<_>=Ember::ALL.into_iter().map(|e|{
            let name=e.name();let effect=e.effect();
            serde_json::json!({"id":9_900_000+e.index(),"key":format!("{e:?}"),"icon":65000+e.icon_index(),
                "names":[name,to_traditional(name),translate_en(name)],"effects":[&effect,to_traditional(&effect),translate_en(&effect)]})
        }).collect();
        println!("{}",serde_json::to_string(&rows).unwrap());
        return;
    }
    let rows: BTreeMap<_, _> = Ember::ALL.into_iter().map(|ember| {
        let effect = ember.effect();
        let english = translate_en(&effect).into_owned();
        let traditional = to_traditional(&effect).into_owned();
        (9_900_000 + ember.index(), [effect, traditional, english])
    }).collect();
    println!("{}", serde_json::to_string(&rows).unwrap());
}

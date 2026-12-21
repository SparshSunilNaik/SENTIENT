use sentient_core::model::*;
use sentient_core::*;
fn main() {
    let mut w = new_world(3, WorldConfig { population: 100, ..Default::default() });
    w.run_days(200);
    let open = w.rumours.iter().filter(|r| r.resolved.is_none()).count();
    println!("rumours tracked {} (open {open})", w.rumours.len());
    let mut kinds = std::collections::BTreeMap::new();
    for r in &w.rumours {
        *kinds.entry(format!("{:?} {:?}", r.kind, r.resolved)).or_insert(0) += 1;
    }
    println!("{:?}", kinds);
    for r in w.rumours.iter().take(5) {
        let believers = w.citizens.iter().filter(|c| c.beliefs.iter().any(|b| b.key == r.key)).count();
        let spread = w.spread_log.iter().filter(|s| s.key == r.key).count();
        println!("{} | believers now {believers}, hops logged {spread}", r.text);
    }
    let news: usize = w.citizens.iter().map(|c| c.beliefs.iter().filter(|b| b.kind == BeliefKind::News).count()).sum();
    let heard: usize = w.spread_log.iter().filter(|s| s.via == BeliefSource::Heard).count();
    let paper: usize = w.spread_log.iter().filter(|s| s.via == BeliefSource::Newspaper).count();
    println!("news beliefs {news}, hops heard {heard}, from paper {paper}, log {}", w.spread_log.len());
}

use sentient_core::model::*;
use sentient_core::*;
use std::collections::BTreeMap;
fn main() {
    let mut w = new_world(3, WorldConfig { population: 100, ..Default::default() });
    let mut why: BTreeMap<String, u32> = BTreeMap::new();
    let mut shown = 0;
    for _ in 0..(8 * 56) {
        w.run_days(1);
        for e in w.drain_outbox() {
            if e.kind != EventKind::Evicted {
                continue;
            }
            let people: Vec<&Citizen> = e.actors.iter().map(|&a| &w.citizens[a as usize]).collect();
            let adults: Vec<&&Citizen> = people.iter().filter(|c| c.age >= 18).collect();
            let employed = adults.iter().filter(|c| c.job.is_some()).count();
            let retired = adults.iter().filter(|c| c.retired).count();
            let kids = people.len() - adults.len();
            let money: i64 = adults.iter().map(|c| c.money).sum();
            if shown < 10 {
                println!(
                    "{} | adults {} employed {} retired {} kids {} savings ${} | {}",
                    e.text,
                    adults.len(),
                    employed,
                    retired,
                    kids,
                    money / 100,
                    adults.iter().map(|c| format!("{}y {}", c.age, c.occupation(&w.businesses))).collect::<Vec<_>>().join("; ")
                );
                shown += 1;
            }
            *why.entry(format!("adults={} employed={} retired={} kids={}", adults.len(), employed, retired, kids.min(3))).or_default() += 1;
        }
    }
    let mut v: Vec<_> = why.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    println!("{:?}", &v[..v.len().min(10)]);
}

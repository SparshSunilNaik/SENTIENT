// Break down snapshot size by component after a long run.
use sentient_core::*;
fn main() {
    let days: u64 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(112);
    let mut w = new_world(777, WorldConfig { population: 80, ..Default::default() });
    w.run_days(days);
    let sz = |v: &dyn erased::Ser| v.len();
    let _ = sz;
    let total = w.to_json().len();
    let j = |x: &serde_json::Value| x.to_string().len();
    let v = serde_json::to_value(&w).unwrap();
    println!("total {total}");
    for k in [
        "citizens",
        "map",
        "buildings",
        "businesses",
        "households",
        "recent_events",
        "chronicle",
        "stats",
        "spread_log",
        "rumours",
        "clubs",
        "talk_feed",
    ] {
        println!("  {k:14} {}", j(&v[k]));
    }
    let mut parts = std::collections::BTreeMap::new();
    for c in v["citizens"].as_array().unwrap() {
        for (k, x) in c.as_object().unwrap() {
            *parts.entry(k.clone()).or_insert(0usize) += j(x);
        }
    }
    let mut p: Vec<_> = parts.into_iter().collect();
    p.sort_by_key(|x| std::cmp::Reverse(x.1));
    for (k, n) in p.iter().take(10) {
        println!("    citizen.{k:14} {n}");
    }
    println!("population {} (all records {})", w.population(), w.citizens.len());
}
mod erased {
    pub trait Ser {
        fn len(&self) -> usize;
    }
}

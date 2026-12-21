use sentient_core::*;
use std::collections::BTreeMap;
fn main() {
    let pop: u32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(50);
    let days: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(3);
    let t0 = std::time::Instant::now();
    let mut w = new_world(42, WorldConfig { population: pop, ..Default::default() });
    println!(
        "gen {:?} town={} map={}x{} buildings={} citizens={} businesses={}",
        t0.elapsed(),
        w.town,
        w.map.width,
        w.map.height,
        w.buildings.len(),
        w.citizens.len(),
        w.businesses.len()
    );
    let v = invariants::check(&w);
    if !v.is_empty() {
        println!("INVARIANTS at gen: {:?}", &v[..v.len().min(10)]);
    }
    for d in 0..days {
        let t = std::time::Instant::now();
        let mut acts: BTreeMap<String, u32> = BTreeMap::new();
        for h in 0..24 {
            w.step_n(60);
            if h == 10 || h == 15 || h == 20 || h == 2 {
                let mut m: BTreeMap<&str, u32> = BTreeMap::new();
                for c in w.active_citizens() {
                    *m.entry(c.activity.kind.label()).or_default() += 1;
                }
                acts.insert(format!("{:02}h", (h + 7) % 24), 0);
                println!("  day {} {:02}:00 {:?}", d, (6 + h + 1) % 24, m);
            }
        }
        let v = invariants::check(&w);
        let s = w.stats.back().cloned().unwrap_or_default();
        println!("day {} in {:?}: pop={} emp={} unemp={} biz={} friends={} rivals={} couples={} mood={:.2} stress={:.2} inter={} events={} violations={}",
            d, t.elapsed(), s.population, s.employed, s.unemployed, s.businesses_open, s.friendships, s.rivalries, s.couples, s.avg_mood, s.avg_stress, s.interactions, s.events, v.len());
        for x in v.iter().take(8) {
            println!("   ! {x}");
        }
    }
    let mut kinds: BTreeMap<String, u32> = BTreeMap::new();
    for e in &w.recent_events {
        *kinds.entry(format!("{:?}", e.kind)).or_default() += 1;
    }
    println!("events: {:?}", kinds);
    for e in w.recent_events.iter().filter(|e| e.importance >= 35).take(25) {
        println!("  [{}] {}", e.importance, e.text);
    }
    if let Some(ed) = w.chronicle.back() {
        println!("EDITION {}: {} — {}", ed.date, ed.lead.headline, ed.lead.body);
        for a in &ed.articles {
            println!("   * {} ", a.headline);
        }
    }
    let c = &w.citizens[3];
    println!(
        "{} decisions: {:?}",
        c.name(),
        c.decisions.back().map(|d| (d.chosen, d.candidates.iter().map(|k| (k.action, k.score)).collect::<Vec<_>>()))
    );
    println!("path cache {:?}", w.map.cache_stats());
    println!("snapshot bytes {}", w.to_json().len());
}

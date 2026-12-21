use sentient_core::model::*;
use sentient_core::*;
use std::collections::BTreeMap;
fn main() {
    let pop: u32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(50);
    let days: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(60);
    let seed: u64 = std::env::args().nth(3).and_then(|s| s.parse().ok()).unwrap_or(42);
    let mut w = new_world(seed, WorldConfig { population: pop, ..Default::default() });
    let t0 = std::time::Instant::now();
    for d in 0..days {
        w.run_days(1);
        let v = invariants::check(&w);
        if !v.is_empty() {
            println!("day {d} VIOLATIONS: {:?}", &v[..v.len().min(5)]);
            break;
        }
        if d % 5 == 4 || d == days - 1 {
            let s = w.stats.back().unwrap();
            println!("d{:>3} pop={:>3} emp={:>3} unemp={:>2} ret={:>2} biz={:>2} fr={:>3} riv={:>2} cpl={:>2} mood={:.2} str={:.2} wealth={} med={} gini={:.2} tre={} meal={} vac={} arr={} gdp={}",
              d, s.population, s.employed, s.unemployed, s.retired, s.businesses_open, s.friendships, s.rivalries, s.couples, s.avg_mood, s.avg_stress,
              economy::fmt_money(s.avg_wealth), economy::fmt_money(s.median_wealth), s.gini, economy::fmt_money(s.treasury), economy::fmt_money(s.meal_price), s.vacancies, s.arrears_households, economy::fmt_money(s.gdp));
        }
    }
    diag(&w);
    println!("elapsed {:?} ({:.1} days/s)", t0.elapsed(), days as f64 / t0.elapsed().as_secs_f64());
    for b in &w.businesses {
        let l = b.history.back().cloned().unwrap_or_default();
        println!(
            "  {:<26} {:?} {:?} cash={} staff={}/{} price={} stock={} units={} vis={} rev={} wages={} sup={} distress={} q={:.2}",
            b.name,
            b.kind,
            b.status,
            economy::fmt_money(b.cash),
            b.employees.len(),
            b.target_staff,
            economy::fmt_money(b.price),
            b.stock,
            l.units,
            l.visitors,
            economy::fmt_money(l.revenue),
            economy::fmt_money(l.wages),
            economy::fmt_money(l.supplies),
            b.distress_days,
            b.quality
        );
    }
    let mut kinds: BTreeMap<String, u32> = BTreeMap::new();
    for e in &w.recent_events {
        *kinds.entry(format!("{:?}", e.kind)).or_default() += 1;
    }
    println!("events(last {}): {:?}", w.recent_events.len(), kinds);
    for e in w.recent_events.iter().filter(|e| e.importance >= 45 && e.kind != EventKind::Gathering).rev().take(20) {
        println!("  d{} [{}] {}", e.tick / 1440, e.importance, e.text);
    }
}
#[allow(dead_code)]
fn diag(w: &World) {
    let a: Vec<_> = w.active_citizens().collect();
    let n = a.len() as f32;
    let f = |g: &dyn Fn(&model::Citizen) -> f32| a.iter().map(|c| g(c)).sum::<f32>() / n;
    println!(
        "needs food={:.0} energy={:.0} social={:.0} fun={:.0} memmood={:.2} stress={:.2} mems={:.1}",
        f(&|c| c.needs.food),
        f(&|c| c.needs.energy),
        f(&|c| c.needs.social),
        f(&|c| c.needs.fun),
        f(&|c| memory::memory_mood(c, w.tick)),
        f(&|c| c.stress),
        f(&|c| c.memories.len() as f32)
    );
    let mut kinds: BTreeMap<String, (u32, f32)> = BTreeMap::new();
    for c in &a {
        for m in &c.memories {
            let e = kinds.entry(format!("{:?}", m.kind)).or_default();
            e.0 += 1;
            e.1 += m.valence * m.strength(w.tick);
        }
    }
    println!("memory kinds (count, total weighted valence): {:?}", kinds);
}

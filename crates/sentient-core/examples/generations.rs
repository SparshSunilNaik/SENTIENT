// Long-horizon run: population, generations and the new systems over many virtual years.
use sentient_core::model::*;
use sentient_core::*;
use std::collections::BTreeMap;
fn main() {
    let pop: u32 = std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(100);
    let years: u64 = std::env::args().nth(2).and_then(|s| s.parse().ok()).unwrap_or(20);
    let seed: u64 = std::env::args().nth(3).and_then(|s| s.parse().ok()).unwrap_or(3);
    let mut w = new_world(seed, WorldConfig { population: pop, ..Default::default() });
    let mut counts: BTreeMap<String, u32> = BTreeMap::new();
    let t = std::time::Instant::now();
    let mut violations = 0;
    for y in 0..years {
        for _ in 0..sentient_core::time::DAYS_PER_YEAR {
            w.run_days(1);
            for e in w.drain_outbox() {
                *counts.entry(format!("{:?}", e.kind)).or_default() += 1;
            }
        }
        let v = invariants::check(&w);
        violations += v.len();
        if !v.is_empty() {
            println!("year {y} violations: {:?}", &v[..v.len().min(3)]);
        }
        let a: Vec<&Citizen> = w.active_citizens().collect();
        let kids = a.iter().filter(|c| c.age < 18).count();
        let elders = a.iter().filter(|c| c.age >= 66).count();
        let born_here = a.iter().filter(|c| c.born_day.is_some()).count();
        let gen2 = a.iter().filter(|c| c.parents.iter().any(|p| w.citizens[*p as usize].born_day.is_some())).count();
        let s = w.stats.back().unwrap();
        println!("year {:>2}: pop {:>3} kids {:>3} elders {:>2} born-here {:>3} 3rd-gen {:>2} employed {:>3} unemp {:>2} biz {:>2} clubs {} homes-owned {:>2} buildings {} mood {:.2} gini {:.2} snapshot {:.1}MB",
            y + 1, a.len(), kids, elders, born_here, gen2, s.employed, s.unemployed, s.businesses_open,
            w.clubs.iter().filter(|c| c.active).count(), w.households.iter().filter(|h| h.owned && !h.members.is_empty()).count(), w.buildings.len(), s.avg_mood, s.gini, w.to_json().len() as f64 / 1e6);
    }
    println!("elapsed {:?}, violations {violations}", t.elapsed());
    for k in [
        "Birth",
        "Death",
        "Inheritance",
        "Graduation",
        "MovedOut",
        "AmbitionAchieved",
        "AmbitionFailed",
        "AmbitionAbandoned",
        "HomePurchase",
        "Promotion",
        "CareerChange",
        "Reconciled",
        "ClubFounded",
        "ClubMeeting",
        "ClubDissolved",
        "ConstructionStarted",
        "ConstructionFinished",
        "Renovation",
        "RumourConfirmed",
        "RumourDisproved",
        "BusinessOpened",
        "BusinessClosed",
        "Arrival",
        "Departure",
        "Romance",
        "Breakup",
        "Evicted",
    ] {
        print!("{k}={} ", counts.get(k).copied().unwrap_or(0));
    }
    println!();
    let mut amb: BTreeMap<String, (u32, u32, u32)> = BTreeMap::new();
    for c in &w.citizens {
        for a in &c.ambitions {
            let e = amb.entry(format!("{:?}", a.kind)).or_default();
            match a.status {
                AmbitionStatus::Achieved => e.0 += 1,
                AmbitionStatus::Failed => e.1 += 1,
                AmbitionStatus::Abandoned => e.2 += 1,
                _ => {}
            }
        }
    }
    println!("ambitions (achieved, failed, abandoned): {:?}", amb);
}

// Diagnose why residents miss meetups: what was the absent person doing at the meeting time?
use sentient_core::model::*;
use sentient_core::*;
use std::collections::BTreeMap;
fn main() {
    let mut w = new_world(7, WorldConfig { population: 80, ..Default::default() });
    let mut pending: Vec<(u32, u32, u32, u64)> = vec![]; // (id, a, b, at)
    let mut reasons: BTreeMap<String, u32> = BTreeMap::new();
    let (mut kept, mut stood) = (0, 0);
    for _ in 0..(30 * 1440) {
        w.step();
        for c in w.citizens.iter() {
            for cm in &c.commitments {
                if c.id < cm.with && !pending.iter().any(|p| p.0 == cm.id) {
                    pending.push((cm.id, c.id, cm.with, cm.at_tick));
                }
            }
        }
        let now = w.tick;
        for p in pending.iter() {
            if now == p.3 + 20 {
                for who in [p.1, p.2] {
                    let c = &w.citizens[who as usize];
                    let arrived = c.commitments.iter().find(|x| x.id == p.0).map(|x| x.arrived).unwrap_or(false);
                    if !arrived {
                        let d = c.decisions.back().map(|d| format!("{:?}", d.chosen)).unwrap_or_default();
                        let has_meetup =
                            c.decisions.back().map(|d| d.candidates.iter().any(|k| k.action == ActionKind::Meetup)).unwrap_or(false);
                        if c.activity.kind == ActionKind::Work {
                            let j = c.job.as_ref().unwrap();
                            let clk = sentient_core::time::Clock::at(p.3);
                            println!(
                                "WORK CLASH: meet {:02}:{:02} {} | shift {}-{} at {:?} hired day {} | made tick day {}",
                                clk.hour,
                                clk.minute,
                                clk.weekday_name(),
                                j.shift_start / 60,
                                j.shift_end / 60,
                                w.businesses[j.business as usize].kind,
                                j.hired_day,
                                c.commitments.iter().find(|x| x.id == p.0).map(|x| x.made_tick / 1440).unwrap_or(0)
                            );
                        }
                        *reasons
                            .entry(format!("{:?} (last decision {d}, meetup considered: {has_meetup})", c.activity.kind))
                            .or_default() += 1;
                    }
                }
            }
        }
    }
    for e in w.recent_events.iter() {
        if e.kind == EventKind::StoodUp {
            stood += 1;
        }
    }
    for c in w.citizens.iter() {
        for m in &c.memories {
            if m.kind == MemoryKind::MeetupKept {
                kept += 1;
            }
        }
    }
    println!("stood-up events (recent window): {stood}, kept-memories: {kept}");
    let mut v: Vec<_> = reasons.into_iter().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    for (k, n) in v.iter().take(15) {
        println!("{n:5}  {k}");
    }
}

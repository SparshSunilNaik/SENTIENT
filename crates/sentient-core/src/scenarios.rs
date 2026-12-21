//! Reproducible starting scenarios. Each sets initial conditions only; what happens next
//! is up to the simulation.

use crate::control::{apply, Intervention, Mode};
use crate::model::*;
use crate::time::DAYS_PER_YEAR;
use crate::world::{World, WorldConfig};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Scenario {
    pub id: &'static str,
    pub title: &'static str,
    pub seed: u64,
    pub population: u32,
    pub summary: &'static str,
    pub watch_for: &'static str,
}

pub const SCENARIOS: &[Scenario] = &[
    Scenario {
        id: "prosperous",
        title: "Prosperous Town",
        seed: 1101,
        population: 80,
        summary: "Strong outside demand, affordable rents and friendly, agreeable residents.",
        watch_for: "Home purchases, new businesses, clubs and a baby boom. Does comfort last, or do rising prices catch up?",
    },
    Scenario {
        id: "crisis",
        title: "Economic Crisis",
        seed: 2202,
        population: 90,
        summary: "Outside demand has collapsed, supplies are expensive, rents are high and businesses start with thin reserves.",
        watch_for: "Closures and layoffs, rumours of struggling shops, evictions, people leaving, and who helps whom.",
    },
    Scenario {
        id: "growing",
        title: "Growing Settlement",
        seed: 3303,
        population: 50,
        summary: "A young town with high immigration, a generous population cap and almost no spare housing.",
        watch_for: "Building sites, young couples and births, and whether jobs keep up with newcomers.",
    },
    Scenario {
        id: "divided",
        title: "Divided Community",
        seed: 4404,
        population: 90,
        summary: "Two groups on opposite sides of town with different temperaments, interests and a history of distrust.",
        watch_for: "Separate social circles, rivalries across the divide, and whether workplaces, clubs or romance bridge it.",
    },
    Scenario {
        id: "generational",
        title: "Generational Town",
        seed: 5505,
        population: 90,
        summary: "An established town with four years of recorded history: births, deaths, inheritances and family trees.",
        watch_for: "Grandparents and grandchildren, life stories with long careers, and the town's archive.",
    },
    Scenario {
        id: "butterfly",
        title: "The Butterfly Experiment",
        seed: 6606,
        population: 70,
        summary: "Two identical towns. In the second, a single resident receives an unexpected $5,000 on the first morning.",
        watch_for: "How far one small difference spreads. Compare the two worlds in the Laboratory.",
    },
];

pub fn find(id: &str) -> Option<&'static Scenario> {
    SCENARIOS.iter().find(|s| s.id == id)
}

/// Build a scenario's world(s). Returns (name suffix, world) pairs; most scenarios produce one.
pub fn build(id: &str) -> Option<Vec<(&'static str, World)>> {
    let s = find(id)?;
    let base = |cfg: WorldConfig| crate::new_world(s.seed, WorldConfig { population: s.population, ..cfg });
    Some(match id {
        "prosperous" => {
            let mut w = base(WorldConfig { external_demand: 1.3, rent_multiplier: 0.8, ..Default::default() });
            for c in w.citizens.iter_mut() {
                c.personality.agreeableness = (c.personality.agreeableness + 0.15).min(0.98);
                c.values.community = (c.values.community + 0.15).min(0.98);
            }
            w.log_intervention("Scenario", "Prosperous Town: strong demand, affordable rents, agreeable residents".into());
            vec![("", w)]
        }
        "crisis" => {
            let mut w = base(WorldConfig { external_demand: 0.55, wholesale_multiplier: 1.5, rent_multiplier: 1.3, ..Default::default() });
            // Thin reserves: most business cash goes back to outside investors.
            for i in 0..w.businesses.len() {
                let cash = w.businesses[i].cash;
                crate::economy::transfer(
                    &mut w,
                    crate::economy::Account::Business(i as u32),
                    crate::economy::Account::External,
                    cash * 2 / 3,
                );
            }
            w.log_intervention("Scenario", "Economic Crisis: weak demand, dear supplies, high rents, thin business reserves".into());
            vec![("", w)]
        }
        "growing" => {
            let mut w = base(WorldConfig { immigration: 2.5, max_population: 260, ..Default::default() });
            for c in w.citizens.iter_mut().filter(|c| c.age >= 30 && c.age < 60) {
                c.age = 22 + (c.id % 12);
            }
            w.log_intervention("Scenario", "Growing Settlement: young residents, high immigration".into());
            vec![("", w)]
        }
        "divided" => {
            let mut w = base(WorldConfig::default());
            let mid = w.map.width / 2;
            let side: Vec<bool> = w
                .citizens
                .iter()
                .map(|c| w.households[c.household as usize].home.map(|h| w.buildings[h as usize].x < mid).unwrap_or(false))
                .collect();
            for (i, c) in w.citizens.iter_mut().enumerate() {
                if side[i] {
                    c.personality.openness = (c.personality.openness + 0.25).min(0.98);
                    c.values.adventure = (c.values.adventure + 0.2).min(0.98);
                    c.interests = vec![Interest::Reading, Interest::Music];
                } else {
                    c.personality.openness = (c.personality.openness - 0.25).max(0.02);
                    c.values.security = (c.values.security + 0.2).min(0.98);
                    c.interests = vec![Interest::Sport, Interest::Games];
                }
            }
            // A history of distrust between people who know each other across the divide.
            let n = w.citizens.len();
            for a in 0..n {
                for b in 0..n {
                    if a != b && side[a] != side[b] {
                        if let Some(r) = w.citizens[a].relations.get_mut(&(b as u32)) {
                            if r.bond == Bond::None {
                                r.affinity = (r.affinity - 0.35).max(-0.6);
                                r.trust = (r.trust - 0.2).max(0.0);
                            }
                        }
                    }
                }
            }
            w.log_intervention("Scenario", "Divided Community: west and east sides with different temperaments and old grudges".into());
            vec![("", w)]
        }
        "generational" => {
            let mut w = base(WorldConfig::default());
            w.log_intervention("Scenario", "Generational Town: four years of history simulated before you arrive".into());
            w.run_days(DAYS_PER_YEAR * 4);
            w.drain_outbox();
            vec![("", w)]
        }
        "butterfly" => {
            let a = base(WorldConfig::default());
            let mut b = a.clone();
            let who = b.active_citizens().filter(|c| c.age >= 18).map(|c| c.id).nth(7).unwrap_or(0);
            apply(&mut b, Mode::God, &Intervention::GrantMoney { citizen: who, amount: 500_000 }).ok();
            vec![("-a", a), ("-b", b)]
        }
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_scenario_builds_valid_and_reproducible_worlds() {
        for s in SCENARIOS.iter().filter(|s| s.id != "generational") {
            let a = build(s.id).unwrap();
            let b = build(s.id).unwrap();
            for ((_, wa), (_, wb)) in a.iter().zip(b.iter()) {
                assert!(crate::invariants::check(wa).is_empty(), "{}: {:?}", s.id, crate::invariants::check(wa));
                assert_eq!(wa.state_hash(), wb.state_hash(), "{} is not reproducible", s.id);
            }
        }
        let bf = build("butterfly").unwrap();
        assert_eq!(bf.len(), 2);
        assert_ne!(bf[0].1.state_hash(), bf[1].1.state_hash(), "the butterfly worlds should differ by one intervention");
    }
}

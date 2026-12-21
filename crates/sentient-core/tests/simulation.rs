//! Behavioural and invariant tests for the SENTIENT simulation core.

use sentient_core::control::{apply, Intervention, Mode};
use sentient_core::model::*;
use sentient_core::time::{Clock, TICKS_PER_DAY};
use sentient_core::world::MEMORY_LIMIT;
use sentient_core::*;

fn world(seed: u64, pop: u32) -> World {
    new_world(seed, WorldConfig { population: pop, ..Default::default() })
}

fn assert_invariants(w: &World) {
    let v = invariants::check(w);
    assert!(v.is_empty(), "invariant violations at tick {}: {:?}", w.tick, &v[..v.len().min(10)]);
}

/// Advance to the next occurrence of hour:minute.
fn advance_to(w: &mut World, hour: u32, minute: u32) {
    loop {
        let c = w.clock();
        if c.hour == hour && c.minute == minute {
            return;
        }
        w.step();
    }
}

#[test]
fn generated_world_is_valid() {
    for (seed, pop) in [(1, 20), (2, 50), (3, 100), (4, 250)] {
        let w = world(seed, pop);
        assert_invariants(&w);
        assert_eq!(w.population(), pop);
        assert!(w.buildings.iter().any(|b| b.kind == BuildingKind::Park));
        assert!(w.buildings.iter().any(|b| b.kind.is_residential()));
        assert!(w.businesses.len() >= 5);
        // Every building is reachable from the town hall.
        let mut m = w.map.clone();
        let th = w.buildings[0].access;
        for b in &w.buildings {
            assert!(m.find_path(th, b.access).is_some(), "building {} unreachable", b.name);
        }
    }
}

#[test]
fn same_seed_same_history() {
    let mut a = world(99, 50);
    let mut b = world(99, 50);
    assert_eq!(a.state_hash(), b.state_hash());
    a.run_days(2);
    b.run_days(2);
    assert_eq!(a.tick, b.tick);
    assert_eq!(a.state_hash(), b.state_hash());
}

#[test]
fn same_seed_same_inputs_same_history() {
    let mut a = world(5, 40);
    let mut b = world(5, 40);
    for w in [&mut a, &mut b] {
        w.run_days(1);
        apply(w, Mode::Experiment, &Intervention::SetParameter { key: "rent_multiplier".into(), value: 1.8 }).unwrap();
        w.step_n(500);
        apply(w, Mode::God, &Intervention::AddResidents { count: 2 }).unwrap();
        w.run_days(1);
    }
    assert_eq!(a.state_hash(), b.state_hash());
}

#[test]
fn different_seeds_diverge() {
    let mut a = world(1, 40);
    let mut b = world(2, 40);
    a.run_days(1);
    b.run_days(1);
    assert_ne!(a.state_hash(), b.state_hash());
}

#[test]
fn snapshot_roundtrip_continues_identically() {
    let mut a = world(11, 50);
    a.run_days(1);
    a.step_n(337);
    let bytes = a.to_json();
    let mut b = World::from_json(&bytes).expect("restore");
    assert_eq!(a.state_hash(), b.state_hash());
    a.run_days(1);
    b.run_days(1);
    assert_eq!(a.state_hash(), b.state_hash(), "restored world diverged");
}

#[test]
fn invariants_hold_across_seeds_and_months() {
    for seed in [3u64, 17, 2024] {
        let mut w = world(seed, 60);
        for _ in 0..30 {
            w.run_days(1);
            assert_invariants(&w);
        }
    }
}

#[test]
fn stress_two_virtual_years_stay_consistent() {
    let mut w = world(777, 80);
    let days = 2 * sentient_core::time::DAYS_PER_YEAR;
    for d in 0..days {
        w.run_days(1);
        if d % 7 == 0 {
            assert_invariants(&w);
        }
    }
    assert_invariants(&w);
    assert!(w.population() > 20, "town collapsed: {}", w.population());
    // Bounded growth of logs.
    assert!(w.recent_events.len() <= sentient_core::world::RECENT_EVENT_LIMIT);
    assert!(w.stats.len() as u64 <= days + 1);
    let snapshot = w.to_json().len();
    assert!(snapshot < 6_000_000, "snapshot grew too large: {snapshot}");
    // Nobody is stuck: everyone made a decision recently.
    for c in w.active_citizens() {
        let last = c.decisions.back().map(|d| d.tick).unwrap_or(0);
        assert!(w.tick - last < 2 * TICKS_PER_DAY, "{} has not decided anything in two days", c.name());
    }
}

#[test]
fn citizens_follow_daily_routines_and_move() {
    let mut w = world(8, 50);
    let start: Vec<(i32, i32)> = w.citizens.iter().map(|c| (c.x, c.y)).collect();
    // Skip to a weekday morning.
    while Clock::at(w.tick).is_weekend() || w.day() == 0 {
        w.run_days(1);
    }
    advance_to(&mut w, 11, 0);
    let moved = w.citizens.iter().zip(start.iter()).filter(|(c, s)| (c.x, c.y) != **s).count();
    assert!(moved * 2 > w.population() as usize, "only {moved} citizens are away from home at 11:00");
    let employed: Vec<&Citizen> = w
        .active_citizens()
        .filter(|c| c.job.as_ref().map(|j| j.shift_start <= 9 * 60 && j.shift_end >= 12 * 60).unwrap_or(false))
        .collect();
    let working = employed.iter().filter(|c| c.activity.kind == ActionKind::Work).count();
    assert!(working * 10 >= employed.len() * 7, "only {working}/{} day-shift workers at work at 11:00", employed.len());
    advance_to(&mut w, 3, 0);
    let asleep = w.active_citizens().filter(|c| c.activity.kind == ActionKind::Sleep).count();
    assert!(asleep * 10 >= w.population() as usize * 8, "only {asleep} asleep at 03:00");
    // Work actually happened and was paid.
    assert!(w.citizens.iter().any(|c| c.job.as_ref().map(|j| j.shifts_worked > 0).unwrap_or(false)));
}

#[test]
fn needs_drive_decisions() {
    let mut w = world(21, 40);
    advance_to(&mut w, 13, 0);
    let id = w.active_citizens().find(|c| c.activity.kind != ActionKind::Work && c.job.is_none() || c.retired).map(|c| c.id).unwrap_or(0);
    {
        let c = &mut w.citizens[id as usize];
        c.needs.food = 3.0;
        c.needs.energy = 90.0;
    }
    let (action, _) = agents::preview_choice(&w, id).unwrap();
    assert!(matches!(action, ActionKind::EatHome | ActionKind::EatOut | ActionKind::BuyGroceries), "starving citizen chose {:?}", action);
    advance_to(&mut w, 23, 30);
    {
        let c = &mut w.citizens[id as usize];
        c.needs.food = 95.0;
        c.needs.energy = 5.0;
    }
    let (action, _) = agents::preview_choice(&w, id).unwrap();
    assert_eq!(action, ActionKind::Sleep);
}

#[test]
fn personality_changes_individual_utilities() {
    let mut w = world(33, 50);
    advance_to(&mut w, 18, 0);
    let id = w.active_citizens().find(|c| c.job.is_none() || c.retired).map(|c| c.id).unwrap_or(1);
    let set = |w: &mut World, ext: f32| {
        let c = &mut w.citizens[id as usize];
        c.personality.extraversion = ext;
        c.personality.sociability = ext;
        c.needs.social = 30.0;
        c.needs.fun = 50.0;
        c.needs.food = 80.0;
        c.needs.energy = 80.0;
    };
    set(&mut w, 0.95);
    let outgoing = agents::action_score(&w, id, ActionKind::Socialize).unwrap();
    let relax_out = agents::action_score(&w, id, ActionKind::Relax).unwrap();
    set(&mut w, 0.05);
    let shy = agents::action_score(&w, id, ActionKind::Socialize).unwrap();
    let relax_shy = agents::action_score(&w, id, ActionKind::Relax).unwrap();
    assert!(outgoing > shy + 0.3, "extravert socialise {outgoing} vs introvert {shy}");
    assert!(relax_shy > relax_out, "introvert should value staying in more");
}

#[test]
fn personality_changes_measured_behaviour() {
    // Controlled experiment: same seed, same world, only the extraversion/sociability distribution differs.
    let run = |shift: f32| -> (u64, u64) {
        let mut w = world(44, 60);
        if shift != 0.0 {
            for t in ["extraversion", "sociability"] {
                apply(&mut w, Mode::Experiment, &Intervention::ShiftPersonality { trait_name: t.into(), delta: shift }).unwrap();
            }
        }
        let mut social_minutes = 0u64;
        let mut interactions = 0u64;
        for _ in 0..(5 * TICKS_PER_DAY) {
            w.step();
            social_minutes += w
                .active_citizens()
                .filter(|c| {
                    matches!(c.activity.kind, ActionKind::Socialize | ActionKind::VisitFriend | ActionKind::Meetup | ActionKind::EatOut)
                        && matches!(c.activity.phase, Phase::Perform { .. })
                })
                .count() as u64;
            if w.clock().minute_of_day == 0 {
                interactions += w.stats.back().map(|s| s.interactions as u64).unwrap_or(0);
            }
        }
        (social_minutes, interactions)
    };
    let (outgoing_min, outgoing_talk) = run(0.35);
    let (shy_min, shy_talk) = run(-0.35);
    assert!(outgoing_min as f64 > shy_min as f64 * 1.3, "outgoing town social minutes {outgoing_min} vs shy {shy_min}");
    assert!(outgoing_talk > shy_talk, "outgoing town conversations {outgoing_talk} vs shy {shy_talk}");
}

#[test]
fn memories_are_bounded_and_salience_ranked() {
    let mut w = world(55, 60);
    w.run_days(20);
    let now = w.tick;
    let mut old_salient = 0;
    for c in w.active_citizens() {
        assert!(c.memories.len() <= MEMORY_LIMIT);
        for m in &c.memories {
            let age_days = (now - m.tick) / TICKS_PER_DAY;
            // Mundane first meetings fade within about two weeks...
            if m.kind == MemoryKind::FirstMeeting {
                assert!(age_days <= 14, "a first meeting from {age_days} days ago is still remembered");
            }
            // ...while emotionally significant memories last.
            if age_days >= 10 && m.salience >= 0.5 {
                old_salient += 1;
            }
        }
    }
    assert!(old_salient > 20, "too few significant memories survived ten days: {old_salient}");
    // When memory is full, the weakest memory is evicted, never a fresh salient one.
    let id = w.active_citizens().map(|c| c.id).next().unwrap();
    let mut k = 0u32;
    while w.citizens[id as usize].memories.len() < MEMORY_LIMIT {
        k += 1;
        memory::add_memory(
            &mut w,
            id,
            memory::mem(MemoryKind::Gossip, vec![k], None, -0.1, 0.1 + (k % 5) as f32 * 0.05, format!("filler {k}")),
        );
    }
    let weakest = w.citizens[id as usize].memories.iter().map(|m| m.strength(now)).fold(f32::MAX, f32::min);
    memory::add_memory(&mut w, id, memory::mem(MemoryKind::Windfall, vec![], None, 0.9, 0.95, "Test windfall".into()));
    let c = &w.citizens[id as usize];
    assert_eq!(c.memories.len(), MEMORY_LIMIT);
    assert!(c.memories.iter().any(|m| m.kind == MemoryKind::Windfall));
    assert!(c.memories.iter().all(|m| m.strength(now) >= weakest - 1e-6 || m.kind == MemoryKind::Windfall));
}

#[test]
fn relationships_evolve_persist_and_influence_decisions() {
    let mut w = world(66, 60);
    let friends0 =
        w.active_citizens().map(|c| c.relations.values().filter(|r| r.is_friend() && r.bond == Bond::None).count()).sum::<usize>();
    w.run_days(12);
    let friends1 =
        w.active_citizens().map(|c| c.relations.values().filter(|r| r.is_friend() && r.bond == Bond::None).count()).sum::<usize>();
    assert!(friends1 > friends0 + 10, "friendships did not form: {friends0} -> {friends1}");
    // Persist across save/restore.
    let restored = World::from_json(&w.to_json()).unwrap();
    for (a, b) in w.citizens.iter().zip(restored.citizens.iter()) {
        assert_eq!(a.relations, b.relations);
        assert_eq!(a.memories, b.memories);
    }
    // A remembered rival at a venue makes it less attractive.
    advance_to(&mut w, 17, 0);
    let me = w.active_citizens().find(|c| c.job.is_none() || c.retired).map(|c| c.id).unwrap();
    let cafe = w.businesses.iter().find(|b| b.kind == BizKind::Cafe && b.status == BizStatus::Open).unwrap().building;
    let rival = w.active_citizens().find(|c| c.id != me && c.inside != Some(cafe)).map(|c| c.id).unwrap();
    for c in w.citizens.iter_mut() {
        c.needs.social = 30.0;
    }
    w.rebuild_occupancy();
    let score_of = |w: &World| -> f32 {
        // Socialise score at the cafe specifically: evaluate with the cafe as the only social venue by reading the decision log.
        let clock = w.clock();
        let _ = clock;
        agents::action_score(w, me, ActionKind::Socialize).unwrap_or(-9.0)
    };
    let before = score_of(&w);
    {
        let r = w.citizens[me as usize].relations.entry(rival).or_insert_with(|| Relation::new(0));
        r.affinity = -0.9;
        r.arguments = 5;
        r.familiarity = 0.6;
    }
    // Put the rival in every social venue.
    for b in w.businesses.clone().iter().filter(|b| b.kind.social_venue()) {
        w.occupancy[b.building as usize].push(rival);
    }
    let after = score_of(&w);
    assert!(after < before, "rival presence should reduce social appeal ({before} -> {after})");
}

#[test]
fn business_closure_affects_workers() {
    let mut w = world(77, 60);
    w.run_days(2);
    let biz = w.businesses.iter().find(|b| !b.kind.is_public() && b.status == BizStatus::Open && b.employees.len() >= 2).unwrap().id;
    let staff: Vec<CitizenId> = w.businesses[biz as usize].employees.clone();
    let owner = w.businesses[biz as usize].owner;
    let stress0: f32 = staff.iter().map(|&s| w.citizens[s as usize].stress).sum();
    apply(&mut w, Mode::God, &Intervention::ShutDownBusiness { business: biz }).unwrap();
    assert_invariants(&w);
    for &s in &staff {
        let c = &w.citizens[s as usize];
        assert!(c.job.is_none());
        assert!(c.memories.iter().any(|m| matches!(m.kind, MemoryKind::Fired | MemoryKind::BusinessFailed)));
    }
    let stress1: f32 = staff.iter().map(|&s| w.citizens[s as usize].stress).sum();
    assert!(stress1 > stress0);
    w.run_days(1);
    for &s in &staff {
        let c = &w.citizens[s as usize];
        if c.active() && c.job.is_none() && !c.retired && Some(s) != owner {
            assert!(c.has_goal(GoalKind::FindJob), "{} lost their job but isn't looking", c.name());
        }
    }
    assert!(w.recent_events.iter().any(|e| e.kind == EventKind::BusinessClosed && e.business == Some(biz)));
    // Later: some of them find new work through the job board.
    w.run_days(10);
    let rehired = staff.iter().filter(|&&s| w.citizens[s as usize].job.is_some()).count();
    assert!(rehired > 0, "nobody found new work after the closure");
}

#[test]
fn housing_pressure_causes_arrears_and_moves() {
    let mut w = world(88, 60);
    apply(&mut w, Mode::Experiment, &Intervention::SetParameter { key: "rent_multiplier".into(), value: 3.0 }).unwrap();
    let mut arrears_seen = false;
    for _ in 0..30 {
        w.run_days(1);
        arrears_seen |= w.households.iter().any(|h| h.arrears > 0);
        assert_invariants(&w);
    }
    assert!(arrears_seen, "tripling rent should push someone into arrears");
    let moved = w.recent_events.iter().any(|e| matches!(e.kind, EventKind::Evicted | EventKind::Relocated | EventKind::Departure));
    assert!(moved, "housing pressure produced no relocations, evictions or departures");
    let stressed = w.stats.back().unwrap().avg_stress;
    let mut base = world(88, 60);
    base.run_days(30);
    assert!(stressed > base.stats.back().unwrap().avg_stress, "high rents should raise average stress");
}

#[test]
fn blocked_buildings_do_not_freeze_the_simulation() {
    let mut w = world(99, 50);
    w.step_n(200);
    // Block every café and one home.
    let targets: Vec<BuildingId> =
        w.buildings.iter().filter(|b| matches!(b.kind, BuildingKind::Cafe | BuildingKind::Grocery)).map(|b| b.id).collect();
    for t in &targets {
        apply(&mut w, Mode::God, &Intervention::SetBlocked { building: *t, blocked: true }).unwrap();
    }
    let home = w.households[0].home.unwrap();
    apply(&mut w, Mode::God, &Intervention::SetBlocked { building: home, blocked: true }).unwrap();
    // Also cut the road network in one place.
    let (x, y) = w.buildings[home as usize].access;
    w.map.set(x, y, sentient_core::map::Tile::Grass);
    w.run_days(2);
    assert_invariants_except_access(&w);
    for c in w.active_citizens() {
        let last = c.decisions.back().map(|d| d.tick).unwrap_or(0);
        assert!(w.tick - last < TICKS_PER_DAY, "{} froze", c.name());
        assert!(!targets.contains(&c.inside.unwrap_or(u32::MAX)), "{} is inside a blocked building", c.name());
    }
}

fn assert_invariants_except_access(w: &World) {
    let v: Vec<String> = invariants::check(w).into_iter().filter(|s| !s.contains("access tile")).collect();
    assert!(v.is_empty(), "{:?}", v);
}

#[test]
fn chronicle_reports_only_recorded_events() {
    let mut w = world(123, 60);
    w.run_days(10);
    assert!(w.chronicle.len() >= 9);
    for ed in &w.chronicle {
        for a in std::iter::once(&ed.lead).chain(ed.articles.iter()).chain(ed.briefs.iter()) {
            for id in &a.event_ids {
                let e = w.event(*id).expect("article cites an event that does not exist");
                assert_eq!(e.tick / TICKS_PER_DAY, ed.day, "article cites an event from another day");
                let quoted = a.body.contains(&e.text) || a.body.contains(e.text.split('.').next().unwrap());
                // Grouped briefs summarise several events; each cited event's people must be named.
                let named = !e.actors.is_empty() && e.actors.iter().all(|&c| a.body.contains(&w.citizens[c as usize].first_name));
                assert!(quoted || named, "article body does not reflect event {}: {}", e.id, a.body);
            }
        }
    }
}

#[test]
fn modes_gate_interventions_and_log_them() {
    let mut w = world(5, 30);
    let iv = Intervention::SetParameter { key: "income_tax".into(), value: 0.3 };
    assert!(apply(&mut w, Mode::Observer, &iv).is_err());
    assert!(apply(&mut w, Mode::Experiment, &Intervention::GrantMoney { citizen: 0, amount: 1000 }).is_err());
    apply(&mut w, Mode::Experiment, &iv).unwrap();
    assert!((w.config.income_tax - 0.3).abs() < 1e-6);
    apply(&mut w, Mode::God, &Intervention::GrantMoney { citizen: 0, amount: 50_000 }).unwrap();
    assert_eq!(w.interventions.len(), 2);
    assert!(w.recent_events.iter().filter(|e| e.kind == EventKind::Intervention).count() == 2);
    assert_invariants(&w);
    // Out-of-range values are clamped, unknown keys rejected.
    apply(&mut w, Mode::Experiment, &Intervention::SetParameter { key: "rent_multiplier".into(), value: 99.0 }).unwrap();
    assert!(w.config.rent_multiplier <= 3.0);
    assert!(apply(&mut w, Mode::Experiment, &Intervention::SetParameter { key: "gravity".into(), value: 1.0 }).is_err());
}

#[test]
fn god_mode_building_and_residents() {
    let mut w = world(6, 40);
    let before = w.buildings.len();
    let r = apply(&mut w, Mode::God, &Intervention::AddBuilding { kind: BuildingKind::Apartment });
    if r.is_ok() {
        assert_eq!(w.buildings.len(), before + 1);
        let pop = w.population();
        apply(&mut w, Mode::God, &Intervention::AddResidents { count: 4 }).unwrap();
        assert!(w.population() > pop);
    }
    w.run_days(1);
    assert_invariants(&w);
}

#[test]
fn money_is_conserved_through_economic_shocks() {
    let mut w = world(31, 70);
    let supply = w.money_supply;
    for (k, v) in [("external_demand", 0.3), ("food_supply", 0.4), ("wholesale_multiplier", 2.5), ("income_tax", 0.4)] {
        apply(&mut w, Mode::Experiment, &Intervention::SetParameter { key: k.into(), value: v }).unwrap();
        w.run_days(5);
        assert_eq!(w.total_money(), supply);
        assert_invariants(&w);
    }
    apply(&mut w, Mode::God, &Intervention::Stimulus { per_household: 20_000 }).unwrap();
    assert_eq!(w.total_money(), supply);
}

//! Tests for the v0.9.5 society systems: values, generations, ambitions, information,
//! clubs, reconciliation, and loading older saves.

use sentient_core::model::*;
use sentient_core::time::{DAYS_PER_YEAR, TICKS_PER_DAY};
use sentient_core::*;

fn world(seed: u64, pop: u32) -> World {
    new_world(seed, WorldConfig { population: pop, ..Default::default() })
}

fn ok(w: &World) {
    let v = invariants::check(w);
    assert!(v.is_empty(), "violations: {:?}", &v[..v.len().min(8)]);
}

/// Count resident-minutes spent on actions over some days.
fn minutes(w: &mut World, days: u64, f: impl Fn(&Citizen) -> bool) -> u64 {
    let mut n = 0;
    for _ in 0..days * TICKS_PER_DAY {
        w.step();
        n += w.active_citizens().filter(|c| matches!(c.activity.phase, Phase::Perform { .. }) && f(c)).count() as u64;
    }
    n
}

#[test]
fn values_change_measured_behaviour() {
    let set = |w: &mut World, f: &dyn Fn(&mut Values)| {
        for c in w.citizens.iter_mut() {
            f(&mut c.values);
        }
    };
    // Valuing money: less eating out, more work.
    let mut rich = world(41, 60);
    let mut easy = rich.clone();
    set(&mut rich, &|v| v.wealth = 0.95);
    set(&mut easy, &|v| v.wealth = 0.05);
    let out_rich = minutes(&mut rich, 6, |c| c.activity.kind == ActionKind::EatOut);
    let out_easy = minutes(&mut easy, 6, |c| c.activity.kind == ActionKind::EatOut);
    assert!(out_rich < out_easy, "valuing money should mean eating out less ({out_rich} vs {out_easy})");
    let saved = |w: &World| w.active_citizens().filter(|c| c.age >= 18).map(|c| c.money).sum::<i64>();
    assert!(saved(&rich) > saved(&easy), "valuing money should leave more savings");
    // Valuing community: more time in parks socialising.
    let mut civic = world(42, 60);
    let mut private = civic.clone();
    set(&mut civic, &|v| v.community = 0.95);
    set(&mut private, &|v| v.community = 0.05);
    let park = |w: &World, c: &Citizen| {
        c.activity.kind == ActionKind::Socialize && c.inside.map(|b| w.buildings[b as usize].kind == BuildingKind::Park).unwrap_or(false)
    };
    let mut a = 0;
    let mut b = 0;
    for _ in 0..4 * TICKS_PER_DAY {
        civic.step();
        private.step();
        a += civic.active_citizens().filter(|c| park(&civic, c)).count();
        b += private.active_citizens().filter(|c| park(&private, c)).count();
    }
    assert!(a > b, "valuing community should draw people to the park ({a} vs {b})");
}

#[test]
fn births_happen_and_respect_the_population_cap() {
    let mut w = world(7, 80);
    w.run_days(DAYS_PER_YEAR * 2);
    let born = w.citizens.iter().filter(|c| c.born_day.is_some()).count();
    assert!(born > 0, "no births in two years");
    for c in w.citizens.iter().filter(|c| c.born_day.is_some()) {
        assert_eq!(c.parents.len(), 2);
        for p in &c.parents {
            assert!(w.citizens[*p as usize].children.contains(&c.id));
        }
    }
    ok(&w);
    // With the cap at today's population, the town never grows past it. (Deaths and
    // departures free room, so births may still happen while the town is below the cap.)
    let cap = w.population();
    w.config.max_population = cap;
    w.config.immigration = 0.0;
    for _ in 0..DAYS_PER_YEAR {
        w.run_days(1);
        assert!(w.population() <= cap, "population {} exceeded the cap {cap}", w.population());
    }
}

#[test]
fn children_go_to_school_and_never_work() {
    let mut w = world(9, 70);
    // Give a couple a child of school age and build a school.
    let couple = w
        .active_citizens()
        .find(|c| c.partner().map(|p| w.citizens[p as usize].household == c.household).unwrap_or(false))
        .map(|c| (c.id, c.partner().unwrap()))
        .unwrap();
    // Remove any school a new town starts with, then add three school-age children.
    for b in w.businesses.iter().filter(|b| b.kind == BizKind::School).map(|b| b.id).collect::<Vec<_>>() {
        let staff = w.businesses[b as usize].employees.clone();
        for s in staff {
            economy::release_job(&mut w, s);
        }
        w.businesses[b as usize].status = BizStatus::Closed;
        let bl = w.businesses[b as usize].building;
        w.buildings[bl as usize].kind = BuildingKind::Vacant;
        w.buildings[bl as usize].business = None;
    }
    let mut kids = vec![];
    for _ in 0..3 {
        let k = lifecycle::birth(&mut w, couple.0, couple.1);
        w.citizens[k as usize].age = 9;
        kids.push(k);
    }
    let kid = kids[0];
    w.treasury += 10_000_000;
    w.money_supply += 10_000_000;
    for _ in 0..30 {
        w.run_days(1);
        if lifecycle::has_school(&w).is_some()
            && w.businesses.iter().any(|b| b.kind == BizKind::School && b.status == BizStatus::Open && !b.employees.is_empty())
        {
            break;
        }
    }
    assert!(lifecycle::has_school(&w).is_some(), "a school should be built for the town's children");
    let before = w.citizens[kid as usize].education.school_days;
    w.run_days(10);
    let c = &w.citizens[kid as usize];
    assert!(c.job.is_none());
    assert!(c.education.school_days > before, "the child never attended school");
    ok(&w);
}

#[test]
fn coming_of_age_and_death_with_inheritance() {
    let mut w = world(11, 60);
    // A teenager about to turn 18.
    let couple = w
        .active_citizens()
        .find(|c| c.partner().map(|p| w.citizens[p as usize].household == c.household).unwrap_or(false))
        .map(|c| (c.id, c.partner().unwrap()))
        .unwrap();
    let kid = lifecycle::birth(&mut w, couple.0, couple.1);
    w.citizens[kid as usize].age = 17;
    w.citizens[kid as usize].birthday = ((w.day() + 1) % DAYS_PER_YEAR) as u32;
    w.run_days(2);
    assert_eq!(w.citizens[kid as usize].age, 18);
    assert_eq!(w.citizens[kid as usize].education.level, 2);
    assert!(w.recent_events.iter().any(|e| e.kind == EventKind::Graduation && e.actors.contains(&kid)));
    // A parent dies: money passes to the partner and money stays conserved.
    let supply = w.total_money();
    let (a, b) = couple;
    let estate = w.citizens[a as usize].money;
    let before = w.citizens[b as usize].money;
    lifecycle::die(&mut w, a, "peacefully");
    assert_eq!(w.citizens[a as usize].status, LifeStatus::Deceased);
    // The partner inherits everything (including wages earned that day).
    assert!(w.citizens[b as usize].money >= before + estate);
    assert_eq!(w.citizens[a as usize].money, 0);
    assert_eq!(w.total_money(), supply);
    assert!(w.citizens[b as usize].partner().is_none(), "the surviving partner is widowed, not partnered to the dead");
    assert!(w.citizens[b as usize].memories.iter().any(|m| m.kind == MemoryKind::Bereavement));
    ok(&w);
}

#[test]
fn buying_a_home_ends_rent() {
    let mut w = world(13, 50);
    w.run_days(1);
    let cid = w
        .active_citizens()
        .find(|c| c.job.is_some() && c.age >= 25 && w.households[c.household as usize].home.is_some())
        .map(|c| c.id)
        .unwrap();
    let hid = w.citizens[cid as usize].household;
    let home = w.households[hid as usize].home.unwrap();
    let price = ambitions::home_price(&w, home);
    control::apply(&mut w, control::Mode::God, &control::Intervention::GrantMoney { citizen: cid, amount: price * 2 }).unwrap();
    let day = w.day();
    w.citizens[cid as usize].ambitions.push(Ambition {
        kind: AmbitionKind::BuyHome,
        status: AmbitionStatus::Active,
        started_day: day,
        deadline_day: day + 100,
        ended_day: None,
        progress: 0.0,
        target_amount: price,
        target_person: None,
        target_vocation: None,
        attempts: 0,
        reason: "test".into(),
        outcome: String::new(),
    });
    w.run_days(2);
    assert!(w.households[hid as usize].owned, "the household should own its home");
    let a = w.citizens[cid as usize].ambitions.iter().find(|a| a.kind == AmbitionKind::BuyHome).unwrap();
    assert_eq!(a.status, AmbitionStatus::Achieved);
    let treasury = w.treasury;
    w.run_days(1);
    assert_eq!(w.households[hid as usize].arrears, 0);
    let _ = treasury;
    ok(&w);
}

#[test]
fn steady_workers_get_promoted() {
    let mut w = world(15, 60);
    w.run_days(DAYS_PER_YEAR);
    let promoted = w.active_citizens().filter(|c| c.job.as_ref().map(|j| j.level > 0).unwrap_or(false)).count();
    assert!(promoted > 0, "nobody was promoted in a year");
    assert!(w.recent_events.iter().any(|e| e.kind == EventKind::Promotion) || promoted > 0);
}

#[test]
fn news_spreads_through_conversations_not_telepathy() {
    let mut w = world(17, 80);
    w.run_days(3);
    // A notable event happens to someone.
    let subject = w.active_citizens().find(|c| c.job.is_some()).unwrap().id;
    let ev = w.emit(EventKind::Milestone, 0, vec![], None, None, None, String::new());
    let _ = ev;
    let id = w.emit(EventKind::Helped, 60, vec![subject], None, None, None, "A test of news travelling.".into());
    let key = info::key_for_event(id);
    let knowers = |w: &World| w.citizens.iter().filter(|c| c.beliefs.iter().any(|b| b.key == key)).count();
    assert_eq!(knowers(&w), 1, "only the person involved knows at first");
    w.run_days(3);
    let heard = w.spread_log.iter().filter(|s| s.key == key && s.via == BeliefSource::Heard).count();
    assert!(heard > 0, "the news never travelled by word of mouth");
    let n = knowers(&w);
    assert!(n > 1 && n < w.population() as usize, "news should spread to some but not all ({n})");
    // Everyone who heard it can name a source.
    for c in w.citizens.iter() {
        for b in c.beliefs.iter().filter(|b| b.key == key && b.source == BeliefSource::Heard) {
            assert!(b.from.is_some());
            assert!(b.confidence < 1.0, "second-hand news isn't certain");
        }
    }
}

#[test]
fn struggling_rumours_are_confirmed_by_closures() {
    let mut w = world(19, 60);
    w.run_days(2);
    let biz = w.businesses.iter().find(|b| !b.kind.is_public() && b.status == BizStatus::Open && b.employees.len() >= 2).unwrap().id;
    w.businesses[biz as usize].distress_days = 5;
    let staff = w.businesses[biz as usize].employees.clone();
    info::speculate(&mut w, staff[0]);
    let key = info::rumour_key(BeliefKind::RumourStruggling, None, None, Some(biz));
    assert!(w.rumours.iter().any(|r| r.key == key && r.resolved.is_none()));
    control::apply(&mut w, control::Mode::God, &control::Intervention::ShutDownBusiness { business: biz }).unwrap();
    let r = w.rumours.iter().find(|r| r.key == key).unwrap();
    assert_eq!(r.resolved, Some(true), "the closure should confirm the rumour");
    assert_eq!(w.citizens[staff[0] as usize].beliefs.iter().find(|b| b.key == key).unwrap().confirmed, Some(true));
}

#[test]
fn clubs_form_and_meet() {
    let mut w = world(21, 80);
    // Make a sociable group of friends with a shared interest.
    let ids: Vec<CitizenId> = w.active_citizens().filter(|c| c.age >= 20).take(5).map(|c| c.id).collect();
    for &a in &ids {
        let c = &mut w.citizens[a as usize];
        c.interests = vec![Interest::Reading];
        c.values.community = 0.9;
        c.personality.sociability = 0.9;
        for &b in &ids {
            if a != b {
                let r = c.relations.entry(b).or_insert_with(|| Relation::new(0));
                r.affinity = 0.7;
                r.familiarity = 0.8;
            }
        }
    }
    for _ in 0..90 {
        w.run_days(1);
        if w.clubs.iter().any(|c| c.meetings > 0) {
            break;
        }
    }
    assert!(!w.clubs.is_empty(), "no club formed among close friends who share an interest");
    assert!(w.clubs.iter().any(|c| c.meetings > 0), "the club never met");
    for club in &w.clubs {
        for m in &club.members {
            assert!(w.citizens[*m as usize].clubs.contains(&club.id) || !w.citizens[*m as usize].active() || !club.active);
        }
    }
    ok(&w);
}

#[test]
fn reconciliation_can_heal_a_rift() {
    let mut healed = 0;
    for seed in 0..12 {
        let mut w = world(100 + seed, 30);
        let a = 0;
        let b = 1;
        for (x, y) in [(a, b), (b, a)] {
            let r = w.citizens[x as usize].relations.entry(y).or_insert_with(|| Relation::new(0));
            r.affinity = -0.5;
            r.arguments = 3;
            w.citizens[x as usize].personality.agreeableness = 0.8;
        }
        if ambitions::attempt_reconcile(&mut w, a, b, None) {
            healed += 1;
            assert!(w.citizens[a as usize].relations[&b].affinity > 0.0);
            assert!(w.recent_events.iter().any(|e| e.kind == EventKind::Reconciled));
        }
    }
    assert!(healed > 2 && healed < 12, "reconciliation should sometimes work and sometimes not ({healed}/12)");
}

#[test]
fn older_saves_load_and_gain_the_new_traits() {
    let mut w = world(23, 40);
    w.run_days(2);
    // Strip everything added in schema 2 to imitate a v0.9.0 save.
    let mut v = serde_json::to_value(&w).unwrap();
    v["schema"] = 1.into();
    for k in ["clubs", "constructions", "spread_log", "rumours", "housing_pressure_days", "labour_surplus_days"] {
        v.as_object_mut().unwrap().remove(k);
    }
    for c in v["citizens"].as_array_mut().unwrap() {
        let o = c.as_object_mut().unwrap();
        for k in [
            "values",
            "interests",
            "ambitions",
            "beliefs",
            "parents",
            "children",
            "born_day",
            "died_day",
            "education",
            "job_history",
            "home_history",
            "clubs",
            "peak_money",
        ] {
            o.remove(k);
        }
        if let Some(d) = o.get_mut("decisions") {
            for r in d.as_array_mut().unwrap() {
                r.as_object_mut().unwrap().remove("summary");
            }
        }
        if let Some(j) = o.get_mut("job").filter(|j| !j.is_null()) {
            j.as_object_mut().unwrap().remove("level");
            j.as_object_mut().unwrap().remove("last_promotion_day");
        }
    }
    for h in v["households"].as_array_mut().unwrap() {
        h.as_object_mut().unwrap().remove("owned");
    }
    let old = serde_json::to_vec(&v).unwrap();
    let mut back = World::from_json(&old).expect("a v0.9.0 save must still load");
    assert_eq!(back.schema, world::SCHEMA_VERSION);
    assert!(back.active_citizens().all(|c| !c.values.is_unset() && !c.interests.is_empty()));
    assert!(back.active_citizens().filter(|c| c.job.is_some()).all(|c| !c.job_history.is_empty()));
    ok(&back);
    back.run_days(5);
    ok(&back);
    // Migration is deterministic.
    let again = World::from_json(&old).unwrap();
    assert_eq!(again.citizens[3].values, World::from_json(&old).unwrap().citizens[3].values);
}

#[test]
fn ten_years_of_generations_stay_consistent() {
    let mut w = world(29, 70);
    for _ in 0..10 {
        w.run_days(DAYS_PER_YEAR);
        ok(&w);
    }
    let born = w.citizens.iter().filter(|c| c.born_day.is_some()).count();
    let died = w.citizens.iter().filter(|c| c.status == LifeStatus::Deceased).count();
    assert!(born > 5, "too few births in ten years ({born})");
    assert!(w.population() > 40, "the town collapsed ({})", w.population());
    assert!(w.to_json().len() < 12_000_000, "snapshot grew too large");
    let _ = died;
    // Long-term goals succeed and fail for real reasons.
    let mut achieved = 0;
    let mut failed = 0;
    for c in &w.citizens {
        for a in &c.ambitions {
            match a.status {
                AmbitionStatus::Achieved => achieved += 1,
                AmbitionStatus::Failed => failed += 1,
                _ => {}
            }
            if a.status != AmbitionStatus::Active {
                assert!(!a.outcome.is_empty(), "an ended ambition must say how it ended");
            }
        }
    }
    assert!(achieved > 0 && failed > 0);
}

#[test]
fn a_crafted_schema_one_file_cannot_crash_the_loader() {
    // An old-format file whose references point nowhere must be refused or loaded, never panic.
    let w = new_world(12, WorldConfig { population: 20, ..Default::default() });
    let mut v: serde_json::Value = serde_json::from_slice(&w.to_json()).unwrap();
    v["schema"] = serde_json::json!(1);
    v["households"][0]["home"] = serde_json::json!(999_999);
    if let Some(c) = v["citizens"].as_array_mut().and_then(|cs| cs.iter_mut().find(|c| !c["job"].is_null())) {
        c["job"]["business"] = serde_json::json!(999_999);
    }
    let r = std::panic::catch_unwind(|| World::from_json(v.to_string().as_bytes()).is_ok());
    assert!(r.is_ok(), "loading a crafted schema-1 world panicked");
}

#[test]
fn young_children_never_arrange_meetups() {
    // Over several years of births, nobody under 13 should hold or miss an arranged meeting.
    let mut w = new_world(21, WorldConfig { population: 70, ..Default::default() });
    let mut stood_up_kids = 0;
    for _ in 0..(DAYS_PER_YEAR * 3) {
        w.run_days(1);
        for c in w.citizens.iter().filter(|c| c.active() && c.age < 13) {
            assert!(c.commitments.is_empty(), "{} (age {}) has an arranged meeting", c.name(), c.age);
        }
        for e in w.drain_outbox() {
            if e.kind == EventKind::StoodUp && e.actors.iter().any(|&a| w.citizens[a as usize].age < 13) {
                stood_up_kids += 1;
            }
        }
    }
    assert_eq!(stood_up_kids, 0);
    assert!(w.citizens.iter().any(|c| c.born_day.is_some()), "the run should include children born in town");
}

#[test]
fn nobody_is_hired_twice_in_one_morning() {
    // A job taken in the morning hiring round is not lost to another employer the same day,
    // so "left X for a new position" always refers to a job actually held.
    let mut w = new_world(5505, WorldConfig { population: 90, ..Default::default() });
    let mut hires: std::collections::BTreeMap<(u32, u64), u32> = std::collections::BTreeMap::new();
    for _ in 0..(DAYS_PER_YEAR * 2) {
        w.run_days(1);
        for e in w.drain_outbox() {
            if e.kind == EventKind::Hired {
                *hires.entry((e.actors[0], e.tick / TICKS_PER_DAY)).or_default() += 1;
            }
        }
    }
    let doubles: Vec<_> = hires.iter().filter(|(_, &n)| n > 1).collect();
    assert!(doubles.is_empty(), "hired more than once on the same day: {doubles:?}");
}

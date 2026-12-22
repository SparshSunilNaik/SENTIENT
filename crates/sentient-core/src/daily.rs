//! Daily and hourly processes: goals, careers, housing, migration, weather, statistics.

use crate::economy::{self, fmt_money, release_job, transfer, Account, RETIREMENT_AGE};
use crate::memory::{add_memory, mem};
use crate::model::*;
use crate::rng::{noise01, Rng};
use crate::time::{Clock, Season, DAYS_PER_YEAR, TICKS_PER_DAY};
use crate::world::{DayStats, World, RELATION_LIMIT, STATS_LIMIT};
use crate::worldgen::{new_citizen, FIRST_NAMES, LAST_NAMES};

pub fn end_of_day(w: &mut World) {
    let ended = w.day().saturating_sub(1);
    crate::chronicle::publish_edition(w, ended);
    people_daily(w);
    crate::lifecycle::daily(w);
    economy::daily(w);
    housing_daily(w);
    crate::ambitions::daily(w);
    entrepreneurship(w);
    migration(w);
    crate::community::daily(w);
    crate::development::daily(w);
    crate::info::daily(w);
    if w.day().is_multiple_of(7) {
        crate::ambitions::promotions(w);
        crate::development::renovations(w);
    }
    crate::ambitions::sync_histories(w);
    record_stats(w, ended);
    milestones(w);
    w.interactions_today = 0;
    w.gatherings_today.clear();
}

fn daily_cost(w: &World, c: &Citizen) -> Money {
    let h = &w.households[c.household as usize];
    let adults = h.members.iter().filter(|&&m| w.citizens[m as usize].active() && w.citizens[m as usize].age >= 18).count().max(1) as Money;
    let rent =
        if h.owned { 0 } else { h.home.map(|b| (w.buildings[b as usize].rent as f32 * w.config.rent_multiplier) as Money).unwrap_or(0) };
    rent / adults + 1_400
}

pub fn median_wage(w: &World) -> Money {
    let mut v: Vec<Money> = w.citizens.iter().filter(|c| c.active()).filter_map(|c| c.job.as_ref().map(|j| j.wage)).collect();
    if v.is_empty() {
        return 1_800;
    }
    v.sort();
    v[v.len() / 2]
}

fn people_daily(w: &mut World) {
    let now = w.tick;
    let yesterday = Clock::at(now.saturating_sub(1));
    let day_of_year = (w.day() % DAYS_PER_YEAR) as u32;
    let median = median_wage(w);
    let n = w.citizens.len();
    for i in 0..n {
        if !w.citizens[i].active() {
            // A season after leaving or dying, only the life record is kept.
            let c = &mut w.citizens[i];
            let since = c.died_day.unwrap_or(c.arrived_day);
            if w.tick / TICKS_PER_DAY > since + crate::time::DAYS_PER_SEASON * 2 || c.died_day.is_none() {
                c.relations.retain(|_, r| r.bond != Bond::None);
                c.memories.retain(|m| m.salience >= 0.6);
                c.venue_pref.clear();
            }
            continue;
        }
        let cid = i as CitizenId;
        // --- attendance
        if let Some(j) = w.citizens[i].job.clone() {
            let bk = w.businesses[j.business as usize].kind;
            let workday = !yesterday.is_weekend() || bk.open_weekends();
            if workday && !j.worked_today && !j.manager {
                let jm = w.citizens[i].job.as_mut().unwrap();
                jm.absences += 1;
                if jm.absences >= 4 {
                    let reason = "repeatedly missing shifts";
                    economy::fire(w, j.business, cid, reason);
                }
            }
            if w.day().is_multiple_of(7) {
                if let Some(jm) = w.citizens[i].job.as_mut() {
                    jm.absences /= 2;
                }
            }
        }
        // --- birthdays & retirement
        if w.citizens[i].birthday == day_of_year {
            w.citizens[i].age += 1;
            let age = w.citizens[i].age;
            let name = w.citizens[i].name();
            let imp = if age.is_multiple_of(10) { 30 } else { 12 };
            w.emit(EventKind::Birthday, imp, vec![cid], None, None, None, format!("{name} turned {age}."));
            crate::lifecycle::on_birthday(w, cid);
            if age >= RETIREMENT_AGE && !w.citizens[i].retired {
                w.citizens[i].retired = true;
                let left = release_job(w, cid);
                let where_ = left.map(|b| format!(" after years at {}", w.businesses[b as usize].name)).unwrap_or_default();
                w.emit(EventKind::Retired, 40, vec![cid], None, left, None, format!("{name} retired{where_}."));
                if let Some(b) = left {
                    if w.businesses[b as usize].owner == Some(cid) {
                        // Retiring owners hand the business to outside management.
                        w.businesses[b as usize].owner = None;
                    }
                }
            }
        }
        // Children and teenagers are looked after: no rent, jobs or money worries.
        if w.citizens[i].age < crate::lifecycle::ADULT_AGE {
            maintain_relations(w, i, now);
            let c = &mut w.citizens[i];
            c.stress *= 0.8;
            c.goals.retain(|g| g.kind == GoalKind::MakeFriends);
            continue;
        }
        // --- stress from finances
        let cost = daily_cost(w, &w.citizens[i]);
        let c = &w.citizens[i];
        let runway = c.money as f32 / cost.max(1) as f32;
        let arrears = w.households[c.household as usize].arrears > 0;
        let fin = (1.0 - runway / 20.0).clamp(0.0, 1.0)
            + if arrears { 0.2 } else { 0.0 }
            + if c.job.is_none() && !c.retired { 0.12 } else { 0.0 };
        let target = (fin * (1.25 - c.personality.stability * 0.5)).clamp(0.0, 1.0);
        let c = &mut w.citizens[i];
        c.stress = (c.stress * 0.75 + target * 0.25).clamp(0.0, 1.0);
        if c.money < 1_000 {
            c.days_broke += 1;
        } else {
            c.days_broke = 0;
        }
        // --- job satisfaction
        if let Some(j) = w.citizens[i].job.clone() {
            let b = &w.businesses[j.business as usize];
            let c = &w.citizens[i];
            let mut friends = 0.0;
            let mut rivals = 0.0;
            for &e in &b.employees {
                if let Some(r) = c.relations.get(&e) {
                    if r.is_rival() {
                        rivals += 1.0;
                    } else if r.is_friend() {
                        friends += 1.0;
                    }
                }
            }
            let owner_aff = b.owner.filter(|&o| o != cid).and_then(|o| c.relations.get(&o)).map(|r| r.affinity).unwrap_or(0.0);
            let target = 0.5 + (j.wage as f32 / median as f32 - 1.0) * 0.4 + friends * 0.06 - rivals * 0.25 + owner_aff * 0.2
                - if b.distress_days > 3 { 0.1 } else { 0.0 }
                + if j.manager { 0.25 } else { 0.0 };
            let c = &mut w.citizens[i];
            c.job_satisfaction = (c.job_satisfaction * 0.85 + target.clamp(0.0, 1.0) * 0.15).clamp(0.0, 1.0);
            // Quit when miserable and able to afford it.
            let risk = c.personality.risk;
            if !j.manager && c.job_satisfaction < 0.2 && c.money > cost * 14 && w.rng.chance(0.2 * (risk + 0.3)) {
                let rival = w.businesses[j.business as usize]
                    .employees
                    .iter()
                    .copied()
                    .find(|e| w.citizens[i].relations.get(e).map(|r| r.is_rival()).unwrap_or(false));
                let bname = w.businesses[j.business as usize].name.clone();
                let building = w.businesses[j.business as usize].building;
                release_job(w, cid);
                let name = w.citizens[i].name();
                let (text, parts, summary) = match rival {
                    Some(r) => {
                        let rn = w.citizens[r as usize].name();
                        (
                            format!("{name} quit {bname}, unable to keep working alongside {rn}."),
                            vec![r],
                            format!("Quit {bname} because of {rn}"),
                        )
                    }
                    None => (format!("{name} quit {bname}, saying the job was no longer worth it."), vec![], format!("Quit {bname}")),
                };
                let mut actors = vec![cid];
                actors.extend(parts.iter().copied());
                let ev = w.emit(EventKind::Quit, 45, actors, Some(building), Some(j.business), None, text);
                let mut m = mem(MemoryKind::Quit, parts, Some(building), -0.2, 0.7, summary);
                m.event = Some(ev);
                add_memory(w, cid, m);
            }
        } else if !w.citizens[i].retired {
            w.citizens[i].days_unemployed += 1;
        }
        maintain_relations(w, i, now);
        // --- relationships that have gone cold end
        let cold: Vec<CitizenId> =
            w.citizens[i].relations.iter().filter(|(_, r)| r.bond == Bond::Partner && r.affinity < 0.1).map(|(&o, _)| o).collect();
        for o in cold {
            if w.citizens[o as usize].active() && w.rng.chance(0.3) {
                crate::social::breakup(w, cid, o);
            }
        }
        // --- spending on things from outside town (holidays, online orders) grows with savings
        {
            let m = w.citizens[i].money;
            if m > 500_000 {
                let spend = (m - 500_000) / 100;
                crate::economy::transfer(w, Account::Citizen(cid), Account::External, spend);
            }
        }
        // --- restlessness
        {
            let c = &mut w.citizens[i];
            if c.job.is_none() && !c.retired && c.days_unemployed > 14 && c.money < 15_000 {
                c.restlessness += 0.07 + (1.0 - c.personality.stability) * 0.05;
            } else {
                c.restlessness *= 0.9;
            }
        }
        refresh_goals(w, cid);
    }
    // Departures of the persistently stuck.
    let leaving: Vec<CitizenId> = w.citizens.iter().filter(|c| c.active() && c.restlessness > 1.0).map(|c| c.id).collect();
    for cid in leaving {
        if w.citizens[cid as usize].active() {
            depart(w, cid, "after weeks without work");
        }
    }
}

/// Relationship and memory upkeep (everyone, children included).
fn maintain_relations(w: &mut World, i: usize, now: u64) {
    let gone: Vec<CitizenId> = w.citizens[i].relations.keys().copied().filter(|&o| !w.citizens[o as usize].active()).collect();
    let c = &mut w.citizens[i];
    // Ties to people who left or died fade from active social life (family bonds stay).
    for o in gone {
        if let Some(r) = c.relations.get_mut(&o) {
            if r.bond == Bond::None {
                r.familiarity *= 0.97;
                r.affinity *= 0.97;
            }
        }
    }
    let forgiving = c.personality.agreeableness;
    for r in c.relations.values_mut() {
        if now.saturating_sub(r.last_tick) > TICKS_PER_DAY && !matches!(r.bond, Bond::Family | Bond::Partner) {
            r.familiarity *= 0.992;
            r.affinity *= if r.affinity < 0.0 { 0.985 - forgiving * 0.01 } else { 0.993 };
            r.romance *= 0.97;
        }
        if r.bond == Bond::None && r.affinity > 0.0 {
            r.affinity *= 0.996;
        }
        if r.bond == Bond::Partner {
            r.romance = (r.romance * 0.998).max(0.3);
        }
    }
    c.relations.retain(|_, r| r.bond != Bond::None || r.familiarity > 0.01 || r.affinity.abs() > 0.05);
    if c.relations.len() > RELATION_LIMIT {
        let mut weakest: Vec<(f32, CitizenId)> =
            c.relations.iter().filter(|(_, r)| r.bond == Bond::None).map(|(&id, r)| (r.familiarity + r.affinity.abs(), id)).collect();
        weakest.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal).then(a.1.cmp(&b.1)));
        let excess = c.relations.len() - RELATION_LIMIT;
        for (_, id) in weakest.into_iter().take(excess) {
            c.relations.remove(&id);
        }
    }
    c.memories.retain(|m| m.strength(now) > 0.02);
    let pruned: Vec<BuildingId> = c.venue_pref.iter().filter(|(_, v)| v.abs() < 0.01).map(|(k, _)| *k).collect();
    for k in pruned {
        c.venue_pref.remove(&k);
    }
    for v in c.venue_pref.values_mut() {
        *v *= 0.99;
    }
}

/// What a resident can count on each day: wages, or a pension or benefit.
pub fn daily_income(w: &World, c: &Citizen) -> Money {
    match &c.job {
        Some(j) => j.wage * 8,
        None if c.retired => w.config.pension,
        None if c.age >= 18 => w.config.unemployment_benefit,
        None => 0,
    }
}

/// Homes this income can actually sustain (rent at most ~60% of income per adult).
fn sustainable(w: &World, b: BuildingId, income: Money, money: Money) -> bool {
    let rent = (w.buildings[b as usize].rent as f32 * w.config.rent_multiplier) as Money;
    rent * 10 <= income * 6 || rent * 60 <= money
}

/// Family they could live with (adult children, parents, siblings) who have a home.
fn family_host(w: &World, cid: CitizenId) -> Option<CitizenId> {
    let c = &w.citizens[cid as usize];
    c.relations
        .iter()
        .filter(|(&o, r)| r.bond == Bond::Family && r.affinity > 0.0 && w.citizens[o as usize].active() && w.citizens[o as usize].age >= 18)
        .filter(|(&o, _)| {
            let h = &w.households[w.citizens[o as usize].household as usize];
            h.home.is_some() && h.members.len() < crate::lifecycle::MAX_HOUSEHOLD && w.citizens[o as usize].household != c.household
        })
        .max_by(|a, b| a.1.affinity.partial_cmp(&b.1.affinity).unwrap_or(std::cmp::Ordering::Equal).then(b.0.cmp(a.0)))
        .map(|(&o, _)| o)
}

pub fn refresh_goals(w: &mut World, cid: CitizenId) {
    let day = w.day();
    let cost = daily_cost(w, &w.citizens[cid as usize]);
    let median = median_wage(w);
    let c = &w.citizens[cid as usize];
    let p = c.personality.clone();
    let runway = c.money as f32 / cost.max(1) as f32;
    let friends = c.relations.values().filter(|r| r.is_friend() && r.bond == Bond::None).count();
    let has_partner = c.partner().is_some();
    let arrears = w.households[c.household as usize].arrears > 0;
    let income = daily_income(w, c);
    let is_owner = c.job.as_ref().map(|j| j.manager).unwrap_or(false);
    let mut want: Vec<(GoalKind, f32)> = Vec::new();
    if c.job.is_none() && !c.retired {
        want.push((GoalKind::FindJob, 0.5 + c.stress * 0.5));
    }
    let retrained = crate::ambitions::active(c, AmbitionKind::ChangeCareer).map(|a| a.progress >= 1.0).unwrap_or(false);
    if let Some(j) = &c.job {
        if !j.manager && (retrained || c.job_satisfaction < 0.35 || (j.wage as f32) < median as f32 * 0.8) {
            want.push((GoalKind::BetterJob, 0.3 + p.ambition * 0.4));
        }
    }
    if runway < 10.0 {
        want.push((GoalKind::SaveMoney, 0.4 + (1.0 - runway / 10.0) * 0.5));
    }
    if p.ambition > 0.6 && p.risk > 0.5 && !c.retired && c.age < 60 && c.money > 300_000 && !is_owner {
        want.push((GoalKind::OpenBusiness, p.ambition * p.risk));
    }
    if friends < 2 && p.sociability > 0.35 {
        want.push((GoalKind::MakeFriends, 0.3 + p.sociability * 0.4));
    }
    if !has_partner && (21..60).contains(&c.age) && noise01(w.seed, cid as u64, 991) > 0.35 {
        want.push((GoalKind::FindPartner, 0.25 + p.sociability * 0.2));
    }
    if arrears || (income > 0 && cost > income * 45 / 100) {
        want.push((GoalKind::CheaperHome, 0.5));
    }
    if c.stress > 0.7 || c.needs.energy < 10.0 {
        want.push((GoalKind::Rest, 0.5));
    }
    let old = c.goals.clone();
    let goals = want
        .into_iter()
        .map(|(k, pri)| {
            let prev = old.iter().find(|g| g.kind == k);
            Goal {
                kind: k,
                priority: pri.clamp(0.0, 1.0),
                since_day: prev.map(|g| g.since_day).unwrap_or(day),
                progress: prev.map(|g| g.progress).unwrap_or(0.0),
            }
        })
        .collect();
    let c = &mut w.citizens[cid as usize];
    c.goals = goals;
    if let Some(g) = c.goals.iter_mut().find(|g| g.kind == GoalKind::SaveMoney) {
        g.progress = (runway / 10.0).clamp(0.0, 1.0);
    }
    if let Some(g) = c.goals.iter_mut().find(|g| g.kind == GoalKind::OpenBusiness) {
        g.progress = (c.money as f32 / 380_000.0).clamp(0.0, 1.0);
    }
}

fn vacancies(w: &World) -> Vec<BuildingId> {
    w.buildings.iter().filter(|b| b.kind.is_residential() && !b.blocked && (b.households.len() as u32) < b.units).map(|b| b.id).collect()
}

pub fn vacancy_count(w: &World) -> u32 {
    w.buildings.iter().filter(|b| b.kind.is_residential() && !b.blocked).map(|b| b.units.saturating_sub(b.households.len() as u32)).sum()
}

fn new_household(w: &mut World, name: String, home: Option<BuildingId>) -> HouseholdId {
    let id = w.households.len() as u32;
    w.households.push(Household {
        id,
        name,
        members: vec![],
        home,
        pantry: 2,
        arrears: 0,
        days_in_arrears: 0,
        formed_day: w.day(),
        owned: false,
    });
    if let Some(h) = home {
        w.buildings[h as usize].households.push(id);
    }
    id
}

fn leave_household(w: &mut World, cid: CitizenId) {
    let hid = w.citizens[cid as usize].household;
    let h = &mut w.households[hid as usize];
    h.members.retain(|&m| m != cid);
    if h.members.iter().all(|&m| !w.citizens[m as usize].active()) {
        if let Some(home) = h.home.take() {
            w.buildings[home as usize].households.retain(|&x| x != hid);
        }
        h.arrears = 0;
        h.pantry = 0;
    }
}

fn join_household(w: &mut World, cid: CitizenId, hid: HouseholdId) {
    w.households[hid as usize].members.push(cid);
    w.citizens[cid as usize].household = hid;
}

/// A citizen leaves their household (breakup, roommate leaving). Finds a new home or leaves town.
pub fn move_out(w: &mut World, cid: CitizenId, reason: &str) {
    let money = w.citizens[cid as usize].money;
    let income = daily_income(w, &w.citizens[cid as usize]);
    let vac = vacancies(w);
    let affordable = vac.iter().copied().filter(|&b| sustainable(w, b, income, money)).min_by_key(|&b| (w.buildings[b as usize].rent, b));
    let name = w.citizens[cid as usize].name();
    let old_home = w.households[w.citizens[cid as usize].household as usize].home;
    // Elders and anyone who can't sustain a home of their own move in with family first.
    let family = if affordable.is_none() || w.citizens[cid as usize].retired { family_host(w, cid) } else { None };
    leave_household(w, cid);
    if let Some(host) = family {
        let hid = w.citizens[host as usize].household;
        join_household(w, cid, hid);
        let hn = w.citizens[host as usize].name();
        let home = w.households[hid as usize].home;
        w.emit(EventKind::MovedIn, 42, vec![cid, host], home, None, None, format!("{name} moved in with family, {hn}, {reason}."));
        if let Some(h) = home {
            relocate_body(w, cid, h);
        }
        return;
    }
    if let Some(home) = affordable {
        let last = w.citizens[cid as usize].last_name.clone();
        let hid = new_household(w, format!("The {last}s"), Some(home));
        join_household(w, cid, hid);
        let street = w.buildings[home as usize].name.clone();
        let ev = w.emit(EventKind::Relocated, 38, vec![cid], Some(home), None, None, format!("{name} moved to {street} {reason}."));
        let mut m = mem(MemoryKind::Moved, vec![], Some(home), -0.1, 0.5, format!("Moved to {street} {reason}"));
        m.event = Some(ev);
        add_memory(w, cid, m);
        relocate_body(w, cid, home);
    } else {
        // Stay with a trusted friend or family member if possible.
        let host = w.citizens[cid as usize]
            .relations
            .iter()
            .filter(|(&o, r)| r.trust > 0.55 && r.affinity > 0.35 && w.citizens[o as usize].active() && r.bond != Bond::Ex)
            .filter(|(&o, _)| w.households[w.citizens[o as usize].household as usize].home.is_some())
            .max_by(|a, b| a.1.affinity.partial_cmp(&b.1.affinity).unwrap_or(std::cmp::Ordering::Equal).then(b.0.cmp(a.0)))
            .map(|(&o, _)| o);
        if let Some(host) = host {
            let hid = w.citizens[host as usize].household;
            join_household(w, cid, hid);
            let hn = w.citizens[host as usize].name();
            let home = w.households[hid as usize].home;
            w.emit(EventKind::MovedIn, 40, vec![cid, host], home, None, None, format!("{name} moved in with {hn} {reason}."));
            if let Some(h) = home {
                relocate_body(w, cid, h);
            }
        } else {
            let _ = old_home;
            depart(w, cid, reason);
        }
    }
}

fn relocate_body(w: &mut World, cid: CitizenId, home: BuildingId) {
    let c = &mut w.citizens[cid as usize];
    if matches!(c.activity.phase, Phase::Perform { .. })
        && matches!(c.activity.kind, ActionKind::Sleep | ActionKind::Relax | ActionKind::EatHome | ActionKind::Idle)
    {
        let d = w.buildings[home as usize].door;
        c.inside = Some(home);
        c.x = d.0;
        c.y = d.1;
        c.activity.target = Some(home);
    }
}

pub fn depart(w: &mut World, cid: CitizenId, reason: &str) {
    if !w.citizens[cid as usize].active() {
        return;
    }
    // Children leave with the last adult of their household.
    let hid = w.citizens[cid as usize].household;
    let others: Vec<CitizenId> =
        w.households[hid as usize].members.iter().copied().filter(|&m| m != cid && w.citizens[m as usize].active()).collect();
    if w.citizens[cid as usize].age >= 18 && !others.is_empty() && others.iter().all(|&m| w.citizens[m as usize].age < 18) {
        for m in others {
            depart(w, m, "with their family");
        }
    }
    // Anything they owned passes to outside management.
    for b in w.businesses.iter_mut() {
        if b.owner == Some(cid) {
            b.owner = None;
        }
    }
    // A partner left behind is free again; plans with the person leaving are cancelled.
    let partners: Vec<CitizenId> =
        w.citizens[cid as usize].relations.iter().filter(|(_, r)| r.bond == Bond::Partner).map(|(&o, _)| o).collect();
    for o in partners {
        for (x, y) in [(cid, o), (o, cid)] {
            if let Some(r) = w.citizens[x as usize].relations.get_mut(&y) {
                r.bond = Bond::Ex;
                r.romance = 0.0;
            }
        }
    }
    for c in w.citizens.iter_mut() {
        c.commitments.retain(|cm| cm.with != cid);
    }
    release_job(w, cid);
    leave_household(w, cid);
    let money = w.citizens[cid as usize].money;
    transfer(w, Account::Citizen(cid), Account::External, money);
    for b in w.businesses.iter_mut() {
        b.applicants.retain(|&a| a != cid);
    }
    let name = w.citizens[cid as usize].name();
    let c = &mut w.citizens[cid as usize];
    c.status = LifeStatus::Departed;
    c.inside = None;
    c.beliefs.clear();
    c.decisions.clear();
    c.commitments.clear();
    c.goals.clear();
    c.activity = Activity {
        kind: ActionKind::Idle,
        target: None,
        partner: None,
        phase: Phase::Perform { until: u64::MAX / 4 },
        started: w.tick,
        commitment: None,
        duration: 0,
    };
    w.emit(EventKind::Departure, 58, vec![cid], None, None, Some(money), format!("{name} left town {reason}."));
}

fn housing_daily(w: &mut World) {
    let rent_mult = w.config.rent_multiplier;
    // Evictions
    for hi in 0..w.households.len() {
        let h = &w.households[hi];
        let Some(home) = h.home else { continue };
        let rent = (w.buildings[home as usize].rent as f32 * rent_mult) as Money;
        if h.days_in_arrears >= 7 && h.arrears > rent * 5 {
            let members: Vec<CitizenId> = h.members.iter().copied().filter(|&m| w.citizens[m as usize].active()).collect();
            if members.is_empty() {
                continue;
            }
            let street = w.buildings[home as usize].name.clone();
            let hname = w.households[hi].name.clone();
            let arrears = w.households[hi].arrears;
            let ev = w.emit(
                EventKind::Evicted,
                65,
                members.clone(),
                Some(home),
                None,
                Some(arrears),
                format!("{hname} were evicted from {street}, owing {} in rent.", fmt_money(arrears)),
            );
            for &m in &members {
                let mut mm = mem(MemoryKind::Evicted, vec![], Some(home), -0.9, 0.95, format!("Evicted from {street}"));
                mm.event = Some(ev);
                add_memory(w, m, mm);
                let c = &mut w.citizens[m as usize];
                c.stress = (c.stress + 0.3).min(1.0);
            }
            // Household loses its home; members find the cheapest vacancy together or split.
            w.buildings[home as usize].households.retain(|&x| x != hi as u32);
            w.households[hi].home = None;
            w.households[hi].owned = false;
            w.households[hi].arrears = 0;
            w.households[hi].days_in_arrears = 0;
            let total: Money = members.iter().map(|&m| w.citizens[m as usize].money).sum();
            let income: Money = members.iter().map(|&m| daily_income(w, &w.citizens[m as usize])).sum();
            let cheapest = vacancies(w).into_iter().filter(|&b| b != home).min_by_key(|&b| (w.buildings[b as usize].rent, b));
            let _ = rent_mult;
            match cheapest {
                Some(b) if sustainable(w, b, income, total) => {
                    w.households[hi].home = Some(b);
                    w.buildings[b as usize].households.push(hi as u32);
                    let s2 = w.buildings[b as usize].name.clone();
                    w.emit(
                        EventKind::Relocated,
                        40,
                        members.clone(),
                        Some(b),
                        None,
                        None,
                        format!("{hname} found a cheaper place at {s2}."),
                    );
                    for &m in &members {
                        relocate_body(w, m, b);
                    }
                }
                _ => {
                    for &m in &members {
                        move_out(w, m, "after being evicted");
                    }
                }
            }
        }
    }
    // Downsizing for those who want a cheaper home.
    let movers: Vec<HouseholdId> = w
        .households
        .iter()
        .filter(|h| {
            // Owners pay no rent, so they never downsize into a rental.
            h.home.is_some()
                && !h.owned
                && h.members.iter().any(|&m| w.citizens[m as usize].active() && w.citizens[m as usize].has_goal(GoalKind::CheaperHome))
        })
        .map(|h| h.id)
        .collect();
    for hid in movers {
        if !w.rng.chance(0.15) {
            continue;
        }
        let Some(home) = w.households[hid as usize].home else { continue };
        let cur = w.buildings[home as usize].rent;
        let Some(b) = vacancies(w)
            .into_iter()
            .filter(|&b| w.buildings[b as usize].rent * 10 < cur * 8)
            .min_by_key(|&b| (w.buildings[b as usize].rent, b))
        else {
            continue;
        };
        w.buildings[home as usize].households.retain(|&x| x != hid);
        w.households[hid as usize].home = Some(b);
        w.buildings[b as usize].households.push(hid);
        let members: Vec<CitizenId> = w.households[hid as usize].members.clone();
        let (from, to) = (w.buildings[home as usize].name.clone(), w.buildings[b as usize].name.clone());
        let hname = w.households[hid as usize].name.clone();
        let ev = w.emit(
            EventKind::Relocated,
            36,
            members.clone(),
            Some(b),
            None,
            None,
            format!("{hname} downsized from {from} to cheaper rooms at {to}."),
        );
        for &m in &members {
            let mut mm = mem(MemoryKind::Moved, vec![], Some(b), 0.0, 0.45, format!("Moved to cheaper rooms at {to}"));
            mm.event = Some(ev);
            add_memory(w, m, mm);
            relocate_body(w, m, b);
        }
    }
    // Couples moving in together.
    let n = w.citizens.len();
    for i in 0..n {
        let c = &w.citizens[i];
        if !c.active() {
            continue;
        }
        let Some(p) = c.partner() else { continue };
        if (p as usize) < i || !w.citizens[p as usize].active() {
            continue;
        }
        if c.household == w.citizens[p as usize].household {
            continue;
        }
        let r1 = c.relations.get(&p).cloned();
        let r2 = w.citizens[p as usize].relations.get(&(i as u32)).cloned();
        let (Some(r1), Some(r2)) = (r1, r2) else { continue };
        let days = (w.tick.saturating_sub(r1.since_tick)) / TICKS_PER_DAY;
        if r1.affinity > 0.55 && r2.affinity > 0.55 && r1.romance > 0.6 && days >= 3 && w.rng.chance(0.2) {
            // The one from the smaller household moves into the other's home.
            let (ha, hb) = (c.household, w.citizens[p as usize].household);
            let (mover, host_h) =
                if w.households[ha as usize].members.len() <= w.households[hb as usize].members.len() { (i as u32, hb) } else { (p, ha) };
            if w.households[host_h as usize].home.is_none() {
                continue;
            }
            leave_household(w, mover);
            join_household(w, mover, host_h);
            let home = w.households[host_h as usize].home;
            let (an, bn) = (w.citizens[i].name(), w.citizens[p as usize].name());
            let street = home.map(|h| w.buildings[h as usize].name.clone()).unwrap_or_default();
            let ev = w.emit(
                EventKind::MovedIn,
                52,
                vec![i as u32, p],
                home,
                None,
                None,
                format!("{an} and {bn} moved in together at {street}."),
            );
            for x in [i as u32, p] {
                let mut mm =
                    mem(MemoryKind::Moved, vec![if x == p { i as u32 } else { p }], home, 0.8, 0.8, "Moved in with my partner".into());
                mm.event = Some(ev);
                add_memory(w, x, mm);
            }
            if let Some(h) = home {
                relocate_body(w, mover, h);
            }
        }
    }
}

fn entrepreneurship(w: &mut World) {
    let candidates: Vec<CitizenId> = w
        .citizens
        .iter()
        .filter(|c| c.active() && (c.has_goal(GoalKind::OpenBusiness) || crate::ambitions::has(c, AmbitionKind::OpenBusiness)))
        .map(|c| c.id)
        .collect();
    for cid in candidates {
        let risk = w.citizens[cid as usize].personality.risk;
        if w.day() >= 5 && w.rng.chance(0.05 * risk) {
            economy::try_open_business(w, cid);
        }
    }
}

fn migration(w: &mut World) {
    let pop = w.population();
    let openings: u32 = economy::openings(w)
        .iter()
        .map(|&b| {
            let b = &w.businesses[b as usize];
            b.target_staff.saturating_sub(b.employees.len() as u32)
        })
        .sum();
    let vac = vacancy_count(w);
    if pop >= w.config.max_population || vac == 0 {
        return;
    }
    let p = if openings > 0 { 0.4 * openings as f32 / (openings as f32 + 3.0) } else { 0.04 } * w.config.immigration * w.climate;
    if !w.rng.chance(p.clamp(0.0, 0.9)) {
        return;
    }
    let couple = w.rng.chance(0.35) && pop + 2 <= w.config.max_population;
    spawn_household(w, if couple { 2 } else { 1 }, None, "seeking work");
}

/// Bring new residents to town (immigration or God Mode). Returns the new citizen ids.
pub fn spawn_household(w: &mut World, size: u32, home: Option<BuildingId>, reason: &str) -> Vec<CitizenId> {
    let vac = vacancies(w);
    let home = home.filter(|h| vac.contains(h)).or_else(|| if vac.is_empty() { None } else { Some(vac[w.rng.usize(vac.len())]) });
    let Some(home) = home else { return vec![] };
    let mut rng = Rng::derive(w.seed, w.tick ^ 0xA11 ^ w.citizens.len() as u64);
    let last = rng.pick(LAST_NAMES).to_string();
    let hid = new_household(w, format!("The {last}s"), Some(home));
    let shift = w.config.newcomer_sociability;
    let mut ids = vec![];
    for _ in 0..size.max(1) {
        let id = w.citizens.len() as u32;
        let first = rng.pick(FIRST_NAMES).to_string();
        let age = 20 + rng.usize(35) as u32;
        let mut c = new_citizen(w.tick, id, &mut rng, first, last.clone(), age, hid, shift);
        let door = w.buildings[home as usize].door;
        c.x = door.0;
        c.y = door.1;
        c.inside = Some(home);
        c.activity = Activity {
            kind: ActionKind::Relax,
            target: Some(home),
            partner: None,
            phase: Phase::Perform { until: w.tick + 30 },
            started: w.tick,
            commitment: None,
            duration: 30,
        };
        w.citizens.push(c);
        let savings = 150_000 + rng.range(0, 450_000);
        transfer(w, Account::External, Account::Citizen(id), savings);
        join_household(w, id, hid);
        ids.push(id);
    }
    if ids.len() == 2 {
        for (x, y) in [(ids[0], ids[1]), (ids[1], ids[0])] {
            let mut r = Relation::new(w.tick);
            r.bond = Bond::Partner;
            r.familiarity = 0.9;
            r.affinity = 0.7;
            r.trust = 0.8;
            r.romance = 0.7;
            w.citizens[x as usize].relations.insert(y, r);
        }
    }
    let names: Vec<String> = ids.iter().map(|&i| w.citizens[i as usize].name()).collect();
    let street = w.buildings[home as usize].name.clone();
    let text = format!("{} arrived in town {reason}, settling at {street}.", names.join(" and "));
    let ev = w.emit(EventKind::Arrival, 45, ids.clone(), Some(home), None, None, text);
    for &i in &ids {
        let mut m = mem(MemoryKind::Arrived, vec![], Some(home), 0.5, 0.7, format!("Moved to {}", w.town));
        m.event = Some(ev);
        add_memory(w, i, m);
        refresh_goals(w, i);
    }
    ids
}

pub fn hourly(w: &mut World, clock: &Clock) {
    weather(w, clock);
    gatherings(w, clock);
    crate::community::hourly(w, clock);
    crate::community::neighbours(w, clock);
    if clock.hour == 8 {
        crate::info::read_newspaper(w);
    }
}

fn weather(w: &mut World, clock: &Clock) {
    let base = match clock.season {
        Season::Spring => 13.0,
        Season::Summer => 24.0,
        Season::Autumn => 12.0,
        Season::Winter => 1.0,
    };
    let light = crate::time::daylight(clock.minute_of_day, clock.season);
    let noise = (noise01(w.seed, clock.day, 5) - 0.5) * 6.0;
    let wet = matches!(w.weather.kind, WeatherKind::Rain | WeatherKind::Storm | WeatherKind::Snow);
    w.weather.temperature = base + light * 6.0 - 3.0 + noise - if wet { 2.5 } else { 0.0 };
    if let Some(lock) = w.config.weather_lock {
        if w.weather.kind != lock {
            w.weather.kind = lock;
            w.weather.since_tick = w.tick;
        }
        return;
    }
    let hours = (w.tick - w.weather.since_tick) / 60;
    let change = if hours < 2 { 0.0 } else { 0.07 + (hours as f32 * 0.004).min(0.1) };
    if !w.rng.chance(change) {
        return;
    }
    use WeatherKind::*;
    let table: [(WeatherKind, f32); 6] = match clock.season {
        Season::Spring => [(Clear, 0.4), (Cloudy, 0.28), (Rain, 0.2), (Storm, 0.03), (Fog, 0.09), (Snow, 0.0)],
        Season::Summer => [(Clear, 0.6), (Cloudy, 0.18), (Rain, 0.1), (Storm, 0.08), (Fog, 0.04), (Snow, 0.0)],
        Season::Autumn => [(Clear, 0.3), (Cloudy, 0.3), (Rain, 0.24), (Storm, 0.05), (Fog, 0.11), (Snow, 0.0)],
        Season::Winter => [(Clear, 0.3), (Cloudy, 0.28), (Rain, 0.05), (Storm, 0.02), (Fog, 0.1), (Snow, 0.25)],
    };
    let weights: Vec<f32> = table.iter().map(|t| t.1).collect();
    let next = table[w.rng.weighted(&weights).unwrap_or(0)].0;
    if next == w.weather.kind {
        return;
    }
    let prev = w.weather.kind;
    w.weather.kind = next;
    w.weather.since_tick = w.tick;
    w.weather.intensity = 0.4 + w.rng.f32() * 0.6;
    let town = w.town.clone();
    if next == Storm {
        w.emit(EventKind::Weather, 46, vec![], None, None, None, format!("A storm rolled over {town}, emptying the streets."));
    } else if next == Snow && prev != Snow && !w.milestones.contains(&format!("snow-{}", clock.year)) {
        w.milestones.insert(format!("snow-{}", clock.year));
        w.emit(EventKind::Weather, 40, vec![], None, None, None, format!("The first snow of the year fell on {town}."));
    }
}

fn gatherings(w: &mut World, _clock: &Clock) {
    let pop = w.population();
    let threshold = ((pop as f32 * 0.15) as usize).max(9);
    for bi in 0..w.occupancy.len() {
        let kind = w.buildings[bi].kind;
        if !matches!(kind, BuildingKind::Park | BuildingKind::Cafe | BuildingKind::Bar | BuildingKind::Restaurant) {
            continue;
        }
        if !w.gatherings_today.is_empty() {
            return; // at most one newsworthy gathering per day
        }
        let present: Vec<CitizenId> = w.occupancy[bi]
            .iter()
            .copied()
            .filter(|&c| !matches!(w.citizens[c as usize].activity.kind, ActionKind::Work | ActionKind::Sleep))
            .collect();
        if present.len() < threshold {
            continue;
        }
        w.gatherings_today.insert(bi as u32);
        let name = w.buildings[bi].name.clone();
        let n = present.len();
        let ev = w.emit(
            EventKind::Gathering,
            (38 + n as u32).min(70) as u8,
            present.clone(),
            Some(bi as u32),
            None,
            None,
            format!("{n} residents gathered at {name}, the liveliest spot in town today."),
        );
        for &c in &present {
            let mut m = mem(MemoryKind::Gathering, vec![], Some(bi as u32), 0.4, 0.3, format!("A lively crowd at {name}"));
            m.event = Some(ev);
            add_memory(w, c, m);
        }
        // Shared experiences knit the community together a little.
        for &a in &present {
            for &b in &present {
                if a < b {
                    crate::social::adjust(w, a, b, 0.01, 0.0, 0.02);
                    crate::social::adjust(w, b, a, 0.01, 0.0, 0.02);
                }
            }
        }
    }
}

pub fn compute_stats(w: &World, day: u64) -> DayStats {
    let active: Vec<&Citizen> = w.active_citizens().collect();
    let mut wealth: Vec<Money> = active.iter().map(|c| c.money).collect();
    wealth.sort();
    let n = wealth.len().max(1);
    let total: Money = wealth.iter().sum();
    let gini = if total > 0 {
        let mut acc = 0f64;
        for (i, x) in wealth.iter().enumerate() {
            acc += (2.0 * (i as f64 + 1.0) - n as f64 - 1.0) * *x as f64;
        }
        (acc / (n as f64 * total as f64)) as f32
    } else {
        0.0
    };
    let employed = active.iter().filter(|c| c.job.is_some()).count() as u32;
    let retired = active.iter().filter(|c| c.retired).count() as u32;
    let wages: Vec<Money> = active.iter().filter_map(|c| c.job.as_ref().map(|j| j.wage)).collect();
    let mut friendships = 0;
    let mut rivalries = 0;
    let mut couples = 0;
    for c in &active {
        for (&o, r) in &c.relations {
            if o > c.id {
                if r.bond == Bond::Partner {
                    couples += 1;
                } else if r.is_rival() {
                    rivalries += 1;
                } else if r.is_friend() && r.bond == Bond::None {
                    friendships += 1;
                }
            }
        }
    }
    let rents: Vec<Money> = w
        .households
        .iter()
        .filter_map(|h| h.home)
        .map(|b| (w.buildings[b as usize].rent as f32 * w.config.rent_multiplier) as Money)
        .collect();
    let open: Vec<&Business> = w.businesses.iter().filter(|b| b.status == BizStatus::Open && !b.kind.is_public()).collect();
    let avg_price = |f: &dyn Fn(&Business) -> bool| -> Money {
        let v: Vec<Money> = open.iter().filter(|b| f(b)).map(|b| b.price).collect();
        if v.is_empty() {
            0
        } else {
            v.iter().sum::<Money>() / v.len() as Money
        }
    };
    let gdp: Money = w.businesses.iter().filter_map(|b| b.history.back()).filter(|l| l.day == day).map(|l| l.revenue).sum();
    DayStats {
        day,
        population: active.len() as u32,
        employed,
        unemployed: active.iter().filter(|c| c.age >= 18 && !c.retired && c.job.is_none()).count() as u32,
        children: active.iter().filter(|c| c.age < 18).count() as u32,
        retired,
        households: w.households.iter().filter(|h| h.members.iter().any(|&m| w.citizens[m as usize].active())).count() as u32,
        businesses_open: open.len() as u32,
        avg_wealth: total / n as Money,
        median_wealth: wealth.get(n / 2).copied().unwrap_or(0),
        gini,
        avg_wage: if wages.is_empty() { 0 } else { wages.iter().sum::<Money>() / wages.len() as Money },
        avg_rent: if rents.is_empty() { 0 } else { rents.iter().sum::<Money>() / rents.len() as Money },
        avg_mood: active.iter().map(|c| c.mood).sum::<f32>() / n as f32,
        avg_stress: active.iter().map(|c| c.stress).sum::<f32>() / n as f32,
        friendships,
        rivalries,
        couples,
        events: w.recent_events.iter().filter(|e| e.tick / TICKS_PER_DAY == day).count() as u32,
        treasury: w.treasury,
        gdp,
        meal_price: avg_price(&|b: &Business| b.kind.sells_meals()),
        grocery_price: avg_price(&|b: &Business| b.kind == BizKind::Grocery),
        vacancies: vacancy_count(w),
        arrears_households: w.households.iter().filter(|h| h.arrears > 0).count() as u32,
        interactions: w.interactions_today,
    }
}

fn record_stats(w: &mut World, day: u64) {
    let s = compute_stats(w, day);
    w.stats.push_back(s);
    while w.stats.len() > STATS_LIMIT {
        w.stats.pop_front();
    }
}

fn milestones(w: &mut World) {
    let Some(s) = w.stats.back().cloned() else { return };
    let town = w.town.clone();
    let hit = |w: &mut World, key: String, text: String, imp: u8| {
        if !w.milestones.contains(&key) {
            w.milestones.insert(key);
            w.emit(EventKind::Milestone, imp, vec![], None, None, None, text);
        }
    };
    let pop_mark = (s.population / 25) * 25;
    if pop_mark >= 25 && w.day() > 1 {
        hit(w, format!("pop-{pop_mark}"), format!("{town} reached a population of {pop_mark}."), 55);
    }
    for f in [10u32, 25, 50, 100, 200] {
        if s.friendships >= f {
            hit(w, format!("friends-{f}"), format!("{town} now counts {f} friendships between residents."), 35);
        }
    }
    let founded = w.businesses.iter().filter(|b| b.founded_day > 0).count();
    if founded >= 1 {
        hit(w, "first-startup".into(), format!("{town} celebrated its first business founded by a resident."), 50);
    }
    let day = w.day();
    for d in [7u64, 28, 56, 112] {
        if day >= d {
            hit(w, format!("day-{d}"), format!("{town} has now been running for {d} days."), 30);
        }
    }
}

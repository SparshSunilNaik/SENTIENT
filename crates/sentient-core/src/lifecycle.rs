//! Generations: births, childhood and school, coming of age, leaving home, ageing,
//! death and inheritance. Population growth is bounded by homes, household size and
//! the configured population cap.

use crate::economy::{fmt_money, release_job, transfer, Account};
use crate::memory::{add_memory, mem};
use crate::model::*;
use crate::rng::Rng;
use crate::time::{DAYS_PER_YEAR, TICKS_PER_DAY};
use crate::world::World;

pub const ADULT_AGE: u32 = 18;
pub const SCHOOL_AGE: u32 = 6;
pub const MAX_HOUSEHOLD: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Infant,
    Child,
    Teen,
    Adult,
    Elder,
}

pub fn stage(age: u32) -> Stage {
    match age {
        0..=5 => Stage::Infant,
        6..=12 => Stage::Child,
        13..=17 => Stage::Teen,
        18..=65 => Stage::Adult,
        _ => Stage::Elder,
    }
}

pub fn stage_label(age: u32) -> &'static str {
    match stage(age) {
        Stage::Infant => "Young child",
        Stage::Child => "Child",
        Stage::Teen => "Teenager",
        Stage::Adult => "Adult",
        Stage::Elder => "Elder",
    }
}

pub fn is_minor(c: &Citizen) -> bool {
    c.age < ADULT_AGE
}

pub fn has_school(w: &World) -> Option<BusinessId> {
    w.businesses.iter().find(|b| b.kind == BizKind::School && b.status == BizStatus::Open).map(|b| b.id)
}

/// Annual probability of dying at a given age (a stylised curve, zero before 60).
pub fn annual_mortality(age: u32) -> f32 {
    if age < 60 {
        return 0.0;
    }
    (0.012 * ((age as f32 - 60.0) / 8.5).exp()).min(0.9)
}

/// Daily life-cycle processing (called from end_of_day after birthdays).
pub fn daily(w: &mut World) {
    deaths(w);
    births(w);
    leaving_home(w);
}

/// Called when a citizen has a birthday.
pub fn on_birthday(w: &mut World, cid: CitizenId) {
    let age = w.citizens[cid as usize].age;
    let name = w.citizens[cid as usize].name();
    if age == SCHOOL_AGE {
        w.citizens[cid as usize].education.level = 1;
        let school = has_school(w).map(|b| w.businesses[b as usize].name.clone());
        let text = match school {
            Some(s) => format!("{name} started at {s}."),
            None => format!("{name} turned six; with no school in town yet, lessons happen at home."),
        };
        w.emit(EventKind::Milestone, 22, vec![cid], None, None, None, text);
    }
    if age == ADULT_AGE {
        let days = w.citizens[cid as usize].education.school_days;
        let c = &mut w.citizens[cid as usize];
        c.education.level = 2;
        c.education.graduated_day = Some(w.tick / TICKS_PER_DAY);
        // Schooling shapes the skills they start their working life with.
        c.skill = (0.3 + (days as f32 / 600.0).min(1.0) * 0.35 + c.personality.conscientiousness * 0.15).clamp(0.2, 0.9);
        let skill = c.skill;
        let ev = w.emit(
            EventKind::Graduation,
            42,
            vec![cid],
            None,
            None,
            None,
            format!("{name} came of age and finished school after {days} school days, ready to look for work."),
        );
        let mut m = mem(MemoryKind::Graduated, vec![], None, 0.7, 0.75, "Finished school and became an adult".into());
        m.event = Some(ev);
        add_memory(w, cid, m);
        let _ = skill;
    }
}

fn deaths(w: &mut World) {
    let ids: Vec<CitizenId> = w.citizens.iter().filter(|c| c.active() && c.age >= 60).map(|c| c.id).collect();
    for cid in ids {
        let age = w.citizens[cid as usize].age;
        let p = annual_mortality(age) / DAYS_PER_YEAR as f32;
        if w.rng.chance(p) {
            die(w, cid, "peacefully");
        }
    }
}

/// A resident dies: their job ends, the household continues, money passes to their heirs.
pub fn die(w: &mut World, cid: CitizenId, how: &str) {
    if !w.citizens[cid as usize].active() {
        return;
    }
    let day = w.tick / TICKS_PER_DAY;
    let name = w.citizens[cid as usize].name();
    let age = w.citizens[cid as usize].age;
    for b in w.businesses.iter_mut() {
        if b.owner == Some(cid) {
            b.owner = None;
        }
        b.applicants.retain(|&a| a != cid);
    }
    release_job(w, cid);
    // Heirs: partner, else children in town, else others in the household; the estate otherwise goes to the treasury.
    let c = &w.citizens[cid as usize];
    let partner = c.partner().filter(|&p| w.citizens[p as usize].active());
    let kids: Vec<CitizenId> = c.children.iter().copied().filter(|&k| w.citizens[k as usize].active()).collect();
    let housemates: Vec<CitizenId> =
        w.households[c.household as usize].members.iter().copied().filter(|&m| m != cid && w.citizens[m as usize].active()).collect();
    let heirs: Vec<CitizenId> = if let Some(p) = partner {
        vec![p]
    } else if !kids.is_empty() {
        kids
    } else {
        housemates.clone()
    };
    let estate = w.citizens[cid as usize].money;
    let mut inherited = Vec::new();
    if heirs.is_empty() {
        transfer(w, Account::Citizen(cid), Account::Treasury, estate);
    } else {
        let share = estate / heirs.len() as Money;
        for (i, &h) in heirs.iter().enumerate() {
            let amt = if i == heirs.len() - 1 { w.citizens[cid as usize].money } else { share };
            let moved = transfer(w, Account::Citizen(cid), Account::Citizen(h), amt);
            inherited.push((h, moved));
        }
    }
    // Leave the household (the home stays with the others).
    let hid = w.citizens[cid as usize].household;
    w.households[hid as usize].members.retain(|&m| m != cid);
    if w.households[hid as usize].members.iter().all(|&m| !w.citizens[m as usize].active()) {
        if let Some(home) = w.households[hid as usize].home.take() {
            w.buildings[home as usize].households.retain(|&x| x != hid);
        }
        w.households[hid as usize].arrears = 0;
    }
    // Close relationships mourn; partners become widowed (Ex), plans are cancelled.
    let mourners: Vec<(CitizenId, bool)> = w.citizens[cid as usize]
        .relations
        .iter()
        .filter(|(&o, r)| w.citizens[o as usize].active() && (r.bond != Bond::None || r.affinity > 0.45))
        .map(|(&o, r)| (o, r.bond == Bond::Partner))
        .collect();
    for c in w.citizens.iter_mut() {
        c.commitments.retain(|cm| cm.with != cid);
    }
    for (o, was_partner) in &mourners {
        if *was_partner {
            for (x, y) in [(cid, *o), (*o, cid)] {
                if let Some(r) = w.citizens[x as usize].relations.get_mut(&y) {
                    r.bond = Bond::Ex;
                    r.romance = 0.0;
                }
            }
        }
    }
    {
        let c = &mut w.citizens[cid as usize];
        c.status = LifeStatus::Deceased;
        c.died_day = Some(day);
        c.beliefs.clear();
        c.decisions.clear();
        c.unreachable.clear();
        c.inside = None;
        c.goals.clear();
        c.commitments.clear();
        for a in c.ambitions.iter_mut().filter(|a| a.status == AmbitionStatus::Active) {
            a.status = AmbitionStatus::Abandoned;
            a.ended_day = Some(day);
            a.outcome = "Unfinished at the end of their life".into();
        }
        c.activity = Activity {
            kind: ActionKind::Idle,
            target: None,
            partner: None,
            phase: Phase::Perform { until: u64::MAX / 4 },
            started: w.tick,
            commitment: None,
            duration: 0,
        };
        if let Some(h) = c.home_history.last_mut() {
            h.to_day.get_or_insert(day);
        }
    }
    for b in w.clubs.iter_mut() {
        b.members.retain(|&m| m != cid);
    }
    let survivors = mourners.len();
    let ev = w.emit(
        EventKind::Death,
        72,
        vec![cid],
        None,
        None,
        Some(estate),
        format!("{name} died {how} at the age of {age}, mourned by {survivors} close relation{}.", if survivors == 1 { "" } else { "s" }),
    );
    for (o, was_partner) in mourners {
        let mut m = mem(MemoryKind::Bereavement, vec![cid], None, -0.9, if was_partner { 1.0 } else { 0.8 }, format!("Lost {name}"));
        m.event = Some(ev);
        add_memory(w, o, m);
        let c = &mut w.citizens[o as usize];
        c.stress = (c.stress + if was_partner { 0.35 } else { 0.15 }).min(1.0);
    }
    for (h, amt) in inherited {
        if amt > 0 {
            let hn = w.citizens[h as usize].name();
            let ev = w.emit(
                EventKind::Inheritance,
                40,
                vec![h, cid],
                None,
                None,
                Some(amt),
                format!("{hn} inherited {} from {name}.", fmt_money(amt)),
            );
            let mut m = mem(MemoryKind::Inherited, vec![cid], None, 0.1, 0.6, format!("Inherited {} from {name}", fmt_money(amt)));
            m.event = Some(ev);
            add_memory(w, h, m);
        }
    }
}

fn births(w: &mut World) {
    if w.population() >= w.config.max_population {
        return;
    }
    let day = w.tick / TICKS_PER_DAY;
    let n = w.citizens.len();
    let mut new_parents: Vec<(CitizenId, CitizenId)> = Vec::new();
    for i in 0..n {
        let c = &w.citizens[i];
        if !c.active() || c.age < 20 {
            continue;
        }
        let Some(p) = c.partner() else { continue };
        if (p as usize) < i || !w.citizens[p as usize].active() {
            continue;
        }
        let pc = &w.citizens[p as usize];
        if c.household != pc.household {
            continue;
        }
        let young_enough = c.age <= 44 || pc.age <= 44;
        if !young_enough {
            continue;
        }
        let h = &w.households[c.household as usize];
        if h.home.is_none() || h.members.len() >= MAX_HOUSEHOLD || h.arrears > 0 {
            continue;
        }
        let youngest_recent =
            h.members.iter().filter_map(|&m| w.citizens[m as usize].born_day).any(|b| day.saturating_sub(b) < DAYS_PER_YEAR);
        if youngest_recent {
            continue;
        }
        let money = c.money + pc.money;
        if money < 150_000 {
            continue;
        }
        let want = (c.values.family + pc.values.family) / 2.0;
        let planning = c
            .ambitions
            .iter()
            .chain(pc.ambitions.iter())
            .any(|a| a.kind == AmbitionKind::StartFamily && a.status == AmbitionStatus::Active);
        let kids = c.children.len() as f32;
        let p_day = (0.0015 + want * 0.004 + if planning { 0.01 } else { 0.0 }) / (1.0 + kids * 0.8);
        if w.rng.chance(p_day) {
            new_parents.push((i as CitizenId, p));
        }
    }
    for (a, b) in new_parents {
        if w.population() >= w.config.max_population {
            break;
        }
        birth(w, a, b);
    }
}

/// A child is born to two residents who share a home.
pub fn birth(w: &mut World, a: CitizenId, b: CitizenId) -> CitizenId {
    let day = w.tick / TICKS_PER_DAY;
    let hid = w.citizens[a as usize].household;
    let id = w.citizens.len() as CitizenId;
    let mut rng = Rng::derive(w.seed, w.tick ^ ((id as u64) << 20) ^ 0xB1B);
    let last = w.citizens[a as usize].last_name.clone();
    let first = crate::worldgen::FIRST_NAMES[rng.usize(crate::worldgen::FIRST_NAMES.len())].to_string();
    let mut c = crate::worldgen::new_citizen(w.tick, id, &mut rng, first, last, 0, hid, 0.0);
    // Children take after their parents, with their own twist.
    let pa = w.citizens[a as usize].personality.as_array();
    let pb = w.citizens[b as usize].personality.as_array();
    let mut t = [0f32; 8];
    for k in 0..8 {
        t[k] = ((pa[k] + pb[k]) / 2.0 + rng.normalish() * 0.12).clamp(0.02, 0.98);
    }
    c.personality = Personality {
        openness: t[0],
        conscientiousness: t[1],
        extraversion: t[2],
        agreeableness: t[3],
        stability: t[4],
        risk: t[5],
        ambition: t[6],
        sociability: t[7],
    };
    c.values = crate::worldgen::random_values(&mut rng, &c.personality);
    c.parents = vec![a, b];
    c.born_day = Some(day);
    c.retired = false;
    c.money = 0;
    c.skill = 0.1;
    c.education = Education::default();
    c.birthday = (day % DAYS_PER_YEAR) as u32;
    let home = w.households[hid as usize].home;
    if let Some(h) = home {
        let door = w.buildings[h as usize].door;
        c.x = door.0;
        c.y = door.1;
        c.inside = Some(h);
        c.home_history.push(HomeSpan { building: h, name: w.buildings[h as usize].name.clone(), from_day: day, to_day: None });
    }
    c.activity = Activity {
        kind: ActionKind::Sleep,
        target: home,
        partner: None,
        phase: Phase::Perform { until: w.tick + 120 },
        started: w.tick,
        commitment: None,
        duration: 120,
    };
    w.citizens.push(c);
    w.households[hid as usize].members.push(id);
    // Family ties with parents and siblings.
    let mut family: Vec<CitizenId> = vec![a, b];
    for &p in &[a, b] {
        for &s in &w.citizens[p as usize].children {
            if !family.contains(&s) && w.citizens[s as usize].active() {
                family.push(s);
            }
        }
    }
    for &f in &family {
        for (x, y) in [(id, f), (f, id)] {
            let mut r = Relation::new(w.tick);
            r.bond = Bond::Family;
            r.familiarity = 0.9;
            r.affinity = 0.7;
            r.trust = 0.9;
            w.citizens[x as usize].relations.insert(y, r);
        }
    }
    for &p in &[a, b] {
        w.citizens[p as usize].children.push(id);
    }
    let (an, bn, cn) = (w.citizens[a as usize].name(), w.citizens[b as usize].name(), w.citizens[id as usize].first_name.clone());
    let ev = w.emit(EventKind::Birth, 58, vec![id, a, b], home, None, None, format!("{an} and {bn} welcomed a baby, {cn}."));
    for &p in &[a, b] {
        let mut m = mem(MemoryKind::Born, vec![id], home, 0.95, 1.0, format!("Our child {cn} was born"));
        m.event = Some(ev);
        add_memory(w, p, m);
        for amb in w.citizens[p as usize].ambitions.iter_mut() {
            if amb.kind == AmbitionKind::StartFamily && amb.status == AmbitionStatus::Active {
                amb.status = AmbitionStatus::Achieved;
                amb.ended_day = Some(day);
                amb.progress = 1.0;
                amb.outcome = format!("{cn} was born");
            }
        }
    }
    id
}

/// Young adults living with their parents move into a home of their own when they can.
fn leaving_home(w: &mut World) {
    let candidates: Vec<CitizenId> = w
        .citizens
        .iter()
        .filter(|c| c.active() && (19..=34).contains(&c.age) && c.job.is_some() && c.money > 80_000 && c.partner().is_none())
        .filter(|c| c.parents.iter().any(|p| w.citizens[*p as usize].active() && w.citizens[*p as usize].household == c.household))
        .map(|c| c.id)
        .collect();
    for cid in candidates {
        let adventure = w.citizens[cid as usize].values.adventure;
        if !w.rng.chance(0.03 + adventure * 0.04) {
            continue;
        }
        let vacant = w.buildings.iter().any(|b| b.kind.is_residential() && !b.blocked && (b.households.len() as u32) < b.units);
        if !vacant {
            continue;
        }
        let name = w.citizens[cid as usize].name();
        let parents: Vec<CitizenId> = w.citizens[cid as usize].parents.clone();
        crate::daily::move_out(w, cid, "to start a life of their own");
        if w.citizens[cid as usize].active() {
            let ev = w.emit(
                EventKind::MovedOut,
                44,
                {
                    let mut v = vec![cid];
                    v.extend(parents.iter().copied());
                    v
                },
                None,
                None,
                None,
                format!("{name} left the family home to live independently."),
            );
            let _ = ev;
        }
    }
}

/// Activities a young child may do: everything else is filtered out for them.
pub fn allowed_for_age(age: u32, action: ActionKind) -> bool {
    match stage(age) {
        Stage::Infant => matches!(action, ActionKind::Sleep | ActionKind::EatHome | ActionKind::Play | ActionKind::Relax),
        Stage::Child => matches!(
            action,
            ActionKind::Sleep
                | ActionKind::EatHome
                | ActionKind::Play
                | ActionKind::Relax
                | ActionKind::School
                | ActionKind::Leisure
                | ActionKind::VisitFriend
                | ActionKind::Club
        ),
        Stage::Teen => {
            !matches!(action, ActionKind::Work | ActionKind::SeekJob | ActionKind::EatOut | ActionKind::BuyGroceries | ActionKind::Study)
        }
        _ => !matches!(action, ActionKind::School | ActionKind::Play),
    }
}

/// Can these two people strike up a conversation? Children mostly talk to children and family.
pub fn can_talk(a: &Citizen, b: &Citizen) -> bool {
    let (ma, mb) = (is_minor(a), is_minor(b));
    if ma == mb {
        return true;
    }
    let family = a.relations.get(&b.id).map(|r| r.bond == Bond::Family).unwrap_or(false);
    let teacher = |adult: &Citizen| adult.job.as_ref().map(|j| j.title.contains("Teacher")).unwrap_or(false);
    family || (ma && teacher(b)) || (mb && teacher(a))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mortality_rises_with_age_and_is_bounded() {
        assert_eq!(annual_mortality(40), 0.0);
        assert!(annual_mortality(70) < annual_mortality(85));
        assert!(annual_mortality(120) <= 0.9);
    }

    #[test]
    fn age_rules() {
        assert!(!allowed_for_age(3, ActionKind::Work));
        assert!(allowed_for_age(9, ActionKind::School));
        assert!(!allowed_for_age(30, ActionKind::School));
        assert!(!allowed_for_age(15, ActionKind::SeekJob));
    }
}

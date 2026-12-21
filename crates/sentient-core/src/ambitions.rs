//! Long-term ambitions shaped by personal values. Ambitions are adopted from a resident's
//! values and circumstances, change their day-to-day choices, and end in success, failure or
//! a change of heart — always for reasons that exist in the simulation.

use crate::economy::{fmt_money, transfer, Account};
use crate::memory::{add_memory, mem};
use crate::model::*;
use crate::time::{DAYS_PER_SEASON, DAYS_PER_YEAR, TICKS_PER_DAY};
use crate::world::World;

pub const MAX_ACTIVE: usize = 2;

pub fn active(c: &Citizen, k: AmbitionKind) -> Option<&Ambition> {
    c.ambitions.iter().find(|a| a.kind == k && a.status == AmbitionStatus::Active)
}

pub fn has(c: &Citizen, k: AmbitionKind) -> bool {
    active(c, k).is_some()
}

/// Price to buy the home a household lives in (houses cost more per unit than flats).
pub fn home_price(w: &World, building: BuildingId) -> Money {
    let b = &w.buildings[building as usize];
    let per_day = (b.rent as f32 * w.config.rent_multiplier) as Money;
    per_day * if b.kind == BuildingKind::House { 380 } else { 320 }
}

/// Daily cost of living used to judge savings targets.
fn living_cost(w: &World, c: &Citizen) -> Money {
    let h = &w.households[c.household as usize];
    let adults = h.members.iter().filter(|&&m| w.citizens[m as usize].active() && w.citizens[m as usize].age >= 18).count().max(1) as Money;
    let rent =
        if h.owned { 0 } else { h.home.map(|b| (w.buildings[b as usize].rent as f32 * w.config.rent_multiplier) as Money).unwrap_or(0) };
    rent / adults + 1_400
}

fn adopt(w: &mut World, cid: CitizenId, mut a: Ambition) {
    let day = w.tick / TICKS_PER_DAY;
    a.started_day = day;
    let c = &mut w.citizens[cid as usize];
    if c.ambitions.iter().filter(|x| x.status == AmbitionStatus::Active).count() >= MAX_ACTIVE {
        return;
    }
    c.ambitions.push(a);
    // Keep the history bounded: drop the oldest finished ambitions.
    while c.ambitions.len() > 10 {
        if let Some(i) = c.ambitions.iter().position(|x| x.status != AmbitionStatus::Active) {
            c.ambitions.remove(i);
        } else {
            break;
        }
    }
}

fn new(kind: AmbitionKind, deadline_days: u64, day: u64, reason: String) -> Ambition {
    Ambition {
        kind,
        status: AmbitionStatus::Active,
        started_day: day,
        deadline_day: day + deadline_days,
        ended_day: None,
        progress: 0.0,
        target_amount: 0,
        target_person: None,
        target_vocation: None,
        attempts: 0,
        reason,
        outcome: String::new(),
    }
}

fn end(w: &mut World, cid: CitizenId, kind: AmbitionKind, status: AmbitionStatus, outcome: String) {
    let day = w.tick / TICKS_PER_DAY;
    let name = w.citizens[cid as usize].name();
    let label = kind.label().to_lowercase();
    let mut found = false;
    for a in w.citizens[cid as usize].ambitions.iter_mut() {
        if a.kind == kind && a.status == AmbitionStatus::Active {
            a.status = status;
            a.ended_day = Some(day);
            a.outcome = outcome.clone();
            if status == AmbitionStatus::Achieved {
                a.progress = 1.0;
            }
            found = true;
            break;
        }
    }
    if !found {
        return;
    }
    let (ek, imp, val, mk, text) = match status {
        AmbitionStatus::Achieved => {
            (EventKind::AmbitionAchieved, 48, 0.85, MemoryKind::Achieved, format!("{name} achieved a long-held goal: {label}. {outcome}"))
        }
        AmbitionStatus::Failed => {
            (EventKind::AmbitionFailed, 40, -0.45, MemoryKind::Setback, format!("{name} had to give up on {label}: {outcome}"))
        }
        _ => (EventKind::AmbitionAbandoned, 24, -0.1, MemoryKind::Setback, format!("{name} set aside the goal to {label}: {outcome}")),
    };
    let ev = w.emit(ek, imp, vec![cid], None, None, None, text);
    let mut m =
        mem(mk, vec![], None, val, if status == AmbitionStatus::Achieved { 0.85 } else { 0.5 }, format!("{}: {}", kind.label(), outcome));
    m.event = Some(ev);
    add_memory(w, cid, m);
}

/// Adopt new ambitions and resolve existing ones. Called once per virtual day.
pub fn daily(w: &mut World) {
    let day = w.tick / TICKS_PER_DAY;
    let n = w.citizens.len();
    for i in 0..n {
        let cid = i as CitizenId;
        let c = &w.citizens[i];
        if !c.active() || c.age < 18 {
            continue;
        }
        resolve(w, cid, day);
        consider(w, cid, day);
    }
}

fn consider(w: &mut World, cid: CitizenId, day: u64) {
    let c = &w.citizens[cid as usize];
    if c.ambitions.iter().filter(|a| a.status == AmbitionStatus::Active).count() >= MAX_ACTIVE {
        return;
    }
    // Recently ended ambitions of the same kind aren't immediately retried.
    let cooled = |k: AmbitionKind| {
        !c.ambitions.iter().any(|a| a.kind == k && a.ended_day.map(|d| day.saturating_sub(d) < DAYS_PER_SEASON * 2).unwrap_or(true))
    };
    let v = &c.values;
    let p = &c.personality;
    let h = &w.households[c.household as usize];
    let cost = living_cost(w, c);
    let runway = c.money as f32 / cost.max(1) as f32;
    let roll = crate::rng::noise01(w.seed ^ day, cid as u64, 4040);
    // Hardship comes first.
    if (h.arrears > 0 || c.days_broke > 3 || (c.job.is_none() && !c.retired && runway < 5.0)) && cooled(AmbitionKind::RecoverFromHardship) {
        let mut a = new(AmbitionKind::RecoverFromHardship, DAYS_PER_SEASON * 2, day, "Money ran short".into());
        a.target_amount = cost * 5;
        adopt(w, cid, a);
        return;
    }
    if roll > 0.15 {
        return; // ambitions form slowly
    }
    let married = c.partner().map(|pp| w.citizens[pp as usize].household == c.household).unwrap_or(false);
    let mut options: Vec<(f32, Ambition)> = Vec::new();
    // What they could realistically put aside per day.
    let surplus = (crate::daily::daily_income(w, c) - cost).max(0);
    if let Some(home) = h.home {
        let reachable = c.money + surplus * (DAYS_PER_YEAR as i64 * 3) * 6 / 10 >= home_price(w, home);
        if reachable
            && !h.owned
            && c.job.is_some()
            && (25..60).contains(&c.age)
            && cooled(AmbitionKind::BuyHome)
            && (v.security > 0.5 || v.family > 0.6)
        {
            let mut a = new(
                AmbitionKind::BuyHome,
                DAYS_PER_YEAR * 3,
                day,
                format!("Values {} and wants to stop paying rent", if v.security >= v.family { "security" } else { "a family home" }),
            );
            a.target_amount = home_price(w, home);
            options.push((v.security.max(v.family) + v.wealth * 0.3, a));
        }
    }
    if (v.wealth > 0.55 || v.security > 0.65)
        && runway < 30.0
        && surplus * (DAYS_PER_SEASON as i64 * 2) > cost * 30 - c.money
        && cooled(AmbitionKind::BuildSavings)
    {
        let mut a = new(AmbitionKind::BuildSavings, DAYS_PER_SEASON * 2, day, "Wants a cushion of savings".into());
        a.target_amount = cost * 30;
        options.push((v.wealth.max(v.security), a));
    }
    if let Some(j) = &c.job {
        if !j.manager && j.level < 2 && v.status > 0.5 && cooled(AmbitionKind::Promotion) {
            options.push((v.status + p.ambition * 0.4, new(AmbitionKind::Promotion, DAYS_PER_YEAR, day, "Wants to get on at work".into())));
        }
    }
    if v.adventure > 0.55 && c.job_satisfaction < 0.45 && c.age < 55 && cooled(AmbitionKind::ChangeCareer) {
        let current = c.job.as_ref().map(|j| w.businesses[j.business as usize].kind).unwrap_or(c.vocation);
        let choices: Vec<BizKind> = BizKind::ALL_PRIVATE.iter().copied().filter(|k| *k != current).collect();
        let target = choices[(crate::rng::noise01(w.seed, cid as u64, day) * choices.len() as f32) as usize % choices.len()];
        let mut a = new(
            AmbitionKind::ChangeCareer,
            DAYS_PER_YEAR,
            day,
            format!("Restless in their work and curious about {}", target.label().to_lowercase()),
        );
        a.target_vocation = Some(target);
        options.push((v.adventure + (1.0 - c.job_satisfaction) * 0.4, a));
    }
    if v.status > 0.55
        && p.ambition > 0.6
        && p.risk > 0.45
        && c.age < 58
        && !c.job.as_ref().map(|j| j.manager).unwrap_or(false)
        && cooled(AmbitionKind::OpenBusiness)
    {
        let failed_before = c.memories.iter().any(|m| m.kind == MemoryKind::BusinessFailed);
        let mut a = new(AmbitionKind::OpenBusiness, DAYS_PER_YEAR * 2, day, "Dreams of being their own boss".into());
        a.target_amount = 380_000;
        // A failed business makes people far more cautious.
        options.push((v.status * p.risk * if failed_before { 0.3 } else { 1.0 }, a));
    }
    if married && v.family > 0.55 && (22..=42).contains(&c.age) && c.children.len() < 3 && cooled(AmbitionKind::StartFamily) {
        options.push((v.family, new(AmbitionKind::StartFamily, DAYS_PER_YEAR * 2, day, "Wants children of their own".into())));
    }
    if p.agreeableness > 0.5 && (v.community > 0.45 || v.family > 0.55) && cooled(AmbitionKind::Reconcile) {
        // Someone they used to be close to and have fallen out with.
        let target = c
            .relations
            .iter()
            .filter(|(&o, r)| r.affinity < -0.2 && w.citizens[o as usize].active())
            .filter(|(&o, r)| {
                r.bond == Bond::Family
                    || c.memories.iter().any(|m| {
                        m.participants.contains(&o)
                            && matches!(m.kind, MemoryKind::BecameFriends | MemoryKind::DeepTalk | MemoryKind::WasHelped)
                    })
            })
            .min_by(|a, b| a.1.affinity.partial_cmp(&b.1.affinity).unwrap_or(std::cmp::Ordering::Equal).then(a.0.cmp(b.0)))
            .map(|(&o, _)| o);
        if let Some(t) = target {
            let mut a = new(
                AmbitionKind::Reconcile,
                DAYS_PER_SEASON * 2,
                day,
                format!("Misses the friendship with {}", w.citizens[t as usize].name()),
            );
            a.target_person = Some(t);
            options.push((p.agreeableness + v.community * 0.3, a));
        }
    }
    let has_kind = |k: AmbitionKind| c.ambitions.iter().any(|a| a.kind == k && a.status == AmbitionStatus::Active);
    options.retain(|(_, a)| !has_kind(a.kind));
    if let Some((_, a)) =
        options.into_iter().max_by(|x, y| x.0.partial_cmp(&y.0).unwrap_or(std::cmp::Ordering::Equal).then(y.1.kind.cmp(&x.1.kind)))
    {
        let name = w.citizens[cid as usize].name();
        let text = format!("{name} set their heart on a new goal: {} ({}).", a.kind.label().to_lowercase(), a.reason.to_lowercase());
        adopt(w, cid, a);
        w.emit(EventKind::Milestone, 18, vec![cid], None, None, None, text);
    }
}

fn resolve(w: &mut World, cid: CitizenId, day: u64) {
    let actives: Vec<Ambition> =
        w.citizens[cid as usize].ambitions.iter().filter(|a| a.status == AmbitionStatus::Active).cloned().collect();
    for a in actives {
        let c = &w.citizens[cid as usize];
        let money = c.money;
        let cost = living_cost(w, c);
        let overdue = day > a.deadline_day;
        let strained = c.stress > 0.85 && !matches!(a.kind, AmbitionKind::RecoverFromHardship);
        match a.kind {
            AmbitionKind::RecoverFromHardship => {
                let arrears = w.households[c.household as usize].arrears;
                let earning = c.job.is_some() || c.retired;
                let ok = arrears == 0 && c.money > cost * 5 && earning;
                set_progress(w, cid, a.kind, (c.money as f32 / (cost * 5).max(1) as f32).min(1.0));
                if ok {
                    end(w, cid, a.kind, AmbitionStatus::Achieved, "back on steady ground with rent paid and savings put by.".into());
                } else if overdue && earning && arrears == 0 {
                    end(w, cid, a.kind, AmbitionStatus::Achieved, "back in work with the rent paid, though savings are still thin.".into());
                } else if overdue {
                    end(w, cid, a.kind, AmbitionStatus::Failed, "still struggling two seasons later.".into());
                }
            }
            AmbitionKind::BuildSavings => {
                let pr = money as f32 / a.target_amount.max(1) as f32;
                set_progress(w, cid, a.kind, pr.min(1.0));
                if pr >= 1.0 {
                    end(w, cid, a.kind, AmbitionStatus::Achieved, format!("saved {}.", fmt_money(money)));
                } else if overdue {
                    end(
                        w,
                        cid,
                        a.kind,
                        AmbitionStatus::Failed,
                        format!("reached {} of the {} they hoped for.", fmt_money(money), fmt_money(a.target_amount)),
                    );
                } else if strained && w.rng.chance(0.05) {
                    end(w, cid, a.kind, AmbitionStatus::Abandoned, "day-to-day bills came first.".into());
                }
            }
            AmbitionKind::BuyHome => {
                let hid = c.household;
                let home = w.households[hid as usize].home;
                let owned = w.households[hid as usize].owned;
                if owned {
                    end(w, cid, a.kind, AmbitionStatus::Achieved, "the household already owns its home.".into());
                    continue;
                }
                let Some(home) = home else {
                    end(w, cid, a.kind, AmbitionStatus::Failed, "they lost their home.".into());
                    continue;
                };
                let price = home_price(w, home);
                let buffer = cost * 20;
                set_progress(w, cid, a.kind, (money as f32 / (price + buffer).max(1) as f32).min(1.0));
                if money >= price + buffer {
                    let paid = transfer(w, Account::Citizen(cid), Account::Treasury, price);
                    let h = &mut w.households[hid as usize];
                    h.owned = true;
                    h.arrears = 0;
                    h.days_in_arrears = 0;
                    let name = w.citizens[cid as usize].name();
                    let bname = w.buildings[home as usize].name.clone();
                    let members = w.households[hid as usize].members.clone();
                    let ev = w.emit(
                        EventKind::HomePurchase,
                        60,
                        members,
                        Some(home),
                        None,
                        Some(paid),
                        format!("{name} bought their home at {bname} for {}.", fmt_money(paid)),
                    );
                    let mut m = mem(MemoryKind::Achieved, vec![], Some(home), 0.9, 0.95, format!("Bought our home at {bname}"));
                    m.event = Some(ev);
                    add_memory(w, cid, m);
                    end(w, cid, a.kind, AmbitionStatus::Achieved, format!("the keys to {bname} are theirs."));
                } else if overdue {
                    end(w, cid, a.kind, AmbitionStatus::Failed, format!("homes cost {} and savings fell short.", fmt_money(price)));
                } else if strained && w.rng.chance(0.04) {
                    end(w, cid, a.kind, AmbitionStatus::Abandoned, "money worries pushed it aside.".into());
                }
            }
            AmbitionKind::Promotion => {
                let lvl = c.job.as_ref().map(|j| j.level).unwrap_or(0);
                if c.job.is_none() {
                    end(w, cid, a.kind, AmbitionStatus::Failed, "they lost their job.".into());
                } else if lvl > 0 && c.job.as_ref().map(|j| j.last_promotion_day >= a.started_day).unwrap_or(false) {
                    end(w, cid, a.kind, AmbitionStatus::Achieved, "their hard work was recognised.".into());
                } else if overdue {
                    end(w, cid, a.kind, AmbitionStatus::Failed, "the promotion never came.".into());
                }
            }
            AmbitionKind::ChangeCareer => {
                let target = a.target_vocation.unwrap_or(BizKind::Cafe);
                let now_kind = c.job.as_ref().map(|j| w.businesses[j.business as usize].kind);
                if now_kind == Some(target) {
                    let name = w.citizens[cid as usize].name();
                    w.emit(
                        EventKind::CareerChange,
                        45,
                        vec![cid],
                        None,
                        None,
                        None,
                        format!("{name} changed careers and now works in a {}.", target.label().to_lowercase()),
                    );
                    end(w, cid, a.kind, AmbitionStatus::Achieved, format!("now working in a {}.", target.label().to_lowercase()));
                } else if overdue {
                    end(w, cid, a.kind, AmbitionStatus::Failed, "no one would take them on in the new line of work.".into());
                }
            }
            AmbitionKind::OpenBusiness => {
                if c.job.as_ref().map(|j| j.manager && w.businesses[j.business as usize].founded_day >= a.started_day).unwrap_or(false) {
                    let bn = c.job.as_ref().map(|j| w.businesses[j.business as usize].name.clone()).unwrap_or_default();
                    end(w, cid, a.kind, AmbitionStatus::Achieved, format!("{bn} is open for business."));
                } else {
                    set_progress(w, cid, a.kind, (c.money as f32 / a.target_amount.max(1) as f32).min(1.0));
                    if overdue {
                        end(w, cid, a.kind, AmbitionStatus::Failed, "the savings or the right shopfront never came together.".into());
                    } else if strained && w.rng.chance(0.05) {
                        end(w, cid, a.kind, AmbitionStatus::Abandoned, "it felt too risky with money this tight.".into());
                    }
                }
            }
            AmbitionKind::StartFamily => {
                let still_together = c.partner().map(|pp| w.citizens[pp as usize].household == c.household).unwrap_or(false);
                if !still_together {
                    end(w, cid, a.kind, AmbitionStatus::Abandoned, "the relationship ended.".into());
                } else if overdue {
                    end(w, cid, a.kind, AmbitionStatus::Failed, "no children came along in the time they hoped.".into());
                }
            }
            AmbitionKind::Reconcile => {
                let Some(t) = a.target_person else { continue };
                let aff = c.relations.get(&t).map(|r| r.affinity).unwrap_or(0.0);
                if !w.citizens[t as usize].active() {
                    end(w, cid, a.kind, AmbitionStatus::Failed, format!("{} is no longer in town.", w.citizens[t as usize].first_name));
                } else if aff > 0.15 {
                    end(w, cid, a.kind, AmbitionStatus::Achieved, format!("they made peace with {}.", w.citizens[t as usize].first_name));
                } else if a.attempts >= 3 || overdue {
                    end(w, cid, a.kind, AmbitionStatus::Failed, format!("{} would not be won round.", w.citizens[t as usize].first_name));
                }
            }
        }
    }
}

fn set_progress(w: &mut World, cid: CitizenId, k: AmbitionKind, p: f32) {
    if let Some(a) = w.citizens[cid as usize].ambitions.iter_mut().find(|a| a.kind == k && a.status == AmbitionStatus::Active) {
        a.progress = p.clamp(0.0, 1.0);
    }
}

/// Weekly career review: steady, skilled workers are promoted (with a raise).
pub fn promotions(w: &mut World) {
    let day = w.tick / TICKS_PER_DAY;
    let ids: Vec<CitizenId> = w.citizens.iter().filter(|c| c.active() && c.job.is_some()).map(|c| c.id).collect();
    for cid in ids {
        let c = &w.citizens[cid as usize];
        let j = c.job.as_ref().unwrap();
        if j.manager || j.level >= 2 {
            continue;
        }
        let b = &w.businesses[j.business as usize];
        let need_shifts = 25 * (j.level as u32 + 1);
        let affordable = b.kind.is_public() || b.recent_profit(7) > 0;
        let eager = if has(c, AmbitionKind::Promotion) { 0.25 } else { 0.0 };
        if j.shifts_worked >= need_shifts
            && j.absences <= 1
            && c.skill >= 0.45 + 0.15 * j.level as f32
            && day.saturating_sub(j.last_promotion_day) >= 28
            && affordable
            && w.rng.chance(0.3 + eager + c.values.status * 0.1)
        {
            let name = c.name();
            let bname = b.name.clone();
            let building = b.building;
            let bid = j.business;
            let jm = w.citizens[cid as usize].job.as_mut().unwrap();
            jm.level += 1;
            jm.wage = jm.wage * 115 / 100;
            jm.shifts_worked = 0;
            jm.last_promotion_day = day;
            let base = jm.title.trim_start_matches("Senior ").trim_start_matches("Lead ").to_string();
            jm.title = format!("{} {base}", if jm.level == 1 { "Senior" } else { "Lead" });
            let title = jm.title.clone();
            let wage = jm.wage;
            let ev = w.emit(
                EventKind::Promotion,
                40,
                vec![cid],
                Some(building),
                Some(bid),
                Some(wage),
                format!("{name} was promoted to {title} at {bname}, now earning {}/hr.", fmt_money(wage)),
            );
            let mut m = mem(MemoryKind::Promoted, vec![], Some(building), 0.8, 0.8, format!("Promoted to {title}"));
            m.event = Some(ev);
            add_memory(w, cid, m);
            let c = &mut w.citizens[cid as usize];
            c.job_satisfaction = (c.job_satisfaction + 0.2).min(1.0);
            if let Some(span) = c.job_history.last_mut() {
                span.title = title;
            }
        }
    }
}

/// Keep the job and home histories (used by life stories) in step with the present.
pub fn sync_histories(w: &mut World) {
    let day = w.tick / TICKS_PER_DAY;
    for i in 0..w.citizens.len() {
        if !w.citizens[i].active() {
            continue;
        }
        let home = w.households[w.citizens[i].household as usize].home;
        let home_name = home.map(|h| w.buildings[h as usize].name.clone());
        let job = w.citizens[i].job.as_ref().map(|j| (j.business, j.title.clone()));
        let job_name = job.as_ref().map(|(b, _)| w.businesses[*b as usize].name.clone());
        let c = &mut w.citizens[i];
        let last_home = c.home_history.last().filter(|h| h.to_day.is_none()).map(|h| h.building);
        if last_home != home {
            if let Some(h) = c.home_history.last_mut() {
                h.to_day.get_or_insert(day);
            }
            if let (Some(h), Some(n)) = (home, home_name) {
                c.home_history.push(HomeSpan { building: h, name: n, from_day: day, to_day: None });
            }
        }
        let last_job = c.job_history.last().filter(|j| j.to_day.is_none()).map(|j| j.business);
        if last_job != job.as_ref().map(|j| j.0) {
            if let Some(j) = c.job_history.last_mut() {
                if j.to_day.is_none() {
                    j.to_day = Some(day);
                    if j.ended.is_empty() {
                        j.ended = "moved on".into();
                    }
                }
            }
            if let (Some((b, t)), Some(n)) = (job, job_name) {
                c.job_history.push(JobSpan { business: b, name: n, title: t, from_day: day, to_day: None, ended: String::new() });
            }
        }
        while c.job_history.len() > 16 {
            c.job_history.remove(0);
        }
        while c.home_history.len() > 12 {
            c.home_history.remove(0);
        }
        c.peak_money = c.peak_money.max(c.money);
    }
}

/// Record why the most recent job ended (called by the economy when it knows the reason).
pub fn note_job_end(w: &mut World, cid: CitizenId, reason: &str) {
    let day = w.tick / TICKS_PER_DAY;
    if let Some(j) = w.citizens[cid as usize].job_history.last_mut() {
        if j.to_day.is_none() {
            j.to_day = Some(day);
            j.ended = reason.to_string();
        }
    }
}

/// A reconciliation attempt between two people who fell out.
pub fn attempt_reconcile(w: &mut World, a: CitizenId, b: CitizenId, building: Option<BuildingId>) -> bool {
    let (pa, pb) = (w.citizens[a as usize].personality.clone(), w.citizens[b as usize].personality.clone());
    let grudge = crate::memory::person_valence(&w.citizens[b as usize], a, w.tick).min(0.0).abs();
    let p = ((pa.agreeableness + pb.agreeableness) / 2.0 * 0.9 - grudge * 0.25 + w.citizens[b as usize].values.community * 0.15)
        .clamp(0.05, 0.9);
    if let Some(am) =
        w.citizens[a as usize].ambitions.iter_mut().find(|x| x.kind == AmbitionKind::Reconcile && x.status == AmbitionStatus::Active)
    {
        am.attempts += 1;
    }
    let (na, nb) = (w.citizens[a as usize].name(), w.citizens[b as usize].name());
    if w.rng.chance(p) {
        for (x, y) in [(a, b), (b, a)] {
            crate::social::adjust(w, x, y, 0.45, 0.2, 0.05);
            if let Some(r) = w.citizens[x as usize].relations.get_mut(&y) {
                r.arguments = 0;
                if r.affinity < 0.2 {
                    r.affinity = 0.2;
                }
            }
        }
        let ev = w.emit(
            EventKind::Reconciled,
            44,
            vec![a, b],
            building,
            None,
            None,
            format!("{na} and {nb} made peace after their falling-out."),
        );
        for (x, y, yn) in [(a, b, nb.clone()), (b, a, na.clone())] {
            let mut m = mem(MemoryKind::Reconciled, vec![y], building, 0.75, 0.8, format!("Made up with {yn}"));
            m.event = Some(ev);
            add_memory(w, x, m);
        }
        true
    } else {
        crate::social::adjust(w, b, a, -0.03, 0.0, 0.02);
        let m = mem(MemoryKind::Setback, vec![b], building, -0.3, 0.4, format!("{nb} wasn't ready to forgive me"));
        add_memory(w, a, m);
        false
    }
}

/// Record training progress for someone changing career; returns true when training completes.
pub fn study_session(w: &mut World, cid: CitizenId) -> bool {
    let c = &mut w.citizens[cid as usize];
    let Some(a) = c.ambitions.iter_mut().find(|a| a.kind == AmbitionKind::ChangeCareer && a.status == AmbitionStatus::Active) else {
        return false;
    };
    if a.progress >= 1.0 {
        return false;
    }
    a.progress = (a.progress + 0.09).min(1.0);
    if a.progress >= 1.0 {
        if let Some(v) = a.target_vocation {
            c.vocation = v;
        }
        c.skill = (c.skill + 0.08).min(1.0);
        c.education.level = c.education.level.max(3);
        return true;
    }
    false
}

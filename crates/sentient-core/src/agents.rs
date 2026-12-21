//! Citizen needs, movement and explainable utility-based decision making.

use crate::economy::{apply_for_jobs, purchase};
use crate::map::Tile;
use crate::memory::{add_memory, mem, memory_mood, place_valence, reinforce};
use crate::model::*;
use crate::time::{daylight, Clock, TICKS_PER_DAY};
use crate::world::{World, DECISION_LOG_LIMIT};

/// Lightweight candidate used while scoring; converted to `Candidate` only for the log.
struct Cand {
    action: ActionKind,
    target: Option<BuildingId>,
    partner: Option<CitizenId>,
    commitment: Option<u32>,
    duration: u32,
    factors: Vec<(&'static str, f32)>,
}

impl Cand {
    fn new(action: ActionKind, target: Option<BuildingId>) -> Self {
        Cand { action, target, partner: None, commitment: None, duration: 30, factors: Vec::with_capacity(8) }
    }
    fn f(&mut self, name: &'static str, v: f32) {
        if v.abs() > 0.004 && v.is_finite() {
            self.factors.push((name, v));
        }
    }
    fn score(&self) -> f32 {
        self.factors.iter().map(|f| f.1).sum()
    }
}

pub fn update_citizens(w: &mut World, clock: &Clock) {
    for i in 0..w.citizens.len() {
        if !w.citizens[i].active() {
            continue;
        }
        tick_needs(w, i, clock);
        advance(w, i as CitizenId, clock);
    }
}

fn tick_needs(w: &mut World, i: usize, clock: &Clock) {
    let now = w.tick;
    let c = &mut w.citizens[i];
    let performing = matches!(c.activity.phase, Phase::Perform { .. });
    let kind = c.activity.kind;
    let asleep = performing && kind == ActionKind::Sleep;
    let ext = c.personality.extraversion;
    let n = &mut c.needs;
    n.food -= if asleep { 0.045 } else { 0.1 };
    if asleep {
        n.energy += 0.2;
    } else {
        n.energy -= 0.068 + if performing && kind == ActionKind::Work { 0.015 } else { 0.0 };
    }
    n.social -= if asleep { 0.01 } else { 0.035 + 0.06 * ext };
    n.fun -= if asleep { 0.01 } else { 0.045 };
    if performing {
        match kind {
            ActionKind::EatHome | ActionKind::EatOut => n.food += 2.8,
            ActionKind::Socialize | ActionKind::Meetup | ActionKind::VisitFriend => {
                n.social += 0.45;
                n.fun += 0.35;
            }
            ActionKind::Leisure => {
                n.fun += 0.75;
                n.social += 0.04;
            }
            ActionKind::Relax => {
                n.fun += 0.32;
                n.energy += 0.05;
            }
            _ => {}
        }
    }
    n.food = n.food.clamp(0.0, 100.0);
    n.energy = n.energy.clamp(0.0, 100.0);
    n.social = n.social.clamp(0.0, 100.0);
    n.fun = n.fun.clamp(0.0, 100.0);
    if n.food < 5.0 || n.energy < 3.0 {
        c.stress = (c.stress + 0.0015).min(1.0);
    }
    if clock.minute.is_multiple_of(15) {
        let needs = (n.food + n.energy + n.social + n.fun) / 400.0;
        let mm = memory_mood(c, now);
        c.mood = (needs * 1.4 - 0.55 - c.stress * 0.6 + mm * 0.35 + (c.personality.stability - 0.5) * 0.2).clamp(-1.0, 1.0);
    }
}

fn advance(w: &mut World, cid: CitizenId, clock: &Clock) {
    let width = w.map.width;
    let now = w.tick;
    let i = cid as usize;
    let mut arrived = false;
    let mut done = false;
    {
        let c = &mut w.citizens[i];
        match &mut c.activity.phase {
            Phase::Travel { path, step } => {
                if (*step as usize) < path.len() {
                    let idx = path[*step as usize] as i32;
                    *step += 1;
                    c.x = idx % width;
                    c.y = idx / width;
                    c.inside = None;
                }
                if *step as usize >= path.len() {
                    arrived = true;
                }
            }
            Phase::Perform { until } => {
                if now >= *until {
                    done = true;
                }
            }
        }
    }
    if arrived {
        arrive(w, cid, clock);
        return;
    }
    if done {
        complete(w, cid, clock);
        decide(w, cid, clock);
        return;
    }
    perform_tick(w, cid, clock);
}

fn perform_tick(w: &mut World, cid: CitizenId, clock: &Clock) {
    let i = cid as usize;
    let kind = w.citizens[i].activity.kind;
    if !matches!(w.citizens[i].activity.phase, Phase::Perform { .. }) {
        return;
    }
    match kind {
        ActionKind::Work => {
            let inside = w.citizens[i].inside;
            let Some(job) = w.citizens[i].job.as_ref() else {
                // Lost the job mid-shift.
                w.citizens[i].activity.phase = Phase::Perform { until: w.tick };
                return;
            };
            let bid = job.business;
            let in_shift = clock.minute_of_day >= job.shift_start && clock.minute_of_day < job.shift_end;
            let at_work = inside == Some(w.businesses[bid as usize].building);
            if at_work && in_shift {
                let j = w.citizens[i].job.as_mut().unwrap();
                j.minutes_today += 1;
                j.worked_today = true;
                w.businesses[bid as usize].hours_worked_today += 1.0 / 60.0;
            }
        }
        ActionKind::Leisure | ActionKind::Socialize | ActionKind::Meetup | ActionKind::Play | ActionKind::Club => {
            // Wander inside parks so they feel alive.
            if let Some(b) = w.citizens[i].inside {
                if w.buildings[b as usize].kind == BuildingKind::Park && w.rng.chance(0.08) {
                    let (x, y) = (w.citizens[i].x, w.citizens[i].y);
                    let dirs = [(0, -1), (1, 0), (0, 1), (-1, 0)];
                    let (dx, dy) = dirs[w.rng.usize(4)];
                    let bl = &w.buildings[b as usize];
                    let (nx, ny) = (x + dx, y + dy);
                    if nx >= bl.x && ny >= bl.y && nx < bl.x + bl.w && ny < bl.y + bl.h && w.map.get(nx, ny) == Tile::Park {
                        w.citizens[i].x = nx;
                        w.citizens[i].y = ny;
                    }
                }
            }
        }
        _ => {}
    }
}

fn home_of(w: &World, cid: CitizenId) -> Option<BuildingId> {
    let c = &w.citizens[cid as usize];
    w.households.get(c.household as usize).and_then(|h| h.home)
}

fn arrive(w: &mut World, cid: CitizenId, clock: &Clock) {
    let i = cid as usize;
    let now = w.tick;
    let act = w.citizens[i].activity.clone();
    let Some(t) = act.target else {
        w.citizens[i].activity.phase = Phase::Perform { until: now + act.duration as u64 };
        return;
    };
    if w.buildings[t as usize].blocked {
        w.citizens[i].unreachable.push((t, now + 6 * 60));
        decide(w, cid, clock);
        return;
    }
    // Enter.
    let bl = &w.buildings[t as usize];
    let is_park = bl.kind == BuildingKind::Park;
    let door = bl.door;
    let (bx, by, bw, bh) = (bl.x, bl.y, bl.w, bl.h);
    {
        let c = &mut w.citizens[i];
        c.inside = Some(t);
        if is_park {
            // Find a walkable park tile near a random spot.
            let mut spot = door;
            for _ in 0..8 {
                let x = bx + 1 + w.rng.usize((bw - 2).max(1) as usize) as i32;
                let y = by + 1 + w.rng.usize((bh - 2).max(1) as usize) as i32;
                if w.map.get(x, y) == Tile::Park {
                    spot = (x, y);
                    break;
                }
            }
            c.x = spot.0;
            c.y = spot.1;
        } else {
            c.x = door.0;
            c.y = door.1;
        }
    }
    let biz = w.buildings[t as usize].business;
    let mut fail_reason: Option<&'static str> = None;
    let mut duration = act.duration as u64;
    match act.kind {
        ActionKind::EatOut => {
            if let Some(b) = biz {
                if purchase(w, cid, b, 1) == 0 {
                    fail_reason = Some("no meal available");
                } else {
                    let vp = w.citizens[i].venue_pref.entry(t).or_insert(0.0);
                    *vp = (*vp + 0.02).min(1.0);
                }
            } else {
                fail_reason = Some("closed");
            }
        }
        ActionKind::BuyGroceries => {
            let hid = w.citizens[i].household as usize;
            let size = w.households[hid].members.len() as i32;
            let want = (size * 4 + 2 - w.households[hid].pantry).max(2);
            let got = biz.map(|b| purchase(w, cid, b, want)).unwrap_or(0);
            if got == 0 {
                fail_reason = Some("shelves empty or too expensive");
            } else {
                w.households[hid].pantry += got;
            }
        }
        ActionKind::EatHome => {
            let hid = w.citizens[i].household as usize;
            if w.households[hid].pantry > 0 {
                w.households[hid].pantry -= 1;
            } else {
                fail_reason = Some("pantry empty");
            }
        }
        ActionKind::Socialize => {
            if let Some(b) = biz {
                let kind = w.businesses[b as usize].kind;
                if kind.sells_meals() && w.citizens[i].money > w.businesses[b as usize].price * 4 && purchase(w, cid, b, 1) > 0 {
                    w.citizens[i].needs.food = (w.citizens[i].needs.food + 12.0).min(100.0);
                }
            }
        }
        ActionKind::Leisure => {
            if let Some(b) = biz {
                if w.businesses[b as usize].kind == BizKind::Bookstore {
                    if purchase(w, cid, b, 1) > 0 {
                        w.citizens[i].needs.fun = (w.citizens[i].needs.fun + 20.0).min(100.0);
                    } else {
                        duration = duration.min(25);
                    }
                }
            }
        }
        ActionKind::MakeAmends => {
            if let Some(t) = act.partner {
                if w.citizens[t as usize].inside.is_some() && w.citizens[t as usize].inside == act.target {
                    crate::ambitions::attempt_reconcile(w, cid, t, act.target);
                } else {
                    duration = 5;
                }
            }
        }
        ActionKind::Meetup => {
            if let Some(cm) = act.commitment {
                if let Some(c) = w.citizens[i].commitments.iter_mut().find(|c| c.id == cm) {
                    c.arrived = true;
                }
            }
        }
        ActionKind::VisitFriend => {
            if let Some(f) = act.partner {
                let fc = &w.citizens[f as usize];
                if fc.inside != Some(t) || fc.activity.kind == ActionKind::Sleep {
                    duration = 5;
                    w.citizens[i].needs.fun -= 3.0;
                }
            }
        }
        ActionKind::Work => {
            if let Some(j) = &w.citizens[i].job {
                let end_tick = (now / TICKS_PER_DAY) * TICKS_PER_DAY + j.shift_end as u64;
                duration = end_tick.saturating_sub(now).max(10);
            }
        }
        _ => {}
    }
    if let Some(reason) = fail_reason {
        if act.kind == ActionKind::EatOut || act.kind == ActionKind::BuyGroceries {
            let name = w.buildings[t as usize].name.clone();
            let m = mem(MemoryKind::BadService, vec![], Some(t), -0.3, 0.25, format!("Wasted a trip to {name}: {reason}"));
            add_memory(w, cid, m);
            let vp = w.citizens[i].venue_pref.entry(t).or_insert(0.0);
            *vp = (*vp - 0.1).max(-1.0);
        }
        decide(w, cid, clock);
        return;
    }
    w.citizens[i].activity.phase = Phase::Perform { until: now + duration.max(1) };
}

fn complete(w: &mut World, cid: CitizenId, _clock: &Clock) {
    let i = cid as usize;
    let act = w.citizens[i].activity.clone();
    match act.kind {
        ActionKind::School => {
            w.citizens[i].education.school_days += 1;
        }
        ActionKind::Study => {
            if crate::ambitions::study_session(w, cid) {
                let name = w.citizens[i].name();
                let v = w.citizens[i].vocation.label().to_lowercase();
                w.emit(
                    EventKind::Milestone,
                    30,
                    vec![cid],
                    act.target,
                    None,
                    None,
                    format!("{name} finished retraining for work in a {v}."),
                );
            }
        }
        ActionKind::SeekJob => {
            w.citizens[i].last_job_search = w.tick;
            apply_for_jobs(w, cid);
        }
        ActionKind::EatOut => {
            if let Some(t) = act.target {
                if let Some(b) = w.buildings[t as usize].business {
                    let q = w.businesses[b as usize].quality;
                    if w.rng.chance(0.12) {
                        let name = w.buildings[t as usize].name.clone();
                        let (v, txt) = if q > 0.5 {
                            (0.35 + q * 0.3, format!("A lovely meal at {name}"))
                        } else {
                            (-0.3, format!("Slow, disappointing service at {name}"))
                        };
                        add_memory(
                            w,
                            cid,
                            mem(if v > 0.0 { MemoryKind::GoodMeal } else { MemoryKind::BadService }, vec![], Some(t), v, 0.25, txt),
                        );
                    }
                    let vp = w.citizens[i].venue_pref.entry(t).or_insert(0.0);
                    *vp = (*vp + (q - 0.5) * 0.06).clamp(-1.0, 1.0);
                }
            }
        }
        ActionKind::Work => {
            let mut grew = false;
            if let Some(j) = w.citizens[i].job.as_mut() {
                if j.minutes_today >= 4 * 60 {
                    j.shifts_worked += 1;
                    grew = true;
                }
            }
            if grew {
                // Experience builds skill slowly.
                let c = &mut w.citizens[i];
                c.skill = (c.skill + 0.002).min(1.0);
            }
        }
        _ => {}
    }
}

fn dist(w: &World, c: &Citizen, b: BuildingId) -> i32 {
    let a = w.buildings[b as usize].access;
    (a.0 - c.x).abs() + (a.1 - c.y).abs()
}

fn venue_open(w: &World, b: &Business, clock: &Clock, min_left: u32) -> bool {
    if !b.is_open_at(clock.minute_of_day, clock.is_weekend()) {
        return false;
    }
    let (_, close) = b.kind.hours();
    if close.saturating_sub(clock.minute_of_day) < min_left || w.buildings[b.building as usize].blocked {
        return false;
    }
    let sells = b.kind.sells_meals() || b.kind.sells_groceries() || b.kind == BizKind::Bookstore;
    !sells || crate::economy::staffed_now(w, b.id)
}

fn friends_and_rivals_at(w: &World, c: &Citizen, b: BuildingId) -> (u32, u32) {
    let mut f = 0;
    let mut r = 0;
    if let Some(occ) = w.occupancy.get(b as usize) {
        for o in occ {
            if let Some(rel) = c.relations.get(o) {
                if rel.is_rival() {
                    r += 1;
                } else if rel.is_friend() {
                    f += 1;
                }
            }
        }
    }
    (f, r)
}

fn goal_priority(c: &Citizen, k: GoalKind) -> f32 {
    c.goals.iter().find(|g| g.kind == k).map(|g| g.priority).unwrap_or(0.0)
}

/// Minutes until the next work shift starts today (None if no shift pending).
fn minutes_to_shift(w: &World, c: &Citizen, clock: &Clock) -> Option<u32> {
    let j = c.job.as_ref()?;
    let b = &w.businesses[j.business as usize];
    if clock.is_weekend() && !b.kind.open_weekends() {
        return None;
    }
    if j.worked_today || clock.minute_of_day >= j.shift_start {
        return None;
    }
    Some(j.shift_start - clock.minute_of_day)
}

fn gather(w: &World, cid: CitizenId, clock: &Clock, excluded: &[BuildingId]) -> (Vec<Cand>, Vec<String>) {
    let c = &w.citizens[cid as usize];
    let p = &c.personality;
    let now = w.tick;
    let mut out: Vec<Cand> = Vec::with_capacity(16);
    let mut constraints: Vec<String> = Vec::new();
    let hunger = (100.0 - c.needs.food) / 100.0;
    let tired = (100.0 - c.needs.energy) / 100.0;
    let lonely = (100.0 - c.needs.social) / 100.0;
    let bored = (100.0 - c.needs.fun) / 100.0;
    let hour = clock.hour_f();
    let night = !(6.0..22.0).contains(&hour);
    let light = daylight(clock.minute_of_day, clock.season);
    let money = c.money;
    let save_goal = goal_priority(c, GoalKind::SaveMoney);
    let rest_goal = goal_priority(c, GoalKind::Rest);
    let friends_goal = goal_priority(c, GoalKind::MakeFriends).max(goal_priority(c, GoalKind::FindPartner));
    let home = home_of(w, cid).filter(|h| !excluded.contains(h));
    let mealtime = matches!(clock.hour, 7..=8 | 12..=13 | 18..=20);
    let weather_pen = w.weather.kind.outdoor_penalty();
    let unreachable = |b: BuildingId| excluded.contains(&b) || c.unreachable.iter().any(|(u, until)| *u == b && *until > now);
    let shift_in = minutes_to_shift(w, c, clock);
    // Cap activities so they do not overrun the next obligation.
    let mut cap: u32 = 600;
    if let Some(m) = shift_in {
        cap = cap.min(m.saturating_sub(35).max(15));
    }
    let mut commit_cap: u32 = 900;
    for cm in &c.commitments {
        if cm.at_tick > now && !cm.arrived {
            let travel = dist(w, c, cm.building) as u32 + 10;
            commit_cap = commit_cap.min(((cm.at_tick - now) as u32).saturating_sub(travel + 20).max(10));
        }
    }
    cap = cap.min(commit_cap);
    let whim = |seed: u64| -> f32 { crate::rng::noise01(w.seed ^ now, cid as u64, seed) * 0.12 * (0.4 + p.openness * 0.6) };
    let v = &c.values;
    let age = c.age;
    let minor = age < crate::lifecycle::ADULT_AGE;
    let saving = crate::ambitions::has(c, AmbitionKind::BuildSavings)
        || crate::ambitions::has(c, AmbitionKind::BuyHome)
        || crate::ambitions::has(c, AmbitionKind::RecoverFromHardship);
    let price_pain = |price: Money| -> f32 {
        let affordability = (price as f32 / (money.max(1) as f32 / 10.0)).min(2.0);
        price as f32 / 1000.0 * (0.12 + c.stress * 0.5) + affordability * 0.25 + save_goal * 0.3
    };

    // --- Sleep
    {
        let mut k = Cand::new(ActionKind::Sleep, home);
        k.f("Fatigue", tired.powf(1.3) * 1.7);
        if night {
            k.f("Night time", 0.9);
        } else if hour >= 20.5 {
            k.f("Evening", 0.35);
        } else if (8.0..20.0).contains(&hour) {
            k.f("Daytime", -0.9 * (1.0 - tired * 0.6));
        }
        if tired > 0.85 {
            k.f("Exhaustion", 1.0);
        }
        if age < 13 && hour >= 19.5 {
            k.f("Bedtime", 1.0);
        } else if minor && hour >= 21.5 {
            k.f("Bedtime", 0.4);
        }
        k.f("Goal: recover", rest_goal * 0.25);
        k.f("Whim", whim(1));
        let mut dur = ((100.0 - c.needs.energy) / 0.2).clamp(60.0, 600.0) as u32;
        if let Some(j) = &c.job {
            // Conscientious workers set an alarm for tomorrow's shift.
            let minute = clock.minute_of_day;
            let until_shift = if j.shift_start > minute { j.shift_start - minute } else { j.shift_start + 1440 - minute };
            if p.conscientiousness > 0.35 && until_shift > 300 {
                dur = dur.min(until_shift.saturating_sub(40));
            }
        }
        k.duration = dur.max(45);
        if home.is_none() {
            constraints.push("No home: sleeping rough".into());
        }
        out.push(k);
    }

    // --- Eat at home
    if let Some(h) = home {
        let pantry = w.households[c.household as usize].pantry;
        if pantry > 0 || minor {
            let mut k = Cand::new(ActionKind::EatHome, Some(h));
            k.f("Hunger", hunger.powf(1.2) * 1.5);
            if mealtime {
                k.f("Mealtime", 0.25);
            }
            k.f("Thrift", c.stress * 0.15 + save_goal * 0.15);
            k.f("Homebody", (1.0 - p.extraversion) * 0.1);
            k.f("Distance", -(dist(w, c, h) as f32) * 0.012);
            k.f("Whim", whim(2));
            k.duration = 30;
            out.push(k);
        } else {
            constraints.push("Pantry is empty".into());
        }
    }

    // --- Venues
    let in_shift_soon = shift_in.map(|m| m < 60).unwrap_or(false);
    let mut best_eat: Option<Cand> = None;
    let mut best_social: Option<Cand> = None;
    let mut best_leisure: Option<Cand> = None;
    let mut best_grocery: Option<Cand> = None;
    let mut unaffordable: Vec<&str> = Vec::new();
    for b in &w.businesses {
        if unreachable(b.building) {
            continue;
        }
        let kind = b.kind;
        let d = dist(w, c, b.building) as f32;
        let memories = place_valence(c, b.building, now);
        let pref = c.venue_pref.get(&b.building).copied().unwrap_or(0.0);
        // Eat out
        if kind.sells_meals() && venue_open(w, b, clock, 40) && b.stock > 0 {
            if money < b.price * 3 {
                unaffordable.push(&b.name);
            } else {
                let (fr, rv) = friends_and_rivals_at(w, c, b.building);
                let mut k = Cand::new(ActionKind::EatOut, Some(b.building));
                let hw = if kind == BizKind::Bar { 0.8 } else { 1.25 };
                k.f("Hunger", hunger.powf(1.2) * hw);
                k.f("Company", lonely * 0.4 * (0.4 + p.extraversion));
                if mealtime {
                    k.f("Mealtime", 0.2);
                }
                k.f("Favourite place", pref * 0.45);
                k.f("Memories of place", memories * 0.5);
                k.f("Quality", (b.quality - 0.5) * 0.3);
                k.f("Friends there", (fr as f32).min(3.0) * 0.15);
                k.f("Rival there", -(rv as f32) * 0.4);
                if saving {
                    k.f("Saving for a goal", -0.3);
                }
                k.f("Values status", (b.quality - 0.5) * v.status * 0.4);
                if pref == 0.0 && memories == 0.0 {
                    k.f("Something new", v.adventure * 0.2);
                }
                k.f("Heard it's struggling", -crate::info::believes_struggling(c, b.id) * 0.25);
                k.f("Price", -price_pain(b.price));
                k.f("Distance", -d * 0.012);
                k.f("Whim", whim(10 + b.id as u64));
                k.duration = if kind == BizKind::Bar { 60 } else { 45 };
                if best_eat.as_ref().map(|e| k.score() > e.score()).unwrap_or(true) {
                    best_eat = Some(k);
                }
            }
        }
        // Groceries
        if kind.sells_groceries() && venue_open(w, b, clock, 25) && b.stock > 0 && home.is_some() {
            let pantry = w.households[c.household as usize].pantry;
            let size = w.households[c.household as usize].members.len() as i32;
            if pantry < size * 2 + 1 && money >= b.price * 2 {
                let mut k = Cand::new(ActionKind::BuyGroceries, Some(b.building));
                k.f("Pantry low", if pantry == 0 { 0.75 } else { 0.35 });
                k.f("Hunger", hunger * 0.3);
                k.f("Organised", p.conscientiousness * 0.2);
                k.f("Price", -(b.price as f32 / 1000.0) * c.stress * 0.4);
                k.f("Memories of place", memories * 0.3);
                k.f("Distance", -d * 0.012);
                k.duration = 20;
                if best_grocery.as_ref().map(|e| k.score() > e.score()).unwrap_or(true) {
                    best_grocery = Some(k);
                }
            }
        }
        // Socialise
        if matches!(kind, BizKind::Cafe | BizKind::Bar | BizKind::Park) && venue_open(w, b, clock, 50) && !in_shift_soon {
            let (fr, rv) = friends_and_rivals_at(w, c, b.building);
            let mut k = Cand::new(ActionKind::Socialize, Some(b.building));
            k.f("Loneliness", lonely.powf(1.1) * (0.6 + p.extraversion * 0.6 + p.sociability * 0.3));
            k.f("Boredom", bored * 0.3);
            k.f("Friends there", (fr as f32).min(4.0) * 0.2);
            k.f("Rival there", -(rv as f32) * 0.45);
            k.f("Favourite place", pref * 0.35);
            if kind == BizKind::Park {
                k.f("Community spirit", v.community * 0.2);
            } else if saving {
                k.f("Saving for a goal", -0.25);
            }
            if pref == 0.0 && memories == 0.0 {
                k.f("Something new", v.adventure * 0.15);
            }
            k.f("Memories of place", memories * 0.5);
            k.f("Goal: people", friends_goal * 0.25);
            if (17.0..21.5).contains(&hour) || (clock.is_weekend() && (11.0..21.0).contains(&hour)) {
                k.f("Free time", 0.12 + p.extraversion * 0.15);
            }
            if kind == BizKind::Park {
                k.f("Weather", -weather_pen * 0.9);
                k.f("Darkness", -(1.0 - light) * 0.6);
            } else {
                k.f("Price", -price_pain(b.price) * 0.6);
                if kind == BizKind::Bar && hour < 17.0 {
                    k.f("Too early", -0.4);
                }
            }
            if night && hour >= 23.0 || hour < 6.0 {
                k.f("Late", -0.8);
            }
            k.f("Distance", -d * 0.012);
            k.f("Whim", whim(20 + b.id as u64));
            k.duration = (60.0 + p.extraversion * 60.0) as u32;
            if best_social.as_ref().map(|e| k.score() > e.score()).unwrap_or(true) {
                best_social = Some(k);
            }
        }
        // Leisure
        if matches!(kind, BizKind::Park | BizKind::Bookstore) && venue_open(w, b, clock, 40) && !in_shift_soon {
            let mut k = Cand::new(ActionKind::Leisure, Some(b.building));
            k.f("Boredom", bored.powf(1.1) * (0.6 + p.openness * 0.55));
            if clock.is_weekend() && (10.0..19.0).contains(&hour) {
                k.f("Weekend", 0.15);
            }
            k.f("Favourite place", pref * 0.3);
            k.f("Memories of place", memories * 0.4);
            if kind == BizKind::Park {
                k.f("Weather", -weather_pen);
                k.f("Daylight", light * 0.15 - (1.0 - light) * 0.6);
            } else {
                if money < b.price * 3 {
                    continue;
                }
                k.f("Curiosity", p.openness * 0.15);
                k.f("Price", -price_pain(b.price) * 0.7);
            }
            k.f("Distance", -d * 0.012);
            k.f("Whim", whim(30 + b.id as u64));
            k.duration = (60.0 + p.openness * 60.0) as u32;
            if best_leisure.as_ref().map(|e| k.score() > e.score()).unwrap_or(true) {
                best_leisure = Some(k);
            }
        }
    }
    if !unaffordable.is_empty() && hunger > 0.4 {
        constraints.push(format!("Can't comfortably afford {}", unaffordable.iter().take(2).copied().collect::<Vec<_>>().join(", ")));
    }
    out.extend(best_eat);
    out.extend(best_grocery);
    out.extend(best_social);
    out.extend(best_leisure);

    // --- Work
    if let Some(j) = &c.job {
        let b = &w.businesses[j.business as usize];
        let workday = !clock.is_weekend() || b.kind.open_weekends();
        let travel = dist(w, c, b.building) as u32 + 10;
        let shift_len = j.shift_end - j.shift_start;
        let m = clock.minute_of_day;
        if workday
            && m + travel + 25 >= j.shift_start
            && m + 30 < j.shift_end
            && j.minutes_today + 30 < shift_len
            && !unreachable(b.building)
        {
            let mut k = Cand::new(ActionKind::Work, Some(b.building));
            k.f("Duty", 1.3 + p.conscientiousness * 0.9);
            k.f("Values money", v.wealth * 0.3);
            if crate::ambitions::has(c, AmbitionKind::Promotion) {
                k.f("Ambition: promotion", 0.3);
            }
            k.f("Money worries", c.stress * 0.4);
            k.f("Job satisfaction", (c.job_satisfaction - 0.5) * 0.6);
            if m > j.shift_start + 15 {
                k.f("Running late", 0.3);
            }
            k.f("Fatigue", -tired * 0.6);
            if hunger > 0.75 {
                k.f("Starving", -0.5);
            }
            k.f("Goal: recover", -rest_goal * 0.4);
            k.f("Whim", whim(40));
            k.duration = j.shift_end.saturating_sub(m);
            out.push(k);
        } else if workday && j.minutes_today == 0 && m >= j.shift_end.saturating_sub(30) && m < j.shift_end {
            constraints.push("Missed today's shift".into());
        }
    } else if c.retired {
        constraints.push("Retired".into());
    }

    // --- Visit a friend at home
    if !night && !in_shift_soon {
        let mut best: Option<Cand> = None;
        for (&f, r) in c.relations.iter() {
            if r.affinity < 0.35 || r.familiarity < 0.3 {
                continue;
            }
            let fc = &w.citizens[f as usize];
            if !fc.active() || fc.household == c.household {
                continue;
            }
            let Some(fh) = w.households[fc.household as usize].home else { continue };
            if fc.inside != Some(fh) || fc.activity.kind == ActionKind::Sleep || unreachable(fh) {
                continue;
            }
            let mut k = Cand::new(ActionKind::VisitFriend, Some(fh));
            k.partner = Some(f);
            k.f("Loneliness", lonely * (0.5 + p.extraversion * 0.4));
            k.f("Affinity", r.affinity * 0.5);
            if r.bond == Bond::Family {
                k.f("Family ties", v.family * 0.35);
            }
            k.f("Memories together", crate::memory::person_valence(c, f, now) * 0.3);
            k.f("Distance", -(dist(w, c, fh) as f32) * 0.012);
            k.f("Whim", whim(50 + f as u64));
            k.duration = 75;
            if best.as_ref().map(|e| k.score() > e.score()).unwrap_or(true) {
                best = Some(k);
            }
        }
        out.extend(best);
    }

    // --- Relax at home
    if let Some(h) = home {
        let mut k = Cand::new(ActionKind::Relax, Some(h));
        k.f("Baseline", 0.22);
        k.f("Boredom", bored * 0.25 * (1.0 - p.extraversion));
        k.f("Fatigue", tired * 0.2);
        k.f("Homebody", (1.0 - p.extraversion) * 0.15);
        let family_home = w
            .occupancy
            .get(h as usize)
            .map(|o| o.iter().any(|&m| m != cid && w.citizens[m as usize].household == c.household))
            .unwrap_or(false);
        if family_home {
            k.f("Family at home", v.family * 0.2);
        }
        if night {
            k.f("Night time", 0.1);
        }
        k.f("Goal: recover", rest_goal * 0.15);
        k.f("Distance", -(dist(w, c, h) as f32) * 0.008);
        k.f("Whim", whim(60));
        k.duration = 45;
        out.push(k);
    }

    // --- Look for work
    let job_goal = goal_priority(c, GoalKind::FindJob).max(goal_priority(c, GoalKind::BetterJob));
    if job_goal > 0.0 && !c.retired {
        let th = &w.businesses[0];
        if venue_open(w, th, clock, 45) && !unreachable(th.building) {
            let mut k = Cand::new(ActionKind::SeekJob, Some(th.building));
            k.f("Goal: work", 0.4 + job_goal * 0.9);
            k.f("Money worries", c.stress * 0.6);
            k.f("Ambition", p.ambition * 0.3);
            if c.job.is_none() {
                k.f("Values security", v.security * 0.3);
            }
            if crate::ambitions::has(c, AmbitionKind::RecoverFromHardship) {
                k.f("Getting back on their feet", 0.4);
            }
            k.f("Time unemployed", (c.days_unemployed as f32 * 0.03).min(0.4));
            if now.saturating_sub(c.last_job_search) < TICKS_PER_DAY {
                k.f("Applied recently", -1.2);
            }
            if c.job.is_some() && shift_in.is_some() {
                k.f("Has a shift today", -0.3);
            }
            k.f("Distance", -(dist(w, c, th.building) as f32) * 0.012);
            k.duration = 40;
            out.push(k);
        } else if c.job.is_none() {
            constraints.push("Job board closed right now".into());
        }
    }

    // --- Commitments
    for cm in &c.commitments {
        if cm.arrived || unreachable(cm.building) {
            continue;
        }
        let travel = dist(w, c, cm.building) as u64 + 10;
        if now + travel + 30 >= cm.at_tick && now <= cm.at_tick + 30 {
            let aff = c.relations.get(&cm.with).map(|r| r.affinity).unwrap_or(0.0);
            let mut k = Cand::new(ActionKind::Meetup, Some(cm.building));
            k.partner = Some(cm.with);
            k.commitment = Some(cm.id);
            k.f("Promise", 1.1 + p.conscientiousness * 0.9);
            if now + travel >= cm.at_tick {
                k.f("About to be late", 0.6);
            }
            k.f("Affinity", aff * 0.6);
            k.f("Loneliness", lonely * 0.3);
            k.f("Fatigue", -tired * 0.5);
            k.f("Whim", whim(70));
            k.duration = ((cm.at_tick + 75).saturating_sub(now)) as u32;
            out.push(k);
        }
    }

    // --- School (children and teenagers, weekdays)
    if (crate::lifecycle::SCHOOL_AGE..crate::lifecycle::ADULT_AGE).contains(&age) && !clock.is_weekend() && (7.5..14.5).contains(&hour) {
        if let Some(sb) = crate::lifecycle::has_school(w).map(|b| w.businesses[b as usize].building).filter(|&b| !unreachable(b)) {
            let mut k = Cand::new(ActionKind::School, Some(sb));
            k.f("School day", 1.6 + p.conscientiousness * 0.5);
            k.f("Fatigue", -tired * 0.4);
            k.duration = (15 * 60u32).saturating_sub(clock.minute_of_day).max(30);
            out.push(k);
        } else {
            constraints.push("No school in town yet".into());
        }
    }
    // --- Play (young children: at home, or in the park by day)
    if age < 13 {
        let park = if age >= 6 && light > 0.6 && weather_pen < 0.4 {
            w.businesses
                .iter()
                .filter(|b| b.kind == BizKind::Park && !unreachable(b.building))
                .min_by_key(|b| dist(w, c, b.building))
                .map(|b| b.building)
        } else {
            None
        };
        let mut k = Cand::new(ActionKind::Play, park.or(home));
        k.f("Wants to play", 0.45 + bored * 0.7);
        if let Some(pk) = park {
            k.f("Distance", -(dist(w, c, pk) as f32) * 0.015);
        }
        k.f("Whim", whim(80));
        k.duration = 60;
        out.push(k);
    }
    // --- Club meetings
    if let Some((club, venue, start)) = crate::community::due_meeting(w, c, clock) {
        if !unreachable(venue) {
            let members = &w.clubs[club as usize].members;
            let friends = members.iter().filter(|m| c.relations.get(m).map(|r| r.is_friend()).unwrap_or(false)).count();
            let mut k = Cand::new(ActionKind::Club, Some(venue));
            k.f("Club night", 0.9 + v.community * 0.6 + p.sociability * 0.2);
            k.f("Friends in the club", (friends as f32 * 0.1).min(0.4));
            k.f("Fatigue", -tired * 0.4);
            k.duration = (start + 90).saturating_sub(clock.minute_of_day).max(30);
            out.push(k);
        }
    }
    // --- Study towards a career change (evenings)
    if let Some(a) = crate::ambitions::active(c, AmbitionKind::ChangeCareer) {
        if a.progress < 1.0 && (17.5..21.0).contains(&hour) {
            let place = w
                .businesses
                .iter()
                .filter(|b| b.kind == BizKind::Bookstore && venue_open(w, b, clock, 60) && !unreachable(b.building))
                .min_by_key(|b| dist(w, c, b.building))
                .map(|b| b.building)
                .or(home);
            let mut k = Cand::new(ActionKind::Study, place);
            k.f("Ambition: new career", 0.55 + v.adventure * 0.3);
            k.f("Fatigue", -tired * 0.5);
            k.f("Boredom", -bored * 0.2);
            k.duration = 90;
            out.push(k);
        }
    }
    // --- Make amends with someone they fell out with
    if let Some(a) = crate::ambitions::active(c, AmbitionKind::Reconcile) {
        if let Some(t) = a.target_person {
            let tc = &w.citizens[t as usize];
            let th = home_of(w, t);
            if let Some(th) = th.filter(|&h| tc.active() && tc.inside == Some(h)) {
                if tc.activity.kind == ActionKind::Sleep || !(10.0..20.5).contains(&hour) {
                    // not a good moment
                } else {
                    if !unreachable(th) {
                        let mut k = Cand::new(ActionKind::MakeAmends, Some(th));
                        k.partner = Some(t);
                        k.f("Wants to make peace", 0.5 + p.agreeableness * 0.6);
                        k.f("Loneliness", lonely * 0.2);
                        k.f("Distance", -(dist(w, c, th) as f32) * 0.012);
                        k.duration = 30;
                        out.push(k);
                    }
                }
            }
        }
    }
    out.retain(|k| crate::lifecycle::allowed_for_age(age, k.action));

    for k in out.iter_mut() {
        if !matches!(k.action, ActionKind::Work | ActionKind::Sleep | ActionKind::Meetup) {
            k.duration = k.duration.min(cap).max(10);
        } else if k.action == ActionKind::Sleep && commit_cap < 600 && !night {
            k.duration = k.duration.min(commit_cap).max(20);
        }
    }
    if c.money < 2_000 {
        constraints.push("Nearly broke".into());
    }
    (out, constraints)
}

/// A plain-language account of a decision, built only from the scored factors.
fn explain(w: &World, cands: &[Cand]) -> String {
    let place = |t: Option<BuildingId>| t.map(|b| format!(" at {}", w.buildings[b as usize].name)).unwrap_or_default();
    let Some(top) = cands.first() else { return String::new() };
    let mut pos: Vec<&(&str, f32)> = top.factors.iter().filter(|f| f.1 > 0.05 && f.0 != "Whim").collect();
    pos.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let reasons: Vec<String> = pos.iter().take(2).map(|f| f.0.to_lowercase()).collect();
    let mut s = format!("{}{}", top.action.label(), place(top.target));
    if !reasons.is_empty() {
        s.push_str(&format!(", mostly because of {}", reasons.join(" and ")));
    }
    let worst = top.factors.iter().filter(|f| f.1 < -0.1).min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    if let Some(wf) = worst {
        s.push_str(&format!(", despite {}", wf.0.to_lowercase()));
    }
    s.push('.');
    if let Some(second) = cands.get(1) {
        let gap = top.score() - second.score();
        let why = second.factors.iter().filter(|f| f.1 < -0.05).min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        s.push_str(&format!(
            " {}{} was the runner-up ({:.2} behind{}).",
            second.action.label(),
            place(second.target),
            gap,
            why.map(|f| format!(", held back by {}", f.0.to_lowercase())).unwrap_or_default()
        ));
    }
    s
}

pub fn decide(w: &mut World, cid: CitizenId, clock: &Clock) {
    w.decide_depth += 1;
    if w.decide_depth <= 3 {
        decide_inner(w, cid, clock);
    } else {
        let now = w.tick;
        let c = &mut w.citizens[cid as usize];
        c.activity = Activity {
            kind: ActionKind::Idle,
            target: c.inside,
            partner: None,
            phase: Phase::Perform { until: now + 10 },
            started: now,
            commitment: None,
            duration: 10,
        };
    }
    w.decide_depth -= 1;
}

fn decide_inner(w: &mut World, cid: CitizenId, clock: &Clock) {
    let i = cid as usize;
    let now = w.tick;
    w.citizens[i].unreachable.retain(|(_, until)| *until > now);
    let mut excluded: Vec<BuildingId> = Vec::new();
    for _attempt in 0..4 {
        let (mut cands, constraints) = gather(w, cid, clock, &excluded);
        if cands.is_empty() {
            break;
        }
        cands.sort_by(|a, b| {
            b.score()
                .partial_cmp(&a.score())
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.action.cmp(&b.action))
                .then(a.target.cmp(&b.target))
        });
        let chosen = &cands[0];
        let summary = explain(w, &cands);
        let record = DecisionRecord {
            summary,
            tick: now,
            chosen: chosen.action,
            target: chosen.target,
            candidates: cands
                .iter()
                .take(4)
                .map(|k| {
                    let mut fs: Vec<Factor> =
                        k.factors.iter().map(|(n, v)| Factor { name: (*n).to_string(), value: (*v * 100.0).round() / 100.0 }).collect();
                    fs.sort_by(|a, b| b.value.abs().partial_cmp(&a.value.abs()).unwrap_or(std::cmp::Ordering::Equal));
                    fs.truncate(5);
                    Candidate { action: k.action, target: k.target, partner: k.partner, score: k.score(), factors: fs }
                })
                .collect(),
            constraints,
        };
        let (action, target, partner, commitment, duration) =
            (chosen.action, chosen.target, chosen.partner, chosen.commitment, chosen.duration);
        {
            let c = &mut w.citizens[i];
            c.decision_count += 1;
            c.decisions.push_back(record);
            while c.decisions.len() > DECISION_LOG_LIMIT {
                c.decisions.pop_front();
            }
        }
        if let Some(t) = target {
            reinforce(w, cid, partner, Some(t));
        }
        if start(w, cid, action, target, partner, commitment, duration, clock) {
            return;
        }
        if let Some(t) = target {
            excluded.push(t);
            w.citizens[i].unreachable.push((t, now + 6 * 60));
            w.citizens[i].path_failures += 1;
            if let Some(d) = w.citizens[i].decisions.back_mut() {
                d.constraints.push(format!("Could not reach {}", w.buildings[t as usize].name));
            }
        } else {
            break;
        }
    }
    // Fallback: wait where they are and reconsider shortly.
    let c = &mut w.citizens[i];
    c.activity = Activity {
        kind: ActionKind::Idle,
        target: c.inside,
        partner: None,
        phase: Phase::Perform { until: now + 15 },
        started: now,
        commitment: None,
        duration: 15,
    };
}

#[allow(clippy::too_many_arguments)]
fn start(
    w: &mut World,
    cid: CitizenId,
    action: ActionKind,
    target: Option<BuildingId>,
    partner: Option<CitizenId>,
    commitment: Option<u32>,
    duration: u32,
    clock: &Clock,
) -> bool {
    let i = cid as usize;
    let now = w.tick;
    let act = Activity {
        kind: action,
        target,
        partner,
        phase: Phase::Perform { until: now + duration as u64 },
        started: now,
        commitment,
        duration,
    };
    let Some(t) = target else {
        w.citizens[i].activity = act;
        return true;
    };
    if w.buildings[t as usize].blocked {
        return false;
    }
    let (cx, cy, inside) = (w.citizens[i].x, w.citizens[i].y, w.citizens[i].inside);
    if inside == Some(t) {
        w.citizens[i].activity = act;
        // Already here: run arrival logic (purchases etc.) immediately.
        w.citizens[i].activity.phase = Phase::Travel { path: vec![], step: 0 };
        arrive(w, cid, clock);
        return true;
    }
    let from = match inside {
        Some(b) if w.buildings[b as usize].kind != BuildingKind::Park => w.buildings[b as usize].access,
        _ => {
            if w.map.get(cx, cy).walkable() {
                (cx, cy)
            } else {
                match w.map.nearest_walkable(cx, cy) {
                    Some(p) => p,
                    None => return false,
                }
            }
        }
    };
    let to = w.buildings[t as usize].access;
    let Some(path) = w.map.find_path(from, to) else { return false };
    let c = &mut w.citizens[i];
    c.x = from.0;
    c.y = from.1;
    c.inside = None;
    c.activity = act;
    c.activity.phase = Phase::Travel { path: path.to_vec(), step: 0 };
    if path.is_empty() {
        arrive(w, cid, clock);
    }
    true
}

/// Utility evaluation for tests and the inspector: what would this citizen choose right now?
pub fn preview_choice(w: &World, cid: CitizenId) -> Option<(ActionKind, f32)> {
    let clock = w.clock();
    let (mut cands, _) = gather(w, cid, &clock, &[]);
    cands.sort_by(|a, b| b.score().partial_cmp(&a.score()).unwrap_or(std::cmp::Ordering::Equal).then(a.action.cmp(&b.action)));
    cands.first().map(|k| (k.action, k.score()))
}

/// Score of a specific action for a citizen right now (None if unavailable).
pub fn action_score(w: &World, cid: CitizenId, action: ActionKind) -> Option<f32> {
    let clock = w.clock();
    let (cands, _) = gather(w, cid, &clock, &[]);
    cands.iter().filter(|k| k.action == action).map(|k| k.score()).fold(None, |acc, s| Some(acc.map_or(s, |a: f32| a.max(s))))
}

pub fn wake_note(_c: &Citizen) {}

/// Convenience used by daily logic: whether the citizen is currently in a given building.
pub fn is_at(c: &Citizen, b: BuildingId) -> bool {
    c.inside == Some(b)
}

pub fn label_for(c: &Citizen) -> String {
    let base = c.activity.kind.label();
    match &c.activity.phase {
        Phase::Travel { .. } => match c.activity.kind {
            ActionKind::Work => "Commuting to work".into(),
            ActionKind::Sleep | ActionKind::Relax | ActionKind::EatHome => "Heading home".into(),
            _ => format!("On the way: {}", base.to_lowercase()),
        },
        _ => base.into(),
    }
}

#[allow(dead_code)]
fn _unused(_: Tile) {}

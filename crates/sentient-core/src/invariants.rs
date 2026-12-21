//! Explicit world-state invariants. `check` returns every violation found.

use crate::model::*;
use crate::world::{World, DECISION_LOG_LIMIT, MEMORY_LIMIT, RECENT_EVENT_LIMIT, RELATION_LIMIT, TIMELINE_LIMIT};

pub fn check(w: &World) -> Vec<String> {
    let mut v = Vec::new();
    let nc = w.citizens.len() as u32;
    let nb = w.buildings.len() as u32;
    let nbiz = w.businesses.len() as u32;
    let nh = w.households.len() as u32;

    // Structural sanity (also guards imported snapshots).
    if w.map.tiles.len() != (w.map.width.max(0) * w.map.height.max(0)) as usize || w.map.width <= 0 || w.map.height <= 0 {
        v.push("map tile count does not match its size".into());
        return v;
    }
    if w.businesses.first().map(|b| b.kind != BizKind::TownHall).unwrap_or(true) {
        v.push("business 0 must be the town hall".into());
    }
    if w.occupancy.len() > nb as usize {
        v.push("occupancy index larger than building list".into());
    }

    // Size caps keep a hostile imported file from exhausting memory or time.
    if nc > 50_000 || nb > 20_000 || nbiz > 20_000 || nh > 50_000 || w.clubs.len() > 5_000 || w.constructions.len() > 5_000 {
        v.push("world is larger than SENTIENT supports".into());
        return v;
    }
    if w.map.width > 1_000 || w.map.height > 1_000 {
        v.push("map is larger than SENTIENT supports".into());
        return v;
    }

    // References added in world schema 2 (clubs, news, families, histories).
    let cit = |id: CitizenId| id < nc;
    for c in &w.clubs {
        if c.venue >= nb || c.weekday >= 7 || c.hour >= 24 || !cit(c.founder) || c.members.iter().any(|&m| !cit(m)) {
            v.push(format!("club {} refers to something that does not exist", c.id));
        }
    }
    for k in &w.constructions {
        if k.building >= nb {
            v.push("construction site refers to a missing building".into());
        }
    }
    if w.spread_log.iter().any(|s| !cit(s.to) || s.from.map(|f| !cit(f)).unwrap_or(false)) {
        v.push("news log refers to a missing resident".into());
    }
    if w.rumours.iter().any(|r| {
        !cit(r.started_by)
            || r.subject.map(|x| !cit(x)).unwrap_or(false)
            || r.subject2.map(|x| !cit(x)).unwrap_or(false)
            || r.business.map(|x| x >= nbiz).unwrap_or(false)
    }) {
        v.push("rumour refers to something that does not exist".into());
    }
    for c in &w.citizens {
        let bad_belief = c.beliefs.iter().any(|b| {
            b.from.map(|x| !cit(x)).unwrap_or(false)
                || b.subject.map(|x| !cit(x)).unwrap_or(false)
                || b.subject2.map(|x| !cit(x)).unwrap_or(false)
                || b.business.map(|x| x >= nbiz).unwrap_or(false)
        });
        let bad_family = c.parents.iter().chain(c.children.iter()).any(|&x| !cit(x));
        let bad_clubs = c.clubs.iter().any(|&k| k as usize >= w.clubs.len());
        let bad_hist = c.job_history.iter().any(|j| j.business >= nbiz) || c.home_history.iter().any(|h| h.building >= nb);
        let bad_amb = c.ambitions.iter().any(|a| a.target_person.map(|x| !cit(x)).unwrap_or(false));
        if bad_belief || bad_family || bad_clubs || bad_hist || bad_amb {
            v.push(format!("resident {} refers to someone or something that does not exist", c.id));
            break;
        }
        if c.beliefs.len() > 200 || c.ambitions.len() > 50 || c.job_history.len() > 500 || c.home_history.len() > 500 {
            v.push(format!("resident {} has more history than SENTIENT keeps", c.id));
            break;
        }
    }

    // Money conservation & non-negativity
    let total = w.total_money();
    if total != w.money_supply {
        v.push(format!("money not conserved: total {} != supply {}", total, w.money_supply));
    }
    if w.treasury < 0 {
        v.push(format!("treasury negative: {}", w.treasury));
    }
    if w.external < 0 {
        v.push("external sector negative".into());
    }

    for (i, b) in w.buildings.iter().enumerate() {
        if b.id != i as u32 {
            v.push(format!("building id mismatch at {i}"));
        }
        if b.households.len() as u32 > b.units {
            v.push(format!("building {} over capacity: {} households in {} units", b.id, b.households.len(), b.units));
        }
        for &h in &b.households {
            if h >= nh || w.households[h as usize].home != Some(b.id) {
                v.push(format!("building {} lists household {} that does not live there", b.id, h));
            }
        }
        if let Some(bz) = b.business {
            if bz >= nbiz || w.businesses[bz as usize].building != b.id {
                v.push(format!("building {} business link broken", b.id));
            }
        }
        if !w.map.get(b.access.0, b.access.1).walkable() {
            v.push(format!("building {} access tile not walkable", b.id));
        }
    }

    for (i, b) in w.businesses.iter().enumerate() {
        if b.id != i as u32 {
            v.push(format!("business id mismatch at {i}"));
        }
        if b.cash < 0 {
            v.push(format!("business {} negative cash", b.id));
        }
        if b.building >= nb {
            v.push(format!("business {} has invalid building", b.id));
        }
        if b.owner.map(|o| o >= nc).unwrap_or(false) {
            v.push(format!("business {} has invalid owner", b.id));
        }
        if b.applicants.iter().any(|&a| a >= nc) {
            v.push(format!("business {} has invalid applicants", b.id));
        }
        if b.stock < 0 {
            v.push(format!("business {} negative stock", b.id));
        }
        if b.status == BizStatus::Closed && !b.employees.is_empty() {
            v.push(format!("closed business {} still has employees", b.id));
        }
        for &e in &b.employees {
            if e >= nc {
                v.push(format!("business {} has invalid employee {}", b.id, e));
                continue;
            }
            match &w.citizens[e as usize].job {
                Some(j) if j.business == b.id => {}
                _ => v.push(format!("business {} lists {} who doesn't work there", b.id, e)),
            }
        }
        let mut sorted = b.employees.clone();
        sorted.sort();
        sorted.dedup();
        if sorted.len() != b.employees.len() {
            v.push(format!("business {} has duplicate employees", b.id));
        }
    }

    for (i, h) in w.households.iter().enumerate() {
        if h.id != i as u32 {
            v.push(format!("household id mismatch at {i}"));
        }
        if h.pantry < 0 {
            v.push(format!("household {} negative pantry", h.id));
        }
        for &m in &h.members {
            if m >= nc || w.citizens[m as usize].household != h.id {
                v.push(format!("household {} lists {} who belongs elsewhere", h.id, m));
            }
        }
        if let Some(home) = h.home {
            if home >= nb || !w.buildings[home as usize].kind.is_residential() || !w.buildings[home as usize].households.contains(&h.id) {
                v.push(format!("household {} home link broken", h.id));
            }
        }
    }

    for (i, c) in w.citizens.iter().enumerate() {
        if c.id != i as u32 {
            v.push(format!("citizen id mismatch at {i}"));
        }
        if c.money < 0 {
            v.push(format!("citizen {} negative money", c.id));
        }
        if c.household >= nh {
            v.push(format!("citizen {} has invalid household", c.id));
            continue;
        }
        if c.relations.keys().any(|&o| o >= nc)
            || c.memories.iter().any(|m| m.participants.iter().any(|&p| p >= nc) || m.location.map(|l| l >= nb).unwrap_or(false))
        {
            v.push(format!("citizen {} references invalid ids", c.id));
        }
        if c.job.as_ref().map(|j| j.business >= nbiz).unwrap_or(false) {
            v.push(format!("citizen {} job references invalid business", c.id));
        }
        if !c.active() {
            continue;
        }
        if c.activity.partner.map(|p| p >= nc).unwrap_or(false)
            || c.venue_pref.keys().any(|&b| b >= nb)
            || c.unreachable.iter().any(|u| u.0 >= nb)
        {
            v.push(format!("citizen {} activity or preferences reference invalid ids", c.id));
        }
        if let Some(p) = c.partner() {
            if !w.citizens[p as usize].active() {
                v.push(format!("citizen {} is partnered to someone who left town", c.id));
            }
        }
        if c.household >= nh || !w.households[c.household as usize].members.contains(&c.id) {
            v.push(format!("citizen {} not in their household", c.id));
        }
        if let Some(j) = &c.job {
            if j.business >= nbiz || !w.businesses[j.business as usize].employees.contains(&c.id) {
                v.push(format!("citizen {} job link broken", c.id));
            }
        }
        let n = &c.needs;
        for (name, x) in [("food", n.food), ("energy", n.energy), ("social", n.social), ("fun", n.fun)] {
            if !x.is_finite() || !(0.0..=100.0).contains(&x) {
                v.push(format!("citizen {} need {name} out of range: {x}", c.id));
            }
        }
        for (name, x) in
            [("mood", c.mood), ("stress", c.stress), ("reputation", c.reputation), ("satisfaction", c.job_satisfaction), ("skill", c.skill)]
        {
            if !x.is_finite() {
                v.push(format!("citizen {} {name} not finite", c.id));
            }
        }
        for t in c.personality.as_array() {
            if !t.is_finite() || !(0.0..=1.0).contains(&t) {
                v.push(format!("citizen {} trait out of range", c.id));
            }
        }
        if !w.map.in_bounds(c.x, c.y) {
            v.push(format!("citizen {} out of bounds at ({}, {})", c.id, c.x, c.y));
        }
        if let Some(b) = c.inside {
            if b >= nb {
                v.push(format!("citizen {} inside invalid building", c.id));
            }
        }
        if let Some(t) = c.activity.target {
            if t >= nb {
                v.push(format!("citizen {} activity target invalid", c.id));
            }
        }
        match &c.activity.phase {
            Phase::Perform { until } => {
                if *until > w.tick + 2 * crate::time::TICKS_PER_DAY {
                    v.push(format!("citizen {} stuck in an activity until tick {}", c.id, until));
                }
            }
            Phase::Travel { path, step } => {
                if *step as usize > path.len() {
                    v.push(format!("citizen {} travel step beyond path", c.id));
                }
            }
        }
        if c.memories.len() > MEMORY_LIMIT {
            v.push(format!("citizen {} memory unbounded: {}", c.id, c.memories.len()));
        }
        if c.relations.len() > RELATION_LIMIT * 2 {
            v.push(format!("citizen {} relations unbounded: {}", c.id, c.relations.len()));
        }
        if c.decisions.len() > DECISION_LOG_LIMIT || c.timeline.len() > TIMELINE_LIMIT {
            v.push(format!("citizen {} logs unbounded", c.id));
        }
        for (&o, r) in &c.relations {
            if o == c.id || o >= nc {
                v.push(format!("citizen {} has invalid relation to {}", c.id, o));
            }
            for x in [r.familiarity, r.affinity, r.trust, r.romance] {
                if !x.is_finite() || !(-1.0..=1.0).contains(&x) {
                    v.push(format!("citizen {} relation {} value out of range", c.id, o));
                }
            }
        }
        for m in &c.memories {
            if m.participants.iter().any(|&p| p >= nc) {
                v.push(format!("citizen {} memory references invalid citizen", c.id));
            }
            if !m.valence.is_finite() || !m.salience.is_finite() {
                v.push(format!("citizen {} memory not finite", c.id));
            }
        }
        for cm in &c.commitments {
            if cm.with >= nc || cm.building >= nb {
                v.push(format!("citizen {} invalid commitment", c.id));
            }
        }
    }
    if w.recent_events.len() > RECENT_EVENT_LIMIT {
        v.push("event log unbounded".into());
    }
    v
}

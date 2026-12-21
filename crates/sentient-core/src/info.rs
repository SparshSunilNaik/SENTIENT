//! Information and rumour. Nobody knows everything: residents learn about events by being
//! there, by hearing it from someone, or by reading The Sentinel. Rumours are guesses built
//! from real cues; they can be confirmed or disproved by what happens next.

use crate::model::*;
use crate::rng::hash3;
use crate::time::TICKS_PER_DAY;
use crate::world::World;
use serde::{Deserialize, Serialize};

pub const BELIEF_LIMIT: usize = 20;
pub const SPREAD_LIMIT: usize = 4000;
pub const RUMOUR_LIMIT: usize = 400;

/// One hop of information between people (or from the newspaper / direct experience).
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Spread {
    pub key: u64,
    pub from: Option<CitizenId>,
    pub to: CitizenId,
    pub tick: u64,
    pub via: BeliefSource,
    pub confidence: f32,
}

/// A rumour circulating in town and whether reality has settled it yet.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Rumour {
    pub key: u64,
    pub kind: BeliefKind,
    pub subject: Option<CitizenId>,
    pub subject2: Option<CitizenId>,
    pub business: Option<BusinessId>,
    pub started_tick: u64,
    pub started_by: CitizenId,
    pub text: String,
    pub resolved: Option<bool>,
    pub resolved_tick: Option<u64>,
}

fn news_key(event: EventId) -> u64 {
    hash3(event, 0x4E45_5753, 1)
}

pub fn rumour_key(kind: BeliefKind, a: Option<u32>, b: Option<u32>, biz: Option<u32>) -> u64 {
    let k = kind as u64;
    let (x, y) = match (a, b) {
        (Some(p), Some(q)) if p > q => (Some(q), Some(p)),
        other => other,
    };
    hash3(k * 7919 + biz.map(|v| v as u64 + 1).unwrap_or(0), x.map(|v| v as u64 + 1).unwrap_or(0), y.map(|v| v as u64 + 1).unwrap_or(0))
}

pub fn knows(c: &Citizen, key: u64) -> bool {
    c.beliefs.iter().any(|b| b.key == key)
}

/// Store a belief, keeping the most important and recent ones within the limit.
pub fn add_belief(w: &mut World, cid: CitizenId, b: Belief) {
    let now = w.tick;
    let c = &mut w.citizens[cid as usize];
    if !c.active() {
        return;
    }
    if let Some(existing) = c.beliefs.iter_mut().find(|x| x.key == b.key) {
        // Hearing it again (or seeing proof) raises confidence; direct sources win.
        existing.confidence = existing.confidence.max(b.confidence).min(1.0);
        if matches!(b.source, BeliefSource::Witnessed | BeliefSource::Newspaper) {
            existing.source = b.source;
        }
        return;
    }
    c.beliefs.push(b);
    if c.beliefs.len() > BELIEF_LIMIT {
        let score =
            |x: &Belief| x.importance as f32 * x.confidence / (1.0 + now.saturating_sub(x.tick) as f32 / (TICKS_PER_DAY as f32 * 7.0));
        let (i, _) = c
            .beliefs
            .iter()
            .enumerate()
            .min_by(|a, b2| score(a.1).partial_cmp(&score(b2.1)).unwrap_or(std::cmp::Ordering::Equal).then(a.0.cmp(&b2.0)))
            .unwrap();
        c.beliefs.remove(i);
    }
}

fn log_spread(w: &mut World, s: Spread) {
    w.spread_log.push_back(s);
    while w.spread_log.len() > SPREAD_LIMIT {
        w.spread_log.pop_front();
    }
}

/// Called for every recorded event: the people involved and those present know first-hand.
pub fn on_event(w: &mut World, ev: &Event) {
    if ev.importance < 30 || matches!(ev.kind, EventKind::Intervention | EventKind::Milestone | EventKind::Weather) {
        return;
    }
    let key = news_key(ev.id);
    let mut witnesses: Vec<CitizenId> = ev.actors.clone();
    if let Some(b) = ev.building {
        if let Some(occ) = w.occupancy.get(b as usize) {
            for &o in occ.iter().take(30) {
                if !witnesses.contains(&o) {
                    witnesses.push(o);
                }
            }
        }
    }
    for cid in witnesses {
        if (cid as usize) >= w.citizens.len() || !w.citizens[cid as usize].active() {
            continue;
        }
        let b = Belief {
            key,
            kind: BeliefKind::News,
            event: Some(ev.id),
            subject: ev.actors.first().copied(),
            subject2: ev.actors.get(1).copied(),
            business: ev.business,
            confidence: 1.0,
            source: BeliefSource::Witnessed,
            from: None,
            tick: ev.tick,
            hops: 0,
            importance: ev.importance,
            confirmed: Some(true),
            text: String::new(),
        };
        add_belief(w, cid, b);
        log_spread(w, Spread { key, from: None, to: cid, tick: ev.tick, via: BeliefSource::Witnessed, confidence: 1.0 });
    }
    resolve_by_event(w, ev);
}

/// In conversation, the speaker passes on the most interesting thing the listener hasn't heard.
pub fn share(w: &mut World, speaker: CitizenId, listener: CitizenId) {
    let now = w.tick;
    // Not every conversation passes something on.
    if !w.rng.chance(0.45) {
        return;
    }
    let trust = w.citizens[listener as usize].relations.get(&speaker).map(|r| r.trust).unwrap_or(0.3);
    let best = {
        let s = &w.citizens[speaker as usize];
        let l = &w.citizens[listener as usize];
        s.beliefs
            .iter()
            .filter(|b| !knows(l, b.key) && b.confidence > 0.3 && b.hops < 4 && b.subject != Some(listener) && b.subject2 != Some(listener))
            .filter(|b| now.saturating_sub(b.tick) < TICKS_PER_DAY * 21)
            .max_by(|a, b| {
                // Unconfirmed rumours are juicier than routine news.
                let juice = |x: &Belief| if x.kind != BeliefKind::News && x.confirmed.is_none() { 1.8 } else { 1.0 };
                let sa = a.importance as f32 * a.confidence * juice(a) / (1.0 + a.hops as f32 * 0.5);
                let sb = b.importance as f32 * b.confidence * juice(b) / (1.0 + b.hops as f32 * 0.5);
                sa.partial_cmp(&sb).unwrap_or(std::cmp::Ordering::Equal).then(b.key.cmp(&a.key))
            })
            .cloned()
    };
    let Some(b) = best else { return };
    let conf = (b.confidence * (0.55 + 0.4 * trust)).min(0.98);
    let nb = Belief { confidence: conf, source: BeliefSource::Heard, from: Some(speaker), tick: now, hops: b.hops.saturating_add(1), ..b };
    let key = nb.key;
    add_belief(w, listener, nb.clone());
    log_spread(w, Spread { key, from: Some(speaker), to: listener, tick: now, via: BeliefSource::Heard, confidence: conf });
    // Beliefs change behaviour: a friend's trouble draws sympathy, news of a new place draws curiosity.
    match nb.kind {
        BeliefKind::News => {
            if let Some(ev) = nb.event.and_then(|e| w.event(e)).cloned() {
                if ev.kind == EventKind::BusinessOpened {
                    if let Some(bd) = ev.building {
                        let adv = w.citizens[listener as usize].values.adventure;
                        let p = w.citizens[listener as usize].venue_pref.entry(bd).or_insert(0.0);
                        *p = (*p + 0.1 + adv * 0.1).min(1.0);
                    }
                }
            }
        }
        BeliefKind::RumourStruggling => {
            if let Some(biz) = nb.business {
                let bd = w.businesses[biz as usize].building;
                let p = w.citizens[listener as usize].venue_pref.entry(bd).or_insert(0.0);
                *p = (*p - 0.05 * conf).max(-1.0);
            }
        }
        _ => {}
    }
}

/// Speculation from real cues the speaker can observe.
pub fn speculate(w: &mut World, speaker: CitizenId) {
    let now = w.tick;
    let s = &w.citizens[speaker as usize];
    // Staff and owners notice when their business is struggling.
    if let Some(j) = &s.job {
        let b = &w.businesses[j.business as usize];
        if !b.kind.is_public() && b.distress_days >= 3 {
            let key = rumour_key(BeliefKind::RumourStruggling, None, None, Some(b.id));
            let text = format!("Word is that {} is struggling to stay open.", b.name);
            start_rumour(w, speaker, key, BeliefKind::RumourStruggling, None, None, Some(j.business), text, 0.65);
            return;
        }
    }
    // Close friends and family notice money trouble.
    let s = &w.citizens[speaker as usize];
    let troubled = s
        .relations
        .iter()
        .filter(|(&o, r)| (r.is_friend() || r.bond == Bond::Family) && w.citizens[o as usize].active())
        .find(|(&o, _)| w.households[w.citizens[o as usize].household as usize].arrears > 0 || w.citizens[o as usize].days_broke > 2)
        .map(|(&o, _)| o);
    if let Some(o) = troubled {
        let key = rumour_key(BeliefKind::RumourHardship, Some(o), None, None);
        let text = format!("People say {} is behind on money.", w.citizens[o as usize].name());
        start_rumour(w, speaker, key, BeliefKind::RumourHardship, Some(o), None, None, text, 0.6);
    }
    let _ = now;
}

/// Two people seen getting close start a romance rumour among those who noticed.
pub fn witnessed_flirt(w: &mut World, a: CitizenId, b: CitizenId, building: Option<BuildingId>) {
    let Some(bd) = building else { return };
    let watchers: Vec<CitizenId> =
        w.occupancy.get(bd as usize).map(|o| o.iter().copied().filter(|&x| x != a && x != b).take(6).collect()).unwrap_or_default();
    if watchers.is_empty() {
        return;
    }
    let key = rumour_key(BeliefKind::RumourRomance, Some(a), Some(b), None);
    let text = format!(
        "{} and {} were seen looking very cosy at {}.",
        w.citizens[a as usize].name(),
        w.citizens[b as usize].name(),
        w.buildings[bd as usize].name
    );
    for wch in watchers {
        if w.citizens[wch as usize].age < 13 {
            continue;
        }
        start_rumour(w, wch, key, BeliefKind::RumourRomance, Some(a), Some(b), None, text.clone(), 0.5);
    }
}

#[allow(clippy::too_many_arguments)]
fn start_rumour(
    w: &mut World,
    who: CitizenId,
    key: u64,
    kind: BeliefKind,
    s1: Option<CitizenId>,
    s2: Option<CitizenId>,
    biz: Option<BusinessId>,
    text: String,
    conf: f32,
) {
    let now = w.tick;
    if knows(&w.citizens[who as usize], key) {
        return;
    }
    if !w.rumours.iter().any(|r| r.key == key && r.resolved.is_none()) {
        w.rumours.push_back(Rumour {
            key,
            kind,
            subject: s1,
            subject2: s2,
            business: biz,
            started_tick: now,
            started_by: who,
            text: text.clone(),
            resolved: None,
            resolved_tick: None,
        });
        while w.rumours.len() > RUMOUR_LIMIT {
            w.rumours.pop_front();
        }
    }
    let b = Belief {
        key,
        kind,
        event: None,
        subject: s1,
        subject2: s2,
        business: biz,
        confidence: conf,
        source: BeliefSource::Witnessed,
        from: None,
        tick: now,
        hops: 0,
        importance: 36,
        confirmed: None,
        text,
    };
    add_belief(w, who, b);
    log_spread(w, Spread { key, from: None, to: who, tick: now, via: BeliefSource::Witnessed, confidence: conf });
}

fn settle(w: &mut World, key: u64, truth: bool, why: String) {
    let now = w.tick;
    let Some(r) = w.rumours.iter_mut().find(|r| r.key == key && r.resolved.is_none()) else { return };
    r.resolved = Some(truth);
    r.resolved_tick = Some(now);
    let text = r.text.clone();
    for c in w.citizens.iter_mut() {
        for b in c.beliefs.iter_mut().filter(|b| b.key == key) {
            b.confirmed = Some(truth);
            b.confidence = if truth { 1.0 } else { 0.05 };
        }
    }
    let mut heard: Vec<CitizenId> = w.spread_log.iter().filter(|s| s.key == key).map(|s| s.to).collect();
    heard.sort_unstable();
    heard.dedup();
    let believers = heard.len();
    if believers >= 2 {
        let (kind, verdict) = if truth {
            (EventKind::RumourConfirmed, "turned out to be true")
        } else {
            (EventKind::RumourDisproved, "turned out to be wrong")
        };
        w.emit(
            kind,
            if truth { 32 } else { 28 },
            vec![],
            None,
            None,
            None,
            format!("A rumour heard by {believers} residents {verdict}: \"{text}\" {why}"),
        );
    }
}

fn resolve_by_event(w: &mut World, ev: &Event) {
    match ev.kind {
        EventKind::BusinessClosed => {
            if let Some(b) = ev.business {
                settle(w, rumour_key(BeliefKind::RumourStruggling, None, None, Some(b)), true, "The business has closed.".into());
            }
        }
        EventKind::Romance => {
            if let (Some(&a), Some(&b)) = (ev.actors.first(), ev.actors.get(1)) {
                settle(w, rumour_key(BeliefKind::RumourRomance, Some(a), Some(b), None), true, "They are now a couple.".into());
            }
        }
        EventKind::Evicted | EventKind::Departure => {
            for &a in &ev.actors {
                settle(w, rumour_key(BeliefKind::RumourHardship, Some(a), None, None), true, "The money trouble was real.".into());
            }
        }
        _ => {}
    }
}

/// Daily: rumours that reality has contradicted for long enough are disproved; confidence fades.
pub fn daily(w: &mut World) {
    let now = w.tick;
    let open: Vec<Rumour> = w.rumours.iter().filter(|r| r.resolved.is_none()).cloned().collect();
    for r in open {
        let age_days = now.saturating_sub(r.started_tick) / TICKS_PER_DAY;
        match r.kind {
            BeliefKind::RumourStruggling => {
                if let Some(b) = r.business {
                    let biz = &w.businesses[b as usize];
                    if age_days >= 14 && biz.status == BizStatus::Open && biz.distress_days == 0 {
                        settle(w, r.key, false, format!("{} is still open and doing fine.", biz.name));
                    }
                }
            }
            BeliefKind::RumourRomance => {
                if age_days >= 28 {
                    settle(w, r.key, false, "Nothing came of it.".into());
                }
            }
            BeliefKind::RumourHardship => {
                if let Some(s) = r.subject {
                    let c = &w.citizens[s as usize];
                    if age_days >= 21 && c.active() && w.households[c.household as usize].arrears == 0 && c.days_broke == 0 {
                        settle(w, r.key, false, format!("{} is getting by.", c.first_name));
                    }
                }
            }
            BeliefKind::News => {}
        }
    }
    for c in w.citizens.iter_mut() {
        for b in c.beliefs.iter_mut() {
            if b.confirmed.is_none() {
                b.confidence *= 0.97;
            }
        }
        c.beliefs.retain(|b| b.confidence > 0.08 || b.confirmed == Some(true));
    }
}

/// Morning: some residents read yesterday's Sentinel and learn its stories.
pub fn read_newspaper(w: &mut World) {
    let Some(ed) = w.chronicle.back().cloned() else { return };
    let ids: Vec<EventId> = std::iter::once(&ed.lead).chain(ed.articles.iter()).flat_map(|a| a.event_ids.iter().copied()).collect();
    if ids.is_empty() {
        return;
    }
    let readers: Vec<CitizenId> = w
        .citizens
        .iter()
        .filter(|c| c.active() && c.age >= 12)
        .filter(|c| {
            crate::rng::noise01(w.seed ^ w.tick, c.id as u64, 777) < 0.15 + c.personality.openness * 0.25 + c.values.community * 0.1
        })
        .map(|c| c.id)
        .collect();
    let now = w.tick;
    for r in readers {
        for &e in &ids {
            let Some(ev) = w.event(e).cloned() else { continue };
            let key = news_key(e);
            if knows(&w.citizens[r as usize], key) {
                continue;
            }
            let b = Belief {
                key,
                kind: BeliefKind::News,
                event: Some(e),
                subject: ev.actors.first().copied(),
                subject2: ev.actors.get(1).copied(),
                business: ev.business,
                confidence: 0.95,
                source: BeliefSource::Newspaper,
                from: None,
                tick: now,
                hops: 1,
                importance: ev.importance,
                confirmed: Some(true),
                text: String::new(),
            };
            add_belief(w, r, b);
            log_spread(w, Spread { key, from: None, to: r, tick: now, via: BeliefSource::Newspaper, confidence: 0.95 });
        }
    }
}

/// Key used for a recorded event's news (for the UI to look up how it spread).
pub fn key_for_event(event: EventId) -> u64 {
    news_key(event)
}

/// How much a resident believes a business is in trouble (0..1).
pub fn believes_struggling(c: &Citizen, biz: BusinessId) -> f32 {
    c.beliefs
        .iter()
        .filter(|b| b.business == Some(biz) && b.kind == BeliefKind::RumourStruggling)
        .filter(|b| b.confirmed != Some(false))
        .map(|b| b.confidence)
        .fold(0.0, f32::max)
}

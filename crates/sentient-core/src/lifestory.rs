//! Life stories assembled from a resident's recorded history. Every sentence comes from
//! stored state (job and home spans, family links, ambitions, memories) or from recorded
//! events, whose ids are attached so the UI can link to them.

use crate::chronicle::describe;
use crate::economy::fmt_money;
use crate::model::*;
use crate::time::{Clock, DAYS_PER_YEAR, TICKS_PER_DAY};
use crate::world::World;
use serde_json::{json, Value};

fn day_label(day: u64) -> String {
    let c = Clock::at(day * TICKS_PER_DAY + 12 * 60);
    format!("{} {} of Year {}", c.season.name(), c.day_of_season, c.year)
}

fn years(days: u64) -> String {
    let y = days / DAYS_PER_YEAR;
    let s = (days % DAYS_PER_YEAR) / crate::time::DAYS_PER_SEASON;
    match (y, s) {
        (0, 0) => "less than a season".into(),
        (0, s) => format!("{s} season{}", if s == 1 { "" } else { "s" }),
        (y, _) => format!("{y} year{}", if y == 1 { "" } else { "s" }),
    }
}

/// End a generated line with a full stop if it has no closing punctuation.
fn sentence(s: String) -> String {
    let t = s.trim_end();
    if t.ends_with(['.', '!', '?', '"', '”']) {
        t.to_string()
    } else {
        format!("{t}.")
    }
}

/// Lowercase only the first letter, so names later in the text keep their capitals.
fn lower_first(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_lowercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

struct Chapter {
    title: &'static str,
    paras: Vec<String>,
    events: Vec<EventId>,
}

impl Chapter {
    fn new(title: &'static str) -> Self {
        Chapter { title, paras: vec![], events: vec![] }
    }
    fn json(self) -> Option<Value> {
        if self.paras.is_empty() {
            None
        } else {
            Some(json!({"title": self.title, "paragraphs": self.paras, "events": self.events}))
        }
    }
}

/// Build the life story. `events` are this resident's recorded events (from the database),
/// oldest first.
pub fn life_story(w: &World, cid: CitizenId, events: &[Event]) -> Value {
    let c = &w.citizens[cid as usize];
    let first = &c.first_name;
    let today = w.day();
    let of = |k: EventKind| events.iter().filter(move |e| e.kind == k);
    let mut chapters: Vec<Chapter> = Vec::new();

    // Beginnings
    let mut ch = Chapter::new("Beginnings");
    if let Some(b) = c.born_day {
        let parents: Vec<String> = c.parents.iter().map(|&p| w.citizens[p as usize].name()).collect();
        ch.paras.push(format!(
            "{} was born in {} on {}{}.",
            c.name(),
            w.town,
            day_label(b),
            if parents.is_empty() { String::new() } else { format!(", the child of {}", parents.join(" and ")) }
        ));
        ch.events.extend(of(EventKind::Birth).filter(|e| e.actors.first() == Some(&cid)).map(|e| e.id));
    } else if c.arrived_day > 0 {
        ch.paras.push(format!(
            "{} arrived in {} on {}, at the age of about {}.",
            c.name(),
            w.town,
            day_label(c.arrived_day),
            c.age.saturating_sub((today.saturating_sub(c.arrived_day) / DAYS_PER_YEAR) as u32)
        ));
        ch.events.extend(of(EventKind::Arrival).map(|e| e.id));
    } else {
        ch.paras.push(format!("{} was one of the people living in {} when the town's records began.", c.name(), w.town));
    }
    ch.paras.push(format!(
        "People who know {first} describe them as {}. What matters most to them is {}.",
        describe(&c.personality),
        c.values.top().0
    ));
    if c.education.school_days > 0 || c.education.graduated_day.is_some() {
        let mut s = format!("{first} spent {} days at school", c.education.school_days);
        if let Some(g) = c.education.graduated_day {
            s.push_str(&format!(" and came of age on {}", day_label(g)));
        }
        s.push('.');
        ch.paras.push(s);
        ch.events.extend(of(EventKind::Graduation).map(|e| e.id));
    }
    chapters.push(ch);

    // Work
    let mut ch = Chapter::new("Working life");
    if !c.job_history.is_empty() {
        let mut parts = Vec::new();
        for j in &c.job_history {
            let span = match j.to_day {
                Some(t) => format!("from {} for {}", day_label(j.from_day), years(t.saturating_sub(j.from_day))),
                None => format!("since {}", day_label(j.from_day)),
            };
            let end = if j.to_day.is_some() && !j.ended.is_empty() { format!(" ({})", j.ended) } else { String::new() };
            parts.push(format!("{} at {} {span}{end}", j.title, j.name));
        }
        ch.paras.push(format!("{first}'s working life: {}.", parts.join("; ")));
    }
    let promos: Vec<&Event> = of(EventKind::Promotion).collect();
    if !promos.is_empty() {
        ch.paras.push(format!("They were promoted {} time{}.", promos.len(), if promos.len() == 1 { "" } else { "s" }));
        ch.events.extend(promos.iter().map(|e| e.id));
    }
    for e in events.iter().filter(|e| {
        matches!(
            e.kind,
            EventKind::BusinessOpened
                | EventKind::BusinessClosed
                | EventKind::Fired
                | EventKind::Layoff
                | EventKind::Quit
                | EventKind::CareerChange
                | EventKind::Retired
        )
    }) {
        ch.paras.push(format!("{}: {}", day_label(e.tick / TICKS_PER_DAY), e.text));
        ch.events.push(e.id);
    }
    chapters.push(ch);

    // Love and family
    let mut ch = Chapter::new("Love and family");
    for e in events.iter().filter(|e| {
        matches!(
            e.kind,
            EventKind::Romance
                | EventKind::MovedIn
                | EventKind::Breakup
                | EventKind::Birth
                | EventKind::Death
                | EventKind::Inheritance
                | EventKind::MovedOut
        )
    }) {
        if e.kind == EventKind::Birth && e.actors.first() == Some(&cid) {
            continue;
        }
        ch.paras.push(format!("{}: {}", day_label(e.tick / TICKS_PER_DAY), e.text));
        ch.events.push(e.id);
    }
    if !c.children.is_empty() {
        let kids: Vec<String> = c.children.iter().map(|&k| w.citizens[k as usize].first_name.clone()).collect();
        ch.paras.push(format!("{first} has {} child{}: {}.", kids.len(), if kids.len() == 1 { "" } else { "ren" }, kids.join(", ")));
    }
    if let Some(p) = c.partner() {
        ch.paras.push(format!("Today they share their life with {}.", w.citizens[p as usize].name()));
    }
    chapters.push(ch);

    // Friends and rivals
    let mut ch = Chapter::new("Friends and rivals");
    let mut friends: Vec<(&CitizenId, &Relation)> = c.relations.iter().filter(|(_, r)| r.is_friend() && r.bond == Bond::None).collect();
    friends.sort_by(|a, b| b.1.affinity.partial_cmp(&a.1.affinity).unwrap_or(std::cmp::Ordering::Equal).then(a.0.cmp(b.0)));
    if !friends.is_empty() {
        let names: Vec<String> = friends.iter().take(4).map(|(o, _)| w.citizens[**o as usize].name()).collect();
        ch.paras.push(format!("Their closest friends are {}.", names.join(", ")));
    }
    let rivals: Vec<String> = c.relations.iter().filter(|(_, r)| r.is_rival()).map(|(&o, _)| w.citizens[o as usize].name()).collect();
    if !rivals.is_empty() {
        ch.paras.push(format!("They have never got on with {}.", rivals.join(", ")));
    }
    // A falling-out is recorded once from each side, often a day apart: tell it once.
    let mut last_rivalry: std::collections::BTreeMap<(CitizenId, CitizenId), u64> = std::collections::BTreeMap::new();
    let mut last_peace: std::collections::BTreeMap<(CitizenId, CitizenId), u64> = std::collections::BTreeMap::new();
    for e in events.iter().filter(|e| matches!(e.kind, EventKind::Rivalry | EventKind::Reconciled | EventKind::ClubFounded)) {
        let day = e.tick / TICKS_PER_DAY;
        if e.kind == EventKind::Rivalry {
            if let (Some(&a), Some(&b)) = (e.actors.first(), e.actors.get(1)) {
                let pair = (a.min(b), a.max(b));
                if last_rivalry.get(&pair).is_some_and(|&d| day.saturating_sub(d) <= 14) {
                    ch.events.push(e.id);
                    continue;
                }
                last_rivalry.insert(pair, day);
            }
        }
        if e.kind == EventKind::Reconciled {
            if let (Some(&a), Some(&b)) = (e.actors.first(), e.actors.get(1)) {
                let pair = (a.min(b), a.max(b));
                // Both may reach out on the same day; one reconciliation per falling-out.
                if last_rivalry.remove(&pair).is_none() && last_peace.get(&pair).is_some_and(|&d| day.saturating_sub(d) <= 14) {
                    ch.events.push(e.id);
                    continue;
                }
                last_peace.insert(pair, day);
            }
        }
        ch.paras.push(format!("{}: {}", day_label(day), e.text));
        ch.events.push(e.id);
    }
    // Missed meetings and favours repeat, so they are summed up per person rather than listed.
    let mut tallies: std::collections::BTreeMap<(u8, CitizenId), (u32, u64, u64)> = std::collections::BTreeMap::new();
    for e in events.iter().filter(|e| matches!(e.kind, EventKind::StoodUp | EventKind::Helped)) {
        let (Some(&a), Some(&b)) = (e.actors.first(), e.actors.get(1)) else { continue };
        let (role, other) = match (e.kind, a == cid) {
            (EventKind::StoodUp, true) => (0, b),  // someone failed to turn up for them
            (EventKind::StoodUp, false) => (1, a), // they failed to turn up
            (_, true) => (2, b),                   // they helped someone
            (_, false) => (3, a),                  // someone helped them
        };
        let day = e.tick / TICKS_PER_DAY;
        let t = tallies.entry((role, other)).or_insert((0, day, day));
        t.0 += 1;
        t.2 = day;
        ch.events.push(e.id);
    }
    for ((role, other), (n, first_day, last_day)) in tallies {
        let o = w.citizens[other as usize].name();
        let times = if n == 1 { "once".to_string() } else { format!("{n} times") };
        let when = if n == 1 {
            format!(", on {}", day_label(first_day))
        } else {
            format!(", between {} and {}", day_label(first_day), day_label(last_day))
        };
        ch.paras.push(match role {
            0 => format!("{o} failed to turn up to meet {first} {times}{when}."),
            1 => format!("{first} failed to turn up to meet {o} {times}{when}."),
            2 => format!("{first} helped {o} {times}{when}."),
            _ => format!("{o} helped {first} {times}{when}."),
        });
    }
    let clubs: Vec<String> = c.clubs.iter().filter_map(|&k| w.clubs.get(k as usize)).map(|k| k.name.clone()).collect();
    if !clubs.is_empty() {
        ch.paras.push(format!("They belong to the {}.", clubs.join(" and the ")));
    }
    chapters.push(ch);

    // Homes
    let mut ch = Chapter::new("Homes");
    if !c.home_history.is_empty() {
        let homes: Vec<String> = c
            .home_history
            .iter()
            .map(|h| match h.to_day {
                Some(t) => format!("{} ({})", h.name, years(t.saturating_sub(h.from_day))),
                None => format!("{} (since {})", h.name, day_label(h.from_day)),
            })
            .collect();
        ch.paras.push(format!("{first} has lived at {}.", homes.join(", then ")));
    }
    for e in events.iter().filter(|e| matches!(e.kind, EventKind::HomePurchase | EventKind::Evicted | EventKind::Relocated)) {
        ch.paras.push(format!("{}: {}", day_label(e.tick / TICKS_PER_DAY), e.text));
        ch.events.push(e.id);
    }
    chapters.push(ch);

    // Hopes
    let mut ch = Chapter::new("Hopes and setbacks");
    for a in &c.ambitions {
        let line = match a.status {
            AmbitionStatus::Active => format!(
                "Since {}, {first} has been trying to {} ({}, {:.0}% of the way).",
                day_label(a.started_day),
                a.kind.label().to_lowercase(),
                a.reason.to_lowercase(),
                a.progress * 100.0
            ),
            AmbitionStatus::Achieved => format!("They set out to {} and did it: {}", a.kind.label().to_lowercase(), a.outcome),
            AmbitionStatus::Failed => format!("They hoped to {}, but {}", a.kind.label().to_lowercase(), a.outcome),
            AmbitionStatus::Abandoned => format!("They once meant to {}, but let it go: {}", a.kind.label().to_lowercase(), a.outcome),
        };
        ch.paras.push(sentence(line));
    }
    if c.peak_money > 0 {
        ch.paras.push(format!(
            "At their most comfortable they had {} saved; today they have {}.",
            fmt_money(c.peak_money),
            fmt_money(c.money)
        ));
    }
    chapters.push(ch);

    // Now
    let mut ch = Chapter::new(if c.status == LifeStatus::Deceased { "The end of the story" } else { "Today" });
    match c.status {
        LifeStatus::Deceased => {
            if let Some(d) = c.died_day {
                ch.paras.push(format!("{} died on {}, aged {}.", c.name(), day_label(d), c.age));
            }
            ch.events.extend(of(EventKind::Death).filter(|e| e.actors.first() == Some(&cid)).map(|e| e.id));
        }
        LifeStatus::Departed => ch.paras.push(format!("{} has left {}.", c.name(), w.town)),
        LifeStatus::Active => {
            let stage = crate::lifecycle::stage_label(c.age).to_lowercase();
            let article = if stage.starts_with(['a', 'e', 'i', 'o', 'u']) { "an" } else { "a" };
            ch.paras.push(format!("{} is {article} {stage}, {} years old. Occupation: {}.", c.name(), c.age, c.occupation(&w.businesses)));
            if let Some(m) = crate::memory::recall(c, None, None, w.tick, 1).first() {
                ch.paras.push(format!("Lately, what weighs on their mind: {}", sentence(lower_first(&m.summary))));
            }
        }
    }
    chapters.push(ch);

    let timeline: Vec<Value> = events.iter().filter(|e| e.importance >= 30).map(crate::views::event_value).collect();
    json!({
        "id": cid, "name": c.name(), "status": format!("{:?}", c.status), "age": c.age,
        "chapters": chapters.into_iter().filter_map(|c| c.json()).collect::<Vec<_>>(),
        "timeline": timeline,
    })
}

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
    for e in events.iter().filter(|e| {
        matches!(e.kind, EventKind::Rivalry | EventKind::Reconciled | EventKind::ClubFounded | EventKind::Helped | EventKind::StoodUp)
    }) {
        ch.paras.push(format!("{}: {}", day_label(e.tick / TICKS_PER_DAY), e.text));
        ch.events.push(e.id);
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
        ch.paras.push(line);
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
            ch.paras.push(format!(
                "{} is {}, {} years old, {}.",
                c.name(),
                crate::lifecycle::stage_label(c.age).to_lowercase(),
                c.age,
                c.occupation(&w.businesses).to_lowercase()
            ));
            if let Some(m) = crate::memory::recall(c, None, None, w.tick, 1).first() {
                ch.paras.push(format!("Lately, what weighs on their mind is: {}.", m.summary.to_lowercase()));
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

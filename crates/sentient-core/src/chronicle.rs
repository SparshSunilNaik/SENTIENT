//! "The Sentinel": a procedural newspaper written only from recorded events.
//!
//! Every article lists the ids of the events it was written from. Templates add
//! variety but never introduce facts that are not present in the world state.

use crate::economy::fmt_money;
use crate::model::*;
use crate::rng::hash3;
use crate::time::{Clock, TICKS_PER_DAY};
use crate::world::{World, EDITION_LIMIT};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Article {
    pub category: String,
    pub headline: String,
    pub body: String,
    pub event_ids: Vec<EventId>,
    pub importance: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Edition {
    pub day: u64,
    pub date: String,
    pub number: u64,
    pub lead: Article,
    pub articles: Vec<Article>,
    pub briefs: Vec<Article>,
    pub weather: String,
    pub notes: Vec<String>,
}

pub fn street_of(b: &Building) -> String {
    b.street.clone()
}

fn pick<'a>(id: EventId, salt: u64, opts: &[&'a str]) -> &'a str {
    opts[(hash3(id, salt, 0x5E47) % opts.len() as u64) as usize]
}

pub fn describe(p: &Personality) -> String {
    let traits = [
        (p.openness, "curious", "traditional"),
        (p.conscientiousness, "dependable", "easygoing"),
        (p.extraversion, "outgoing", "reserved"),
        (p.agreeableness, "warm-hearted", "prickly"),
        (p.stability, "level-headed", "anxious"),
        (p.risk, "daring", "cautious"),
        (p.ambition, "ambitious", "content"),
        (p.sociability, "sociable", "private"),
    ];
    let mut v: Vec<(f32, &str)> = traits.iter().map(|(x, hi, lo)| ((x - 0.5).abs(), if *x >= 0.5 { *hi } else { *lo })).collect();
    v.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal));
    format!("{} and {}", v[0].1, v[1].1)
}

fn name(w: &World, c: CitizenId) -> String {
    w.citizens.get(c as usize).map(|c| c.name()).unwrap_or_else(|| "a resident".into())
}

fn article_for(w: &World, e: &Event) -> Article {
    let a0 = e.actors.first().copied();
    let a1 = e.actors.get(1).copied();
    let place = e.building.map(|b| w.buildings[b as usize].name.clone()).unwrap_or_default();
    let biz = e.business.map(|b| w.businesses[b as usize].name.clone()).unwrap_or_default();
    let (category, headline, extra): (&str, String, String) = match e.kind {
        EventKind::BusinessOpened => {
            let owner = a0.map(|c| &w.citizens[c as usize]);
            let kind = e.business.map(|b| w.businesses[b as usize].kind.label().to_lowercase()).unwrap_or_default();
            let same = e
                .business
                .map(|b| {
                    let k = w.businesses[b as usize].kind;
                    w.businesses.iter().filter(|x| x.kind == k && x.status == BizStatus::Open).count()
                })
                .unwrap_or(0);
            let h = match pick(e.id, 1, &["a", "b", "c"]) {
                "a" => format!("Doors Open at {biz}"),
                "b" => format!("{} Bets Savings on {biz}", owner.map(|o| o.first_name.clone()).unwrap_or_default()),
                _ => format!("New {} Arrives on {}", kind, e.building.map(|b| street_of(&w.buildings[b as usize])).unwrap_or_default()),
            };
            let extra = owner
                .map(|o| {
                    format!(
                        " The founder, {}, {}, is known around town as {}. The town now has {} {}{} open.",
                        o.name(),
                        o.age,
                        describe(&o.personality),
                        same,
                        kind,
                        if same == 1 { "" } else { "s" }
                    )
                })
                .unwrap_or_default();
            ("Business", h, extra)
        }
        EventKind::BusinessClosed => {
            let h = match pick(e.id, 2, &["a", "b", "c"]) {
                "a" => format!("{biz} Closes Its Doors"),
                "b" => format!("End of an Era for {biz}"),
                _ => format!("Shutters Down at {biz}"),
            };
            let extra = e.amount.map(|m| format!(" Records show {} left in the till at closing.", fmt_money(m))).unwrap_or_default();
            ("Business", h, extra)
        }
        EventKind::Hired => ("Work", format!("{} Joins {biz}", name(w, a0.unwrap_or(0))), String::new()),
        EventKind::Quit => ("Work", format!("{} Walks Away from {biz}", name(w, a0.unwrap_or(0))), String::new()),
        EventKind::Fired => ("Work", format!("Dismissal at {biz}"), String::new()),
        EventKind::Layoff => ("Work", format!("Cutbacks at {biz}"), String::new()),
        EventKind::WagesUnpaid => ("Work", format!("Payday Woes at {biz}"), String::new()),
        EventKind::Retired => ("People", format!("{} Hangs Up the Apron", name(w, a0.unwrap_or(0))), String::new()),
        EventKind::Romance => {
            let h = match pick(e.id, 3, &["a", "b"]) {
                "a" => format!("Love Blooms at {place}"),
                _ => format!("{} and {}: It's Official", first(w, a0), first(w, a1)),
            };
            ("Society", h, String::new())
        }
        EventKind::Breakup => ("Society", format!("{} and {} Part Ways", first(w, a0), first(w, a1)), String::new()),
        EventKind::MovedIn => ("Society", format!("{} and {} Share a Roof", first(w, a0), first(w, a1)), String::new()),
        EventKind::Rivalry => {
            let args = a0.zip(a1).and_then(|(x, y)| w.citizens[x as usize].relations.get(&y)).map(|r| r.arguments).unwrap_or(0);
            (
                "Society",
                format!("Feud Brewing Between {} and {}", first(w, a0), first(w, a1)),
                if args > 0 { format!(" Neighbours have now witnessed {args} recorded arguments between the two.") } else { String::new() },
            )
        }
        EventKind::Argument => ("Society", format!("Raised Voices at {place}"), String::new()),
        EventKind::Friendship => ("Society", format!("New Friends: {} and {}", first(w, a0), first(w, a1)), String::new()),
        EventKind::StoodUp => ("Society", format!("Left Waiting at {place}"), String::new()),
        EventKind::Helped => ("Society", "A Helping Hand".to_string(), String::new()),
        EventKind::Evicted => (
            "Housing",
            format!("Eviction on {}", e.building.map(|b| street_of(&w.buildings[b as usize])).unwrap_or_default()),
            String::new(),
        ),
        EventKind::Relocated => ("Housing", "Moving Day".to_string(), String::new()),
        EventKind::Arrival => {
            ("People", pick(e.id, 4, &["Welcome to Town", "New Faces in Town", "Newcomers Settle In"]).to_string(), String::new())
        }
        EventKind::Departure => ("People", format!("Farewell to {}", name(w, a0.unwrap_or(0))), String::new()),
        EventKind::Gathering => ("Community", format!("Crowds Gather at {place}"), String::new()),
        EventKind::Weather => ("Weather", pick(e.id, 5, &["Skies Turn", "Weather Watch", "Under the Clouds"]).to_string(), String::new()),
        EventKind::Milestone => {
            ("Milestones", pick(e.id, 6, &["A Town Milestone", "Marking the Moment", "By the Numbers"]).to_string(), String::new())
        }
        EventKind::Intervention => {
            ("Town Notice", "Official Notice".to_string(), " (This change was made by the observer, not by residents.)".to_string())
        }
        EventKind::Birthday => ("People", format!("Happy Birthday, {}", first(w, a0)), String::new()),
        EventKind::WorldFounded => ("Milestones", format!("{} Is Founded", w.town), String::new()),
        _ => ("Around Town", e.kind.label().to_string(), String::new()),
    };
    Article { category: category.into(), headline, body: format!("{}{}", e.text, extra), event_ids: vec![e.id], importance: e.importance }
}

fn first(w: &World, c: Option<CitizenId>) -> String {
    c.map(|c| w.citizens[c as usize].first_name.clone()).unwrap_or_default()
}

/// Build the edition for `day` from events recorded during that day.
pub fn build_edition(w: &World, day: u64) -> Edition {
    let start = day * TICKS_PER_DAY;
    let end = start + TICKS_PER_DAY;
    let mut events: Vec<&Event> = w.recent_events.iter().filter(|e| e.tick >= start && e.tick < end).collect();
    events.sort_by(|a, b| b.importance.cmp(&a.importance).then(a.id.cmp(&b.id)));
    let major: Vec<&Event> = events.iter().copied().filter(|e| e.importance >= 34).take(8).collect();
    let minor: Vec<&Event> =
        events.iter().copied().filter(|e| e.importance >= 20 && e.importance < 34 && e.kind != EventKind::Intervention).take(10).collect();
    let clock = Clock::at(start + 12 * 60);
    let stats = w.stats.iter().rev().find(|s| s.day < day).cloned();
    let mut articles: Vec<Article> = major.iter().map(|e| article_for(w, e)).collect();
    // Group job moves into a single workforce column when there are several.
    let work: Vec<Article> = articles.iter().filter(|a| a.category == "Work" && a.importance < 50).cloned().collect();
    if work.len() >= 3 {
        articles.retain(|a| !(a.category == "Work" && a.importance < 50));
        articles.push(Article {
            category: "Work".into(),
            headline: format!("{} Job Moves Around Town", work.len()),
            body: work.iter().map(|a| a.body.clone()).collect::<Vec<_>>().join(" "),
            event_ids: work.iter().flat_map(|a| a.event_ids.clone()).collect(),
            importance: work.iter().map(|a| a.importance).max().unwrap_or(40),
        });
        articles.sort_by_key(|a| std::cmp::Reverse(a.importance));
    }
    let lead = if !articles.is_empty() {
        articles.remove(0)
    } else {
        // A quiet day: report recorded statistics and the day's small moments, nothing invented.
        let interactions = w.stats.iter().find(|s| s.day == day).map(|s| s.interactions).unwrap_or(w.interactions_today);
        let pop = w.population();
        Article {
            category: "Around Town".into(),
            headline: format!("A Quiet {} in {}", clock.weekday_name(), w.town),
            body: format!(
                "No major news was recorded. {pop} residents went about their routines and {interactions} conversations took place across town.{}",
                if minor.is_empty() { String::new() } else { format!(" Among the smaller moments: {}", minor[0].text) }
            ),
            event_ids: minor.first().map(|e| vec![e.id]).unwrap_or_default(),
            importance: 10,
        }
    };
    // Group repetitive small items (new friendships) into a single brief.
    let mut briefs: Vec<Article> = Vec::new();
    let friendships: Vec<&&Event> = minor.iter().filter(|e| e.kind == EventKind::Friendship).collect();
    if friendships.len() >= 3 {
        let pairs: Vec<String> = friendships
            .iter()
            .map(|e| format!("{} and {}", first(w, e.actors.first().copied()), first(w, e.actors.get(1).copied())))
            .collect();
        briefs.push(Article {
            category: "Society".into(),
            headline: "New friendships".into(),
            body: format!("{} new friendships formed: {}.", pairs.len(), pairs.join("; ")),
            event_ids: friendships.iter().map(|e| e.id).collect(),
            importance: 26,
        });
        briefs.extend(minor.iter().filter(|e| e.kind != EventKind::Friendship).map(|e| article_for(w, e)));
    } else {
        briefs.extend(minor.iter().map(|e| article_for(w, e)));
    }
    let mut notes = Vec::new();
    if let Some(s) = &stats {
        let rate = if s.population > 0 { s.employed as f32 * 100.0 / (s.population - s.retired).max(1) as f32 } else { 0.0 };
        notes.push(format!("Population {} in {} households", s.population, s.households));
        notes.push(format!("{:.0}% employment, {} unemployed, {} retired", rate, s.unemployed, s.retired));
        notes.push(format!("Average wage {}/hr, average rent {}/day", fmt_money(s.avg_wage), fmt_money(s.avg_rent)));
        notes.push(format!("A meal out costs {} on average; groceries {} a meal", fmt_money(s.meal_price), fmt_money(s.grocery_price)));
        notes.push(format!("{} open businesses, {} vacant homes", s.businesses_open, s.vacancies));
    }
    Edition {
        day,
        date: clock.date_label(),
        number: day + 1,
        lead,
        articles,
        briefs,
        weather: format!("{}, {:.0}°C", w.weather.kind.label(), w.weather.temperature),
        notes,
    }
}

pub fn publish_edition(w: &mut World, day: u64) {
    let ed = build_edition(w, day);
    w.chronicle.push_back(ed);
    while w.chronicle.len() > EDITION_LIMIT {
        w.chronicle.pop_front();
    }
}

/// A grounded, readable life story assembled from state and recorded events.
pub fn biography(w: &World, cid: CitizenId) -> Vec<String> {
    let c = &w.citizens[cid as usize];
    let mut paras = Vec::new();
    let home = w.households[c.household as usize].home.map(|h| w.buildings[h as usize].name.clone());
    let status = if c.active() { "" } else { " (no longer lives in town)" };
    paras.push(format!(
        "{} is {}, {} years old and {}{}. Friends would describe them as {}.",
        c.name(),
        c.occupation(&w.businesses).to_lowercase(),
        c.age,
        home.map(|h| format!("lives at {h}")).unwrap_or_else(|| "has no fixed address".into()),
        status,
        describe(&c.personality)
    ));
    if c.arrived_day > 0 {
        paras.push(format!("They moved to {} on day {}.", w.town, c.arrived_day + 1));
    } else {
        paras.push(format!("They have lived in {} since its founding.", w.town));
    }
    let mut life: Vec<String> = Vec::new();
    for id in c.timeline.iter() {
        if let Some(e) = w.event(*id) {
            if e.importance >= 30 && e.kind != EventKind::Birthday {
                life.push(format!("Day {}: {}", e.tick / TICKS_PER_DAY + 1, e.text));
            }
        }
    }
    if !life.is_empty() {
        let n = life.len();
        let shown: Vec<String> = life.into_iter().skip(n.saturating_sub(12)).collect();
        paras.push(shown.join(" "));
    }
    let mut friends: Vec<(&CitizenId, &Relation)> = c.relations.iter().filter(|(_, r)| r.is_friend() && r.bond == Bond::None).collect();
    friends.sort_by(|a, b| b.1.affinity.partial_cmp(&a.1.affinity).unwrap_or(std::cmp::Ordering::Equal));
    let rivals: Vec<String> = c.relations.iter().filter(|(_, r)| r.is_rival()).map(|(&o, _)| w.citizens[o as usize].name()).collect();
    let mut social = String::new();
    if let Some(p) = c.partner() {
        social.push_str(&format!("They are in a relationship with {}. ", w.citizens[p as usize].name()));
    }
    if !friends.is_empty() {
        let names: Vec<String> = friends.iter().take(3).map(|(&o, _)| w.citizens[o as usize].name()).collect();
        social.push_str(&format!("Their closest friends are {}. ", names.join(", ")));
    }
    if !rivals.is_empty() {
        social.push_str(&format!("They do not get along with {}. ", rivals.join(", ")));
    }
    if !social.is_empty() {
        paras.push(social.trim().to_string());
    }
    if !c.goals.is_empty() {
        let g: Vec<String> = c.goals.iter().map(|g| g.kind.label().to_lowercase()).collect();
        paras.push(format!("Right now they hope to {}.", g.join(", ")));
    }
    paras
}

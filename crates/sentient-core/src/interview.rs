//! "Ask a resident": answers built only from recorded state. Works fully offline.
//! The same fact list grounds the optional language-model prompt.

use crate::chronicle::describe;
use crate::economy::fmt_money;
use crate::memory::recall;
use crate::model::*;
use crate::world::World;

/// Plain-language facts about a resident, all read from the simulation.
pub fn facts(w: &World, cid: CitizenId) -> Vec<String> {
    let c = &w.citizens[cid as usize];
    let mut f = vec![
        format!("Name: {}, age {}.", c.name(), c.age),
        format!("Personality: {}.", describe(&c.personality)),
        format!("Occupation: {}.", c.occupation(&w.businesses)),
        format!("Right now: {}.", crate::agents::label_for(c).to_lowercase()),
        format!("Savings: {}.", fmt_money(c.money)),
        format!("Mood {:.2} (−1 miserable to +1 happy), stress {:.2} (0 to 1).", c.mood, c.stress),
    ];
    if let Some(h) = w.households[c.household as usize].home {
        f.push(format!("Lives at {}.", w.buildings[h as usize].name));
    }
    if let Some(p) = c.partner() {
        f.push(format!("Partner: {}.", w.citizens[p as usize].name()));
    }
    let mut rels: Vec<(&CitizenId, &Relation)> =
        c.relations.iter().filter(|(_, r)| r.label() != "Stranger" && r.label() != "Acquaintance").collect();
    rels.sort_by(|a, b| b.1.affinity.abs().partial_cmp(&a.1.affinity.abs()).unwrap_or(std::cmp::Ordering::Equal).then(a.0.cmp(b.0)));
    for (o, r) in rels.iter().take(5) {
        f.push(format!("{} is their {}.", w.citizens[**o as usize].name(), r.label().to_lowercase()));
    }
    for g in &c.goals {
        f.push(format!("Goal: {}.", g.kind.label().to_lowercase()));
    }
    for m in recall(c, None, None, w.tick, 5) {
        f.push(format!("Memory (day {}): {}.", m.tick / crate::time::TICKS_PER_DAY + 1, m.summary));
    }
    f
}

/// The prompt for an optional local model: facts only, no invention.
pub fn prompt(w: &World, cid: CitizenId, question: &str) -> String {
    let c = &w.citizens[cid as usize];
    format!(
        "You are voicing {name}, a resident of the small simulated town of {town}. Answer the visitor's question in the first person, \
         in two or three warm, plain sentences. Use ONLY the facts below. Do not invent people, places or events that are not listed. \
         If the facts don't cover something, say you'd rather not say.\n\nFacts:\n- {facts}\n\nVisitor: {q}\n{first}:",
        name = c.name(),
        town = w.town,
        facts = facts(w, cid).join("\n- "),
        q = question.trim(),
        first = c.first_name
    )
}

/// A template answer written from state. Deterministic and grounded.
pub fn offline_answer(w: &World, cid: CitizenId, question: &str) -> String {
    let c = &w.citizens[cid as usize];
    let q = question.to_lowercase();
    let top = recall(c, None, None, w.tick, 3);
    let mood = if c.mood > 0.45 {
        "pretty good, honestly"
    } else if c.mood > 0.1 {
        "all right, getting by"
    } else if c.mood > -0.25 {
        "a bit low lately"
    } else {
        "not great, if I'm honest"
    };
    let job = || -> String {
        match &c.job {
            Some(j) => {
                let b = &w.businesses[j.business as usize];
                let feel = if c.job_satisfaction > 0.65 {
                    "I like it there"
                } else if c.job_satisfaction < 0.35 {
                    "it's wearing me down"
                } else {
                    "it pays the rent"
                };
                format!("I work as {} at {}, {}/hr. {feel}.", j.title.to_lowercase(), b.name, fmt_money(j.wage))
            }
            None if c.retired => "I'm retired now, and I don't miss the early starts.".into(),
            None => format!("I'm out of work at the moment, {} days now. I keep checking the board at Town Hall.", c.days_unemployed),
        }
    };
    let people = || -> String {
        let mut parts = Vec::new();
        if let Some(p) = c.partner() {
            parts.push(format!("I'm with {}", w.citizens[p as usize].first_name));
        }
        let mut friends: Vec<(&CitizenId, &Relation)> = c.relations.iter().filter(|(_, r)| r.is_friend() && r.bond == Bond::None).collect();
        friends.sort_by(|a, b| b.1.affinity.partial_cmp(&a.1.affinity).unwrap_or(std::cmp::Ordering::Equal).then(a.0.cmp(b.0)));
        if !friends.is_empty() {
            let names: Vec<String> = friends.iter().take(3).map(|(o, _)| w.citizens[**o as usize].first_name.clone()).collect();
            parts.push(format!("my closest friends are {}", names.join(" and ")));
        }
        if let Some((o, _)) = c.relations.iter().find(|(_, r)| r.is_rival()) {
            parts.push(format!("and {} and I don't get along", w.citizens[*o as usize].first_name));
        }
        if parts.is_empty() {
            "I'm still getting to know people here.".into()
        } else {
            let mut s = parts.join(", ");
            s.push('.');
            let mut ch = s.chars();
            ch.next().map(|f| f.to_uppercase().collect::<String>() + ch.as_str()).unwrap_or(s)
        }
    };
    let memory = || -> String {
        top.first().map(|m| format!("What's on my mind? {}.", m.summary)).unwrap_or_else(|| "Nothing much has happened to me yet.".into())
    };
    if q.contains("work") || q.contains("job") || q.contains("career") {
        job()
    } else if q.contains("friend") || q.contains("love") || q.contains("partner") || q.contains("people") || q.contains("family") {
        people()
    } else if q.contains("money") || q.contains("rent") || q.contains("afford") || q.contains("save") {
        let stress = if c.stress > 0.55 { "Money's tight and it keeps me up at night." } else { "I'm managing." };
        format!("I have about {} put aside. {stress}", fmt_money(c.money))
    } else if q.contains("remember") || q.contains("memory") || q.contains("happened") || q.contains("mind") {
        memory()
    } else if q.contains("want") || q.contains("goal") || q.contains("dream") || q.contains("future") {
        match c.goals.first() {
            Some(g) => format!("Right now I mostly want to {}.", g.kind.label().to_lowercase()),
            None => "I'm content with how things are, for now.".into(),
        }
    } else {
        format!("I'm {mood}. {} {}", job(), memory())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_world, WorldConfig};

    #[test]
    fn answers_are_grounded_in_state() {
        let mut w = new_world(3, WorldConfig { population: 40, ..Default::default() });
        w.run_days(3);
        let c = w.active_citizens().find(|c| c.job.is_some()).unwrap();
        let id = c.id;
        let biz = w.businesses[c.job.as_ref().unwrap().business as usize].name.clone();
        assert!(offline_answer(&w, id, "Tell me about your work").contains(&biz));
        let p = prompt(&w, id, "How are you?");
        assert!(p.contains(&w.citizens[id as usize].name()));
        assert!(p.contains("Use ONLY the facts"));
    }
}

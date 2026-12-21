//! Bounded episodic memory with salience-based retention and retrieval.

use crate::model::*;
use crate::world::{World, MEMORY_LIMIT};

pub fn mem(
    kind: MemoryKind,
    participants: Vec<CitizenId>,
    location: Option<BuildingId>,
    valence: f32,
    salience: f32,
    summary: String,
) -> Memory {
    Memory {
        tick: 0,
        kind,
        participants,
        location,
        valence: valence.clamp(-1.0, 1.0),
        salience: salience.clamp(0.0, 1.0),
        summary,
        event: None,
        recalls: 0,
    }
}

/// Store a memory, evicting the weakest one when the citizen's memory is full.
pub fn add_memory(w: &mut World, cid: CitizenId, mut m: Memory) {
    let now = w.tick;
    m.tick = now;
    let c = &mut w.citizens[cid as usize];
    if !c.active() {
        return;
    }
    // Merge near-duplicates (same kind & participants within a day) instead of piling them up.
    // Recurring interactions with the same person (arguments, talks, meetups) fold into one memory
    // that grows more salient, instead of crowding out everything else.
    let recurring = matches!(
        m.kind,
        MemoryKind::Argument
            | MemoryKind::DeepTalk
            | MemoryKind::MeetupKept
            | MemoryKind::StoodUp
            | MemoryKind::Gossip
            | MemoryKind::GoodMeal
            | MemoryKind::BadService
            | MemoryKind::Gathering
    );
    let window = if recurring { 14 * crate::time::TICKS_PER_DAY } else { crate::time::TICKS_PER_DAY };
    if let Some(existing) = c.memories.iter_mut().rev().find(|e| {
        e.kind == m.kind
            && e.participants == m.participants
            && (recurring || e.location == m.location)
            && now.saturating_sub(e.tick) < window
    }) {
        existing.salience = (existing.salience + m.salience * 0.25).min(1.0);
        existing.valence = ((existing.valence * 2.0 + m.valence) / 3.0).clamp(-1.0, 1.0);
        existing.tick = now;
        existing.summary = m.summary;
        existing.location = m.location;
        if m.event.is_some() {
            existing.event = m.event;
        }
        return;
    }
    c.memories.push(m);
    if c.memories.len() > MEMORY_LIMIT {
        let (idx, _) = c
            .memories
            .iter()
            .enumerate()
            .map(|(i, m)| (i, m.strength(now)))
            .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal).then(a.0.cmp(&b.0)))
            .unwrap();
        c.memories.remove(idx);
    }
}

/// Weighted emotional association a citizen has with a place.
pub fn place_valence(c: &Citizen, building: BuildingId, now: u64) -> f32 {
    c.memories.iter().filter(|m| m.location == Some(building)).map(|m| m.valence * m.strength(now)).sum::<f32>().clamp(-1.5, 1.5)
}

/// Weighted emotional association a citizen has with another person.
pub fn person_valence(c: &Citizen, other: CitizenId, now: u64) -> f32 {
    c.memories.iter().filter(|m| m.participants.contains(&other)).map(|m| m.valence * m.strength(now)).sum::<f32>().clamp(-1.5, 1.5)
}

/// Retrieve the most relevant memories for a query (participant and/or place).
pub fn recall(c: &Citizen, person: Option<CitizenId>, place: Option<BuildingId>, now: u64, k: usize) -> Vec<&Memory> {
    let mut scored: Vec<(f32, usize)> = c
        .memories
        .iter()
        .enumerate()
        .map(|(i, m)| {
            let mut rel = 0.2;
            if let Some(p) = person {
                if m.participants.contains(&p) {
                    rel += 1.0;
                }
            }
            if let Some(pl) = place {
                if m.location == Some(pl) {
                    rel += 0.6;
                }
            }
            (m.strength(now) * rel * (0.5 + m.valence.abs()), i)
        })
        .collect();
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then(a.1.cmp(&b.1)));
    scored.into_iter().take(k).map(|(_, i)| &c.memories[i]).collect()
}

/// Mark memories about a person/place as recalled (strengthening them).
pub fn reinforce(w: &mut World, cid: CitizenId, person: Option<CitizenId>, place: Option<BuildingId>) {
    let c = &mut w.citizens[cid as usize];
    for m in c.memories.iter_mut() {
        let hit = person.map(|p| m.participants.contains(&p)).unwrap_or(false) || place.map(|p| m.location == Some(p)).unwrap_or(false);
        if hit && m.salience > 0.3 {
            m.recalls = m.recalls.saturating_add(1);
        }
    }
}

/// Mood contribution from recent memories (-1..1).
pub fn memory_mood(c: &Citizen, now: u64) -> f32 {
    let s: f32 = c.memories.iter().map(|m| m.valence * m.strength(now)).sum();
    (s / (3.0 + c.memories.len() as f32 * 0.1)).clamp(-1.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::TICKS_PER_DAY;

    #[test]
    fn salient_memories_outlast_mundane_ones() {
        let strong = Memory {
            tick: 0,
            kind: MemoryKind::Argument,
            participants: vec![1],
            location: None,
            valence: -0.9,
            salience: 0.9,
            summary: String::new(),
            event: None,
            recalls: 0,
        };
        let weak = Memory { salience: 0.15, valence: 0.1, kind: MemoryKind::FirstMeeting, ..strong.clone() };
        let t = TICKS_PER_DAY * 10;
        assert!(strong.strength(t) > weak.strength(t) * 5.0);
        assert!(weak.strength(t) < 0.05);
    }
}

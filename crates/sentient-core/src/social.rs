//! Social interactions, relationship dynamics, influence, romance and commitments.

use crate::economy::{fmt_money, transfer, Account};
use crate::memory::{add_memory, mem, person_valence};
use crate::model::*;
use crate::rng::noise01;
use crate::time::{Clock, TICKS_PER_DAY, TICKS_PER_HOUR};
use crate::world::{TalkLine, World, TALK_FEED_LIMIT};

/// Adjust a's view of b (creating the relation if needed).
pub fn adjust(w: &mut World, a: CitizenId, b: CitizenId, d_aff: f32, d_trust: f32, d_fam: f32) {
    if a == b {
        return;
    }
    let now = w.tick;
    let r = w.citizens[a as usize].relations.entry(b).or_insert_with(|| Relation::new(now));
    r.affinity = (r.affinity + d_aff).clamp(-1.0, 1.0);
    r.trust = (r.trust + d_trust).clamp(0.0, 1.0);
    r.familiarity = (r.familiarity + d_fam).clamp(0.0, 1.0);
    r.last_tick = now;
}

fn rel(w: &World, a: CitizenId, b: CitizenId) -> Option<&Relation> {
    w.citizens[a as usize].relations.get(&b)
}

fn label_of(w: &World, a: CitizenId, b: CitizenId) -> &'static str {
    rel(w, a, b).map(|r| r.label()).unwrap_or("Stranger")
}

/// Deterministic, symmetric "chemistry" between two people (0..1).
pub fn chemistry(seed: u64, a: CitizenId, b: CitizenId) -> f32 {
    let (x, y) = if a < b { (a, b) } else { (b, a) };
    noise01(seed ^ 0xC4E3, x as u64, y as u64)
}

fn eligible_for_romance(w: &World, a: CitizenId, b: CitizenId) -> bool {
    let ca = &w.citizens[a as usize];
    let cb = &w.citizens[b as usize];
    if ca.age < 20 || cb.age < 20 || (ca.age as i32 - cb.age as i32).abs() > 14 {
        return false;
    }
    if ca.partner().is_some() || cb.partner().is_some() {
        return false;
    }
    if let Some(r) = ca.relations.get(&b) {
        if r.bond == Bond::Family || r.bond == Bond::Ex {
            return false;
        }
    }
    chemistry(w.seed, a, b) > 0.7
}

pub fn interactions(w: &mut World, clock: &Clock) {
    let now = w.tick;
    for bi in 0..w.occupancy.len() {
        if w.occupancy[bi].len() < 2 {
            continue;
        }
        let present: Vec<CitizenId> = w.occupancy[bi]
            .iter()
            .copied()
            .filter(|&c| {
                let a = &w.citizens[c as usize].activity;
                a.kind != ActionKind::Sleep && matches!(a.phase, Phase::Perform { .. }) && a.kind.sociable()
            })
            .collect();
        if present.len() < 2 {
            continue;
        }
        for &a in &present {
            let ca = &w.citizens[a as usize];
            let p = &ca.personality;
            let cooldown = 25 + ((1.0 - p.extraversion) * 70.0) as u64;
            if now.saturating_sub(ca.last_talk) < cooldown {
                continue;
            }
            let working = ca.activity.kind == ActionKind::Work;
            let mut prob = 0.02 + 0.06 * p.extraversion * (0.5 + p.sociability);
            if working {
                prob *= 0.35;
            }
            if ca.activity.kind == ActionKind::Meetup || ca.activity.kind == ActionKind::VisitFriend {
                prob *= 2.5;
            }
            if matches!(ca.activity.kind, ActionKind::Relax | ActionKind::EatHome) {
                prob *= 0.4;
            }
            if !w.rng.chance(prob) {
                continue;
            }
            // Choose a partner among those present.
            let others: Vec<CitizenId> = present
                .iter()
                .copied()
                .filter(|&o| o != a && crate::lifecycle::can_talk(&w.citizens[a as usize], &w.citizens[o as usize]))
                .collect();
            if others.is_empty() {
                continue;
            }
            let weights: Vec<f32> = others
                .iter()
                .map(|&o| {
                    let mut wt = 0.08 + p.sociability * 0.25;
                    if let Some(r) = rel(w, a, o) {
                        wt += r.familiarity * 0.8 + r.affinity.max(0.0) * 0.9;
                        // People steer clear of those they dislike (but confrontations still happen).
                        wt *= (1.0 + r.affinity.min(0.0) * 1.6).max(0.05);
                    }
                    if ca.activity.partner == Some(o) {
                        wt += 6.0;
                    }
                    let co = &w.citizens[o as usize];
                    if working && co.job.as_ref().map(|j| j.business) != ca.job.as_ref().map(|j| j.business) {
                        wt *= 0.4; // serving customers rather than chatting
                    }
                    if co.activity.kind == ActionKind::Work && !working {
                        wt *= 0.5;
                    }
                    wt
                })
                .collect();
            let Some(i) = w.rng.weighted(&weights) else { continue };
            let b = others[i];
            interact(w, a, b, Some(bi as u32), clock);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Chat,
    Deep,
    Argument,
    Help,
    Flirt,
}

pub fn interact(w: &mut World, a: CitizenId, b: CitizenId, building: Option<BuildingId>, clock: &Clock) -> Outcome {
    let now = w.tick;
    w.interactions_today += 1;
    w.citizens[a as usize].last_talk = now;
    w.citizens[b as usize].last_talk = now;
    let before_ab = label_of(w, a, b);
    let before_ba = label_of(w, b, a);
    let first = rel(w, a, b).map(|r| r.familiarity < 0.02).unwrap_or(true);

    let (pa, pb) = (w.citizens[a as usize].personality.clone(), w.citizens[b as usize].personality.clone());
    let compat = pa.similarity(&pb) * 0.6 + (pa.agreeableness + pb.agreeableness) * 0.2;
    let aff_ab = rel(w, a, b).map(|r| r.affinity).unwrap_or(0.0);
    let fam_ab = rel(w, a, b).map(|r| r.familiarity).unwrap_or(0.0);
    let trust_ba = rel(w, b, a).map(|r| r.trust).unwrap_or(0.3);
    let stress = w.citizens[a as usize].stress + w.citizens[b as usize].stress;
    let grudge = person_valence(&w.citizens[a as usize], b, now).min(0.0).abs();

    let family = rel(w, a, b).map(|r| matches!(r.bond, Bond::Family | Bond::Partner)).unwrap_or(false);
    let p_arg = (0.003
        + (1.0 - pa.agreeableness) * (1.0 - pb.agreeableness) * 0.055
        + stress * 0.035
        + (-aff_ab).max(0.0) * 0.2
        + grudge * 0.05
        + (2.0 - pa.stability - pb.stability) * 0.012
        - compat * 0.025)
        .clamp(0.003, 0.6)
        * if family { 0.6 } else { 1.0 };
    let cb = &w.citizens[b as usize];
    let can_help = cb.stress > 0.6
        && cb.money < 40_000
        && pa.agreeableness > 0.5
        && w.citizens[a as usize].money > 100_000
        && aff_ab > 0.2
        && !w.citizens[a as usize].memories.iter().any(|m| m.kind == MemoryKind::Helped && now.saturating_sub(m.tick) < 3 * TICKS_PER_DAY);
    let p_help = if can_help { 0.05 + pa.agreeableness * 0.1 } else { 0.0 };
    let p_flirt = if eligible_for_romance(w, a, b) && aff_ab > 0.35 && fam_ab > 0.3 { 0.16 } else { 0.0 };
    let p_deep = if fam_ab > 0.25 { fam_ab * 0.3 * (pa.openness + pb.openness) * 0.5 + trust_ba * 0.08 } else { 0.0 };

    let mut argument_about: Option<String> = None;
    let roll = w.rng.f32();
    let outcome = if roll < p_arg {
        Outcome::Argument
    } else if roll < p_arg + p_help {
        Outcome::Help
    } else if roll < p_arg + p_help + p_flirt {
        Outcome::Flirt
    } else if roll < p_arg + p_help + p_flirt + p_deep {
        Outcome::Deep
    } else {
        Outcome::Chat
    };

    let (na, nb) = (w.citizens[a as usize].name(), w.citizens[b as usize].name());
    let place = building.map(|x| w.buildings[x as usize].name.clone()).unwrap_or_else(|| "town".into());

    match outcome {
        Outcome::Chat => {
            // Compatible people warm to each other; mismatched pairs stay lukewarm.
            let warm = (0.005 + (compat - 0.68) * 0.13).max(0.002);
            adjust(w, a, b, warm, 0.006, 0.045);
            adjust(w, b, a, warm, 0.006, 0.045);
            let amt = if family { 5.0 } else { 10.0 };
            bump_social(w, a, amt);
            bump_social(w, b, amt);
        }
        Outcome::Deep => {
            adjust(w, a, b, 0.06 + compat * 0.03, 0.04, 0.06);
            adjust(w, b, a, 0.06 + compat * 0.03, 0.04, 0.06);
            bump_social(w, a, 18.0);
            bump_social(w, b, 18.0);
            let m =
                |who: &str| mem(MemoryKind::DeepTalk, vec![], building, 0.45, 0.4, format!("A long heart-to-heart with {who} at {place}"));
            let mut ma = m(&nb);
            ma.participants = vec![b];
            let mut mb = m(&na);
            mb.participants = vec![a];
            add_memory(w, a, ma);
            add_memory(w, b, mb);
        }
        Outcome::Argument => {
            // Each further clash with the same person cuts deeper.
            let history = rel(w, a, b).map(|r| r.arguments).unwrap_or(0) as f32;
            let escalate = 1.0 + (history * 0.35).min(1.4);
            let sa = (0.12 + (1.0 - pa.stability) * 0.08) * escalate;
            let sb = (0.12 + (1.0 - pb.stability) * 0.08) * escalate;
            adjust(w, a, b, -sa, -0.07, 0.02);
            adjust(w, b, a, -sb, -0.08, 0.02);
            for (x, y) in [(a, b), (b, a)] {
                let r = w.citizens[x as usize].relations.get_mut(&y).unwrap();
                r.arguments += 1;
                let c = &mut w.citizens[x as usize];
                c.stress = (c.stress + 0.05).min(1.0);
                c.needs.fun = (c.needs.fun - 8.0).max(0.0);
                c.reputation = (c.reputation - 0.01).max(0.0);
            }
            let topic = argument_topic(w, a, b);
            argument_about = Some(topic.clone());
            let args = rel(w, a, b).map(|r| r.arguments).unwrap_or(1);
            let importance = if family {
                15
            } else if args >= 3 {
                38
            } else {
                22
            };
            let ev = w.emit(
                EventKind::Argument,
                importance,
                vec![a, b],
                building,
                None,
                None,
                format!("{na} and {nb} argued about {topic} at {place}."),
            );
            for (x, y, yn) in [(a, b, nb.clone()), (b, a, na.clone())] {
                let mut m = mem(MemoryKind::Argument, vec![y], building, -0.7, 0.65, format!("Argued with {yn} about {topic}"));
                m.event = Some(ev);
                add_memory(w, x, m);
            }
        }
        Outcome::Help => {
            let need = (8_000 - w.citizens[b as usize].money).clamp(2_000, 15_000);
            let gift = need.min(w.citizens[a as usize].money / 10);
            let moved = transfer(w, Account::Citizen(a), Account::Citizen(b), gift);
            adjust(w, b, a, 0.15, 0.12, 0.05);
            adjust(w, a, b, 0.06, 0.03, 0.05);
            {
                let ca = &mut w.citizens[a as usize];
                ca.reputation = (ca.reputation + 0.04).min(1.0);
            }
            let cb = &mut w.citizens[b as usize];
            cb.stress = (cb.stress - 0.08).max(0.0);
            let ev = w.emit(
                EventKind::Helped,
                34,
                vec![a, b],
                building,
                None,
                Some(moved),
                format!("{na} helped {nb} through a hard patch with {}.", fmt_money(moved)),
            );
            let mut mb = mem(MemoryKind::WasHelped, vec![a], building, 0.85, 0.8, format!("{na} helped me when money was tight"));
            mb.event = Some(ev);
            add_memory(w, b, mb);
            let mut ma = mem(MemoryKind::Helped, vec![b], building, 0.5, 0.45, format!("Helped {nb} out"));
            ma.event = Some(ev);
            add_memory(w, a, ma);
        }
        Outcome::Flirt => {
            adjust(w, a, b, 0.05, 0.03, 0.05);
            adjust(w, b, a, 0.05, 0.03, 0.05);
            let chem = chemistry(w.seed, a, b);
            for (x, y) in [(a, b), (b, a)] {
                let r = w.citizens[x as usize].relations.get_mut(&y).unwrap();
                r.romance = (r.romance + 0.06 + chem * 0.06).min(1.0);
            }
            bump_social(w, a, 15.0);
            bump_social(w, b, 15.0);
            let rab = rel(w, a, b).map(|r| (r.romance, r.affinity)).unwrap_or((0.0, 0.0));
            let rba = rel(w, b, a).map(|r| (r.romance, r.affinity)).unwrap_or((0.0, 0.0));
            if rab.0 > 0.55 && rba.0 > 0.55 && rab.1 > 0.4 && rba.1 > 0.4 {
                for (x, y) in [(a, b), (b, a)] {
                    let r = w.citizens[x as usize].relations.get_mut(&y).unwrap();
                    r.bond = Bond::Partner;
                    r.trust = (r.trust + 0.1).min(1.0);
                }
                let ev = w.emit(
                    EventKind::Romance,
                    62,
                    vec![a, b],
                    building,
                    None,
                    None,
                    format!("{na} and {nb} are now a couple, a romance that began at {place}."),
                );
                for (x, y, yn) in [(a, b, nb.clone()), (b, a, na.clone())] {
                    let mut m = mem(MemoryKind::Romance, vec![y], building, 0.95, 0.95, format!("Started seeing {yn}"));
                    m.event = Some(ev);
                    add_memory(w, x, m);
                    w.citizens[x as usize].goals.retain(|g| g.kind != GoalKind::FindPartner);
                }
            }
        }
    }

    // First meetings
    if first && outcome != Outcome::Argument {
        let ma = mem(MemoryKind::FirstMeeting, vec![b], building, 0.2, 0.12, format!("Met {nb} at {place}"));
        let mb = mem(MemoryKind::FirstMeeting, vec![a], building, 0.2, 0.12, format!("Met {na} at {place}"));
        add_memory(w, a, ma);
        add_memory(w, b, mb);
    }

    for (x, y) in [(a, b), (b, a)] {
        if let Some(r) = w.citizens[x as usize].relations.get_mut(&y) {
            r.interactions += 1;
            r.last_tick = now;
        }
    }

    // Influence: gossip and recommendations travel along friendly ties.
    if matches!(outcome, Outcome::Chat | Outcome::Deep) && aff_ab > 0.15 {
        influence(w, a, b, building);
    }
    // News and rumours travel only through conversations like this one.
    if matches!(outcome, Outcome::Chat | Outcome::Deep | Outcome::Help) {
        if w.rng.chance(0.25) {
            crate::info::speculate(w, a);
        }
        crate::info::share(w, a, b);
        if w.rng.chance(0.5) {
            crate::info::share(w, b, a);
        }
        if aff_ab > 0.3 {
            crate::community::invite(w, a, b);
        }
    }
    if outcome == Outcome::Flirt {
        crate::info::witnessed_flirt(w, a, b, building);
    }
    // Plans to meet again.
    if matches!(outcome, Outcome::Chat | Outcome::Deep | Outcome::Flirt) {
        maybe_plan_meetup(w, a, b, clock);
    }

    // Relationship milestones
    let after_ab = label_of(w, a, b);
    let after_ba = label_of(w, b, a);
    relation_milestone(w, a, b, before_ab, after_ab, before_ba, after_ba, building);

    // Dialogue feed
    let (tone, line) = dialogue(w, a, b, outcome, building, clock, argument_about.as_deref());
    w.talk_feed.push_back(TalkLine { tick: now, a, b, building, tone: tone.into(), line });
    while w.talk_feed.len() > TALK_FEED_LIMIT {
        w.talk_feed.pop_front();
    }
    outcome
}

fn bump_social(w: &mut World, c: CitizenId, amt: f32) {
    let n = &mut w.citizens[c as usize].needs;
    n.social = (n.social + amt).min(100.0);
    n.fun = (n.fun + amt * 0.3).min(100.0);
}

#[allow(clippy::too_many_arguments)]
fn relation_milestone(
    w: &mut World,
    a: CitizenId,
    b: CitizenId,
    before_ab: &str,
    after_ab: &str,
    before_ba: &str,
    after_ba: &str,
    building: Option<BuildingId>,
) {
    let (na, nb) = (w.citizens[a as usize].name(), w.citizens[b as usize].name());
    let became = |x: &str, y: &str, target: &str| x != target && y == target;
    let friend_now = (became(before_ab, after_ab, "Friend") || became(before_ab, after_ab, "Close friend"))
        && matches!(after_ba, "Friend" | "Close friend");
    let friend_now = friend_now
        || ((became(before_ba, after_ba, "Friend") || became(before_ba, after_ba, "Close friend"))
            && matches!(after_ab, "Friend" | "Close friend"));
    if friend_now && !matches!(before_ab, "Friend" | "Close friend") || friend_now && !matches!(before_ba, "Friend" | "Close friend") {
        let close = after_ab == "Close friend" && after_ba == "Close friend";
        let ev = w.emit(
            EventKind::Friendship,
            if close { 36 } else { 26 },
            vec![a, b],
            building,
            None,
            None,
            if close { format!("{na} and {nb} have become close friends.") } else { format!("{na} and {nb} have become friends.") },
        );
        for (x, y, yn) in [(a, b, nb.clone()), (b, a, na.clone())] {
            let mut m = mem(MemoryKind::BecameFriends, vec![y], building, 0.7, 0.55, format!("Became friends with {yn}"));
            m.event = Some(ev);
            add_memory(w, x, m);
            w.citizens[x as usize].goals.retain(|g| g.kind != GoalKind::MakeFriends);
        }
    }
    if (after_ab == "Rival" && before_ab != "Rival") || (after_ba == "Rival" && before_ba != "Rival") {
        let ev = w.emit(
            EventKind::Rivalry,
            46,
            vec![a, b],
            building,
            None,
            None,
            format!("Bad blood: {na} and {nb} are now open rivals after repeated clashes."),
        );
        for (x, y, yn) in [(a, b, nb.clone()), (b, a, na.clone())] {
            let mut m = mem(MemoryKind::BecameRivals, vec![y], building, -0.85, 0.85, format!("{yn} and I can't stand each other"));
            m.event = Some(ev);
            add_memory(w, x, m);
        }
        // Partners who become rivals break up.
        if rel(w, a, b).map(|r| r.bond == Bond::Partner).unwrap_or(false) {
            breakup(w, a, b);
        }
    }
}

pub fn breakup(w: &mut World, a: CitizenId, b: CitizenId) {
    for (x, y) in [(a, b), (b, a)] {
        if let Some(r) = w.citizens[x as usize].relations.get_mut(&y) {
            r.bond = Bond::Ex;
            r.romance = 0.0;
        }
    }
    let (na, nb) = (w.citizens[a as usize].name(), w.citizens[b as usize].name());
    let ev = w.emit(EventKind::Breakup, 55, vec![a, b], None, None, None, format!("{na} and {nb} have separated."));
    for (x, y, yn) in [(a, b, nb.clone()), (b, a, na.clone())] {
        let mut m = mem(MemoryKind::Breakup, vec![y], None, -0.8, 0.9, format!("Broke up with {yn}"));
        m.event = Some(ev);
        add_memory(w, x, m);
        let c = &mut w.citizens[x as usize];
        c.stress = (c.stress + 0.2).min(1.0);
    }
    // If they share a home, the one with fewer ties to it moves out.
    let (ha, hb) = (w.citizens[a as usize].household, w.citizens[b as usize].household);
    if ha == hb {
        let mover = if w.citizens[a as usize].money >= w.citizens[b as usize].money { a } else { b };
        crate::daily::move_out(w, mover, "after the separation");
    }
}

fn influence(w: &mut World, speaker: CitizenId, listener: CitizenId, building: Option<BuildingId>) {
    let now = w.tick;
    let trust = rel(w, listener, speaker).map(|r| r.trust).unwrap_or(0.3);
    // Venue recommendation
    if let Some((&venue, &pref)) = w.citizens[speaker as usize]
        .venue_pref
        .iter()
        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal).then(b.0.cmp(a.0)))
    {
        if pref > 0.2 {
            let e = w.citizens[listener as usize].venue_pref.entry(venue).or_insert(0.0);
            *e = (*e + 0.08 * trust).min(1.0);
        }
    }
    // Gossip about a third party the speaker feels strongly about.
    let target = w.citizens[speaker as usize]
        .relations
        .iter()
        .filter(|(&z, r)| z != listener && r.affinity.abs() > 0.5 && r.bond != Bond::Partner)
        .max_by(|a, b| a.1.affinity.abs().partial_cmp(&b.1.affinity.abs()).unwrap_or(std::cmp::Ordering::Equal).then(b.0.cmp(a.0)))
        .map(|(&z, r)| (z, r.affinity));
    if let Some((z, aff)) = target {
        if !w.citizens[z as usize].active() || !w.rng.chance(0.35) {
            return;
        }
        let delta = aff.signum() * 0.07 * trust;
        let existed = w.citizens[listener as usize].relations.contains_key(&z);
        adjust(w, listener, z, delta, delta * 0.5, if existed { 0.0 } else { 0.02 });
        let zc = &mut w.citizens[z as usize];
        zc.reputation = (zc.reputation + aff.signum() * 0.004).clamp(0.0, 1.0);
        if aff < -0.5 {
            let (sn, zn) = (w.citizens[speaker as usize].name(), w.citizens[z as usize].name());
            let m = mem(MemoryKind::Gossip, vec![speaker, z], building, -0.2, 0.3, format!("{sn} warned me about {zn}"));
            add_memory(w, listener, m);
            let _ = now;
        }
    }
}

/// Youngest age at which a resident arranges to meet someone on their own.
const MEETUP_MIN_AGE: u32 = 13;

fn maybe_plan_meetup(w: &mut World, a: CitizenId, b: CitizenId, _clock: &Clock) {
    if w.citizens[a as usize].age < MEETUP_MIN_AGE || w.citizens[b as usize].age < MEETUP_MIN_AGE {
        return;
    }
    let aff = rel(w, a, b).map(|r| r.affinity).unwrap_or(0.0);
    let aff2 = rel(w, b, a).map(|r| r.affinity).unwrap_or(0.0);
    if aff < 0.3 || aff2 < 0.2 {
        return;
    }
    let ca = &w.citizens[a as usize];
    if ca.commitments.len() >= 2 || w.citizens[b as usize].commitments.len() >= 2 {
        return;
    }
    if ca.commitments.iter().any(|c| c.with == b) {
        return;
    }
    let p = 0.04 + ca.personality.extraversion * 0.06;
    if !w.rng.chance(p) {
        return;
    }
    // Pick the proposer's favourite social venue, else any open café/bar/park.
    let venue = ca
        .venue_pref
        .iter()
        .filter(|(&v, _)| {
            let bl = &w.buildings[v as usize];
            bl.business
                .map(|bz| w.businesses[bz as usize].status == BizStatus::Open && w.businesses[bz as usize].kind.social_venue())
                .unwrap_or(false)
        })
        .max_by(|x, y| x.1.partial_cmp(y.1).unwrap_or(std::cmp::Ordering::Equal).then(y.0.cmp(x.0)))
        .map(|(&v, _)| v)
        .or_else(|| {
            let opts: Vec<BuildingId> = w
                .businesses
                .iter()
                .filter(|bz| bz.status == BizStatus::Open && matches!(bz.kind, BizKind::Cafe | BizKind::Bar | BizKind::Park))
                .map(|bz| bz.building)
                .collect();
            if opts.is_empty() {
                None
            } else {
                Some(opts[w.rng.usize(opts.len())])
            }
        });
    let Some(venue) = venue else { return };
    let bz = w.buildings[venue as usize].business.map(|x| w.businesses[x as usize].kind).unwrap_or(BizKind::Park);
    let (open, close) = bz.hours();
    let day = w.tick / TICKS_PER_DAY + 1;
    let weekend = crate::time::Clock::at(day * TICKS_PER_DAY).is_weekend();
    // Find a slot when both are free: outside each person's shift (with travel margins), within the
    // venue's opening hours, and not too early or late. Evening slots are preferred.
    let busy = |c: CitizenId| -> Option<(u32, u32)> {
        w.citizens[c as usize]
            .job
            .as_ref()
            .filter(|j| !weekend || w.businesses[j.business as usize].kind.open_weekends())
            .map(|j| (j.shift_start.saturating_sub(60), j.shift_end + 45))
    };
    let blocks: Vec<(u32, u32)> = [busy(a), busy(b)].into_iter().flatten().collect();
    let first = (open + 30).max(if weekend { 10 * 60 } else { 8 * 60 });
    let last = close.saturating_sub(75).min(21 * 60 + 30);
    let mut free: Vec<u32> = Vec::new();
    let mut t = first;
    while t <= last {
        let meeting = (t, t + 75);
        if blocks.iter().all(|&(s, e)| meeting.1 <= s || meeting.0 >= e) {
            free.push(t);
        }
        t += 15;
    }
    if free.is_empty() {
        return;
    }
    let preferred: Vec<u32> = free.iter().copied().filter(|&m| m >= if weekend { 11 * 60 } else { 16 * 60 }).collect();
    let pool = if preferred.is_empty() { &free } else { &preferred };
    let hour = pool[w.rng.usize(pool.len().min(6))];
    let at = day * TICKS_PER_DAY + hour as u64;
    let id = w.next_commitment_id;
    w.next_commitment_id += 1;
    let now = w.tick;
    for (x, y) in [(a, b), (b, a)] {
        w.citizens[x as usize].commitments.push(Commitment { id, with: y, building: venue, at_tick: at, made_tick: now, arrived: false });
    }
}

/// Resolve meetups whose window has passed: kept, broken, or mutually forgotten.
pub fn check_commitments(w: &mut World, clock: &Clock) {
    if !clock.minute.is_multiple_of(5) {
        return;
    }
    let now = w.tick;
    // Being at the meeting place during the window counts, whatever brought them there.
    for c in w.citizens.iter_mut() {
        let inside = c.inside;
        for cm in c.commitments.iter_mut() {
            if !cm.arrived && inside == Some(cm.building) && now + 15 >= cm.at_tick && now <= cm.at_tick + 50 {
                cm.arrived = true;
            }
        }
    }
    let mut resolved: Vec<(u32, CitizenId, CitizenId, bool, bool, BuildingId)> = Vec::new();
    for c in w.citizens.iter() {
        for cm in &c.commitments {
            if now <= cm.at_tick + 50 {
                continue;
            }
            let other = &w.citizens[cm.with as usize];
            let other_copy = other.commitments.iter().find(|o| o.id == cm.id);
            if c.id < cm.with || other_copy.is_none() {
                let other_arrived = other_copy.map(|o| o.arrived).unwrap_or(false);
                resolved.push((cm.id, c.id, cm.with, cm.arrived, other_arrived && other.active(), cm.building));
            }
        }
    }
    for (id, a, b, a_ok, b_ok, venue) in resolved {
        for x in [a, b] {
            w.citizens[x as usize].commitments.retain(|c| c.id != id);
        }
        let (na, nb) = (w.citizens[a as usize].name(), w.citizens[b as usize].name());
        let vname = w.buildings[venue as usize].name.clone();
        match (a_ok, b_ok) {
            (true, true) => {
                adjust(w, a, b, 0.06, 0.06, 0.04);
                adjust(w, b, a, 0.06, 0.06, 0.04);
                for (x, y, yn) in [(a, b, nb.clone()), (b, a, na.clone())] {
                    let m = mem(MemoryKind::MeetupKept, vec![y], Some(venue), 0.5, 0.35, format!("Spent time with {yn} at {vname}"));
                    add_memory(w, x, m);
                    let p = w.citizens[x as usize].venue_pref.entry(venue).or_insert(0.0);
                    *p = (*p + 0.1).min(1.0);
                }
            }
            (true, false) | (false, true) => {
                let (waiter, flake) = if a_ok { (a, b) } else { (b, a) };
                let (wn, fname) = (w.citizens[waiter as usize].name(), w.citizens[flake as usize].name());
                let times = w.citizens[waiter as usize]
                    .memories
                    .iter()
                    .filter(|m| m.kind == MemoryKind::StoodUp && m.participants.contains(&flake))
                    .count();
                let blow = 0.12 + times as f32 * 0.08;
                adjust(w, waiter, flake, -blow, -0.15, 0.0);
                adjust(w, flake, waiter, -0.01, 0.0, 0.0);
                let ev = w.emit(
                    EventKind::StoodUp,
                    if times >= 1 { 40 } else { 28 },
                    vec![waiter, flake],
                    Some(venue),
                    None,
                    None,
                    format!("{wn} waited at {vname}, but {fname} never showed up{}.", if times >= 1 { " — again" } else { "" }),
                );
                let mut m = mem(
                    MemoryKind::StoodUp,
                    vec![flake],
                    Some(venue),
                    -0.6,
                    0.6 + times as f32 * 0.15,
                    format!("{fname} stood me up at {vname}"),
                );
                m.event = Some(ev);
                add_memory(w, waiter, m);
                let c = &mut w.citizens[waiter as usize];
                c.stress = (c.stress + 0.04).min(1.0);
                // Frequent let-downs can end a romance.
                if rel(w, waiter, flake).map(|r| r.bond == Bond::Partner && r.affinity < 0.05).unwrap_or(false) {
                    breakup(w, waiter, flake);
                }
                let _ = TICKS_PER_HOUR;
            }
            (false, false) => {
                adjust(w, a, b, -0.01, -0.02, 0.0);
                adjust(w, b, a, -0.01, -0.02, 0.0);
            }
        }
    }
}

fn argument_topic(w: &mut World, a: CitizenId, b: CitizenId) -> String {
    let ca = &w.citizens[a as usize];
    let cb = &w.citizens[b as usize];
    let mut topics: Vec<String> = vec![
        "whose turn it was to pay".into(),
        "the noise on their street".into(),
        "local politics".into(),
        "a borrowed book that never came back".into(),
    ];
    if ca.job.is_some() && cb.job.as_ref().map(|j| j.business) == ca.job.as_ref().map(|j| j.business) {
        topics.push("how the work should be done".into());
        topics.push("who was slacking on shift".into());
    }
    if ca.stress > 0.5 || cb.stress > 0.5 {
        topics.push("money".into());
    }
    if let Some(z) = ca.relations.iter().find(|(_, r)| r.is_rival()).map(|(z, _)| *z) {
        if z != b {
            topics.push(w.citizens[z as usize].first_name.to_string());
        }
    }
    topics.push(format!("the price of rent in {}", w.town));
    let i = w.rng.usize(topics.len());
    topics.swap_remove(i)
}

fn dialogue(
    w: &mut World,
    a: CitizenId,
    b: CitizenId,
    outcome: Outcome,
    building: Option<BuildingId>,
    clock: &Clock,
    topic: Option<&str>,
) -> (&'static str, String) {
    let ca = &w.citizens[a as usize];
    let cb = &w.citizens[b as usize];
    let an = ca.first_name.clone();
    let bn = cb.first_name.clone();
    let now = w.tick;
    let mut opts: Vec<String> = Vec::new();
    let place = building.map(|x| &w.buildings[x as usize]);
    match outcome {
        Outcome::Chat => {
            // Weather and season
            let season = clock.season;
            let dark = !(7..20).contains(&clock.hour);
            opts.push(match (w.weather.kind, season) {
                (WeatherKind::Clear, _) if dark => format!("{an}: \"Look at all those stars, {bn}.\""),
                (WeatherKind::Clear, crate::time::Season::Summer) => {
                    format!("{an}: \"Hot one today, {bn}. I'd live in the park if I could.\"")
                }
                (WeatherKind::Clear, crate::time::Season::Winter) => format!("{an}: \"Cold, but at least the sun's out.\""),
                (WeatherKind::Clear, _) => format!("{an}: \"Gorgeous day, {bn}. Feels like the whole town's outside.\""),
                (WeatherKind::Rain, _) => format!("{an}: \"This rain! The gutters on my street are rivers now.\""),
                (WeatherKind::Storm, _) => format!("{an}: \"Did you hear that thunder, {bn}?\""),
                (WeatherKind::Snow, _) => format!("{an}: \"Snow again. I nearly slipped outside the bakery.\""),
                (WeatherKind::Fog, _) => format!("{an}: \"Couldn't see the end of the street this morning.\""),
                (WeatherKind::Cloudy, _) => format!("{an}: \"Grey skies, but at least it's dry.\""),
            });
            // Greetings by time of day
            if clock.hour < 10 {
                opts.push(format!("{an}: \"Morning, {bn}! You're up early.\""));
            } else if clock.hour >= 20 {
                opts.push(format!("{an}: \"Long day, {bn}? Mine felt like a week.\""));
            }
            // Work, grounded in the speaker's actual job and satisfaction
            if let Some(j) = &ca.job {
                let biz = &w.businesses[j.business as usize];
                if ca.job_satisfaction > 0.7 {
                    opts.push(format!("{an}: \"Things are good at {}. I actually like going in.\"", biz.name));
                } else if ca.job_satisfaction < 0.35 {
                    opts.push(format!("{an}: \"{} is wearing me down, {bn}. I keep checking the job board.\"", biz.name));
                } else {
                    opts.push(format!("{an}: \"Long shift at {} today. I could sleep for a week.\"", biz.name));
                }
                if j.manager && biz.distress_days > 3 {
                    opts.push(format!("{an}: \"Takings are down at {}. I'm worried, honestly.\"", biz.name));
                }
                if cb.job.is_none() && !cb.retired && (biz.employees.len() as u32) < biz.target_staff {
                    opts.push(format!("{an}: \"{bn}, we're hiring at {}. You should put your name down.\"", biz.name));
                }
            } else if !ca.retired && ca.days_unemployed > 2 {
                opts.push(format!("{an}: \"Still looking for work. The board at Town Hall is thin.\""));
            } else if ca.retired {
                opts.push(format!("{an}: \"Retirement suits me, {bn}. I've read more books this season than in ten years.\""));
            }
            // Money worries and dreams
            if ca.stress > 0.55 {
                opts.push(format!("{an}: \"Rent's due again and I'm short. Don't tell anyone.\""));
            }
            if ca.has_goal(GoalKind::OpenBusiness) {
                opts.push(format!("{an}: \"One day I'm opening my own place. I've been saving for it.\""));
            }
            if let Some(p) = ca.partner() {
                if p != b {
                    opts.push(format!("{an}: \"{} says hello, by the way.\"", w.citizens[p as usize].first_name));
                }
            }
            // Places they genuinely like, or the place they're in
            if let Some(pl) = place {
                if ca.venue_pref.get(&pl.id).copied().unwrap_or(0.0) > 0.3 {
                    opts.push(format!("{an}: \"I always end up at {}. Can't help it.\"", pl.name));
                }
                match pl.kind {
                    BuildingKind::Park => opts.push(format!("{an}: \"The pond's lovely this time of day.\"")),
                    BuildingKind::Bar => opts.push(format!("{an}: \"One more round, {bn}? My treat.\"")),
                    BuildingKind::Cafe | BuildingKind::Bakery => {
                        opts.push(format!("{an}: \"Have you tried the pastries here? Dangerous.\""))
                    }
                    BuildingKind::Bookstore => opts.push(format!("{an}: \"I came in for one book. I'm leaving with four.\"")),
                    _ => {}
                }
            }
            // A rival on their mind
            if let Some((z, _)) = ca.relations.iter().find(|(z, r)| r.is_rival() && **z != b) {
                opts.push(format!("{an}: \"Don't get me started on {}.\"", w.citizens[*z as usize].first_name));
            }
            // A memory they share
            if let Some(m) = ca.memories.iter().rev().find(|m| {
                m.participants.contains(&b)
                    && m.valence > 0.2
                    && matches!(m.kind, MemoryKind::FirstMeeting | MemoryKind::MeetupKept | MemoryKind::DeepTalk | MemoryKind::WasHelped)
            }) {
                let line = match m.kind {
                    MemoryKind::FirstMeeting => format!("{an}: \"Funny, I still remember the day we met, {bn}.\""),
                    MemoryKind::WasHelped => format!("{an}: \"I never thanked you properly for helping me out, {bn}.\""),
                    _ => format!("{an}: \"We should do that again soon, {bn}.\""),
                };
                opts.push(line);
            }
            // Real news from the last few days
            let recent: Vec<&crate::model::Event> = w
                .recent_events
                .iter()
                .rev()
                .take(120)
                .filter(|e| now.saturating_sub(e.tick) < 3 * TICKS_PER_DAY)
                .filter(|e| {
                    matches!(
                        e.kind,
                        EventKind::BusinessOpened
                            | EventKind::BusinessClosed
                            | EventKind::Romance
                            | EventKind::Arrival
                            | EventKind::Evicted
                            | EventKind::Rivalry
                    )
                })
                .filter(|e| !e.actors.contains(&a) && !e.actors.contains(&b))
                .collect();
            if !recent.is_empty() {
                let e = recent[w.rng.usize(recent.len())];
                opts.push(format!("{an}: \"Did you hear? {}\"", e.text));
            }
            let i = w.rng.usize(opts.len());
            ("friendly", opts.swap_remove(i))
        }
        Outcome::Deep => {
            let worry = ca
                .memories
                .iter()
                .filter(|m| m.valence < -0.4 && m.salience > 0.5 && !m.participants.contains(&b))
                .max_by(|x, y| x.strength(now).partial_cmp(&y.strength(now)).unwrap_or(std::cmp::Ordering::Equal))
                .map(|m| {
                    let mut c = m.summary.chars();
                    c.next().map(|f| f.to_lowercase().collect::<String>() + c.as_str()).unwrap_or_default()
                });
            if let Some(wy) = worry {
                opts.push(format!("{an} opened up to {bn} about something that still stings: {wy}."));
            }
            if ca.stress > 0.5 {
                opts.push(format!("{an} confided in {bn} about money worries."));
            }
            if ca.has_goal(GoalKind::OpenBusiness) {
                opts.push(format!("{an} told {bn} about their dream of opening a shop."));
            }
            if ca.has_goal(GoalKind::FindPartner) {
                opts.push(format!("{an} admitted to {bn} that they'd like to meet someone."));
            }
            opts.push(format!("{an} and {bn} talked for hours about family and old friends."));
            opts.push(format!("{an}: \"I've never told anyone this, {bn}, but...\""));
            let i = w.rng.usize(opts.len());
            ("deep", opts.swap_remove(i))
        }
        Outcome::Argument => {
            let t = topic.unwrap_or("nothing in particular");
            opts.push(format!("{an}: \"This is about {t} again, isn't it, {bn}?\""));
            opts.push(format!("{bn}: \"I don't have to listen to this, {an}.\""));
            opts.push(format!("{an} and {bn} raised their voices over {t}; heads turned."));
            if ca.relations.get(&b).map(|r| r.arguments >= 3).unwrap_or(false) {
                opts.push(format!("{an}: \"Every single time, {bn}. Every time.\""));
            }
            let i = w.rng.usize(opts.len());
            ("heated", opts.swap_remove(i))
        }
        Outcome::Help => ("kind", format!("{an} pressed some money into {bn}'s hand. \"Pay me back whenever.\"")),
        Outcome::Flirt => {
            opts.push(format!("{an} made {bn} laugh, and neither looked away for a moment."));
            opts.push(format!("{an}: \"Same time tomorrow, {bn}?\""));
            if let Some(pl) = place {
                opts.push(format!("{an} and {bn} lingered at {} long after they meant to leave.", pl.name));
            }
            let i = w.rng.usize(opts.len());
            ("warm", opts.swap_remove(i))
        }
    }
}

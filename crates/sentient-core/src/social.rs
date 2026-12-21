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
    chemistry(w.seed, a, b) > 0.62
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
            let others: Vec<CitizenId> = present.iter().copied().filter(|&o| o != a).collect();
            let weights: Vec<f32> = others
                .iter()
                .map(|&o| {
                    let mut wt = 0.08 + p.sociability * 0.25;
                    if let Some(r) = rel(w, a, o) {
                        wt += r.familiarity * 0.8 + r.affinity.max(0.0) * 0.9;
                        // People steer clear of those they dislike (but confrontations still happen).
                        wt *= (1.0 + r.affinity.min(0.0) * 0.8).max(0.15);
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
    let p_arg = (0.004
        + (1.0 - pa.agreeableness) * (1.0 - pb.agreeableness) * 0.07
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
    let p_flirt = if eligible_for_romance(w, a, b) && aff_ab > 0.3 && fam_ab > 0.25 { 0.25 } else { 0.0 };
    let p_deep = if fam_ab > 0.25 { fam_ab * 0.3 * (pa.openness + pb.openness) * 0.5 + trust_ba * 0.08 } else { 0.0 };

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
            let warm = 0.015 + compat * 0.035;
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
    // Plans to meet again.
    if matches!(outcome, Outcome::Chat | Outcome::Deep | Outcome::Flirt) {
        maybe_plan_meetup(w, a, b, clock);
    }

    // Relationship milestones
    let after_ab = label_of(w, a, b);
    let after_ba = label_of(w, b, a);
    relation_milestone(w, a, b, before_ab, after_ab, before_ba, after_ba, building);

    // Dialogue feed
    let (tone, line) = dialogue(w, a, b, outcome, building, clock);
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

fn maybe_plan_meetup(w: &mut World, a: CitizenId, b: CitizenId, _clock: &Clock) {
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
    // Find a slot after both people's shifts and before late evening.
    let busy_until = |c: CitizenId| -> u32 {
        w.citizens[c as usize]
            .job
            .as_ref()
            .filter(|j| !weekend || w.businesses[j.business as usize].kind.open_weekends())
            .map(|j| if j.shift_end >= 22 * 60 { 0 } else { j.shift_end + 45 })
            .unwrap_or(0)
    };
    let late_shift = |c: CitizenId| -> Option<u32> {
        w.citizens[c as usize]
            .job
            .as_ref()
            .filter(|j| j.shift_end >= 22 * 60 && (!weekend || w.businesses[j.business as usize].kind.open_weekends()))
            .map(|j| j.shift_start)
    };
    let earliest = busy_until(a).max(busy_until(b)).max(open + 30).max(if weekend { 11 * 60 } else { 16 * 60 });
    let latest_end = [late_shift(a), late_shift(b)]
        .iter()
        .flatten()
        .map(|s| s.saturating_sub(120))
        .min()
        .unwrap_or(22 * 60)
        .min(close.saturating_sub(75));
    let (start_min, end_min) = if [late_shift(a), late_shift(b)].iter().flatten().next().is_some() {
        (open.max(10 * 60) + 30, latest_end)
    } else {
        (earliest, latest_end)
    };
    if end_min <= start_min {
        return;
    }
    let slots = ((end_min - start_min) / 15).max(1) as usize;
    let hour = start_min + (w.rng.usize(slots.min(6)) as u32) * 15;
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
) -> (&'static str, String) {
    let ca = &w.citizens[a as usize];
    let cb = &w.citizens[b as usize];
    let an = ca.first_name.clone();
    let bn = cb.first_name.clone();
    let weather = w.weather.kind;
    let r = w.rng.usize(1000);
    let pick = |opts: &[String]| -> String { opts[r % opts.len()].clone() };
    match outcome {
        Outcome::Chat => {
            let mut opts: Vec<String> = vec![
                match weather {
                    WeatherKind::Clear => format!("{an}: \"Gorgeous day, {bn}. Feels like the whole town's outside.\""),
                    WeatherKind::Rain => format!("{an}: \"This rain! I swear the gutters on our street are rivers now.\""),
                    WeatherKind::Storm => format!("{an}: \"Did you hear that thunder last night, {bn}?\""),
                    WeatherKind::Snow => format!("{an}: \"Snow again. The kids'll be out sledding by noon.\""),
                    WeatherKind::Fog => format!("{an}: \"Couldn't see the end of the street this morning.\""),
                    WeatherKind::Cloudy => format!("{an}: \"Grey skies, but at least it's dry.\""),
                },
                format!(
                    "{an}: \"How's {}, {bn}?\"",
                    cb.job.as_ref().map(|j| w.businesses[j.business as usize].name.clone()).unwrap_or_else(|| "the job hunt".into())
                ),
            ];
            if let Some(j) = &ca.job {
                opts.push(format!("{an}: \"Long shift at {} today. I could sleep for a week.\"", w.businesses[j.business as usize].name));
            }
            if clock.hour < 11 {
                opts.push(format!("{an}: \"Morning, {bn}! You're up early.\""));
            }
            if let Some(ev) = w
                .recent_events
                .iter()
                .rev()
                .find(|e| matches!(e.kind, EventKind::BusinessOpened | EventKind::BusinessClosed | EventKind::Romance))
            {
                opts.push(format!("{an}: \"Did you hear? {}\"", ev.text));
            }
            if let Some(bd) = building {
                opts.push(format!("{an}: \"I always end up at {}. Can't help it.\"", w.buildings[bd as usize].name));
            }
            ("friendly", pick(&opts))
        }
        Outcome::Deep => {
            let opts = vec![
                format!(
                    "{an} confided in {bn} about {}.",
                    if ca.stress > 0.5 {
                        "money worries"
                    } else if ca.goals.iter().any(|g| g.kind == GoalKind::OpenBusiness) {
                        "dreams of opening a shop"
                    } else {
                        "where life is heading"
                    }
                ),
                format!("{an} and {bn} talked for hours about family and old friends."),
                format!("{an}: \"I've never told anyone this, {bn}, but...\""),
            ];
            ("deep", pick(&opts))
        }
        Outcome::Argument => {
            let opts = vec![
                format!("{an}: \"You always do this, {bn}!\""),
                format!("{bn}: \"I don't have to listen to this, {an}.\""),
                format!("{an} and {bn} raised their voices; heads turned."),
            ];
            ("heated", pick(&opts))
        }
        Outcome::Help => ("kind", format!("{an} pressed some money into {bn}'s hand. \"Pay me back whenever.\"")),
        Outcome::Flirt => {
            let opts = vec![
                format!("{an} made {bn} laugh, and neither looked away for a moment."),
                format!("{an}: \"Same time tomorrow, {bn}?\""),
            ];
            ("warm", pick(&opts))
        }
    }
}

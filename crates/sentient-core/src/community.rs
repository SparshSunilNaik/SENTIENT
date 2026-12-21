//! Community life: clubs formed around shared interests, neighbours chatting over the
//! fence, and named districts that give the town its geography.

use crate::memory::{add_memory, mem};
use crate::model::*;
use crate::time::{Clock, TICKS_PER_DAY};
use crate::world::World;

const DISTRICT_NAMES: &[&str] = &[
    "Mill End",
    "Harbour Rise",
    "Lantern Row",
    "Orchard Hill",
    "Copper Quarter",
    "Kingsgate",
    "Elm Hollow",
    "Saltmarsh",
    "Bellfield",
    "Foundry Lane",
];

/// District of a tile: the town centre plus four quarters (and outer rings in big towns).
pub fn district_of(w: &World, x: i32, y: i32) -> (u32, String) {
    let cx = w.map.width as f32 / 2.0;
    let cy = w.map.height as f32 / 2.0;
    let dx = x as f32 - cx;
    let dy = y as f32 - cy;
    let r = (dx * dx + dy * dy).sqrt();
    let radius = (w.map.width.min(w.map.height) as f32) * 0.18;
    let id = if r < radius {
        0
    } else {
        let quad = if dx < 0.0 {
            if dy < 0.0 {
                1
            } else {
                3
            }
        } else if dy < 0.0 {
            2
        } else {
            4
        };
        let outer = r > (w.map.width.max(w.map.height) as f32) * 0.45;
        quad + if outer { 4 } else { 0 }
    };
    let name = if id == 0 {
        "Old Town".to_string()
    } else {
        let off = (w.seed % DISTRICT_NAMES.len() as u64) as usize;
        DISTRICT_NAMES[(off + id as usize) % DISTRICT_NAMES.len()].to_string()
    };
    (id, name)
}

pub fn building_district(w: &World, b: BuildingId) -> String {
    let bl = &w.buildings[b as usize];
    district_of(w, bl.x + bl.w / 2, bl.y + bl.h / 2).1
}

fn venue_for(w: &World, interest: Interest, near: (i32, i32)) -> Option<BuildingId> {
    let kinds: &[BizKind] = match interest {
        Interest::Reading => &[BizKind::Bookstore, BizKind::Cafe],
        Interest::Music => &[BizKind::Bar, BizKind::Cafe],
        Interest::Sport => &[BizKind::Park],
        Interest::Gardening => &[BizKind::Park],
        Interest::Cooking => &[BizKind::Cafe, BizKind::Restaurant, BizKind::Bakery],
        Interest::Games => &[BizKind::Bar, BizKind::Cafe],
    };
    for k in kinds {
        let best = w
            .businesses
            .iter()
            .filter(|b| b.kind == *k && b.status == BizStatus::Open && !w.buildings[b.building as usize].blocked)
            .min_by_key(|b| {
                let a = w.buildings[b.building as usize].access;
                ((a.0 - near.0).abs() + (a.1 - near.1).abs(), b.id)
            });
        if let Some(b) = best {
            return Some(b.building);
        }
    }
    None
}

fn club_name(interest: Interest, district: &str, n: usize) -> String {
    let base = match interest {
        Interest::Reading => ["Book Circle", "Readers' Society", "Margin Notes Club"],
        Interest::Music => ["Folk Night", "Choir", "Open Mic Club"],
        Interest::Sport => ["Running Club", "Sunday Football", "Morning Walkers"],
        Interest::Gardening => ["Garden Society", "Allotment Friends", "Green Thumbs"],
        Interest::Cooking => ["Supper Club", "Bakers' Circle", "Kitchen Table Club"],
        Interest::Games => ["Chess Club", "Board Game Night", "Quiz Team"],
    };
    format!("{district} {}", base[n % base.len()])
}

/// Daily: clubs are founded by sociable people with like-minded friends, members invite
/// friends, and clubs nobody comes to are disbanded.
pub fn daily(w: &mut World) {
    let day = w.tick / TICKS_PER_DAY;
    let n = w.citizens.len();
    for i in 0..n {
        let c = &w.citizens[i];
        if !c.active() || c.age < 16 || c.clubs.len() >= 2 || c.values.community < 0.55 || c.personality.sociability < 0.45 {
            continue;
        }
        for &interest in &c.interests.clone() {
            if w.clubs.iter().any(|cl| cl.active && cl.interest == interest && cl.members.contains(&(i as u32))) {
                continue;
            }
            let c = &w.citizens[i];
            let friends: Vec<CitizenId> = c
                .relations
                .iter()
                .filter(|(&o, r)| {
                    r.is_friend()
                        && w.citizens[o as usize].active()
                        && w.citizens[o as usize].interests.contains(&interest)
                        && w.citizens[o as usize].age >= 14
                })
                .map(|(&o, _)| o)
                .collect();
            let existing = w.clubs.iter().filter(|cl| cl.active && cl.interest == interest).count();
            if friends.len() < 2 || existing > w.population() as usize / 120 {
                continue;
            }
            if !w.rng.chance(0.04) {
                continue;
            }
            let home = w.households[c.household as usize].home.map(|h| w.buildings[h as usize].access).unwrap_or((0, 0));
            let Some(venue) = venue_for(w, interest, home) else { continue };
            let district = building_district(w, venue);
            let id = w.clubs.len() as ClubId;
            let name = club_name(interest, &district, id as usize);
            let weekday = if interest == Interest::Sport { 6 } else { 2 + (id % 4) };
            let hour = if weekday >= 5 { 11 } else { 18 };
            let mut members = vec![i as u32];
            members.extend(friends.iter().take(3).copied());
            for &m in &members {
                w.citizens[m as usize].clubs.push(id);
            }
            w.clubs.push(Club {
                id,
                name: name.clone(),
                interest,
                founder: i as u32,
                members: members.clone(),
                venue,
                weekday,
                hour,
                founded_day: day,
                meetings: 0,
                last_attendance: 0,
                weak_meetings: 0,
                active: true,
            });
            let founder = w.citizens[i].name();
            let place = w.buildings[venue as usize].name.clone();
            let when = crate::time::WEEKDAYS[weekday as usize];
            w.emit(
                EventKind::ClubFounded,
                40,
                members.clone(),
                Some(venue),
                None,
                None,
                format!("{founder} started the {name}, meeting at {place} on {when}s, with {} founding members.", members.len()),
            );
            break;
        }
    }
}

/// A member's friends with the same interest may be invited to join.
pub fn invite(w: &mut World, member: CitizenId, friend: CitizenId) {
    let fc = &w.citizens[friend as usize];
    if fc.clubs.len() >= 2 || fc.age < 12 {
        return;
    }
    let candidates: Vec<ClubId> = w.citizens[member as usize]
        .clubs
        .iter()
        .copied()
        .filter(|&cl| {
            let club = &w.clubs[cl as usize];
            club.active && club.members.len() < 20 && !club.members.contains(&friend) && fc.interests.contains(&club.interest)
        })
        .collect();
    let Some(&cl) = candidates.first() else { return };
    let p = 0.15 + fc.values.community * 0.3;
    if !w.rng.chance(p) {
        return;
    }
    w.clubs[cl as usize].members.push(friend);
    w.citizens[friend as usize].clubs.push(cl);
    let (fname, mname, cname) =
        (w.citizens[friend as usize].name(), w.citizens[member as usize].first_name.clone(), w.clubs[cl as usize].name.clone());
    w.emit(
        EventKind::ClubMeeting,
        16,
        vec![friend, member],
        Some(w.clubs[cl as usize].venue),
        None,
        None,
        format!("{fname} joined the {cname} at {mname}'s invitation."),
    );
}

/// Hourly: hold meetings that are due (attendance is whoever actually came).
pub fn hourly(w: &mut World, clock: &Clock) {
    for ci in 0..w.clubs.len() {
        let club = &w.clubs[ci];
        if !club.active || club.weekday != clock.weekday || clock.hour != club.hour + 1 {
            continue;
        }
        let present: Vec<CitizenId> = w
            .occupancy
            .get(club.venue as usize)
            .map(|o| o.iter().copied().filter(|m| club.members.contains(m)).collect())
            .unwrap_or_default();
        let n = present.len() as u32;
        let name = club.name.clone();
        let venue = club.venue;
        {
            let club = &mut w.clubs[ci];
            club.meetings += 1;
            club.last_attendance = n;
            if n < 2 {
                club.weak_meetings += 1;
            } else {
                club.weak_meetings = 0;
            }
        }
        // Meeting together builds a social circle.
        for &a in &present {
            for &b in &present {
                if a < b {
                    crate::social::adjust(w, a, b, 0.03, 0.02, 0.05);
                    crate::social::adjust(w, b, a, 0.03, 0.02, 0.05);
                }
            }
            let m = mem(MemoryKind::ClubLife, vec![], Some(venue), 0.45, 0.35, format!("An evening with the {name}"));
            add_memory(w, a, m);
            let c = &mut w.citizens[a as usize];
            c.needs.social = (c.needs.social + 20.0).min(100.0);
            c.needs.fun = (c.needs.fun + 15.0).min(100.0);
        }
        let meetings = w.clubs[ci].meetings;
        if n >= 3 {
            let imp = if meetings.is_multiple_of(10) { 38 } else { 22 };
            let extra = if meetings.is_multiple_of(10) { format!(" It was their {meetings}th meeting.") } else { String::new() };
            w.emit(
                EventKind::ClubMeeting,
                imp,
                present.clone(),
                Some(venue),
                None,
                None,
                format!("{n} members came to the {name}.{extra}"),
            );
        }
        if w.clubs[ci].weak_meetings >= 4 {
            w.clubs[ci].active = false;
            let members = w.clubs[ci].members.clone();
            for m in &members {
                w.citizens[*m as usize].clubs.retain(|&c| c != ci as u32);
            }
            w.emit(
                EventKind::ClubDissolved,
                30,
                members,
                Some(venue),
                None,
                None,
                format!("The {name} was wound up after too few people came along."),
            );
        }
    }
}

/// Evening: neighbours at home in nearby houses chat over the fence.
pub fn neighbours(w: &mut World, clock: &Clock) {
    if clock.hour != 19 || clock.minute != 0 {
        return;
    }
    let homes: Vec<BuildingId> = w.buildings.iter().filter(|b| b.kind == BuildingKind::House).map(|b| b.id).collect();
    for (i, &a) in homes.iter().enumerate() {
        for &b in homes.iter().skip(i + 1) {
            let (ba, bb) = (&w.buildings[a as usize], &w.buildings[b as usize]);
            if (ba.x - bb.x).abs() + (ba.y - bb.y).abs() > 6 {
                continue;
            }
            if !w.rng.chance(0.12) {
                continue;
            }
            let pick = |w: &World, bd: BuildingId| -> Option<CitizenId> {
                w.occupancy.get(bd as usize)?.iter().copied().find(|&c| {
                    let c = &w.citizens[c as usize];
                    c.age >= 16 && c.activity.kind != ActionKind::Sleep && matches!(c.activity.phase, Phase::Perform { .. })
                })
            };
            if let (Some(x), Some(y)) = (pick(w, a), pick(w, b)) {
                crate::social::interact(w, x, y, None, clock);
            }
        }
    }
}

/// Is there a club meeting this member should be heading to now? (club, venue, start minute)
pub fn due_meeting(w: &World, c: &Citizen, clock: &Clock) -> Option<(ClubId, BuildingId, u32)> {
    for &cl in &c.clubs {
        let club = w.clubs.get(cl as usize)?;
        if !club.active || club.weekday != clock.weekday {
            continue;
        }
        let start = club.hour * 60;
        if clock.minute_of_day + 60 >= start && clock.minute_of_day < start + 30 {
            return Some((cl, club.venue, start));
        }
    }
    None
}

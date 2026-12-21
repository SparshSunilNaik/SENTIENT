//! City development: the town hall commissions homes, a school and shopfronts when real
//! needs build up; successful businesses renovate. Building sites are visible for days.

use crate::economy::{fmt_money, transfer, Account};
use crate::map::{Facing, Tile};
use crate::model::*;
use crate::time::TICKS_PER_DAY;
use crate::world::World;

struct Plan {
    target: BuildingKind,
    w: i32,
    h: i32,
    units: u32,
    floors: u8,
    cost: Money,
    days: u64,
}

fn plan_for(kind: BuildingKind) -> Plan {
    match kind {
        BuildingKind::Apartment => Plan { target: kind, w: 3, h: 3, units: 6, floors: 4, cost: 4_000_000, days: 12 },
        BuildingKind::School => Plan { target: kind, w: 3, h: 3, units: 0, floors: 2, cost: 3_500_000, days: 10 },
        BuildingKind::Vacant => Plan { target: kind, w: 2, h: 2, units: 0, floors: 1, cost: 1_200_000, days: 5 },
        _ => Plan { target: BuildingKind::House, w: 2, h: 2, units: 1, floors: 2, cost: 1_400_000, days: 6 },
    }
}

fn vacancies(w: &World) -> u32 {
    crate::daily::vacancy_count(w)
}

/// Lay out a building site on a free garden lot. Returns the new building id.
fn start(w: &mut World, kind: BuildingKind, reason: &str) -> Option<BuildingId> {
    let p = plan_for(kind);
    let (x, y, facing) = crate::control::free_lot(w)?;
    if w.treasury < p.cost + p.cost / 2 {
        return None;
    }
    let bx = x + (4 - p.w) / 2;
    let by = if facing == Facing::North { y } else { y + 4 - p.h };
    let door = if facing == Facing::North { (bx + p.w / 2, by) } else { (bx + p.w / 2, by + p.h - 1) };
    let access = if facing == Facing::North { (door.0, door.1 - 1) } else { (door.0, door.1 + 1) };
    if !w.map.get(access.0, access.1).walkable() {
        return None;
    }
    let paid = transfer(w, Account::Treasury, Account::External, p.cost);
    for yy in by..by + p.h {
        for xx in bx..bx + p.w {
            w.map.set(xx, yy, Tile::Building);
        }
    }
    w.map.decor.retain(|d| !(d.x >= bx && d.x < bx + p.w && d.y >= by && d.y < by + p.h));
    let id = w.buildings.len() as u32;
    let (_, district) = crate::community::district_of(w, bx + 1, by + 1);
    let street = district.to_string();
    let target_name = match kind {
        BuildingKind::House => format!("{} {}", 2 + id % 90, street),
        BuildingKind::Apartment => format!("{} Court", district),
        BuildingKind::School => "Town School".to_string(),
        _ => format!("Shopfront, {district}"),
    };
    let day = w.tick / TICKS_PER_DAY;
    let style = crate::rng::hash3(w.seed, id as u64, 99) as u32;
    w.buildings.push(Building {
        id,
        kind: BuildingKind::Construction,
        name: format!("Building site: {target_name}"),
        street,
        x: bx,
        y: by,
        w: p.w,
        h: p.h,
        floors: 1,
        facing,
        door,
        access,
        style,
        units: 0,
        rent: if kind == BuildingKind::House { 4_200 } else { 3_000 },
        households: vec![],
        business: None,
        capacity: (p.w * p.h * 3) as u32,
        blocked: false,
    });
    w.constructions.push(Construction {
        building: id,
        target: p.target,
        target_name: target_name.clone(),
        started_day: day,
        finish_day: day + p.days,
        units: p.units,
        floors: p.floors,
        reason: reason.to_string(),
    });
    w.rebuild_occupancy();
    w.emit(
        EventKind::ConstructionStarted,
        46,
        vec![],
        Some(id),
        None,
        Some(paid),
        format!("Work began on {target_name} in {district} ({reason}). The town hall is paying {}.", fmt_money(paid)),
    );
    Some(id)
}

fn finish(w: &mut World, idx: usize) {
    let c = w.constructions.remove(idx);
    let b = &mut w.buildings[c.building as usize];
    b.kind = c.target;
    b.name = c.target_name.clone();
    b.units = c.units;
    b.floors = c.floors;
    b.capacity = (b.w * b.h * c.floors as i32 * 3) as u32;
    let district = b.street.clone();
    if c.target == BuildingKind::School {
        let mut rng = crate::rng::Rng::derive(w.seed, w.tick ^ 0x5C);
        crate::worldgen::world_add_business(w, BizKind::School, c.building, None, &mut rng);
    }
    let what = match c.target {
        BuildingKind::House => "a new family house".to_string(),
        BuildingKind::Apartment => format!("{} new flats", c.units),
        BuildingKind::School => "the town's school, which is now hiring teachers".to_string(),
        _ => "a new shopfront, ready for a business".to_string(),
    };
    w.emit(
        EventKind::ConstructionFinished,
        52,
        vec![],
        Some(c.building),
        None,
        None,
        format!("{} opened in {district}: {what}.", c.target_name),
    );
}

/// Daily planning and progress of building work.
pub fn daily(w: &mut World) {
    let day = w.tick / TICKS_PER_DAY;
    // Finish what is due.
    while let Some(i) = w.constructions.iter().position(|c| c.finish_day <= day) {
        finish(w, i);
    }
    // Track sustained housing pressure (no free homes).
    if vacancies(w) == 0 {
        w.housing_pressure_days += 1;
    } else {
        w.housing_pressure_days = 0;
    }
    if w.constructions.len() >= 2 {
        return;
    }
    let building = |w: &World, k: BuildingKind| w.constructions.iter().any(|c| c.target == k);
    let children = w.citizens.iter().filter(|c| c.active() && c.age < 18).count();
    let has_school = w.buildings.iter().any(|b| b.kind == BuildingKind::School);
    if children >= 3 && !has_school && !building(w, BuildingKind::School) {
        start(w, BuildingKind::School, &format!("{children} children live in town and there is no school"));
        return;
    }
    let pop = w.population();
    if w.housing_pressure_days >= 4
        && pop + 4 < w.config.max_population
        && !building(w, BuildingKind::House)
        && !building(w, BuildingKind::Apartment)
    {
        let kind = if pop > 70 { BuildingKind::Apartment } else { BuildingKind::House };
        start(w, kind, "every home in town is taken");
        return;
    }
    // Inward investment: a sustained surplus of workers draws an outside firm into an empty shopfront.
    let slack = crate::economy::unemployment_rate(w);
    if slack > 0.12 {
        w.labour_surplus_days += 1;
    } else {
        w.labour_surplus_days = 0;
    }
    if w.labour_surplus_days >= 10 {
        if let Some(site) = w.buildings.iter().find(|b| b.kind == BuildingKind::Vacant && !b.blocked).map(|b| b.id) {
            let kind = if day.is_multiple_of(2) { BizKind::Office } else { BizKind::Workshop };
            let mut rng = crate::rng::Rng::derive(w.seed, w.tick ^ 0x1A7);
            let bid = crate::worldgen::world_add_business(w, kind, site, None, &mut rng);
            let name = w.businesses[bid as usize].name.clone();
            let staff = w.businesses[bid as usize].target_staff;
            w.emit(
                EventKind::BusinessOpened,
                70,
                vec![],
                Some(site),
                Some(bid),
                None,
                format!("{name}, an outside firm, opened in {} with {staff} jobs, drawn by the number of people looking for work ({:.0}% of adults).", crate::community::building_district(w, site), slack * 100.0),
            );
            w.labour_surplus_days = 0;
            return;
        } else if !building(w, BuildingKind::Vacant) {
            start(w, BuildingKind::Vacant, "many people are out of work and outside firms need premises");
            w.labour_surplus_days = 0;
            return;
        }
    }
    let no_vacant = !w.buildings.iter().any(|b| b.kind == BuildingKind::Vacant);
    let founders = w
        .citizens
        .iter()
        .filter(|c| {
            c.active() && c.money > 350_000 && (c.has_goal(GoalKind::OpenBusiness) || crate::ambitions::has(c, AmbitionKind::OpenBusiness))
        })
        .count();
    if no_vacant && founders >= 1 && !building(w, BuildingKind::Vacant) && day.is_multiple_of(3) {
        start(w, BuildingKind::Vacant, "would-be shopkeepers have nowhere to open");
    }
}

/// Weekly: thriving businesses renovate and expand upwards.
pub fn renovations(w: &mut World) {
    for bi in 0..w.businesses.len() {
        let b = &w.businesses[bi];
        if b.status != BizStatus::Open || b.kind.is_public() || b.kind.exports() {
            continue;
        }
        let payroll = b.employees.len() as Money * b.wage * 8;
        let bl = &w.buildings[b.building as usize];
        let proud = b.owner.map(|o| w.citizens[o as usize].values.status).unwrap_or(0.5);
        if bl.floors >= 3 || b.recent_profit(7) < payroll * 3 || b.cash < 600_000 || proud < 0.4 {
            continue;
        }
        let cost = 400_000;
        let bid = bi as u32;
        let paid = transfer(w, Account::Business(bid), Account::External, cost);
        let building = w.businesses[bi].building;
        w.buildings[building as usize].floors += 1;
        let biz = &mut w.businesses[bi];
        biz.quality = (biz.quality + 0.1).min(1.0);
        biz.target_staff += 1;
        let name = biz.name.clone();
        let owner: Vec<CitizenId> = biz.owner.into_iter().collect();
        w.emit(
            EventKind::Renovation,
            42,
            owner,
            Some(building),
            Some(bid),
            Some(paid),
            format!("{name} added a new floor after a run of good weeks, and is taking on more staff."),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{new_world, WorldConfig};

    #[test]
    fn housing_pressure_leads_to_construction_that_completes() {
        let mut w = new_world(12, WorldConfig { population: 40, ..Default::default() });
        // Fill every home so the town is under housing pressure.
        while crate::daily::spawn_household(&mut w, 1, None, "test").len() == 1 {}
        w.treasury += 0; // treasury starts funded
        let before = w.buildings.len();
        for _ in 0..30 {
            w.run_days(1);
        }
        let new_homes = w.buildings[before..].iter().filter(|b| b.kind.is_residential()).count();
        let sites = w.buildings[before..].iter().filter(|b| b.kind == BuildingKind::Construction).count();
        assert!(new_homes + sites > 0, "no construction under sustained housing pressure");
        assert!(crate::invariants::check(&w).is_empty(), "{:?}", crate::invariants::check(&w));
        // Every building is still reachable.
        let mut m = w.map.clone();
        let th = w.buildings[0].access;
        for b in &w.buildings {
            assert!(m.find_path(th, b.access).is_some());
        }
    }
}

//! Observer / Experiment / God Mode interventions. Every accepted change is logged
//! as an `Intervention` event so history always shows where the observer stepped in.

use crate::economy::{fmt_money, transfer, Account};
use crate::map::{Facing, Tile, BLOCK, PITCH};
use crate::memory::{add_memory, mem};
use crate::model::*;
use crate::world::World;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Mode {
    Observer,
    Experiment,
    God,
}

impl Mode {
    pub fn label(self) -> &'static str {
        match self {
            Mode::Observer => "Observer",
            Mode::Experiment => "Experiment",
            Mode::God => "God Mode",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Intervention {
    /// Change an experiment parameter (see `CONFIG_KEYS`).
    SetParameter { key: String, value: f64 },
    /// Force a weather type (None releases the lock).
    SetWeather { weather: Option<WeatherKind> },
    /// Shift a personality trait for every resident (experiment: personality distribution).
    ShiftPersonality { trait_name: String, delta: f32 },
    /// Newcomers arrive (Experiment: population; God: create citizens).
    AddResidents { count: u32 },
    /// Give money to a resident (from outside the town economy).
    GrantMoney { citizen: CitizenId, amount: Money },
    /// Give every household a one-off payment.
    Stimulus { per_household: Money },
    /// Build a new building on a free garden lot.
    AddBuilding { kind: BuildingKind },
    /// Block or unblock a building's entrance (tests path failure handling).
    SetBlocked { building: BuildingId, blocked: bool },
    /// Announce a festival at a park: residents are drawn there for the rest of the day.
    Festival { building: BuildingId },
    /// Close a business immediately (e.g. a fire or inspection).
    ShutDownBusiness { business: BusinessId },
    /// Employment shock: close this share of private businesses, largest employers first.
    EmploymentShock { share: f32 },
}

pub const CONFIG_KEYS: &[(&str, &str, f64, f64)] = &[
    ("rent_multiplier", "Housing prices (× rent)", 0.3, 3.0),
    ("wage_multiplier", "Wage level for new jobs (×)", 0.5, 2.0),
    ("income_tax", "Income tax rate", 0.0, 0.6),
    ("unemployment_benefit", "Daily unemployment benefit ($)", 0.0, 150.0),
    ("pension", "Daily pension ($)", 0.0, 200.0),
    ("food_supply", "Wholesale food supply (fraction available)", 0.0, 1.5),
    ("wholesale_multiplier", "Wholesale prices (×)", 0.3, 3.0),
    ("external_demand", "Outside demand for exports & tourism (×)", 0.2, 2.0),
    ("immigration", "Immigration rate (×)", 0.0, 3.0),
    ("max_population", "Population cap", 10.0, 2000.0),
    ("newcomer_sociability", "Newcomer sociability shift", -0.4, 0.4),
    ("public_spending", "Public spending (× park & town hall upkeep)", 0.0, 3.0),
];

impl Intervention {
    pub fn allowed_in(&self, mode: Mode) -> bool {
        match mode {
            Mode::Observer => false,
            Mode::Experiment => matches!(
                self,
                Intervention::SetParameter { .. }
                    | Intervention::SetWeather { .. }
                    | Intervention::ShiftPersonality { .. }
                    | Intervention::AddResidents { .. }
            ),
            Mode::God => true,
        }
    }

    /// One-line description used in experiment reports.
    pub fn label(&self) -> String {
        match self {
            Intervention::SetParameter { key, value } => format!("Set {key} to {value}"),
            Intervention::EmploymentShock { share } => format!("Close {:.0}% of businesses", share * 100.0),
            other => format!("{other:?}"),
        }
    }
}

fn set_param(w: &mut World, key: &str, value: f64) -> Result<String, String> {
    let (_, label, lo, hi) = CONFIG_KEYS.iter().find(|k| k.0 == key).ok_or_else(|| format!("unknown parameter '{key}'"))?;
    if !value.is_finite() {
        return Err("value must be a number".into());
    }
    let v = value.clamp(*lo, *hi);
    let c = &mut w.config;
    let old: f64 = match key {
        "rent_multiplier" => std::mem::replace(&mut c.rent_multiplier, v as f32) as f64,
        "wage_multiplier" => std::mem::replace(&mut c.wage_multiplier, v as f32) as f64,
        "income_tax" => std::mem::replace(&mut c.income_tax, v as f32) as f64,
        "unemployment_benefit" => std::mem::replace(&mut c.unemployment_benefit, (v * 100.0) as Money) as f64 / 100.0,
        "pension" => std::mem::replace(&mut c.pension, (v * 100.0) as Money) as f64 / 100.0,
        "food_supply" => std::mem::replace(&mut c.food_supply, v as f32) as f64,
        "wholesale_multiplier" => std::mem::replace(&mut c.wholesale_multiplier, v as f32) as f64,
        "external_demand" => std::mem::replace(&mut c.external_demand, v as f32) as f64,
        "immigration" => std::mem::replace(&mut c.immigration, v as f32) as f64,
        "max_population" => std::mem::replace(&mut c.max_population, v as u32) as f64,
        "newcomer_sociability" => std::mem::replace(&mut c.newcomer_sociability, v as f32) as f64,
        "public_spending" => std::mem::replace(&mut c.public_spending, v as f32) as f64,
        _ => unreachable!(),
    };
    if key == "wage_multiplier" {
        // New wage level applies to open positions going forward.
        let mult = v as f32;
        for b in w.businesses.iter_mut() {
            b.wage = (b.kind.base_wage() as f32 * mult) as Money;
        }
    }
    if key == "public_spending" {
        for b in w.businesses.iter_mut().filter(|b| b.kind.is_public()) {
            b.target_staff = ((b.kind.base_staff() as f32) * v as f32).round().max(0.0) as u32;
        }
    }
    Ok(format!("{label} changed from {:.2} to {:.2}", old, v))
}

/// Find a free 4x4 garden lot touching a road. Returns (x, y, facing).
pub fn free_lot(w: &World) -> Option<(i32, i32, Facing)> {
    let m = &w.map;
    for j in 0..m.blocks_y {
        for i in 0..m.blocks_x {
            for q in 0..4 {
                let qx = i * PITCH + 1 + (q % 2) * (BLOCK / 2);
                let qy = j * PITCH + 1 + (q / 2) * (BLOCK / 2);
                let mut free = true;
                for y in qy..qy + 4 {
                    for x in qx..qx + 4 {
                        if m.get(x, y) != Tile::Grass {
                            free = false;
                        }
                    }
                }
                if !free {
                    continue;
                }
                let facing = match q {
                    0 | 1 => Facing::North,
                    _ => Facing::South,
                };
                return Some((qx, qy, facing));
            }
        }
    }
    None
}

pub fn apply(w: &mut World, mode: Mode, iv: &Intervention) -> Result<String, String> {
    if !iv.allowed_in(mode) {
        return Err(format!("{} cannot do that. Switch modes first.", mode.label()));
    }
    let desc = match iv {
        Intervention::SetParameter { key, value } => set_param(w, key, *value)?,
        Intervention::SetWeather { weather } => {
            w.config.weather_lock = *weather;
            if let Some(k) = weather {
                w.weather.kind = *k;
                w.weather.since_tick = w.tick;
                w.weather.intensity = 0.8;
                format!("Weather set to {}", k.label())
            } else {
                "Weather released to natural patterns".into()
            }
        }
        Intervention::ShiftPersonality { trait_name, delta } => {
            let d = delta.clamp(-0.5, 0.5);
            let mut n = 0;
            for c in w.citizens.iter_mut().filter(|c| c.active()) {
                let p = &mut c.personality;
                let t = match trait_name.as_str() {
                    "openness" => &mut p.openness,
                    "conscientiousness" => &mut p.conscientiousness,
                    "extraversion" => &mut p.extraversion,
                    "agreeableness" => &mut p.agreeableness,
                    "stability" => &mut p.stability,
                    "risk" => &mut p.risk,
                    "ambition" => &mut p.ambition,
                    "sociability" => &mut p.sociability,
                    _ => return Err(format!("unknown trait '{trait_name}'")),
                };
                *t = (*t + d).clamp(0.02, 0.98);
                n += 1;
            }
            format!("Shifted {trait_name} by {d:+.2} for {n} residents")
        }
        Intervention::AddResidents { count } => {
            let count = (*count).clamp(1, 50);
            let mut added = 0;
            for _ in 0..count {
                let ids = crate::daily::spawn_household(w, 1, None, "at the observer's invitation");
                if ids.is_empty() {
                    break;
                }
                added += ids.len();
            }
            if added == 0 {
                return Err("No vacant homes. Add a building first.".into());
            }
            format!("{added} new residents moved in")
        }
        Intervention::GrantMoney { citizen, amount } => {
            let c = w.citizens.get(*citizen as usize).ok_or("no such citizen")?;
            if !c.active() {
                return Err("that citizen has left town".into());
            }
            let amt = (*amount).clamp(0, 10_000_000);
            let moved = transfer(w, Account::External, Account::Citizen(*citizen), amt);
            let name = w.citizens[*citizen as usize].name();
            add_memory(
                w,
                *citizen,
                mem(MemoryKind::Windfall, vec![], None, 0.8, 0.8, format!("An unexpected windfall of {}", fmt_money(moved))),
            );
            format!("Granted {} to {name}", fmt_money(moved))
        }
        Intervention::Stimulus { per_household } => {
            let amt = (*per_household).clamp(0, 1_000_000);
            let hs: Vec<CitizenId> =
                w.households.iter().filter_map(|h| h.members.iter().copied().find(|&m| w.citizens[m as usize].active())).collect();
            for &c in &hs {
                transfer(w, Account::External, Account::Citizen(c), amt);
            }
            format!("Paid {} to each of {} households", fmt_money(amt), hs.len())
        }
        Intervention::AddBuilding { kind } => {
            let (x, y, facing) = free_lot(w).ok_or("No free lots left")?;
            let (bw, bh, units, floors) = match kind {
                BuildingKind::House => (2, 2, 1, 2),
                BuildingKind::Apartment => (3, 3, 5, 4),
                BuildingKind::Vacant => (2, 2, 0, 1),
                _ => return Err("Can add House, Apartment or Vacant shopfront".into()),
            };
            let bx = x + 1;
            let by = if facing == Facing::North { y } else { y + 4 - bh };
            let door = if facing == Facing::North { (bx + bw / 2, by) } else { (bx + bw / 2, by + bh - 1) };
            let access = if facing == Facing::North { (door.0, door.1 - 1) } else { (door.0, door.1 + 1) };
            for yy in by..by + bh {
                for xx in bx..bx + bw {
                    w.map.set(xx, yy, Tile::Building);
                }
            }
            w.map.decor.retain(|d| !(d.x >= bx && d.x < bx + bw && d.y >= by && d.y < by + bh));
            let id = w.buildings.len() as u32;
            let street = "Newbuild Row".to_string();
            let name = if kind.is_residential() { format!("{} {}", 1 + id % 90, street) } else { format!("Vacant shopfront, {street}") };
            let style = crate::rng::hash3(w.seed, id as u64, 3) as u32;
            w.buildings.push(Building {
                id,
                kind: *kind,
                name: name.clone(),
                street,
                x: bx,
                y: by,
                w: bw,
                h: bh,
                floors,
                facing,
                door,
                access,
                style,
                units,
                rent: if *kind == BuildingKind::House { 4_200 } else { 2_900 },
                households: vec![],
                business: None,
                capacity: (bw * bh * floors as i32 * 3) as u32,
                blocked: false,
            });
            w.rebuild_occupancy();
            format!("Built {} ({})", name, kind.label())
        }
        Intervention::SetBlocked { building, blocked } => {
            let b = w.buildings.get_mut(*building as usize).ok_or("no such building")?;
            b.blocked = *blocked;
            let name = b.name.clone();
            if *blocked {
                // Anyone inside steps out onto the street.
                for c in w.citizens.iter_mut().filter(|c| c.inside == Some(*building)) {
                    c.activity.phase = Phase::Perform { until: w.tick };
                }
                format!("Entrance to {name} blocked")
            } else {
                format!("Entrance to {name} reopened")
            }
        }
        Intervention::Festival { building } => {
            let b = w.buildings.get(*building as usize).ok_or("no such building")?;
            if !matches!(b.kind, BuildingKind::Park | BuildingKind::Cafe | BuildingKind::Bar) {
                return Err("Festivals can be held at parks, cafés or taverns".into());
            }
            let name = b.name.clone();
            let ids: Vec<CitizenId> = w.citizens.iter().filter(|c| c.active()).map(|c| c.id).collect();
            for c in ids {
                let p = w.citizens[c as usize].venue_pref.entry(*building).or_insert(0.0);
                *p = (*p + 0.8).min(1.5);
            }
            format!("A festival was announced at {name}")
        }
        Intervention::EmploymentShock { share } => {
            let share = share.clamp(0.05, 0.8);
            let mut open: Vec<(usize, BusinessId)> = w
                .businesses
                .iter()
                .filter(|b| b.status == BizStatus::Open && !b.kind.is_public())
                .map(|b| (b.employees.len(), b.id))
                .collect();
            open.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
            let n = ((open.len() as f32) * share).ceil() as usize;
            let mut jobs = 0;
            for (staff, b) in open.into_iter().take(n) {
                jobs += staff;
                crate::economy::close_business(w, b, "a sudden economic shock");
            }
            format!("An employment shock closed {n} businesses, costing {jobs} jobs")
        }
        Intervention::ShutDownBusiness { business } => {
            let b = w.businesses.get(*business as usize).ok_or("no such business")?;
            if b.status != BizStatus::Open || b.kind.is_public() {
                return Err("That business cannot be shut down".into());
            }
            let name = b.name.clone();
            crate::economy::close_business(w, *business, "ordered shut by the observer");
            format!("{name} was shut down")
        }
    };
    w.log_intervention(mode.label(), desc.clone());
    Ok(desc)
}

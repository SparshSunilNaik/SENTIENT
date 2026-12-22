//! A small, conservative local economy. All money moves through `transfer`, so the
//! sum over citizens, businesses, the treasury and the external sector is constant.

use crate::memory::{add_memory, mem};
use crate::model::*;
use crate::time::{Clock, TICKS_PER_DAY};
use crate::world::World;

pub const RETIREMENT_AGE: u32 = 66;
/// Value an hour of exported work earns from the outside economy (cents).
fn export_rate(kind: BizKind) -> Money {
    match kind {
        BizKind::Office => 3_300,
        BizKind::Workshop => 2_800,
        _ => 0,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Account {
    Citizen(CitizenId),
    Business(BusinessId),
    Treasury,
    External,
}

pub fn balance(w: &World, a: Account) -> Money {
    match a {
        Account::Citizen(c) => w.citizens[c as usize].money,
        Account::Business(b) => w.businesses[b as usize].cash,
        Account::Treasury => w.treasury,
        Account::External => w.external,
    }
}

fn slot(w: &mut World, a: Account) -> &mut Money {
    match a {
        Account::Citizen(c) => &mut w.citizens[c as usize].money,
        Account::Business(b) => &mut w.businesses[b as usize].cash,
        Account::Treasury => &mut w.treasury,
        Account::External => &mut w.external,
    }
}

/// Move up to `amount` from `from` to `to`, never overdrawing. Returns the amount moved.
pub fn transfer(w: &mut World, from: Account, to: Account, amount: Money) -> Money {
    if amount <= 0 || from == to {
        return 0;
    }
    let available = balance(w, from).max(0);
    let moved = amount.min(available);
    *slot(w, from) -= moved;
    *slot(w, to) += moved;
    moved
}

/// Move exactly `amount` or nothing.
pub fn pay_exact(w: &mut World, from: Account, to: Account, amount: Money) -> bool {
    if amount < 0 || balance(w, from) < amount {
        return false;
    }
    transfer(w, from, to, amount);
    true
}

pub fn fmt_money(m: Money) -> String {
    let neg = m < 0;
    let d = m.abs() / 100;
    let s = d.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    format!("{}${}", if neg { "-" } else { "" }, out)
}

pub fn shift_for(kind: BizKind, slot: usize) -> (u32, u32) {
    let (o, c) = kind.hours();
    match kind {
        BizKind::Park => (8 * 60, 16 * 60),
        _ if c - o > 9 * 60 => {
            if slot.is_multiple_of(2) {
                (o, o + 8 * 60)
            } else {
                (c - 8 * 60, c)
            }
        }
        _ => (o, c),
    }
}

pub fn assign_job(w: &mut World, cid: CitizenId, bid: BusinessId, manager: bool) {
    let day = w.tick / TICKS_PER_DAY;
    let b = &w.businesses[bid as usize];
    let slot = b.employees.len();
    let (s, e) = shift_for(b.kind, slot);
    let mut wage = b.wage;
    if manager {
        wage = wage * 13 / 10;
    }
    let title = b.kind.job_title(manager).to_string();
    let c = &mut w.citizens[cid as usize];
    c.job = Some(Job {
        business: bid,
        title,
        wage,
        hired_day: day,
        shift_start: s,
        shift_end: e,
        absences: 0,
        shifts_worked: 0,
        worked_today: false,
        minutes_today: 0,
        manager,
        level: 0,
        last_promotion_day: day,
    });
    c.days_unemployed = 0;
    c.goals.retain(|g| g.kind != GoalKind::FindJob);
    let b = &mut w.businesses[bid as usize];
    if !b.employees.contains(&cid) {
        b.employees.push(cid);
    }
    b.applicants.retain(|&a| a != cid);
}

/// Remove a citizen from their job (no event). Returns the business id they left.
pub fn release_job(w: &mut World, cid: CitizenId) -> Option<BusinessId> {
    let job = w.citizens[cid as usize].job.take()?;
    let b = &mut w.businesses[job.business as usize];
    b.employees.retain(|&e| e != cid);
    // Pay out minutes already worked today so earned wages are never lost.
    let earned = job.minutes_today as i64 * job.wage / 60;
    let src = if b.kind.is_public() { Account::Treasury } else { Account::Business(job.business) };
    pay_wage(w, src, cid, earned);
    Some(job.business)
}

fn pay_wage(w: &mut World, src: Account, cid: CitizenId, gross: Money) -> Money {
    let paid = transfer(w, src, Account::Citizen(cid), gross);
    let tax = (paid as f32 * w.config.income_tax) as Money;
    transfer(w, Account::Citizen(cid), Account::Treasury, tax);
    paid
}

/// Per-tick economic housekeeping: restocking at opening and morning hiring.
pub fn on_tick(w: &mut World, clock: &Clock) {
    if clock.minute != 0 && clock.minute != 30 {
        return;
    }
    for bi in 0..w.businesses.len() {
        let (open, _) = w.businesses[bi].kind.hours();
        if w.businesses[bi].status == BizStatus::Open && open == clock.minute_of_day.saturating_sub(30) {
            restock(w, bi as u32);
        }
    }
    if clock.minute_of_day == 7 * 60 {
        hiring_round(w);
    }
    if clock.minute == 0 {
        visitor_sales(w, clock);
    }
}

/// Visitors from outside town buy from open shops each hour. Paid by the external sector.
fn visitor_sales(w: &mut World, clock: &Clock) {
    let weather = 1.0 - w.weather.kind.outdoor_penalty() * 0.5;
    for bi in 0..w.businesses.len() {
        let b = &w.businesses[bi];
        let base = b.kind.visitor_demand();
        if base <= 0.0 || !b.is_open_at(clock.minute_of_day, clock.is_weekend()) || b.stock <= 0 {
            continue;
        }
        if w.buildings[b.building as usize].blocked || !staffed_now(w, bi as u32) {
            continue;
        }
        let (o, c) = b.kind.hours();
        let hours = ((c - o) / 60).max(1) as f32;
        let price_ratio = b.price as f32 / b.kind.base_price().max(1) as f32;
        let staffing = (b.employees.len() as f32 / b.target_staff.max(1) as f32).min(1.0);
        let expected = base / hours
            * w.config.external_demand
            * w.climate
            * weather
            * (0.4 + b.quality * 0.9)
            * (0.3 + 0.7 * staffing)
            * (1.6 - 0.6 * price_ratio).clamp(0.2, 1.5);
        let whole = expected.floor();
        let n = whole as i32 + if w.rng.chance(expected - whole) { 1 } else { 0 };
        let n = n.min(b.stock);
        if n <= 0 {
            continue;
        }
        let revenue = n as Money * b.price;
        let got = transfer(w, Account::External, Account::Business(bi as u32), revenue);
        let b = &mut w.businesses[bi];
        b.stock -= n;
        b.today.revenue += got;
        b.today.visitors += n as u32;
        b.today.units += n as u32;
    }
}

fn restock(w: &mut World, bid: BusinessId) {
    let b = &w.businesses[bid as usize];
    if !(b.kind.sells_meals() || b.kind.sells_groceries() || b.kind == BizKind::Bookstore) {
        return;
    }
    let recent: u32 = b.history.iter().rev().take(3).map(|d| d.units).sum::<u32>();
    let avg = if b.history.is_empty() { b.kind.visitor_demand() + 20.0 } else { recent as f32 / b.history.len().min(3) as f32 };
    let target = ((avg + 6.0) * 1.25) as i32;
    let need = (target - b.stock).max(0);
    let supply = (need as f32 * w.config.food_supply.clamp(0.0, 2.0)) as i32;
    let unit_cost = ((b.price as f32 * 0.42) * w.config.wholesale_multiplier) as Money;
    let unit_cost = unit_cost.max(1);
    let affordable = (b.cash / unit_cost).max(0) as i32;
    let units = supply.min(affordable);
    if units <= 0 {
        return;
    }
    let cost = units as Money * unit_cost;
    let moved = transfer(w, Account::Business(bid), Account::External, cost);
    let b = &mut w.businesses[bid as usize];
    b.stock += (moved / unit_cost) as i32;
    b.today.supplies += moved;
}

/// Whether someone is behind the counter right now.
pub fn staffed_now(w: &World, bid: BusinessId) -> bool {
    let b = &w.businesses[bid as usize];
    b.employees.iter().any(|&e| {
        let c = &w.citizens[e as usize];
        c.inside == Some(b.building) && c.activity.kind == ActionKind::Work && matches!(c.activity.phase, Phase::Perform { .. })
    })
}

/// Citizen buys `units` from a business. Returns units actually bought.
pub fn purchase(w: &mut World, cid: CitizenId, bid: BusinessId, units: i32) -> i32 {
    let b = &w.businesses[bid as usize];
    if b.status != BizStatus::Open || units <= 0 || !staffed_now(w, bid) {
        return 0;
    }
    let price = b.price.max(1);
    let affordable = (w.citizens[cid as usize].money / price) as i32;
    let n = units.min(b.stock).min(affordable);
    if n <= 0 {
        return 0;
    }
    let cost = n as Money * price;
    if !pay_exact(w, Account::Citizen(cid), Account::Business(bid), cost) {
        return 0;
    }
    let b = &mut w.businesses[bid as usize];
    b.stock -= n;
    b.today.revenue += cost;
    b.today.customers += 1;
    b.today.units += n as u32;
    n
}

/// End-of-day economic settlement.
pub fn daily(w: &mut World) {
    let day = w.tick / TICKS_PER_DAY;
    // Business climate drifts slowly.
    let drift = w.rng.normalish() * 0.02;
    w.climate = (w.climate + drift + (1.0 - w.climate) * 0.05).clamp(0.6, 1.4);

    // --- exports & payroll
    for bi in 0..w.businesses.len() {
        let bid = bi as u32;
        if w.businesses[bi].status != BizStatus::Open {
            continue;
        }
        let kind = w.businesses[bi].kind;
        if kind.exports() {
            let staff = &w.businesses[bi].employees;
            let skill =
                if staff.is_empty() { 0.5 } else { staff.iter().map(|&c| w.citizens[c as usize].skill).sum::<f32>() / staff.len() as f32 };
            let hours = w.businesses[bi].hours_worked_today;
            let rev = (hours * export_rate(kind) as f32 * w.config.external_demand * w.climate * (0.6 + 0.8 * skill)) as Money;
            let got = transfer(w, Account::External, Account::Business(bid), rev);
            w.businesses[bi].today.revenue += got;
        }
        let staff = w.businesses[bi].employees.clone();
        let src = if kind.is_public() { Account::Treasury } else { Account::Business(bid) };
        let mut owed: Vec<(CitizenId, Money)> = Vec::new();
        for &cid in &staff {
            if let Some(j) = &w.citizens[cid as usize].job {
                owed.push((cid, j.minutes_today as i64 * j.wage / 60));
            }
        }
        let total: Money = owed.iter().map(|o| o.1).sum();
        let available = balance(w, src).max(0);
        let short = total > available;
        let mut paid_total = 0;
        for (cid, gross) in owed {
            let pay = if short && total > 0 { (gross as i128 * available as i128 / total as i128) as Money } else { gross };
            paid_total += pay_wage(w, src, cid, pay);
            if short && gross > 0 {
                let name = w.businesses[bi].name.clone();
                let owner = w.businesses[bi].owner;
                let mut parts = vec![];
                if let Some(o) = owner {
                    parts.push(o);
                }
                add_memory(
                    w,
                    cid,
                    mem(
                        MemoryKind::UnpaidWages,
                        parts,
                        Some(w.businesses[bi].building),
                        -0.5,
                        0.55,
                        format!("{name} could not pay my full wages"),
                    ),
                );
                w.citizens[cid as usize].job_satisfaction -= 0.12;
            }
        }
        w.businesses[bi].today.wages += paid_total;
        if short && total > 0 {
            let name = w.businesses[bi].name.clone();
            let b = w.businesses[bi].building;
            w.emit(
                EventKind::WagesUnpaid,
                50,
                staff.clone(),
                Some(b),
                Some(bid),
                Some(total - paid_total),
                format!("{name} fell short on payroll, leaving {} in unpaid wages.", fmt_money(total - paid_total)),
            );
        }
    }

    // --- benefits & pensions (paid before rent is due)
    let ids: Vec<CitizenId> = w.citizens.iter().filter(|c| c.active()).map(|c| c.id).collect();
    for cid in ids {
        let c = &w.citizens[cid as usize];
        if c.retired {
            let p = w.config.pension;
            transfer(w, Account::Treasury, Account::Citizen(cid), p);
        } else if c.job.is_none() {
            let p = w.config.unemployment_benefit;
            transfer(w, Account::Treasury, Account::Citizen(cid), p);
        }
    }
    // --- rent
    let rent_mult = w.config.rent_multiplier;
    for hi in 0..w.households.len() {
        let Some(home) = w.households[hi].home else { continue };
        let members: Vec<CitizenId> = w.households[hi]
            .members
            .iter()
            .copied()
            .filter(|&c| w.citizens[c as usize].active() && w.citizens[c as usize].age >= 18)
            .collect();
        if members.is_empty() {
            continue;
        }
        if w.households[hi].owned {
            // Owners pay only upkeep to tradespeople from outside town.
            let upkeep = (w.buildings[home as usize].rent as f32 * rent_mult * 0.12) as Money;
            let payer = members.iter().copied().max_by_key(|&c| (w.citizens[c as usize].money, c)).unwrap();
            transfer(w, Account::Citizen(payer), Account::External, upkeep);
            continue;
        }
        let rent = (w.buildings[home as usize].rent as f32 * rent_mult) as Money;
        let mut due = rent + w.households[hi].arrears;
        // Members contribute in order of wealth; richer members cover poorer ones.
        let mut order = members.clone();
        order.sort_by_key(|&c| (std::cmp::Reverse(w.citizens[c as usize].money), c));
        let share = due / members.len() as Money;
        for &c in &order {
            let keep = 3_000; // keep a small buffer for food when possible
            let want = share.max(0);
            let afford = (w.citizens[c as usize].money - keep).max(0).min(want);
            due -= transfer(w, Account::Citizen(c), Account::Treasury, afford);
        }
        for &c in &order {
            if due <= 0 {
                break;
            }
            let afford = (w.citizens[c as usize].money - 1_000).max(0).min(due);
            due -= transfer(w, Account::Citizen(c), Account::Treasury, afford);
        }
        let h = &mut w.households[hi];
        h.arrears = due.max(0);
        if h.arrears > 0 {
            h.days_in_arrears += 1;
        } else {
            h.days_in_arrears = 0;
        }
    }

    // Park upkeep and town services are purchased from outside.
    let parks = w.businesses.iter().filter(|b| b.kind == BizKind::Park).count() as Money;
    let upkeep = ((parks * 4_000) as f32 * w.config.public_spending) as Money;
    transfer(w, Account::Treasury, Account::External, upkeep);
    // The treasury runs a balanced budget over time: surplus beyond a reserve is spent on outside services.
    let pop = w.population().max(1) as Money;
    let reserve = 250_000 * pop + 4_000_000; // cents
    if w.treasury > reserve {
        let excess = (w.treasury - reserve) / 10;
        transfer(w, Account::Treasury, Account::External, excess);
    }

    // --- business review
    let labour_slack = unemployment_rate(w);
    for bi in 0..w.businesses.len() {
        if w.businesses[bi].status != BizStatus::Open || w.businesses[bi].kind.is_public() {
            continue;
        }
        let bid = bi as u32;
        let mut ledger = std::mem::take(&mut w.businesses[bi].today);
        ledger.day = day.saturating_sub(1);
        let b = &mut w.businesses[bi];
        b.history.push_back(ledger.clone());
        while b.history.len() > 28 {
            b.history.pop_front();
        }
        b.hours_worked_today = 0.0;
        let daily_payroll: Money = b.employees.len() as Money * b.wage * 8;
        let profit7 = b.recent_profit(7);
        // Pricing: shops respond to stock turnover.
        if b.kind.sells_meals() || b.kind.sells_groceries() || b.kind == BizKind::Bookstore {
            let base = b.kind.base_price();
            if b.stock <= 2 && ledger.units > 10 {
                b.price = (b.price * 105 / 100).min(base * 2);
            } else if b.stock as u32 > ledger.units && ledger.units < 20 {
                b.price = (b.price * 97 / 100).max(base * 6 / 10);
            }
        }
        // Quality drifts with staffing.
        let staffing = b.employees.len() as f32 / b.target_staff.max(1) as f32;
        b.quality = (b.quality * 0.95 + 0.05 * (0.3 + 0.6 * staffing.min(1.2))).clamp(0.05, 1.0);
        let in_distress = b.cash < daily_payroll || (b.history.len() >= 5 && profit7 < -daily_payroll * 2);
        if b.kind.exports() {
            let cap = export_cap(b.kind, w.config.external_demand, w.climate, labour_slack);
            if b.target_staff > cap + 1 {
                b.target_staff -= 1;
            }
        }
        if in_distress {
            b.distress_days += 1;
        } else {
            b.distress_days = b.distress_days.saturating_sub(1);
        }
        // Growth: profitable and busy → hire.
        let units_per_staff = ledger.units as f32 / b.employees.len().max(1) as f32;
        let busy = b.kind.exports() || units_per_staff > 25.0;
        let cap =
            if b.kind.exports() { export_cap(b.kind, w.config.external_demand, w.climate, labour_slack) } else { b.kind.base_staff() * 2 };
        if !in_distress && profit7 > daily_payroll && busy && b.target_staff < cap && b.history.len() >= 7 && b.cash > daily_payroll * 10 {
            b.target_staff += 1;
        }
        // Labour market: persistent vacancies push wages up; slack lets them drift down for new hires.
        let unfilled = b.target_staff.saturating_sub(b.employees.len() as u32);
        let base_wage = (b.kind.base_wage() as f32 * w.config.wage_multiplier) as Money;
        if unfilled > 0 && !in_distress {
            b.wage = (b.wage * 104 / 100).min(base_wage * 17 / 10);
        } else if unfilled == 0 && b.wage > base_wage {
            b.wage = (b.wage * 995 / 1000).max(base_wage);
        }
        let new_wage = b.wage;
        let raise_staff: Vec<CitizenId> = if unfilled > 0 { b.employees.clone() } else { vec![] };
        for e in raise_staff {
            if let Some(j) = w.citizens[e as usize].job.as_mut() {
                let target = if j.manager { new_wage * 13 / 10 } else { new_wage };
                if j.wage < target {
                    j.wage = target;
                }
            }
        }
        let b = &w.businesses[bi];
        let distress = b.distress_days;
        let cash = b.cash;
        if distress >= 6 && distress.is_multiple_of(3) && b.employees.len() > 1 {
            layoff_one(w, bid);
        }
        let b = &w.businesses[bi];
        let daily_payroll: Money = b.employees.len() as Money * b.wage * 8;
        let cash = cash.min(b.cash);
        if distress >= 12 && cash < daily_payroll * 2 {
            close_business(w, bid, "mounting losses");
            continue;
        }
        // Profits: owners draw dividends; externally-owned firms remit to head office.
        let b = &w.businesses[bi];
        let reserve = daily_payroll * 14 + 300_000;
        if b.cash > reserve {
            let excess = (b.cash - reserve) / 2;
            let to = match b.owner {
                Some(o) if w.citizens[o as usize].active() => Account::Citizen(o),
                _ => Account::External,
            };
            transfer(w, Account::Business(bid), to, excess);
        }
    }

    // --- reset daily work counters
    for c in w.citizens.iter_mut() {
        if let Some(j) = &mut c.job {
            j.minutes_today = 0;
            j.worked_today = false;
        }
    }
    for b in w.businesses.iter_mut() {
        b.hours_worked_today = 0.0;
        if b.kind.is_public() {
            b.today = DayLedger::default();
        }
    }
}

/// Share of working-age adults (not retired) without a job.
pub fn unemployment_rate(w: &World) -> f32 {
    let mut adults = 0u32;
    let mut idle = 0u32;
    for c in w.citizens.iter().filter(|c| c.active() && c.age >= 18 && !c.retired) {
        adults += 1;
        if c.job.is_none() {
            idle += 1;
        }
    }
    if adults == 0 {
        0.0
    } else {
        idle as f32 / adults as f32
    }
}

/// Export firms can take on more outside contracts when local workers are plentiful.
fn export_cap(kind: BizKind, demand: f32, climate: f32, slack: f32) -> u32 {
    let labour = (1.0 + (slack - 0.06).max(0.0) * 3.0).min(2.0);
    ((kind.base_staff() as f32) * (demand * climate).clamp(0.3, 1.6) * labour).round().max(1.0) as u32
}

fn employee_value(w: &World, bid: BusinessId, cid: CitizenId) -> f32 {
    let c = &w.citizens[cid as usize];
    let j = c.job.as_ref();
    let perf = j.map(|j| j.shifts_worked as f32 - j.absences as f32 * 3.0).unwrap_or(0.0);
    let owner_aff =
        w.businesses[bid as usize].owner.and_then(|o| w.citizens[o as usize].relations.get(&cid)).map(|r| r.affinity).unwrap_or(0.0);
    perf * 0.1 + c.skill + owner_aff * 1.5 + c.reputation * 0.5
}

pub fn layoff_one(w: &mut World, bid: BusinessId) {
    let staff: Vec<CitizenId> = w.businesses[bid as usize]
        .employees
        .iter()
        .copied()
        .filter(|&c| w.citizens[c as usize].job.as_ref().map(|j| !j.manager).unwrap_or(true))
        .collect();
    let Some(&victim) = staff.iter().min_by(|&&a, &&b| {
        employee_value(w, bid, a).partial_cmp(&employee_value(w, bid, b)).unwrap_or(std::cmp::Ordering::Equal).then(a.cmp(&b))
    }) else {
        return;
    };
    let b = &mut w.businesses[bid as usize];
    b.target_staff = b.target_staff.saturating_sub(1).max(1);
    let name = b.name.clone();
    let building = b.building;
    let owner = b.owner;
    release_job(w, victim);
    let vname = w.citizens[victim as usize].name();
    let mut actors = vec![victim];
    if let Some(o) = owner {
        actors.push(o);
    }
    let ev = w.emit(
        EventKind::Layoff,
        50,
        actors.clone(),
        Some(building),
        Some(bid),
        None,
        format!("{vname} was laid off by {name} as the business cut costs."),
    );
    let mut m = mem(MemoryKind::Fired, owner.into_iter().collect(), Some(building), -0.75, 0.8, format!("Laid off from {name}"));
    m.event = Some(ev);
    add_memory(w, victim, m);
    if let Some(o) = owner {
        crate::social::adjust(w, victim, o, -0.15, -0.1, 0.02);
    }
    w.citizens[victim as usize].stress = (w.citizens[victim as usize].stress + 0.2).min(1.0);
}

pub fn fire(w: &mut World, bid: BusinessId, cid: CitizenId, reason: &str) {
    let name = w.businesses[bid as usize].name.clone();
    let building = w.businesses[bid as usize].building;
    let owner = w.businesses[bid as usize].owner;
    release_job(w, cid);
    let vname = w.citizens[cid as usize].name();
    let mut actors = vec![cid];
    if let Some(o) = owner {
        actors.push(o);
    }
    let ev =
        w.emit(EventKind::Fired, 55, actors, Some(building), Some(bid), None, format!("{vname} was dismissed from {name} ({reason})."));
    let mut m =
        mem(MemoryKind::Fired, owner.into_iter().collect(), Some(building), -0.85, 0.85, format!("Dismissed from {name}: {reason}"));
    m.event = Some(ev);
    add_memory(w, cid, m);
    if let Some(o) = owner {
        crate::social::adjust(w, cid, o, -0.25, -0.2, 0.02);
    }
    w.citizens[cid as usize].stress = (w.citizens[cid as usize].stress + 0.25).min(1.0);
}

pub fn close_business(w: &mut World, bid: BusinessId, reason: &str) {
    let day = w.tick / TICKS_PER_DAY;
    let staff = w.businesses[bid as usize].employees.clone();
    for &c in &staff {
        release_job(w, c);
    }
    let b = &mut w.businesses[bid as usize];
    b.status = BizStatus::Closed;
    b.closed_day = Some(day);
    b.target_staff = 0;
    b.applicants.clear();
    let name = b.name.clone();
    let building = b.building;
    let owner = b.owner;
    let founded = b.founded_day;
    let stock = b.stock;
    b.stock = 0;
    let _ = stock;
    // Remaining cash returns to the owner (or outside investors).
    let to = match owner {
        Some(o) if w.citizens[o as usize].active() => Account::Citizen(o),
        _ => Account::External,
    };
    let cash = w.businesses[bid as usize].cash;
    transfer(w, Account::Business(bid), to, cash);
    let bl = &mut w.buildings[building as usize];
    bl.kind = BuildingKind::Vacant;
    bl.business = None;
    bl.name = format!("Former {name}");
    let mut actors: Vec<CitizenId> = owner.into_iter().collect();
    actors.extend(staff.iter().copied().filter(|c| Some(*c) != owner));
    let ev = w.emit(
        EventKind::BusinessClosed,
        78,
        actors,
        Some(building),
        Some(bid),
        Some(cash),
        format!(
            "{name} closed its doors after {} days ({reason}).{}",
            day.saturating_sub(founded),
            match staff.iter().filter(|c| Some(**c) != owner).count() {
                0 => String::new(),
                1 => " One member of staff lost their job.".to_string(),
                n => format!(" {n} staff lost their jobs."),
            }
        ),
    );
    for &c in &staff {
        let is_owner = Some(c) == owner;
        let mut m = if is_owner {
            mem(MemoryKind::BusinessFailed, vec![], Some(building), -0.95, 1.0, format!("My business {name} failed"))
        } else {
            mem(MemoryKind::Fired, owner.into_iter().collect(), Some(building), -0.7, 0.75, format!("Lost my job when {name} closed"))
        };
        m.event = Some(ev);
        add_memory(w, c, m);
        let s = &mut w.citizens[c as usize].stress;
        *s = (*s + if is_owner { 0.4 } else { 0.2 }).min(1.0);
    }
    if let Some(o) = owner {
        if !staff.contains(&o) {
            let mut m = mem(MemoryKind::BusinessFailed, vec![], Some(building), -0.95, 1.0, format!("My business {name} failed"));
            m.event = Some(ev);
            add_memory(w, o, m);
        }
    }
}

/// Businesses pick from their applicants each morning.
pub fn hiring_round(w: &mut World) {
    let today = w.tick / TICKS_PER_DAY;
    for bi in 0..w.businesses.len() {
        let bid = bi as u32;
        loop {
            let b = &w.businesses[bi];
            if b.status != BizStatus::Open || b.employees.len() as u32 >= b.target_staff || b.applicants.is_empty() {
                break;
            }
            let apps: Vec<CitizenId> = b
                .applicants
                .iter()
                .copied()
                .filter(|&c| {
                    let c = &w.citizens[c as usize];
                    // Someone hired earlier this morning (by another business in this same round)
                    // is not poached minutes later.
                    c.active()
                        && !c.retired
                        && c.age >= 18
                        && c.job.as_ref().map(|j| j.business != bid && j.hired_day < today).unwrap_or(true)
                })
                .collect();
            if apps.is_empty() {
                w.businesses[bi].applicants.clear();
                break;
            }
            let score = |c: CitizenId| -> f32 {
                let cit = &w.citizens[c as usize];
                let owner_aff =
                    b.owner.and_then(|o| w.citizens[o as usize].relations.get(&c)).map(|r| r.affinity + r.trust * 0.5).unwrap_or(0.0);
                let staff_aff: f32 = b.employees.iter().filter_map(|&e| w.citizens[e as usize].relations.get(&c)).map(|r| r.affinity).sum();
                let fired_before = cit.memories.iter().any(|m| m.kind == MemoryKind::Fired && m.location == Some(b.building));
                cit.skill + cit.reputation * 0.6 + owner_aff * 0.8 + staff_aff * 0.2 + if cit.vocation == b.kind { 0.3 } else { 0.0 }
                    - if fired_before { 1.0 } else { 0.0 }
            };
            let best = *apps
                .iter()
                .max_by(|&&a, &&b2| score(a).partial_cmp(&score(b2)).unwrap_or(std::cmp::Ordering::Equal).then(b2.cmp(&a)))
                .unwrap();
            hire(w, best, bid);
        }
        w.businesses[bi].applicants.clear();
    }
}

pub fn hire(w: &mut World, cid: CitizenId, bid: BusinessId) {
    let prev = w.citizens[cid as usize].job.as_ref().map(|j| j.business);
    let old_wage = w.citizens[cid as usize].job.as_ref().map(|j| j.wage).unwrap_or(0);
    if let Some(p) = prev {
        let pname = w.businesses[p as usize].name.clone();
        let pbuilding = w.businesses[p as usize].building;
        release_job(w, cid);
        let name = w.citizens[cid as usize].name();
        let ev = w.emit(EventKind::Quit, 35, vec![cid], Some(pbuilding), Some(p), None, format!("{name} left {pname} for a new position."));
        let mut m = mem(MemoryKind::Quit, vec![], Some(pbuilding), 0.1, 0.4, format!("Left {pname} for a better job"));
        m.event = Some(ev);
        add_memory(w, cid, m);
    }
    assign_job(w, cid, bid, false);
    let bname = w.businesses[bid as usize].name.clone();
    let building = w.businesses[bid as usize].building;
    let name = w.citizens[cid as usize].name();
    let wage = w.citizens[cid as usize].job.as_ref().unwrap().wage;
    let title = w.citizens[cid as usize].job.as_ref().unwrap().title.clone();
    let text = if prev.is_some() {
        format!("{name} changed jobs, joining {bname} as {title} ({}/hr, up from {}/hr).", fmt_money(wage), fmt_money(old_wage))
    } else {
        format!("{name} was hired by {bname} as {title}.")
    };
    let importance = if prev.is_some() { 40 } else { 38 };
    let ev = w.emit(EventKind::Hired, importance, vec![cid], Some(building), Some(bid), Some(wage), text);
    let mut m = mem(MemoryKind::Hired, vec![], Some(building), 0.7, 0.7, format!("Got a job at {bname}"));
    m.event = Some(ev);
    add_memory(w, cid, m);
    let c = &mut w.citizens[cid as usize];
    c.stress = (c.stress - 0.15).max(0.0);
    c.job_satisfaction = 0.65;
    c.goals.retain(|g| !matches!(g.kind, GoalKind::FindJob | GoalKind::BetterJob));
}

/// Openings visible on the town hall job board.
pub fn openings(w: &World) -> Vec<BusinessId> {
    w.businesses.iter().filter(|b| b.status == BizStatus::Open && (b.employees.len() as u32) < b.target_staff).map(|b| b.id).collect()
}

/// A citizen at the job board applies for suitable openings.
pub fn apply_for_jobs(w: &mut World, cid: CitizenId) -> usize {
    let c = &w.citizens[cid as usize];
    let cur_wage = c.job.as_ref().map(|j| j.wage).unwrap_or(0);
    let cur_biz = c.job.as_ref().map(|j| j.business);
    // Someone who has retrained wants work in their new field even without a raise.
    let new_field = crate::ambitions::active(c, AmbitionKind::ChangeCareer).filter(|a| a.progress >= 1.0).and_then(|a| a.target_vocation);
    let mut scored: Vec<(f32, BusinessId)> = Vec::new();
    for bid in openings(w) {
        if Some(bid) == cur_biz {
            continue;
        }
        let b = &w.businesses[bid as usize];
        let career_move = new_field == Some(b.kind);
        if cur_wage > 0 && b.wage <= cur_wage * 21 / 20 && !(career_move && b.wage * 10 >= cur_wage * 8) {
            continue; // not worth switching
        }
        let building = &w.buildings[b.building as usize];
        let mut s = b.wage as f32 / 2_000.0 + if c.vocation == b.kind { 0.4 } else { 0.0 } + if career_move { 1.0 } else { 0.0 };
        // Memories about the place and the people there.
        for m in &c.memories {
            if m.location == Some(b.building) {
                s += m.valence * m.strength(w.tick);
            }
        }
        for &e in &b.employees {
            if let Some(r) = c.relations.get(&e) {
                s += r.affinity * 0.3;
                if r.is_rival() {
                    s -= 0.8;
                }
            }
        }
        if let Some(o) = b.owner {
            if let Some(r) = c.relations.get(&o) {
                s += r.affinity * 0.5;
            }
        }
        let _ = building;
        scored.push((s, bid));
    }
    scored.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then(a.1.cmp(&b.1)));
    let n = scored.iter().filter(|s| s.0 > 0.0).take(2).count();
    for (_, bid) in scored.iter().filter(|s| s.0 > 0.0).take(2) {
        let b = &mut w.businesses[*bid as usize];
        if !b.applicants.contains(&cid) {
            b.applicants.push(cid);
        }
    }
    n
}

/// Demand-driven choice of a new business type.
pub fn best_new_business(w: &World, founder: CitizenId) -> BizKind {
    let pop = w.population().max(1) as f32;
    let c = &w.citizens[founder as usize];
    let mut best = (f32::MIN, BizKind::Cafe);
    for k in BizKind::ALL_PRIVATE {
        if k.exports() && c.skill < 0.55 {
            continue;
        }
        let existing = w.businesses.iter().filter(|b| b.kind == k && b.status == BizStatus::Open).count() as f32;
        let ideal = match k {
            BizKind::Grocery => pop / 55.0,
            BizKind::Cafe => pop / 40.0,
            BizKind::Restaurant => pop / 70.0,
            BizKind::Bar => pop / 80.0,
            BizKind::Bakery => pop / 90.0,
            BizKind::Bookstore => pop / 140.0,
            BizKind::Workshop => pop / 55.0,
            BizKind::Office => pop / 40.0,
            _ => 0.0,
        };
        let gap = ideal - existing;
        let s = gap + if c.vocation == k { 0.6 } else { 0.0 } + crate::rng::noise01(w.seed, founder as u64, k as u64) * 0.3;
        if s > best.0 {
            best = (s, k);
        }
    }
    best.1
}

/// Try to open a business for a motivated citizen. Returns the new business id.
pub fn try_open_business(w: &mut World, cid: CitizenId) -> Option<BusinessId> {
    let capital_needed: Money = 350_000;
    let c = &w.citizens[cid as usize];
    if !c.active() || c.retired || c.money < capital_needed + 30_000 {
        return None;
    }
    if c.job.as_ref().map(|j| j.manager).unwrap_or(false) {
        return None;
    }
    let vacant: Vec<BuildingId> = w.buildings.iter().filter(|b| b.kind == BuildingKind::Vacant && !b.blocked).map(|b| b.id).collect();
    if vacant.is_empty() {
        return None;
    }
    // Prefer the vacant lot closest to home.
    let home = w.households[c.household as usize].home.map(|h| w.buildings[h as usize].access).unwrap_or((0, 0));
    let site = *vacant
        .iter()
        .min_by_key(|&&b| {
            let a = w.buildings[b as usize].access;
            ((a.0 - home.0).abs() + (a.1 - home.1).abs(), b)
        })
        .unwrap();
    let kind = best_new_business(w, cid);
    let invest = c.money - 30_000;
    if let Some(prev) = c.job.as_ref().map(|j| j.business) {
        let pname = w.businesses[prev as usize].name.clone();
        let pb = w.businesses[prev as usize].building;
        release_job(w, cid);
        let name = w.citizens[cid as usize].name();
        w.emit(
            EventKind::Quit,
            40,
            vec![cid],
            Some(pb),
            Some(prev),
            None,
            format!("{name} resigned from {pname} to start their own venture."),
        );
    }
    let mut rng = crate::rng::Rng::derive(w.seed, w.tick ^ cid as u64);
    let bid = crate::worldgen::world_add_business(w, kind, site, Some(cid), &mut rng);
    // world_add_business seeds capital from External; a founder-funded business instead
    // returns that to External and takes the founder's investment.
    let seeded = w.businesses[bid as usize].cash;
    transfer(w, Account::Business(bid), Account::External, seeded);
    transfer(w, Account::Citizen(cid), Account::Business(bid), invest);
    w.businesses[bid as usize].target_staff = kind.base_staff().saturating_sub(1).max(1) + 1;
    w.businesses[bid as usize].stock = 0;
    assign_job(w, cid, bid, true);
    let bname = w.businesses[bid as usize].name.clone();
    let name = w.citizens[cid as usize].name();
    let ev = w.emit(
        EventKind::BusinessOpened,
        82,
        vec![cid],
        Some(site),
        Some(bid),
        Some(invest),
        format!(
            "{name} opened {bname}, a new {} on {}, investing {} of their savings.",
            kind.label().to_lowercase(),
            crate::chronicle::street_of(&w.buildings[site as usize]),
            fmt_money(invest)
        ),
    );
    let mut m = mem(MemoryKind::BusinessOpened, vec![], Some(site), 0.95, 1.0, format!("Opened my own business, {bname}"));
    m.event = Some(ev);
    add_memory(w, cid, m);
    let c = &mut w.citizens[cid as usize];
    c.goals.retain(|g| g.kind != GoalKind::OpenBusiness);
    c.job_satisfaction = 0.9;
    restock(w, bid);
    Some(bid)
}

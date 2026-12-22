//! Read-only JSON views of the world for the API and UI. The UI never computes outcomes.

use crate::agents::label_for;
use crate::chronicle::{biography, describe};
use crate::economy::{fmt_money, staffed_now};
use crate::memory::recall;
use crate::model::*;
use crate::time::{daylight, Clock, TICKS_PER_DAY};
use crate::world::World;
use serde_json::{json, Value};

fn clock_json(c: &Clock) -> Value {
    json!({
        "tick": c.tick, "day": c.day, "hour": c.hour, "minute": c.minute,
        "weekday": c.weekday_name(), "season": c.season.name(), "dayOfSeason": c.day_of_season,
        "year": c.year, "label": c.label(), "date": c.date_label(), "minuteOfDay": c.minute_of_day,
    })
}

fn bname(w: &World, b: Option<BuildingId>) -> Option<String> {
    b.and_then(|b| w.buildings.get(b as usize)).map(|b| b.name.clone())
}

pub fn world_static(w: &World) -> Value {
    let tiles: String = w.map.tiles.iter().map(|t| char::from(b'0' + *t as u8)).collect();
    let decor: Vec<Value> = w.map.decor.iter().map(|d| json!([d.x, d.y, format!("{:?}", d.kind)])).collect();
    let buildings: Vec<Value> = w.buildings.iter().map(|b| building_summary(w, b)).collect();
    let citizens: Vec<Value> = w
        .citizens
        .iter()
        .map(|c| {
            let a = &c.appearance;
            json!({
                "id": c.id, "name": c.name(), "first": c.first_name, "age": c.age, "active": c.active(),
                "look": [a.skin, a.hair, a.hair_style, a.top, a.bottom, a.accessory],
                "household": c.household, "occupation": c.occupation(&w.businesses),
            })
        })
        .collect();
    json!({
        "town": w.town, "seed": w.seed.to_string(), "width": w.map.width, "height": w.map.height,
        "tiles": tiles, "decor": decor, "buildings": buildings, "citizens": citizens, "districts": districts(w),
        "schema": w.schema,
    })
}

fn building_summary(w: &World, b: &Building) -> Value {
    let biz = b.business.map(|x| &w.businesses[x as usize]);
    json!({
        "id": b.id, "kind": format!("{:?}", b.kind), "label": b.kind.label(), "name": b.name, "street": b.street,
        "x": b.x, "y": b.y, "w": b.w, "h": b.h, "floors": b.floors, "facing": format!("{:?}", b.facing),
        "door": [b.door.0, b.door.1], "access": [b.access.0, b.access.1], "style": b.style, "units": b.units,
        "business": b.business, "open": biz.map(|z| z.status == BizStatus::Open), "blocked": b.blocked,
        "district": crate::community::building_district(w, b.id),
        "construction": w.constructions.iter().find(|c| c.building == b.id).map(|c| json!({
            "target": format!("{:?}", c.target), "name": c.target_name, "started": c.started_day, "finish": c.finish_day, "reason": c.reason,
        })),
    })
}

/// Compact live frame for the renderer.
pub fn frame(w: &World) -> Value {
    let clock = w.clock();
    let now = w.tick;
    let mut cs: Vec<Value> = Vec::with_capacity(w.citizens.len());
    for c in w.citizens.iter().filter(|c| c.active()) {
        let traveling = matches!(c.activity.phase, Phase::Travel { .. });
        let inside_hidden = !traveling && c.inside.map(|b| w.buildings[b as usize].kind != BuildingKind::Park).unwrap_or(false);
        let mut flags = 0u32;
        if traveling {
            flags |= 1;
        }
        if inside_hidden {
            flags |= 2;
        }
        if now.saturating_sub(c.last_talk) < 4 {
            flags |= 4;
        }
        if c.activity.kind == ActionKind::Sleep && !traveling {
            flags |= 8;
        }
        if c.age < 13 {
            flags |= 16;
        } else if c.age < 18 {
            flags |= 32;
        }
        if c.age >= 70 {
            flags |= 64;
        }
        let mood = ((c.mood + 1.0) * 2.0).round().clamp(0.0, 4.0) as u32;
        cs.push(json!([c.id, c.x, c.y, c.activity.kind.code(), flags, mood, c.inside.map(|b| b as i64).unwrap_or(-1)]));
    }
    let occ: Vec<usize> = w.occupancy.iter().map(|o| o.len()).collect();
    let open: Vec<u8> = w
        .buildings
        .iter()
        .map(|b| match b.business {
            Some(z) => {
                let bz = &w.businesses[z as usize];
                let open = bz.kind == BizKind::Park
                    || (bz.is_open_at(clock.minute_of_day, clock.is_weekend()) && (staffed_now(w, z) || bz.kind.is_public()));
                u8::from(open)
            }
            None => 0,
        })
        .collect();
    let talk: Vec<Value> = w
        .talk_feed
        .iter()
        .rev()
        .take(6)
        .map(|t| json!({"tick": t.tick, "a": t.a, "b": t.b, "building": t.building, "tone": t.tone, "line": t.line}))
        .collect();
    json!({
        "tick": now, "clock": clock_json(&clock), "daylight": daylight(clock.minute_of_day, clock.season),
        "weather": {"kind": w.weather.kind.label(), "temp": w.weather.temperature, "intensity": w.weather.intensity},
        "c": cs, "occ": occ, "open": open, "talk": talk, "pop": w.population(),
        "buildingsVersion": w.buildings.iter().fold(w.buildings.len() as u64, |h, b| h.wrapping_mul(31).wrapping_add(b.kind as u64 * 2 + b.blocked as u64)),
    })
}

fn rel_json(w: &World, id: CitizenId, r: &Relation) -> Value {
    let o = &w.citizens[id as usize];
    json!({
        "id": id, "name": o.name(), "label": r.label(), "familiarity": r.familiarity, "affinity": r.affinity,
        "trust": r.trust, "romance": r.romance, "interactions": r.interactions, "arguments": r.arguments,
        "lastTick": r.last_tick, "active": o.active(),
    })
}

fn event_json(e: &Event) -> Value {
    json!({
        "id": e.id, "tick": e.tick, "day": e.tick / TICKS_PER_DAY, "kind": format!("{:?}", e.kind), "label": e.kind.label(),
        "importance": e.importance, "actors": e.actors, "building": e.building, "business": e.business,
        "amount": e.amount, "text": e.text,
    })
}

pub fn event_value(e: &Event) -> Value {
    event_json(e)
}

pub fn citizen_detail(w: &World, id: CitizenId) -> Option<Value> {
    let c = w.citizens.get(id as usize)?;
    let p = &c.personality;
    let h = &w.households[c.household as usize];
    let mut rels: Vec<(&CitizenId, &Relation)> = c.relations.iter().collect();
    rels.sort_by(|a, b| {
        let s = |r: &Relation| r.familiarity + r.affinity.abs() + if r.bond != Bond::None { 2.0 } else { 0.0 };
        s(b.1).partial_cmp(&s(a.1)).unwrap_or(std::cmp::Ordering::Equal).then(a.0.cmp(b.0))
    });
    let relations: Vec<Value> = rels.iter().take(40).map(|(&o, r)| rel_json(w, o, r)).collect();
    let mut mems: Vec<&Memory> = c.memories.iter().collect();
    mems.sort_by_key(|m| std::cmp::Reverse(m.tick));
    let memories: Vec<Value> = mems
        .iter()
        .map(|m| {
            json!({
                "tick": m.tick, "day": m.tick / TICKS_PER_DAY, "kind": format!("{:?}", m.kind), "summary": m.summary,
                "valence": m.valence, "salience": m.salience, "strength": m.strength(w.tick),
                "participants": m.participants.iter().map(|&p| json!({"id": p, "name": w.citizens[p as usize].name()})).collect::<Vec<_>>(),
                "place": bname(w, m.location), "event": m.event, "recalls": m.recalls,
            })
        })
        .collect();
    let decisions: Vec<Value> = c
        .decisions
        .iter()
        .rev()
        .map(|d| {
            json!({
                "tick": d.tick, "time": Clock::at(d.tick).label(), "chosen": d.chosen.label(), "target": bname(w, d.target), "summary": d.summary,
                "constraints": d.constraints,
                "candidates": d.candidates.iter().map(|k| json!({
                    "action": k.action.label(), "target": bname(w, k.target), "score": k.score,
                    "partner": k.partner.map(|p| w.citizens[p as usize].name()),
                    "factors": k.factors.iter().map(|f| json!([f.name, f.value])).collect::<Vec<_>>(),
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    let timeline: Vec<Value> = c.timeline.iter().rev().filter_map(|e| w.event(*e)).map(event_json).collect();
    let job = c.job.as_ref().map(|j| {
        let b = &w.businesses[j.business as usize];
        json!({
            "business": j.business, "businessName": b.name, "building": b.building, "title": j.title,
            "wage": j.wage, "wageLabel": format!("{}/hr", fmt_money(j.wage)), "since": j.hired_day,
            "shift": format!("{:02}:{:02}–{:02}:{:02}", j.shift_start / 60, j.shift_start % 60, (j.shift_end / 60) % 24, j.shift_end % 60),
            "absences": j.absences, "shiftsWorked": j.shifts_worked, "manager": j.manager,
        })
    });
    let goals: Vec<Value> = c.goals.iter().map(|g| json!({"kind": format!("{:?}", g.kind), "label": g.kind.label(), "priority": g.priority, "progress": g.progress, "since": g.since_day})).collect();
    let commitments: Vec<Value> = c
        .commitments
        .iter()
        .map(|cm| json!({"with": cm.with, "withName": w.citizens[cm.with as usize].name(), "place": bname(w, Some(cm.building)), "at": Clock::at(cm.at_tick).label(), "arrived": cm.arrived}))
        .collect();
    let household: Vec<Value> =
        h.members.iter().filter(|&&m| m != id).map(|&m| json!({"id": m, "name": w.citizens[m as usize].name()})).collect();
    let rent = h.home.map(|b| (w.buildings[b as usize].rent as f32 * w.config.rent_multiplier) as Money).unwrap_or(0);
    let important: Vec<Value> = recall(c, None, None, w.tick, 3).iter().map(|m| json!(m.summary)).collect();
    let a = &c.appearance;
    Some(json!({
        "id": c.id, "name": c.name(), "first": c.first_name, "last": c.last_name, "age": c.age, "active": c.active(),
        "look": [a.skin, a.hair, a.hair_style, a.top, a.bottom, a.accessory],
        "occupation": c.occupation(&w.businesses), "retired": c.retired, "arrivedDay": c.arrived_day,
        "describe": describe(p),
        "personality": {
            "openness": p.openness, "conscientiousness": p.conscientiousness, "extraversion": p.extraversion,
            "agreeableness": p.agreeableness, "stability": p.stability, "risk": p.risk, "ambition": p.ambition, "sociability": p.sociability,
        },
        "needs": {"food": c.needs.food, "energy": c.needs.energy, "social": c.needs.social, "fun": c.needs.fun},
        "mood": c.mood, "stress": c.stress, "reputation": c.reputation, "jobSatisfaction": c.job_satisfaction, "skill": c.skill,
        "vocation": c.vocation.label(),
        "money": c.money, "moneyLabel": fmt_money(c.money),
        "activity": {"label": label_for(c), "kind": format!("{:?}", c.activity.kind), "target": bname(w, c.activity.target), "targetId": c.activity.target,
            "partner": c.activity.partner.map(|p| w.citizens[p as usize].name()), "since": Clock::at(c.activity.started).label()},
        "position": [c.x, c.y], "inside": c.inside, "insideName": bname(w, c.inside),
        "household": {"id": h.id, "name": h.name, "members": household, "home": h.home, "homeName": bname(w, h.home),
            "pantry": h.pantry, "arrears": h.arrears, "rent": rent, "rentLabel": format!("{}/day", fmt_money(rent))},
        "job": job, "goals": goals, "commitments": commitments, "relations": relations, "relationCount": c.relations.len(),
        "memories": memories, "decisions": decisions, "timeline": timeline, "biography": biography(w, id),
        "topOfMind": important, "daysUnemployed": c.days_unemployed, "pathFailures": c.path_failures,
        "status": format!("{:?}", c.status), "stage": crate::lifecycle::stage_label(c.age), "bornDay": c.born_day, "diedDay": c.died_day,
        "values": c.values, "interests": c.interests.iter().map(|i| i.label()).collect::<Vec<_>>(),
        "ambitions": c.ambitions.iter().rev().map(|a| json!({
            "kind": format!("{:?}", a.kind), "label": a.kind.label(), "status": format!("{:?}", a.status), "progress": a.progress,
            "started": a.started_day, "deadline": a.deadline_day, "ended": a.ended_day, "reason": a.reason, "outcome": a.outcome,
            "target": a.target_person.map(|t| w.citizens[t as usize].name()), "targetAmount": a.target_amount,
        })).collect::<Vec<_>>(),
        "beliefs": c.beliefs.iter().rev().map(|b| belief_json(w, b)).collect::<Vec<_>>(),
        "family": family_json(w, c),
        "education": {"level": c.education.level, "schoolDays": c.education.school_days, "graduated": c.education.graduated_day},
        "jobHistory": c.job_history.iter().rev().map(|j| json!({"business": j.business, "name": j.name, "title": j.title, "from": j.from_day, "to": j.to_day, "ended": j.ended})).collect::<Vec<_>>(),
        "homeHistory": c.home_history.iter().rev().map(|h| json!({"building": h.building, "name": h.name, "from": h.from_day, "to": h.to_day})).collect::<Vec<_>>(),
        "clubs": c.clubs.iter().filter_map(|&cl| w.clubs.get(cl as usize)).map(|cl| json!({"id": cl.id, "name": cl.name, "members": cl.members.len(), "venue": w.buildings[cl.venue as usize].name})).collect::<Vec<_>>(),
        "owner": w.households[c.household as usize].owned,
        "budget": {"income": crate::daily::daily_income(w, c), "peak": c.peak_money},
    }))
}

pub fn building_detail(w: &World, id: BuildingId) -> Option<Value> {
    let b = w.buildings.get(id as usize)?;
    let occupants: Vec<Value> = w
        .occupancy
        .get(id as usize)
        .map(|o| {
            o.iter()
                .map(|&c| json!({"id": c, "name": w.citizens[c as usize].name(), "activity": w.citizens[c as usize].activity.kind.label()}))
                .collect()
        })
        .unwrap_or_default();
    let residents: Vec<Value> = b
        .households
        .iter()
        .flat_map(|&h| w.households[h as usize].members.iter())
        .filter(|&&m| w.citizens[m as usize].active())
        .map(|&m| json!({"id": m, "name": w.citizens[m as usize].name()}))
        .collect();
    let business = b.business.map(|z| business_json(w, &w.businesses[z as usize], true));
    let mut v = building_summary(w, b);
    let obj = v.as_object_mut().unwrap();
    obj.insert("occupants".into(), json!(occupants));
    obj.insert("residents".into(), json!(residents));
    obj.insert("businessDetail".into(), json!(business));
    obj.insert("rent".into(), json!((b.rent as f32 * w.config.rent_multiplier) as Money));
    obj.insert("households".into(), json!(b.households.len()));
    let events: Vec<Value> = w.recent_events.iter().rev().filter(|e| e.building == Some(id)).take(15).map(event_json).collect();
    obj.insert("events".into(), json!(events));
    Some(v)
}

/// Why a business is doing well or badly, in plain sentences computed from its books.
pub fn business_explain(w: &World, b: &Business) -> Vec<String> {
    let mut out = Vec::new();
    if b.kind.is_public() {
        out.push("A public service paid for by the town treasury; it does not need to make a profit.".into());
        return out;
    }
    if b.status != BizStatus::Open {
        if let Some(d) = b.closed_day {
            out.push(format!("Closed on day {}.", d + 1));
        }
        return out;
    }
    let h: Vec<&DayLedger> = b.history.iter().rev().take(14).collect();
    if h.len() < 3 {
        out.push("Too new to judge: fewer than three days of trading on record.".into());
        return out;
    }
    let (recent, earlier) = h.split_at(h.len().min(7));
    let avg = |xs: &[&DayLedger], f: &dyn Fn(&DayLedger) -> i64| {
        if xs.is_empty() {
            0.0
        } else {
            xs.iter().map(|d| f(d)).sum::<i64>() as f64 / xs.len() as f64
        }
    };
    let profit = avg(recent, &|d| d.revenue - d.wages - d.supplies);
    let cust_now = avg(recent, &|d| d.customers as i64);
    let cust_before = avg(earlier, &|d| d.customers as i64);
    let visitors = avg(recent, &|d| d.visitors as i64);
    let units = avg(recent, &|d| d.units as i64).max(1.0);
    let wages = avg(recent, &|d| d.wages);
    let revenue = avg(recent, &|d| d.revenue).max(1.0);
    out.push(if profit > 0.0 {
        format!("Making about {} a day over the last week.", fmt_money(profit as Money))
    } else {
        format!("Losing about {} a day over the last week.", fmt_money((-profit) as Money))
    });
    if !earlier.is_empty() && cust_before > 0.0 {
        let ch = (cust_now - cust_before) / cust_before;
        if ch > 0.15 {
            out.push(format!("Busier than the week before: {:.0} local customers a day, up {:.0}%.", cust_now, ch * 100.0));
        } else if ch < -0.15 {
            out.push(format!("Quieter than the week before: {:.0} local customers a day, down {:.0}%.", cust_now, -ch * 100.0));
        }
    }
    if visitors / units > 0.4 {
        out.push(format!("Depends on outside trade: {:.0}% of sales go to visitors.", visitors / units * 100.0));
    }
    if wages / revenue > 0.7 {
        out.push(format!("Wages take {:.0}% of takings.", wages / revenue * 100.0));
    }
    let rivals: Vec<&Business> = w.businesses.iter().filter(|o| o.id != b.id && o.kind == b.kind && o.status == BizStatus::Open).collect();
    if !rivals.is_empty() {
        let their: f64 = rivals.iter().map(|o| o.history.iter().rev().take(7).map(|d| d.customers as f64).sum::<f64>() / 7.0).sum::<f64>()
            / rivals.len() as f64;
        out.push(format!(
            "Competes with {} other {}{}{}.",
            rivals.len(),
            b.kind.label().to_lowercase(),
            if rivals.len() == 1 { "" } else { "s" },
            if their > cust_now * 1.3 {
                ", which draw more customers".to_string()
            } else if cust_now > their * 1.3 {
                ", and draws more customers than they do".to_string()
            } else {
                String::new()
            }
        ));
        let avg_price = rivals.iter().map(|o| o.price as f64).sum::<f64>() / rivals.len() as f64;
        if b.price as f64 > avg_price * 1.15 {
            out.push("Charges more than its competitors.".into());
        } else if (b.price as f64) < avg_price * 0.87 {
            out.push("Undercuts its competitors on price.".into());
        }
    } else {
        out.push(format!("The only {} in town.", b.kind.label().to_lowercase()));
    }
    if b.quality > 0.75 {
        out.push("Known for quality.".into());
    } else if b.quality < 0.35 {
        out.push("Quality has slipped.".into());
    }
    let short = b.target_staff.saturating_sub(b.employees.len() as u32);
    if short > 0 {
        out.push(format!("Short of {short} staff."));
    }
    if b.distress_days > 0 {
        out.push(format!(
            "In trouble for {} day{}; a long run of losses can close it.",
            b.distress_days,
            if b.distress_days == 1 { "" } else { "s" }
        ));
    }
    if profit < 0.0 && b.cash > 0 {
        let days = b.cash as f64 / -profit;
        if days < 60.0 {
            out.push(format!("At this rate its cash lasts about {:.0} more days.", days));
        }
    }
    out
}

pub fn business_json(w: &World, b: &Business, detail: bool) -> Value {
    let hist: Vec<Value> = if detail {
        b.history.iter().map(|d| json!({"day": d.day, "revenue": d.revenue, "wages": d.wages, "supplies": d.supplies, "customers": d.customers, "visitors": d.visitors, "units": d.units})).collect()
    } else {
        vec![]
    };
    let staff: Vec<Value> = b.employees.iter().map(|&e| json!({"id": e, "name": w.citizens[e as usize].name(), "title": w.citizens[e as usize].job.as_ref().map(|j| j.title.clone())})).collect();
    json!({
        "id": b.id, "name": b.name, "kind": b.kind.label(), "building": b.building, "status": format!("{:?}", b.status),
        "owner": b.owner.map(|o| json!({"id": o, "name": w.citizens[o as usize].name()})), "founded": b.founded_day, "closed": b.closed_day,
        "cash": b.cash, "stock": b.stock, "price": b.price, "wage": b.wage, "staff": staff, "targetStaff": b.target_staff,
        "openings": b.target_staff.saturating_sub(b.employees.len() as u32), "quality": b.quality, "distress": b.distress_days,
        "profit7": b.recent_profit(7), "history": hist, "public": b.kind.is_public(),
        "explain": if detail { business_explain(w, b) } else { vec![] },
    })
}

pub fn economy(w: &World) -> Value {
    let businesses: Vec<Value> = w.businesses.iter().map(|b| business_json(w, b, true)).collect();
    let active: Vec<&Citizen> = w.active_citizens().collect();
    let wages: Vec<Money> = active.iter().filter_map(|c| c.job.as_ref().map(|j| j.wage)).collect();
    let wealth: Vec<Money> = active.iter().map(|c| c.money).collect();
    let rents: Vec<Value> = w
        .buildings
        .iter()
        .filter(|b| b.kind.is_residential())
        .map(|b| json!({"id": b.id, "name": b.name, "rent": (b.rent as f32 * w.config.rent_multiplier) as Money, "units": b.units, "occupied": b.households.len()}))
        .collect();
    let stats: Vec<Value> = w.stats.iter().map(|s| serde_json::to_value(s).unwrap()).collect();
    json!({
        "treasury": w.treasury, "external": w.external, "moneySupply": w.money_supply, "climate": w.climate,
        "config": w.config, "businesses": businesses, "wages": wages, "wealth": wealth, "housing": rents, "stats": stats,
        "openings": crate::economy::openings(w),
    })
}

/// Social graph: nodes are residents; edges are mutual relationships above a threshold.
pub fn society(w: &World, min_familiarity: f32) -> Value {
    let nodes: Vec<Value> = w
        .active_citizens()
        .map(|c| {
            let friends = c.relations.values().filter(|r| r.is_friend()).count();
            json!({"id": c.id, "name": c.name(), "household": c.household, "reputation": c.reputation, "friends": friends,
                "business": c.job.as_ref().map(|j| j.business), "mood": c.mood, "look": [c.appearance.skin, c.appearance.hair, c.appearance.hair_style, c.appearance.top]})
        })
        .collect();
    let mut edges = Vec::new();
    for c in w.active_citizens() {
        for (&o, r) in &c.relations {
            if o <= c.id || !w.citizens[o as usize].active() {
                continue;
            }
            let back = w.citizens[o as usize].relations.get(&c.id);
            let fam = r.familiarity.max(back.map(|b| b.familiarity).unwrap_or(0.0));
            if fam < min_familiarity && r.bond == Bond::None && !r.is_rival() {
                continue;
            }
            let aff = (r.affinity + back.map(|b| b.affinity).unwrap_or(r.affinity)) / 2.0;
            let label = if r.bond == Bond::Partner {
                "Partner"
            } else if r.bond == Bond::Family {
                "Family"
            } else if r.is_rival() || back.map(|b| b.is_rival()).unwrap_or(false) {
                "Rival"
            } else {
                r.label()
            };
            edges.push(json!({"a": c.id, "b": o, "label": label, "affinity": aff, "familiarity": fam, "trust": r.trust}));
        }
    }
    json!({"nodes": nodes, "edges": edges})
}

pub fn summary(w: &World) -> Value {
    let s = crate::daily::compute_stats(w, w.day());
    json!({
        "town": w.town, "seed": w.seed.to_string(), "tick": w.tick, "clock": clock_json(&w.clock()),
        "stats": s, "treasury": w.treasury, "weather": {"kind": w.weather.kind.label(), "temp": w.weather.temperature},
        "interventions": w.interventions.iter().rev().take(50).collect::<Vec<_>>(),
        "config": w.config, "configKeys": crate::control::CONFIG_KEYS.iter().map(|(k, l, lo, hi)| json!({"key": k, "label": l, "min": lo, "max": hi})).collect::<Vec<_>>(),
        "editions": w.chronicle.len(),
    })
}

fn person(w: &World, id: CitizenId) -> Value {
    let c = &w.citizens[id as usize];
    json!({"id": id, "name": c.name(), "age": c.age, "status": format!("{:?}", c.status)})
}

fn family_json(w: &World, c: &Citizen) -> Value {
    let parents: Vec<CitizenId> = c.parents.clone();
    let mut siblings: Vec<CitizenId> = Vec::new();
    for &p in &parents {
        for &s in &w.citizens[p as usize].children {
            if s != c.id && !siblings.contains(&s) {
                siblings.push(s);
            }
        }
    }
    let grandparents: Vec<CitizenId> = parents.iter().flat_map(|&p| w.citizens[p as usize].parents.clone()).collect();
    let grandchildren: Vec<CitizenId> = c.children.iter().flat_map(|&k| w.citizens[k as usize].children.clone()).collect();
    let relatives: Vec<CitizenId> = c
        .relations
        .iter()
        .filter(|(o, r)| r.bond == Bond::Family && !parents.contains(o) && !c.children.contains(o) && !siblings.contains(o))
        .map(|(&o, _)| o)
        .collect();
    json!({
        "partner": c.partner().map(|p| person(w, p)),
        "parents": parents.iter().map(|&p| person(w, p)).collect::<Vec<_>>(),
        "children": c.children.iter().map(|&p| person(w, p)).collect::<Vec<_>>(),
        "siblings": siblings.iter().map(|&p| person(w, p)).collect::<Vec<_>>(),
        "grandparents": grandparents.iter().map(|&p| person(w, p)).collect::<Vec<_>>(),
        "grandchildren": grandchildren.iter().map(|&p| person(w, p)).collect::<Vec<_>>(),
        "otherFamily": relatives.iter().map(|&p| person(w, p)).collect::<Vec<_>>(),
    })
}

/// A belief as shown to the user: what, how they know it, and whether it's settled.
pub fn belief_json(w: &World, b: &Belief) -> Value {
    let text = if b.text.is_empty() {
        b.event.and_then(|e| w.event(e)).map(|e| e.text.clone()).unwrap_or_else(|| "Older news they still remember.".into())
    } else {
        b.text.clone()
    };
    let source = match b.source {
        BeliefSource::Witnessed if b.kind == BeliefKind::News => "Saw it happen".to_string(),
        BeliefSource::Witnessed => "Their own guess".to_string(),
        BeliefSource::Newspaper => "Read it in The Sentinel".to_string(),
        BeliefSource::Heard => {
            format!("Heard it from {}", b.from.map(|f| w.citizens[f as usize].name()).unwrap_or_else(|| "someone".into()))
        }
    };
    let status = match (b.kind, b.confirmed) {
        (BeliefKind::News, _) => "Recorded event",
        (_, Some(true)) => "Rumour, confirmed",
        (_, Some(false)) => "Rumour, proved wrong",
        _ => "Rumour, unconfirmed",
    };
    json!({
        "key": b.key.to_string(), "kind": format!("{:?}", b.kind), "event": b.event, "text": text, "source": source, "from": b.from,
        "confidence": b.confidence, "status": status, "rumour": b.kind != BeliefKind::News, "confirmed": b.confirmed, "tick": b.tick, "day": b.tick / TICKS_PER_DAY, "hops": b.hops,
    })
}

/// District names and centres for map labels.
pub fn districts(w: &World) -> Value {
    let mut acc: std::collections::BTreeMap<String, (i64, i64, i64)> = std::collections::BTreeMap::new();
    for b in &w.buildings {
        let (_, name) = crate::community::district_of(w, b.x + b.w / 2, b.y + b.h / 2);
        let e = acc.entry(name).or_default();
        e.0 += (b.x + b.w / 2) as i64;
        e.1 += (b.y + b.h / 2) as i64;
        e.2 += 1;
    }
    json!(acc
        .into_iter()
        .map(|(n, (x, y, k))| json!({"name": n, "x": x as f64 / k as f64, "y": y as f64 / k as f64, "buildings": k}))
        .collect::<Vec<_>>())
}

/// How a piece of news travelled: every hop with sender, receiver and time.
pub fn spread(w: &World, key: u64) -> Value {
    let hops: Vec<Value> = w
        .spread_log
        .iter()
        .filter(|s| s.key == key)
        .map(|s| json!({
            "from": s.from, "fromName": s.from.map(|f| w.citizens[f as usize].name()), "to": s.to, "toName": w.citizens[s.to as usize].name(),
            "tick": s.tick, "time": Clock::at(s.tick).label(), "via": format!("{:?}", s.via), "confidence": s.confidence,
        }))
        .collect();
    let rumour =
        w.rumours.iter().find(|r| r.key == key).map(|r| json!({"text": r.text, "resolved": r.resolved, "kind": format!("{:?}", r.kind)}));
    // For news, the recorded event the story is about (found through anyone who knows it).
    let event = w.citizens.iter().flat_map(|c| c.beliefs.iter()).find(|b| b.key == key).and_then(|b| b.event).and_then(|e| w.event(e));
    let text = rumour.as_ref().and_then(|r| r["text"].as_str().map(str::to_string)).or_else(|| event.map(|e| e.text.clone()));
    json!({"key": key.to_string(), "hops": hops, "rumour": rumour, "text": text, "event": event.map(|e| e.id)})
}

/// Society overview extras: clubs, rumours and recent news travelling around town.
pub fn community(w: &World) -> Value {
    let clubs: Vec<Value> = w
        .clubs
        .iter()
        .map(|c| json!({
            "id": c.id, "name": c.name, "interest": c.interest.label(), "active": c.active, "members": c.members.iter().map(|&m| person(w, m)).collect::<Vec<_>>(),
            "venue": w.buildings[c.venue as usize].name, "venueId": c.venue, "weekday": crate::time::WEEKDAYS[c.weekday as usize], "hour": c.hour,
            "founded": c.founded_day, "meetings": c.meetings, "lastAttendance": c.last_attendance, "founder": person(w, c.founder),
        }))
        .collect();
    // A rumour can resurface after being settled; list each one once, most recent first.
    let mut seen = std::collections::BTreeSet::new();
    let rumours: Vec<Value> = w
        .rumours
        .iter()
        .rev()
        .filter(|r| seen.insert(r.key))
        .take(40)
        .map(|r| {
            let heard = w.spread_log.iter().filter(|s| s.key == r.key).count();
            json!({"key": r.key.to_string(), "text": r.text, "kind": format!("{:?}", r.kind), "resolved": r.resolved, "started": r.started_tick / TICKS_PER_DAY, "startedBy": person(w, r.started_by), "hops": heard})
        })
        .collect();
    // News stories with the widest reach (by hops logged).
    let mut reach: std::collections::BTreeMap<u64, (usize, Option<EventId>)> = std::collections::BTreeMap::new();
    for s in &w.spread_log {
        let e = reach.entry(s.key).or_insert((0, None));
        e.0 += 1;
    }
    for c in w.citizens.iter() {
        for b in &c.beliefs {
            if let Some(e) = b.event {
                if let Some(r) = reach.get_mut(&b.key) {
                    r.1 = Some(e);
                }
            }
        }
    }
    let mut stories: Vec<(u64, usize, EventId)> = reach.into_iter().filter_map(|(k, (n, e))| e.map(|e| (k, n, e))).collect();
    stories.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)));
    // Variety: at most two stories of any one kind (crowds gather every day).
    let mut per_kind: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    let stories: Vec<Value> = stories
        .into_iter()
        .filter_map(|(k, n, e)| w.event(e).map(|ev| (k, n, ev)))
        .filter(|(_, _, ev)| {
            let c = per_kind.entry(format!("{:?}", ev.kind)).or_default();
            *c += 1;
            *c <= 2
        })
        .take(12)
        .map(|(k, n, ev)| json!({"key": k.to_string(), "reach": n, "event": event_json(ev)}))
        .collect();
    json!({"clubs": clubs, "rumours": rumours, "stories": stories})
}

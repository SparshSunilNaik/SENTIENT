//! The authoritative world state and the fixed-timestep simulation loop.

use crate::chronicle::Edition;
use crate::map::TileMap;
use crate::model::*;
use crate::rng::Rng;
use crate::time::{Clock, TICKS_PER_DAY, TICKS_PER_HOUR};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, VecDeque};

pub const SCHEMA_VERSION: u32 = 2;
pub const RECENT_EVENT_LIMIT: usize = 3000;
pub const MEMORY_LIMIT: usize = 36;
pub const RELATION_LIMIT: usize = 80;
pub const DECISION_LOG_LIMIT: usize = 6;
pub const TIMELINE_LIMIT: usize = 160;
pub const STATS_LIMIT: usize = 730;
pub const EDITION_LIMIT: usize = 120;
pub const TALK_FEED_LIMIT: usize = 60;
pub const INTERVENTION_LIMIT: usize = 1000;

/// Tunable parameters. Experiments and God Mode change these; every change is logged.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct WorldConfig {
    pub population: u32,
    pub rent_multiplier: f32,
    pub wage_multiplier: f32,
    pub income_tax: f32,
    /// Daily unemployment benefit per unemployed adult (cents).
    pub unemployment_benefit: Money,
    /// Daily pension per retiree (cents).
    pub pension: Money,
    /// Fraction of requested wholesale goods the outside world can supply.
    pub food_supply: f32,
    pub wholesale_multiplier: f32,
    /// Demand for exported office/workshop work.
    pub external_demand: f32,
    pub immigration: f32,
    pub max_population: u32,
    /// Shift applied to the personality traits of newcomers (-0.3..0.3): positive = more sociable/agreeable.
    pub newcomer_sociability: f32,
    pub weather_lock: Option<WeatherKind>,
    /// Multiplier on public-sector headcount (town hall, parks).
    pub public_spending: f32,
}

impl Default for WorldConfig {
    fn default() -> Self {
        WorldConfig {
            population: 50,
            rent_multiplier: 1.0,
            wage_multiplier: 1.0,
            income_tax: 0.15,
            unemployment_benefit: 3_500,
            pension: 6_000,
            food_supply: 1.0,
            wholesale_multiplier: 1.0,
            external_demand: 1.0,
            immigration: 1.0,
            max_population: 600,
            newcomer_sociability: 0.0,
            weather_lock: None,
            public_spending: 1.0,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Intervention {
    pub tick: u64,
    pub mode: String,
    pub description: String,
    pub event: Option<EventId>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct TalkLine {
    pub tick: u64,
    pub a: CitizenId,
    pub b: CitizenId,
    pub building: Option<BuildingId>,
    pub tone: String,
    pub line: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct DayStats {
    pub day: u64,
    pub population: u32,
    pub employed: u32,
    pub unemployed: u32,
    pub retired: u32,
    pub households: u32,
    pub businesses_open: u32,
    pub avg_wealth: Money,
    pub median_wealth: Money,
    pub gini: f32,
    pub avg_wage: Money,
    pub avg_rent: Money,
    pub avg_mood: f32,
    pub avg_stress: f32,
    pub friendships: u32,
    pub rivalries: u32,
    pub couples: u32,
    pub events: u32,
    pub treasury: Money,
    pub gdp: Money,
    pub meal_price: Money,
    pub grocery_price: Money,
    pub vacancies: u32,
    pub arrears_households: u32,
    pub interactions: u32,
    #[serde(default)]
    pub children: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct World {
    pub schema: u32,
    pub town: String,
    pub seed: u64,
    pub tick: u64,
    pub rng: Rng,
    pub config: WorldConfig,
    pub map: TileMap,
    pub buildings: Vec<Building>,
    pub citizens: Vec<Citizen>,
    pub households: Vec<Household>,
    pub businesses: Vec<Business>,
    pub treasury: Money,
    pub external: Money,
    /// Total money in the closed system (citizens + businesses + treasury + external). Constant.
    pub money_supply: Money,
    pub weather: Weather,
    pub next_event_id: EventId,
    pub recent_events: VecDeque<Event>,
    pub chronicle: VecDeque<Edition>,
    pub stats: VecDeque<DayStats>,
    pub interventions: VecDeque<Intervention>,
    pub talk_feed: VecDeque<TalkLine>,
    pub next_commitment_id: u32,
    pub climate: f32,
    pub milestones: BTreeSet<String>,
    pub interactions_today: u32,
    pub gatherings_today: BTreeSet<BuildingId>,
    // ---- added in schema 2
    #[serde(default)]
    pub clubs: Vec<Club>,
    #[serde(default)]
    pub constructions: Vec<Construction>,
    #[serde(default)]
    pub spread_log: VecDeque<crate::info::Spread>,
    #[serde(default)]
    pub rumours: VecDeque<crate::info::Rumour>,
    #[serde(default)]
    pub housing_pressure_days: u32,
    #[serde(default)]
    pub labour_surplus_days: u32,
    /// Events produced since the persistence layer last drained them.
    #[serde(skip)]
    pub outbox: Vec<Event>,
    /// Per-building list of citizens inside, rebuilt every tick.
    #[serde(skip)]
    pub occupancy: Vec<Vec<CitizenId>>,
    #[serde(skip)]
    pub decide_depth: u8,
}

impl World {
    pub fn clock(&self) -> Clock {
        Clock::at(self.tick)
    }

    pub fn day(&self) -> u64 {
        self.tick / TICKS_PER_DAY
    }

    pub fn active_citizens(&self) -> impl Iterator<Item = &Citizen> {
        self.citizens.iter().filter(|c| c.active())
    }

    pub fn population(&self) -> u32 {
        self.active_citizens().count() as u32
    }

    /// Record a historical event. Returns its id.
    #[allow(clippy::too_many_arguments)]
    pub fn emit(
        &mut self,
        kind: EventKind,
        importance: u8,
        actors: Vec<CitizenId>,
        building: Option<BuildingId>,
        business: Option<BusinessId>,
        amount: Option<Money>,
        text: String,
    ) -> EventId {
        let id = self.next_event_id;
        self.next_event_id += 1;
        let ev = Event { id, tick: self.tick, kind, importance, actors: actors.clone(), building, business, amount, text };
        if importance >= 20 {
            for a in &actors {
                if let Some(c) = self.citizens.get_mut(*a as usize) {
                    c.timeline.push_back(id);
                    while c.timeline.len() > TIMELINE_LIMIT {
                        c.timeline.pop_front();
                    }
                }
            }
        }
        self.recent_events.push_back(ev.clone());
        while self.recent_events.len() > RECENT_EVENT_LIMIT {
            self.recent_events.pop_front();
        }
        self.outbox.push(ev.clone());
        crate::info::on_event(self, &ev);
        id
    }

    pub fn event(&self, id: EventId) -> Option<&Event> {
        // recent_events is sorted by id.
        let first = self.recent_events.front()?.id;
        if id < first {
            return None;
        }
        self.recent_events.get((id - first) as usize).filter(|e| e.id == id)
    }

    pub fn log_intervention(&mut self, mode: &str, description: String) {
        let ev = self.emit(EventKind::Intervention, 30, vec![], None, None, None, format!("[{mode}] {description}"));
        self.interventions.push_back(Intervention { tick: self.tick, mode: mode.to_string(), description, event: Some(ev) });
        while self.interventions.len() > INTERVENTION_LIMIT {
            self.interventions.pop_front();
        }
    }

    pub fn rebuild_occupancy(&mut self) {
        if self.occupancy.len() != self.buildings.len() {
            self.occupancy = vec![Vec::new(); self.buildings.len()];
        }
        for o in self.occupancy.iter_mut() {
            o.clear();
        }
        for c in &self.citizens {
            if !c.active() {
                continue;
            }
            if let Some(b) = c.inside {
                if let Some(o) = self.occupancy.get_mut(b as usize) {
                    o.push(c.id);
                }
            }
        }
    }

    /// Advance the simulation by one tick (one virtual minute).
    pub fn step(&mut self) {
        self.tick += 1;
        let clock = self.clock();
        if clock.minute_of_day == 0 {
            crate::daily::end_of_day(self);
        }
        if clock.minute == 0 {
            crate::daily::hourly(self, &clock);
        }
        crate::economy::on_tick(self, &clock);
        crate::agents::update_citizens(self, &clock);
        self.rebuild_occupancy();
        crate::social::interactions(self, &clock);
        crate::social::check_commitments(self, &clock);
    }

    pub fn step_n(&mut self, n: u64) {
        for _ in 0..n {
            self.step();
        }
    }

    pub fn run_days(&mut self, days: u64) {
        self.step_n(days * TICKS_PER_DAY);
    }

    pub fn total_money(&self) -> Money {
        let c: Money = self.citizens.iter().map(|c| c.money).sum();
        let b: Money = self.businesses.iter().map(|b| b.cash).sum();
        c + b + self.treasury + self.external
    }

    /// Stable 64-bit digest of the full serialized state (for determinism checks).
    pub fn state_hash(&self) -> u64 {
        let bytes = serde_json::to_vec(self).expect("serializable");
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in bytes {
            h ^= b as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        h
    }

    pub fn to_json(&self) -> Vec<u8> {
        serde_json::to_vec(self).expect("serializable")
    }

    pub fn from_json(bytes: &[u8]) -> Result<World, String> {
        let mut w: World = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        if w.schema > SCHEMA_VERSION {
            return Err(format!("snapshot schema {} is newer than supported {}", w.schema, SCHEMA_VERSION));
        }
        if w.schema < 2 {
            migrate_v2(&mut w);
        }
        w.schema = SCHEMA_VERSION;
        // Bring bounded logs within the current limits (limits may shrink between versions).
        for c in w.citizens.iter_mut() {
            while c.decisions.len() > DECISION_LOG_LIMIT {
                c.decisions.pop_front();
            }
            while c.timeline.len() > TIMELINE_LIMIT {
                c.timeline.pop_front();
            }
        }
        w.rebuild_occupancy();
        Ok(w)
    }

    pub fn ticks_per_hour() -> u64 {
        TICKS_PER_HOUR
    }

    /// Drain newly produced events (for persistence).
    pub fn drain_outbox(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.outbox)
    }
}

/// Upgrade a schema-1 world: derive the new per-resident traits deterministically from the
/// world seed and resident id, and seed job/home histories from the present.
fn migrate_v2(w: &mut World) {
    let day = w.tick / TICKS_PER_DAY;
    for i in 0..w.citizens.len() {
        let mut rng = Rng::derive(w.seed ^ 0x5EED_0002, i as u64);
        let home = w.households.get(w.citizens[i].household as usize).and_then(|h| h.home);
        let home_name = home.and_then(|h| w.buildings.get(h as usize)).map(|b| b.name.clone());
        let job = w.citizens[i].job.as_ref().map(|j| (j.business, j.title.clone(), j.hired_day));
        let job_name = job.as_ref().and_then(|j| w.businesses.get(j.0 as usize)).map(|b| b.name.clone());
        let c = &mut w.citizens[i];
        if c.values.is_unset() {
            c.values = crate::worldgen::random_values(&mut rng, &c.personality);
        }
        if c.interests.is_empty() {
            c.interests = crate::worldgen::random_interests(&mut rng);
        }
        if c.education.level == 0 {
            c.education.level = 2;
        }
        if c.job_history.is_empty() {
            if let (Some((b, t, from)), Some(n)) = (job, job_name) {
                c.job_history.push(JobSpan { business: b, name: n, title: t, from_day: from, to_day: None, ended: String::new() });
            }
        }
        if c.home_history.is_empty() {
            if let (Some(h), Some(n)) = (home, home_name) {
                c.home_history.push(HomeSpan { building: h, name: n, from_day: c.arrived_day.min(day), to_day: None });
            }
        }
        c.peak_money = c.peak_money.max(c.money);
    }
}

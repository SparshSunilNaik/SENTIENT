//! The simulation thread: sole owner of the authoritative world and the database writer.

use crate::store::{compress, decompress, Store, MAX_SNAPSHOT_BYTES};
use crate::{error, info, warn};
use sentient_core::control::{self, Intervention, Mode};
use sentient_core::time::TICKS_PER_DAY;
use sentient_core::views;
use sentient_core::{new_world, World, WorldConfig};
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{broadcast, oneshot};

pub const SPEEDS: [f64; 6] = [1.0, 4.0, 15.0, 60.0, 240.0, 1200.0];
pub const SPEED_LABELS: [&str; 6] = ["1×", "4×", "15×", "60×", "240×", "1200×"];
const LOOP_PERIOD: Duration = Duration::from_millis(33);
/// Maximum simulation work per loop; keeps fast-forward below ~75% of one core.
const LOOP_BUDGET: Duration = Duration::from_millis(24);
const MIN_FRAME_INTERVAL: Duration = Duration::from_millis(66);
const AUTOSAVE_REAL: Duration = Duration::from_secs(300);
const MIN_DAILY_SAVE_GAP: Duration = Duration::from_secs(45);

pub enum Reply {
    Json(Value),
    Bytes(Vec<u8>, String),
    Html(String, String),
}

pub type Responder = oneshot::Sender<Result<Reply, String>>;

pub enum Request {
    Static,
    Frame,
    Summary,
    Citizen(u32),
    Citizens(Option<String>),
    Building(u32),
    Economy,
    Society(f32),
    Chronicle {
        before: Option<u64>,
        limit: i64,
    },
    Edition(u64),
    Events {
        q: Option<String>,
        kind: Option<String>,
        min: i64,
        citizen: Option<u32>,
        building: Option<u32>,
        before: Option<i64>,
        limit: i64,
    },
    Event(i64),
    Metrics,
    Pause(bool),
    Speed(usize),
    SetMode(Mode),
    Intervene(Intervention),
    Experiment {
        intervention: Intervention,
        days: u32,
    },
    Save(String),
    Snapshots,
    BranchFrom {
        snapshot: Option<i64>,
        label: String,
    },
    Worlds,
    OpenWorld(String),
    NewWorld {
        name: String,
        seed: u64,
        population: u32,
    },
    Compare {
        a: String,
        b: String,
    },
    Export,
    Import {
        bytes: Vec<u8>,
        name: String,
    },
    Interview {
        citizen: u32,
        question: String,
    },
    LifeStory(u32),
    Scenarios,
    CreateScenario {
        id: String,
        name: String,
    },
    EditionHtml(u64),
    Community,
    Spread {
        key: Option<u64>,
        event: Option<u64>,
    },
    Shutdown,
}

pub struct Engine {
    data_dir: PathBuf,
    pub world_name: String,
    pub world: World,
    store: Store,
    paused: bool,
    speed: usize,
    mode: Mode,
    frames: broadcast::Sender<Arc<String>>,
    last_frame: Instant,
    last_frame_tick: u64,
    last_save: Instant,
    last_day: u64,
    toast: Vec<Value>,
    // metrics
    tick_time_ema: f64,
    tps_window: (Instant, u64),
    measured_tps: f64,
    last_save_ms: f64,
    last_load_ms: f64,
    events_written: u64,
    started: Instant,
    recovery_notes: Vec<String>,
    last_snapshot_bytes: u64,
    llm: std::sync::Arc<std::sync::Mutex<crate::llm::Llm>>,
}

pub fn worlds_dir(data: &Path) -> PathBuf {
    data.join("worlds")
}

pub fn world_path(data: &Path, name: &str) -> PathBuf {
    worlds_dir(data).join(format!("{name}.db"))
}

pub fn valid_name(name: &str) -> bool {
    // Windows reserves these device names in any folder, with or without an extension.
    const RESERVED: &[&str] = &[
        "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2", "lpt3", "lpt4",
        "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
    ];
    !name.is_empty()
        && name.len() <= 48
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        && !RESERVED.contains(&name.to_ascii_lowercase().as_str())
}

/// Hold the data folder for this process. Only one SENTIENT may write to a data folder at a
/// time: opening a world rewinds its history to the last snapshot, which would erase what a
/// running server recorded since. The lock is released when the returned file is dropped or
/// the process ends, even if it crashes.
pub fn lock_data_dir(data: &Path) -> Result<std::fs::File, String> {
    std::fs::create_dir_all(data).map_err(|e| format!("cannot create {}: {e}", data.display()))?;
    let f = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(data.join("sentient.lock"))
        .map_err(|e| format!("cannot open the data-folder lock: {e}"))?;
    match f.try_lock() {
        Ok(()) => Ok(f),
        Err(std::fs::TryLockError::WouldBlock) => Err(format!(
            "SENTIENT is already running with the data folder {} (or another SENTIENT command is using it). Stop it first, for example with stop-sentient.cmd.",
            data.display()
        )),
        Err(std::fs::TryLockError::Error(e)) => Err(format!("cannot lock the data folder: {e}")),
    }
}

fn read_active(data: &Path) -> Option<String> {
    let s = std::fs::read_to_string(data.join("sentient.json")).ok()?;
    let v: Value = serde_json::from_str(&s).ok()?;
    v["active"].as_str().map(|s| s.to_string())
}

fn write_active(data: &Path, name: &str) {
    let tmp = data.join("sentient.json.tmp");
    if std::fs::write(&tmp, json!({"active": name}).to_string()).is_ok() {
        let _ = std::fs::rename(&tmp, data.join("sentient.json"));
    }
}

/// Open (or recover) a world's store and its latest valid snapshot, rewinding recorded history
/// to that snapshot. Only for the process that holds the data-folder lock.
pub fn open_world(data: &Path, name: &str) -> Result<(Store, World, Vec<String>, f64), String> {
    open_world_with(data, name, true)
}

/// Open a world to read it (check, export) without changing its recorded history, so it is
/// safe while a server is running on the same data folder.
pub fn open_world_readonly(data: &Path, name: &str) -> Result<(Store, World, Vec<String>, f64), String> {
    open_world_with(data, name, false)
}

fn open_world_with(data: &Path, name: &str, rewind: bool) -> Result<(Store, World, Vec<String>, f64), String> {
    let t = Instant::now();
    let mut store = Store::open(&world_path(data, name))?;
    let integrity = store.integrity_check()?;
    let mut notes = vec![];
    if integrity != "ok" {
        notes.push(format!("database quick_check reported: {integrity}"));
    }
    let (_, world, problems) = store.latest_valid()?.ok_or_else(|| format!("world '{name}' has no snapshots"))?;
    notes.extend(problems);
    // Any history recorded after this snapshot belongs to a future we no longer have.
    if rewind {
        store.truncate_after(world.tick)?;
    }
    Ok((store, world, notes, t.elapsed().as_secs_f64() * 1000.0))
}

pub fn create_world(data: &Path, name: &str, seed: u64, population: u32) -> Result<(Store, World), String> {
    if !valid_name(name) {
        return Err("World names may use letters, digits, '-' and '_' (max 48).".into());
    }
    let path = world_path(data, name);
    if path.exists() {
        return Err(format!("A world called '{name}' already exists."));
    }
    let mut world = new_world(seed, WorldConfig { population, ..Default::default() });
    let mut store = Store::open(&path)?;
    store.insert_events(&world.drain_outbox())?;
    store.save_snapshot(&world, "initial", "Founding")?;
    store.set_meta("created", &crate::store::now_iso())?;
    Ok((store, world))
}

impl Engine {
    pub fn boot(
        data_dir: PathBuf,
        world_name: Option<String>,
        seed: u64,
        population: u32,
        frames: broadcast::Sender<Arc<String>>,
    ) -> Result<Engine, String> {
        std::fs::create_dir_all(worlds_dir(&data_dir)).map_err(|e| e.to_string())?;
        let name = world_name.or_else(|| read_active(&data_dir)).unwrap_or_else(|| "main".to_string());
        if !valid_name(&name) {
            return Err(format!("invalid world name '{name}'"));
        }
        let (store, world, notes, load_ms) = if world_path(&data_dir, &name).exists() {
            let r = open_world(&data_dir, &name)?;
            info!("opened world '{}' ({}) at day {} in {:.0} ms", name, r.1.town, r.1.day() + 1, r.3);
            r
        } else {
            info!("first run: creating world '{}' (seed {}, {} residents)", name, seed, population);
            let (s, w) = create_world(&data_dir, &name, seed, population)?;
            (s, w, vec![], 0.0)
        };
        for n in &notes {
            warn!("recovery: {n}");
        }
        write_active(&data_dir, &name);
        let mode = match store.meta("mode").as_deref() {
            Some("Experiment") => Mode::Experiment,
            Some("God") => Mode::God,
            _ => Mode::Observer,
        };
        let day = world.day();
        let tick = world.tick;
        let data_dir_for_llm = data_dir.clone();
        let mut e = Engine {
            data_dir,
            world_name: name,
            world,
            store,
            paused: false,
            speed: 1,
            mode,
            frames,
            last_frame: Instant::now(),
            last_frame_tick: u64::MAX,
            last_save: Instant::now(),
            last_day: day,
            toast: vec![],
            tick_time_ema: 0.0,
            tps_window: (Instant::now(), tick),
            measured_tps: 0.0,
            last_save_ms: 0.0,
            last_load_ms: load_ms,
            events_written: 0,
            started: Instant::now(),
            recovery_notes: notes,
            last_snapshot_bytes: 0,
            llm: std::sync::Arc::new(std::sync::Mutex::new(crate::llm::Llm::load(&data_dir_for_llm))),
        };
        e.world.rebuild_occupancy();
        Ok(e)
    }

    /// A bug must never take the town down: log it, reload the last good save if the
    /// in-memory world became inconsistent, and pause so the owner can see what happened.
    fn recover_from_panic(&mut self, what: &str) {
        error!("internal error during {what}; checking world consistency");
        if !sentient_core::invariants::check(&self.world).is_empty() {
            match open_world(&self.data_dir, &self.world_name) {
                Ok((store, world, notes, _)) => {
                    self.store = store;
                    self.world = world;
                    self.world.rebuild_occupancy();
                    self.last_day = self.world.day();
                    self.recovery_notes = notes;
                    warn!("reloaded the last good save of '{}'", self.world_name);
                }
                Err(e) => error!("could not reload the last save: {e}"),
            }
        }
        self.recovery_notes.push(format!("An internal error occurred during a {what}; the town was paused. See the log."));
        self.paused = true;
    }

    pub fn set_paused(&mut self, p: bool) {
        self.paused = p;
    }

    fn flush_events(&mut self) {
        let evs = self.world.drain_outbox();
        if evs.is_empty() {
            return;
        }
        for e in evs.iter().filter(|e| e.importance >= 34) {
            self.toast.push(views::event_value(e));
        }
        if self.toast.len() > 20 {
            let n = self.toast.len() - 20;
            self.toast.drain(0..n);
        }
        self.events_written += evs.len() as u64;
        if let Err(e) = self.store.insert_events(&evs) {
            error!("failed to persist events: {e}");
        }
    }

    fn on_new_day(&mut self) {
        if let Some(ed) = self.world.chronicle.back().cloned() {
            if let Err(e) = self.store.put_edition(&ed) {
                error!("failed to save edition: {e}");
            }
        }
        if let Some(s) = self.world.stats.back().cloned() {
            if let Err(e) = self.store.put_stats(&s) {
                error!("failed to save stats: {e}");
            }
        }
        if self.last_save.elapsed() >= MIN_DAILY_SAVE_GAP {
            self.save("auto", "");
        }
        if self.world.day().is_multiple_of(7) {
            match self.store.apply_retention(self.world.day()) {
                Ok(n) if n > 0 => info!("retention removed {n} old minor events"),
                Err(e) => error!("retention failed: {e}"),
                _ => {}
            }
        }
    }

    fn save(&mut self, kind: &str, label: &str) -> Option<i64> {
        self.flush_events();
        let t = Instant::now();
        match self.store.save_snapshot(&self.world, kind, label) {
            Ok(id) => {
                self.last_save_ms = t.elapsed().as_secs_f64() * 1000.0;
                self.last_snapshot_bytes = self.store.list_snapshots().first().map(|s| s.size as u64).unwrap_or(0);
                self.last_save = Instant::now();
                Some(id)
            }
            Err(e) => {
                error!("snapshot failed: {e}");
                None
            }
        }
    }

    fn frame_json(&mut self, take_events: bool) -> String {
        let mut f = views::frame(&self.world);
        let o = f.as_object_mut().unwrap();
        o.insert("paused".into(), json!(self.paused));
        o.insert("speed".into(), json!(self.speed));
        o.insert("tps".into(), json!(if self.paused { 0.0 } else { SPEEDS[self.speed] }));
        o.insert("mode".into(), json!(self.mode));
        o.insert("world".into(), json!(self.world_name));
        let events = if take_events { std::mem::take(&mut self.toast) } else { vec![] };
        o.insert("events".into(), json!(events));
        f.to_string()
    }

    fn broadcast(&mut self, force: bool) {
        if self.frames.receiver_count() == 0 && !force {
            return;
        }
        if !force && (self.world.tick == self.last_frame_tick || self.last_frame.elapsed() < MIN_FRAME_INTERVAL) {
            return;
        }
        let s = Arc::new(self.frame_json(true));
        let _ = self.frames.send(s);
        self.last_frame = Instant::now();
        self.last_frame_tick = self.world.tick;
    }

    /// Run the fixed-timestep loop until a shutdown request arrives.
    pub fn run(mut self, rx: Receiver<(Request, Responder)>) {
        let mut acc = 0.0f64;
        let mut last = Instant::now();
        loop {
            let wait = if self.paused { Duration::from_millis(250) } else { Duration::from_millis(1) };
            // Drain all pending requests first.
            let mut first = true;
            loop {
                let msg = if first { rx.recv_timeout(wait) } else { rx.try_recv().map_err(|_| RecvTimeoutError::Timeout) };
                first = false;
                match msg {
                    Ok((Request::Shutdown, reply)) => {
                        info!("shutting down: saving world '{}'", self.world_name);
                        self.save("shutdown", "Saved on exit");
                        self.store.checkpoint();
                        let _ = reply.send(Ok(Reply::Json(json!({"ok": true}))));
                        return;
                    }
                    Ok((req, reply)) => {
                        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.handle(req, reply)));
                        if r.is_err() {
                            self.recover_from_panic("request");
                        }
                        self.broadcast(true);
                    }
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => {
                        self.save("shutdown", "Saved on exit");
                        return;
                    }
                }
            }
            let now = Instant::now();
            let dt = now.duration_since(last).as_secs_f64();
            last = now;
            if !self.paused {
                acc += dt * SPEEDS[self.speed];
                // Never try to catch up more than one second of backlog.
                acc = acc.min(SPEEDS[self.speed].max(1.0));
                let start = Instant::now();
                while acc >= 1.0 && start.elapsed() < LOOP_BUDGET {
                    let t = Instant::now();
                    let stepped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| self.world.step()));
                    if stepped.is_err() {
                        self.recover_from_panic("simulation step");
                        break;
                    }
                    let us = t.elapsed().as_secs_f64() * 1e6;
                    self.tick_time_ema = self.tick_time_ema * 0.98 + us * 0.02;
                    acc -= 1.0;
                    if self.world.day() != self.last_day {
                        self.last_day = self.world.day();
                        self.flush_events();
                        self.on_new_day();
                    }
                }
                if start.elapsed() >= LOOP_BUDGET {
                    acc = acc.min(1.0); // drop backlog rather than spiral
                }
                self.flush_events();
            } else {
                acc = 0.0;
            }
            let (t0, k0) = self.tps_window;
            if t0.elapsed() >= Duration::from_secs(1) {
                self.measured_tps = (self.world.tick - k0) as f64 / t0.elapsed().as_secs_f64();
                self.tps_window = (Instant::now(), self.world.tick);
            }
            if self.last_save.elapsed() >= AUTOSAVE_REAL && !self.paused {
                self.save("auto", "");
            }
            self.broadcast(false);
            let spent = now.elapsed();
            if !self.paused && spent < LOOP_PERIOD {
                std::thread::sleep(LOOP_PERIOD - spent);
            }
        }
    }

    fn ok(v: Value) -> Result<Reply, String> {
        Ok(Reply::Json(v))
    }

    /// Returns the responder back if it was handed off (experiments run on their own thread).
    fn handle(&mut self, req: Request, reply: Responder) -> Option<Responder> {
        let w = &self.world;
        let result: Result<Reply, String> = match req {
            Request::Static => Self::ok(views::world_static(w)),
            Request::Frame => Self::ok(serde_json::from_str(&self.frame_json(false)).unwrap()),
            Request::Summary => {
                let mut v = views::summary(w);
                let o = v.as_object_mut().unwrap();
                o.insert("mode".into(), json!(self.mode));
                o.insert("world".into(), json!(self.world_name));
                o.insert("paused".into(), json!(self.paused));
                o.insert("speed".into(), json!(self.speed));
                o.insert("speeds".into(), json!(SPEED_LABELS));
                o.insert("recovery".into(), json!(self.recovery_notes));
                Self::ok(v)
            }
            Request::Citizen(id) => match views::citizen_detail(w, id) {
                Some(mut v) => {
                    // The full life timeline comes from the database, which outlives the in-memory event window.
                    self.flush_events();
                    let mut tl = self.store.query_events(None, None, 20, Some(id), None, None, 200);
                    for e in tl.iter_mut() {
                        let kind = e["kind"].as_str().unwrap_or("").to_string();
                        let label = kind.chars().fold(String::new(), |mut acc, ch| {
                            if ch.is_uppercase() && !acc.is_empty() {
                                acc.push(' ');
                                acc.extend(ch.to_lowercase());
                            } else {
                                acc.push(ch);
                            }
                            acc
                        });
                        e["label"] = json!(label);
                    }
                    if !tl.is_empty() {
                        v["timeline"] = json!(tl);
                    }
                    Ok(Reply::Json(v))
                }
                None => Err("no such citizen".to_string()),
            },
            Request::Citizens(q) => {
                let q = q.map(|s| s.to_lowercase()).unwrap_or_default();
                let list: Vec<Value> = w
                    .citizens
                    .iter()
                    .filter(|c| q.is_empty() || c.name().to_lowercase().contains(&q) || c.occupation(&w.businesses).to_lowercase().contains(&q))
                    .map(|c| {
                        let a = &c.appearance;
                        json!({
                            "id": c.id, "name": c.name(), "age": c.age, "active": c.active(), "occupation": c.occupation(&w.businesses),
                            "activity": sentient_core::agents::label_for(c), "mood": c.mood, "stress": c.stress, "money": c.money,
                            "friends": c.relations.values().filter(|r| r.is_friend()).count(),
                            "look": [a.skin, a.hair, a.hair_style, a.top, a.bottom, a.accessory],
                            "describe": sentient_core::chronicle::describe(&c.personality),
                        })
                    })
                    .collect();
                Self::ok(json!(list))
            }
            Request::Building(id) => views::building_detail(w, id).map(Reply::Json).ok_or_else(|| "no such building".to_string()),
            Request::Economy => {
                let mut v = views::economy(w);
                v.as_object_mut().unwrap().insert("history".into(), json!(self.store.stats_series()));
                Self::ok(v)
            }
            Request::Society(min) => Self::ok(views::society(w, min)),
            Request::Chronicle { before, limit } => Self::ok(json!(self.store.edition_index(limit, before))),
            Request::Edition(day) => self.store.edition(day).map(Reply::Json).ok_or_else(|| "no edition for that day".into()),
            Request::Events { q, kind, min, citizen, building, before, limit } => {
                self.flush_events();
                Self::ok(json!(self.store.query_events(q.as_deref(), kind.as_deref(), min, citizen, building, before, limit)))
            }
            Request::Event(id) => self.store.event_by_id(id).map(Reply::Json).ok_or_else(|| "no such event".into()),
            Request::Metrics => Self::ok(json!({
                "tick": w.tick, "day": w.day(), "population": w.population(), "paused": self.paused, "speed": SPEED_LABELS[self.speed],
                "targetTps": SPEEDS[self.speed], "measuredTps": self.measured_tps, "tickMicros": self.tick_time_ema,
                "lastSaveMs": self.last_save_ms, "lastLoadMs": self.last_load_ms, "eventsWritten": self.events_written,
                "uptimeSec": self.started.elapsed().as_secs(), "db": self.store.counts(), "wsClients": self.frames.receiver_count(),
                "pathCache": w.map.cache_stats(),
                "memoryMB": crate::sysinfo::process_memory().map(|m| (m.0 as f64 / 1048576.0 * 10.0).round() / 10.0), "snapshotBytes": self.last_snapshot_bytes, "world": self.world_name,
                "llm": self.llm.lock().unwrap_or_else(|e| e.into_inner()).status(),
            })),
            Request::Pause(p) => {
                self.paused = p;
                if p {
                    self.flush_events();
                }
                Self::ok(json!({"paused": p}))
            }
            Request::Speed(s) => {
                self.speed = s.min(SPEEDS.len() - 1);
                Self::ok(json!({"speed": self.speed, "label": SPEED_LABELS[self.speed]}))
            }
            Request::SetMode(m) => {
                self.mode = m;
                let _ = self.store.set_meta("mode", match m { Mode::Observer => "Observer", Mode::Experiment => "Experiment", Mode::God => "God" });
                Self::ok(json!({"mode": m}))
            }
            Request::Intervene(iv) => {
                let r = control::apply(&mut self.world, self.mode, &iv);
                self.flush_events();
                r.map(|d| Reply::Json(json!({"ok": true, "description": d})))
            }
            Request::Experiment { intervention, days } => {
                let base = self.world.clone();
                let days = days.clamp(1, 60);
                std::thread::spawn(move || {
                    let r = run_experiment(base, intervention, days);
                    let _ = reply.send(r.map(Reply::Json));
                });
                return None;
            }
            Request::Save(label) => self.save("manual", &label).map(|id| Reply::Json(json!({"id": id}))).ok_or_else(|| "save failed".into()),
            Request::Snapshots => Self::ok(json!(self
                .store
                .list_snapshots()
                .into_iter()
                .map(|s| json!({"id": s.id, "tick": s.tick, "day": s.day, "kind": s.kind, "label": s.label, "created": s.created_at, "bytes": s.size}))
                .collect::<Vec<_>>())),
            Request::BranchFrom { snapshot, label } => self.branch(snapshot, &label).map(Reply::Json),
            Request::Worlds => Self::ok(self.list_worlds()),
            Request::OpenWorld(name) => self.switch_world(&name).map(Reply::Json),
            Request::NewWorld { name, seed, population } => {
                match create_world(&self.data_dir, &name, seed, population.clamp(4, 1000)) {
                    Ok(_) => self.switch_world(&name).map(Reply::Json),
                    Err(e) => Err(e),
                }
            }
            Request::Compare { a, b } => self.compare(&a, &b).map(Reply::Json),
            Request::Export => {
                let bytes = compress(&self.world.to_json());
                let name = format!("{}-{}-day{}.sentient", self.world_name, self.world.town.to_lowercase(), self.world.day() + 1);
                Ok(Reply::Bytes(bytes, name))
            }
            Request::Import { bytes, name } => self.import(&bytes, &name).map(Reply::Json),
            Request::LifeStory(id) => {
                if (id as usize) >= w.citizens.len() {
                    Err("no such citizen".into())
                } else {
                    self.flush_events();
                    let events = self.store.citizen_events(id, 20);
                    Ok(Reply::Json(sentient_core::lifestory::life_story(&self.world, id, &events)))
                }
            }
            Request::Community => Self::ok(views::community(w)),
            Request::Scenarios => Self::ok(json!(sentient_core::scenarios::SCENARIOS)),
            Request::CreateScenario { id, name } => self.create_scenario(&id, &name).map(Reply::Json),
            Request::EditionHtml(day) => match self.store.edition(day).and_then(|v| serde_json::from_value::<sentient_core::chronicle::Edition>(v).ok()) {
                Some(ed) => Ok(Reply::Html(sentient_core::chronicle::edition_html(&w.town, &ed), format!("sentinel-{}-no{}.html", w.town.to_lowercase(), ed.number))),
                None => Err("no edition for that day".into()),
            },
            Request::Spread { key, event } => match key.or(event.map(sentient_core::info::key_for_event)) {
                Some(k) => Self::ok(views::spread(w, k)),
                None => Err("give a key or an event id".into()),
            },
            Request::Interview { citizen, question } => {
                if w.citizens.get(citizen as usize).is_none() {
                    Err("no such citizen".into())
                } else {
                    let question: String = question.chars().take(300).collect();
                    let offline = sentient_core::interview::offline_answer(w, citizen, &question);
                    let facts = sentient_core::interview::facts(w, citizen);
                    let prompt = sentient_core::interview::prompt(w, citizen, &question);
                    let key = format!("{}:{}:{}:{}", self.world_name, citizen, w.tick / 60, question.to_lowercase());
                    let llm = self.llm.clone();
                    let mut l = llm.lock().unwrap_or_else(|e| e.into_inner());
                    if let Some(hit) = l.cached(&key) {
                        Ok(Reply::Json(json!({"answer": hit, "source": "language model (cached)", "facts": facts})))
                    } else {
                        match l.permit("interview") {
                            Err(reason) => Ok(Reply::Json(json!({"answer": offline, "source": "offline", "note": reason, "facts": facts}))),
                            Ok(()) => {
                                let cfg = l.config.clone();
                                drop(l);
                                // Call the model off the simulation thread; fall back to the offline answer.
                                std::thread::spawn(move || {
                                    let r = crate::llm::generate(&cfg, &prompt);
                                    llm.lock().unwrap_or_else(|e| e.into_inner()).record(key, &r);
                                    let v = match r {
                                        Ok((text, _, _)) => json!({"answer": text, "source": format!("language model ({})", cfg.model), "facts": facts}),
                                        Err(e) => json!({"answer": offline, "source": "offline", "note": format!("model unavailable: {e}"), "facts": facts}),
                                    };
                                    let _ = reply.send(Ok(Reply::Json(v)));
                                });
                                return None;
                            }
                        }
                    }
                }
            }
            Request::Shutdown => unreachable!(),
        };
        let _ = reply.send(result);
        None
    }

    fn list_worlds(&self) -> Value {
        let mut out = vec![];
        if let Ok(rd) = std::fs::read_dir(worlds_dir(&self.data_dir)) {
            for e in rd.flatten() {
                let p = e.path();
                if p.extension().and_then(|x| x.to_str()) != Some("db") {
                    continue;
                }
                let name = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
                let size = std::fs::metadata(&p).map(|m| m.len()).unwrap_or(0);
                let (town, parent, fork_day) = if name == self.world_name {
                    (Some(self.world.town.clone()), self.store.meta("parent"), self.store.meta("fork_day"))
                } else {
                    match Store::open(&p) {
                        Ok(s) => (s.meta("town"), s.meta("parent"), s.meta("fork_day")),
                        Err(_) => (None, None, None),
                    }
                };
                out.push(json!({"name": name, "town": town, "parent": parent, "forkDay": fork_day, "bytes": size, "active": name == self.world_name}));
            }
        }
        out.sort_by(|a, b| a["name"].as_str().cmp(&b["name"].as_str()));
        json!(out)
    }

    fn switch_world(&mut self, name: &str) -> Result<Value, String> {
        if !valid_name(name) || !world_path(&self.data_dir, name).exists() {
            return Err(format!("no world named '{name}'"));
        }
        if name == self.world_name {
            return Ok(json!({"world": name}));
        }
        self.save("auto", "Before switching worlds");
        self.store.checkpoint();
        let (store, world, notes, ms) = open_world(&self.data_dir, name)?;
        self.store = store;
        self.world = world;
        self.world.rebuild_occupancy();
        self.world_name = name.to_string();
        self.last_day = self.world.day();
        self.last_load_ms = ms;
        self.recovery_notes = notes;
        self.toast.clear();
        write_active(&self.data_dir, name);
        info!("switched to world '{name}' in {ms:.0} ms");
        Ok(json!({"world": name, "loadMs": ms}))
    }

    fn unique_name(&self, base: &str) -> String {
        let base: String = base.chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').take(36).collect();
        for i in 1..1000 {
            let n = format!("{base}-b{i}");
            if !world_path(&self.data_dir, &n).exists() {
                return n;
            }
        }
        format!("{base}-{}", std::process::id())
    }

    /// Create a new timeline from the present (or from a saved snapshot) and open it.
    /// The original timeline is left untouched.
    fn branch(&mut self, snapshot: Option<i64>, label: &str) -> Result<Value, String> {
        self.flush_events();
        let source = match snapshot {
            Some(id) => self.store.load_snapshot(id)?,
            None => self.world.clone(),
        };
        let parent = self.world_name.clone();
        let name = self.unique_name(&parent);
        let tmp = temp_path(&self.data_dir, &name);
        let build = || -> Result<Store, String> {
            remove_db_files(&tmp); // never merge with a stale partial file from an earlier failure
            let mut store = Store::open(&tmp)?;
            self.store.copy_history_to(&mut store, source.tick)?;
            store.save_snapshot(&source, "branch", if label.is_empty() { "Branch point" } else { label })?;
            store.set_meta("parent", &parent)?;
            store.set_meta("fork_day", &(source.day() + 1).to_string())?;
            store.set_meta("fork_tick", &source.tick.to_string())?;
            Ok(store)
        };
        match build() {
            Ok(store) => finalize_world(store, &tmp, &world_path(&self.data_dir, &name))?,
            Err(e) => {
                remove_db_files(&tmp);
                return Err(e);
            }
        }
        info!("branched '{parent}' at day {} into '{name}'", source.day() + 1);
        self.switch_world(&name)?;
        Ok(json!({"world": name, "parent": parent, "day": source.day() + 1}))
    }

    /// Build a scenario into fresh world databases (one, or a pair for the butterfly) and open it.
    fn create_scenario(&mut self, id: &str, name: &str) -> Result<Value, String> {
        let worlds = sentient_core::scenarios::build(id).ok_or_else(|| format!("unknown scenario '{id}'"))?;
        // Leave room for the "-a"/"-b" suffixes so every created name stays valid.
        let base: String = if valid_name(name) { name.chars().take(40).collect() } else { id.to_string() };
        let mut created: Vec<String> = Vec::new();
        for (suffix, world) in worlds {
            match self.write_scenario_world(id, &base, suffix, world, created.first().cloned()) {
                Ok(n) => created.push(n),
                Err(e) => return Err(format!("could not create the scenario: {e}")),
            }
        }
        self.switch_world(&created[0])?;
        info!("created scenario '{id}' as {}", created.join(", "));
        Ok(json!({"worlds": created, "opened": created[0]}))
    }

    fn write_scenario_world(&self, id: &str, base: &str, suffix: &str, mut world: World, parent: Option<String>) -> Result<String, String> {
        // A failure part-way leaves only a .partial file, which the next attempt removes.
        let (store, tmp, n) = {
            let mut n = format!("{base}{suffix}");
            if world_path(&self.data_dir, &n).exists() {
                n = self.unique_name(&n);
            }
            let tmp = temp_path(&self.data_dir, &n);
            remove_db_files(&tmp); // never merge with a stale partial file from an earlier failure
            let mut store = Store::open(&tmp)?;
            store.insert_events(&world.drain_outbox())?;
            for ed in world.chronicle.iter() {
                store.put_edition(ed)?;
            }
            for s in world.stats.iter() {
                store.put_stats(s)?;
            }
            store.save_snapshot(&world, "initial", &format!("Scenario: {id}"))?;
            store.set_meta("scenario", id)?;
            if let Some(p) = &parent {
                store.set_meta("parent", p)?;
                store.set_meta("fork_day", "1")?;
            }
            (store, tmp, n)
        };
        match finalize_world(store, &tmp, &world_path(&self.data_dir, &n)) {
            Ok(()) => Ok(n),
            Err(e) => {
                remove_db_files(&tmp);
                Err(e)
            }
        }
    }

    fn compare(&self, a: &str, b: &str) -> Result<Value, String> {
        let load = |n: &str| -> Result<Vec<Value>, String> {
            if n == self.world_name {
                return Ok(self.store.stats_series());
            }
            if !valid_name(n) || !world_path(&self.data_dir, n).exists() {
                return Err(format!("no world named '{n}'"));
            }
            Ok(Store::open(&world_path(&self.data_dir, n))?.stats_series())
        };
        Ok(json!({"a": {"name": a, "stats": load(a)?}, "b": {"name": b, "stats": load(b)?}}))
    }

    fn import(&mut self, bytes: &[u8], name: &str) -> Result<Value, String> {
        if bytes.len() as u64 > MAX_SNAPSHOT_BYTES {
            return Err("file too large".into());
        }
        let raw = match decompress(bytes) {
            Ok(r) => r,
            Err(e) if e.contains("256 MB") => return Err(e),
            Err(_) => bytes.to_vec(),
        };
        let mut world = World::from_json(&raw)?;
        trial_run(&world)?;
        let name =
            if valid_name(name) && !world_path(&self.data_dir, name).exists() { name.to_string() } else { self.unique_name("imported") };
        let tmp = temp_path(&self.data_dir, &name);
        remove_db_files(&tmp); // never merge with a stale partial file from an earlier failure
        let mut store = Store::open(&tmp)?;
        store.insert_events(&world.recent_events.iter().cloned().collect::<Vec<_>>())?;
        for ed in world.chronicle.iter() {
            store.put_edition(ed)?;
        }
        for s in world.stats.iter() {
            store.put_stats(s)?;
        }
        world.outbox.clear();
        store.save_snapshot(&world, "imported", "Imported world")?;
        finalize_world(store, &tmp, &world_path(&self.data_dir, &name))?;
        self.switch_world(&name)?;
        Ok(json!({"world": name}))
    }
}

fn temp_path(data: &Path, name: &str) -> PathBuf {
    worlds_dir(data).join(format!("{name}.db.partial"))
}

fn remove_db_files(p: &Path) {
    for suffix in ["", "-wal", "-shm"] {
        let _ = std::fs::remove_file(PathBuf::from(format!("{}{suffix}", p.display())));
    }
}

/// Close a fully written world database and move it into place atomically.
fn finalize_world(store: Store, tmp: &Path, dest: &Path) -> Result<(), String> {
    store.checkpoint();
    drop(store);
    for suffix in ["-wal", "-shm"] {
        let _ = std::fs::remove_file(PathBuf::from(format!("{}{suffix}", tmp.display())));
    }
    std::fs::rename(tmp, dest).map_err(|e| {
        remove_db_files(tmp);
        format!("could not finish writing the world: {e}")
    })
}

/// Exercise an untrusted world (import) before accepting it: every view, then a simulated day,
/// all inside a panic guard, followed by the invariant checks.
pub fn trial_run(world: &World) -> Result<(), String> {
    let issues = sentient_core::invariants::check(world);
    if !issues.is_empty() {
        return Err(format!("world failed validation: {}", issues[0]));
    }
    let mut w = world.clone();
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        w.rebuild_occupancy();
        let _ = views::world_static(&w);
        let _ = views::frame(&w);
        let _ = views::economy(&w);
        let _ = views::society(&w, 0.1);
        let _ = views::summary(&w);
        for c in 0..w.citizens.len() as u32 {
            let _ = views::citizen_detail(&w, c);
        }
        for b in 0..w.buildings.len() as u32 {
            let _ = views::building_detail(&w, b);
        }
        let _ = views::community(&w);
        let keys: std::collections::BTreeSet<u64> = w.spread_log.iter().map(|s| s.key).chain(w.rumours.iter().map(|r| r.key)).collect();
        for k in keys.into_iter().take(200) {
            let _ = views::spread(&w, k);
        }
        for c in 0..w.citizens.len() as u32 {
            let _ = sentient_core::lifestory::life_story(&w, c, &[]);
        }
        w.run_days(1);
        sentient_core::invariants::check(&w)
    }));
    match r {
        Ok(v) if v.is_empty() => Ok(()),
        Ok(v) => Err(format!("world became inconsistent when simulated: {}", v[0])),
        Err(_) => Err("world could not be simulated safely".into()),
    }
}

/// A/B experiment: identical copies of the present, one with the intervention applied.
pub fn run_experiment(base: World, iv: Intervention, days: u32) -> Result<Value, String> {
    let mut control = base.clone();
    let mut treated = base;
    let desc = control::apply(&mut treated, Mode::God, &iv)?;
    let t = Instant::now();
    let mut series_a = vec![];
    let mut series_b = vec![];
    for _ in 0..days {
        control.run_days(1);
        treated.run_days(1);
        series_a.push(control.stats.back().cloned());
        series_b.push(treated.stats.back().cloned());
    }
    let notable = |w: &World| -> Vec<Value> {
        let start = w.tick.saturating_sub(days as u64 * TICKS_PER_DAY);
        w.recent_events.iter().filter(|e| e.tick >= start && e.importance >= 40).rev().take(12).map(views::event_value).collect()
    };
    Ok(json!({
        "intervention": desc, "days": days, "elapsedMs": t.elapsed().as_millis() as u64,
        "control": series_a, "treated": series_b,
        "controlEvents": notable(&control), "treatedEvents": notable(&treated),
        "disclaimer": "This is a simulated experiment in a stylised toy society. It is not a prediction about real economies or people.",
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sentient_core::{new_world, WorldConfig};

    fn scratch(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sentient-engine-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn only_one_process_may_hold_a_data_folder() {
        let d = scratch("lock");
        let first = lock_data_dir(&d).expect("first lock");
        let second = lock_data_dir(&d);
        assert!(second.is_err(), "a second server or command must be refused while the folder is in use");
        drop(first);
        assert!(lock_data_dir(&d).is_ok(), "the lock is released when its holder goes away");
    }

    #[test]
    fn checking_a_world_never_rewinds_its_history() {
        let d = scratch("readonly");
        let (mut store, mut w) = create_world(&d, "town", 9, 30).unwrap();
        store.save_snapshot(&w, "auto", "").unwrap();
        // History recorded after the snapshot, as a running server would have.
        w.run_days(3);
        store.insert_events(&w.drain_outbox()).unwrap();
        let before = store.counts()["events"].as_i64().unwrap();
        drop(store);
        let (s2, _, _, _) = open_world_readonly(&d, "town").unwrap();
        assert_eq!(s2.counts()["events"].as_i64().unwrap(), before, "check/export must leave history alone");
        drop(s2);
        let (s3, _, _, _) = open_world(&d, "town").unwrap();
        assert!(s3.counts()["events"].as_i64().unwrap() < before, "the owner of the folder rewinds to the snapshot");
    }

    #[test]
    fn windows_device_names_are_not_world_names() {
        for n in ["con", "CON", "nul", "com1", "LPT9", "aux", "prn"] {
            assert!(!valid_name(n), "{n}");
        }
        assert!(valid_name("console") && valid_name("demo") && valid_name("com10"));
    }

    #[test]
    fn trial_run_rejects_tampered_worlds_and_accepts_good_ones() {
        let mut w = new_world(5, WorldConfig { population: 30, ..Default::default() });
        w.run_days(1);
        assert!(trial_run(&w).is_ok());
        let mut bad = w.clone();
        for b in bad.businesses.iter_mut() {
            b.owner = Some(4_000_000);
        }
        assert!(trial_run(&bad).is_err());
        let mut bad2 = w.clone();
        bad2.map.tiles.truncate(10);
        assert!(trial_run(&bad2).is_err());
        let mut bad3 = w.clone();
        bad3.citizens[0].activity.partner = Some(9_999);
        assert!(trial_run(&bad3).is_err());
        // Schema-2 data from a crafted file: clubs and the news log must point at real things.
        let mut bad4 = w.clone();
        bad4.clubs.push(sentient_core::model::Club {
            id: 0,
            name: "Crafted".into(),
            interest: sentient_core::model::Interest::Games,
            founder: 0,
            members: vec![0],
            venue: 0,
            weekday: 200,
            hour: 19,
            founded_day: 0,
            meetings: 0,
            last_attendance: 0,
            weak_meetings: 0,
            active: true,
        });
        assert!(trial_run(&bad4).is_err());
        let mut bad5 = w;
        bad5.spread_log.push_back(sentient_core::info::Spread {
            key: 4242,
            from: None,
            to: 999_999,
            tick: 0,
            via: sentient_core::model::BeliefSource::Heard,
            confidence: 0.5,
        });
        assert!(trial_run(&bad5).is_err());
    }
}

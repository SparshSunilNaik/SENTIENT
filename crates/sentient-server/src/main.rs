//! `sentient` — the SENTIENT simulation server and command-line tools.

mod api;
mod engine;
mod llm;
mod log;
mod store;
mod sysinfo;

use engine::{Engine, Request};
use sentient_core::{invariants, new_world, World, WorldConfig};
use serde_json::json;
use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

const HELP: &str = "SENTIENT — a persistent artificial society (offline, CPU-only)

USAGE:
  sentient [serve] [--data DIR] [--port 7878] [--world NAME] [--seed N] [--population N] [--open] [--paused]
  sentient headless --seed N --population N --days N [--world NAME --data DIR]   Run without UI (optionally persist)
  sentient new --world NAME [--seed N] [--population N] [--days N] [--data DIR]   Create a world (optionally pre-evolve it)
  sentient bench --population N [--days N] [--seed N]                            Measure simulation performance
  sentient check --world NAME [--data DIR]                                        Verify a saved world
  sentient worlds [--data DIR]                                                    List saved worlds
  sentient export --world NAME --out FILE [--data DIR]                            Export a world snapshot
  sentient import --file FILE --world NAME [--data DIR]                           Import a world snapshot

The server binds to 127.0.0.1 only. No internet connection, GPU or language model is required.";

pub fn random_seed() -> u64 {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    sentient_core::rng::splitmix64(t as u64 ^ std::process::id() as u64) % 1_000_000_000
}

struct Args {
    cmd: String,
    flags: HashMap<String, String>,
}

fn parse_args() -> Args {
    let mut it = std::env::args().skip(1).peekable();
    let mut cmd = "serve".to_string();
    if let Some(first) = it.peek() {
        if !first.starts_with("--") {
            cmd = it.next().unwrap();
        }
    }
    let mut flags = HashMap::new();
    while let Some(a) = it.next() {
        if let Some(k) = a.strip_prefix("--") {
            let v = match it.peek() {
                Some(n) if !n.starts_with("--") => it.next().unwrap(),
                _ => "true".to_string(),
            };
            flags.insert(k.to_string(), v);
        }
    }
    Args { cmd, flags }
}

impl Args {
    fn get<T: std::str::FromStr>(&self, k: &str) -> Option<T> {
        self.flags.get(k).and_then(|v| v.parse().ok())
    }
    fn has(&self, k: &str) -> bool {
        self.flags.contains_key(k)
    }
    fn data_dir(&self) -> PathBuf {
        self.flags
            .get("data")
            .map(PathBuf::from)
            .or_else(|| std::env::var("SENTIENT_DATA").ok().map(PathBuf::from))
            .unwrap_or_else(|| PathBuf::from("data"))
    }
}

fn main() {
    let args = parse_args();
    let code = match args.cmd.as_str() {
        "serve" => serve(&args),
        "headless" => headless(&args),
        "new" => new_cmd(&args),
        "bench" => bench(&args),
        "check" => check(&args),
        "worlds" => worlds(&args),
        "export" => export(&args),
        "import" => import(&args),
        "help" | "-h" | "--help" => {
            println!("{HELP}");
            0
        }
        other => {
            eprintln!("unknown command '{other}'\n\n{HELP}");
            2
        }
    };
    std::process::exit(code);
}

fn serve(args: &Args) -> i32 {
    let data = args.data_dir();
    log::init(&data.join("logs"));
    let port: u16 = args.get("port").unwrap_or(7878);
    let host: IpAddr = args.get("host").unwrap_or(IpAddr::from([127, 0, 0, 1]));
    if !host.is_loopback() && !args.has("allow-remote") {
        error!("refusing to bind to non-loopback address {host}; pass --allow-remote if you really mean it");
        return 2;
    }
    // One server per data folder: a second one would rewind the first one's history on boot.
    let _lock = match engine::lock_data_dir(&data) {
        Ok(f) => f,
        Err(e) => {
            error!("{e}");
            eprintln!("{e}");
            return 1;
        }
    };
    let (frames, _) = tokio::sync::broadcast::channel::<Arc<String>>(16);
    let mut engine = match Engine::boot(
        data.clone(),
        args.flags.get("world").cloned(),
        args.get("seed").unwrap_or_else(random_seed),
        args.get("population").unwrap_or(50),
        frames.clone(),
    ) {
        Ok(e) => e,
        Err(e) => {
            error!("could not start: {e}");
            return 1;
        }
    };
    if args.has("paused") {
        engine.set_paused(true);
    }
    let (tx, rx) = std::sync::mpsc::channel();
    let sim = std::thread::Builder::new().name("simulation".into()).spawn(move || engine.run(rx)).expect("spawn simulation thread");

    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("tokio runtime");
    let shutdown = Arc::new(tokio::sync::Notify::new());
    let state = api::AppState {
        tx: tx.clone(),
        frames,
        web_dir: args.flags.get("web").map(PathBuf::from),
        shutdown: shutdown.clone(),
        port,
        allow_any_host: args.has("allow-remote"),
    };
    let addr = SocketAddr::new(host, port);
    let open = args.has("open");
    let result = rt.block_on(async move {
        let listener = match tokio::net::TcpListener::bind(addr).await {
            Ok(l) => l,
            Err(e) => {
                error!("could not listen on {addr}: {e}. Is SENTIENT already running?");
                return 1;
            }
        };
        info!("SENTIENT is running at http://{addr}  (Ctrl+C to save and quit)");
        if open {
            open_browser(&format!("http://{addr}"));
        }
        let sd = shutdown.clone();
        let server = axum::serve(listener, api::router(state)).with_graceful_shutdown(async move {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {},
                _ = sd.notified() => {},
                _ = windows_close() => {},
            }
        });
        if let Err(e) = server.await {
            error!("server error: {e}");
        }
        0
    });
    // Ask the simulation to save and stop.
    let (rtx, rrx) = tokio::sync::oneshot::channel();
    if tx.send((Request::Shutdown, rtx)).is_ok() {
        let _ = rrx.blocking_recv();
    }
    let _ = sim.join();
    info!("goodbye");
    result
}

#[cfg(windows)]
async fn windows_close() {
    use tokio::signal::windows;
    let mut close = match windows::ctrl_close() {
        Ok(c) => c,
        Err(_) => return std::future::pending().await,
    };
    let mut brk = match windows::ctrl_break() {
        Ok(c) => c,
        Err(_) => return std::future::pending().await,
    };
    tokio::select! { _ = close.recv() => {}, _ = brk.recv() => {} }
}

#[cfg(not(windows))]
async fn windows_close() {
    std::future::pending::<()>().await
}

fn open_browser(url: &str) {
    #[cfg(windows)]
    let r = std::process::Command::new("cmd").args(["/C", "start", "", url]).spawn();
    #[cfg(target_os = "macos")]
    let r = std::process::Command::new("open").arg(url).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let r = std::process::Command::new("xdg-open").arg(url).spawn();
    if let Err(e) = r {
        warn!("could not open a browser automatically ({e}); visit {url}");
    }
}

fn print_day(w: &World) {
    if let Some(s) = w.stats.back() {
        println!(
            "{}",
            json!({"day": s.day + 1, "population": s.population, "employed": s.employed, "unemployed": s.unemployed, "businesses": s.businesses_open,
                "friendships": s.friendships, "rivalries": s.rivalries, "couples": s.couples, "mood": (s.avg_mood * 100.0).round() / 100.0,
                "avgWealth": s.avg_wealth, "gini": (s.gini * 100.0).round() / 100.0, "interactions": s.interactions})
        );
    }
}

fn headless(args: &Args) -> i32 {
    let seed = args.get("seed").unwrap_or(42);
    let pop = args.get("population").unwrap_or(50);
    let days: u64 = args.get("days").unwrap_or(1);
    let persist = args.flags.get("world").cloned();
    let data = args.data_dir();
    let _lock = match &persist {
        Some(_) => match engine::lock_data_dir(&data) {
            Ok(f) => Some(f),
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        },
        None => None,
    };
    let (mut store, mut w) = match &persist {
        Some(name) if engine::world_path(&data, name).exists() => match engine::open_world(&data, name) {
            Ok((s, w, _, _)) => (Some(s), w),
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        },
        Some(name) => match engine::create_world(&data, name, seed, pop) {
            Ok((s, w)) => (Some(s), w),
            Err(e) => {
                eprintln!("{e}");
                return 1;
            }
        },
        None => (None, new_world(seed, WorldConfig { population: pop, ..Default::default() })),
    };
    let t = Instant::now();
    let mut violations = 0;
    for _ in 0..days {
        w.run_days(1);
        if let Some(s) = store.as_mut() {
            let _ = s.insert_events(&w.drain_outbox());
            if let Some(ed) = w.chronicle.back() {
                let _ = s.put_edition(ed);
            }
            if let Some(st) = w.stats.back() {
                let _ = s.put_stats(st);
            }
        } else {
            w.drain_outbox();
        }
        let v = invariants::check(&w);
        if !v.is_empty() {
            violations += v.len();
            eprintln!("invariant violations on day {}: {:?}", w.day(), &v[..v.len().min(5)]);
        }
        print_day(&w);
    }
    if let Some(s) = store.as_mut() {
        if let Err(e) = s.save_snapshot(&w, "auto", "Headless run") {
            eprintln!("save failed: {e}");
            return 1;
        }
    }
    let secs = t.elapsed().as_secs_f64();
    println!(
        "{}",
        json!({"done": true, "town": w.town, "days": days, "seconds": secs, "daysPerMinute": days as f64 / secs * 60.0, "violations": violations})
    );
    if violations > 0 {
        3
    } else {
        0
    }
}

fn new_cmd(args: &Args) -> i32 {
    let data = args.data_dir();
    let Some(name) = args.flags.get("world") else {
        eprintln!("--world NAME is required");
        return 2;
    };
    let seed = args.get("seed").unwrap_or_else(random_seed);
    let pop = args.get("population").unwrap_or(50);
    let (mut store, mut w) = match engine::create_world(&data, name, seed, pop) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let days: u64 = args.get("days").unwrap_or(0);
    for _ in 0..days {
        w.run_days(1);
        let _ = store.insert_events(&w.drain_outbox());
        if let Some(ed) = w.chronicle.back() {
            let _ = store.put_edition(ed);
        }
        if let Some(st) = w.stats.back() {
            let _ = store.put_stats(st);
        }
    }
    if days > 0 {
        if let Err(e) = store.save_snapshot(&w, "auto", &format!("Evolved {days} days")) {
            eprintln!("{e}");
            return 1;
        }
    }
    println!("{}", json!({"world": name, "town": w.town, "seed": seed, "population": w.population(), "day": w.day() + 1}));
    0
}

fn bench(args: &Args) -> i32 {
    let pop: u32 = args.get("population").unwrap_or(50);
    let days: u64 = args.get("days").unwrap_or(2);
    let seed = args.get("seed").unwrap_or(1);
    let t = Instant::now();
    let mut w = new_world(seed, WorldConfig { population: pop, ..Default::default() });
    let gen_ms = t.elapsed().as_secs_f64() * 1000.0;
    // Warm up one virtual hour so caches are populated like a running world.
    w.step_n(60);
    let t = Instant::now();
    let ticks = days * sentient_core::time::TICKS_PER_DAY;
    let mut worst_tick_us = 0f64;
    for _ in 0..ticks {
        let s = Instant::now();
        w.step();
        worst_tick_us = worst_tick_us.max(s.elapsed().as_secs_f64() * 1e6);
        w.drain_outbox();
    }
    let secs = t.elapsed().as_secs_f64();
    let raw = w.to_json();
    let dir = std::env::temp_dir().join(format!("sentient-bench-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut st = store::Store::open(&dir.join("bench.db")).expect("bench store");
    let s0 = Instant::now();
    let id = st.save_snapshot(&w, "manual", "bench").expect("save");
    let save_ms = s0.elapsed().as_secs_f64() * 1000.0;
    let l0 = Instant::now();
    let back = st.load_snapshot(id).expect("load");
    let load_ms = l0.elapsed().as_secs_f64() * 1000.0;
    let db_bytes = st.file_size();
    drop(st);
    let _ = std::fs::remove_dir_all(&dir);
    let ok = invariants::check(&w).is_empty() && back.state_hash() == w.state_hash();
    let frame_bytes = sentient_core::views::frame(&w).to_string().len();
    println!(
        "{}",
        json!({
            "population": pop, "finalPopulation": w.population(), "days": days, "generateMs": gen_ms, "simSeconds": secs,
            "ticksPerSecond": ticks as f64 / secs, "meanTickMicros": secs * 1e6 / ticks as f64, "worstTickMicros": worst_tick_us,
            "virtualDaysPerRealMinute": days as f64 / secs * 60.0, "snapshotJsonBytes": raw.len(), "dbBytesAfterOneSnapshot": db_bytes,
            "saveMs": save_ms, "loadMs": load_ms, "frameBytes": frame_bytes, "consistent": ok,
            "peakMemoryMB": sysinfo::process_memory().map(|m| (m.1 as f64 / 1048576.0 * 10.0).round() / 10.0),
        })
    );
    if ok {
        0
    } else {
        3
    }
}

fn check(args: &Args) -> i32 {
    let data = args.data_dir();
    let Some(name) = args.flags.get("world") else {
        eprintln!("--world NAME is required");
        return 2;
    };
    match engine::open_world_readonly(&data, name) {
        Ok((store, w, notes, ms)) => {
            let v = invariants::check(&w);
            println!(
                "{}",
                json!({"world": name, "town": w.town, "day": w.day() + 1, "population": w.population(), "loadMs": ms,
                "integrity": store.integrity_check().unwrap_or_default(), "recoveryNotes": notes, "invariantViolations": v, "db": store.counts()})
            );
            if v.is_empty() {
                0
            } else {
                3
            }
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

fn worlds(args: &Args) -> i32 {
    let dir = engine::worlds_dir(&args.data_dir());
    if let Ok(rd) = std::fs::read_dir(&dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().and_then(|x| x.to_str()) == Some("db") {
                if let Ok(s) = store::Store::open(&p) {
                    println!(
                        "{}",
                        json!({"world": p.file_stem().unwrap().to_string_lossy(), "town": s.meta("town"), "parent": s.meta("parent"), "db": s.counts()})
                    );
                }
            }
        }
    }
    0
}

fn export(args: &Args) -> i32 {
    let data = args.data_dir();
    let (Some(name), Some(out)) = (args.flags.get("world"), args.flags.get("out")) else {
        eprintln!("--world NAME and --out FILE are required");
        return 2;
    };
    match engine::open_world_readonly(&data, name) {
        Ok((_, w, _, _)) => match std::fs::write(out, store::compress(&w.to_json())) {
            Ok(_) => {
                println!("exported {name} (day {}) to {out}", w.day() + 1);
                0
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        },
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

fn import(args: &Args) -> i32 {
    let data = args.data_dir();
    let (Some(file), Some(name)) = (args.flags.get("file"), args.flags.get("world")) else {
        eprintln!("--file FILE and --world NAME are required");
        return 2;
    };
    if !engine::valid_name(name) || engine::world_path(&data, name).exists() {
        eprintln!("choose a new, valid world name");
        return 2;
    }
    let bytes = match std::fs::read(file) {
        Ok(b) => b,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let raw = store::decompress(&bytes).unwrap_or(bytes);
    let w = match World::from_json(&raw) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("not a SENTIENT world: {e}");
            return 1;
        }
    };
    // The same validation as an import through the web interface.
    if let Err(e) = engine::trial_run(&w) {
        eprintln!("{e}");
        return 1;
    }
    let mut st = match store::Store::open(&engine::world_path(&data, name)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let _ = st.insert_events(&w.recent_events.iter().cloned().collect::<Vec<_>>());
    for ed in &w.chronicle {
        let _ = st.put_edition(ed);
    }
    for s in &w.stats {
        let _ = st.put_stats(s);
    }
    match st.save_snapshot(&w, "imported", "Imported world") {
        Ok(_) => {
            println!("imported {} as world '{name}'", w.town);
            0
        }
        Err(e) => {
            eprintln!("{e}");
            1
        }
    }
}

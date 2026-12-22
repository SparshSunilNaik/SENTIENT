//! SQLite persistence: one database file per world (timeline).
//!
//! The simulation thread is the only writer. Snapshots are compressed JSON with a
//! checksum; recovery loads the newest snapshot that verifies and discards any
//! history recorded after it, so the database never describes a future that the
//! restored world does not know about.

use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use rusqlite::{params, Connection, OptionalExtension};
use sentient_core::chronicle::Edition;
use sentient_core::model::Event;
use sentient_core::world::{DayStats, World};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

pub const DB_SCHEMA_VERSION: i64 = 2;
const AUTO_SNAPSHOTS_KEPT: i64 = 12;
const SHUTDOWN_SNAPSHOTS_KEPT: i64 = 5;

pub struct Store {
    conn: Connection,
    pub path: PathBuf,
}

#[derive(Debug)]
pub struct SnapshotInfo {
    pub id: i64,
    pub tick: i64,
    pub day: i64,
    pub kind: String,
    pub label: String,
    pub created_at: String,
    pub size: i64,
}

fn fnv(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

pub fn now_iso() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    // Civil date from unix seconds (UTC), avoiding a chrono dependency.
    let days = (secs / 86400) as i64;
    let rem = secs % 86400;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z", rem / 3600, (rem / 60) % 60, rem % 60)
}

pub fn compress(bytes: &[u8]) -> Vec<u8> {
    let mut e = ZlibEncoder::new(Vec::new(), Compression::new(6));
    e.write_all(bytes).expect("in-memory write");
    e.finish().expect("in-memory finish")
}

/// Largest decompressed snapshot accepted (a 500-resident world is ~8 MB).
pub const MAX_SNAPSHOT_BYTES: u64 = 256 * 1024 * 1024;

pub fn decompress(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let mut d = ZlibDecoder::new(bytes).take(MAX_SNAPSHOT_BYTES + 1);
    let mut out = Vec::new();
    d.read_to_end(&mut out).map_err(|e| format!("decompress: {e}"))?;
    if out.len() as u64 > MAX_SNAPSHOT_BYTES {
        return Err("snapshot is larger than 256 MB when decompressed; refusing it".into());
    }
    Ok(out)
}

impl Store {
    pub fn open(path: &Path) -> Result<Store, String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
        }
        let conn = Connection::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON; PRAGMA busy_timeout=5000;")
            .map_err(|e| e.to_string())?;
        let mut s = Store { conn, path: path.to_path_buf() };
        s.migrate()?;
        Ok(s)
    }

    fn migrate(&mut self) -> Result<(), String> {
        let v: i64 = self.conn.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(|e| e.to_string())?;
        if v > DB_SCHEMA_VERSION {
            return Err(format!("database schema {v} is newer than this build supports ({DB_SCHEMA_VERSION})"));
        }
        if v < 1 {
            let tx = self.conn.transaction().map_err(|e| e.to_string())?;
            tx.execute_batch(
                "CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
                 CREATE TABLE IF NOT EXISTS snapshots (
                    id INTEGER PRIMARY KEY AUTOINCREMENT, tick INTEGER NOT NULL, day INTEGER NOT NULL,
                    kind TEXT NOT NULL, label TEXT NOT NULL DEFAULT '', created_at TEXT NOT NULL,
                    world_schema INTEGER NOT NULL, size INTEGER NOT NULL, checksum TEXT NOT NULL, data BLOB NOT NULL);
                 CREATE TABLE IF NOT EXISTS events (
                    id INTEGER PRIMARY KEY, tick INTEGER NOT NULL, day INTEGER NOT NULL, kind TEXT NOT NULL,
                    importance INTEGER NOT NULL, actors TEXT NOT NULL, building INTEGER, business INTEGER,
                    amount INTEGER, text TEXT NOT NULL);
                 CREATE INDEX IF NOT EXISTS events_day ON events(day);
                 CREATE INDEX IF NOT EXISTS events_kind ON events(kind);
                 CREATE INDEX IF NOT EXISTS events_importance ON events(importance);
                 CREATE TABLE IF NOT EXISTS editions (day INTEGER PRIMARY KEY, data TEXT NOT NULL);
                 CREATE TABLE IF NOT EXISTS stats (day INTEGER PRIMARY KEY, data TEXT NOT NULL);
                 PRAGMA user_version = 1;",
            )
            .map_err(|e| e.to_string())?;
            tx.commit().map_err(|e| e.to_string())?;
        }
        if v < 2 {
            // v2: index events by the residents involved (fast life timelines), backfilled from v1 data.
            let tx = self.conn.transaction().map_err(|e| e.to_string())?;
            tx.execute_batch(
                "CREATE TABLE IF NOT EXISTS event_actors (event_id INTEGER NOT NULL, citizen INTEGER NOT NULL, PRIMARY KEY (citizen, event_id)) WITHOUT ROWID;",
            )
            .map_err(|e| e.to_string())?;
            {
                let mut st = tx.prepare("SELECT id, actors FROM events").map_err(|e| e.to_string())?;
                let rows: Vec<(i64, String)> =
                    st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(|e| e.to_string())?.filter_map(|r| r.ok()).collect();
                let mut ins =
                    tx.prepare("INSERT OR IGNORE INTO event_actors(event_id, citizen) VALUES (?1, ?2)").map_err(|e| e.to_string())?;
                for (id, actors) in rows {
                    for c in serde_json::from_str::<Vec<i64>>(&actors).unwrap_or_default() {
                        ins.execute(params![id, c]).map_err(|e| e.to_string())?;
                    }
                }
            }
            tx.execute_batch("PRAGMA user_version = 2;").map_err(|e| e.to_string())?;
            tx.commit().map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    fn prune_orphan_actors(&self) {
        let _ = self.conn.execute("DELETE FROM event_actors WHERE event_id NOT IN (SELECT id FROM events)", []);
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<(), String> {
        self.conn
            .execute(
                "INSERT INTO meta(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    pub fn meta(&self, key: &str) -> Option<String> {
        self.conn.query_row("SELECT value FROM meta WHERE key = ?1", params![key], |r| r.get(0)).optional().ok().flatten()
    }

    /// Persist a full snapshot atomically. Auto snapshots are pruned to the most recent few.
    pub fn save_snapshot(&mut self, w: &World, kind: &str, label: &str) -> Result<i64, String> {
        let raw = w.to_json();
        let data = compress(&raw);
        let checksum = fnv(&data);
        let tx = self.conn.transaction().map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO snapshots(tick, day, kind, label, created_at, world_schema, size, checksum, data) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)",
            params![w.tick as i64, w.day() as i64, kind, label, now_iso(), w.schema as i64, raw.len() as i64, checksum, data],
        )
        .map_err(|e| e.to_string())?;
        let id = tx.last_insert_rowid();
        // Automatic and exit snapshots are pruned to the most recent few; manual saves,
        // branch points and imports are kept.
        let keep = match kind {
            "auto" => Some(AUTO_SNAPSHOTS_KEPT),
            "shutdown" => Some(SHUTDOWN_SNAPSHOTS_KEPT),
            _ => None,
        };
        if let Some(keep) = keep {
            tx.execute(
                "DELETE FROM snapshots WHERE kind = ?1 AND id NOT IN (SELECT id FROM snapshots WHERE kind = ?1 ORDER BY id DESC LIMIT ?2)",
                params![kind, keep],
            )
            .map_err(|e| e.to_string())?;
        }
        tx.execute(
            "INSERT INTO meta(key, value) VALUES ('town', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![w.town],
        )
        .map_err(|e| e.to_string())?;
        tx.execute(
            "INSERT INTO meta(key, value) VALUES ('seed', ?1) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![w.seed.to_string()],
        )
        .map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())?;
        Ok(id)
    }

    fn decode(&self, id: i64) -> Result<World, String> {
        let (data, checksum): (Vec<u8>, String) = self
            .conn
            .query_row("SELECT data, checksum FROM snapshots WHERE id = ?1", params![id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| format!("snapshot {id}: {e}"))?;
        if fnv(&data) != checksum {
            return Err(format!("snapshot {id} failed its checksum"));
        }
        let raw = decompress(&data)?;
        World::from_json(&raw)
    }

    pub fn load_snapshot(&self, id: i64) -> Result<World, String> {
        self.decode(id)
    }

    /// Newest snapshot that verifies and deserializes. Corrupt ones are skipped (and reported).
    pub fn latest_valid(&self) -> Result<Option<(i64, World, Vec<String>)>, String> {
        let ids: Vec<i64> = {
            let mut st = self.conn.prepare("SELECT id FROM snapshots ORDER BY tick DESC, id DESC").map_err(|e| e.to_string())?;
            let rows = st.query_map([], |r| r.get(0)).map_err(|e| e.to_string())?;
            rows.filter_map(|r| r.ok()).collect()
        };
        let mut problems = Vec::new();
        for id in ids {
            match self.decode(id) {
                Ok(w) => return Ok(Some((id, w, problems))),
                Err(e) => problems.push(e),
            }
        }
        Ok(None)
    }

    pub fn list_snapshots(&self) -> Vec<SnapshotInfo> {
        let mut st = match self.conn.prepare("SELECT id, tick, day, kind, label, created_at, size FROM snapshots ORDER BY id DESC") {
            Ok(s) => s,
            Err(_) => return vec![],
        };
        st.query_map([], |r| {
            Ok(SnapshotInfo {
                id: r.get(0)?,
                tick: r.get(1)?,
                day: r.get(2)?,
                kind: r.get(3)?,
                label: r.get(4)?,
                created_at: r.get(5)?,
                size: r.get(6)?,
            })
        })
        .map(|rows| rows.filter_map(|r| r.ok()).collect())
        .unwrap_or_default()
    }

    /// Forget history recorded after `tick` (used when restoring an earlier snapshot).
    pub fn truncate_after(&mut self, tick: u64) -> Result<(), String> {
        let day = (tick / sentient_core::time::TICKS_PER_DAY) as i64;
        let tx = self.conn.transaction().map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM events WHERE tick > ?1", params![tick as i64]).map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM event_actors WHERE event_id NOT IN (SELECT id FROM events)", []).map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM editions WHERE day >= ?1", params![day]).map_err(|e| e.to_string())?;
        tx.execute("DELETE FROM stats WHERE day >= ?1", params![day]).map_err(|e| e.to_string())?;
        tx.commit().map_err(|e| e.to_string())
    }

    pub fn insert_events(&mut self, events: &[Event]) -> Result<(), String> {
        if events.is_empty() {
            return Ok(());
        }
        let tx = self.conn.transaction().map_err(|e| e.to_string())?;
        {
            let mut st = tx
                .prepare_cached("INSERT OR REPLACE INTO events(id, tick, day, kind, importance, actors, building, business, amount, text) VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)")
                .map_err(|e| e.to_string())?;
            let mut actors =
                tx.prepare_cached("INSERT OR IGNORE INTO event_actors(event_id, citizen) VALUES (?1, ?2)").map_err(|e| e.to_string())?;
            for e in events {
                // Mundane low-importance events are kept in memory only.
                if e.importance < 12 {
                    continue;
                }
                for a in &e.actors {
                    actors.execute(params![e.id as i64, *a as i64]).map_err(|e| e.to_string())?;
                }
                st.execute(params![
                    e.id as i64,
                    e.tick as i64,
                    (e.tick / sentient_core::time::TICKS_PER_DAY) as i64,
                    format!("{:?}", e.kind),
                    e.importance as i64,
                    serde_json::to_string(&e.actors).unwrap(),
                    e.building.map(|b| b as i64),
                    e.business.map(|b| b as i64),
                    e.amount,
                    e.text,
                ])
                .map_err(|e| e.to_string())?;
            }
        }
        tx.commit().map_err(|e| e.to_string())
    }

    pub fn put_edition(&mut self, ed: &Edition) -> Result<(), String> {
        let data = serde_json::to_string(ed).map_err(|e| e.to_string())?;
        self.conn
            .execute("INSERT OR REPLACE INTO editions(day, data) VALUES (?1, ?2)", params![ed.day as i64, data])
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    pub fn put_stats(&mut self, s: &DayStats) -> Result<(), String> {
        let data = serde_json::to_string(s).map_err(|e| e.to_string())?;
        self.conn
            .execute("INSERT OR REPLACE INTO stats(day, data) VALUES (?1, ?2)", params![s.day as i64, data])
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    pub fn edition(&self, day: u64) -> Option<Value> {
        self.conn
            .query_row("SELECT data FROM editions WHERE day = ?1", params![day as i64], |r| r.get::<_, String>(0))
            .optional()
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
    }

    pub fn edition_index(&self, limit: i64, before: Option<u64>) -> Vec<Value> {
        let before = before.map(|b| b as i64).unwrap_or(i64::MAX);
        let mut st = match self.conn.prepare("SELECT day, data FROM editions WHERE day < ?1 ORDER BY day DESC LIMIT ?2") {
            Ok(s) => s,
            Err(_) => return vec![],
        };
        st.query_map(params![before, limit.clamp(1, 2000)], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
            .map(|rows| {
                rows.filter_map(|r| r.ok())
                    .filter_map(|(day, data)| {
                        let v: Value = serde_json::from_str(&data).ok()?;
                        Some(json!({"day": day, "date": v["date"], "headline": v["lead"]["headline"], "category": v["lead"]["category"], "articles": v["articles"].as_array().map(|a| a.len()).unwrap_or(0) + 1}))
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    pub fn stats_series(&self) -> Vec<Value> {
        let mut st = match self.conn.prepare("SELECT data FROM stats ORDER BY day ASC") {
            Ok(s) => s,
            Err(_) => return vec![],
        };
        st.query_map([], |r| r.get::<_, String>(0))
            .map(|rows| rows.filter_map(|r| r.ok()).filter_map(|s| serde_json::from_str(&s).ok()).collect())
            .unwrap_or_default()
    }

    #[allow(clippy::too_many_arguments)]
    pub fn query_events(
        &self,
        text: Option<&str>,
        kind: Option<&str>,
        min_importance: i64,
        citizen: Option<u32>,
        building: Option<u32>,
        before_id: Option<i64>,
        limit: i64,
    ) -> Vec<Value> {
        let mut sql = String::from(
            "SELECT id, tick, day, kind, importance, actors, building, business, amount, text FROM events WHERE importance >= ?1",
        );
        let mut args: Vec<rusqlite::types::Value> = vec![min_importance.into()];
        if let Some(t) = text.filter(|t| !t.trim().is_empty()) {
            args.push(format!("%{}%", t.trim()).into());
            sql.push_str(&format!(" AND text LIKE ?{}", args.len()));
        }
        if let Some(k) = kind.filter(|k| !k.is_empty()) {
            args.push(k.to_string().into());
            sql.push_str(&format!(" AND kind = ?{}", args.len()));
        }
        if let Some(c) = citizen {
            args.push((c as i64).into());
            sql.push_str(&format!(" AND id IN (SELECT event_id FROM event_actors WHERE citizen = ?{})", args.len()));
        }
        if let Some(b) = building {
            args.push((b as i64).into());
            sql.push_str(&format!(" AND building = ?{}", args.len()));
        }
        if let Some(bid) = before_id {
            args.push(bid.into());
            sql.push_str(&format!(" AND id < ?{}", args.len()));
        }
        args.push(limit.clamp(1, 500).into());
        sql.push_str(&format!(" ORDER BY id DESC LIMIT ?{}", args.len()));
        let mut st = match self.conn.prepare(&sql) {
            Ok(s) => s,
            Err(_) => return vec![],
        };
        st.query_map(rusqlite::params_from_iter(args.iter()), |r| {
            let actors: String = r.get(5)?;
            Ok(json!({
                "id": r.get::<_, i64>(0)?, "tick": r.get::<_, i64>(1)?, "day": r.get::<_, i64>(2)?, "kind": r.get::<_, String>(3)?,
                "importance": r.get::<_, i64>(4)?, "actors": serde_json::from_str::<Value>(&actors).unwrap_or(json!([])),
                "building": r.get::<_, Option<i64>>(6)?, "business": r.get::<_, Option<i64>>(7)?, "amount": r.get::<_, Option<i64>>(8)?,
                "text": r.get::<_, String>(9)?,
            }))
        })
        .map(|rows| rows.filter_map(|r| r.ok()).collect())
        .unwrap_or_default()
    }

    /// A resident's recorded events as structured events, oldest first.
    pub fn citizen_events(&self, citizen: u32, min_importance: i64) -> Vec<sentient_core::model::Event> {
        let mut v: Vec<sentient_core::model::Event> = self
            .query_events(None, None, min_importance, Some(citizen), None, None, 500)
            .into_iter()
            .filter_map(|e| {
                Some(sentient_core::model::Event {
                    id: e["id"].as_u64()?,
                    tick: e["tick"].as_u64()?,
                    kind: serde_json::from_value(e["kind"].clone()).ok()?,
                    importance: e["importance"].as_u64()? as u8,
                    actors: serde_json::from_value(e["actors"].clone()).ok()?,
                    building: e["building"].as_u64().map(|b| b as u32),
                    business: e["business"].as_u64().map(|b| b as u32),
                    amount: e["amount"].as_i64(),
                    text: e["text"].as_str()?.to_string(),
                })
            })
            .collect();
        v.sort_by_key(|e| e.id);
        v
    }

    pub fn event_by_id(&self, id: i64) -> Option<Value> {
        self.query_events(None, None, 0, None, None, Some(id.saturating_add(1)), 1).into_iter().find(|e| e["id"] == json!(id))
    }

    /// Controlled retention: drop old low-importance events; keep everything newsworthy forever.
    pub fn apply_retention(&mut self, current_day: u64) -> Result<usize, String> {
        let cutoff = current_day as i64 - 60;
        if cutoff <= 0 {
            return Ok(0);
        }
        let n = self.conn.execute("DELETE FROM events WHERE day < ?1 AND importance < 30", params![cutoff]).map_err(|e| e.to_string())?;
        self.prune_orphan_actors();
        Ok(n)
    }

    pub fn counts(&self) -> Value {
        let q = |sql: &str| -> i64 { self.conn.query_row(sql, [], |r| r.get(0)).unwrap_or(0) };
        json!({
            "events": q("SELECT COUNT(*) FROM events"), "editions": q("SELECT COUNT(*) FROM editions"),
            "snapshots": q("SELECT COUNT(*) FROM snapshots"), "stats": q("SELECT COUNT(*) FROM stats"),
            "bytes": self.file_size(),
        })
    }

    pub fn file_size(&self) -> u64 {
        let mut total = std::fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0);
        let wal = PathBuf::from(format!("{}-wal", self.path.display()));
        total += std::fs::metadata(wal).map(|m| m.len()).unwrap_or(0);
        total
    }

    pub fn integrity_check(&self) -> Result<String, String> {
        self.conn.query_row("PRAGMA quick_check", [], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())
    }

    pub fn checkpoint(&self) {
        let _ = self.conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
    }

    /// Copy history (events/editions/stats up to `tick`) into another store, for branching.
    pub fn copy_history_to(&self, other: &mut Store, tick: u64) -> Result<(), String> {
        let day = (tick / sentient_core::time::TICKS_PER_DAY) as i64;
        let tx = other.conn.transaction().map_err(|e| e.to_string())?;
        {
            let mut st = self
                .conn
                .prepare("SELECT id, tick, day, kind, importance, actors, building, business, amount, text FROM events WHERE tick <= ?1")
                .map_err(|e| e.to_string())?;
            let mut ins = tx.prepare("INSERT OR REPLACE INTO events VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)").map_err(|e| e.to_string())?;
            let mut ins_actor =
                tx.prepare("INSERT OR IGNORE INTO event_actors(event_id, citizen) VALUES (?1, ?2)").map_err(|e| e.to_string())?;
            let mut rows = st.query(params![tick as i64]).map_err(|e| e.to_string())?;
            while let Some(r) = rows.next().map_err(|e| e.to_string())? {
                let vals: Vec<rusqlite::types::Value> = (0..10).map(|i| r.get::<_, rusqlite::types::Value>(i).unwrap()).collect();
                ins.execute(rusqlite::params_from_iter(vals.iter())).map_err(|e| e.to_string())?;
                let id: i64 = r.get(0).unwrap_or(0);
                let actors: String = r.get(5).unwrap_or_default();
                for c in serde_json::from_str::<Vec<i64>>(&actors).unwrap_or_default() {
                    ins_actor.execute(params![id, c]).map_err(|e| e.to_string())?;
                }
            }
            for table in ["editions", "stats"] {
                let mut st = self.conn.prepare(&format!("SELECT day, data FROM {table} WHERE day < ?1")).map_err(|e| e.to_string())?;
                let mut ins =
                    tx.prepare(&format!("INSERT OR REPLACE INTO {table}(day, data) VALUES (?1, ?2)")).map_err(|e| e.to_string())?;
                let mut rows = st.query(params![day]).map_err(|e| e.to_string())?;
                while let Some(r) = rows.next().map_err(|e| e.to_string())? {
                    ins.execute(params![r.get::<_, i64>(0).unwrap(), r.get::<_, String>(1).unwrap()]).map_err(|e| e.to_string())?;
                }
            }
        }
        tx.commit().map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sentient_core::{new_world, WorldConfig};

    fn tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sentient-test-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("w.db")
    }

    #[test]
    fn snapshot_save_load_roundtrip() {
        let p = tmp("roundtrip");
        let mut s = Store::open(&p).unwrap();
        let mut w = new_world(1, WorldConfig { population: 30, ..Default::default() });
        w.run_days(1);
        let id = s.save_snapshot(&w, "manual", "test").unwrap();
        let back = s.load_snapshot(id).unwrap();
        assert_eq!(back.state_hash(), w.state_hash());
        let (lid, lw, problems) = s.latest_valid().unwrap().unwrap();
        assert_eq!(lid, id);
        assert!(problems.is_empty());
        assert_eq!(lw.tick, w.tick);
    }

    #[test]
    fn corrupt_snapshot_is_skipped_on_recovery() {
        let p = tmp("corrupt");
        let mut s = Store::open(&p).unwrap();
        let mut w = new_world(2, WorldConfig { population: 20, ..Default::default() });
        let good = s.save_snapshot(&w, "auto", "").unwrap();
        w.run_days(1);
        let bad = s.save_snapshot(&w, "auto", "").unwrap();
        // Simulate an interrupted/corrupted write of the newest snapshot.
        s.conn.execute("UPDATE snapshots SET data = X'00FF00' WHERE id = ?1", params![bad]).unwrap();
        let (id, _, problems) = s.latest_valid().unwrap().unwrap();
        assert_eq!(id, good);
        assert_eq!(problems.len(), 1);
    }

    #[test]
    fn auto_snapshots_are_pruned_but_manual_kept() {
        let p = tmp("prune");
        let mut s = Store::open(&p).unwrap();
        let w = new_world(3, WorldConfig { population: 10, ..Default::default() });
        s.save_snapshot(&w, "manual", "keep me").unwrap();
        for _ in 0..20 {
            s.save_snapshot(&w, "auto", "").unwrap();
        }
        for _ in 0..9 {
            s.save_snapshot(&w, "shutdown", "Saved on exit").unwrap();
        }
        let list = s.list_snapshots();
        assert_eq!(list.iter().filter(|x| x.kind == "auto").count() as i64, AUTO_SNAPSHOTS_KEPT);
        assert_eq!(list.iter().filter(|x| x.kind == "shutdown").count() as i64, SHUTDOWN_SNAPSHOTS_KEPT, "exit snapshots must not pile up");
        assert!(list.iter().any(|x| x.kind == "manual"));
    }

    #[test]
    fn events_persist_query_and_truncate() {
        let p = tmp("events");
        let mut s = Store::open(&p).unwrap();
        let mut w = new_world(4, WorldConfig { population: 50, ..Default::default() });
        w.run_days(4);
        let evs = w.drain_outbox();
        s.insert_events(&evs).unwrap();
        let all = s.query_events(None, None, 0, None, None, None, 500);
        assert!(!all.is_empty());
        let actor = evs.iter().find(|e| e.importance >= 12 && !e.actors.is_empty()).unwrap().actors[0];
        let mine = s.query_events(None, None, 0, Some(actor), None, None, 500);
        assert!(!mine.is_empty());
        assert!(mine.iter().all(|e| e["actors"].as_array().unwrap().iter().any(|a| a.as_u64() == Some(actor as u64))));
        let cut = sentient_core::time::TICKS_PER_DAY * 2;
        s.truncate_after(cut).unwrap();
        assert!(s.query_events(None, None, 0, None, None, None, 500).iter().all(|e| e["tick"].as_u64().unwrap() <= cut));
    }

    #[test]
    fn reopening_runs_no_destructive_migration() {
        let p = tmp("reopen");
        {
            let mut s = Store::open(&p).unwrap();
            s.set_meta("k", "v").unwrap();
            let w = new_world(5, WorldConfig { population: 10, ..Default::default() });
            s.save_snapshot(&w, "manual", "").unwrap();
        }
        let s = Store::open(&p).unwrap();
        assert_eq!(s.meta("k").as_deref(), Some("v"));
        assert_eq!(s.list_snapshots().len(), 1);
        assert_eq!(s.integrity_check().unwrap(), "ok");
    }
}

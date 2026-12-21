//! Minimal file + console logger with size-based rotation.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

static LOG: Mutex<Option<(File, PathBuf)>> = Mutex::new(None);
const MAX_BYTES: u64 = 5 * 1024 * 1024;

pub fn init(dir: &std::path::Path) {
    let _ = std::fs::create_dir_all(dir);
    let path = dir.join("sentient.log");
    if std::fs::metadata(&path).map(|m| m.len() > MAX_BYTES).unwrap_or(false) {
        let _ = std::fs::rename(&path, dir.join("sentient.log.1"));
    }
    if let Ok(f) = OpenOptions::new().create(true).append(true).open(&path) {
        *LOG.lock().unwrap() = Some((f, path));
    }
}

pub fn write(level: &str, msg: &str) {
    let line = format!("{} [{level}] {msg}", crate::store::now_iso());
    eprintln!("{line}");
    if let Ok(mut g) = LOG.lock() {
        if let Some((f, _)) = g.as_mut() {
            let _ = writeln!(f, "{line}");
        }
    }
}

#[macro_export]
macro_rules! info { ($($t:tt)*) => { $crate::log::write("INFO", &format!($($t)*)) } }
#[macro_export]
macro_rules! warn { ($($t:tt)*) => { $crate::log::write("WARN", &format!($($t)*)) } }
#[macro_export]
macro_rules! error { ($($t:tt)*) => { $crate::log::write("ERROR", &format!($($t)*)) } }

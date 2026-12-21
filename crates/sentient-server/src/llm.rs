//! Optional language-model adapter, DISABLED by default.
//!
//! SENTIENT never needs a model: every feature works offline. When the owner explicitly
//! enables it in `<data>/llm.json`, the "Ask a resident" feature may phrase an answer with a
//! local Ollama-compatible endpoint. Prompts contain only recorded simulation facts, output is
//! display-only (it never changes the world), and calls are limited, timed out, cached and
//! counted. Only plain `http://` endpoints on this machine or LAN are supported; nothing is
//! downloaded and no paid service is contacted.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct LlmConfig {
    pub enabled: bool,
    /// Ollama-compatible base URL, e.g. http://127.0.0.1:11434
    pub endpoint: String,
    pub model: String,
    pub daily_call_limit: u32,
    pub max_tokens: u32,
    pub timeout_secs: u64,
    /// Which features may use the model. Currently only "interview".
    pub eligible: Vec<String>,
}

impl Default for LlmConfig {
    fn default() -> Self {
        LlmConfig {
            enabled: false,
            endpoint: "http://127.0.0.1:11434".into(),
            model: String::new(),
            daily_call_limit: 40,
            max_tokens: 220,
            timeout_secs: 25,
            eligible: vec!["interview".into()],
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct LlmUsage {
    pub day: String,
    pub calls_today: u32,
    pub total_calls: u64,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub failures: u64,
    pub cache_hits: u64,
}

pub struct Llm {
    pub config: LlmConfig,
    pub usage: LlmUsage,
    cache: HashMap<String, String>,
    usage_path: PathBuf,
}

fn today() -> String {
    crate::store::now_iso()[..10].to_string()
}

impl Llm {
    pub fn load(data: &Path) -> Llm {
        let cfg_path = data.join("llm.json");
        let config = match std::fs::read_to_string(&cfg_path) {
            Ok(s) => serde_json::from_str(&s).unwrap_or_default(),
            Err(_) => {
                // Write a template so the setting is discoverable; it stays disabled.
                let _ = std::fs::write(&cfg_path, serde_json::to_string_pretty(&LlmConfig::default()).unwrap());
                LlmConfig::default()
            }
        };
        let usage_path = data.join("llm-usage.json");
        let usage = std::fs::read_to_string(&usage_path).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
        Llm { config, usage, cache: HashMap::new(), usage_path }
    }

    pub fn status(&self) -> Value {
        json!({
            "enabled": self.config.enabled, "model": self.config.model, "endpoint": self.config.endpoint,
            "dailyLimit": self.config.daily_call_limit, "maxTokens": self.config.max_tokens,
            "callsToday": if self.usage.day == today() { self.usage.calls_today } else { 0 },
            "totalCalls": self.usage.total_calls, "promptTokens": self.usage.prompt_tokens,
            "completionTokens": self.usage.completion_tokens, "tokensUsed": self.usage.prompt_tokens + self.usage.completion_tokens,
            "failures": self.usage.failures, "cacheHits": self.usage.cache_hits,
        })
    }

    fn save_usage(&self) {
        let _ = std::fs::write(&self.usage_path, serde_json::to_string_pretty(&self.usage).unwrap_or_default());
    }

    /// Check whether a call is allowed right now; returns the reason if not.
    pub fn permit(&mut self, feature: &str) -> Result<(), String> {
        if !self.config.enabled {
            return Err("the language model is turned off".into());
        }
        if !self.config.eligible.iter().any(|f| f == feature) {
            return Err(format!("'{feature}' is not allowed to use the language model"));
        }
        if self.config.model.trim().is_empty() {
            return Err("no model is configured in llm.json".into());
        }
        if self.usage.day != today() {
            self.usage.day = today();
            self.usage.calls_today = 0;
        }
        if self.usage.calls_today >= self.config.daily_call_limit {
            return Err("today's call limit has been reached".into());
        }
        Ok(())
    }

    pub fn cached(&mut self, key: &str) -> Option<String> {
        let hit = self.cache.get(key).cloned();
        if hit.is_some() {
            self.usage.cache_hits += 1;
            self.save_usage();
        }
        hit
    }

    pub fn record(&mut self, key: String, result: &Result<(String, u64, u64), String>) {
        self.usage.calls_today += 1;
        self.usage.total_calls += 1;
        match result {
            Ok((text, p, c)) => {
                self.usage.prompt_tokens += p;
                self.usage.completion_tokens += c;
                if self.cache.len() > 300 {
                    self.cache.clear();
                }
                self.cache.insert(key, text.clone());
            }
            Err(_) => self.usage.failures += 1,
        }
        self.save_usage();
    }
}

/// Call an Ollama-compatible `/api/generate` endpoint. Blocking; run off the simulation thread.
pub fn generate(cfg: &LlmConfig, prompt: &str) -> Result<(String, u64, u64), String> {
    let body =
        json!({"model": cfg.model, "prompt": prompt, "stream": false, "options": {"num_predict": cfg.max_tokens, "temperature": 0.7}})
            .to_string();
    let resp = http_post_json(&cfg.endpoint, "/api/generate", &body, Duration::from_secs(cfg.timeout_secs))?;
    let v: Value = serde_json::from_str(&resp).map_err(|e| format!("model returned invalid JSON: {e}"))?;
    let text = v["response"].as_str().ok_or("model response had no text")?.trim().to_string();
    if text.is_empty() {
        return Err("model returned an empty answer".into());
    }
    Ok((text, v["prompt_eval_count"].as_u64().unwrap_or(0), v["eval_count"].as_u64().unwrap_or(0)))
}

fn http_post_json(base: &str, path: &str, body: &str, timeout: Duration) -> Result<String, String> {
    let rest = base.strip_prefix("http://").ok_or("only plain http:// endpoints on this machine or network are supported")?;
    let (hostport, prefix) = match rest.find('/') {
        Some(i) => (&rest[..i], rest[i..].trim_end_matches('/')),
        None => (rest, ""),
    };
    let addr = hostport.to_socket_addrs().map_err(|e| format!("cannot resolve {hostport}: {e}"))?.next().ok_or("no address")?;
    let mut s = TcpStream::connect_timeout(&addr, timeout).map_err(|e| format!("cannot reach the model at {hostport}: {e}"))?;
    s.set_read_timeout(Some(timeout)).ok();
    s.set_write_timeout(Some(timeout)).ok();
    let req = format!(
        "POST {prefix}{path} HTTP/1.1\r\nHost: {hostport}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut raw = Vec::new();
    s.read_to_end(&mut raw).map_err(|e| format!("model timed out or disconnected: {e}"))?;
    let text = String::from_utf8_lossy(&raw).to_string();
    let (head, body) = text.split_once("\r\n\r\n").ok_or("malformed HTTP response")?;
    let status = head.lines().next().unwrap_or("");
    if !status.contains(" 200") {
        return Err(format!("model endpoint answered: {status}"));
    }
    if head.to_ascii_lowercase().contains("transfer-encoding: chunked") {
        // De-chunk
        let mut out = String::new();
        let mut rest = body;
        while let Some((size, after)) = rest.split_once("\r\n") {
            let n = usize::from_str_radix(size.trim(), 16).unwrap_or(0);
            if n == 0 || after.len() < n {
                break;
            }
            out.push_str(&after[..n]);
            rest = after[n..].trim_start_matches("\r\n");
        }
        return Ok(out);
    }
    Ok(body.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn disabled_by_default_and_gated() {
        let dir = std::env::temp_dir().join(format!("sentient-llm-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let mut l = Llm::load(&dir);
        assert!(!l.config.enabled);
        assert!(l.permit("interview").is_err());
        l.config.enabled = true;
        l.config.model = "test".into();
        assert!(l.permit("narration").is_err(), "features must be explicitly eligible");
        l.config.daily_call_limit = 1;
        assert!(l.permit("interview").is_ok());
        l.record("k".into(), &Ok(("hi".into(), 10, 5)));
        assert!(l.permit("interview").is_err(), "daily limit enforced");
        assert_eq!(l.usage.prompt_tokens + l.usage.completion_tokens, 15);
        assert_eq!(l.cached("k").as_deref(), Some("hi"));
    }

    #[test]
    fn talks_to_an_ollama_compatible_endpoint() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let (mut c, _) = listener.accept().unwrap();
            let mut buf = [0u8; 4096];
            let _ = c.read(&mut buf);
            let body = r#"{"response":" I keep thinking about the bakery. ","prompt_eval_count":42,"eval_count":9}"#;
            let _ = write!(c, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}", body.len(), body);
        });
        let cfg = LlmConfig {
            enabled: true,
            endpoint: format!("http://127.0.0.1:{port}"),
            model: "m".into(),
            timeout_secs: 5,
            ..Default::default()
        };
        let (t, p, c) = generate(&cfg, "hello").unwrap();
        assert_eq!(t, "I keep thinking about the bakery.");
        assert_eq!((p, c), (42, 9));
    }

    #[test]
    fn unreachable_endpoint_fails_gracefully() {
        let cfg =
            LlmConfig { enabled: true, endpoint: "http://127.0.0.1:9".into(), model: "m".into(), timeout_secs: 1, ..Default::default() };
        assert!(generate(&cfg, "hello").is_err());
        let https = LlmConfig { endpoint: "https://example.com".into(), ..cfg };
        assert!(generate(&https, "x").is_err());
    }
}

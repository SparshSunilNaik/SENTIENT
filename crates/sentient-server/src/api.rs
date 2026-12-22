//! HTTP + WebSocket API. Handlers only forward requests to the simulation thread.

use crate::engine::{Reply, Request, Responder};
use axum::body::Bytes;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, Query, State};
use axum::http::{header, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use rust_embed::RustEmbed;
use sentient_core::control::{Intervention, Mode};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::Sender;
use std::sync::Arc;
use tokio::sync::{broadcast, oneshot};

#[derive(RustEmbed)]
#[folder = "../../web/dist"]
struct Assets;

#[derive(Clone)]
pub struct AppState {
    pub tx: Sender<(Request, Responder)>,
    pub frames: broadcast::Sender<Arc<String>>,
    pub web_dir: Option<PathBuf>,
    pub shutdown: Arc<tokio::sync::Notify>,
    /// Port the server listens on, for Host/Origin checks.
    pub port: u16,
    /// Extra host names allowed when the owner explicitly opts in to remote access.
    pub allow_any_host: bool,
}

/// Only this machine may use the API. Browsers attach the page's origin to cross-site
/// requests, and DNS-rebinding attacks show up as a foreign Host header; both are refused.
fn local_authority(value: &str, port: u16) -> bool {
    let v = value.trim().to_ascii_lowercase();
    ["127.0.0.1", "localhost", "[::1]"].iter().any(|h| v == format!("{h}:{port}") || (port == 80 && v == *h))
}

/// A download name safe to put in a header: lowercase letters, digits, dots and dashes only.
fn safe_filename(name: &str) -> String {
    let mut out: String = name
        .chars()
        .map(|c| c.to_ascii_lowercase())
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' { c } else { '-' })
        .collect();
    out.truncate(100);
    let out = out.trim_matches(|c| c == '-' || c == '.').to_string();
    if out.is_empty() {
        "sentient-download".into()
    } else {
        out
    }
}

async fn guard(State(s): State<AppState>, req: axum::extract::Request, next: axum::middleware::Next) -> Response {
    let mut resp = match check_request(&s, &req) {
        Some(refusal) => refusal,
        None => next.run(req).await,
    };
    // Nobody may frame the app (clickjacking) or sniff content types.
    let h = resp.headers_mut();
    h.insert(header::X_FRAME_OPTIONS, header::HeaderValue::from_static("DENY"));
    h.insert(header::X_CONTENT_TYPE_OPTIONS, header::HeaderValue::from_static("nosniff"));
    h.insert(header::REFERRER_POLICY, header::HeaderValue::from_static("no-referrer"));
    if !h.contains_key(header::CONTENT_SECURITY_POLICY) {
        h.insert(header::CONTENT_SECURITY_POLICY, header::HeaderValue::from_static("frame-ancestors 'none'"));
    }
    resp
}

/// A browser Origin that is exactly this server's own address.
fn same_origin(origin: &str, host: &str) -> bool {
    !host.is_empty() && origin.strip_prefix("http://").map(|a| a.eq_ignore_ascii_case(host)).unwrap_or(false)
}

/// In remote mode the Host must be an IP address or localhost. A DNS name could be pointed at
/// this machine by a hostile site (DNS rebinding), making its pages "same origin".
fn literal_host(host: &str) -> bool {
    let h = host.trim();
    if let Some(rest) = h.strip_prefix('[') {
        return rest.split(']').next().map(|ip| ip.parse::<std::net::Ipv6Addr>().is_ok()).unwrap_or(false);
    }
    let name = h.rsplit_once(':').map(|(n, port)| if port.chars().all(|c| c.is_ascii_digit()) { n } else { h }).unwrap_or(h);
    name.parse::<std::net::Ipv4Addr>().is_ok() || name.eq_ignore_ascii_case("localhost")
}

/// Returns a refusal if the request did not come from this computer's own pages.
fn check_request(s: &AppState, req: &axum::extract::Request) -> Option<Response> {
    let refuse = || {
        Some(
            (StatusCode::FORBIDDEN, Json(json!({"error": "SENTIENT only accepts requests from this computer's own pages"})))
                .into_response(),
        )
    };
    let host = req.headers().get(header::HOST).and_then(|h| h.to_str().ok()).unwrap_or("");
    let origin = req.headers().get(header::ORIGIN).and_then(|o| o.to_str().ok());
    if s.allow_any_host {
        // Remote viewing was explicitly enabled. Pages from other sites still may not
        // drive the app: a browser's Origin must be the app's own address.
        if !literal_host(host) || origin.map(|o| !same_origin(o, host)).unwrap_or(false) {
            return refuse();
        }
        return None;
    }
    {
        let host_ok = local_authority(host, s.port);
        let origin_ok = match origin {
            None => true,
            Some(o) => o.strip_prefix("http://").map(|a| local_authority(a, s.port)).unwrap_or(false),
        };
        if !host_ok || !origin_ok {
            return refuse();
        }
    }
    None
}

async fn ask(st: &AppState, req: Request) -> Result<Reply, String> {
    let (tx, rx) = oneshot::channel();
    st.tx.send((req, tx)).map_err(|_| "simulation is not running".to_string())?;
    rx.await.map_err(|_| "simulation did not answer".to_string())?
}

fn respond(r: Result<Reply, String>) -> Response {
    match r {
        Ok(Reply::Json(v)) => Json(v).into_response(),
        Ok(Reply::Bytes(b, name)) => (
            [
                (header::CONTENT_TYPE, "application/octet-stream".to_string()),
                (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{}\"", safe_filename(&name))),
            ],
            b,
        )
            .into_response(),
        Ok(Reply::Html(html, name)) => (
            [
                (header::CONTENT_TYPE, "text/html; charset=utf-8".to_string()),
                (header::CONTENT_DISPOSITION, format!("inline; filename=\"{}\"", safe_filename(&name))),
                // The saved newspaper is static: no scripts, no outside resources.
                (
                    header::CONTENT_SECURITY_POLICY,
                    "default-src 'none'; style-src 'unsafe-inline'; img-src data:; frame-ancestors 'none'".to_string(),
                ),
            ],
            html,
        )
            .into_response(),
        Err(e) => (StatusCode::BAD_REQUEST, Json(json!({"error": e}))).into_response(),
    }
}

async fn go(st: AppState, req: Request) -> Response {
    respond(ask(&st, req).await)
}

fn qp<T: std::str::FromStr>(q: &HashMap<String, String>, k: &str) -> Option<T> {
    q.get(k).and_then(|v| v.parse().ok())
}

#[derive(Deserialize)]
struct ControlBody {
    action: String,
    speed: Option<usize>,
}

#[derive(Deserialize)]
struct ModeBody {
    mode: Mode,
}

#[derive(Deserialize)]
struct ExperimentBody {
    intervention: Intervention,
    days: Option<u32>,
}

#[derive(Deserialize)]
struct LabelBody {
    label: Option<String>,
    snapshot: Option<i64>,
}

#[derive(Deserialize)]
struct ScenarioBody {
    name: Option<String>,
}

#[derive(Deserialize)]
struct AskBody {
    question: String,
}

#[derive(Deserialize)]
struct NewWorldBody {
    name: String,
    seed: Option<String>,
    population: Option<u32>,
}

pub fn router(state: AppState) -> Router {
    Router::new()
        .route("/api/health", get(|| async { Json(json!({"ok": true, "name": "SENTIENT", "version": env!("CARGO_PKG_VERSION")})) }))
        .route("/api/world", get(|State(s): State<AppState>| go(s, Request::Static)))
        .route("/api/frame", get(|State(s): State<AppState>| go(s, Request::Frame)))
        .route("/api/summary", get(|State(s): State<AppState>| go(s, Request::Summary)))
        .route("/api/metrics", get(|State(s): State<AppState>| go(s, Request::Metrics)))
        .route(
            "/api/citizens",
            get(|State(s): State<AppState>, Query(q): Query<HashMap<String, String>>| go(s, Request::Citizens(q.get("q").cloned()))),
        )
        .route("/api/citizen/{id}", get(|State(s): State<AppState>, Path(id): Path<u32>| go(s, Request::Citizen(id))))
        .route(
            "/api/citizen/{id}/ask",
            post(|State(s): State<AppState>, Path(id): Path<u32>, Json(b): Json<AskBody>| {
                go(s, Request::Interview { citizen: id, question: b.question })
            }),
        )
        .route("/api/citizen/{id}/life", get(|State(s): State<AppState>, Path(id): Path<u32>| go(s, Request::LifeStory(id))))
        .route("/api/scenarios", get(|State(s): State<AppState>| go(s, Request::Scenarios)))
        .route(
            "/api/scenarios/{id}",
            post(|State(s): State<AppState>, Path(id): Path<String>, Json(b): Json<ScenarioBody>| {
                go(s, Request::CreateScenario { id, name: b.name.unwrap_or_default() })
            }),
        )
        .route("/api/community", get(|State(s): State<AppState>| go(s, Request::Community)))
        .route(
            "/api/spread",
            get(|State(s): State<AppState>, Query(q): Query<HashMap<String, String>>| {
                go(s, Request::Spread { key: qp(&q, "key"), event: qp(&q, "event") })
            }),
        )
        .route("/api/chronicle/{day}/html", get(|State(s): State<AppState>, Path(day): Path<u64>| go(s, Request::EditionHtml(day))))
        .route("/api/building/{id}", get(|State(s): State<AppState>, Path(id): Path<u32>| go(s, Request::Building(id))))
        .route("/api/economy", get(|State(s): State<AppState>| go(s, Request::Economy)))
        .route(
            "/api/society",
            get(|State(s): State<AppState>, Query(q): Query<HashMap<String, String>>| {
                go(s, Request::Society(qp(&q, "min").unwrap_or(0.15)))
            }),
        )
        .route(
            "/api/chronicle",
            get(|State(s): State<AppState>, Query(q): Query<HashMap<String, String>>| {
                go(s, Request::Chronicle { before: qp(&q, "before"), limit: qp(&q, "limit").unwrap_or(60) })
            }),
        )
        .route("/api/chronicle/{day}", get(|State(s): State<AppState>, Path(day): Path<u64>| go(s, Request::Edition(day))))
        .route(
            "/api/events",
            get(|State(s): State<AppState>, Query(q): Query<HashMap<String, String>>| {
                let req = Request::Events {
                    q: q.get("q").cloned(),
                    kind: q.get("kind").cloned(),
                    min: qp(&q, "min").unwrap_or(0),
                    citizen: qp(&q, "citizen"),
                    building: qp(&q, "building"),
                    before: qp(&q, "before"),
                    limit: qp(&q, "limit").unwrap_or(100),
                };
                go(s, req)
            }),
        )
        .route("/api/event/{id}", get(|State(s): State<AppState>, Path(id): Path<i64>| go(s, Request::Event(id))))
        .route(
            "/api/control",
            post(|State(s): State<AppState>, Json(b): Json<ControlBody>| async move {
                let req = match b.action.as_str() {
                    "pause" => Request::Pause(true),
                    "resume" => Request::Pause(false),
                    "speed" => Request::Speed(b.speed.unwrap_or(1)),
                    _ => return respond(Err("unknown action".into())),
                };
                go(s, req).await
            }),
        )
        .route("/api/mode", post(|State(s): State<AppState>, Json(b): Json<ModeBody>| go(s, Request::SetMode(b.mode))))
        .route("/api/intervene", post(|State(s): State<AppState>, Json(iv): Json<Intervention>| go(s, Request::Intervene(iv))))
        .route(
            "/api/experiment",
            post(|State(s): State<AppState>, Json(b): Json<ExperimentBody>| {
                go(s, Request::Experiment { intervention: b.intervention, days: b.days.unwrap_or(14) })
            }),
        )
        .route("/api/snapshots", get(|State(s): State<AppState>| go(s, Request::Snapshots)))
        .route("/api/save", post(|State(s): State<AppState>, Json(b): Json<LabelBody>| go(s, Request::Save(b.label.unwrap_or_default()))))
        .route(
            "/api/branch",
            post(|State(s): State<AppState>, Json(b): Json<LabelBody>| {
                go(s, Request::BranchFrom { snapshot: b.snapshot, label: b.label.unwrap_or_default() })
            }),
        )
        .route(
            "/api/worlds",
            get(|State(s): State<AppState>| go(s, Request::Worlds)).post(|State(s): State<AppState>, Json(b): Json<NewWorldBody>| {
                let seed = b.seed.as_deref().and_then(|x| x.trim().parse::<u64>().ok()).unwrap_or_else(crate::random_seed);
                go(s, Request::NewWorld { name: b.name, seed, population: b.population.unwrap_or(50) })
            }),
        )
        .route("/api/worlds/{name}/open", post(|State(s): State<AppState>, Path(n): Path<String>| go(s, Request::OpenWorld(n))))
        .route(
            "/api/compare",
            get(|State(s): State<AppState>, Query(q): Query<HashMap<String, String>>| {
                go(s, Request::Compare { a: q.get("a").cloned().unwrap_or_default(), b: q.get("b").cloned().unwrap_or_default() })
            }),
        )
        .route("/api/export", get(|State(s): State<AppState>| go(s, Request::Export)))
        .route(
            "/api/import",
            post(|State(s): State<AppState>, Query(q): Query<HashMap<String, String>>, body: Bytes| {
                go(s, Request::Import { bytes: body.to_vec(), name: q.get("name").cloned().unwrap_or_default() })
            }),
        )
        .route(
            "/api/shutdown",
            post(|State(s): State<AppState>| async move {
                s.shutdown.notify_one();
                Json(json!({"ok": true, "message": "Saving and shutting down"}))
            }),
        )
        .route("/ws", get(ws_handler))
        .fallback(static_handler)
        .layer(axum::middleware::from_fn_with_state(state.clone(), guard))
        .with_state(state)
        .layer(axum::extract::DefaultBodyLimit::max(64 * 1024 * 1024))
}

async fn ws_handler(ws: WebSocketUpgrade, State(s): State<AppState>) -> Response {
    ws.on_upgrade(move |socket| ws_loop(socket, s))
}

async fn ws_loop(mut socket: WebSocket, s: AppState) {
    let mut rx = s.frames.subscribe();
    if let Ok(Reply::Json(v)) = ask(&s, Request::Frame).await {
        if socket.send(Message::Text(v.to_string().into())).await.is_err() {
            return;
        }
    }
    loop {
        tokio::select! {
            msg = rx.recv() => match msg {
                Ok(frame) => {
                    if socket.send(Message::Text(frame.as_str().into())).await.is_err() {
                        return;
                    }
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => return,
            },
            incoming = socket.recv() => match incoming {
                Some(Ok(Message::Close(_))) | None | Some(Err(_)) => return,
                _ => {}
            }
        }
    }
}

async fn static_handler(State(s): State<AppState>, uri: Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    if path.starts_with("api/") {
        return (StatusCode::NOT_FOUND, Json(json!({"error": "unknown endpoint"}))).into_response();
    }
    if let Some(dir) = &s.web_dir {
        // Only plain relative components: no "..", no drive letters, no absolute paths.
        let safe = std::path::Path::new(path).components().all(|c| matches!(c, std::path::Component::Normal(_)));
        let p = dir.join(path);
        let p = if safe && p.is_file() { p } else { dir.join("index.html") };
        return match std::fs::read(&p) {
            Ok(b) => {
                let mime = mime_guess::from_path(&p).first_or_octet_stream();
                ([(header::CONTENT_TYPE, mime.as_ref().to_string())], b).into_response()
            }
            Err(_) => (StatusCode::NOT_FOUND, "UI not built").into_response(),
        };
    }
    let asset = Assets::get(path).map(|a| (a, path)).or_else(|| Assets::get("index.html").map(|a| (a, "index.html")));
    match asset {
        Some((a, p)) => {
            let mime = mime_guess::from_path(p).first_or_octet_stream();
            let cache = if p == "index.html" { "no-cache" } else { "public, max-age=31536000, immutable" };
            ([(header::CONTENT_TYPE, mime.as_ref().to_string()), (header::CACHE_CONTROL, cache.to_string())], a.data.into_owned()).into_response()
        }
        None => (
            StatusCode::OK,
            [(header::CONTENT_TYPE, "text/html; charset=utf-8".to_string())],
            "<h1>SENTIENT</h1><p>The simulation is running, but the web UI was not built into this binary. Build it with <code>npm run build</code> in <code>web/</code> and rebuild the server.</p>".to_string(),
        )
            .into_response(),
    }
}

#[allow(dead_code)]
fn _value(_: Value) {}

#[cfg(test)]
mod tests {
    use super::{literal_host, local_authority, safe_filename, same_origin};

    #[test]
    fn download_names_cannot_break_headers() {
        assert_eq!(safe_filename("sentinel-eldercombe-no12.html"), "sentinel-eldercombe-no12.html");
        assert_eq!(safe_filename("Evil\"<b>x</b>\r\nSet-Cookie: a.sentient"), "evil--b-x--b---set-cookie--a.sentient");
        assert_eq!(safe_filename("\"\"\""), "sentient-download");
    }

    #[test]
    fn remote_mode_refuses_dns_names() {
        assert!(literal_host("192.168.1.5:7878"));
        assert!(literal_host("[::1]:7878"));
        assert!(literal_host("localhost:7878"));
        assert!(!literal_host("evil.example:7878"));
        assert!(!literal_host("192.168.1.5.nip.io:7878"));
        assert!(!literal_host(""));
    }

    #[test]
    fn remote_mode_still_refuses_other_sites() {
        assert!(same_origin("http://192.168.1.5:7878", "192.168.1.5:7878"));
        assert!(!same_origin("http://evil.example", "192.168.1.5:7878"));
        assert!(!same_origin("null", "192.168.1.5:7878"));
        assert!(!same_origin("http://192.168.1.5:7878", ""));
    }

    #[test]
    fn only_local_hosts_and_origins_are_accepted() {
        assert!(local_authority("127.0.0.1:7878", 7878));
        assert!(local_authority("localhost:7878", 7878));
        assert!(!local_authority("attacker.example", 7878));
        assert!(!local_authority("attacker.example:7878", 7878));
        assert!(!local_authority("127.0.0.1:9999", 7878));
        assert!(!local_authority("127.0.0.1.evil.com:7878", 7878));
    }
}

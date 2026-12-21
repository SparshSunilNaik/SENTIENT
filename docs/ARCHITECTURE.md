# Architecture

```
┌────────────────────────── browser (Edge app window or any browser) ───────────────────────────┐
│  React + TypeScript UI (web/)                                                                  │
│  ├─ Canvas-2D isometric renderer (web/src/render) — CPU-backed canvases, cached static layer  │
│  ├─ Views: World · Residents · Society · Economy · Chronicle · Laboratory                       │
│  └─ LiveFeed: WebSocket frames → per-resident interpolation tracks                            │
└───────────────▲───────────────────────────────────────────────▲───────────────────────────────┘
                │ HTTP JSON (queries, commands)                  │ WebSocket (live frames ≤15 Hz)
┌───────────────┴───────────────── sentient.exe (crates/sentient-server) ───────────────────────┐
│  axum on 127.0.0.1:7878 ──► mpsc request channel ──► Simulation thread (Engine)                │
│                                                       ├─ owns the authoritative World          │
│                                                       ├─ fixed-timestep loop, speed control    │
│                                                       ├─ sole SQLite writer (Store)            │
│                                                       └─ broadcasts frames                     │
│  Optional LLM adapter (off by default) runs on its own thread for "Ask a resident" only        │
└───────────────────────────────────────────────┬───────────────────────────────────────────────┘
                                                │ pure library calls
┌───────────────────────────────────────────────┴─────────── crates/sentient-core ──────────────┐
│  World state + step(): agents (needs, utility decisions), social, memory, economy, daily      │
│  processes, chronicle, invariants, control (interventions), views (JSON), worldgen, map/A*    │
│  No I/O, no threads, no clocks. Seeded PRNG. Serializable with serde.                          │
└────────────────────────────────────────────────────────────────────────────────────────────────┘
```

## Decisions and reasons

| Decision | Why |
|---|---|
| Rust core with no I/O | Deterministic, fast, testable headlessly; the same code runs in tests, CLI and server. |
| Single simulation thread | Determinism is easier than with parallel stepping; the measured cost (≈54 µs per tick at 500 residents on the target CPU) left no need for parallelism. |
| Localhost web app instead of Electron/Tauri | No native GPU/webview dependency to fight; the same app runs from any browser. The Windows launcher opens Edge in app mode with `--disable-gpu`, which looks and behaves like a desktop window. |
| Canvas 2D on CPU-backed canvases (`willReadFrequently`) | On the target laptop Edge routes canvas through the faulty RTX 4050 (ANGLE/D3D11) and offscreen canvases came back empty. CPU canvases render correctly regardless of GPU state. |
| Cached static layer | Terrain, buildings, trees and lighting are rendered once into an oversized screen cache; each frame blits it and draws residents. Buildings/trees in front of a resident are redrawn clipped to that resident, preserving depth order. |
| SQLite, one file per world | Simple, robust, transactional; a timeline branch is just another file. |
| Server is the only writer | The UI never computes outcomes; it renders what the server reports. |
| UI embedded in the binary (rust-embed) | One executable to copy; no separate web server. |

## Data flow per tick (one virtual minute)

1. `daily::end_of_day` at midnight: publish the edition for the finished day, then attendance and careers, wages and rent, housing, entrepreneurship, migration, statistics, milestones.
2. `daily::hourly` on the hour: weather transitions, gatherings.
3. `economy::on_tick`: restocking before opening, the 07:00 hiring round, hourly visitor sales.
4. `agents::update_citizens`: needs decay, travel one tile along the path, perform activity, decide when done.
5. Occupancy rebuilt; `social::interactions` among co-located residents; `social::check_commitments` resolves meetups.

The engine flushes new events to SQLite after each batch of ticks, stores the newspaper and statistics at each new day, takes an automatic snapshot at most once per 45 real seconds per virtual day and every 5 real minutes, and broadcasts a frame at most every 66 ms.

## Repository layout

```
crates/sentient-core      simulation library (+ tests/simulation.rs, examples/)
crates/sentient-server    sentient binary: engine, store, api, llm adapter, CLI
web/                      React UI, renderer, e2e scripts (e2e/*.mjs)
scripts/windows/          launcher, stop/update scripts, build and benchmark scripts
docs/                     documentation and real screenshots
.github/workflows/ci.yml  CI: fmt, clippy, tests on Linux + Windows, web checks, Windows package
```

## v0.9.5 modules
| Module | Role |
|---|---|
| `lifecycle.rs` | Ageing, schooling, births, deaths, inheritance, leaving home |
| `ambitions.rs` | Long-term plans, careers and promotions, job and home histories |
| `info.rs` | Beliefs, news and rumour spread, settling rumours |
| `community.rs` | Districts, clubs, neighbours |
| `development.rs` | Construction, renovation, inward investment |
| `lifestory.rs` | Chaptered life stories from records |
| `scenarios.rs` | Reproducible scenario library |
| `web/src/render/director.ts` | Spectator-mode camera director: picks shots from live events, crowds, building sites and residents' journeys |
| `web/src/audio.ts` | Optional Web Audio soundscape (synthesised, off by default) |

**Renderer caching.** Terrain, buildings and props are drawn into two cached layers, day and night (lit windows and lamp glow), which are cross-faded each frame by the light level. A layer is redrawn only when the world, zoom or window size changes, or the camera leaves the cached margin. The night layer is also redrawn, at most every 2.5 s, when windows switch on or off. During a smooth zoom the cache is scaled, then redrawn once the zoom settles. Season changes rebuild the artwork, rate-limited at high speeds.

**HTTP hardening.** Every response carries `X-Frame-Options: DENY`, `Content-Security-Policy: frame-ancestors 'none'`, `X-Content-Type-Options: nosniff` and `Referrer-Policy: no-referrer`. Download names are sanitised.

# SENTIENT — Development Progress Log

Persistent record so work can resume after interruption. Newest entries at the bottom.

## Environment
- Controller: Mac (Claude Code). Runtime/build target: Windows laptop `<user>@<laptop-ip>` (kept out of the repository) (key auth, cmd default shell).
- Windows workspace: `C:\SENTIENT`. Rust 1.100.1 (MSVC, installed via rustup), Node 26, Git, VS Build Tools 2026.
- Windows `gh` token is invalid → pushes happen from the Mac; Windows pulls from the public repo.

## Log
- Core simulation crate (`crates/sentient-core`): world generation, needs, utility decisions with explanations,
  bounded salience memory, relationships/romance/rivalry, commitments, gossip/influence, economy with exact
  money conservation, housing, migration, weather, chronicle, invariants, interventions. 32 tests passing.
- Server (`crates/sentient-server`): SQLite (WAL, migrations, checksummed compressed snapshots, recovery,
  retention), single-writer simulation thread, HTTP + WebSocket API, CLI (serve/headless/new/bench/check/export/import).
- Web UI (`web/`): Canvas-2D isometric renderer with procedural art, day/night, weather; World, Residents,
  Society, Economy, Chronicle, Laboratory views. Verified with Playwright (Chrome on Mac, Edge on Windows).
- Windows: built in C:\SENTIENT\src, installed to C:\SENTIENT\app\sentient.exe. All tests pass on Windows.
- GPU finding: Edge on the laptop routes canvas through the broken RTX 4050 (ANGLE D3D11) and offscreen canvases
  came back empty. Fixed by CPU-backed canvases (`willReadFrequently`) + render self-check + launcher opening Edge
  app window with --disable-gpu.
- Long-run balance tuned (friendship selectivity, romance rarity, natural breakups, outside spending, rival avoidance).
- 4-year stress run on Windows (250 residents): 0 invariant violations, 51 s, DB 7.3 MB.

- Renderer static-layer cache (whole-town 53-81 ms -> ~1 ms per frame on the laptop); night ground tint fix.
- Meetup scheduler fix (stood-up rate 81 -> 6 per month).
- Optional, disabled-by-default local LLM adapter for "Ask a resident"; offline answers by default.
- Independent review findings fixed (API Host/Origin guard, import trial-run, bounded decompression,
  panic recovery, departed partners, static path safety, LLM client robustness, schema v2 event index).
- Windows: demo world (Eldercombe) running on 127.0.0.1:7878; clean world `main` (Ashhaven) prepared.

## v0.9.5 (enhancement and hardening)
- Backup of owner worlds before any change: C:\SENTIENT\backups\v0.9.0-20261221-2157 (verified with `sentient check`). Baseline benchmark: artifacts\bench-v0.9.0.json.
- World schema 2 (serde defaults + deterministic migration). New modules: lifecycle, ambitions, info, community, development, lifestory, scenarios.
- Long-run fixes: pensions before rent (evictions 246-468 -> 0), news/rumour spread tuning, labour slack, minors' relations bounded.
- Frontend: Mind/family/life story, community and spread views, Sentinel sections, scenario library, seasons and new art, spectator director, ambient sound, settings, first-run guide.
- Security review (independent agent): no critical/high; all medium/low items fixed with tests.
- Render regression found at dusk (200 ms redraws) and fixed with cross-faded day/night cache layers.
- Windows: 62 Rust + 6 web + 23 e2e (Edge) pass; benchmarks at 50-1000; owner worlds migrated; Millhaven (`heritage`) added; v0.9.5 running on 127.0.0.1:7878 with Eldercombe.

## v1.0.0 (release and maintenance mode)
- Owner accepted v0.9.5 hands-on and approved 1.0. Pre-release backup: C:\SENTIENT\backups\v0.9.5-pre-v1.0.0-20261222-1856 (byte for byte, SHA256SUMS).
- Final independent audit: data-folder rewind by concurrent check/export/second server (fixed with a lock and read-only opening), plus smaller security and robustness fixes. Testing found and fixed toddler meetups, same-morning double hiring and life-story text issues.
- README redesigned with 23 screenshots, a banner and an animated preview from a reproducible world (seed 5505) on the final build in Edge on Windows.
- Release commit 6a9772a, tag v1.0.0, GitHub Release with the CI-built Windows archive (tested). Windows runtime runs the release executable with Eldercombe.

## Status
v1.0.0 released; maintenance mode. See docs/HANDOVER.md.

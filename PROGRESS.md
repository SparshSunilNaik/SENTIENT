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

## Status
v0.1-v0.9 complete; see docs/HANDOVER.md. Next action: owner acceptance on the desktop, then tag v1.0.

# Handover

## A. Project state
| | |
|---|---|
| Version | 0.9.0 (v1.0 is reserved for after your hands-on acceptance) |
| Repository | https://github.com/SparshSunilNaik/SENTIENT (public) |
| Branch | `main` |
| Last code commit before this handover | `d85b09e` (review fixes); this document is in the commit after it — `git log -1` shows the final SHA |
| Working tree | clean at handover (Mac and Windows checkouts) |
| CI | GitHub Actions: Rust on Ubuntu and Windows, web checks, Windows package. Earlier runs green; see the Actions tab for the final commit |

## B. Infrastructure
- **SSH:** from the Mac, `ssh <user>@<laptop-ip>` (the address and account are kept out of the repository) (existing ED25519 key, host key already in `known_hosts`). The default remote shell is `cmd`.
- **Windows workspace:** `C:\SENTIENT` — `src\` (git checkout), `app\sentient.exe` (current build), `data\` (your towns), `test-data\` (test and benchmark worlds; safe to delete), `artifacts\` (benchmarks, screenshots), launchers in the root.
- **Installed on the laptop:** Rust 1.100.1 via rustup (MSVC toolchain, in your user profile). Already present and used: VS Build Tools 2026, Node.js 26, Git 2.55, Microsoft Edge 159.
- **Not changed:** drivers, GPU settings, firewall, services, startup items, registry. Nothing starts with Windows.
- **Service configuration:** `sentient.exe serve` on `127.0.0.1:7878` only. The API refuses requests whose Host or Origin isn't this computer. Data lives in `C:\SENTIENT\data`. Optional model settings are in `C:\SENTIENT\data\llm.json` (disabled).
- **GitHub from Windows:** the `gh` token stored on the laptop is invalid, so pushes were made from the Mac and Windows pulls the public repository. Run `gh auth login` on the laptop if you want to push from there.

## C. Feature completion
| Milestone | Status | Evidence |
|---|---|---|
| v0.1 Living world foundation | **Complete and verified** | Seeded town, clock, pause/speed, routines, A* movement, needs, headless mode; tests for routines, determinism, blocked paths, multi-year runs |
| v0.2 Autonomous intelligence | **Complete and verified** | 8 traits, bounded salient memory, utility decisions with stored explanations; tests show personality changes individual utilities and town-level behaviour |
| v0.3 Relationships and society | **Complete and verified** | Friends, rivals, family, romance and breakups, trust, gossip and influence, reputation, meetups and broken promises, dialogue, social graph; persists across restarts |
| v0.4 Economy and infrastructure | **Complete and verified** | Conserved ledger, jobs, wages, rent, shops, exports, visitors, hiring, layoffs, closures, new businesses, evictions, relocation; tests for closures and housing pressure |
| v0.5 Visual city | **Complete and verified, with one measurement gap** | Procedural isometric city, day/night, weather, residents and animation; Windows screenshots in `docs/screenshots`. The on-screen frame rate on the laptop's desktop was not measured (see F) |
| v0.6 Beautiful interface | **Complete and verified** | Horizontal navigation; World, Residents, Society, Economy, Chronicle and Laboratory views; 15 end-to-end checks pass in Edge on the laptop |
| v0.7 Chronicle and history | **Complete and verified** | Daily editions citing event ids, archive, search, biographies, timelines, milestones; grounding test |
| v0.8 Experiments and world control | **Complete and verified** | Observer, Experiment and God modes; logged interventions; A/B experiments; snapshot branching and comparison (snapshot-based, not frame-by-frame rewind) |
| v0.9 Reliability and packaging | **Complete and verified** | One-command launcher, graceful shutdown, recovery, backups via snapshots, export/import, logs, metrics, docs. Shutdown→restart verified on the laptop |
| Optional LLM adapter | **Implemented; verified against a mock endpoint only** | Disabled by default. No real model was installed or called |

## D. Test results (final run)
| Suite | Command | Mac | Windows |
|---|---|---|---|
| Rust: 13 core unit, 20 simulation, 11 server | `cargo test --release` | 44 pass | 44 pass |
| Web unit | `cd web && npm test` | 6 pass | 6 pass |
| End-to-end in a real browser | `node web/e2e/run.mjs <url> chrome\|msedge` | 15 pass (Chrome) | 15 pass (Edge) |
| Lint and format | `cargo clippy --all-targets --release -- -D warnings`, `cargo fmt --check`, `npm run lint`, `npm run typecheck` | clean | — |
| 4-year stress (250 residents) | `sentient headless --population 250 --days 224 …` | — | 0 violations, 51 s |

No tests were skipped. Details are in [TESTING.md](TESTING.md).

## E. Benchmarks (laptop, measured)
Simulation: 50 → 324,902 ticks/s (13,538 virtual days per minute), 100 → 155,727, 250 → 48,979, 500 → 18,585 ticks/s (774 days per minute). Mean tick 3–54 µs. Peak RAM 11–55 MB. Save 10–114 ms, load 4–42 ms. The live server measured 15 MB RSS with 88 residents.

Rendering (Edge, faulty GPU path active, CPU draw time per frame): 0.3–1.1 ms for the whole town at 50–500 residents and under 1 ms close up, down from 53–81 ms before the static-layer cache. Full tables are in [PERFORMANCE.md](PERFORMANCE.md).

## F. Visual verification
- Real screenshots taken in Microsoft Edge 159 on the Windows laptop at 1600×900: `docs/screenshots/*.png` (also `C:\SENTIENT\artifacts\screenshots`). They cover the town by day, night and rain, a close-up, the inspector, Residents, Society, Economy, Chronicle and Laboratory.
- They were captured headlessly over SSH, not on the interactive desktop. The on-screen frame rate and the Edge `--disable-gpu` app window opened by `run-sentient.cmd` therefore still need your own check.
- GPU finding: Edge on this laptop draws canvases through the RTX 4050 (ANGLE/Direct3D 11), and cached canvases came back empty — the town was blank. SENTIENT now uses CPU-backed canvases and passes a render self-check in that same configuration. The launcher additionally disables the GPU for its window.

## G. Starting SENTIENT on Windows
1. Double-click `C:\SENTIENT\run-sentient.cmd`.
2. If SENTIENT is already running (it was left running; see below), the launcher simply opens the window.
3. Watch the town. Space pauses, keys 1–6 set the speed, H hides the interface, P shows the frame rate. Click anyone to inspect them.
4. To stop, close the console window, press Ctrl+C in it, or run `C:\SENTIENT\stop-sentient.cmd`. The town saves first.
5. Start again with `run-sentient.cmd`; the town resumes where it was.

**Left running for you:** the server is running in the background on `http://127.0.0.1:7878` with the **demo** town *Eldercombe* (88 residents, day 44, with 43 newspaper editions of real history), at 4× speed. It was started over SSH, so it has no console window; stop it with `stop-sentient.cmd`.
**Your clean town:** *Ashhaven* (world `main`, 60 residents, day 1) is ready. Open it from Laboratory → Worlds → Open.

## H. Outstanding issues
1. **Desktop frame rate not measured** — please press P in the town view and note the fps on the real screen.
2. **The launcher's Edge app window wasn't exercised on the desktop** (only headless Edge). If it misbehaves, set `SENTIENT_BROWSER=default` or browse to http://127.0.0.1:7878 yourself.
3. **Laptop `gh` credentials are invalid** — needed only if you want to push from Windows.
4. **The optional language model hasn't been tried against a real model** — none is installed, and none was downloaded deliberately.
5. Model limits that are design choices, not bugs: branching is snapshot-based, nobody dies or is born, and only one world runs at a time.

## I. Recommended next steps
1. Do your acceptance session, then tag v1.0.
2. Add births, children and schooling for multi-generational towns.
3. Add competitive dynamics between local businesses and scheduled town events (markets, elections on rent and tax).
4. Write follow-up stories in the Chronicle for running storylines.
5. Build an installer with Start-menu shortcuts (still no auto-start).

See [ROADMAP.md](ROADMAP.md).

## Decisions made autonomously
- A **localhost web app** rather than Electron or Tauri, avoiding a dependency on GPU-accelerated webviews.
- A **single-threaded deterministic simulation**: measured fast enough to need no parallelism.
- **CPU-backed canvases plus a static-layer cache**, chosen after measuring blank canvases and 53–81 ms frames on the laptop.
- **Visitor and export demand from an explicit external sector**, so small towns can sustain shops while money stays conserved.
- **One SQLite file per world**, with snapshot branching instead of event-sourced rewind.
- **Two worlds prepared:** a clean `main` and an evolved `demo`, with the demo opening first so you see a lived-in town.
- An **independent code review** before handover. It found and confirmed several issues, all fixed with regression tests: cross-site and DNS-rebinding access to the local API, unsafe imports, unbounded decompression, partners left bonded to departed residents, and smaller ones.

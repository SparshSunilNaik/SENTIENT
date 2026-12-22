# Testing

## Commands
```
cargo test --release                      # all Rust tests (core + server)
cargo run --release --example generations -- 100 40 3   # 40-year multi-generation run with yearly invariant checks
cargo clippy --all-targets --release -- -D warnings
cargo fmt --all -- --check
cd web && npm run typecheck && npm run lint && npm test
node web/e2e/run.mjs http://127.0.0.1:7878 [chrome|msedge]     # end-to-end against a running server
node web/e2e/shots.mjs http://127.0.0.1:7878 OUTDIR [channel] [--atmosphere] [--extra]   # --atmosphere changes weather: use a test world
node web/e2e/perf.mjs http://127.0.0.1:7878 [channel] [label]   # renderer cost
sentient headless --seed 7 --population 60 --days 5            # invariants checked daily, exit code 3 on violation
```

## Results for v1.0.0
| Suite | Count | Mac | Windows laptop |
|---|---|---|---|
| Core unit tests (rng, time, map/A*, memory, interview, scenarios, development) | 17 | pass | pass |
| Core simulation tests (`tests/simulation.rs`) | 20 | pass | pass |
| Society and generations tests (`tests/society.rs`) | 15 | pass | pass |
| Server tests (store, LLM adapter, import trial run, Host/Origin guard, remote mode, download names, data-folder lock, read-only check, device names) | 17 | pass | pass |
| Web unit tests (Vitest) | 6 | pass | pass |
| End-to-end browser checks (`e2e/run.mjs`) | 27 | pass (Chrome) | pass (Edge, on a migrated copy of Eldercombe) |
| Lint and format (`clippy -D warnings`, `fmt --check`, ESLint, tsc) | | clean | |

Also run for the release: a migration check of copies of all three owner worlds, a restart test (identical tick afterwards), a 6-year accelerated run of 300 residents on the laptop, and a 40-year run on the Mac. All passed with 0 invariant violations.

CI (GitHub Actions) runs format, clippy, all Rust tests and a headless smoke run on Ubuntu and Windows, the web checks, and builds a Windows binary with the UI embedded.

## What the simulation tests cover
- Generated worlds are valid and every building is reachable (four population sizes).
- Determinism: same seed → same state hash; same seed and same ordered interventions → same hash; different seeds diverge; a restored snapshot continues identically.
- Invariants hold daily for three seeds over 30 days, and weekly over two virtual years (80 residents), with bounded logs, bounded snapshot size and nobody stuck.
- Daily routines: day-shift workers at work at 11:00, residents away from home, most asleep at 03:00, shifts worked and paid.
- Needs drive decisions (starving → eat; exhausted at night → sleep).
- Personality changes individual utilities and measured town-level behaviour (social minutes and conversations).
- Memory is bounded; mundane memories fade within two weeks, significant ones survive; eviction removes the weakest.
- Relationships form, persist through save/restore, and a remembered rival lowers the appeal of a venue.
- A business closure leaves workers jobless with memories and higher stress, they look for work, and some are rehired.
- Tripled rent causes arrears, moves and higher stress than a control town.
- Blocked buildings and cut roads don't freeze anyone.
- Every chronicle article cites existing events from that day and reflects them in its text.
- Modes gate interventions; interventions are logged; parameters are clamped; unknown keys rejected.
- Money is conserved through economic shocks and God Mode grants.

## What the society tests cover (v0.9.5)
- Values change behaviour: wealth-minded residents save more and eat out less than community-minded ones in the same town.
- Births respect the population cap and household limits. Children start school, come of age at 18 with skills, and can die of old age. Inheritance goes to the right heirs.
- Home purchases, weekly promotions, and news that reaches some residents but not all.
- Rumours are confirmed or disproved against what actually happens.
- Clubs form, meet and record attendance. Estranged residents reconcile.
- A v0.9.0 (schema 1) save migrates: values, interests and family links are derived, and logs are trimmed.
- A ten-year run produces several generations with invariants intact.
- Every scenario builds a valid, reproducible world. The two Butterfly worlds differ by exactly one intervention.
- A crafted old-format file with references that point nowhere cannot crash the loader.
- Children under 13 never arrange or miss meetups (3-year run).
- Nobody is hired twice in one morning, so "left X for a new position" always refers to a job actually held.
- The population never exceeds the cap, checked daily for a year.

## Server tests
Import trial run rejects tampered worlds, including crafted clubs and news-log entries that point at residents who don't exist. Only local Host/Origin values are accepted, and in `--allow-remote` mode a browser Origin must still match the server's own address. Download names are sanitised so they cannot break headers. Snapshot round trip; recovery skips a corrupted newest snapshot; automatic snapshot pruning keeps manual saves; events persist, filter by resident and truncate on restore; reopening doesn't run destructive migrations. LLM adapter: disabled by default, eligibility, daily limit, token accounting and cache; talks to a mock Ollama-compatible endpoint (including chunked responses split inside multi-byte characters); fails gracefully for unreachable or https endpoints.

## End-to-end checks
Town renders on CPU canvases (self-check plus pixel sampling), Space pauses/resumes, number keys change speed, wheel zooms and drag pans, selecting a resident opens the inspector, decision explanations visible, asking a resident returns an answer, the Mind tab shows plans, values and what they know, the life story is written in chapters, Happening now lists news, settings hold sound (off by default), spectator mode runs and exits with Escape, H hides the interface, resident search, an unknown resident shows a clear error, the society graph responds to clicks, economy indicators and business table, society clubs and rumours, export and import round trip, timeline branching, no requests outside the computer, Settings shows the server version, chronicle edition (a citation opens its recorded event) and archive search, saving from the Laboratory creates a snapshot, the scenario library lists six scenarios, the welcome guide appears on first run and only once, and no uncaught page errors.

## Not covered automatically
Interactive on-screen frame rate on the laptop's desktop; the optional language model against a real local model (only a mock endpoint is tested); the Edge `--disable-gpu` app window launched by `run-sentient.cmd` (needs the desktop session).

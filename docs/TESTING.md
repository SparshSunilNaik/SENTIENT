# Testing

## Commands
```
cargo test --release                      # all Rust tests (core + server)
cargo clippy --all-targets --release -- -D warnings
cargo fmt --all -- --check
cd web && npm run typecheck && npm run lint && npm test
node web/e2e/run.mjs http://127.0.0.1:7878 [chrome|msedge]     # end-to-end against a running server
node web/e2e/shots.mjs http://127.0.0.1:7878 OUTDIR [channel] [--atmosphere]
node web/e2e/perf.mjs http://127.0.0.1:7878 [channel] [label]   # renderer cost
sentient headless --seed 7 --population 60 --days 5            # invariants checked daily, exit code 3 on violation
```

## Results at handover
| Suite | Count | Mac | Windows laptop |
|---|---|---|---|
| Core unit tests (rng, time, map/A*, memory, interview) | 13 | pass | pass |
| Core simulation tests (`tests/simulation.rs`) | 20 | pass | pass |
| Server tests (store, LLM adapter, import trial-run, Host/Origin guard) | 11 | pass | pass |
| Web unit tests (vitest) | 6 | pass | pass |
| End-to-end browser checks (`e2e/run.mjs`) | 15 | pass (Chrome) | pass (Edge 159) |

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

## Server tests
Import trial-run rejects tampered worlds; only local Host/Origin values are accepted. Snapshot round trip; recovery skips a corrupted newest snapshot; automatic snapshot pruning keeps manual saves; events persist, filter by resident and truncate on restore; reopening doesn't run destructive migrations. LLM adapter: disabled by default, eligibility, daily limit, token accounting and cache; talks to a mock Ollama-compatible endpoint (including chunked responses split inside multi-byte characters); fails gracefully for unreachable or https endpoints.

## End-to-end checks
Town renders on CPU canvases (self-check plus pixel sampling), Space pauses/resumes, number keys change speed, wheel zooms and drag pans, selecting a resident opens the inspector, decision explanations visible, asking a resident returns an answer, H hides the interface, resident search, an unknown resident shows a clear error, the society graph responds to clicks, economy indicators and business table, chronicle edition and archive search, saving from the Laboratory creates a snapshot, and no uncaught page errors.

## Not covered automatically
Interactive on-screen frame rate on the laptop's desktop; the optional language model against a real local model (only a mock endpoint is tested); the Edge `--disable-gpu` app window launched by `run-sentient.cmd` (needs the desktop session).

# Handover (v0.9.5)

## A. Project state
| | |
|---|---|
| Version | 0.9.5, a release candidate. v1.0 is reserved for after your hands-on acceptance and has not been tagged |
| Repository | https://github.com/SparshSunilNaik/SENTIENT (public), branch `main` |
| Tag | `v0.9.5` on the commit containing this document (`git log -1 v0.9.5`) |
| CI | GitHub Actions: Rust on Ubuntu and Windows (fmt, clippy `-D warnings`, tests, headless smoke run), web checks, Windows package |
| Working tree | Clean on the Mac and Windows checkouts at handover |

## B. Infrastructure
- **SSH:** from the Mac, `ssh <user>@<laptop-ip>` with the existing ED25519 key; the host key is already in `known_hosts`. The address and account are kept out of the repository. The default remote shell is `cmd`.
- **Windows workspace `C:\SENTIENT`:**
  - `src\`: git checkout.
  - `app\sentient.exe`: current build.
  - `data\`: your towns.
  - `test-data\`: test, migration, benchmark and screenshot worlds; safe to delete.
  - `artifacts\`: benchmarks and screenshots.
  - `backups\v0.9.0-20261221-2157\`: a verified copy of your worlds taken before any v0.9.5 code touched them, with SHA-256 sums.
  - Launchers in the root.
- **Not changed:** drivers, GPU settings, firewall, services, startup items, registry and browser settings. Nothing starts with Windows. No desktop shortcut was created; `create-shortcut.ps1` is there if you want one.
- **Service:** `sentient.exe serve` on `127.0.0.1:7878` only. Requests whose Host or Origin isn't this computer are refused. Optional model settings in `data\llm.json` remain disabled, with 0 tokens used.

## C. What v0.9.5 adds (all verified unless marked)
| Area | Status | Evidence |
|---|---|---|
| Values, interests, ambitions, careers, decision summaries | **Complete and verified** | Society tests (values change saving and eating out; promotions); Mind tab e2e check; 40-year run (2,000+ ambitions resolved) |
| Generations: births, school, coming of age, death, inheritance, family trees | **Complete and verified** | Society tests; 40-year run: 75 births, 63 deaths, 8 third-generation residents, 0 violations |
| Information: news and rumours spread person to person, rumour confirmation, spread view | **Complete and verified** | Tests (news reaches some but not all; rumours settle); 40-year run: 139 confirmed, 276 disproved; Society e2e check |
| Clubs, neighbours, districts | **Complete and verified** | Club test; e2e check; district labels on the map |
| Town growth: construction, schools, renovation, inward investment, home ownership | **Complete and verified** | Housing-pressure test; 8 sites started and finished per 20-year run; building-site and school screenshots |
| Economy fixes and business explanations | **Complete and verified** | 0 evictions in 20- and 40-year runs (was 246–468); explanations in the building inspector |
| Visual pass: seasons, new buildings, street furniture, walk cycle, children and elders, umbrellas, smooth zoom, selection | **Complete, verified by screenshots** | `docs/screenshots/world-*.png` (winter, autumn, school, night, rain) |
| Spectator mode with camera director | **Complete; verified headless** | e2e check plus `spectator.png`. The fullscreen window on the real desktop has not been seen |
| Ambient sound | **Implemented; not heard** | Off by default (e2e check). Audio output cannot be verified over SSH |
| Sentinel: notices, obituaries, weekly business, profile, retrospective, rumour mill, weather report, citations, HTML export | **Complete and verified** | Chronicle e2e check (citation opens the record); the export is served with a strict CSP |
| Life stories | **Complete and verified** | e2e check plus `life-story.png` |
| Scenario library and employment shock | **Complete and verified** | Reproducibility test; Laboratory e2e check; Growing Settlement created and run |
| Usability: first-run guide, settings, Happening now | **Complete and verified** | e2e checks (the guide appears once; sound off by default) |
| Windows launcher | **Unchanged and working**; optional shortcut script added | `run-sentient.cmd` starts `app\sentient.exe`, which is the latest build |

**Partial or deferred:**
- Third generations appear only after about 20 years.
- Career changes rarely succeed: 11 of 117 over 40 years.
- Building styles do not change on renovation; renovation is recorded but not drawn differently.
- No districts-level economy.

## D. Test results (final run)
| Suite | Mac | Windows |
|---|---|---|
| Rust: 17 core unit, 20 simulation, 12 society, 13 server (`cargo test --release`) | 62 pass | 62 pass |
| Web unit (`npm test`) | 6 pass | 6 pass |
| End-to-end in a real browser (`node web/e2e/run.mjs`) | 23 pass (Chrome) | 23 pass (Edge, on a migrated copy of Eldercombe) |
| Lint and format (clippy `-D warnings`, fmt, eslint, tsc) | clean | builds clean |

No tests were skipped. Details are in [TESTING.md](TESTING.md).

## E. Performance (laptop, measured): before → after
| | v0.9.0 | v0.9.5 |
|---|---|---|
| Simulation ticks/s at 50 / 100 / 250 / 500 / 1,000 residents | 310k / 156k / 49.8k / 19.3k / 6.9k | 247k / 114k / 38.7k / 15.7k / 5.6k (18–27% slower) |
| Virtual days per real minute at 1,000 | 287 | 234 (4.7× above the fastest speed setting) |
| Peak RAM at 1,000 | 101.8 MB | 85.0 MB |
| Save / load at 1,000 | 229 / 86 ms | 216 / 76 ms |
| Whole-town draw at 50–500 | 0.3–1.1 ms | 0.1–2.0 ms (1,000 residents: 3.9 ms) |
| Dusk (light changing) | about 200 ms per redraw, up to 25 per dusk | Cross-faded layers: 1.5–2.6 ms mean, 2–3 redraws |

Full tables are in [PERFORMANCE.md](PERFORMANCE.md).

## F. Long-horizon findings (100 residents, 40 virtual years, 78 s)
- **Stability:** 0 invariant violations; money conserved throughout; 0 evictions; snapshot 9.2 MB; peak 126 MB.
- **Demography:** 157 residents in year 40. 75 births and 63 deaths. The town ages, with elders rising from 12 to 41, and shrinks slowly after year 20.
- **Inequality:** the Gini coefficient rises from 0.46 to 0.57.
- **Fix made after this run:** the "get back on their feet" ambition failed three times out of four. The bar was harsh, so people back in work with rent paid now count as recovered. The rerun gives 218 recovered and 1 failed.
- **Open:** career changes rarely succeed.

## G. Security review (independent agent, then fixed)
There were no critical or high findings. The following were fixed, each with a regression test where possible:
- **Medium:** a crafted import could crash the new community and spread views. All schema-2 references and size caps are now validated, and the trial run exercises the new views.
- **Low–medium:** clickjacking, since the app could be framed. `X-Frame-Options: DENY` and `frame-ancestors 'none'` are now sent on every response.
- **Low–medium:** `--allow-remote` disabled the Origin check. In that mode a browser Origin must now match the server's address.
- **Low fixes:**
  - download filenames are sanitised;
  - stale `.partial` files are removed;
  - scenario names stay within the valid length;
  - the edition limit is clamped;
  - the event lookup no longer overflows.
- **Personal details:** the laptop's address and account were redacted from the docs. They remain in earlier commits, because history was not rewritten, per your rule.
- **Noted, not changed:**
  - the Generational scenario pauses the running town for a few seconds while it pre-simulates;
  - `/api/experiment` has no concurrency limit.
- **Confirmed sound:** Host/Origin guard coverage, HTML escaping in the exported newspaper, bound SQL parameters, LLM off by default, no `innerHTML` in the UI, and no network requests from the sound engine.
- **Audits:** `cargo audit` is not installed. `npm audit --offline` reported 0, but has no advisory data offline, so that result is inconclusive.

## H. Worlds: preservation and migration
| World | Town | State at handover | Migration result |
|---|---|---|---|
| `demo` (opens first) | Eldercombe | day 61, 92 residents, 60 editions | A copy was checked and run first: integrity ok, 0 violations, 23 e2e checks passed. The live world is now running on v0.9.5 with 0 violations |
| `main` | Ashhaven | day 1, 60 residents, untouched | integrity ok, 0 violations |
| `heritage` (new) | Millhaven | day 225, 139 residents: four years of families, clubs, a school and careers | created with v0.9.5 |

The pre-upgrade backup is in `C:\SENTIENT\backups\v0.9.0-20261221-2157`. The originals' hashes matched it just before the upgrade.

## I. Starting SENTIENT
1. Double-click `C:\SENTIENT\run-sentient.cmd`. It is already running; the launcher detects that and opens the window.
2. A welcome guide appears the first time. See also [FIRST_RUN.md](FIRST_RUN.md).
3. Controls:
   - Space pauses; keys 1–6 set the speed.
   - V is spectator mode; H hides the interface; P shows the frame rate.
   - The gear holds settings and sound.
4. To stop, run `stop-sentient.cmd`. The town saves first.

**Left running:** v0.9.5 on `http://127.0.0.1:7878`, Eldercombe at 4×, Observer mode, started over SSH, so there is no console window.

## J. Still needs your check on the desktop
1. **On-screen frame rate.** Press P in the town view, and also check during dusk and in spectator mode.
2. **Spectator mode fullscreen** in the launcher's Edge app window.
3. **Sound.** Turn it on in Settings and check that the levels are pleasant and conservative.
4. **The launcher's Edge `--disable-gpu` window** in general. Only headless Edge was exercised over SSH.

## K. Decisions made autonomously
- **New systems are additive and use serde defaults,** so v0.9.0 saves load. Values and families are derived deterministically on migration rather than randomised.
- **Pensions are paid before rent.** This was the root cause of retiree evictions.
- **Rumours have a true or false outcome checked against later events,** so the UI can label them honestly.
- **Sound is synthesised with Web Audio, off by default, with no audio files.**
- **The spectator camera only chooses shots from live data:** events, occupancy, construction and travel.
- **The renderer uses two cross-faded cache layers.** This was chosen after measuring 200 ms redraws at dusk on the laptop.
- **The simulation's 18–27% slowdown was accepted** in exchange for the new systems, leaving a 4.7× margin at 1,000 residents.
- **The hardship ambition was rebalanced** after the 40-year run showed it mostly failing.
- **The minimum Rust version is declared as 1.87,** which is what the code actually needs.
- **No desktop shortcut was created.** The script is provided, because creating files outside `C:\SENTIENT` is your call.
- **Screenshots with weather interventions were taken on a copy of Millhaven,** never on your live towns.

## L. v1.0 acceptance checklist
- [x] All automated suites pass on Mac and Windows (62 Rust, 6 web, 23 e2e).
- [x] Existing worlds preserved and migrated; backup verified.
- [x] 40-year run with 0 violations, and a 1,000-resident benchmark.
- [x] Independent security review; findings fixed.
- [x] Offline, CPU-only, 127.0.0.1, LLM disabled with zero tokens.
- [ ] Desktop frame rate acceptable (P), including at dusk and in spectator mode.
- [ ] Spectator mode and the launcher window look right on the real screen.
- [ ] Sound acceptable when enabled.
- [ ] An evening of watching without anything that breaks the illusion.
- [ ] Then tag v1.0.

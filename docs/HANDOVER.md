# Handover (v1.0.0)

## A. Release
| | |
|---|---|
| Version | **1.0.0**, the first stable release. SENTIENT is now in maintenance mode |
| Repository | https://github.com/SparshSunilNaik/SENTIENT (public; visibility unchanged) |
| Release commit | `6a9772ad1fd4e2b422b9da37828a086b67634c8b`. CI passed every job on it. Local and remote `v1.0.0` both resolve to it |
| Tag and release | `v1.0.0` → https://github.com/SparshSunilNaik/SENTIENT/releases/tag/v1.0.0 |
| Release assets | `SENTIENT-1.0.0-windows-x64.zip` (SHA-256 `e291d7949114744a9c6678013212dca05110044f13d31dbccecff216fa58fe78`) and its `.sha256` file. The archive's `sentient.exe` (SHA-256 `e2f7b5d753334097305367b36dac45cedc0c80826098f6723f36c015dcc02b1a`) was built by CI from the release commit, scanned for private strings, and tested from the extracted archive on the laptop: 27 of 27 browser checks passed and it stopped cleanly. The asset was downloaded back from GitHub and its checksum verified |
| Branch | `main`. Earlier tags `v0.9.0` and `v0.9.5` are preserved; history was never rewritten |
| CI | GitHub Actions: Rust on Ubuntu and Windows (fmt, clippy `-D warnings`, tests, headless smoke run), web checks, Windows package |

## B. Acceptance, and what it does and doesn't cover
The owner opened, explored and accepted v0.9.5 on the Windows laptop and approved the 1.0 release. That is a general acceptance. It is not a record of specific technical checks:

- on-screen frame rate was not measured;
- not every sound setting was tried;
- spectator mode was not confirmed on the physical display.

All automated rendering checks in this project ran in headless browsers.

## C. Infrastructure
- **Controller:** the Mac, which holds the git checkout and the GitHub CLI. **Runtime:** the Windows laptop, reached over SSH with key authentication; its address and account are kept out of the repository.
- **Windows workspace `C:\SENTIENT`:**

  | Folder or file | Contents |
  |---|---|
  | `src\` | git checkout |
  | `app\sentient.exe` | the running build |
  | `data\` | your towns |
  | `test-data\` | test, migration, benchmark and screenshot worlds; safe to delete |
  | `artifacts\` | benchmarks, showcase captures, release archive |
  | `backups\` | verified backups (below) |
  | root | launchers, including the optional `create-shortcut.ps1` |

- **Not changed:** drivers, GPU settings, firewall, services, startup items, registry and browser settings. Nothing starts with Windows. No shortcut was created.

## D. What changed in 1.0.0
See [CHANGELOG.md](../CHANGELOG.md). In short: a final independent audit, and fixes for everything release-relevant it or testing found.

- **Data-folder lock**, so two processes can never rewind each other's history. `check` and `export` are now read-only.
- **Security:**
  - DNS-name hosts are refused in `--allow-remote` mode;
  - Windows device names are rejected as world names;
  - crafted old-format files cannot crash the loader;
  - the CLI import is validated;
  - exit snapshots are pruned.
- **Simulation:**
  - no meetups for children under 13;
  - no same-morning double hiring;
  - owners don't downsize into rentals.
- **Life-story and notice text:** tidier, with repeats summed up.
- **Release work:** the README redesign; third-party notices; the Windows archive; four new browser checks and seven new Rust tests.

## E. Final audit
An independent review of the release candidate covered:

- determinism and invariants;
- persistence, recovery and branching;
- the local-only guard and headers;
- import validation and filesystem safety;
- resource limits;
- offline operation and CPU rendering;
- dependencies.

**Found and fixed (release-blocking).** Running `sentient check`, `export`, `headless --world` or a second server against a data folder that a running server was using rewound that world's recent events, editions and statistics. Fixed with the lock and read-only opening, and tested. Every earlier `check` in this project's history was run on copies or with the server stopped, so the owner's worlds were never affected.

**Found and fixed (non-blocking).** DNS rebinding in `--allow-remote` mode; a panic on a crafted schema-1 file; the CLI import skipping validation; exit snapshots accumulating; Windows device names; owners keeping their `owned` flag in a rental. Final testing also found:

- toddlers arranging meetups;
- same-morning double hiring that produced phantom "left X" events;
- life-story repetitions and capitalisation;
- "0 staff lost their jobs";
- the spread view showing "News" instead of the story;
- duplicate rumour rows.

All are fixed.

**Documented, not changed:**
- Background experiments (`/api/experiment`) have no concurrency limit. This is local only, and the UI runs one at a time.
- The *Generational Town* scenario pauses the town for a few seconds while it pre-simulates.
- The optional LLM adapter will contact any `http://` address the owner writes in `llm.json`.
- Stale `.partial` files are only cleaned when the same name is retried.
- Floating-point results can differ in the last digit across processor architectures.

**Confirmed sound:**
- No HashMap iteration and no wall-clock time inside the simulation.
- Every money movement goes through the conserved transfer.
- The guard covers every route, including the WebSocket.
- No external URLs in the UI or the build.
- No WebGL or WebGPU.
- Request size and decompression limits are in place.

**Dependency audit:**
- `npm audit`: 0 vulnerabilities (runtime and full).
- `cargo audit` is not installed and was not run. The HTTP, SQLite and compression crate versions are listed in the audit notes; there are no TLS or HTTP-client crates.

## F. Test results (exact release code)
| Suite | Mac | Windows |
|---|---|---|
| Rust: 17 core, 20 simulation, 15 society, 17 server | 69 pass | 69 pass |
| Web unit (Vitest) | 6 pass | 6 pass |
| Browser checks (`web/e2e/run.mjs`) | 27 pass (Chrome) | 27 pass (Edge, on a migrated copy of Eldercombe) |
| clippy `-D warnings`, fmt, ESLint, tsc | clean | builds clean |
| Migration: copies of Eldercombe, Ashhaven and Millhaven opened with v1.0.0 | | integrity ok, 0 violations |
| Restart: graceful shutdown then reopen | | identical tick (125,040), clock and population |
| Accelerated: 300 residents × 6 years, saved daily | | 0 violations, 249 s |
| 40 years × 100 residents | 0 violations, 111 s | |

No tests were skipped. Details are in [TESTING.md](TESTING.md).

## G. Performance (Windows laptop, v1.0.0)
**Simulation:**
- At 50, 100, 250, 500 and 1,000 residents: 267,514, 122,543, 35,567, 16,107 and 5,733 ticks/s.
- At 1,000 residents: 239 virtual days per real minute, an 8.9 ms worst tick and 83 MB peak memory.

**Whole-town draw cost** (headless Edge): 0.6, 1.6, 1.5 and 5.3 ms mean for 50, 250, 500 and 1,000 residents.

Compared with v0.9.0, the simulation is about 20% slower, the cost of the 0.9.5 systems. A cached-city redraw takes 100–200 ms on the laptop's CPU canvas, after a zoom settles. Full tables are in [PERFORMANCE.md](PERFORMANCE.md).

## H. Long-horizon findings (40 years, 100 residents, v1.0.0 code)
- **Stability:** 0 invariant violations and 0 evictions.
- **Population:** grew from 100 to a peak of 207 and ended at 193. There were 97 births and 65 deaths, and a third generation appeared from about year 28.
- **Ageing:** there were 47 elders by year 40.
- **Inequality:** the Gini coefficient ranged between 0.34 and 0.54.
- **Career changes:** 19 of 89 attempts succeeded.
- **Hardship:** "get back on their feet" ambitions now nearly always succeed (274 of 287).

## I. Worlds: preservation and migration
| World | Town | State | Notes |
|---|---|---|---|
| `demo` (opens first) | Eldercombe | day 62, 92 residents | The previous session's server ended without a graceful shutdown (the laptop shut down); the copy recovered with integrity ok and 0 violations |
| `main` | Ashhaven | day 1, 60 residents | untouched |
| `heritage` | Millhaven (owner's copy) | day 225, 139 residents | Generated with v0.9.5. The README's Millhaven is a fresh v1.0.0 generation from the same seed, which now develops differently (151 residents) |

**Backups**, both verified by opening a copy:

- `C:\SENTIENT\backups\v0.9.0-20261221-2157` (before v0.9.5).
- `C:\SENTIENT\backups\v0.9.5-pre-v1.0.0-20261222-1856` (before v1.0.0, byte for byte including the WAL files). Its `SHA256SUMS.txt` lists every file.

No live world was used for testing, screenshots or benchmarks.

## J. Windows runtime at handover
- `C:\SENTIENT\app\sentient.exe` is the published release executable (SHA-256 `e2f7b5d7…`). The launchers in `C:\SENTIENT` are identical to the archive's.
- SENTIENT v1.0.0 is running in the background, started over SSH as before, so there is no console window. It serves **Eldercombe** on `http://127.0.0.1:7878` (listening on 127.0.0.1 only), at 4× in Observer mode. The language model is off, with 0 tokens used. Memory use is about 15 MB.
- Before it started, all three worlds were checked read-only with the release executable: Eldercombe day 62, 92 residents; Ashhaven day 1, 60; Millhaven day 225, 139. Integrity ok and 0 violations for each.
- Nothing was set to start with Windows.

## K. Starting SENTIENT on Windows
1. Double-click `C:\SENTIENT\run-sentient.cmd`. If SENTIENT is already running, the launcher just opens the window.
2. Controls:
   - Space pauses; keys 1–6 set the speed.
   - V is spectator mode; H hides the interface; P shows the frame rate.
   - The gear holds settings, sound (off by default) and the version.
3. To stop, run `stop-sentient.cmd`. The town saves first. Do this before shutting the laptop down; otherwise up to about 5 minutes since the last autosave can be lost.
4. `create-shortcut.ps1` adds a desktop shortcut if you want one.

## L. Still unverified
- On-screen frame rate on the physical display (press P), including at dusk and in spectator mode.
- The launcher's Edge app window (`--disable-gpu`). Only headless Edge was exercised over SSH.
- The ambient sound on real speakers.
- The optional language model against a real model.
- Windows 10. Only Windows 11 was tested.

## M. Maintenance mode
Active feature development has stopped. Future work is recorded, not planned, in [ROADMAP.md](ROADMAP.md). Changes should come from reproducible bugs, security issues or explicit requests, each small, tested and recorded in the changelog.

## N. Decisions made autonomously for 1.0.0
- **Fixed the data-folder rewind properly** with an OS file lock (Rust 1.89's `File::try_lock`), rather than only documenting it. The minimum Rust version rose from 1.87 to 1.89.
- **Fixed three simulation defects found while preparing the README:** toddler meetups, same-morning double hiring, and owners downsizing. This changes how a given seed develops. Old saves still load and continue.
- **Took every screenshot from a fresh, reproducible world** (`sentient new --world millhaven --seed 5505 --population 90 --days 224`) on the final build in Edge on Windows. Weather and seasons were reached naturally; the banner is the only edited image, and is labelled as such. Mac and Windows produced the same life story for the example resident.
- **The release executable is built by GitHub Actions**, not on the laptop, so no local paths or account names are compiled into it. It was tested on the laptop before publishing.
- **Third-party notices are generated from the actual dependency graph**, including the full OFL text for the two embedded fonts.
- **Repository description and topics were set; visibility was left unchanged** (public).

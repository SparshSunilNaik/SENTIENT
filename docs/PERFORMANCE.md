# Performance

All numbers below were measured, not estimated. Target machine: Acer Predator Helios Neo 16, Intel Core i7-13700HX, 16 GB RAM, Windows 11 (build 26200), release build.

## v1.0.0 (final release)

### Simulation (`scripts/windows/bench.ps1` → `sentient bench --days 3`)

| Residents | Ticks/s | Virtual days per real minute | Mean tick | Worst tick | Save | Load | Snapshot (JSON) | Peak RAM |
|---|---|---|---|---|---|---|---|---|
| 50 | 267,514 | 11,146 | 4 µs | 222 µs | 10 ms | 4 ms | 0.7 MB | 11.4 MB |
| 100 | 122,543 | 5,106 | 8 µs | 322 µs | 20 ms | 7 ms | 1.6 MB | 16.1 MB |
| 250 | 35,567 | 1,482 | 28 µs | 1,066 µs | 50 ms | 18 ms | 3.8 MB | 26.3 MB |
| 500 | 16,107 | 671 | 62 µs | 2,859 µs | 99 ms | 35 ms | 7.2 MB | 43.8 MB |
| 1,000 | 5,733 | 239 | 174 µs | 8,906 µs | 212 ms | 73 ms | 15.1 MB | 82.8 MB |

Results are within a few percent of v0.9.5; the release fixes did not change speed. Raw results: `artifacts\bench-v1.0.0.json` on the laptop.

### Rendering (headless Edge on the laptop, whole-town view, CPU draw time per frame)

| Residents | Mean | 95th percentile | Residents on screen |
|---|---|---|---|
| 50 | 0.60 ms | 2.0 ms | 13 |
| 250 | 1.64 ms | 3.6 ms | 27 |
| 500 | 1.50 ms | 4.3 ms | 76 |
| 1,000 | 5.28 ms | 11.5 ms | 252 |

### Long and accelerated runs (v1.0.0 code)
- 100 residents, 40 virtual years, on the Mac: 111 s and 0 invariant violations. There were 97 births and 65 deaths, a third generation from about year 28, and 0 evictions. The population ended at 193, the snapshot at 10.5 MB, and peak memory at 107 MB.
- 300 residents, 6 virtual years, saved to SQLite daily, on the laptop: 249 s and 0 invariant violations.

## History: v0.9.5

### Simulation, v0.9.5

| Residents | Ticks/s | Virtual days per real minute | Mean tick | Worst tick | Save | Load | Snapshot (JSON) | Peak RAM |
|---|---|---|---|---|---|---|---|---|
| 50 | 247,309 | 10,305 | 4 µs | 240 µs | 10 ms | 4 ms | 0.7 MB | 13.3 MB |
| 100 | 113,578 | 4,732 | 9 µs | 337 µs | 21 ms | 8 ms | 1.6 MB | 17.9 MB |
| 250 | 38,707 | 1,613 | 26 µs | 1,034 µs | 53 ms | 18 ms | 4.0 MB | 28.9 MB |
| 500 | 15,718 | 655 | 64 µs | 3,088 µs | 104 ms | 36 ms | 7.3 MB | 46.1 MB |
| 1,000 | 5,623 | 234 | 178 µs | 9,773 µs | 216 ms | 76 ms | 15.2 MB | 85.0 MB |

**Compared with v0.9.0** (same machine, same script, `artifacts\bench-v0.9.0.json`): 50 → 310,421, 100 → 155,665, 250 → 49,795, 500 → 19,329 and 1,000 → 6,879 ticks/s. v0.9.5 is 18–27% slower. That is the cost of the new systems (news and rumour spread, beliefs, clubs and neighbours, ambitions and careers, families, construction), and it is an accepted trade-off. Peak RAM at 1,000 residents fell from 101.8 to 85.0 MB, and the snapshot shrank from 16.1 to 15.2 MB. The worst single tick at 1,000 rose from 8.3 to 9.8 ms. The fastest speed setting needs 1,200 ticks/s, so even 1,000 residents leave a 4.7× margin.

The simulation is one thread. The live server caps work at 24 ms per 33 ms loop. Idle (paused), the loop sleeps 250 ms between checks.

### Long runs (v0.9.5)
| Run | Where | Result |
|---|---|---|
| 100 residents, 40 virtual years (2,240 days), seed 3 | Mac, `examples/generations` | 78 s, **0 invariant violations**, 157 residents at the end, 75 births, 63 deaths, 8 third-generation residents, 50 homes bought, 0 evictions, 139 rumours confirmed and 276 disproved, snapshot 9.2 MB, peak RSS 126 MB |
| 100 residents, 20 virtual years | Mac | 39 s, 0 violations, 176 residents, snapshot 8.9 MB |
| Eldercombe (real v0.9.0 save) migrated and run on | Windows | integrity ok, 0 violations |
| 2 virtual years, 80 residents | test suite | invariants weekly, bounded logs, snapshot under 6 MB |

Observed long-run trends, reported rather than tuned away: the town ages (elders go from 12 to 41 over 40 years), the population drifts down slowly after year 20 (176 → 157), and wealth inequality rises (Gini 0.46 → 0.57).

### Rendering (v0.9.5)
Measured in Microsoft Edge on the laptop (headless, 1600×900, high quality, default GPU path through the faulty RTX 4050, so the worst case) with `web/e2e/perf.mjs`. Values are CPU milliseconds spent in the renderer's draw per frame over 6 seconds at 4× speed.

| Residents | Whole town: mean / p95 | Close-up: mean / p95 |
|---|---|---|
| 50 | 0.09 / 0.2 ms | 0.11 / 0.2 ms |
| 92 (Eldercombe) | 0.46–0.89 / 0.9–2.4 ms | 0.21–0.30 / 0.4–0.5 ms |
| 250 | 2.03 / 4.0 ms | 0.39 / 0.7 ms |
| 500 | 1.36 / 4.0 ms | 0.42 / 0.8 ms |
| 1,000 | 3.88 / 7.8 ms (225 residents on screen) | 1.40 / 3.0 ms |

**Light changes.** In v0.9.0 the cached static layer was redrawn whenever the light level or the lit windows changed, which took about 200 ms on the laptop. During development of v0.9.5 this showed up as a 48 ms average in the whole-town view (p95 217 ms) at dawn, so the cache was split into day and night layers that are cross-faded. Stress results on the laptop:

| Stress case | Mean / p95 / worst | Full redraws |
|---|---|---|
| Light swept from day to night in 6 s | 1.5–2.6 / 0.5–1.5 / 97–184 ms | 2–3 |
| Night at 1200× (windows switching constantly) | 2.7–4.2 / 6.5–7.3 / 108–112 ms | 2–3 |
| Repeated zoom in and out | 6–11 / 17–113 / 148–154 ms | 4–6 |

A redraw still costs 100–200 ms on the laptop's CPU canvas. It now happens when a zoom settles, when the camera leaves the cached margin, and at most every 2.5 s for windows switching on or off.

**Not measured:** interactive frame rate on the laptop's desktop. Headless Edge paces frames itself (19–30 fps observed) and SSH cannot reach the interactive desktop session, so the frame rate you see on screen must be checked by the owner (press **P** in the town view to show it).

## Network and storage
- A live frame (all residents plus building state) measured 2.2 KB at 50 residents, 3.2 KB at 100, 6.7 KB at 250 and 12.7 KB at 500; at most 15 frames per second go over localhost.
- Database growth for an 88-resident world: ~0.76 MB after 40 virtual days.

## Limits and settings
- Quality setting (bottom right of the town view): High (30 fps, up to 1.75× pixel density), Balanced (1×), Low (15 fps, no rain/snow particles).
- Population cap defaults to 600 (Laboratory → Conditions).
- 1,000 residents were benchmarked for both simulation and rendering (above).

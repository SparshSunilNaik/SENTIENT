# Performance

All numbers below were measured, not estimated. Target machine: Acer Predator Helios Neo 16, Intel Core i7-13700HX, 16 GB RAM, Windows 11 (build 26200), release build.

## Simulation (`scripts/windows/bench.ps1` → `sentient bench --days 3`)

| Residents | Ticks/s | Virtual days per real minute | Mean tick | Worst tick | Save | Load | Snapshot (JSON) | Peak RAM |
|---|---|---|---|---|---|---|---|---|
| 50 | 324,902 | 13,538 | 3 µs | 151 µs | 10 ms | 4 ms | 0.8 MB | 11.3 MB |
| 100 | 155,727 | 6,489 | 6 µs | 207 µs | 20 ms | 8 ms | 1.6 MB | 15.8 MB |
| 250 | 48,979 | 2,041 | 20 µs | 789 µs | 55 ms | 23 ms | 4.1 MB | 31.2 MB |
| 500 | 18,585 | 774 | 54 µs | 2,709 µs | 114 ms | 42 ms | 8.1 MB | 54.6 MB |

The simulation is one thread. The live server caps work at 24 ms per 33 ms loop, so even at 1200× it uses under ~75% of one of 24 logical cores; measured 1,208 ticks/s at 1200× with 82 residents and 12 MB RSS. Idle (paused) the loop sleeps 250 ms between checks.

## Long runs
- 250 residents, 224 virtual days (4 years) headless on the laptop: 51 s, 0 invariant violations, 7.3 MB database.
- 80 residents, 112 virtual days (2 years): part of the test suite (`stress_two_virtual_years_stay_consistent`).

## Rendering
Measured in Microsoft Edge 159 on the laptop (headless, 1600×900, high quality), with the browser using its default GPU path through the faulty RTX 4050 — i.e. the worst case. Script: `web/e2e/perf.mjs`. Values are CPU milliseconds spent in the renderer's draw per frame over 6 seconds at 4× speed:

| Residents | Whole-town view: mean / p95 | Close-up: mean / p95 |
|---|---|---|
| 50 | 0.31 / 0.5 ms | 0.23 / 0.4 ms |
| 100 | 0.78 / 2.4 ms | 0.37 / 0.8 ms |
| 250 | 1.07 / 2.6 ms | 0.44 / 0.7 ms |
| 500 | 0.59 / 1.9 ms | 0.53 / 0.9 ms |

Before the static-layer cache the whole-town view cost 53–81 ms per frame on the same machine; the cache removed that. When the camera zooms, lighting steps (25 levels across dusk) or lit windows change, the static layer is rebuilt once (tens of ms on the laptop). The renderer is capped at 30 fps (15 fps on the Low setting) and draws nothing when the town is paused and the view is still.

**Not measured:** interactive frame rate on the laptop's desktop. Headless Edge paces frames itself (19–28 fps observed) and SSH cannot reach the interactive desktop session, so the frame rate you see on screen must be checked by the owner (press **P** in the town view to show it).

## Network and storage
- A live frame (all residents plus building state) measured 2.2 KB at 50 residents, 3.2 KB at 100, 6.7 KB at 250 and 12.7 KB at 500; at most 15 frames per second go over localhost.
- Database growth for an 88-resident world: ~0.76 MB after 40 virtual days.

## Limits and settings
- Quality setting (bottom right of the town view): High (30 fps, up to 1.75× pixel density), Balanced (1×), Low (15 fps, no rain/snow particles).
- Population cap defaults to 600 (Laboratory → Conditions).
- Very large towns (1,000+) were not benchmarked.

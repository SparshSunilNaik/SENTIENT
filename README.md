# SENTIENT

A persistent artificial society you can watch for hours. Fifty to a few hundred autonomous residents live in a small isometric town: they sleep, work, eat, shop, make friends and rivals, fall in love, lose jobs, open businesses, fall behind on rent and move away. Nobody scripts their stories. A daily newspaper, *The Sentinel*, reports what actually happened.

![The town of Eldercombe after 40 virtual days](docs/screenshots/world-overview.png)

- **Fully offline.** No internet connection, cloud service or language model is needed. Zero model tokens are used in normal operation.
- **CPU only.** The simulation is a single CPU thread; the city is drawn with Canvas 2D on CPU-backed canvases, so a missing or broken GPU does not matter.
- **Persistent.** The town is saved to SQLite every virtual day and on exit, and continues where it left off.
- **Deterministic.** The same seed and the same ordered inputs reproduce the same history.
- **Explainable.** Every decision a resident makes is stored with the options they weighed and why.

## Quick start (Windows)

The project lives in `C:\SENTIENT` on the target laptop:

```
C:\SENTIENT\run-sentient.cmd      start SENTIENT and open it in its own window
C:\SENTIENT\stop-sentient.cmd     save the town and stop
C:\SENTIENT\update-sentient.cmd   pull the latest source and rebuild
```

`run-sentient.cmd` starts the local server on `http://127.0.0.1:7878` and opens Microsoft Edge in app mode with graphics acceleration turned off (the laptop's NVIDIA GPU is unreliable). Any modern browser pointed at that address also works.

See [docs/WINDOWS_SETUP.md](docs/WINDOWS_SETUP.md) for building from source and troubleshooting.

## Building from source (any OS)

Requirements: Rust (stable, 1.80+), Node.js 20+.

```
cd web && npm ci && npm run build && cd ..
cargo build --release
./target/release/sentient serve --data ./data --open
```

The web UI is embedded into the `sentient` binary at build time, so the release binary is a single self-contained executable.

## Command line

```
sentient [serve] [--data DIR] [--port 7878] [--world NAME] [--seed N] [--population N] [--open] [--paused]
sentient headless --seed N --population N --days N [--world NAME --data DIR]
sentient new --world NAME [--seed N] [--population N] [--days N] [--data DIR]
sentient bench --population N [--days N] [--seed N]
sentient check --world NAME [--data DIR]
sentient worlds [--data DIR]
sentient export --world NAME --out FILE [--data DIR]
sentient import --file FILE --world NAME [--data DIR]
```

The server binds to `127.0.0.1` only and refuses other addresses unless `--allow-remote` is passed.

## What's in the app

| View | What it shows |
|---|---|
| World | The living town: pan, zoom, follow a resident, inspect buildings, day/night and weather, live conversations, news alerts, cinematic mode (H) |
| Residents | Searchable directory and a full profile: needs, personality, job and money, goals, plans, decision explanations, memories, relationships, life story, and "Ask a resident" |
| Society | Interactive social graph with relationship filters and detected social circles |
| Economy | Employment, savings, output, prices, wage and wealth distributions, every business and home |
| Chronicle | *The Sentinel*: daily editions written from recorded events (each article cites its event ids), an archive and event search |
| Laboratory | Observer / Experiment / God modes, condition sliders, interventions, controlled A/B experiments, saves, timeline branching, world management, import/export, system metrics |

![Resident inspector](docs/screenshots/world-inspector.png)

## Documentation

- [Architecture](docs/ARCHITECTURE.md)
- [Simulation](docs/SIMULATION.md) and [Agents](docs/AGENTS.md)
- [Economy](docs/ECONOMY.md)
- [Persistence](docs/PERSISTENCE.md)
- [Performance](docs/PERFORMANCE.md) (measured numbers)
- [Windows setup](docs/WINDOWS_SETUP.md)
- [Testing](docs/TESTING.md)
- [Roadmap](docs/ROADMAP.md)
- [Handover](docs/HANDOVER.md)

SENTIENT is a stylised toy society built for emergent stories. It makes no claims about real economies or people.

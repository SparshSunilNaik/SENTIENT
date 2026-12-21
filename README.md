# SENTIENT

A persistent artificial society you can watch for hours. Fifty to a few hundred autonomous residents live in a small isometric town. They work, make friends and rivals, fall in love, raise children who go to school and grow up, chase long-term ambitions, gossip, join clubs, buy homes, grow old, die and leave inheritances. The town builds new homes and schools when it needs them. Nobody scripts their stories. A daily newspaper, *The Sentinel*, reports what actually happened.

![Millhaven, a town with four years of history](docs/screenshots/world-overview.png)

- **Fully offline.** No internet connection, cloud service or language model is needed. Zero model tokens are used in normal operation.
- **CPU only.** The simulation is a single CPU thread; the city is drawn with Canvas 2D on CPU-backed canvases, so a missing or broken GPU does not matter.
- **Persistent.** The town is saved to SQLite every virtual day and on exit, and continues where it left off.
- **Deterministic.** The same seed and the same ordered inputs reproduce the same history.
- **Explainable.** Every decision a resident makes is stored with the options they weighed and why, and summarised in a sentence. Every newspaper claim cites the recorded events behind it.

New in v0.9.5: values and long-term ambitions, births, schooling, ageing, deaths and inheritance across generations, news and rumours that spread person to person (rumours are labelled and later confirmed or disproved), clubs and neighbours, careers with promotions, town growth with building sites, seasons, spectator mode with an automatic camera, optional synthesised ambient sound, life stories, a richer *Sentinel*, and a scenario library. See [CHANGELOG.md](CHANGELOG.md).

## Quick start (Windows)

The project lives in `C:\SENTIENT` on the target laptop:

```
C:\SENTIENT\run-sentient.cmd      start SENTIENT and open it in its own window
C:\SENTIENT\stop-sentient.cmd     save the town and stop
C:\SENTIENT\update-sentient.cmd   pull the latest source and rebuild
```

`run-sentient.cmd` starts the local server on `http://127.0.0.1:7878` and opens Microsoft Edge in app mode with graphics acceleration turned off (the laptop's NVIDIA GPU is unreliable). Any modern browser pointed at that address also works.

New here? Read the [first-run guide](docs/FIRST_RUN.md). See [docs/WINDOWS_SETUP.md](docs/WINDOWS_SETUP.md) for building from source and troubleshooting.

## Building from source (any OS)

Requirements: Rust (stable, 1.87+), Node.js 20+.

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
| World | The living town with seasons, day and night, weather and neighbourhood names. Pan, zoom, follow a resident, inspect buildings and building sites. "Happening now" jumps to the latest news. Spectator mode (V) and hide-the-interface mode (H) |
| Residents | Searchable directory and a full profile: needs, personality, values, job and money, plans and ambitions, decision explanations in plain sentences, what they know (news and labelled rumours), memories, family tree, clubs, relationships, a chaptered life story, and "Ask a resident" |
| Society | Interactive social graph with social circles; the talk of the town, rumours and how each one spread, and clubs |
| Economy | Employment, savings, output, prices, wage and wealth distributions, every business (with a plain explanation of how it is doing) and every home |
| Chronicle | *The Sentinel*: daily editions with notices (births, deaths, arrivals), obituaries, a weekly business round-up, a profile of the week, "a year ago today", the rumour mill and a weather report. Every claim links to its recorded events. Editions can be saved as standalone web pages |
| Laboratory | Observer / Experiment / God modes, condition sliders, interventions including an employment shock, A/B experiments, the scenario library, saves, timeline branching, world management, import/export, system metrics |

![Spectator mode](docs/screenshots/spectator.png)

![A resident's life story](docs/screenshots/life-story.png)

## Documentation

- [First-run guide](docs/FIRST_RUN.md)
- [Changelog](CHANGELOG.md)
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

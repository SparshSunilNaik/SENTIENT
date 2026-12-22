# Changelog

## 1.0.0 (2026-12-22)

The first stable release. It is v0.9.5, accepted by the owner after hands-on use, plus a final audit, bug fixes and release engineering. There are no new features. SENTIENT is now in maintenance mode.

Existing worlds from 0.9.0 and 0.9.5 load unchanged. Simulation fixes mean a given seed now develops differently than it did in 0.9.5.

### Fixes from the final audit and testing
- **Data safety.** Only one SENTIENT process may use a data folder at a time, enforced by a lock file. Before this, a second server, or `check` or `export` run against a running town, rewound that town's recent history. `check` and `export` are now read-only and safe while SENTIENT runs. The command-line import is validated like the web import. Exit snapshots are pruned to the latest five instead of accumulating.
- **Security.** In `--allow-remote` mode, Host headers must be IP addresses or `localhost`, which closes DNS rebinding in that opt-in mode. Windows device names (`con`, `nul`, `com1`…) are rejected as world names. A crafted old-format world file can no longer crash the loader.
- **Simulation.**
  - Children under 13 no longer arrange meetups; toddlers were "failing to turn up" to café dates.
  - Nobody is hired twice in one morning; a phantom "left X for a new position" was being recorded for a job held for minutes.
  - Home owners never downsize into rentals, where they would have lived rent-free.
- **Text.**
  - Life stories sum up repeated missed meetings and favours per person.
  - A falling-out or reconciliation recorded from both sides is told once.
  - Names keep their capitals.
  - Closure notices no longer say "0 staff lost their jobs".
  - The spread view shows the story's own text with readable times.
  - Rumours that resurface are listed once.

### Release engineering
- Version 1.0.0 in every manifest and lockfile. Settings shows the running version, read from the server. The minimum Rust version is 1.89 (needed for file locking).
- Browser checks grew from 23 to 27:
  - export and import round trip;
  - timeline branching;
  - no requests leave the computer;
  - the version shown in Settings.

  The social-graph check now finds people from the drawn pixels.
- Rust tests grew from 62 to 69, covering the lock, read-only checking, device names, DNS-name hosts, crafted files, the meetup age rule and same-morning hiring.
- `web/e2e/showcase.mjs` captures the README screenshots and the recorded data it quotes from a running, isolated world. `scripts/third_party_notices.py` generates `THIRD_PARTY_NOTICES.md`. `scripts/windows/package-release.ps1` builds the portable Windows archive.
- A redesigned README with a banner, an animated preview and 23 screenshots from the final build. The documentation now covers cross-platform determinism and recovery after an unclean shutdown.

## 0.9.5 (release candidate)

Existing worlds load unchanged: world schema 2 adds only fields with defaults, and values and family links are derived on first load.

### Residents
- Values (family, wealth, status, community, security, adventure) and interests that visibly change decisions.
- Long-term ambitions with reasons, progress, deadlines and feasibility checks. Success and failure become memories and news.
- Careers: skills grow with work, weekly promotions, retraining and career changes, and job and home histories.
- Decisions explained in one plain sentence built from the factors that actually counted, with the options weighed still shown.
- Children and generations: births, school, coming of age, leaving home, old age, death, inheritance and bereavement.
- Reconciliation: estranged residents can make amends.

### Society
- News and rumours spread person to person, and every hop is recorded. Rumours are labelled and later confirmed or proved wrong.
- Clubs that form around shared interests, meet weekly and fold when nobody comes. Neighbours chat in the evening.
- Named districts.
- Town growth: houses, apartment blocks, schools and shopfronts built when needed. Outside investment after long unemployment. Renovations.
- Home ownership.

### Economy
- Pensions and benefits are paid before rent. This removed hundreds of evictions of retirees in long runs; there were none in 40 years.
- Income-based housing choices, and moving in with family.
- Employment reported over the adult labour force.
- Plain explanations for every business: profit, customer trend, competition, prices, staffing and cash runway.
- Employment-shock intervention.

### Visuals and experience
- Seasons: blossom, summer greens, autumn colours, bare winter trees and snow on roofs and ground.
- Schools with bell towers, building sites with scaffolding and cranes, hip-roofed houses, and street furniture (benches, bins, post boxes, planters, hydrants).
- Smooth zoom anchored at the cursor, a four-beat walk, smaller children, elders with walking sticks, umbrellas in the rain, and a pulsing selection marker.
- Neighbourhood names on the map when zoomed out.
- Spectator mode (V): fullscreen with a camera director that picks real events, crowds, building sites and residents' journeys, with captions and a time and weather overlay.
- Optional ambient sound, synthesised on the computer and off by default: rain, wind, street murmur, birdsong, night insects and a news chime, each with its own level.
- "Happening now" news list with Show me, a settings panel, and a first-run welcome guide.

### Residents, Society, Chronicle and Laboratory views
- Mind tab: ambitions, values, interests, and what they know (with rumour status and how it spread).
- People tab: family tree and clubs. Life story: chapters written from records, plus job and home histories.
- Society: talk of the town, rumours, spread view (who told whom, by day), and clubs.
- *The Sentinel*: notices (births, deaths, arrivals), obituaries, a Sunday business round-up, profile of the week, "a year ago today", the rumour mill and a weather report. Citations open the recorded event. Editions can be saved as standalone web pages.
- Laboratory: scenario library (Prosperous Town, Economic Crisis, Growing Settlement, Divided Community, Generational Town, the Butterfly Experiment) and the employment shock.

### Performance
- The renderer caches cross-faded day and night layers. Dawn and dusk no longer force 200 ms redraws on the laptop; whole-town frames are 0.1–3.9 ms from 50 to 1,000 residents.
- The simulation is about 20% slower than v0.9.0 because of the new systems. At 1,000 residents it still runs 4.7× faster than the top speed needs.

### Security and robustness (independent review)
- Imported worlds must have valid references in all schema-2 data, and size caps apply. Community, spread and life-story views are exercised before an import is accepted.
- Anti-framing, nosniff and referrer headers on every response. Strict CSP on exported newspapers.
- In `--allow-remote` mode a browser Origin must still match the server's address.
- Sanitised download filenames; stale partial world files are cleaned up; scenario names stay valid; the edition listing limit is clamped.
- The laptop's address and account were removed from the docs.

### Unchanged guarantees
Fully offline. Zero language-model tokens in normal operation (the optional adapter stays disabled). CPU-only rendering. Bound to 127.0.0.1.

## 0.9.0
First complete release: the living town, agents, relationships, economy, visual city, six views, the Chronicle, experiments, persistence and Windows packaging.

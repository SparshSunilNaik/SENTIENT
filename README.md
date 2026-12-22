<p align="center">
  <img src="docs/media/banner.webp" width="100%" alt="SENTIENT: A living world. Unwritten lives. The title over a screenshot of the town of Millhaven at dusk, with lit windows and street lamps.">
</p>

<p align="center">
  <a href="https://github.com/SparshSunilNaik/SENTIENT/releases/tag/v1.0.0"><img alt="Release v1.0.0" src="https://img.shields.io/badge/release-v1.0.0-f4b860"></a>
  <a href="https://github.com/SparshSunilNaik/SENTIENT/actions/workflows/ci.yml"><img alt="CI" src="https://github.com/SparshSunilNaik/SENTIENT/actions/workflows/ci.yml/badge.svg?branch=main"></a>
  <img alt="Rust 1.89+" src="https://img.shields.io/badge/Rust-1.89%2B-b7410e">
  <img alt="CPU-only" src="https://img.shields.io/badge/rendering-CPU%20only-4c6a92">
  <img alt="Zero LLM tokens required" src="https://img.shields.io/badge/LLM%20tokens-0%20required-3f8f6b">
  <img alt="Windows 11" src="https://img.shields.io/badge/Windows-11-0078d4">
</p>

SENTIENT is a small town that runs on its own. Each resident has a personality, values, needs, memories, relationships and long-term plans, and decides what to do next from that state, one virtual minute at a time. From those decisions come careers and bankruptcies, friendships and feuds, couples, children, funerals and inheritances. A daily newspaper reports what happened and cites its sources.

No language model is involved. The society is a deterministic simulation written in Rust. It runs offline on an ordinary CPU and draws its city without a graphics card.

**[Download for Windows](https://github.com/SparshSunilNaik/SENTIENT/releases/tag/v1.0.0)** · [Build from source](#getting-started) · [How it works](#what-makes-sentient-different) · [Architecture](#architecture) · [Limitations](#known-limitations)

<p align="center">
  <img src="docs/media/preview.webp" width="100%" alt="Animated clip of spectator mode on a winter evening: the camera drifts over snowy streets and lit windows, then cuts to another busy place.">
  <br><sub>Spectator mode on a winter evening, recorded from the running application in Microsoft Edge on the Windows test laptop. Cropped, and played back faster than real time.</sub>
</p>

## A town through the seasons

Everything below is a screenshot of the running application in Microsoft Edge on Windows. The town is Millhaven, the reproducible demonstration world described [below](#the-life-of-a-resident). Time of day, weather and seasons are the ones the simulation actually reached; none was forced for the camera.

<table>
  <tr>
    <td width="50%"><img src="docs/media/city-day.webp" alt="Millhaven at midday in spring: isometric houses, apartment blocks, shops and a park, with residents walking between them."><br><sub><b>Midday.</b> Houses, flats, shops, a workshop, offices, a park and the Town Hall, all generated from the seed.</sub></td>
    <td width="50%"><img src="docs/media/city-evening.webp" alt="Millhaven at dusk with warm window light and street lamps."><br><sub><b>Dusk.</b> Windows light up where people are home, and shops stay lit while open.</sub></td>
  </tr>
  <tr>
    <td><img src="docs/media/autumn.webp" alt="Millhaven in autumn with orange and yellow trees."><br><sub><b>Autumn.</b> One virtual year is 56 days, so the seasons turn every 14 days.</sub></td>
    <td><img src="docs/media/winter.webp" alt="Millhaven in winter with snow on roofs and ground and bare trees."><br><sub><b>Winter.</b> Snow on the roofs and bare trees, with snowfall when the weather turns.</sub></td>
  </tr>
  <tr>
    <td><img src="docs/media/rain-umbrellas.webp" alt="A rainy morning near the Town Hall; two residents walk with umbrellas."><br><sub><b>Rain.</b> Umbrellas come out, and outdoor plans lose their appeal.</sub></td>
    <td><img src="docs/media/winter-snow.webp" alt="Snow falling on the town square in winter."><br><sub><b>Snow.</b> Snowfall on a winter morning, with the fountain in the town square.</sub></td>
  </tr>
  <tr>
    <td><img src="docs/media/city-night.webp" alt="A night close-up of the town square with lit windows."><br><sub><b>Night.</b> Most residents are asleep; the night owls are still out.</sub></td>
    <td><img src="docs/media/construction.webp" alt="A building site with scaffolding and a crane in a growing town."><br><sub><b>Growth.</b> When housing runs short the treasury pays for new homes; this site is in the <i>Growing Settlement</i> scenario.</sub></td>
  </tr>
</table>

## What makes SENTIENT different

SENTIENT does not ask a language model what anyone should do. Each resident is a structured record, and every decision comes from rules applied to it:

- **State.** Eight personality traits; six values (family, wealth, status, community, security, adventure); interests; four needs (food, energy, social contact, fun); mood and stress; skills; money; a home and household; a job; a bounded memory of what happened to them; relationships with friendship, trust and romance scores; and up to two long-term ambitions.
- **Decisions.** Whenever an activity ends, and at regular checks, a resident scores the things they could do next (work, eat at home or out, shop, sleep, visit a friend, go to a club, study, try to make peace with someone) and picks the best. The scores are sums of named factors such as *Duty*, *Hunger*, *Price*, *Friends there* or *Values money*. The winning option and its runners-up are stored, so you can read why they chose it.
- **Consequences.** Choices change shared state: money moves between accounts, shops gain or lose customers, relationships warm or sour, memories form and fade, and news spreads from person to person. A shop that loses money closes, its staff lose their jobs, and the rumour that it was struggling is marked confirmed.
- **Stories.** Nobody writes the plot. Romances, feuds, business failures, inheritances and club foundings are the recorded results of those rules, and the newspaper and life stories are assembled from the records.

Two consequences follow. The same seed gives the same history: on one machine the result is byte-identical, and the Mac and the Windows laptop matched in every recorded event (see [Testing](#testing-and-reliability)). And no model tokens are spent: thousands of residents' decisions per second cost only CPU time.

**Optional language model.** "Ask a resident" answers questions from the resident's recorded state using offline templates. If you point SENTIENT at a local Ollama-compatible server in `data\llm.json`, it can phrase those answers more naturally, using the same facts, a daily call limit and a token count. It is off by default, nothing else uses it, and it has only been tested against a mock server, never a real model.

Despite the name, nothing here is sentient. Residents are data and scoring rules. The name describes the impression the town gives, not a scientific claim.

## The life of a resident

The examples in this section come from **Millhaven**, a world anyone can recreate:

```
sentient new --world millhaven --seed 5505 --population 90 --days 224
```

That command simulates four virtual years before the town opens. The text quoted below is SENTIENT's own output for that world, copied unchanged. Open **Residents → Noor Gallo** to read the same.

<table>
  <tr>
    <td width="50%"><img src="docs/media/citizen-inspector.webp" alt="The town with Noor Gallo selected and her inspector open, showing needs, work, money and home."><br><sub>Clicking a resident opens the inspector: needs, job and pay, savings, home and household, goals and plans.</sub></td>
    <td width="50%"><img src="docs/media/mind-decisions.webp" alt="The Mind tab: recent decisions with a one-sentence explanation and every option weighed with its factors."><br><sub>The <b>Mind</b> tab: each decision in a sentence, with every option weighed and its factors.</sub></td>
  </tr>
</table>

**Who she is.** Noor Gallo is 37, Lead Civil Servant at the Town Hall, described by the people who know her as *cautious and ambitious*. Her traits are ambition 0.91, openness 0.89 and conscientiousness 0.81, with an appetite for risk of just 0.08. Security matters most to her (0.67), then family (0.65), status (0.63) and community (0.62). Her interests are reading and music.

**How she decides.** At 08:43 on the first day of Year 5 she went to work. The recorded explanation:

> Working at Town Hall, mostly because of duty and values money. Eating out at Ashby's Café was the runner-up (0.54 behind, held back by price).

Behind that sentence are the scored options: *Working* 2.29 (Duty +2.03, Values money +0.17, Whim +0.07, Job satisfaction +0.04, Fatigue −0.04), *Eating out at Ashby's Café* 1.74 (Memories of place +0.75, Favourite place +0.45, Friends there +0.30, Price −0.25, Mealtime +0.20), and *Relaxing at home* 0.34. An hour earlier the same café had won, because breakfast time and good memories outweighed the price.

**Her life so far**, from the *Life story* tab:

> Autumn 4 of Year 1: Noor Gallo and Ulla Jansen are now a couple, a romance that began at Paper Moon Café.<br>
> Summer 3 of Year 2: Noor Gallo and Ulla Jansen welcomed a baby, Kai.<br>
> Winter 9 of Year 4: Noor Gallo and Ulla Jansen welcomed a baby, Teo.

> Spring 12 of Year 3: Ulla Jansen bought their home at 74 Elm Street for $8,668.

> They set out to earn a promotion and did it: their hard work was recognised. … They set out to start a family and did it: Teo was born.

She has been promoted twice. She belongs to the Saltmarsh Margin Notes Club and the Saltmarsh Book Circle. She fell out with Quinn Petrov in Year 2, and her friends' missed meetings and her own are tallied rather than forgotten. Lately, what weighs on her mind is *"our child Teo was born."*

<table>
  <tr>
    <td width="33%"><img src="docs/media/mind-values.webp" alt="Ambitions with progress and reasons, values as bars, and interests."><br><sub>Ambitions with reasons and progress, and what she values.</sub></td>
    <td width="33%"><img src="docs/media/family-tree.webp" alt="The People tab: family tree with partner and children, clubs, and everyone she knows."><br><sub>Family tree, clubs and every relationship, with trust, liking and romance scores.</sub></td>
    <td width="33%"><img src="docs/media/life-story.webp" alt="The Life story tab: chapters written from recorded events."><br><sub>Her life story in chapters, written only from recorded facts.</sub></td>
  </tr>
</table>

### What every resident has

| System | What is simulated |
|---|---|
| **Identity and personality** | Name, age, appearance, and eight traits (openness, conscientiousness, extraversion, agreeableness, stability, risk, ambition, sociability). Children inherit a blend of their parents' traits. |
| **Values and interests** | Six values that add named factors to decisions, plus interests that draw people to clubs and each other. |
| **Needs and mood** | Food, energy, social contact and fun decay over time; unmet needs raise stress and pull decisions toward eating, sleeping or company. |
| **Memory** | A bounded set of memories with emotional weight. Ordinary ones fade within weeks; strong or often-recalled ones last and colour later choices, for example avoiding a place where a rival goes. |
| **Relationships** | Familiarity, liking, trust and romance per person. These change through conversations, help, arguments and broken promises, and lead to friendships, rivalries, couples, breakups and reconciliations. |
| **Work and money** | Jobs with shifts, wages, skill growth, weekly promotions, layoffs and resignations. Savings, rent or home ownership, benefits and pensions. Every cent is conserved across residents, businesses, the treasury and the outside world. |
| **Ambitions** | Buy a home, build savings, open a business, earn a promotion, change career, start a family, make peace with someone, get back on their feet. Each has a reason, a deadline and a feasibility check against income. |
| **Education and ageing** | School from 6. At 18, residents come of age with skills shaped by their school days. They retire later, and mortality rises after 60. |
| **Family and inheritance** | Couples who live together may have children when they have room and savings. When someone dies, their estate passes to their partner, then children, then housemates, otherwise the treasury, and mourners keep a bereavement memory. |
| **Knowledge** | Up to 20 things each resident knows: events they saw, heard about or read in the paper, and rumours, each labelled as *unconfirmed*, *confirmed* or *proved wrong*. |
| **Life history** | Job and home histories, and a chaptered life story assembled from the records. |

## A society that writes its own history

The same rules applied to 150 people produce a town with friends and rivals, couples, families across generations, businesses that open and fail, clubs that form and fold, neighbourhoods and schools, reputations, and news that travels.

**Observed in Millhaven** during its first four years. Each line is a recorded event, quoted exactly with its day and event number:

| Day | Event | Record |
|---|---|---|
| 22 | #517 | Kenji Grove inherited $4,152 from Gus Kepler. |
| 48 | #1337 | Kenji Grove died peacefully at the age of 66, mourned by 3 close relations. |
| 48 | #1338 | Leila Grove inherited $1,230 from Kenji Grove. |
| 123 | #4326 | A rumour heard by 3 residents turned out to be wrong: "Word is that Ashby's Café is struggling to stay open." Ashby's Café is still open and doing fine. |
| 183 | #7530 | Saltmarsh Court opened in Saltmarsh: 6 new flats. |
| 205 | #8825 | The Night Owl closed its doors after 73 days (mounting losses). |
| 205 | #8826 | A rumour heard by 2 residents turned out to be true: "Word is that The Night Owl is struggling to stay open." The business has closed. |
| 212 | #9266 | Asha Rasmussen opened Rasmussen's Grocery, a new grocery on Granite Avenue, investing $4,766 of their savings. |
| 215 | #9484 | A rumour heard by 4 residents turned out to be true: "Moss Quintero and Nadia Quill were seen looking very cosy at 98 Larch Avenue." They are now a couple. |
| 216 | #9519 | Grove's Bookshop closed its doors after 215 days (mounting losses). One member of staff lost their job. |
| 224 | #10006 | Juno Grove started the Bellfield Choir, meeting at Hollow Oak Tavern on Thursdays, with 4 founding members. |

Nobody scripted these connections. Gus Kepler's savings passed to Kenji Grove, and when Kenji died 26 days later his estate passed to his children. The gossip about The Night Owl began as one resident's guess from what they had seen; the simulation later checked it against what actually happened.

**How news travels.** When residents talk they may pass on what they know, up to four people removed from the source. Juicy rumours travel further. Every hop is recorded, so the interface can show exactly who told whom and when. News of a crowd at Ashby's Café reached 134 of Millhaven's 151 residents within days.

<table>
  <tr>
    <td width="50%"><img src="docs/media/rumour-spread.webp" alt="How a piece of news spread: people reached per day and each person who heard it, and from whom."><br><sub><b>Spread view.</b> How many people learned something each day, and who told whom.</sub></td>
    <td width="50%"><img src="docs/media/society-graph.webp" alt="The social network graph showing close friends, partners, family and rivals, coloured by social circle."><br><sub><b>Society.</b> Close friends, partners, family and rivals, coloured by detected social circle.</sub></td>
  </tr>
  <tr>
    <td><img src="docs/media/mind-beliefs.webp" alt="What a resident knows: news and rumours with labels and sources."><br><sub><b>What they know.</b> Each item says where it came from and whether it is a recorded event or a rumour.</sub></td>
    <td><img src="docs/media/economy.webp" alt="The Economy page: employment, wages, savings, output, prices, distributions and businesses."><br><sub><b>Economy.</b> Employment, wages, savings, prices and output, plus every business with a plain explanation of how it is doing.</sub></td>
  </tr>
</table>

Around the residents, the town has its own mechanics:

- **Businesses** hire from applicants each morning, set prices, pay wages and buy stock. They earn from locals and outside visitors, and close after sustained losses.
- **Housing**: rent, arrears, eviction, moving somewhere cheaper, moving in with family, and buying a home.
- **Town growth**: the treasury builds houses and flats under housing pressure, a school once there are enough children, and shopfronts for would-be founders. Outside investors open offices or workshops after long unemployment. Building sites stay visible for several days.
- **Neighbourhoods and clubs**: named districts, neighbours chatting over the fence in the evening, and clubs that meet weekly and fold when nobody comes.
- **Reputation** rises and falls with helpfulness, reliability and quarrels, and counts when employers choose between applicants.

## The Sentinel

At midnight, SENTIENT prints a newspaper. *The Sentinel* is assembled from the day's recorded events and statistics with templates, so every claim is traceable: each article lists the event numbers it is based on, and clicking one opens the record. Editions are kept for the life of the town, the archive can be searched by text (a name, a business) and event type, and any edition can be saved as a standalone web page. No language model writes or edits it.

Each edition has a lead story, news and briefs, and notices of births, deaths and arrivals, with obituaries. Sunday editions add a business round-up. There is also a profile of the week, "A year ago today", a rumour mill reporting which gossip turned out true or false, and a weather report.

<table>
  <tr>
    <td width="50%"><img src="docs/media/sentinel.webp" alt="The Sentinel front page with a lead story and columns of articles, each citing event numbers."><br><sub>The front page. Every article ends with the events it was written from.</sub></td>
    <td width="50%"><img src="docs/media/sentinel-notices.webp" alt="Inside pages of The Sentinel: notices of births and deaths, the weekly business round-up and a profile."><br><sub>Notices, the weekly business round-up and the profile of the week.</sub></td>
  </tr>
</table>

## The Laboratory

The Laboratory is where you stop watching and start testing ideas. Every change is written into the town's history.

- **Observer** (the default) changes nothing.
- **Experiment mode** allows changing conditions: rent and wage levels, tax, benefits and pensions, wholesale prices and food supply, outside demand, immigration, the population cap, the weather, and residents' personality traits.
- **God Mode** adds direct interventions: give a resident money, pay a town-wide stimulus, bring in newcomers, add buildings, hold a festival, block an entrance, close a business, or apply an employment shock that closes a share of the largest employers.
- **Controlled experiments** run two copies of the town in the background, one with your change and one without, and compare them.
- **Saves and timelines.** The town saves itself. You can branch a new timeline from any snapshot, compare worlds side by side, and export or import a world as a file.

<table>
  <tr>
    <td width="33%"><img src="docs/media/laboratory.webp" alt="The Laboratory: modes, condition sliders and interventions."><br><sub>Modes, conditions and interventions.</sub></td>
    <td width="33%"><img src="docs/media/scenarios.webp" alt="The scenario library with six reproducible scenarios."><br><sub>The scenario library.</sub></td>
    <td width="33%"><img src="docs/media/timelines.webp" alt="Saves, branching timelines and the list of worlds."><br><sub>Saves, timelines and worlds.</sub></td>
  </tr>
</table>

**Scenarios.** Each scenario sets reproducible starting conditions from a fixed seed. What happens next is up to the residents. Creating one opens it as a new world and leaves your towns untouched.

| Scenario | Starting conditions |
|---|---|
| Prosperous Town | Strong outside demand, affordable rents, friendly and agreeable residents. |
| Economic Crisis | Collapsed outside demand, expensive supplies, high rents, businesses with thin reserves. |
| Growing Settlement | A young town with high immigration, a generous population cap and almost no spare housing. |
| Divided Community | Two groups on opposite sides of town with different temperaments and interests, and a history of distrust. |
| Generational Town | An established town with four years of recorded history (simulated before it opens). |
| The Butterfly Experiment | Two identical towns, except that in the second one resident receives $5,000 on the first morning. |

SENTIENT is a fictional, deliberately simplified society built for emergent stories. It is not a validated model of real people or economies, and its results are not predictions.

## Spectator mode and atmosphere

Press **V** and SENTIENT becomes a window onto the town. The interface disappears and a camera director chooses each scene from live data:

- news as it happens;
- the busiest places (cafés, bars, the park, the school);
- building sites;
- residents on their way to something that matters to them, such as meeting a friend, a club meeting, school or making amends;
- wide views at dawn, dusk and night.

A caption says what you are looking at, and the clock, date and weather stay in the corner. Esc leaves; N skips to the next scene.

<p align="center">
  <img src="docs/media/spectator.webp" width="100%" alt="Spectator mode in winter: snow-covered town, a large clock in the corner and a caption naming the scene.">
</p>

The day has a full light cycle, with lit windows and street lamps after dark. Weather (clear, overcast, rain, storm, snow, fog) changes how residents behave, and umbrellas come out in the rain. The town turns through spring blossom, summer, autumn colours and winter snow.

There is also an optional soundscape, **off by default**. It is synthesised in the browser, with no audio files or downloads, and follows the simulation: rain, wind, a street murmur that grows with activity, birdsong by day, insects on warm nights, and a soft chime for big news. Each layer has its own volume.

## Architecture

```mermaid
flowchart LR
  subgraph Browser["Browser on the same computer"]
    UI["React interface<br/>World, Residents, Society,<br/>Economy, Chronicle, Laboratory"]
    R["Isometric renderer<br/>Canvas 2D on CPU-backed canvases"]
    UI --- R
  end
  subgraph App["sentient.exe (one Rust binary)"]
    API["HTTP and WebSocket API<br/>127.0.0.1 only, Host/Origin guard"]
    ENG["Engine thread<br/>single writer, real-time pacing"]
    CORE["sentient-core<br/>deterministic simulation"]
    DB[("SQLite, one file per world<br/>events, editions, stats, snapshots")]
    LLM["Optional local model adapter<br/>off by default"]
    API <--> ENG
    ENG --> CORE
    ENG --> DB
    ENG -.-> LLM
  end
  UI <-->|"JSON and live frames"| API
```

| Part | Where | What it does |
|---|---|---|
| Simulation engine | `crates/sentient-core` | One tick is one virtual minute. A PCG random generator is seeded from the world seed, and all iteration is in id order, so runs are deterministic. Invariants (money conservation, households, relationships, references) are checked in tests and on import. |
| Decision engine | `agents.rs` | Utility scoring over candidate actions with named factors, explanations, and age rules (children go to school; only adults work). |
| Social systems | `social.rs`, `info.rs`, `community.rs` | Conversations, relationships, romance, rivalry, meetups, gossip and rumours, clubs, neighbours, districts. |
| Life course | `lifecycle.rs`, `ambitions.rs` | Births, schooling, coming of age, retirement, death, inheritance, ambitions, careers and histories. |
| Economy and town | `economy.rs`, `daily.rs`, `development.rs` | Conserved ledger, businesses, hiring, prices, rent, benefits, housing moves, construction. |
| Event recording | `world.rs`, `chronicle.rs`, `lifestory.rs` | Every notable change becomes an event with actors, place and importance. The newspaper and life stories are built from events. |
| Persistence | `crates/sentient-server/src/store.rs` | SQLite in WAL mode with zlib-compressed, checksummed snapshots, automatic recovery to the newest valid snapshot, retention and branching. |
| Local server | `engine.rs`, `api.rs` | One engine thread owns the world; HTTP handlers send it requests. A data-folder lock allows one server per folder. Security headers are set on every response. |
| Frontend | `web/src` | React 18 and TypeScript. The isometric town is drawn with Canvas 2D, with procedural art and cached day and night layers. |

Rendering deliberately avoids the GPU. The development laptop's graphics drivers returned blank canvases, so every canvas is CPU-backed, and the Windows launcher opens Edge with GPU acceleration turned off. SENTIENT works the same with or without a graphics card.

More detail: [ARCHITECTURE](docs/ARCHITECTURE.md) · [SIMULATION](docs/SIMULATION.md) · [AGENTS](docs/AGENTS.md) · [ECONOMY](docs/ECONOMY.md) · [PERSISTENCE](docs/PERSISTENCE.md).

## Performance

Measured on the Windows test laptop (Intel Core i7-13700HX, 16 GB RAM, Windows 11, release build) for v1.0.0. A Mac with an Apple M4 was used for development and the long runs. Results on other hardware will differ.

**Simulation throughput** (`sentient bench`; a tick is one virtual minute; at the fastest setting, 1,200×, the town needs 1,200 ticks per second):

| Residents | Ticks per second | Virtual days per real minute | Slowest tick | Save / load | Peak memory |
|---|---|---|---|---|---|
| 50 | 267,514 | 11,146 | 0.2 ms | 10 / 4 ms | 11 MB |
| 100 | 122,543 | 5,106 | 0.3 ms | 20 / 7 ms | 16 MB |
| 250 | 35,567 | 1,482 | 1.1 ms | 50 / 18 ms | 26 MB |
| 500 | 16,107 | 671 | 2.9 ms | 99 / 35 ms | 44 MB |
| 1,000 | 5,733 | 239 | 8.9 ms | 212 / 73 ms | 83 MB |

**Rendering** (CPU time per frame in the renderer, headless Edge on the same laptop, 1600×900, whole-town view; this is draw cost, not the frame rate you see):

| Residents | Mean | 95th percentile |
|---|---|---|
| 50 | 0.6 ms | 2.0 ms |
| 250 | 1.6 ms | 3.6 ms |
| 500 | 1.5 ms | 4.3 ms |
| 1,000 (252 on screen) | 5.3 ms | 11.5 ms |

The renderer caps itself at 30 frames per second and draws nothing while the town is paused and the view is still. A full redraw of the cached city costs 100–200 ms on this laptop's CPU canvas. It happens after a zoom settles, when you pan far, and at most every 2.5 seconds as windows light up, so you may notice a brief hitch after zooming.

**Long runs.** 100 residents simulated for 40 virtual years (2,240 days) in 111 seconds on the M4. There were 0 invariant violations, 97 births and 65 deaths, a third generation after about 28 years, and no evictions; the population ended at 193 and the snapshot at 10.5 MB, with 107 MB peak memory.

Not measured: the frame rate on a physical display. All rendering numbers above come from a headless browser over SSH. See [PERFORMANCE](docs/PERFORMANCE.md) for full tables, before-and-after comparisons and stress cases.

## Getting started

| Platform | Status |
|---|---|
| **Windows 11 (x64)** | Supported. Developed and verified on Windows 11 with Microsoft Edge. Windows 10 x64 should work but has not been tested. |
| macOS (Apple silicon) | Development platform: builds, tests and browser checks pass. Not packaged. |
| Linux | Built and tested in CI on Ubuntu. Not tried interactively. |

### Windows: download

1. Download `SENTIENT-1.0.0-windows-x64.zip` from the [v1.0.0 release](https://github.com/SparshSunilNaik/SENTIENT/releases/tag/v1.0.0) and extract it anywhere you can write to.
2. Double-click **`run-sentient.cmd`**. A console window starts the local server and the town opens in its own Edge window at `http://127.0.0.1:7878`. Any modern browser pointed at that address also works.
3. To stop, press Ctrl+C in the console window, close it, or run **`stop-sentient.cmd`**. The town is saved first and continues from the same moment next time.

The executable is not code-signed, so Windows SmartScreen may warn the first time ("More info" → "Run anyway"). Nothing is installed and nothing starts with Windows. The server only listens on this computer. Your towns live in the `data` folder next to the launcher; to back them up, copy that folder while SENTIENT is stopped. `create-shortcut.ps1` adds an optional desktop shortcut.

### Build from source (any platform)

You need Git, [Rust](https://rustup.rs) 1.89 or newer, and [Node.js](https://nodejs.org) 20.19+ or 22.12+.

```
git clone https://github.com/SparshSunilNaik/SENTIENT.git
cd SENTIENT
cd web && npm ci && npm run build && cd ..
cargo build --release
./target/release/sentient serve --data ./data --open        # Windows: target\release\sentient.exe serve --data data --open
```

The interface is embedded in the binary at build time, so `target/release/sentient` is self-contained. Open `http://127.0.0.1:7878` if a browser does not open by itself. On Windows, `scripts\windows\build.ps1` builds and installs into a `C:\SENTIENT`-style layout with the launchers (see [WINDOWS_SETUP](docs/WINDOWS_SETUP.md)).

### Using it

The first visit shows a short welcome guide. [FIRST_RUN](docs/FIRST_RUN.md) covers the same ground.

| Key | Action |
|---|---|
| Space | Pause or resume |
| 1 to 6 | Speed: 1×, 4×, 15×, 60×, 240×, 1200× |
| V | Spectator mode (Esc leaves, N for the next scene) |
| H | Hide the interface |
| F | Follow the selected resident |
| Arrows, + and − | Pan and zoom (or drag and scroll) |
| P | Show the frame rate |

**Worlds.** The first start creates a town with a random seed. Create more from **Laboratory → Worlds** or the scenario library, or on the command line:

```
sentient new --world NAME [--seed N] [--population N] [--days N]   # create, optionally pre-simulated
sentient serve [--world NAME] [--port 7878] [--data DIR]            # run and serve the interface
sentient check --world NAME                                         # verify a saved world (read-only)
sentient export --world NAME --out FILE                             # save a world to a file
sentient import --file FILE --world NAME                            # load one as a new world
sentient headless --seed N --population N --days N                  # run without the interface
sentient bench --population N                                       # measure simulation speed
```

**Troubleshooting**

- *"SENTIENT is already running with the data folder…"*: another SENTIENT is using that folder. Use the open window, or stop it with `stop-sentient.cmd`.
- *Port 7878 is busy*: change `PORT` in `run-sentient.cmd` (and the address in `stop-sentient.cmd`), or run `sentient serve --port 7879`.
- *Blank or flickering town*: update the browser. SENTIENT already avoids the GPU, so as a last resort set `SENTIENT_BROWSER=default` to open your normal browser instead of the Edge app window.
- *Logs*: `data/logs/sentient.log`.

## Testing and reliability

All results are for the v1.0.0 release commit.

| Check | Result |
|---|---|
| Rust tests (`cargo test --release`): 17 core, 20 simulation, 15 society and generations, 17 server | 69 passed on macOS and on Windows |
| Web unit tests (Vitest) | 6 passed on macOS and on Windows |
| Browser checks (`web/e2e/run.mjs`): rendering, controls, every view, export and import, branching, offline | 27 passed in Chrome on macOS and in Edge on Windows |
| Formatting and lint (`cargo fmt`, `clippy -D warnings`, ESLint, TypeScript) | Clean |
| Real worlds from v0.9.0 and v0.9.5, copied and opened with v1.0.0 | Integrity ok, 0 invariant violations; Eldercombe ran on and passed all browser checks |
| Restart | The same tick, clock and population after a graceful shutdown and restart |
| Accelerated run: 300 residents, 6 virtual years, saved to disk daily | 0 invariant violations (249 s on the laptop) |
| Long run: 100 residents, 40 virtual years | 0 invariant violations |

- **CI** (GitHub Actions) runs formatting, clippy with warnings as errors, all Rust tests and a headless smoke run on Ubuntu and Windows. It also runs the web type-check, lint, unit tests and build, and builds the Windows binary with the interface embedded.
- **Determinism.** Tests assert identical state hashes for the same seed and inputs, and that a restored snapshot continues identically. Two runs on one machine are byte-identical. Millhaven generated on the Mac and on the Windows laptop produced the same events, residents and life stories. Across processor architectures a handful of floating-point values can differ in their last digit, so very long runs on different platforms may eventually diverge.
- **Persistence.** Snapshots are compressed and checksummed. On start, the newest valid snapshot is loaded and anything recorded after it is rewound. A real unclean shutdown on the laptop (power off while running) recovered with integrity intact and zero invariant violations. At most about 5 minutes since the last autosave can be lost.
- **Long horizon.** 40 virtual years with yearly invariant checks: 0 violations.
- **Import validation.** Imported worlds must pass structural checks, reference checks across every list, size caps, and a one-day trial run that exercises every view before they are accepted.
- **Security.** The server binds to 127.0.0.1 and refuses requests whose Host or Origin is not this computer, which blocks other websites and DNS rebinding. Every response carries anti-framing headers. One process at a time may hold a data folder. Two independent reviews were done before release (v0.9.5 and v1.0.0); every finding was fixed or is documented below.
- **Offline.** A browser check fails if the interface makes any request outside this computer. Fonts are bundled, and the only networking code is the optional model adapter.
- **CPU rendering.** A self-check and pixel sampling confirm the town draws on CPU-backed canvases.

## Known limitations

- **A brief hitch after zooming.** The cached city is redrawn when a zoom settles (100–200 ms on the test laptop).
- **Career changes rarely succeed.** In the 40-year run, 19 of 89 attempts to change career succeeded.
- **The model is simple by design.** No credit, loans or interest; rent goes to the town treasury; one town per world. Relationships and moods are numeric scores, not psychology.
- **Long-run trends** are reported, not tuned away: towns age, and inequality drifts with time (the Gini coefficient ranged from 0.34 to 0.54 over 40 years).
- **The optional language model** has only been tested against a mock server. The adapter will contact whatever address you put in `llm.json`.
- **Desktop experience on the test laptop.** The owner has used and accepted the release, but this project has not separately measured the on-screen frame rate, spectator mode on the physical display, or every sound setting. All automated rendering checks ran headless.
- **Cross-platform determinism** is close but not bit-exact (see above).
- **One world runs at a time.** Branching is snapshot-based, not frame-by-frame rewind.
- **The *Generational Town* scenario** simulates four years before opening, which pauses the running town for a few seconds.
- **Unsigned Windows executable**, so SmartScreen may warn on first run.

## Project status

**v1.0.0 is the first stable release, and SENTIENT is now in maintenance mode.** Changes will come from real use: reproducible bugs, security issues and explicit requests. There is no feature roadmap in progress. Ideas recorded for the future, not planned: apprenticeships so career changes can succeed, progressive tax and inheritance tax as Laboratory options, follow-up stories in the newspaper, town events and council votes, a tiled renderer to remove the zoom hitch, and a signed installer.

[CHANGELOG](CHANGELOG.md) · [HANDOVER](docs/HANDOVER.md) · [ROADMAP](docs/ROADMAP.md) · [TESTING](docs/TESTING.md)

## Credits

SENTIENT is an independent project by [SparshSunilNaik](https://github.com/SparshSunilNaik). It is built with Rust ([axum](https://github.com/tokio-rs/axum), [tokio](https://tokio.rs), [rusqlite](https://github.com/rusqlite/rusqlite) with bundled SQLite) and [React](https://react.dev), with [d3-force](https://github.com/d3/d3-force) for the social graph. The interface uses the [Bricolage Grotesque](https://github.com/ateliertriay/bricolage) and [Literata](https://github.com/googlefonts/literata) typefaces under the SIL Open Font License. Every bundled dependency and its license is listed in [THIRD_PARTY_NOTICES](THIRD_PARTY_NOTICES.md). The town's artwork is drawn procedurally at run time; the only image file in the interface is its icon.

This repository does not include a license. You are welcome to read the code, but no permission to copy, modify or redistribute it is granted.

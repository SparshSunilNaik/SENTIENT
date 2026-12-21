# Simulation

**World rules create circumstances. Autonomous decisions create stories. History records consequences.**

## Time
- One tick = one virtual minute. A day is 1,440 ticks; weeks have 7 days; seasons 14 days; a year 56 days.
- Worlds start at 06:00 on day 1 (a Monday in spring). Saturdays and Sundays close offices, workshops and the town hall.
- Speeds: 1×, 4×, 15×, 60×, 240×, 1200× virtual minutes per real second. 4× (a day in 6 real minutes) is the default.

## The town
Generated from a seed (`worldgen.rs`):
- A grid of 8×8 blocks separated by roads; each block holds four lots facing a road.
- The most central block is a plaza with the Town Hall and a fountain; one park per ~170 residents with a pond and paths.
- Central lots are commercial (grocers, cafés, restaurants, taverns, bakeries, bookshops, offices, workshops, plus empty shopfronts for future businesses); outer lots are houses and apartment blocks; spare lots stay as gardens.
- Households are singles, couples, families with adult children and shared flats; some siblings live apart. Initial relationships: partners, family, roommates, coworkers.

## Movement
Residents walk one tile per tick along deterministic A* paths over roads, plazas and parks (`map.rs`; cached, bounded). They disappear into buildings and are shown as lit windows; in parks they stay visible and wander. If a destination is blocked or unreachable, the decision engine records the failure, marks the place unreachable for six hours and chooses something else — nobody freezes.

## Needs and mood
Food, energy, social contact and fun (0–100) decay each tick, faster or slower by activity and personality. Mood blends needs, stress and the emotional tone of current memories. Stress follows financial runway, unpaid rent and unemployment, scaled by emotional stability.

## Weather and seasons
An hourly Markov process per season (clear, overcast, rain, storm, snow in winter, fog). Weather changes decisions (parks are less appealing in rain) and visuals. Daylight follows season-dependent sunrise/sunset.

## Daily processes (`daily.rs`)
Attendance and dismissals, birthdays and retirement at 66, job satisfaction and quitting, goal refresh, relationship decay, natural breakups, outside spending, restlessness and departure, evictions, downsizing, couples moving in together, new businesses, immigration, statistics, milestones.

## Events and the Chronicle
Anything notable is recorded as an `Event` with an importance (0–100), the people and places involved, and plain text. Events at importance ≥12 are stored in SQLite; the most recent 3,000 are also kept in memory. At midnight `chronicle.rs` writes the day's edition of *The Sentinel*: the most important event becomes the lead, others become articles and briefs, and job moves or new friendships are grouped. Every article lists the event ids it was written from, and a test checks that each cited event exists, is from that day and is reflected in the text. Biographies are assembled from state and the resident's recorded events.

## Determinism
- PCG-XSH-RR PRNG seeded via SplitMix64 (`rng.rs`), serialized with the world.
- All iteration is over vectors or `BTreeMap`s in id order; ties are broken by explicit keys.
- Interventions are applied between ticks in the order received.
- Tests assert identical state hashes for identical seeds and inputs, and that a restored snapshot continues identically.

## Invariants (`invariants.rs`, checked in tests)
Unique ids; valid building, business, household and relation references; household membership consistency; building capacity; money conservation (citizens + businesses + treasury + external = constant); no negative money, cash, stock or pantry; finite, in-range needs, traits and relation values; bounded memories, relations, logs and events; no resident stuck in an activity for more than two days.

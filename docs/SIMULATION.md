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
- **Across platforms the match is close, not exact.** Millhaven (seed 5505, 90 residents, 224 days) generated on an Apple-silicon Mac and on the x86-64 Windows laptop has the same 13,061 recorded events, residents and history. But 6 floating-point values in the 6.1 MB snapshot differ in their last digit (decision scores, one mood, one daily average), presumably from platform maths libraries. Two runs on the same platform are byte-identical. Long runs on different platforms can eventually diverge.

## Invariants (`invariants.rs`, checked in tests)
Unique ids; valid building, business, household and relation references; household membership consistency; building capacity; money conservation (citizens + businesses + treasury + external = constant); no negative money, cash, stock or pantry; finite, in-range needs, traits and relation values; bounded memories, relations, logs and events; no resident stuck in an activity for more than two days.

## Generations (`lifecycle.rs`, v0.9.5)
- **Ages and stages.** Children, teenagers, adults, retirees and elders. Children go to school from 6 (a School is built when a town has three or more school-age children), cannot work, and stay with family; at 18 they come of age with skills shaped by their school days.
- **Births.** A couple living together may have a child when the household has room (at most six), at least $1,500 put by, no birth in the past year, and the family value pulls them that way. Children inherit a blend of their parents' personalities. The population cap is respected.
- **Deaths.** Mortality is zero before 60 and rises with age (0.012 × e^((age−60)/8.5) a year, capped at 0.9). On death, savings pass to a partner, then children, then housemates, otherwise the town treasury. Mourners keep a bereavement memory; the Chronicle prints an obituary.
- **Leaving home.** Grown children may move out when they can afford it.

## Information (`info.rs`, v0.9.5)
- **Beliefs.** Each resident remembers up to 20 things they know: news they witnessed, heard or read in *The Sentinel* (linked to recorded events), and rumours, which are guesses about other residents or businesses (someone is struggling, a secret romance, money trouble).
- **Spread.** When people talk they may pass on what they know (45% a time, at most four people removed from the source). Juicy rumours travel further. Every hop is logged, so the UI can show exactly who told whom.
- **Settling rumours.** Rumours are checked against what actually happens, such as a business closing or a romance becoming public. They are marked *confirmed* or *proved wrong*, and the Chronicle's rumour mill reports the outcome.

## Community and town growth (`community.rs`, `development.rs`, v0.9.5)
- **Districts.** The map is divided into named neighbourhoods (Old Town around the town hall).
- **Clubs.** Residents with a shared interest found clubs that meet weekly at a venue; members invite friends; clubs fold after repeated poorly attended meetings. Neighbours chat over the fence in the evening.
- **Construction.** The treasury funds new houses and apartment blocks after sustained housing pressure, a school when children need one, shopfronts for would-be founders, and outside investment (an office or workshop) after a long spell of high unemployment. Building sites are visible for several days. Buildings are renovated over time.

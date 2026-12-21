# Agents

Each resident (`model.rs: Citizen`) has an identity (id, name, age, birthday, appearance), a household and home, an occupation and vocation, skill, money, eight personality traits, needs, mood and stress, goals, commitments, a bounded memory, relationships, reputation, favourite places and a log of recent decisions.

## Personality
Openness, conscientiousness, extraversion, agreeableness, emotional stability, risk tolerance, ambition and sociability, each 0–1 (mean 0.5, sd ≈0.2). They feed directly into decision weights, interaction rates and outcomes, stress, quitting, starting businesses and romance. The Laboratory can shift any trait for the whole town.

Measured effect (test `personality_changes_measured_behaviour`): the same town with extraversion and sociability raised by 0.35 spends at least 1.3× as many resident-minutes socialising as the same town with them lowered by 0.35, and has more conversations.

## Decision engine (`agents.rs`)
When an activity finishes, the resident scores every available candidate and takes the best:

| Candidate | Main factors |
|---|---|
| Sleep | fatigue, night time, daytime penalty, exhaustion, recovery goal; alarm before an early shift |
| Eat at home | hunger, mealtime, thrift, pantry stock |
| Eat out (best venue) | hunger, company, favourite place, memories of the place, quality, friends or rivals present, price vs savings, distance |
| Buy groceries | pantry low, hunger, organisation, price |
| Work | duty × conscientiousness, money worries, job satisfaction, lateness, fatigue |
| Socialise (café, tavern, park) | loneliness × extraversion/sociability, boredom, friends/rivals present, favourite place, memories, free time, weather, darkness, price |
| Leisure (park, bookshop) | boredom × openness, weather, daylight, price |
| Visit a friend | loneliness, affinity, memories together (only if the friend is home and awake) |
| Relax at home | baseline, introversion, fatigue |
| Look for work | job goals, money worries, ambition, time unemployed |
| Keep a meetup | promise × conscientiousness, affinity |

Plus a small deterministic "whim" scaled by openness. Activities are capped so they end before the next shift or meetup. Constraints such as "pantry is empty", "can't afford X" or "could not reach Y" are recorded.

**Explainability:** the last eight decisions per resident are stored with the top five candidates, their scores and their largest factors. The inspector's *Mind* tab shows them.

## Memory (`memory.rs`)
Up to 36 memories per resident, each with event kind, participants, place, time, valence (−1…1), salience (0…1), summary, a link to the recorded event and a recall counter. Strength decays with a half-life that grows with salience, emotional intensity and recalls. When full, the weakest memory is evicted. Recurring interactions with the same person (arguments, talks, meetups) fold into one strengthening memory. Mundane first meetings fade within about two weeks; firings, romances and evictions last.

Memories change decisions: places carry the summed emotional weight of what happened there; a remembered rival present at a venue lowers its appeal; hiring decisions penalise people previously fired from that business; job seekers weigh their memories of a workplace.

## Relationships and social life (`social.rs`)
Directed relations with familiarity, affinity, trust, romance, bond (family, partner, ex), interaction and argument counts. Labels: stranger, acquaintance, friend, close friend, rival, partner, family, ex-partner.

Residents in the same place may talk. Outcome probabilities depend on agreeableness, stress, current affinity, grudges, stability, compatibility and familiarity:
- **chat** — familiarity up; affinity rises for compatible pairs; occasional gossip passes on opinions of third parties (shifting the listener's view and the subject's reputation) and venue recommendations; friends may plan a meetup at a slot that fits both shifts;
- **heart-to-heart** — trust and affinity up, a memory for both;
- **argument** — affinity and trust down (each repeat cuts deeper), stress up, a memory; repeated clashes make rivals;
- **help** — a friend gives money to someone struggling; trust, reputation and a strong memory;
- **flirting** — between unattached adults with chemistry; mutual romance makes them a couple, who may later move in together; love that goes cold ends in a breakup.

Meetups are kept, missed by both, or one person is stood up (trust falls, a memory forms, repeated let-downs can end a romance). Dialogue lines are drawn from each speaker's real state: job and satisfaction, actual openings at their workplace, money stress, goals, partner, rivals, shared memories, favourite places and genuine recent news.

## Goals
Refreshed daily: find a job, find a better job, build savings, open a business, make friends, find a partner, find a cheaper home, recover from burnout. Goals add weight to related actions and trigger daily processes (job applications, relocation, founding a business).

## Ask a resident
The *Life story* tab lets you ask a question. By default the answer is assembled offline from the resident's recorded facts. An optional local language model can phrase the answer instead; see [PERSISTENCE.md](PERSISTENCE.md#optional-language-model) for how it is limited.

## Values, interests and ambitions (v0.9.5)
- **Values** (family, wealth, status, community, security, adventure) sit alongside personality. They add named factors to decisions, such as "Values money" or "Family at home", so two residents in the same situation choose differently for visible reasons.
- **Ambitions** are long-term plans chosen from values and circumstances: buy a home, build savings, open a business, earn a promotion, change career, start a family, make peace with someone, get back on their feet. Each has a reason, progress and a deadline, and is checked for feasibility against income before it is adopted (at most two at a time). Achieving or failing one leaves a memory and a recorded event.
- **Careers.** Skills grow with shifts worked; promotions are weekly (titles and pay rise with level); residents can retrain and change field. Job and home histories are kept for life stories.
- **Explanations.** Each decision stores a one-sentence summary ("Working at The Lantern Table, mostly because of duty and job satisfaction. Eating out was the runner-up, held back by price."), built only from the factors that actually scored, plus the top four options and their factors.
- **Life stories** (`lifestory.rs`) are written in chapters (beginnings, working life, love and family, friends and rivals, homes, hopes and setbacks, today or the end of the story). Every sentence comes from stored state or recorded events, whose ids are attached.

# Roadmap

## Done
- v0.1–v0.9: the living town, agents, relationships, economy, visual city, interface, Chronicle, experiments, reliability and packaging.
- v0.9.5: generations, values and ambitions, careers, news and rumours, clubs and districts, town growth, seasons and visual polish, spectator mode, ambient sound, life stories, a richer *Sentinel*, the scenario library, and a security review with fixes. See [CHANGELOG.md](../CHANGELOG.md) and [HANDOVER.md](HANDOVER.md).

## Before v1.0
1. **Owner acceptance on the desktop.** Run `run-sentient.cmd`, watch for an evening, try spectator mode (V) and sound (Settings), and note the on-screen frame rate (press P). v1.0 should be tagged only after this.

## Highest-value next steps
1. **Career changes rarely succeed** (11 of 117 in a 40-year run). Retraining should open more doors, for example apprenticeships and owners hiring retrained friends.
2. **Long-run demography.** Towns age and shrink slowly after about 20 years. Young families could be drawn in when schools have room, and birth decisions could respond to housing.
3. **Inequality.** The Gini coefficient rises from 0.46 to 0.57 over 40 years. Consider progressive tax or benefits as Laboratory options, and inheritance tax.
4. **Simulation speed.** v0.9.5 is about 20% slower than v0.9.0. Profiling the belief-sharing and neighbour passes is the likely win.
5. **Renderer.** A full redraw still costs 100–200 ms on the laptop's CPU canvas. Drawing it progressively, in tiles, would remove the hitch when a zoom settles.
6. **Chronicle.** Follow-ups on running stories, and letters to the editor drawn from residents' strongest memories.
7. **Town events.** Markets, festivals and council votes on rent and tax.
8. **Packaging.** An installer with Start-menu shortcuts (never auto-start), and a signed binary.
9. **Language model (optional).** Newspaper prose enhancement with the same eligibility, limits and grounding as interviews.

## Known limitations
- Branching is snapshot-based; there is no arbitrary frame-by-frame rewind.
- The economy is deliberately simple: no credit, loans or interest; rent goes to the town treasury.
- Only one world runs at a time (others can be opened, compared, or used for A/B experiments in memory).
- The Generational Town scenario simulates four years before it opens, which pauses the running town for a few seconds.

# Roadmap and maintenance

## Status: v1.0.0, maintenance mode

SENTIENT is feature-complete for 1.0. Active feature development has stopped. Future changes should come from:

- reproducible bugs found in real use;
- security issues;
- explicit requests from the owner.

A maintenance change should be small, tested and recorded in [CHANGELOG.md](../CHANGELOG.md). The release checks in [TESTING.md](TESTING.md) should pass before any new tag.

## History
- v0.1–v0.9: the living town, agents, relationships, economy, visual city, interface, Chronicle, experiments, reliability and packaging.
- v0.9.5: generations, values and ambitions, careers, news and rumours, clubs and districts, town growth, seasons and visual polish, spectator mode, ambient sound, life stories, a richer *Sentinel*, the scenario library.
- v1.0.0: release engineering, a final audit with fixes, documentation and the Windows archive. See [HANDOVER.md](HANDOVER.md).

## Future work (recorded, not planned)
These are possible improvements, in rough order of value. None is being worked on.

1. **Career changes** rarely succeed (19 of 89 in a 40-year run). Apprenticeships, or owners hiring retrained friends, would open more doors.
2. **Inequality controls.** Progressive tax and inheritance tax as Laboratory options; the Gini coefficient drifts between 0.34 and 0.54 over decades.
3. **Renderer.** Redraw the cached city in tiles, to remove the 100–200 ms hitch after a zoom on CPU canvases.
4. **Simulation speed.** v0.9.5 and later are about 20% slower than v0.9.0. Profiling belief sharing and the neighbour pass is the likely win.
5. **Chronicle.** Follow-up stories on running storylines, and letters to the editor drawn from residents' strongest memories.
6. **Town events.** Markets, festivals and council votes on rent and tax.
7. **Packaging.** A signed executable or installer (never auto-start).
8. **Optional language model.** Testing against a real local model, and restricting the adapter to loopback and LAN addresses.
9. **Small robustness items** found in the v1.0.0 audit (see HANDOVER): a concurrency limit for background experiments, and running the *Generational Town* scenario off the engine thread.

## Known limitations
See the README's [Known limitations](../README.md#known-limitations).

# SENTIENT — Development Progress Log

Persistent record so work can resume after interruption. Newest entries at the bottom.

## Environment
- Controller: Mac (Claude Code). Runtime/build target: Windows laptop `ssn74@192.168.29.148` (key auth, cmd default shell).
- Windows workspace: `C:\SENTIENT`. Rust 1.100.1 (MSVC, installed via rustup), Node 26, Git, VS Build Tools 2026.
- Windows `gh` token is invalid → pushes happen from the Mac; Windows pulls from the public repo.

## Log
- Core simulation crate (`crates/sentient-core`): world generation, needs, utility decisions with explanations,
  bounded salience memory, relationships/romance/rivalry, commitments, gossip/influence, economy with exact
  money conservation, housing, migration, weather, chronicle, invariants, interventions. 32 tests passing.

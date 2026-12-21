# Persistence

## Layout
```
<data>/                       default C:\SENTIENT\data on the laptop (--data or SENTIENT_DATA to change)
  sentient.json               which world opens next
  worlds/<name>.db            one SQLite database per world or timeline branch
  logs/sentient.log           application log (rotates at 5 MB)
  llm.json                    optional language-model settings (created disabled)
  llm-usage.json              model call and token accounting
```

## Database (`crates/sentient-server/src/store.rs`)
- SQLite in WAL mode, `synchronous=NORMAL`, schema versioned with `PRAGMA user_version` and applied in a transaction; a newer schema than the binary supports is refused rather than modified.
- Tables: `meta`, `snapshots` (zlib-compressed JSON world + FNV-64 checksum + schema version), `events`, `editions`, `stats`.
- The simulation thread is the only writer.

## Saving
- Events are written in batched transactions as they happen (importance ≥12).
- Each new virtual day stores the newspaper edition and the day's statistics.
- Automatic snapshots: once per virtual day (at most every 45 real seconds) and every 5 real minutes while running; the 12 most recent automatic snapshots are kept. Manual saves, branch points and exit saves are kept.
- Graceful shutdown (Ctrl+C, closing the console window, `stop-sentient.cmd` or `POST /api/shutdown`) saves a final snapshot and checkpoints the WAL.

## Recovery
On start the newest snapshot that passes its checksum and deserializes is loaded; corrupt ones are skipped and reported in the Laboratory. Events, editions and statistics recorded after the loaded snapshot are deleted so the database never describes a future the world doesn't know about. Tests cover a corrupted newest snapshot and reopening without destructive migration.

Verified on the Windows laptop: shut down a running world and restarted it; the same world reopened in 14.6 ms with identical resident state.

## Retention
Events below importance 30 older than 60 virtual days are deleted weekly; newsworthy events are kept indefinitely. A four-virtual-year headless run with 250 residents produced a 7.3 MB database (headless runs skip retention).

## Timelines and branching
Snapshot-based, not frame-by-frame rewind. *Branch from now* or *Branch from here* (any saved snapshot) creates a new world database with the history up to that moment and opens it; the original timeline is untouched. *Compare* charts daily statistics of two worlds side by side. *Controlled experiment* runs two in-memory copies of the present, one with a change, for up to 60 days on a background thread and charts the difference without touching the live town.

## Export and import
`GET /api/export` (or `sentient export`) writes a compressed snapshot file; importing validates every invariant before creating a new world.

## Optional language model
`llm.json` is created with `"enabled": false`. When the owner enables it and names a model on a local Ollama-compatible endpoint (plain `http://` only), "Ask a resident" may phrase answers with it. Safeguards: per-feature eligibility (only `interview`), a daily call limit (40), a token cap per answer (220), a timeout (25 s), an answer cache, usage accounting (`llm-usage.json`, shown in the Laboratory), and a fallback to the offline answer on any failure. Prompts contain only recorded facts, and model output is display-only: it never changes the world. Nothing is downloaded and no paid API is called. With the adapter disabled the application behaves identically.

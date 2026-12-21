// The spectator-mode camera director. Every shot is chosen from real simulation activity:
// news as it happens, the busiest places, building sites, and residents on their way to
// something that matters to them. Nothing is random scenery.

import { ACTIVITY_LABELS, FLAG_HIDDEN, FLAG_TRAVEL, type SimEvent } from '../api';
import type { LiveFeed } from '../live';
import type { CityRenderer } from './renderer';

export interface Shot {
  kind: 'event' | 'crowd' | 'construction' | 'follow' | 'overview';
  title: string;
  caption: string;
  key: string;
  tx: number;
  ty: number;
  zoom: number;
  follow?: number;
  until: number;
  started: number;
}

const INTERESTING_ACTS = new Set([6, 7, 11, 12, 13, 15]); // socialising, visiting, meetup, school, club, making amends

export class Director {
  shot: Shot | null = null;
  private recent: string[] = [];
  private queue: SimEvent[] = [];
  private unsub: (() => void) | null = null;
  onShot: (s: Shot | null) => void = () => {};

  constructor(
    private r: CityRenderer,
    private feed: LiveFeed,
  ) {}

  start() {
    this.unsub = this.feed.onEvent((e) => {
      if (e.importance >= 38 && (e.building != null || e.actors.length)) this.queue.push(e);
      if (this.queue.length > 12) this.queue.shift();
    });
    this.r.onFrame = (now) => this.tick(now);
    this.next(performance.now());
  }

  stop() {
    this.unsub?.();
    this.r.onFrame = null;
    this.r.follow = null;
    this.r.camEase = 0.002;
    this.shot = null;
    this.onShot(null);
  }

  skip() {
    this.next(performance.now());
  }

  private tick(now: number) {
    const s = this.shot;
    if (!s || now > s.until) {
      this.next(now);
      return;
    }
    // A slow drift keeps still shots alive (a gentle push-in across the shot).
    if (s.follow == null) {
      const t = (now - s.started) / (s.until - s.started);
      this.r.camEase = 0.25;
      this.r.centerOnTile(s.tx + t * 0.8, s.ty - t * 0.4, s.zoom * (1 + t * 0.08), 0.25);
    }
  }

  private building(id: number | null | undefined) {
    if (id == null) return null;
    return this.r.worldInfo?.buildings[id] ?? null;
  }

  private candidates(now: number): Shot[] {
    const f = this.feed.frame;
    const w = this.r.worldInfo;
    if (!f || !w) return [];
    const out: (Shot & { score: number })[] = [];
    const dur = 20000 + Math.random() * 8000;
    const base = { started: now, until: now + dur };
    // News, newest first.
    for (const e of [...this.queue].reverse()) {
      const b = this.building(e.building);
      const person = e.actors.find((a) => {
        const t = this.feed.tracks.get(a);
        return t && !(t.flags & FLAG_HIDDEN);
      });
      if (!b && person == null) continue;
      const tx = b ? b.x + b.w / 2 : this.feed.tracks.get(person!)!.x;
      const ty = b ? b.y + b.h / 2 : this.feed.tracks.get(person!)!.y;
      out.push({ ...base, kind: 'event', title: e.label ?? e.kind, caption: e.text, key: `e${e.id}`, tx, ty, zoom: 1.7, follow: b ? undefined : person, score: 3 + e.importance / 20 });
    }
    // The busiest places right now.
    const social = new Set(['Cafe', 'Bar', 'Restaurant', 'Park', 'Bakery', 'Bookstore', 'School', 'TownHall']);
    const crowds = w.buildings
      .filter((b) => social.has(b.kind) && (f.occ[b.id] ?? 0) >= 4)
      .sort((a, b) => (f.occ[b.id] ?? 0) - (f.occ[a.id] ?? 0))
      .slice(0, 3);
    for (const b of crowds) {
      const n = f.occ[b.id];
      const what = b.kind === 'School' ? 'at school' : b.kind === 'Park' ? 'out in' : 'gathered at';
      out.push({ ...base, kind: 'crowd', title: b.name, caption: `${n} residents ${what} ${b.kind === 'School' ? b.name : b.name}${b.district ? `, ${b.district}` : ''}.`, key: `b${b.id}`, tx: b.x + b.w / 2, ty: b.y + b.h / 2, zoom: b.kind === 'Park' ? 1.3 : 1.8, score: 1.5 + n / 5 });
    }
    // Building sites.
    for (const b of w.buildings.filter((b) => b.kind === 'Construction')) {
      const c = b.construction;
      out.push({ ...base, kind: 'construction', title: 'Building work', caption: c ? `Work under way on ${c.name}${c.reason ? `: ${c.reason}` : ''}.` : `Work under way in ${b.district ?? 'town'}.`, key: `b${b.id}`, tx: b.x + b.w / 2, ty: b.y + b.h / 2, zoom: 1.7, score: 2 });
    }
    // Someone on their way to something that matters.
    const travellers = f.c.filter((c) => c[4] & FLAG_TRAVEL && INTERESTING_ACTS.has(c[3]));
    for (const c of travellers.slice(0, 6)) {
      const who = w.citizens[c[0]];
      if (!who) continue;
      const label = (ACTIVITY_LABELS[c[3]] ?? '').toLowerCase();
      out.push({ ...base, kind: 'follow', title: who.name, caption: `${who.first} is on the way: ${label}.`, key: `c${c[0]}`, tx: c[1], ty: c[2], zoom: 2.0, follow: c[0], until: now + 16000, score: 1.8 });
    }
    // A wide view at dawn, dusk or night, or when nothing else is happening.
    const h = f.clock.hour;
    const golden = (h >= 6 && h <= 7) || (h >= 18 && h <= 20) || h >= 22 || h < 5;
    out.push({ ...base, kind: 'overview', title: w.town, caption: golden ? `${f.clock.weekday} ${h >= 12 ? 'evening' : 'morning'} in ${w.town}.` : `${f.pop} people live in ${w.town}.`, key: 'overview', tx: w.width / 2, ty: w.height / 2, zoom: 0.75, score: golden ? 2.2 : 0.8 });
    // Don't repeat recent subjects.
    return out
      .filter((s) => !this.recent.includes(s.key))
      .sort((a, b) => b.score - a.score)
      .map((s) => s as Shot);
  }

  private next(now: number) {
    const c = this.candidates(now);
    // Mostly the best shot, sometimes the runner-up, for variety.
    const pick = c.length > 1 && Math.random() < 0.35 ? c[1] : c[0];
    if (!pick) return;
    this.queue = this.queue.filter((e) => `e${e.id}` !== pick.key);
    this.recent.push(pick.key);
    if (this.recent.length > 6) this.recent.shift();
    this.shot = pick;
    if (pick.follow != null) {
      this.r.follow = pick.follow;
      this.r.centerOnTile(pick.tx, pick.ty, pick.zoom, 0.2);
    } else {
      this.r.follow = null;
      this.r.centerOnTile(pick.tx, pick.ty, pick.zoom, 0.2);
    }
    this.onShot(pick);
  }
}

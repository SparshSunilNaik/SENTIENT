import { describe, expect, it } from 'vitest';
import { money } from './api';
import { LiveFeed } from './live';
import { iso, pointInPoly, unIso } from './render/iso';
import { parseHash } from './route';

const frame = (tick: number, c: [number, number, number, number, number, number, number][], tps = 4) =>
  ({ tick, c, tps, events: [], clock: {} as never, daylight: 1, weather: { kind: 'Clear', temp: 10, intensity: 0 }, occ: [], open: [], talk: [], pop: c.length, paused: false, speed: 1, mode: 'Observer', world: 'main', buildingsVersion: 1 }) as never;

describe('isometric projection', () => {
  it('round-trips between tiles and screen', () => {
    for (const [x, y] of [[0, 0], [3.5, 7.25], [20, 1]]) {
      const [sx, sy] = iso(x, y);
      const [bx, by] = unIso(sx, sy);
      expect(bx).toBeCloseTo(x);
      expect(by).toBeCloseTo(y);
    }
  });
  it('hit-tests polygons', () => {
    const sq: [number, number][] = [[0, 0], [10, 0], [10, 10], [0, 10]];
    expect(pointInPoly(5, 5, sq)).toBe(true);
    expect(pointInPoly(15, 5, sq)).toBe(false);
  });
});

describe('live feed interpolation', () => {
  it('moves residents smoothly between frames and snaps on teleports', () => {
    const f = new LiveFeed();
    f.ingest(frame(1, [[1, 0, 0, 0, 1, 2, -1]]), 0);
    f.ingest(frame(2, [[1, 1, 0, 0, 1, 2, -1]]), 250);
    const mid = f.position(1, 250 + f.interval / 2)!;
    expect(mid[0]).toBeGreaterThan(0);
    expect(mid[0]).toBeLessThan(1);
    expect(f.position(1, 250 + f.interval * 2)![0]).toBeCloseTo(1);
    // Entering a building (hidden flag) or a long jump snaps instead of sliding through walls.
    f.ingest(frame(3, [[1, 9, 9, 0, 2, 2, 5]]), 500);
    expect(f.position(1, 501)).toEqual([9, 9]);
  });
  it('forgets residents who are no longer in the frame', () => {
    const f = new LiveFeed();
    f.ingest(frame(1, [[1, 0, 0, 0, 0, 2, -1], [2, 1, 1, 0, 0, 2, -1]]), 0);
    f.ingest(frame(2, [[2, 1, 1, 0, 0, 2, -1]]), 100);
    expect(f.tracks.has(1)).toBe(false);
  });
});

describe('formatting and routing', () => {
  it('formats cents as dollars', () => {
    expect(money(123456)).toBe('$1,234');
    expect(money(-500)).toBe('-$5');
    expect(money(null)).toBe('—');
  });
  it('parses hash routes', () => {
    expect(parseHash('#/residents/12')).toEqual({ page: 'residents', arg: '12' });
    expect(parseHash('#/nowhere')).toEqual({ page: 'world', arg: undefined });
  });
});

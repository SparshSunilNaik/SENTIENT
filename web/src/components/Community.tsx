import { useEffect, useState } from 'react';
import { get, type SimEvent } from '../api';
import { go } from '../route';
import type { PersonRef } from './CitizenInspector';

interface Club {
  id: number;
  name: string;
  interest: string;
  active: boolean;
  members: PersonRef[];
  venue: string;
  venueId: number;
  weekday: string;
  hour: number;
  founded: number;
  meetings: number;
  lastAttendance: number;
  founder: PersonRef;
}
interface Rumour {
  key: string;
  text: string;
  kind: string;
  resolved: boolean | null;
  started: number;
  startedBy: PersonRef;
  hops: number;
}
interface Story {
  key: string;
  reach: number;
  event: SimEvent & { day: number; label: string };
}
interface CommunityData {
  clubs: Club[];
  rumours: Rumour[];
  stories: Story[];
}
interface Hop {
  from: number | null;
  fromName: string | null;
  to: number;
  toName: string;
  tick: number;
  time: string;
  via: string;
  confidence: number;
}
interface SpreadData {
  key: string;
  text?: string | null;
  event?: number | null;
  hops: Hop[];
  rumour: { text: string; resolved: boolean | null; kind: string } | null;
}

const VIA: Record<string, string> = { Witnessed: 'saw it', Heard: 'heard it', Newspaper: 'read it in The Sentinel' };

function rumourStatus(r: { resolved: boolean | null }) {
  return r.resolved === true ? ['Confirmed', 'good'] : r.resolved === false ? ['Proved wrong', 'bad'] : ['Unconfirmed', 'warn'];
}

/** How one piece of news or gossip passed from person to person. */
export function SpreadView({ query, title, onClose }: { query: string; title?: string; onClose: () => void }) {
  const [d, setD] = useState<SpreadData | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    setD(null);
    get<SpreadData>(`/api/spread?${query}`).then(setD).catch((e) => setError(e.message));
  }, [query]);
  // Group by day so the shape of the spread is visible: a few at first, then many.
  const days = new Map<number, Hop[]>();
  for (const h of d?.hops ?? []) {
    const day = Math.floor(h.tick / 1440);
    days.set(day, [...(days.get(day) ?? []), h]);
  }
  const max = Math.max(1, ...[...days.values()].map((x) => x.length));
  return (
    <section className="card surface" style={{ padding: '16px 18px', marginTop: 16 }} aria-label="How it spread">
      <div style={{ display: 'flex', justifyContent: 'space-between', gap: 8 }}>
        <h2 style={{ margin: 0 }}>How it spread</h2>
        <button className="btn" onClick={onClose}>
          Close
        </button>
      </div>
      {error && <div className="error">{error}</div>}
      {d && (
        <>
          <p style={{ fontFamily: 'var(--font-paper)', fontSize: 17 }}>{d.text ?? d.rumour?.text ?? title ?? 'News'}</p>
          {d.rumour && <span className={`pill ${rumourStatus(d.rumour)[1]}`}>Rumour: {rumourStatus(d.rumour)[0].toLowerCase()}</span>}
          {d.hops.length === 0 ? (
            <p className="muted">No one has passed this on yet, or the record of it has been trimmed.</p>
          ) : (
            <>
              <p className="faint" style={{ fontSize: 12.5 }}>
                {d.hops.length} {d.hops.length === 1 ? 'person' : 'people'} learned of it over {days.size} day{days.size === 1 ? '' : 's'}.
              </p>
              <div className="spread-days">
                {[...days.entries()].map(([day, hs]) => (
                  <div key={day} className="spread-day" title={`Day ${day + 1}: ${hs.length}`}>
                    <div className="bar" style={{ height: `${(hs.length / max) * 100}%` }} />
                    <span className="faint">{day + 1}</span>
                  </div>
                ))}
              </div>
              <div style={{ maxHeight: 340, overflowY: 'auto', marginTop: 8 }}>
                {d.hops.map((h, i) => (
                  <div className="spread-hop" key={i}>
                    <span className="faint" style={{ whiteSpace: 'nowrap' }}>{h.time}</span>
                    <span>
                      <button className="link" onClick={() => go('residents', h.to)}>
                        {h.toName}
                      </button>{' '}
                      {h.from != null ? (
                        <>
                          heard it from{' '}
                          <button className="link" onClick={() => go('residents', h.from!)}>
                            {h.fromName}
                          </button>
                        </>
                      ) : (
                        VIA[h.via] ?? h.via
                      )}
                      {d.rumour ? <span className="faint">, believes it {Math.round(h.confidence * 100)}%</span> : null}
                    </span>
                  </div>
                ))}
              </div>
            </>
          )}
        </>
      )}
    </section>
  );
}

export default function Community({ arg }: { arg?: string }) {
  const [d, setD] = useState<CommunityData | null>(null);
  const [error, setError] = useState<string | null>(null);
  const initial = arg?.startsWith('spread-e') ? `event=${arg.slice(8)}` : arg?.startsWith('spread-k') ? `key=${arg.slice(8)}` : null;
  const [spread, setSpread] = useState<{ q: string; title?: string } | null>(initial ? { q: initial } : null);
  useEffect(() => {
    const load = () => get<CommunityData>('/api/community').then(setD).catch((e) => setError(e.message));
    load();
    const t = setInterval(load, 8000);
    return () => clearInterval(t);
  }, []);
  useEffect(() => {
    if (spread) document.getElementById('spread-anchor')?.scrollIntoView({ behavior: 'smooth' });
  }, [spread]);
  if (error) return <div className="error">{error}</div>;
  if (!d) return null;
  const active = d.clubs.filter((c) => c.active);
  const past = d.clubs.filter((c) => !c.active);
  return (
    <>
      <div id="spread-anchor" />
      {spread && <SpreadView query={spread.q} title={spread.title} onClose={() => setSpread(null)} />}
      <div className="grid2" style={{ marginTop: 18 }}>
        <section>
          <h2>Talk of the town</h2>
          <p className="faint" style={{ fontSize: 12.5, marginTop: -4 }}>
            News that reached the most people, counted from who told whom.
          </p>
          {d.stories.length === 0 && <p className="muted">Nothing has travelled far yet.</p>}
          <ul className="list">
            {d.stories.map((s) => (
              <li key={s.key}>
                <div>{s.event.text}</div>
                <div className="faint" style={{ fontSize: 12 }}>
                  Day {s.event.day + 1}, reached {s.reach} {s.reach === 1 ? 'person' : 'people'}.{' '}
                  <button className="link" onClick={() => setSpread({ q: `key=${s.key}`, title: s.event.text })}>
                    How it spread
                  </button>
                </div>
              </li>
            ))}
          </ul>
          <h2>Rumours</h2>
          <p className="faint" style={{ fontSize: 12.5, marginTop: -4 }}>
            Guesses residents made and passed on. Some turn out true; the simulation checks them against what actually happens.
          </p>
          {d.rumours.length === 0 && <p className="muted">No gossip going round.</p>}
          <ul className="list">
            {d.rumours.slice(0, 15).map((r) => {
              const [label, cls] = rumourStatus(r);
              return (
                <li key={r.key}>
                  <div style={{ display: 'flex', justifyContent: 'space-between', gap: 8 }}>
                    <span>{r.text}</span>
                    <span className={`pill ${cls}`}>{label}</span>
                  </div>
                  <div className="faint" style={{ fontSize: 12 }}>
                    Started by{' '}
                    <button className="link" onClick={() => go('residents', r.startedBy.id)}>
                      {r.startedBy.name}
                    </button>{' '}
                    on day {r.started + 1}, passed on {r.hops} time{r.hops === 1 ? '' : 's'}.{' '}
                    <button className="link" onClick={() => setSpread({ q: `key=${r.key}` })}>
                      How it spread
                    </button>
                  </div>
                </li>
              );
            })}
          </ul>
        </section>
        <section>
          <h2>Clubs</h2>
          <p className="faint" style={{ fontSize: 12.5, marginTop: -4 }}>
            Residents with a shared interest start clubs; they fold if nobody turns up.
          </p>
          {active.length === 0 && <p className="muted">No clubs meet at the moment.</p>}
          <ul className="list">
            {active.map((c) => (
              <li key={c.id}>
                <b>{c.name}</b>
                <div className="faint" style={{ fontSize: 12.5 }}>
                  {c.weekday}s at {String(c.hour).padStart(2, '0')}:00, {c.venue}. Founded by {c.founder.name} on day {c.founded + 1}; {c.meetings} meetings, {c.lastAttendance} came last time.
                </div>
                <div className="tree-row" style={{ marginTop: 4 }}>
                  {c.members.map((m) => (
                    <button key={m.id} className="person-chip" onClick={() => go('residents', m.id)}>
                      {m.name}
                    </button>
                  ))}
                </div>
              </li>
            ))}
          </ul>
          {past.length > 0 && (
            <p className="faint" style={{ fontSize: 12.5 }}>
              Clubs that have folded: {past.map((c) => c.name).join(', ')}.
            </p>
          )}
        </section>
      </div>
    </>
  );
}

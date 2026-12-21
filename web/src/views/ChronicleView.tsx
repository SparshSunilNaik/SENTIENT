import { useEffect, useState } from 'react';
import { get, type SimEvent } from '../api';
import { go } from '../route';
import { useWorld } from '../worldData';

interface Article {
  category: string;
  headline: string;
  body: string;
  event_ids: number[];
  importance: number;
}

interface Edition {
  day: number;
  date: string;
  number: number;
  lead: Article;
  articles: Article[];
  briefs: Article[];
  weather: string;
  notes: string[];
}

interface Index {
  day: number;
  date: string;
  headline: string;
  category: string;
}

const KINDS = ['', 'BusinessOpened', 'BusinessClosed', 'Hired', 'Quit', 'Layoff', 'Fired', 'Romance', 'Breakup', 'MovedIn', 'Friendship', 'Rivalry', 'Argument', 'StoodUp', 'Helped', 'Evicted', 'Relocated', 'Arrival', 'Departure', 'Gathering', 'Weather', 'Milestone', 'Intervention', 'Birthday', 'Retired', 'WagesUnpaid'];

function Cite({ ids }: { ids: number[] }) {
  if (!ids.length) return <div className="cite">Based on the day's recorded statistics.</div>;
  return (
    <div className="cite">
      Source: recorded event{ids.length > 1 ? 's' : ''}{' '}
      {ids.map((id, i) => (
        <span key={id}>
          {i > 0 && ', '}#{id}
        </span>
      ))}
    </div>
  );
}

export default function ChronicleView({ arg }: { arg?: string }) {
  const { world } = useWorld();
  const [index, setIndex] = useState<Index[]>([]);
  const [ed, setEd] = useState<Edition | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [q, setQ] = useState('');
  const [kind, setKind] = useState('');
  const [minImp, setMinImp] = useState(30);
  const [events, setEvents] = useState<SimEvent[] | null>(null);
  const [tab, setTab] = useState<'paper' | 'search'>('paper');

  useEffect(() => {
    get<Index[]>('/api/chronicle?limit=120').then(setIndex).catch((e) => setError(e.message));
  }, []);
  const day = arg != null ? Number(arg) : index[0]?.day;
  useEffect(() => {
    if (day == null || Number.isNaN(day)) return;
    get<Edition>(`/api/chronicle/${day}`).then((d) => (setEd(d), setError(null))).catch((e) => setError(e.message));
  }, [day]);
  useEffect(() => {
    if (tab !== 'search') return;
    const t = setTimeout(() => {
      const p = new URLSearchParams({ q, kind, min: String(minImp), limit: '150' });
      get<SimEvent[]>(`/api/events?${p}`).then(setEvents).catch((e) => setError(e.message));
    }, 250);
    return () => clearTimeout(t);
  }, [q, kind, minImp, tab]);

  const actorLinks = (actors: number[]) =>
    actors.slice(0, 4).map((a, i) => (
      <span key={a}>
        {i > 0 && ', '}
        <button className="link" onClick={() => go('residents', a)}>{world?.citizens[a]?.name ?? `#${a}`}</button>
      </span>
    ));

  return (
    <main className="page">
      <div className="paper">
        <div className="masthead">
          <div className="title">The Sentinel</div>
          <div className="meta">
            <span>{world?.town ?? ''}'s evening paper, written only from what actually happened</span>
            {ed && <span>No. {ed.number}, {ed.date}</span>}
            {ed && <span>Weather at press time: {ed.weather}</span>}
          </div>
        </div>
        <div className="tabs" role="tablist" style={{ fontFamily: 'var(--font-ui)' }}>
          <button role="tab" aria-selected={tab === 'paper'} onClick={() => setTab('paper')}>Today's edition</button>
          <button role="tab" aria-selected={tab === 'search'} onClick={() => setTab('search')}>Search the archive</button>
        </div>
        {error && <div className="error">{error}</div>}
        {tab === 'paper' && (
          <>
            {!index.length && <div className="empty">The first edition goes to press at midnight on the first day. Let the town run for a while.</div>}
            {ed && (
              <>
                <article className="lead">
                  <div className="cat" style={{ fontFamily: 'var(--font-ui)', color: 'var(--lamp)', fontSize: 12.5 }}>{ed.lead.category}</div>
                  <h2>{ed.lead.headline}</h2>
                  <p className={/^[A-Za-z]/.test(ed.lead.body) ? 'dropcap' : ''}>{ed.lead.body}</p>
                  <Cite ids={ed.lead.event_ids} />
                </article>
                <div className="columns">
                  {ed.articles.map((a, i) => (
                    <article className="story" key={i}>
                      <div className="cat">{a.category}</div>
                      <h3>{a.headline}</h3>
                      <p>{a.body}</p>
                      <Cite ids={a.event_ids} />
                    </article>
                  ))}
                  {ed.briefs.length > 0 && (
                    <article className="story">
                      <div className="cat">Around town</div>
                      <h3>In brief</h3>
                      {ed.briefs.map((b, i) => (
                        <p key={i} style={{ marginBottom: 8 }}>
                          {b.body} <span className="cite">#{b.event_ids.join(', #')}</span>
                        </p>
                      ))}
                    </article>
                  )}
                  {ed.notes.length > 0 && (
                    <aside className="notes story">
                      <b>The town by numbers</b>
                      <ul style={{ margin: '6px 0 0', paddingLeft: 18 }}>
                        {ed.notes.map((n) => <li key={n}>{n}</li>)}
                      </ul>
                    </aside>
                  )}
                </div>
              </>
            )}
            {index.length > 0 && (
              <section style={{ marginTop: 28, fontFamily: 'var(--font-ui)' }}>
                <h2>Past editions</h2>
                <div className="archive">
                  {index.map((i) => (
                    <button key={i.day} aria-current={i.day === day} onClick={() => go('chronicle', i.day)}>
                      <div className="faint" style={{ fontSize: 12 }}>{i.date}</div>
                      <div style={{ fontFamily: 'var(--font-paper)', fontWeight: 650 }}>{i.headline}</div>
                    </button>
                  ))}
                </div>
              </section>
            )}
          </>
        )}
        {tab === 'search' && (
          <section style={{ fontFamily: 'var(--font-ui)' }}>
            <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', marginBottom: 14 }}>
              <input type="search" placeholder="Search events, e.g. a name or a business" value={q} onChange={(e) => setQ(e.target.value)} style={{ flex: '1 1 260px' }} aria-label="Search events" />
              <select value={kind} onChange={(e) => setKind(e.target.value)} aria-label="Event type">
                {KINDS.map((k) => <option key={k} value={k}>{k ? k.replace(/([a-z])([A-Z])/g, '$1 $2') : 'All kinds'}</option>)}
              </select>
              <select value={minImp} onChange={(e) => setMinImp(Number(e.target.value))} aria-label="Minimum importance">
                <option value={0}>Everything recorded</option>
                <option value={30}>Notable and above</option>
                <option value={45}>Newsworthy only</option>
                <option value={60}>Major events only</option>
              </select>
            </div>
            {events && events.length === 0 && <div className="empty">No recorded events match. Try a broader search.</div>}
            {events && events.length > 0 && (
              <ul className="timeline">
                {events.map((e) => (
                  <li key={e.id} className={e.importance >= 45 ? 'big' : ''}>
                    <div className="faint" style={{ fontSize: 12 }}>
                      Day {e.day + 1}, event #{e.id}, {e.kind.replace(/([a-z])([A-Z])/g, '$1 $2').toLowerCase()}
                    </div>
                    <div>{e.text}</div>
                    {e.actors.length > 0 && <div style={{ fontSize: 12.5 }}>{actorLinks(e.actors)}</div>}
                  </li>
                ))}
              </ul>
            )}
          </section>
        )}
      </div>
    </main>
  );
}

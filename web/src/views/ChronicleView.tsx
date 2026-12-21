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
  notices?: Article[];
  weather_report?: string;
  weekly?: Article | null;
  profile?: Article | null;
  retrospective?: Article | null;
  rumour_mill?: Article[];
}

interface Index {
  day: number;
  date: string;
  headline: string;
  category: string;
}

const KINDS = ['', 'Birth', 'Death', 'Inheritance', 'Graduation', 'HomePurchase', 'Promotion', 'CareerChange', 'AmbitionAchieved', 'AmbitionFailed', 'Reconciled', 'ClubFounded', 'ConstructionStarted', 'ConstructionFinished', 'RumourConfirmed', 'RumourDisproved', 'BusinessOpened', 'BusinessClosed', 'Hired', 'Quit', 'Layoff', 'Fired', 'Romance', 'Breakup', 'MovedIn', 'Friendship', 'Rivalry', 'Argument', 'StoodUp', 'Helped', 'Evicted', 'Relocated', 'Arrival', 'Departure', 'Gathering', 'Weather', 'Milestone', 'Intervention', 'Birthday', 'Retired', 'WagesUnpaid'];

/** Every claim cites recorded events; click a number to see the record behind it. */
function Cite({ ids }: { ids: number[] }) {
  const [open, setOpen] = useState<SimEvent | null>(null);
  const { world } = useWorld();
  if (!ids.length) return <div className="cite">Based on the day's recorded statistics.</div>;
  const show = (id: number) => {
    if (open?.id === id) return setOpen(null);
    get<SimEvent>(`/api/event/${id}`).then(setOpen).catch(() => setOpen(null));
  };
  return (
    <div className="cite">
      Source: recorded event{ids.length > 1 ? 's' : ''}{' '}
      {ids.map((id, i) => (
        <span key={id}>
          {i > 0 && ', '}
          <button className="link" onClick={() => show(id)} aria-expanded={open?.id === id} title="Show the record">
            #{id}
          </button>
        </span>
      ))}
      {open && (
        <div className="record">
          <div>
            Day {open.day + 1}, event #{open.id}: {open.text}
          </div>
          <div style={{ display: 'flex', gap: 10, flexWrap: 'wrap', marginTop: 2 }}>
            {open.actors.slice(0, 5).map((a) => (
              <button key={a} className="link" onClick={() => go('residents', a)}>
                {world?.citizens[a]?.name ?? `#${a}`}
              </button>
            ))}
            {open.building != null && (
              <button className="link" onClick={() => go('world', `b${open.building}`)}>
                Show the place
              </button>
            )}
            <button className="link" onClick={() => go('society', `spread-e${open.id}`)}>
              How the news spread
            </button>
          </div>
        </div>
      )}
    </div>
  );
}

function Story({ a, cat }: { a: Article; cat?: string }) {
  return (
    <article className="story">
      <div className="cat">{cat ?? a.category}</div>
      <h3>{a.headline}</h3>
      {a.body.split('\n\n').map((p, i) => (
        <p key={i}>{p}</p>
      ))}
      <Cite ids={a.event_ids} />
    </article>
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
            {ed && (
              <a href={`/api/chronicle/${ed.day}/html`} download={`sentinel-day-${ed.day + 1}.html`}>
                Save this edition as a web page
              </a>
            )}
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
                    <Story a={a} key={i} />
                  ))}
                  {ed.profile && <Story a={ed.profile} cat="Profile of the week" />}
                  {ed.weekly && <Story a={ed.weekly} cat="The week in business" />}
                  {ed.rumour_mill && ed.rumour_mill.length > 0 && (
                    <article className="story">
                      <div className="cat">The rumour mill</div>
                      <h3>Gossip, checked</h3>
                      {ed.rumour_mill.map((r, i) => (
                        <div key={i} style={{ marginBottom: 8 }}>
                          <p style={{ marginBottom: 2 }}>
                            <b>{r.headline}.</b> {r.body}
                          </p>
                          <Cite ids={r.event_ids} />
                        </div>
                      ))}
                    </article>
                  )}
                  {ed.notices && ed.notices.length > 0 && (
                    <article className="story notices">
                      <div className="cat">Notices</div>
                      <h3>Births, deaths and comings and goings</h3>
                      {ed.notices.map((n, i) => (
                        <div key={i} style={{ marginBottom: 8 }}>
                          <p style={{ marginBottom: 2 }}>
                            <b>{n.headline}.</b> {n.body}
                          </p>
                          <Cite ids={n.event_ids} />
                        </div>
                      ))}
                    </article>
                  )}
                  {ed.retrospective && <Story a={ed.retrospective} cat="A year ago today" />}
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
                  {ed.weather_report && (
                    <aside className="notes story">
                      <b>Weather</b>
                      <p style={{ margin: '6px 0 0' }}>{ed.weather_report}</p>
                    </aside>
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

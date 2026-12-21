import { useEffect, useState } from 'react';
import { get, money, post, type Look } from '../api';
import { go } from '../route';
import { Meter } from './charts';
import Portrait from './Portrait';

export interface CitizenDetail {
  id: number;
  name: string;
  first: string;
  age: number;
  active: boolean;
  look: Look;
  occupation: string;
  describe: string;
  personality: Record<string, number>;
  needs: { food: number; energy: number; social: number; fun: number };
  mood: number;
  stress: number;
  reputation: number;
  jobSatisfaction: number;
  skill: number;
  vocation: string;
  money: number;
  moneyLabel: string;
  activity: { label: string; target: string | null; targetId: number | null; partner: string | null; since: string };
  insideName: string | null;
  household: { id: number; name: string; members: { id: number; name: string }[]; homeName: string | null; home: number | null; pantry: number; arrears: number; rentLabel: string };
  job: null | { businessName: string; building: number; title: string; wageLabel: string; shift: string; since: number; absences: number; shiftsWorked: number; manager: boolean };
  goals: { label: string; priority: number; progress: number; since: number }[];
  commitments: { withName: string; with: number; place: string; at: string; arrived: boolean }[];
  relations: { id: number; name: string; label: string; familiarity: number; affinity: number; trust: number; romance: number; interactions: number; arguments: number; active: boolean }[];
  relationCount: number;
  memories: { day: number; kind: string; summary: string; valence: number; salience: number; strength: number; participants: { id: number; name: string }[]; place: string | null; event: number | null; recalls: number }[];
  decisions: { time: string; chosen: string; target: string | null; constraints: string[]; candidates: { action: string; target: string | null; score: number; partner: string | null; factors: [string, number][] }[] }[];
  timeline: { id: number; day: number; text: string; importance: number; label: string }[];
  biography: string[];
  topOfMind: string[];
  daysUnemployed: number;
  arrivedDay: number;
}

export const REL_COLOR: Record<string, string> = {
  'Close friend': 'var(--moss)',
  Friend: 'var(--moss)',
  Rival: 'var(--rose)',
  Partner: 'var(--lilac)',
  Family: 'var(--lilac)',
  'Ex-partner': 'var(--faint)',
  Acquaintance: 'var(--lagoon)',
  Stranger: 'var(--faint)',
};

const TRAITS: [string, string, string][] = [
  ['openness', 'Traditional', 'Curious'],
  ['conscientiousness', 'Easygoing', 'Dependable'],
  ['extraversion', 'Reserved', 'Outgoing'],
  ['agreeableness', 'Prickly', 'Warm'],
  ['stability', 'Anxious', 'Calm'],
  ['risk', 'Cautious', 'Daring'],
  ['ambition', 'Content', 'Ambitious'],
  ['sociability', 'Private', 'Sociable'],
];

type Tab = 'now' | 'mind' | 'people' | 'life';

export function useCitizen(id: number | null, refreshMs = 2500) {
  const [data, setData] = useState<CitizenDetail | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    if (id == null) return;
    let alive = true;
    setData(null);
    const load = () =>
      get<CitizenDetail>(`/api/citizen/${id}`)
        .then((d) => alive && (setData(d), setError(null)))
        .catch((e) => alive && setError(e.message));
    load();
    const t = setInterval(load, refreshMs);
    return () => {
      alive = false;
      clearInterval(t);
    };
  }, [id, refreshMs]);
  return { data, error };
}

function needColor(v: number) {
  return v > 60 ? 'var(--moss)' : v > 30 ? 'var(--lamp)' : 'var(--rose)';
}

export default function CitizenInspector({ id, onFollow, onLocate, wide = false }: { id: number; onFollow?: () => void; onLocate?: (building: number) => void; wide?: boolean }) {
  const { data: c, error } = useCitizen(id);
  const [tab, setTab] = useState<Tab>('now');
  if (error) return <div className="error">{error}</div>;
  if (!c) return <div className="empty">Loading resident…</div>;
  const moodWord = c.mood > 0.45 ? 'Content' : c.mood > 0.1 ? 'Getting by' : c.mood > -0.25 ? 'Low' : 'Struggling';
  return (
    <div>
      <div className="who">
        <Portrait look={c.look} mood={c.mood} size={wide ? 92 : 76} />
        <div>
          <div className="name">{c.name}</div>
          <div className="role">
            {c.age}, {c.occupation}
          </div>
          <div className="faint" style={{ fontSize: 12.5 }}>
            {c.describe}
            {!c.active && ', has left town'}
          </div>
        </div>
      </div>
      <div className="doing">
        <span>
          <b>{c.activity.label}</b>
          {c.activity.target ? <span className="muted"> at {c.activity.target}</span> : null}
          {c.activity.partner ? <span className="muted"> with {c.activity.partner}</span> : null}
        </span>
        <span style={{ display: 'flex', gap: 6 }}>
          {onFollow && c.active && (
            <button className="btn" onClick={onFollow} title="Keep the camera on this resident">
              Follow
            </button>
          )}
          {!wide && (
            <button className="btn" onClick={() => go('residents', c.id)}>
              Full profile
            </button>
          )}
        </span>
      </div>
      <div className="tabs" role="tablist">
        {(['now', 'mind', 'people', 'life'] as Tab[]).map((t) => (
          <button key={t} role="tab" aria-selected={tab === t} onClick={() => setTab(t)}>
            {{ now: 'Today', mind: 'Mind', people: 'People', life: 'Life story' }[t]}
          </button>
        ))}
      </div>
      {tab === 'now' && <NowTab c={c} onLocate={onLocate} />}
      {tab === 'mind' && <MindTab c={c} />}
      {tab === 'people' && <PeopleTab c={c} />}
      {tab === 'life' && <LifeTab c={c} />}
      <p className="faint" style={{ fontSize: 12, marginTop: 16 }}>
        Mood: {moodWord}. Everything shown here is read directly from the simulation.
      </p>
    </div>
  );
}

function NowTab({ c, onLocate }: { c: CitizenDetail; onLocate?: (b: number) => void }) {
  return (
    <div>
      <div className="bars">
        {(['food', 'energy', 'social', 'fun'] as const).map((k) => (
          <FragmentRow key={k} label={{ food: 'Fed', energy: 'Rested', social: 'Connected', fun: 'Entertained' }[k]} value={c.needs[k]} color={needColor(c.needs[k])} />
        ))}
        <FragmentRow label="Stress" value={c.stress * 100} color="var(--rose)" />
        <FragmentRow label="Reputation" value={c.reputation * 100} color="var(--lagoon)" />
      </div>
      <h3>Work and money</h3>
      <dl className="facts">
        <dt>Job</dt>
        <dd>
          {c.job ? (
            <>
              {c.job.title} at{' '}
              {onLocate ? (
                <button className="link" onClick={() => onLocate(c.job!.building)}>
                  {c.job.businessName}
                </button>
              ) : (
                c.job.businessName
              )}
            </>
          ) : c.daysUnemployed > 0 ? (
            `Unemployed for ${c.daysUnemployed} day${c.daysUnemployed === 1 ? '' : 's'}`
          ) : (
            c.occupation
          )}
        </dd>
        {c.job && (
          <>
            <dt>Pay and hours</dt>
            <dd>
              {c.job.wageLabel}, shift {c.job.shift}
            </dd>
            <dt>Record</dt>
            <dd>
              {c.job.shiftsWorked} shifts worked, {c.job.absences} recent absences
            </dd>
            <dt>Satisfaction</dt>
            <dd>{Math.round(c.jobSatisfaction * 100)}%</dd>
          </>
        )}
        <dt>Savings</dt>
        <dd className="num">{c.moneyLabel}</dd>
        <dt>Home</dt>
        <dd>
          {c.household.homeName ?? 'No fixed address'}
          {c.household.home != null && <span className="muted">, rent {c.household.rentLabel}</span>}
        </dd>
        <dt>Household</dt>
        <dd>{c.household.members.length ? c.household.members.map((m) => m.name).join(', ') : 'Lives alone'}</dd>
        <dt>Pantry</dt>
        <dd>
          {c.household.pantry} meals{c.household.arrears > 0 && <span className="pill bad" style={{ marginLeft: 8 }}>{money(c.household.arrears)} rent owed</span>}
        </dd>
      </dl>
      <h3>Goals</h3>
      {c.goals.length === 0 ? (
        <p className="muted">No pressing goals right now.</p>
      ) : (
        <ul className="list">
          {c.goals.map((g) => (
            <li key={g.label} style={{ display: 'flex', justifyContent: 'space-between', gap: 8 }}>
              <span>{g.label}</span>
              <span className="faint" style={{ fontSize: 12 }}>
                priority {Math.round(g.priority * 100)}%{g.progress > 0 ? `, ${Math.round(g.progress * 100)}% there` : ''}
              </span>
            </li>
          ))}
        </ul>
      )}
      {c.commitments.length > 0 && (
        <>
          <h3>Plans</h3>
          <ul className="list">
            {c.commitments.map((p, i) => (
              <li key={i}>
                Meeting <button className="link" onClick={() => go('residents', p.with)}>{p.withName}</button> at {p.place}, {p.at}
                {p.arrived && <span className="pill good" style={{ marginLeft: 6 }}>arrived</span>}
              </li>
            ))}
          </ul>
        </>
      )}
      <h3>Personality</h3>
      <div className="bars">
        {TRAITS.map(([k, lo, hi]) => (
          <FragmentRow key={k} label={c.personality[k] >= 0.5 ? hi : lo} value={c.personality[k] * 100} color="var(--lilac)" />
        ))}
      </div>
    </div>
  );
}

function FragmentRow({ label, value, color }: { label: string; value: number; color: string }) {
  return (
    <>
      <span className="muted">{label}</span>
      <Meter value={value} max={100} color={color} />
      <span className="num faint" style={{ textAlign: 'right' }}>
        {Math.round(value)}
      </span>
    </>
  );
}

function MindTab({ c }: { c: CitizenDetail }) {
  return (
    <div>
      <h3 style={{ marginTop: 0 }}>Why they chose what they're doing</h3>
      {c.decisions.length === 0 && <p className="muted">No decisions recorded yet.</p>}
      {c.decisions.slice(0, 4).map((d, i) => (
        <div className="decision" key={i}>
          <div style={{ display: 'flex', justifyContent: 'space-between', gap: 8, marginBottom: 4 }}>
            <b>
              {d.chosen}
              {d.target ? ` at ${d.target}` : ''}
            </b>
            <span className="faint" style={{ fontSize: 12 }}>
              {d.time.split(',')[0]}
            </span>
          </div>
          {d.candidates.map((k, j) => (
            <div className={`cand ${j === 0 ? 'chosen' : ''}`} key={j}>
              <span>
                {k.action}
                {k.target ? <span className="faint"> at {k.target}</span> : null}
                {k.partner ? <span className="faint"> with {k.partner}</span> : null}
              </span>
              <span className="num" style={{ textAlign: 'right' }}>
                {k.score.toFixed(2)}
              </span>
              {(j === 0 || i === 0) && (
                <div className="factors">
                  {k.factors.map(([n, v]) => (
                    <span key={n} className={`factor ${v > 0 ? 'pos' : 'neg'}`}>
                      {n} {v > 0 ? '+' : ''}
                      {v.toFixed(2)}
                    </span>
                  ))}
                </div>
              )}
            </div>
          ))}
          {d.constraints.length > 0 && <div className="faint" style={{ fontSize: 12, marginTop: 4 }}>Constraints: {d.constraints.join('; ')}</div>}
        </div>
      ))}
      <h3>Memories</h3>
      <p className="faint" style={{ fontSize: 12, marginTop: -4 }}>
        Memories fade unless they were emotional or keep being recalled. Brighter dots are stronger.
      </p>
      {c.memories.map((m, i) => (
        <div className="memory" key={i}>
          <span className="dot" style={{ background: m.valence >= 0 ? 'var(--moss)' : 'var(--rose)', opacity: 0.3 + Math.min(1, m.strength * 1.4) * 0.7 }} />
          <div>
            <div>{m.summary}</div>
            <div className="faint" style={{ fontSize: 12 }}>
              Day {m.day + 1}
              {m.place ? `, ${m.place}` : ''}
              {m.recalls > 0 ? `, recalled ${m.recalls}×` : ''}
            </div>
          </div>
        </div>
      ))}
    </div>
  );
}

function PeopleTab({ c }: { c: CitizenDetail }) {
  return (
    <div>
      <p className="faint" style={{ fontSize: 12.5, marginTop: 0 }}>
        Knows {c.relationCount} people. Showing the strongest ties.
      </p>
      <ul className="list">
        {c.relations.map((r) => (
          <li key={r.id} className="rel">
            <button className="link" onClick={() => go('residents', r.id)} style={{ color: 'var(--text)' }}>
              {r.name}
              {!r.active && <span className="faint"> (moved away)</span>}
            </button>
            <span className="pill" style={{ color: REL_COLOR[r.label] }}>
              {r.label}
            </span>
            <div className="meters">
              <span>Knows {Math.round(r.familiarity * 100)}%</span>
              <span>Likes {r.affinity >= 0 ? '+' : ''}{Math.round(r.affinity * 100)}</span>
              <span>Trusts {Math.round(r.trust * 100)}%</span>
              {r.romance > 0.05 && <span>Romance {Math.round(r.romance * 100)}%</span>}
              <span>
                {r.interactions} talks{r.arguments > 0 ? `, ${r.arguments} arguments` : ''}
              </span>
            </div>
          </li>
        ))}
      </ul>
    </div>
  );
}

function Ask({ c }: { c: CitizenDetail }) {
  const [q, setQ] = useState('');
  const [busy, setBusy] = useState(false);
  const [ans, setAns] = useState<{ answer: string; source: string; note?: string; q: string } | null>(null);
  const ask = async (question: string) => {
    if (!question.trim()) return;
    setBusy(true);
    try {
      const r = await post<{ answer: string; source: string; note?: string }>(`/api/citizen/${c.id}/ask`, { question });
      setAns({ ...r, q: question });
    } catch (e) {
      setAns({ answer: (e as Error).message, source: 'error', q: question });
    } finally {
      setBusy(false);
    }
  };
  return (
    <div style={{ marginBottom: 16 }}>
      <h3 style={{ marginTop: 0 }}>Ask {c.first} a question</h3>
      <div style={{ display: 'flex', gap: 6, flexWrap: 'wrap', marginBottom: 6 }}>
        {['How are you?', 'How is work?', 'Who are your friends?', "What's on your mind?", 'What do you want?'].map((s) => (
          <button key={s} className="chip" disabled={busy || !c.active} onClick={() => ask(s)}>{s}</button>
        ))}
      </div>
      <form onSubmit={(e) => { e.preventDefault(); ask(q); }} style={{ display: 'flex', gap: 6 }}>
        <input type="text" value={q} onChange={(e) => setQ(e.target.value)} placeholder="Or type your own question" style={{ flex: 1 }} aria-label={`Question for ${c.first}`} disabled={!c.active} />
        <button className="btn" disabled={busy || !q.trim() || !c.active}>{busy ? 'Asking…' : 'Ask'}</button>
      </form>
      {ans && (
        <div className="decision" style={{ marginTop: 10 }}>
          <div className="faint" style={{ fontSize: 12 }}>You asked: {ans.q}</div>
          <p style={{ fontFamily: 'var(--font-paper)', margin: '6px 0', lineHeight: 1.55 }}>“{ans.answer}”</p>
          <div className="faint" style={{ fontSize: 11.5 }}>
            {ans.source === 'offline' ? 'Written from their recorded state, offline.' : ans.source.startsWith('language model') ? `Phrased by a local ${ans.source}, using only their recorded state.` : ans.source}
          </div>
        </div>
      )}
    </div>
  );
}

function LifeTab({ c }: { c: CitizenDetail }) {
  return (
    <div>
      <Ask c={c} />
      {c.biography.map((p, i) => (
        <p key={i} style={{ fontFamily: 'var(--font-paper)', lineHeight: 1.6, margin: '0 0 10px' }}>
          {p}
        </p>
      ))}
      <h3>Timeline</h3>
      {c.timeline.length === 0 ? (
        <p className="muted">Nothing notable has happened to them yet.</p>
      ) : (
        <ul className="timeline">
          {c.timeline.map((e) => (
            <li key={e.id} className={e.importance >= 45 ? 'big' : ''}>
              <div className="faint" style={{ fontSize: 12 }}>
                Day {e.day + 1}, {e.label}
              </div>
              {e.text}
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}

import { useEffect, useMemo, useState } from 'react';
import { get, money, type Look } from '../api';
import CitizenInspector from '../components/CitizenInspector';
import Portrait from '../components/Portrait';
import { go } from '../route';

interface Row {
  id: number;
  name: string;
  age: number;
  active: boolean;
  occupation: string;
  activity: string;
  mood: number;
  stress: number;
  money: number;
  friends: number;
  look: Look;
  describe: string;
}

type Sort = 'name' | 'age' | 'money' | 'friends' | 'mood';

export default function ResidentsView({ arg }: { arg?: string }) {
  const [rows, setRows] = useState<Row[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [q, setQ] = useState('');
  const [sort, setSort] = useState<Sort>('name');
  const [showGone, setShowGone] = useState(false);
  const selected = arg != null ? Number(arg) : null;

  useEffect(() => {
    let alive = true;
    const load = () =>
      get<Row[]>('/api/citizens')
        .then((r) => alive && (setRows(r), setError(null)))
        .catch((e) => alive && setError(e.message));
    load();
    const t = setInterval(load, 5000);
    return () => {
      alive = false;
      clearInterval(t);
    };
  }, []);

  const list = useMemo(() => {
    if (!rows) return [];
    const needle = q.trim().toLowerCase();
    const filtered = rows.filter((r) => (showGone || r.active) && (!needle || r.name.toLowerCase().includes(needle) || r.occupation.toLowerCase().includes(needle) || r.activity.toLowerCase().includes(needle)));
    const key: Record<Sort, (r: Row) => number | string> = { name: (r) => r.name, age: (r) => -r.age, money: (r) => -r.money, friends: (r) => -r.friends, mood: (r) => -r.mood };
    return filtered.sort((a, b) => {
      const x = key[sort](a);
      const y = key[sort](b);
      return x < y ? -1 : x > y ? 1 : 0;
    });
  }, [rows, q, sort, showGone]);

  useEffect(() => {
    if (selected == null && list.length) go('residents', list[0].id);
  }, [selected, list]);

  return (
    <main className="page">
      <h1>Residents</h1>
      <p className="lede">Everyone who lives in town. Pick someone to see what they're doing, why, and who matters to them.</p>
      {error && <div className="error">{error}</div>}
      <div className="split">
        <section className="directory surface" aria-label="Resident directory">
          <input type="search" placeholder="Search by name, job or activity" value={q} onChange={(e) => setQ(e.target.value)} aria-label="Search residents" />
          <div style={{ display: 'flex', gap: 8, marginTop: 8, alignItems: 'center', flexWrap: 'wrap' }}>
            <select value={sort} onChange={(e) => setSort(e.target.value as Sort)} aria-label="Sort residents">
              <option value="name">Sort by name</option>
              <option value="age">Oldest first</option>
              <option value="money">Wealthiest first</option>
              <option value="friends">Most friends first</option>
              <option value="mood">Happiest first</option>
            </select>
            <label className="muted" style={{ fontSize: 12.5 }}>
              <input type="checkbox" checked={showGone} onChange={(e) => setShowGone(e.target.checked)} /> Include people who left
            </label>
          </div>
          <div className="faint" style={{ fontSize: 12, marginTop: 6 }}>{list.length} shown</div>
          <ul>
            {list.map((r) => (
              <li key={r.id}>
                <button aria-current={selected === r.id} onClick={() => go('residents', r.id)}>
                  <Portrait look={r.look} mood={r.mood} size={38} />
                  <span style={{ minWidth: 0 }}>
                    <span style={{ display: 'block', fontWeight: 600 }}>
                      {r.name}
                      {!r.active && <span className="faint"> (left)</span>}
                    </span>
                    <span className="small">
                      {r.activity}, {money(r.money)}
                    </span>
                  </span>
                </button>
              </li>
            ))}
            {rows && list.length === 0 && <li className="empty">No one matches “{q}”.</li>}
          </ul>
        </section>
        <section className="surface" aria-label="Resident profile" style={{ minHeight: 400 }}>
          {selected != null ? (
            <>
              <div style={{ display: 'flex', justifyContent: 'flex-end', marginBottom: 6 }}>
                <button className="btn" onClick={() => go('world', `c${selected}`)}>
                  Show in town
                </button>
              </div>
              <CitizenInspector id={selected} wide />
            </>
          ) : (
            <div className="empty">Choose a resident from the list.</div>
          )}
        </section>
      </div>
    </main>
  );
}

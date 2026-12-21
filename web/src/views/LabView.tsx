import { useCallback, useEffect, useState } from 'react';
import { get, money, post, type Mode } from '../api';
import { LineChart } from '../components/charts';
import { useFrame } from '../live';
import { go } from '../route';
import { reloadWorld, useWorld } from '../worldData';

interface ConfigKey {
  key: string;
  label: string;
  min: number;
  max: number;
}
interface Summary {
  town: string;
  world: string;
  mode: Mode;
  config: Record<string, number | string | null>;
  configKeys: ConfigKey[];
  interventions: { tick: number; mode: string; description: string }[];
  recovery: string[];
}
interface Snapshot {
  id: number;
  day: number;
  kind: string;
  label: string;
  created: string;
  bytes: number;
}
interface WorldRow {
  name: string;
  town: string | null;
  parent: string | null;
  forkDay: string | null;
  bytes: number;
  active: boolean;
}

const MODES: { id: Mode; title: string; text: string }[] = [
  { id: 'Observer', title: 'Observer', text: 'Watch only. Nothing you do changes the town.' },
  { id: 'Experiment', title: 'Experiment', text: 'Adjust conditions such as rent, wages, supply or weather, and see how residents respond.' },
  { id: 'God', title: 'God Mode', text: 'Everything in Experiment, plus direct interventions: new residents, buildings, money, festivals and closures.' },
];

const money_keys = new Set(['unemployment_benefit', 'pension']);

function configValue(s: Summary, key: string): number {
  const v = s.config[key];
  if (typeof v !== 'number') return 0;
  return money_keys.has(key) ? v / 100 : v;
}

export default function LabView() {
  const frame = useFrame();
  const { world } = useWorld();
  const [s, setS] = useState<Summary | null>(null);
  const [msg, setMsg] = useState<{ ok: boolean; text: string } | null>(null);
  const [snaps, setSnaps] = useState<Snapshot[]>([]);
  const [worlds, setWorlds] = useState<WorldRow[]>([]);
  const [metrics, setMetrics] = useState<any>(null);
  const [busy, setBusy] = useState(false);

  const refresh = useCallback(() => {
    get<Summary>('/api/summary').then(setS).catch((e) => setMsg({ ok: false, text: e.message }));
    get<Snapshot[]>('/api/snapshots').then(setSnaps).catch(() => {});
    get<WorldRow[]>('/api/worlds').then(setWorlds).catch(() => {});
    get('/api/metrics').then(setMetrics).catch(() => {});
  }, []);
  useEffect(() => {
    refresh();
    const t = setInterval(() => get('/api/metrics').then(setMetrics).catch(() => {}), 3000);
    return () => clearInterval(t);
  }, [refresh]);

  const act = async (fn: () => Promise<any>, ok: (r: any) => string) => {
    setBusy(true);
    try {
      const r = await fn();
      setMsg({ ok: true, text: ok(r) });
      refresh();
    } catch (e) {
      setMsg({ ok: false, text: (e as Error).message });
    } finally {
      setBusy(false);
    }
  };
  const intervene = (iv: object) => act(() => post('/api/intervene', iv), (r) => r.description);
  const mode = frame?.mode ?? s?.mode ?? 'Observer';

  return (
    <main className="page">
      <h1>Laboratory</h1>
      <p className="lede">Change the conditions of life in town, run controlled experiments, and manage saved timelines. Every change is logged in the town's history.</p>
      {msg && <div className={msg.ok ? 'notice' : 'error'} role="status">{msg.text}</div>}
      {s?.recovery?.length ? <div className="notice">Recovered after an interrupted save: {s.recovery.join('; ')}</div> : null}

      <section className="surface" style={{ marginBottom: 16 }}>
        <h2>Mode</h2>
        <div className="grid2" style={{ gridTemplateColumns: 'repeat(auto-fit, minmax(220px, 1fr))' }}>
          {MODES.map((m) => (
            <button
              key={m.id}
              className="surface"
              style={{ textAlign: 'left', cursor: 'pointer', borderColor: mode === m.id ? 'var(--lamp)' : undefined }}
              aria-pressed={mode === m.id}
              onClick={() => act(() => post('/api/mode', { mode: m.id }), () => `${m.title} is on.`)}
            >
              <b style={{ color: mode === m.id ? 'var(--lamp)' : undefined }}>{m.title}</b>
              <div className="muted" style={{ fontSize: 13 }}>{m.text}</div>
            </button>
          ))}
        </div>
        <p className="faint" style={{ fontSize: 12.5, marginBottom: 0 }}>
          SENTIENT is a stylised toy society built for emergent stories. Results here are not predictions about real economies or people.
        </p>
      </section>

      <div className="grid2">
        <section className="surface">
          <h2>Conditions</h2>
          {mode === 'Observer' && <p className="muted">Switch to Experiment or God Mode to change conditions.</p>}
          {s && <Params s={s} disabled={mode === 'Observer' || busy} onApply={(key, value) => intervene({ type: 'set_parameter', key, value })} />}
          <h3>Weather</h3>
          <div className="chips">
            {['Clear', 'Cloudy', 'Rain', 'Storm', 'Snow', 'Fog'].map((w) => (
              <button key={w} className="chip" disabled={mode === 'Observer' || busy} onClick={() => intervene({ type: 'set_weather', weather: w })}>{w}</button>
            ))}
            <button className="chip" disabled={mode === 'Observer' || busy} onClick={() => intervene({ type: 'set_weather', weather: null })}>Natural</button>
          </div>
          <h3>Personality of residents</h3>
          <TraitShift disabled={mode === 'Observer' || busy} onApply={(trait_name, delta) => intervene({ type: 'shift_personality', trait_name, delta })} />
        </section>

        <section className="surface">
          <h2>Interventions</h2>
          {mode !== 'God' ? (
            <p className="muted">Direct interventions need God Mode.{mode === 'Experiment' ? ' You can still invite newcomers below.' : ''}</p>
          ) : null}
          <GodTools world={world} mode={mode} busy={busy} intervene={intervene} />
        </section>
      </div>

      <Experiment busy={busy} />
      <Scenarios
        busy={busy}
        onCreate={(id, name) =>
          act(
            () => post(`/api/scenarios/${id}`, { name }),
            (r) => `Created ${r.worlds.join(' and ')} and opened ${r.opened}.`,
          ).then(reloadWorld)
        }
      />

      <div className="grid2" style={{ marginTop: 16 }}>
        <section className="surface">
          <h2>Saves and timelines</h2>
          <p className="muted" style={{ marginTop: -4 }}>
            The town saves itself every virtual day and on exit. Branching copies a moment into a new timeline and opens it; the original stays exactly as it was.
          </p>
          <SaveRow busy={busy} onSave={(label) => act(() => post('/api/save', { label }), () => 'Saved.')} />
          <div style={{ maxHeight: 260, overflowY: 'auto' }}>
            <table className="data">
              <thead><tr><th>Day</th><th>Kind</th><th>Label</th><th /></tr></thead>
              <tbody>
                {snaps.map((x) => (
                  <tr key={x.id}>
                    <td>{x.day + 1}</td>
                    <td className="muted">{x.kind}</td>
                    <td>{x.label}</td>
                    <td style={{ textAlign: 'right' }}>
                      <button className="btn" disabled={busy} onClick={() => act(() => post('/api/branch', { snapshot: x.id, label: `From day ${x.day + 1}` }), (r) => `Opened new timeline ${r.world}, branched from day ${r.day}.`).then(reloadWorld)}>
                        Branch from here
                      </button>
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <div style={{ display: 'flex', gap: 8, marginTop: 10, flexWrap: 'wrap' }}>
            <button className="btn" disabled={busy} onClick={() => act(() => post('/api/branch', { label: 'Branched from the present' }), (r) => `Opened new timeline ${r.world}.`).then(reloadWorld)}>
              Branch from now
            </button>
            <a className="btn" href="/api/export" download>Export this world</a>
            <ImportButton busy={busy} onDone={(t) => { setMsg({ ok: true, text: t }); refresh(); reloadWorld(); }} onError={(t) => setMsg({ ok: false, text: t })} />
          </div>
        </section>

        <section className="surface">
          <h2>Worlds</h2>
          <table className="data">
            <thead><tr><th>Name</th><th>Town</th><th>Branched from</th><th /></tr></thead>
            <tbody>
              {worlds.map((w) => (
                <tr key={w.name}>
                  <td>{w.name}{w.active && <span className="pill lamp" style={{ marginLeft: 6 }}>open</span>}</td>
                  <td>{w.town ?? ''}</td>
                  <td className="muted">{w.parent ? `${w.parent}, day ${w.forkDay}` : ''}</td>
                  <td style={{ textAlign: 'right', whiteSpace: 'nowrap' }}>
                    {!w.active && (
                      <>
                        <button className="btn" disabled={busy} onClick={() => act(() => post(`/api/worlds/${w.name}/open`), () => `Opened ${w.name}.`).then(reloadWorld)}>Open</button>{' '}
                        <CompareButton a={worlds.find((x) => x.active)?.name ?? ''} b={w.name} />
                      </>
                    )}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
          <NewWorld busy={busy} onCreate={(name, seed, population) => act(() => post('/api/worlds', { name, seed, population }), () => `Created and opened ${name}.`).then(reloadWorld)} />
        </section>
      </div>

      <div className="grid2" style={{ marginTop: 16 }}>
        <section className="surface">
          <h2>Change log</h2>
          {!s?.interventions.length ? <p className="muted">No interventions yet. The town has run on its own.</p> : (
            <ul className="list">
              {s.interventions.map((i, k) => (
                <li key={k}><span className="faint">Day {Math.floor(i.tick / 1440) + 1}, {i.mode}.</span> {i.description}</li>
              ))}
            </ul>
          )}
        </section>
        <section className="surface">
          <h2>System</h2>
          {metrics && (
            <dl className="facts">
              <dt>Simulation</dt><dd>{metrics.measuredTps.toFixed(0)} minutes per second (target {metrics.targetTps}), {metrics.tickMicros.toFixed(0)} µs per minute</dd>
              <dt>Residents</dt><dd>{metrics.population}</dd>
              {metrics.memoryMB != null && (<><dt>Memory</dt><dd>{metrics.memoryMB} MB used by the simulation server</dd></>)}
              <dt>Database</dt><dd>{(metrics.db.bytes / 1e6).toFixed(1)} MB, {metrics.db.events.toLocaleString()} events, {metrics.db.snapshots} saves</dd>
              <dt>Last save</dt><dd>{metrics.lastSaveMs.toFixed(0)} ms</dd>
              <dt>Last load</dt><dd>{metrics.lastLoadMs.toFixed(0)} ms</dd>
              <dt>Language models</dt>
              <dd>
                {metrics.llm.enabled ? `On (${metrics.llm.model || 'no model set'}), ${metrics.llm.callsToday} of ${metrics.llm.dailyLimit} calls today` : 'Off'}.{' '}
                {metrics.llm.tokensUsed ?? 0} tokens used in total. The town never needs a model; it is optional for “Ask a resident” and is set in data\llm.json.
              </dd>
              <dt>Uptime</dt><dd>{Math.floor(metrics.uptimeSec / 60)} min</dd>
            </dl>
          )}
          <p className="faint" style={{ fontSize: 12.5 }}>
            Shortcuts in the town view: Space pauses, 1 to 6 set speed, V starts spectator mode, H hides the interface, F follows the selected resident, P shows frame rate, arrow keys pan.
          </p>
        </section>
      </div>
    </main>
  );
}

function Params({ s, disabled, onApply }: { s: Summary; disabled: boolean; onApply: (k: string, v: number) => void }) {
  const [vals, setVals] = useState<Record<string, number>>({});
  useEffect(() => {
    setVals(Object.fromEntries(s.configKeys.map((k) => [k.key, configValue(s, k.key)])));
  }, [s]);
  return (
    <div>
      {s.configKeys.map((k) => {
        const cur = configValue(s, k.key);
        const v = vals[k.key] ?? cur;
        const step = k.max - k.min > 50 ? 1 : 0.05;
        return (
          <div className="field" key={k.key}>
            <label htmlFor={`p-${k.key}`}>
              {k.label}: <b className="num">{money_keys.has(k.key) ? `$${v.toFixed(0)}` : v.toFixed(step < 1 ? 2 : 0)}</b>
              {v !== cur && <span className="faint"> (now {cur.toFixed(step < 1 ? 2 : 0)})</span>}
            </label>
            <div style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
              <input id={`p-${k.key}`} type="range" min={k.min} max={k.max} step={step} value={v} disabled={disabled} onChange={(e) => setVals({ ...vals, [k.key]: Number(e.target.value) })} />
              <button className="btn" disabled={disabled || v === cur} onClick={() => onApply(k.key, v)}>Apply</button>
            </div>
          </div>
        );
      })}
    </div>
  );
}

function TraitShift({ disabled, onApply }: { disabled: boolean; onApply: (t: string, d: number) => void }) {
  const [t, setT] = useState('extraversion');
  const [d, setD] = useState(0.15);
  return (
    <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}>
      <select value={t} onChange={(e) => setT(e.target.value)} aria-label="Trait">
        {['openness', 'conscientiousness', 'extraversion', 'agreeableness', 'stability', 'risk', 'ambition', 'sociability'].map((x) => <option key={x}>{x}</option>)}
      </select>
      <select value={d} onChange={(e) => setD(Number(e.target.value))} aria-label="Shift">
        {[-0.3, -0.15, 0.15, 0.3].map((x) => <option key={x} value={x}>{x > 0 ? `raise by ${x}` : `lower by ${-x}`}</option>)}
      </select>
      <button className="btn" disabled={disabled} onClick={() => onApply(t, d)}>Shift everyone</button>
    </div>
  );
}

function GodTools({ world, mode, busy, intervene }: { world: ReturnType<typeof useWorld>['world']; mode: Mode; busy: boolean; intervene: (iv: object) => void }) {
  const [shock, setShock] = useState(0.2);
  const god = mode === 'God';
  const [count, setCount] = useState(3);
  const [who, setWho] = useState(0);
  const [amount, setAmount] = useState(500);
  const [bkind, setBkind] = useState('House');
  const [venue, setVenue] = useState<number | ''>('');
  const [block, setBlock] = useState<number | ''>('');
  const [biz, setBiz] = useState<number | ''>('');
  const residents = world?.citizens.filter((c) => c.active) ?? [];
  const venues = world?.buildings.filter((b) => ['Park', 'Cafe', 'Bar'].includes(b.kind)) ?? [];
  const shops = world?.buildings.filter((b) => b.business != null && b.kind !== 'Park' && b.kind !== 'TownHall' && b.open !== false) ?? [];
  return (
    <div>
      <div className="field">
        <label>Invite newcomers (needs a vacant home)</label>
        <div style={{ display: 'flex', gap: 8 }}>
          <input type="number" min={1} max={50} value={count} onChange={(e) => setCount(Number(e.target.value))} style={{ width: 80 }} aria-label="Number of newcomers" />
          <button className="btn" disabled={busy || mode === 'Observer'} onClick={() => intervene({ type: 'add_residents', count })}>Invite</button>
        </div>
      </div>
      <div className="field">
        <label>Give money to a resident</label>
        <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
          <select value={who} onChange={(e) => setWho(Number(e.target.value))} aria-label="Resident">
            {residents.map((c) => <option key={c.id} value={c.id}>{c.name}</option>)}
          </select>
          <input type="number" min={1} value={amount} onChange={(e) => setAmount(Number(e.target.value))} style={{ width: 100 }} aria-label="Amount in dollars" />
          <button className="btn" disabled={!god || busy} onClick={() => intervene({ type: 'grant_money', citizen: who, amount: Math.round(amount * 100) })}>Give</button>
        </div>
      </div>
      <div className="field">
        <label>Pay every household a one-off sum</label>
        <div style={{ display: 'flex', gap: 8 }}>
          <button className="btn" disabled={!god || busy} onClick={() => intervene({ type: 'stimulus', per_household: 20000 })}>Give each {money(20000)}</button>
        </div>
      </div>
      <div className="field">
        <label>Build on a free lot</label>
        <div style={{ display: 'flex', gap: 8 }}>
          <select value={bkind} onChange={(e) => setBkind(e.target.value)} aria-label="Building type">
            <option value="House">House</option>
            <option value="Apartment">Apartment block</option>
            <option value="Vacant">Empty shopfront</option>
          </select>
          <button className="btn" disabled={!god || busy} onClick={() => intervene({ type: 'add_building', kind: bkind })}>Build</button>
        </div>
      </div>
      <div className="field">
        <label>Announce a festival</label>
        <div style={{ display: 'flex', gap: 8 }}>
          <select value={venue} onChange={(e) => setVenue(Number(e.target.value))} aria-label="Festival venue">
            <option value="">Choose a place</option>
            {venues.map((b) => <option key={b.id} value={b.id}>{b.name}</option>)}
          </select>
          <button className="btn" disabled={!god || busy || venue === ''} onClick={() => intervene({ type: 'festival', building: venue })}>Announce</button>
        </div>
      </div>
      <div className="field">
        <label>Block or reopen an entrance</label>
        <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
          <select value={block} onChange={(e) => setBlock(Number(e.target.value))} aria-label="Building to block">
            <option value="">Choose a building</option>
            {world?.buildings.filter((b) => b.kind !== 'Park').map((b) => <option key={b.id} value={b.id}>{b.name}{b.blocked ? ' (blocked)' : ''}</option>)}
          </select>
          <button className="btn" disabled={!god || busy || block === ''} onClick={() => intervene({ type: 'set_blocked', building: block, blocked: !world?.buildings[block as number]?.blocked })}>
            {block !== '' && world?.buildings[block]?.blocked ? 'Reopen' : 'Block'}
          </button>
        </div>
      </div>
      <div className="field">
        <label>Close a business</label>
        <div style={{ display: 'flex', gap: 8 }}>
          <select value={biz} onChange={(e) => setBiz(Number(e.target.value))} aria-label="Business to close">
            <option value="">Choose a business</option>
            {shops.map((b) => <option key={b.id} value={b.business!}>{b.name}</option>)}
          </select>
          <button className="btn danger" disabled={!god || busy || biz === ''} onClick={() => intervene({ type: 'shut_down_business', business: biz })}>Close it</button>
        </div>
      </div>
      <div className="field">
        <label htmlFor="shock">Employment shock: close the largest employers</label>
        <div style={{ display: 'flex', gap: 8, alignItems: 'center' }}>
          <input id="shock" type="range" min={0.05} max={0.5} step={0.05} value={shock} onChange={(e) => setShock(Number(e.target.value))} />
          <span className="num" style={{ width: 40 }}>{Math.round(shock * 100)}%</span>
          <button className="btn danger" disabled={!god || busy} onClick={() => intervene({ type: 'employment_shock', share: shock })}>Apply shock</button>
        </div>
      </div>
    </div>
  );
}

interface ScenarioInfo {
  id: string;
  title: string;
  seed: number;
  population: number;
  summary: string;
  watch_for: string;
}

function Scenarios({ busy, onCreate }: { busy: boolean; onCreate: (id: string, name: string) => void }) {
  const [list, setList] = useState<ScenarioInfo[]>([]);
  useEffect(() => {
    get<ScenarioInfo[]>('/api/scenarios').then(setList).catch(() => {});
  }, []);
  return (
    <section className="surface" style={{ marginTop: 16 }}>
      <h2>Scenario library</h2>
      <p className="muted" style={{ marginTop: -4 }}>
        Each scenario sets up starting conditions with a fixed seed, so it is reproducible; what happens next is up to the residents. Creating one opens it as a new world and leaves your current town untouched.
      </p>
      <div className="grid2" style={{ gridTemplateColumns: 'repeat(auto-fit, minmax(260px, 1fr))' }}>
        {list.map((sc) => (
          <div key={sc.id} className="decision" style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
            <b>{sc.title}</b>
            <div style={{ fontSize: 13 }}>{sc.summary}</div>
            <div className="faint" style={{ fontSize: 12.5 }}>Watch for: {sc.watch_for}</div>
            <div className="faint" style={{ fontSize: 12 }}>
              {sc.population} residents, seed {sc.seed}
              {sc.id === 'generational' ? '. Takes a little while to prepare: four years are simulated first.' : ''}
              {sc.id === 'butterfly' ? '. Creates two worlds to compare.' : ''}
            </div>
            <div style={{ marginTop: 'auto' }}>
              <button className="btn" disabled={busy} onClick={() => onCreate(sc.id, sc.id)}>
                Create and open
              </button>
            </div>
          </div>
        ))}
      </div>
    </section>
  );
}

function Experiment({ busy }: { busy: boolean }) {
  const [key, setKey] = useState('rent_multiplier');
  const [value, setValue] = useState(1.8);
  const [days, setDays] = useState(14);
  const [running, setRunning] = useState(false);
  const [res, setRes] = useState<any>(null);
  const [err, setErr] = useState<string | null>(null);
  const run = async () => {
    setRunning(true);
    setErr(null);
    try {
      setRes(await post('/api/experiment', { intervention: { type: 'set_parameter', key, value }, days }));
    } catch (e) {
      setErr((e as Error).message);
    } finally {
      setRunning(false);
    }
  };
  const series = (field: string, color: string, name: string) => [
    { name: `${name}, unchanged`, color: 'var(--faint)', values: res.control.map((x: any) => x?.[field] ?? null) },
    { name: `${name}, with change`, color, values: res.treated.map((x: any) => x?.[field] ?? null) },
  ];
  return (
    <section className="surface" style={{ marginTop: 16 }}>
      <h2>Controlled experiment</h2>
      <p className="muted" style={{ marginTop: -4 }}>
        Runs two identical copies of the town from this moment, one with your change, side by side in the background. The live town is not affected.
      </p>
      <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap', alignItems: 'center' }}>
        <select value={key} onChange={(e) => setKey(e.target.value)} aria-label="Parameter">
          <option value="rent_multiplier">Rent (×)</option>
          <option value="wage_multiplier">Wages (×)</option>
          <option value="income_tax">Income tax</option>
          <option value="food_supply">Food supply</option>
          <option value="external_demand">Outside demand</option>
          <option value="unemployment_benefit">Unemployment benefit ($/day)</option>
          <option value="newcomer_sociability">Newcomer sociability</option>
        </select>
        <input type="number" step={0.05} value={value} onChange={(e) => setValue(Number(e.target.value))} style={{ width: 90 }} aria-label="New value" />
        <label className="muted">for <input type="number" min={1} max={60} value={days} onChange={(e) => setDays(Number(e.target.value))} style={{ width: 64 }} aria-label="Days" /> days</label>
        <button className="btn primary" disabled={running || busy} onClick={run}>{running ? 'Running…' : 'Run experiment'}</button>
      </div>
      {err && <div className="error">{err}</div>}
      {res && (
        <>
          <p><b>{res.intervention}</b> <span className="faint">({res.days} days simulated twice in {(res.elapsedMs / 1000).toFixed(1)} s)</span></p>
          <div className="grid2">
            <div><h3>Average savings</h3><LineChart format={(v) => money(v)} series={series('avg_wealth', 'var(--lamp)', 'Savings')} /></div>
            <div><h3>People employed</h3><LineChart series={series('employed', 'var(--moss)', 'Employed')} /></div>
            <div><h3>Average stress</h3><LineChart format={(v) => v.toFixed(2)} series={series('avg_stress', 'var(--rose)', 'Stress')} /></div>
            <div><h3>Population</h3><LineChart series={series('population', 'var(--lagoon)', 'Residents')} minZero={false} /></div>
          </div>
          <div className="grid2">
            <div>
              <h3>What happened without the change</h3>
              <ul className="list">{res.controlEvents.map((e: any) => <li key={e.id}>{e.text}</li>)}</ul>
            </div>
            <div>
              <h3>What happened with it</h3>
              <ul className="list">{res.treatedEvents.map((e: any) => <li key={e.id}>{e.text}</li>)}</ul>
            </div>
          </div>
          <p className="faint" style={{ fontSize: 12.5 }}>{res.disclaimer}</p>
        </>
      )}
    </section>
  );
}

function SaveRow({ busy, onSave }: { busy: boolean; onSave: (l: string) => void }) {
  const [label, setLabel] = useState('');
  return (
    <div style={{ display: 'flex', gap: 8, marginBottom: 10 }}>
      <input type="text" placeholder="Name this save (optional)" value={label} onChange={(e) => setLabel(e.target.value)} style={{ flex: 1 }} aria-label="Save label" />
      <button className="btn primary" disabled={busy} onClick={() => { onSave(label); setLabel(''); }}>Save now</button>
    </div>
  );
}

function NewWorld({ busy, onCreate }: { busy: boolean; onCreate: (n: string, seed: string, p: number) => void }) {
  const [name, setName] = useState('');
  const [seed, setSeed] = useState('');
  const [pop, setPop] = useState(50);
  return (
    <div style={{ marginTop: 14 }}>
      <h3>Start a new town</h3>
      <div style={{ display: 'flex', gap: 8, flexWrap: 'wrap' }}>
        <input type="text" placeholder="name, e.g. riverside" value={name} onChange={(e) => setName(e.target.value)} aria-label="World name" />
        <input type="text" placeholder="seed (blank for random)" value={seed} onChange={(e) => setSeed(e.target.value)} style={{ width: 170 }} aria-label="Seed" />
        <select value={pop} onChange={(e) => setPop(Number(e.target.value))} aria-label="Population">
          {[25, 50, 100, 250, 500].map((p) => <option key={p} value={p}>{p} residents</option>)}
        </select>
        <button className="btn" disabled={busy || !name.trim()} onClick={() => onCreate(name.trim(), seed.trim(), pop)}>Create and open</button>
      </div>
    </div>
  );
}

function ImportButton({ busy, onDone, onError }: { busy: boolean; onDone: (t: string) => void; onError: (t: string) => void }) {
  return (
    <label className="btn" style={{ cursor: busy ? 'not-allowed' : 'pointer' }}>
      Import a world
      <input
        type="file"
        accept=".sentient,application/octet-stream"
        hidden
        disabled={busy}
        onChange={async (e) => {
          const f = e.target.files?.[0];
          if (!f) return;
          const name = f.name.replace(/\.sentient$/, '').replace(/[^A-Za-z0-9_-]/g, '-').slice(0, 40);
          try {
            const res = await fetch(`/api/import?name=${encodeURIComponent(name)}`, { method: 'POST', body: await f.arrayBuffer() });
            const body = await res.json();
            if (!res.ok) throw new Error(body.error);
            onDone(`Imported and opened ${body.world}.`);
          } catch (x) {
            onError((x as Error).message);
          }
        }}
      />
    </label>
  );
}

function CompareButton({ a, b }: { a: string; b: string }) {
  const [res, setRes] = useState<any>(null);
  const [open, setOpen] = useState(false);
  if (!open) return <button className="btn" onClick={async () => { setOpen(true); setRes(await get(`/api/compare?a=${a}&b=${b}`)); }}>Compare</button>;
  if (!res) return <span className="faint">Loading…</span>;
  const pick = (k: string, which: any) => which.stats.map((s: any) => s[k]);
  return (
    <div style={{ position: 'fixed', inset: '10% 10%', zIndex: 50, overflowY: 'auto' }} className="surface">
      <button className="close" onClick={() => setOpen(false)} aria-label="Close comparison">✕</button>
      <h2>{res.a.name} compared with {res.b.name}</h2>
      <p className="muted">Day-by-day figures from each timeline's own history. Branches share their past up to the branch point.</p>
      <div className="grid2">
        <div><h3>Population</h3><LineChart minZero={false} series={[{ name: res.a.name, color: 'var(--lamp)', values: pick('population', res.a) }, { name: res.b.name, color: 'var(--lagoon)', values: pick('population', res.b) }]} /></div>
        <div><h3>Average savings</h3><LineChart format={(v) => money(v)} series={[{ name: res.a.name, color: 'var(--lamp)', values: pick('avg_wealth', res.a) }, { name: res.b.name, color: 'var(--lagoon)', values: pick('avg_wealth', res.b) }]} /></div>
        <div><h3>Employed</h3><LineChart series={[{ name: res.a.name, color: 'var(--lamp)', values: pick('employed', res.a) }, { name: res.b.name, color: 'var(--lagoon)', values: pick('employed', res.b) }]} /></div>
        <div><h3>Friendships</h3><LineChart series={[{ name: res.a.name, color: 'var(--lamp)', values: pick('friendships', res.a) }, { name: res.b.name, color: 'var(--lagoon)', values: pick('friendships', res.b) }]} /></div>
      </div>
      <button className="btn" onClick={() => go('economy')}>Open economy</button>
    </div>
  );
}

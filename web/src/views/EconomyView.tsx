import { useEffect, useState } from 'react';
import { get, money } from '../api';
import { Histogram, LineChart } from '../components/charts';
import { go } from '../route';

interface Stats {
  day: number;
  population: number;
  employed: number;
  unemployed: number;
  retired: number;
  businesses_open: number;
  avg_wealth: number;
  median_wealth: number;
  gini: number;
  avg_wage: number;
  avg_rent: number;
  avg_mood: number;
  avg_stress: number;
  treasury: number;
  gdp: number;
  meal_price: number;
  grocery_price: number;
  vacancies: number;
  arrears_households: number;
}

interface Biz {
  id: number;
  name: string;
  kind: string;
  building: number;
  status: string;
  owner: { id: number; name: string } | null;
  founded: number;
  closed: number | null;
  cash: number;
  price: number;
  wage: number;
  staff: unknown[];
  targetStaff: number;
  openings: number;
  quality: number;
  distress: number;
  profit7: number;
  explain?: string[];
  public: boolean;
}

interface Economy {
  treasury: number;
  climate: number;
  businesses: Biz[];
  wages: number[];
  wealth: number[];
  housing: { id: number; name: string; rent: number; units: number; occupied: number }[];
  history: Stats[];
  stats: Stats[];
}

export default function EconomyView() {
  const [e, setE] = useState<Economy | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [showClosed, setShowClosed] = useState(false);
  useEffect(() => {
    let alive = true;
    const load = () => get<Economy>('/api/economy').then((d) => alive && (setE(d), setError(null))).catch((x) => alive && setError(x.message));
    load();
    const t = setInterval(load, 8000);
    return () => {
      alive = false;
      clearInterval(t);
    };
  }, []);
  if (error) return <main className="page"><div className="error">{error}</div></main>;
  if (!e) return <main className="page"><div className="loading">Gathering the books…</div></main>;
  const hist = e.history.length ? e.history : e.stats;
  const last = hist[hist.length - 1];
  const labels = hist.map((s) => `Day ${s.day + 1}`);
  const working = last ? last.employed + last.unemployed : 0;
  const biz = e.businesses.filter((b) => !b.public && (showClosed || b.status === 'Open')).sort((a, b) => (a.status === b.status ? b.profit7 - a.profit7 : a.status === 'Open' ? -1 : 1));
  const closed = e.businesses.filter((b) => b.status !== 'Open').length;
  return (
    <main className="page">
      <h1>Economy</h1>
      <p className="lede">
        Every dollar moves between residents, businesses, the town treasury and the outside world, so money is never created or lost by accident. Figures update as the simulation runs.
      </p>
      {last ? (
        <div className="kpis">
          <div className="kpi"><div className="v">{working ? Math.round((last.employed / working) * 100) : 0}%</div><div className="l">of adults looking for work are employed</div></div>
          <div className="kpi"><div className="v">{money(last.avg_wage)}/hr</div><div className="l">average wage</div></div>
          <div className="kpi"><div className="v">{money(last.median_wealth)}</div><div className="l">median savings</div></div>
          <div className="kpi"><div className="v">{money(last.avg_rent)}</div><div className="l">average rent per day</div></div>
          <div className="kpi"><div className="v">{last.businesses_open}</div><div className="l">businesses open, {closed} closed so far</div></div>
          <div className="kpi"><div className="v">{money(e.treasury)}</div><div className="l">in the town treasury</div></div>
        </div>
      ) : (
        <div className="notice">The first daily figures appear after one virtual day.</div>
      )}
      <div className="grid2">
        <section className="surface">
          <h2>Jobs</h2>
          <LineChart labels={labels} series={[
            { name: 'Employed', color: 'var(--moss)', values: hist.map((s) => s.employed) },
            { name: 'Unemployed', color: 'var(--rose)', values: hist.map((s) => s.unemployed) },
            { name: 'Retired', color: 'var(--lilac)', values: hist.map((s) => s.retired) },
          ]} />
        </section>
        <section className="surface">
          <h2>Savings</h2>
          <LineChart labels={labels} format={(v) => money(v)} series={[
            { name: 'Average', color: 'var(--lamp)', values: hist.map((s) => s.avg_wealth) },
            { name: 'Median', color: 'var(--lagoon)', values: hist.map((s) => s.median_wealth) },
          ]} />
        </section>
        <section className="surface">
          <h2>Town output per day</h2>
          <LineChart labels={labels} format={(v) => money(v)} series={[{ name: 'Business revenue', color: 'var(--moss)', values: hist.map((s) => s.gdp) }]} />
        </section>
        <section className="surface">
          <h2>Prices</h2>
          <LineChart labels={labels} format={(v) => money(v)} series={[
            { name: 'Meal out', color: 'var(--lamp)', values: hist.map((s) => s.meal_price) },
            { name: 'Groceries per meal', color: 'var(--moss)', values: hist.map((s) => s.grocery_price) },
            { name: 'Rent per day', color: 'var(--rose)', values: hist.map((s) => s.avg_rent) },
          ]} />
        </section>
        <section className="surface">
          <h2>Wages</h2>
          <p className="faint" style={{ marginTop: -4 }}>Hourly pay across everyone with a job.</p>
          <Histogram values={e.wages.map((w) => w / 100)} format={(v) => `$${v.toFixed(0)}`} color="var(--lagoon)" />
        </section>
        <section className="surface">
          <h2>Wealth</h2>
          <p className="faint" style={{ marginTop: -4 }}>
            Savings across residents{last ? `. Inequality (Gini) ${last.gini.toFixed(2)}` : ''}.
          </p>
          <Histogram values={e.wealth.map((w) => w / 100)} format={(v) => `$${Math.round(v).toLocaleString()}`} color="var(--lamp)" />
        </section>
      </div>
      <section className="surface" style={{ marginTop: 16 }}>
        <div style={{ display: 'flex', justifyContent: 'space-between', alignItems: 'baseline', gap: 10, flexWrap: 'wrap' }}>
          <h2>Businesses</h2>
          <label className="muted" style={{ fontSize: 12.5 }}>
            <input type="checkbox" checked={showClosed} onChange={(x) => setShowClosed(x.target.checked)} /> Show closed businesses
          </label>
        </div>
        <div style={{ overflowX: 'auto' }}>
          <table className="data">
            <thead>
              <tr><th>Name</th><th>Type</th><th>Owner</th><th>Staff</th><th>Wage</th><th>Cash</th><th>Last 7 days</th><th>Status</th></tr>
            </thead>
            <tbody>
              {biz.map((b) => (
                <tr key={b.id} className="click" onClick={() => go('world', `b${b.building}`)} title={b.explain?.join(' ')}>
                  <td>{b.name}</td>
                  <td className="muted">{b.kind}</td>
                  <td>{b.owner ? b.owner.name : <span className="faint">Outside investors</span>}</td>
                  <td>{b.staff.length}/{b.targetStaff}</td>
                  <td>{money(b.wage)}/hr</td>
                  <td>{money(b.cash)}</td>
                  <td style={{ color: b.profit7 >= 0 ? 'var(--moss)' : 'var(--rose)' }}>{b.profit7 >= 0 ? '+' : '-'}{money(Math.abs(b.profit7))}</td>
                  <td>
                    {b.status !== 'Open' ? <span className="pill bad">Closed day {(b.closed ?? 0) + 1}</span> : b.distress > 3 ? <span className="pill bad">Struggling</span> : b.openings > 0 ? <span className="pill lamp">Hiring</span> : <span className="pill good">Steady</span>}
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      </section>
      <section className="surface" style={{ marginTop: 16 }}>
        <h2>Housing</h2>
        <div style={{ overflowX: 'auto' }}>
          <table className="data">
            <thead><tr><th>Address</th><th>Homes</th><th>Occupied</th><th>Rent per day</th></tr></thead>
            <tbody>
              {e.housing.map((h) => (
                <tr key={h.id} className="click" onClick={() => go('world', `b${h.id}`)}>
                  <td>{h.name}</td><td>{h.units}</td><td>{h.occupied}</td><td>{money(h.rent)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
        {last && last.arrears_households > 0 && <div className="notice">{last.arrears_households} household{last.arrears_households === 1 ? ' is' : 's are'} behind on rent.</div>}
      </section>
    </main>
  );
}

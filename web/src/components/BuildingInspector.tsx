import { useEffect, useState } from 'react';
import { get, money } from '../api';
import { go } from '../route';
import { LineChart } from './charts';

interface BuildingDetail {
  id: number;
  kind: string;
  label: string;
  name: string;
  street: string;
  floors: number;
  units: number;
  rent: number;
  households: number;
  blocked: boolean;
  occupants: { id: number; name: string; activity: string }[];
  residents: { id: number; name: string }[];
  events: { id: number; day: number; text: string }[];
  district?: string;
  construction?: { target: string; name: string; started: number; finish: number; reason: string } | null;
  businessDetail: null | {
    name: string;
    kind: string;
    status: string;
    owner: { id: number; name: string } | null;
    founded: number;
    cash: number;
    stock: number;
    price: number;
    wage: number;
    staff: { id: number; name: string; title: string | null }[];
    targetStaff: number;
    openings: number;
    quality: number;
    distress: number;
    profit7: number;
    public: boolean;
    explain?: string[];
    history: { day: number; revenue: number; wages: number; supplies: number; customers: number; visitors: number; units: number }[];
  };
}

export default function BuildingInspector({ id }: { id: number }) {
  const [b, setB] = useState<BuildingDetail | null>(null);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    let alive = true;
    setB(null);
    const load = () =>
      get<BuildingDetail>(`/api/building/${id}`)
        .then((d) => alive && (setB(d), setError(null)))
        .catch((e) => alive && setError(e.message));
    load();
    const t = setInterval(load, 3000);
    return () => {
      alive = false;
      clearInterval(t);
    };
  }, [id]);
  if (error) return <div className="error">{error}</div>;
  if (!b) return <div className="empty">Loading…</div>;
  const biz = b.businessDetail;
  const residential = b.kind === 'House' || b.kind === 'Apartment';
  return (
    <div>
      <div style={{ paddingRight: 30 }}>
        <div className="name" style={{ fontSize: 21, fontWeight: 720, fontStretch: '85%' }}>
          {biz?.name ?? b.name}
        </div>
        <div className="muted">
          {biz ? `${biz.kind} on ${b.street}` : `${b.label}${b.kind === 'Park' ? '' : `, ${b.street}`}`}
          {b.district ? `, ${b.district}` : ''}
          {b.blocked && <span className="pill bad" style={{ marginLeft: 8 }}>entrance blocked</span>}
          {biz && biz.status !== 'Open' && <span className="pill bad" style={{ marginLeft: 8 }}>closed</span>}
        </div>
      </div>
      {residential && (
        <>
          <h3>Homes</h3>
          <dl className="facts">
            <dt>Units</dt>
            <dd>
              {b.households} of {b.units} occupied
            </dd>
            <dt>Rent</dt>
            <dd>{money(b.rent)} per day</dd>
            <dt>Residents</dt>
            <dd>{b.residents.length ? b.residents.map((r, i) => (
              <span key={r.id}>
                {i > 0 && ', '}
                <button className="link" onClick={() => go('residents', r.id)}>{r.name}</button>
              </span>
            )) : 'Empty'}</dd>
          </dl>
        </>
      )}
      {b.construction && (
        <>
          <h3>Under construction</h3>
          <p style={{ margin: 0 }}>
            {b.construction.name}: {b.construction.target.toLowerCase()}. Work began on day {b.construction.started + 1} and should finish around day {b.construction.finish + 1}.
          </p>
          {b.construction.reason && <p className="muted" style={{ marginTop: 4 }}>Why: {b.construction.reason}</p>}
        </>
      )}
      {biz && (
        <>
          <h3>The business</h3>
          {biz.explain && biz.explain.length > 0 && (
            <ul className="explain">
              {biz.explain.map((x) => (
                <li key={x}>{x}</li>
              ))}
            </ul>
          )}
          <dl className="facts">
            {biz.owner && (
              <>
                <dt>Owner</dt>
                <dd>
                  <button className="link" onClick={() => go('residents', biz.owner!.id)}>{biz.owner.name}</button>
                </dd>
              </>
            )}
            {!biz.public && (
              <>
                <dt>Cash</dt>
                <dd className="num">{money(biz.cash)}</dd>
                <dt>Last 7 days</dt>
                <dd className="num" style={{ color: biz.profit7 >= 0 ? 'var(--moss)' : 'var(--rose)' }}>
                  {biz.profit7 >= 0 ? 'Profit ' : 'Loss '}
                  {money(Math.abs(biz.profit7))}
                </dd>
                {biz.price > 0 && (
                  <>
                    <dt>Price</dt>
                    <dd>
                      {money(biz.price)} per item, {biz.stock} in stock
                    </dd>
                  </>
                )}
                <dt>Quality</dt>
                <dd>{Math.round(biz.quality * 100)}%</dd>
              </>
            )}
            <dt>Staff</dt>
            <dd>
              {biz.staff.length} of {biz.targetStaff}
              {biz.openings > 0 && <span className="pill lamp" style={{ marginLeft: 6 }}>hiring at {money(biz.wage)}/hr</span>}
              {biz.distress > 3 && <span className="pill bad" style={{ marginLeft: 6 }}>struggling</span>}
            </dd>
          </dl>
          <ul className="list" style={{ marginTop: 6 }}>
            {biz.staff.map((s) => (
              <li key={s.id}>
                <button className="link" onClick={() => go('residents', s.id)}>{s.name}</button> <span className="faint">{s.title}</span>
              </li>
            ))}
          </ul>
          {biz.history.length > 1 && !biz.public && (
            <>
              <h3>Daily takings</h3>
              <LineChart
                height={150}
                labels={biz.history.map((h) => `Day ${h.day + 1}`)}
                format={(v) => money(v)}
                series={[
                  { name: 'Revenue', color: 'var(--moss)', values: biz.history.map((h) => h.revenue) },
                  { name: 'Wages', color: 'var(--rose)', values: biz.history.map((h) => h.wages) },
                  { name: 'Supplies', color: 'var(--lagoon)', values: biz.history.map((h) => h.supplies) },
                ]}
              />
            </>
          )}
        </>
      )}
      <h3>Inside now</h3>
      {b.occupants.length === 0 ? (
        <p className="muted">Nobody is here right now.</p>
      ) : (
        <ul className="list">
          {b.occupants.map((o) => (
            <li key={o.id}>
              <button className="link" onClick={() => go('residents', o.id)}>{o.name}</button> <span className="faint">{o.activity.toLowerCase()}</span>
            </li>
          ))}
        </ul>
      )}
      {b.events.length > 0 && (
        <>
          <h3>What happened here</h3>
          <ul className="list">
            {b.events.map((e) => (
              <li key={e.id}>
                <span className="faint">Day {e.day + 1}.</span> {e.text}
              </li>
            ))}
          </ul>
        </>
      )}
    </div>
  );
}

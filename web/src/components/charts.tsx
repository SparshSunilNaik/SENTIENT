// Minimal SVG charts drawn from simulation data, sized to their container so text stays legible.
import { useEffect, useRef, useState } from 'react';

function useWidth(fallback = 560) {
  const ref = useRef<HTMLDivElement>(null);
  const [w, setW] = useState(fallback);
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const ro = new ResizeObserver(() => setW(Math.max(200, el.clientWidth)));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  return [ref, w] as const;
}

export interface Series {
  name: string;
  color: string;
  values: (number | null)[];
}

function niceMax(v: number) {
  if (v <= 0) return 1;
  const p = Math.pow(10, Math.floor(Math.log10(v)));
  const n = v / p;
  return (n <= 1 ? 1 : n <= 2 ? 2 : n <= 5 ? 5 : 10) * p;
}

export function LineChart({ series, labels, height = 180, format = (v: number) => v.toLocaleString(), minZero = true }: { series: Series[]; labels?: string[]; height?: number; format?: (v: number) => string; minZero?: boolean }) {
  const [ref, W] = useWidth();
  const H = height;
  const pad = { l: 56, r: 10, t: 10, b: 22 };
  const all = series.flatMap((s) => s.values.filter((v): v is number => v != null));
  const n = Math.max(...series.map((s) => s.values.length), 1);
  if (!all.length) return <div ref={ref} className="empty">Not enough history yet. Check back after a virtual day.</div>;
  const max = niceMax(Math.max(...all));
  const min = minZero ? 0 : Math.min(...all);
  const x = (i: number) => pad.l + (n <= 1 ? 0 : (i / (n - 1)) * (W - pad.l - pad.r));
  const y = (v: number) => pad.t + (1 - (v - min) / (max - min || 1)) * (H - pad.t - pad.b);
  const ticks = [0, 0.5, 1].map((t) => min + (max - min) * t);
  return (
    <div ref={ref}>
      <svg className="chart" viewBox={`0 0 ${W} ${H}`} width="100%" role="img" aria-label={series.map((s) => s.name).join(', ')}>
        {ticks.map((t) => (
          <g key={t}>
            <line x1={pad.l} x2={W - pad.r} y1={y(t)} y2={y(t)} stroke="rgba(120,136,170,0.18)" />
            <text x={pad.l - 6} y={y(t) + 4} textAnchor="end">
              {format(t)}
            </text>
          </g>
        ))}
        {labels && labels.length > 1 && (
          <>
            <text x={pad.l} y={H - 5}>{labels[0]}</text>
            <text x={W - pad.r} y={H - 5} textAnchor="end">{labels[labels.length - 1]}</text>
          </>
        )}
        {series.map((s) => {
          const pts = s.values.map((v, i) => (v == null ? null : `${x(i).toFixed(1)},${y(v).toFixed(1)}`)).filter(Boolean);
          return <polyline key={s.name} points={pts.join(' ')} fill="none" stroke={s.color} strokeWidth={2} strokeLinejoin="round" />;
        })}
      </svg>
      {series.length > 1 && (
        <div className="legend">
          {series.map((s) => (
            <span key={s.name}>
              <i style={{ background: s.color }} />
              {s.name}
            </span>
          ))}
        </div>
      )}
    </div>
  );
}

export function Histogram({ values, bins = 12, color = 'var(--lamp)', format = (v: number) => v.toFixed(0), height = 150 }: { values: number[]; bins?: number; color?: string; format?: (v: number) => string; height?: number }) {
  const [ref, W] = useWidth();
  if (!values.length) return <div ref={ref} className="empty">No data yet.</div>;
  const H = height;
  const lo = Math.min(...values);
  const hi = Math.max(...values);
  const step = (hi - lo) / bins || 1;
  const counts = new Array(bins).fill(0);
  for (const v of values) counts[Math.min(bins - 1, Math.floor((v - lo) / step))]++;
  const max = Math.max(...counts);
  const bw = (W - 20) / bins;
  return (
    <div ref={ref}>
    <svg className="chart" viewBox={`0 0 ${W} ${H}`} width="100%" role="img" aria-label="Distribution">
      {counts.map((c, i) => {
        const h = (c / max) * (H - 30);
        return (
          <g key={i}>
            <rect x={10 + i * bw + 2} y={H - 20 - h} width={bw - 4} height={h} rx={3} fill={color} opacity={0.85}>
              <title>{`${format(lo + i * step)} to ${format(lo + (i + 1) * step)}: ${c}`}</title>
            </rect>
            {c > 0 && (
              <text x={10 + i * bw + bw / 2} y={H - 24 - h} textAnchor="middle">
                {c}
              </text>
            )}
          </g>
        );
      })}
      <text x={10} y={H - 4}>{format(lo)}</text>
      <text x={W - 10} y={H - 4} textAnchor="end">{format(hi)}</text>
    </svg>
    </div>
  );
}

export function Meter({ value, color, max = 1 }: { value: number; color: string; max?: number }) {
  const w = Math.max(0, Math.min(1, value / max)) * 100;
  return (
    <div className="bar">
      <i style={{ width: `${w}%`, background: color }} />
    </div>
  );
}

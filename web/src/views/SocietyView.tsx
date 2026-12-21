import { forceCenter, forceCollide, forceLink, forceManyBody, forceSimulation, type SimulationNodeDatum } from 'd3-force';
import { useEffect, useMemo, useRef, useState } from 'react';
import { get } from '../api';
import { REL_COLOR } from '../components/CitizenInspector';
import { go } from '../route';
import Community from '../components/Community';

interface Node extends SimulationNodeDatum {
  id: number;
  name: string;
  household: number;
  reputation: number;
  friends: number;
  mood: number;
  business: number | null;
  community?: number;
}
interface Edge {
  a: number;
  b: number;
  label: string;
  affinity: number;
  familiarity: number;
  source?: Node;
  target?: Node;
}

const KINDS = ['Partner', 'Family', 'Close friend', 'Friend', 'Acquaintance', 'Rival'];
const COMMUNITY = ['#F4B860', '#6FC3D2', '#8BC48A', '#B49BE8', '#E8798D', '#E9A07A', '#9FB8E8', '#D7C27A', '#7FD1B0', '#C9A0C9'];

/** Label propagation over friendly ties to find social clusters. */
function communities(nodes: Node[], edges: Edge[]) {
  const label = new Map(nodes.map((n) => [n.id, n.id]));
  const adj = new Map<number, { o: number; w: number }[]>();
  for (const e of edges) {
    if (e.label === 'Rival' || e.affinity <= 0.1) continue;
    const w = e.familiarity + e.affinity;
    adj.set(e.a, [...(adj.get(e.a) ?? []), { o: e.b, w }]);
    adj.set(e.b, [...(adj.get(e.b) ?? []), { o: e.a, w }]);
  }
  for (let it = 0; it < 12; it++) {
    for (const n of nodes) {
      const score = new Map<number, number>();
      for (const { o, w } of adj.get(n.id) ?? []) score.set(label.get(o)!, (score.get(label.get(o)!) ?? 0) + w);
      let best = label.get(n.id)!;
      let bw = -1;
      for (const [l, w] of score) if (w > bw || (w === bw && l < best)) [best, bw] = [l, w];
      label.set(n.id, best);
    }
  }
  const sizes = new Map<number, number>();
  for (const l of label.values()) sizes.set(l, (sizes.get(l) ?? 0) + 1);
  const ranked = [...sizes.entries()].sort((a, b) => b[1] - a[1]).map((x) => x[0]);
  for (const n of nodes) n.community = ranked.indexOf(label.get(n.id)!);
  return ranked.length;
}

export default function SocietyView({ arg }: { arg?: string }) {
  const [data, setData] = useState<{ nodes: Node[]; edges: Edge[] } | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [show, setShow] = useState<Set<string>>(new Set(['Partner', 'Family', 'Close friend', 'Friend', 'Rival']));
  const [picked, setPicked] = useState<Node | null>(null);
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const hoverRef = useRef<Node | null>(null);
  const pickedRef = useRef<Node | null>(null);

  useEffect(() => {
    get<{ nodes: Node[]; edges: Edge[] }>('/api/society?min=0.12')
      .then(setData)
      .catch((e) => setError(e.message));
  }, []);

  const graph = useMemo(() => {
    if (!data) return null;
    const nodes = data.nodes.map((n) => ({ ...n }));
    const byId = new Map(nodes.map((n) => [n.id, n]));
    const edges = data.edges.filter((e) => show.has(e.label) && byId.has(e.a) && byId.has(e.b)).map((e) => ({ ...e, source: byId.get(e.a)!, target: byId.get(e.b)! }));
    const clusters = communities(nodes, data.edges);
    return { nodes, edges, byId, clusters };
  }, [data, show]);

  useEffect(() => {
    const c = canvasRef.current;
    if (!c || !graph) return;
    const g = c.getContext('2d', { willReadFrequently: true })!;
    const dpr = Math.min(window.devicePixelRatio || 1, 2);
    let W = 0;
    let H = 0;
    const size = () => {
      const r = c.getBoundingClientRect();
      W = r.width;
      H = r.height;
      c.width = W * dpr;
      c.height = H * dpr;
    };
    size();
    const sim = forceSimulation<Node>(graph.nodes)
      .force('charge', forceManyBody().strength(-140))
      .force('link', forceLink<Node, any>(graph.edges).distance((e: Edge) => (e.label === 'Rival' ? 220 : e.label === 'Acquaintance' ? 120 : 64)).strength((e: Edge) => (e.label === 'Rival' ? 0.05 : 0.5)))
      .force('center', forceCenter(W / 2, H / 2))
      .force('collide', forceCollide(9));
    const draw = () => {
      g.setTransform(dpr, 0, 0, dpr, 0, 0);
      g.clearRect(0, 0, W, H);
      const hv = hoverRef.current;
      for (const e of graph.edges) {
        const s = e.source as Node;
        const t = e.target as Node;
        const hot = hv && (s === hv || t === hv);
        g.strokeStyle = REL_COLOR[e.label]?.startsWith('var') ? getComputedStyle(document.documentElement).getPropertyValue(REL_COLOR[e.label].slice(4, -1)) : '#888';
        g.globalAlpha = hv ? (hot ? 0.95 : 0.08) : e.label === 'Acquaintance' ? 0.25 : 0.55;
        g.lineWidth = e.label === 'Partner' ? 2.5 : e.label === 'Rival' ? 1.6 : 1 + e.familiarity;
        if (e.label === 'Rival') g.setLineDash([4, 4]);
        g.beginPath();
        g.moveTo(s.x!, s.y!);
        g.lineTo(t.x!, t.y!);
        g.stroke();
        g.setLineDash([]);
      }
      g.globalAlpha = 1;
      for (const n of graph.nodes) {
        const r = 4 + Math.min(8, n.friends * 0.8) + n.reputation * 3;
        g.fillStyle = COMMUNITY[(n.community ?? 0) % COMMUNITY.length];
        g.globalAlpha = hv && hv !== n && !graph.edges.some((e) => (e.source === hv && e.target === n) || (e.target === hv && e.source === n)) ? 0.25 : 1;
        g.beginPath();
        g.arc(n.x!, n.y!, r, 0, Math.PI * 2);
        g.fill();
        if (hv === n || pickedRef.current?.id === n.id) {
          g.strokeStyle = '#fff';
          g.lineWidth = 2;
          g.stroke();
        }
      }
      g.globalAlpha = 1;
      if (hv) {
        g.font = '600 13px "Bricolage Grotesque Variable", system-ui';
        g.fillStyle = '#EEE7D7';
        g.fillText(hv.name, hv.x! + 12, hv.y! - 10);
      }
    };
    sim.on('tick', draw);
    const find = (ev: PointerEvent) => {
      const r = c.getBoundingClientRect();
      const x = ev.clientX - r.left;
      const y = ev.clientY - r.top;
      let best: Node | null = null;
      let bd = 14 * 14;
      for (const n of graph.nodes) {
        const d = (n.x! - x) ** 2 + (n.y! - y) ** 2;
        if (d < bd) [best, bd] = [n, d];
      }
      return best;
    };
    const move = (ev: PointerEvent) => {
      const n = find(ev);
      if (n !== hoverRef.current) {
        hoverRef.current = n;
        c.style.cursor = n ? 'pointer' : 'default';
        draw();
      }
    };
    const click = (ev: PointerEvent) => {
      const n = find(ev);
      pickedRef.current = n;
      setPicked(n);
      draw();
    };
    c.addEventListener('pointermove', move);
    c.addEventListener('pointerdown', click);
    const ro = new ResizeObserver(() => {
      size();
      sim.force('center', forceCenter(W / 2, H / 2)).alpha(0.3).restart();
    });
    ro.observe(c);
    return () => {
      sim.stop();
      ro.disconnect();
      c.removeEventListener('pointermove', move);
      c.removeEventListener('pointerdown', click);
    };
  }, [graph]);

  const toggle = (k: string) => setShow((s) => {
    const n = new Set(s);
    if (n.has(k)) n.delete(k);
    else n.add(k);
    return n;
  });

  const pickedEdges = picked && data ? data.edges.filter((e) => e.a === picked.id || e.b === picked.id) : [];

  return (
    <main className="page">
      <h1>Society</h1>
      <p className="lede">
        Who knows whom. Colours mark social circles found from friendships; larger dots have more friends and a better reputation. Dashed lines are rivalries.
      </p>
      {error && <div className="error">{error}</div>}
      <div className="chips" role="group" aria-label="Relationship types">
        {KINDS.map((k) => (
          <button key={k} className={`chip ${show.has(k) ? 'on' : ''}`} style={{ color: show.has(k) ? REL_COLOR[k] : undefined }} onClick={() => toggle(k)} aria-pressed={show.has(k)}>
            {k}
            {data ? ` ${data.edges.filter((e) => e.label === k).length}` : ''}
          </button>
        ))}
        {graph && <span className="faint" style={{ alignSelf: 'center', fontSize: 12.5 }}>{graph.clusters} social circles</span>}
      </div>
      <div className="graph-wrap">
        <canvas ref={canvasRef} aria-label="Social network graph" />
        {picked && (
          <div className="graph-card surface">
            <b style={{ fontSize: 16 }}>{picked.name}</b>
            <div className="faint" style={{ fontSize: 12.5, marginBottom: 8 }}>
              {picked.friends} friends, reputation {Math.round(picked.reputation * 100)}%
            </div>
            <ul className="list" style={{ maxHeight: 260, overflowY: 'auto' }}>
              {pickedEdges.map((e) => {
                const other = e.a === picked.id ? e.b : e.a;
                const n = data!.nodes.find((x) => x.id === other);
                return (
                  <li key={other} style={{ display: 'flex', justifyContent: 'space-between' }}>
                    <span>{n?.name}</span>
                    <span className="pill" style={{ color: REL_COLOR[e.label] }}>{e.label}</span>
                  </li>
                );
              })}
            </ul>
            <div style={{ display: 'flex', gap: 6, marginTop: 10 }}>
              <button className="btn" onClick={() => go('residents', picked.id)}>Profile</button>
              <button className="btn" onClick={() => go('world', `c${picked.id}`)}>Show in town</button>
            </div>
          </div>
        )}
      </div>
      <Community key={arg ?? ''} arg={arg} />
    </main>
  );
}

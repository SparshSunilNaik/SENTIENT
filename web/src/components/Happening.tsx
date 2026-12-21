import { useEffect, useState } from 'react';
import { get, type SimEvent } from '../api';
import { live } from '../live';

/** Recent notable events with a way to jump to where they happened. */
export default function Happening({ onShow }: { onShow: (e: SimEvent) => void }) {
  const [open, setOpen] = useState(false);
  const [items, setItems] = useState<SimEvent[]>([]);
  useEffect(() => {
    if (!open) return;
    get<SimEvent[]>('/api/events?min=40&limit=8').then(setItems).catch(() => {});
    return live.onEvent((e) => {
      if (e.importance >= 40) setItems((x) => [e, ...x.filter((y) => y.id !== e.id)].slice(0, 8));
    });
  }, [open]);
  return (
    <div className="happening">
      <button className="tool" onClick={() => setOpen((o) => !o)} aria-expanded={open}>
        {open ? 'Hide news' : 'Happening now'}
      </button>
      {open && (
        <div className="happening-list surface">
          {items.length === 0 && <div className="muted">Nothing newsworthy yet today. Try a faster speed.</div>}
          {items.map((e) => (
            <div key={e.id} className="happening-item">
              <div>
                <div className="faint" style={{ fontSize: 11.5 }}>
                  Day {e.day + 1}, {(e.label ?? e.kind).toString().replace(/([a-z])([A-Z])/g, '$1 $2')}
                </div>
                <div style={{ fontSize: 13 }}>{e.text}</div>
              </div>
              {(e.building != null || e.actors.length > 0) && (
                <button className="btn" onClick={() => onShow(e)}>
                  Show me
                </button>
              )}
            </div>
          ))}
        </div>
      )}
    </div>
  );
}

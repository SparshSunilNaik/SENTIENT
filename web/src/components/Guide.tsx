export function guideSeen(): boolean {
  try {
    return localStorage.getItem('sentient.guide') === 'seen';
  } catch {
    return true;
  }
}

export default function Guide({ town, onClose }: { town: string; onClose: () => void }) {
  const done = () => {
    try {
      localStorage.setItem('sentient.guide', 'seen');
    } catch {
      /* ignore */
    }
    onClose();
  };
  return (
    <div className="guide-backdrop" role="dialog" aria-modal="true" aria-label="Welcome">
      <div className="guide surface">
        <h2>Welcome to {town || 'your town'}</h2>
        <p className="muted" style={{ marginTop: 0 }}>
          Everyone here lives their own life. Nobody is scripted: they work, make friends and enemies, fall in love, raise children, chase their
          dreams and sometimes fail. You are watching.
        </p>
        <ol>
          <li><b>Watch.</b> Drag to look around, scroll to zoom. Change the speed at the top right; Space pauses.</li>
          <li><b>Click anyone.</b> See what they're doing and why, what they remember, who they love, and their life story.</li>
          <li><b>Happening now</b> (top left) lists the latest news; <b>Show me</b> takes you there.</li>
          <li><b>The Sentinel</b> (Chronicle) is the town's newspaper, written only from what actually happened.</li>
          <li><b>Spectate</b> (or V) turns the laptop into a window onto the town, with a camera that finds the interesting moments.</li>
          <li><b>Laboratory</b> holds scenarios, experiments and saved timelines. The town saves itself.</li>
        </ol>
        <div style={{ display: 'flex', justifyContent: 'flex-end', gap: 8 }}>
          <button className="btn primary" onClick={done} autoFocus>
            Start watching
          </button>
        </div>
      </div>
    </div>
  );
}

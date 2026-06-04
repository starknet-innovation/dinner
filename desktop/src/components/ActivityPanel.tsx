import { useEffect, useState } from "react";
import { api, type Activity } from "../api";

export function ActivityPanel() {
  const [items, setItems] = useState<Activity[]>([]);

  useEffect(() => {
    let alive = true;
    const tick = () =>
      api
        .activity()
        .then((a) => alive && setItems(a))
        .catch(() => {});
    tick();
    const id = setInterval(tick, 1000);
    return () => {
      alive = false;
      clearInterval(id);
    };
  }, []);

  if (items.length === 0) return <p className="muted">No proofs yet. Try “Run a test proof”.</p>;

  return (
    <ul className="feed">
      {items.map((a) => (
        <li key={`${a.job_id}-${a.seq}`} className="feed-row">
          <span className={`badge ${a.status}`}>{a.status}</span>
          <span className="mono">{a.job_id}</span>
          {a.label && <span className="muted small">{a.label}</span>}
        </li>
      ))}
    </ul>
  );
}

import { useEffect, useState } from "react";
import { api, type Activity, type ProofRecord, type ProofSummary } from "../api";

export function ActivityPanel() {
  const [proofs, setProofs] = useState<ProofSummary[]>([]);
  const [live, setLive] = useState<Activity[]>([]);
  const [expanded, setExpanded] = useState<string | null>(null);
  const [detail, setDetail] = useState<ProofRecord | null>(null);
  const [now, setNow] = useState(Date.now());

  useEffect(() => {
    let alive = true;
    const tick = () => {
      api.listProofs().then((p) => alive && setProofs(p)).catch(() => {});
      api.activity().then((a) => alive && setLive(a)).catch(() => {});
    };
    tick();
    const poll = setInterval(tick, 2500);
    const clock = setInterval(() => alive && setNow(Date.now()), 1000); // ticks the elapsed timer
    return () => {
      alive = false;
      clearInterval(poll);
      clearInterval(clock);
    };
  }, []);

  // In-progress jobs: latest status per job from the live feed (newest-first, so
  // the first occurrence is the latest), kept only if still queued/proving and
  // not yet persisted as a completed proof.
  const done = new Set(proofs.map((p) => p.job_id));
  const seen = new Set<string>();
  const inProgress = live.filter((a) => {
    if (seen.has(a.job_id)) return false;
    seen.add(a.job_id);
    return (a.status === "queued" || a.status === "proving") && !done.has(a.job_id);
  });

  const toggle = (id: string) => {
    if (expanded === id) {
      setExpanded(null);
      setDetail(null);
      return;
    }
    setExpanded(id);
    setDetail(null);
    api.proofDetail(id).then((d) => setDetail(d)).catch(() => {});
  };

  if (proofs.length === 0 && inProgress.length === 0)
    return <p className="muted">No proofs generated yet. Try “Run a test proof” on the Status tab.</p>;

  return (
    <ul className="feed">
      {inProgress.map((a) => (
        <li key={`live-${a.job_id}`} className="feed-row">
          <span className="badge proving">{a.status}</span>
          <span className="mono">{a.job_id}</span>
          {a.label && <span className="muted small">{a.label}</span>}
          <span className="spacer" />
          <span className="muted small mono">{fmtElapsed(now - a.started_at_ms)}</span>
        </li>
      ))}

      {proofs.map((p) => (
        <li key={p.job_id} className="proof">
          <div className="feed-row clickable" onClick={() => toggle(p.job_id)}>
            <span className={`badge ${p.status}`}>{p.status}</span>
            <span className="chip">{p.network}</span>
            {p.label && <span className="muted small">{p.label}</span>}
            <span className="spacer" />
            <span className="muted small mono">{fmtDur(p.prove_ms)}</span>
            <span className="muted small">{fmtAgo(p.created_at_ms)}</span>
          </div>

          {expanded === p.job_id && (
            <div className="detail">
              <Row k="Job" v={p.job_id} />
              <Row k="When" v={new Date(p.created_at_ms).toLocaleString()} />
              <Row k="Network" v={p.network} />
              <Row k="Proof time" v={fmtDur(p.prove_ms)} />
              <Row k="Proof size" v={p.proof_bytes ? fmtBytes(p.proof_bytes) : "—"} />
              {p.error && <Row k="Error" v={p.error} />}
              {detail?.proof && (
                <>
                  <Row k="Proof facts" v={`${detail.proof.proof_facts?.length ?? 0}`} />
                  <Row k="L2→L1 messages" v={`${detail.proof.l2_to_l1_messages?.length ?? 0}`} />
                </>
              )}
              {!detail && <p className="hint">loading detail…</p>}
            </div>
          )}
        </li>
      ))}
    </ul>
  );
}

function Row({ k, v }: { k: string; v: string }) {
  return (
    <div className="row">
      <span className="k">{k}</span>
      <span className="v mono">{v}</span>
    </div>
  );
}

function fmtDur(ms: number): string {
  return ms < 1000 ? `${ms} ms` : `${(ms / 1000).toFixed(1)} s`;
}
function fmtElapsed(ms: number): string {
  const s = Math.max(0, Math.floor(ms / 1000));
  return s < 60 ? `${s}s` : `${Math.floor(s / 60)}m ${String(s % 60).padStart(2, "0")}s`;
}
function fmtBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}
function fmtAgo(ms: number): string {
  const s = Math.max(0, Math.floor((Date.now() - ms) / 1000));
  if (s < 60) return `${s}s ago`;
  const m = Math.floor(s / 60);
  if (m < 60) return `${m}m ago`;
  const h = Math.floor(m / 60);
  if (h < 24) return `${h}h ago`;
  return `${Math.floor(h / 24)}d ago`;
}

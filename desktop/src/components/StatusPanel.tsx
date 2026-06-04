import { api, type Status } from "../api";

export function StatusPanel({ status }: { status: Status | null }) {
  if (!status) return <p className="muted">Connecting…</p>;
  return (
    <div className="panel">
      <Row label="Prover backend" value={status.prover} />
      <Row label="Ready" value={status.ready ? "yes" : "no"} />
      <Row label="Version" value={status.version} />
      <Row label="Local endpoint" value={status.url} mono />

      <div className="privacy">🔒 Payloads are proven on this device. Nothing leaves your machine.</div>

      <button className="btn" onClick={() => void api.testProve()}>
        Run a test proof
      </button>

      <p className="hint">
        Point any app's prover at <code>{status.url}/v1/prove</code>.
      </p>
    </div>
  );
}

function Row({ label, value, mono }: { label: string; value: string; mono?: boolean }) {
  return (
    <div className="row">
      <span className="k">{label}</span>
      <span className={mono ? "v mono" : "v"}>{value}</span>
    </div>
  );
}

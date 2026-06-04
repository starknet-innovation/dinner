import { type Status } from "../api";

export function SettingsPanel({ status }: { status: Status | null }) {
  return (
    <div className="panel">
      <p className="hint">
        Settings are read from the environment for now (<code>DINNER_BIND</code>,{" "}
        <code>DINNER_WEB_ORIGIN</code>, <code>DINNER_PROVER</code>,{" "}
        <code>DINNER_MOCK_PROVE_MS</code>). Editable, persisted settings land with the real backend.
      </p>
      <Row label="Bind address" value={status?.bind ?? "…"} />
      <Row label="Backend" value={status?.prover ?? "…"} />
    </div>
  );
}

function Row({ label, value }: { label: string; value: string }) {
  return (
    <div className="row">
      <span className="k">{label}</span>
      <span className="v mono">{value}</span>
    </div>
  );
}

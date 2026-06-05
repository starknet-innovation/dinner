import { useState } from "react";
import { api, type Status } from "../api";

export function StatusPanel({ status }: { status: Status | null }) {
  const [copied, setCopied] = useState(false);
  if (!status) return <p className="muted">Connecting…</p>;

  const prompt =
    `You have a local proving service "dinner" at ${status.url}.\n` +
    `GET ${status.url}/ for usage and follow it. It proves an already-signed ` +
    `Starknet transaction and returns the proof.`;

  const copy = async () => {
    try {
      await navigator.clipboard.writeText(prompt);
      setCopied(true);
      setTimeout(() => setCopied(false), 1500);
    } catch {
      /* clipboard unavailable */
    }
  };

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

      <div className="prompt-block">
        <p className="hint">Copy-paste this prompt for your agent to consume dinner:</p>
        <pre className="prompt">{prompt}</pre>
        <button className="btn" onClick={() => void copy()}>
          {copied ? "Copied ✓" : "Copy prompt"}
        </button>
      </div>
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

import { useEffect, useState } from "react";
import { api, type Settings, type StorageStats } from "../api";

const EMPTY: Settings = {
  mainnet: { rpc_url: "", prover_url: "", prover_api_key: "" },
  testnet: { rpc_url: "", prover_url: "", prover_api_key: "" },
  prover_backend: "",
};

const NETWORKS = ["mainnet", "testnet"] as const;

export function SettingsPanel() {
  const [settings, setSettings] = useState<Settings>(EMPTY);
  const [stats, setStats] = useState<StorageStats | null>(null);
  const [saved, setSaved] = useState(false);

  useEffect(() => {
    api.getSettings().then(setSettings).catch(() => {});
    refreshStats();
  }, []);

  const refreshStats = () => api.storageStats().then(setStats).catch(() => {});

  const field = (net: (typeof NETWORKS)[number], key: keyof Settings["mainnet"], value: string) => {
    setSettings((s) => ({ ...s, [net]: { ...s[net], [key]: value } }));
    setSaved(false);
  };

  const save = async () => {
    await api.setSettings(settings);
    setSaved(true);
  };

  const clear = async () => {
    await api.clearStorage();
    refreshStats();
  };

  return (
    <div className="panel">
      <fieldset className="net">
        <legend>prover backend</legend>
        <label className="fld">
          <span className="k">Backend</span>
          <select
            value={settings.prover_backend || "companion"}
            onChange={(e) => {
              setSettings((s) => ({ ...s, prover_backend: e.target.value }));
              setSaved(false);
            }}
          >
            <option value="native">native — local prover, no Docker (recommended)</option>
            <option value="docker">docker — x86_64 prover container (fallback)</option>
            <option value="companion">companion — remote when configured, else mock</option>
          </select>
        </label>
        <p className="hint">Backend changes take effect after you restart dinner.</p>
      </fieldset>

      {NETWORKS.map((net) => (
        <fieldset key={net} className="net">
          <legend>{net}</legend>
          <Field label="RPC URL" value={settings[net].rpc_url} onChange={(v) => field(net, "rpc_url", v)} />
          <Field
            label="Remote prover URL"
            value={settings[net].prover_url}
            onChange={(v) => field(net, "prover_url", v)}
          />
          <Field
            label="Prover API key"
            value={settings[net].prover_api_key}
            onChange={(v) => field(net, "prover_api_key", v)}
            secret
          />
        </fieldset>
      ))}

      <button className="btn" onClick={() => void save()}>
        {saved ? "Saved ✓" : "Save settings"}
      </button>

      <section className="storage">
        <h3>Storage</h3>
        <p className="hint">Received payloads, generated proofs, and metadata are stored locally on this device.</p>
        <div className="row">
          <span className="k">Records</span>
          <span className="v">{stats?.records ?? "…"}</span>
        </div>
        <div className="row">
          <span className="k">Size</span>
          <span className="v">{stats ? fmtBytes(stats.bytes) : "…"}</span>
        </div>
        <button className="btn danger" onClick={() => void clear()}>
          Clear storage
        </button>
      </section>
    </div>
  );
}

function Field({
  label,
  value,
  onChange,
  secret,
}: {
  label: string;
  value: string;
  onChange: (v: string) => void;
  secret?: boolean;
}) {
  return (
    <label className="fld">
      <span className="k">{label}</span>
      <input
        type={secret ? "password" : "text"}
        value={value}
        onChange={(e) => onChange(e.target.value)}
        spellCheck={false}
        autoComplete="off"
      />
    </label>
  );
}

function fmtBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)} KB`;
  return `${(n / (1024 * 1024)).toFixed(1)} MB`;
}

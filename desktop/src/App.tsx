import { useEffect, useState } from "react";
import { api, type Status } from "./api";
import { StatusPanel } from "./components/StatusPanel";
import { ActivityPanel } from "./components/ActivityPanel";
import { SettingsPanel } from "./components/SettingsPanel";

type Tab = "status" | "activity" | "settings";
const TABS: Tab[] = ["status", "activity", "settings"];

export default function App() {
  const [tab, setTab] = useState<Tab>("status");
  const [status, setStatus] = useState<Status | null>(null);

  useEffect(() => {
    let alive = true;
    const tick = () =>
      api
        .status()
        .then((s) => alive && setStatus(s))
        .catch(() => {});
    tick();
    const id = setInterval(tick, 2000);
    return () => {
      alive = false;
      clearInterval(id);
    };
  }, []);

  return (
    <div className="app">
      <header className="topbar">
        <span className="brand">dinner</span>
        <span className="spacer" />
        <span className={`dot ${status?.ready ? "ok" : "off"}`} />
        <span className="muted small">
          {status ? `${status.prover}${status.ready ? " · ready" : ""}` : "connecting…"}
        </span>
      </header>

      <nav className="tabs">
        {TABS.map((t) => (
          <button key={t} className={tab === t ? "tab active" : "tab"} onClick={() => setTab(t)}>
            {t}
          </button>
        ))}
      </nav>

      <main className="body">
        {tab === "status" && <StatusPanel status={status} />}
        {tab === "activity" && <ActivityPanel />}
        {tab === "settings" && <SettingsPanel status={status} />}
      </main>
    </div>
  );
}

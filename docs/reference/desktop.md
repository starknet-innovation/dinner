# Desktop app reference (Tauri 2)

> Purpose: the installable companion — how it reuses the core, its IPC commands,
> its UI, and how to build/run it.
> Status: current as of 2026-06-04 (commit `bb69635`). Not yet built in CI; needs
> Node + the Tauri toolchain locally.

Location: `desktop/`. The Rust side (`desktop/src-tauri/`) depends on the `dinner`
core via path and, on launch:

1. starts the core's HTTP server on a background task (external apps prove on
   `:9909`), and
2. exposes IPC commands for this app's own UI, plus a system tray (Open/Quit).

UI ↔ core is **IPC**; external apps ↔ core is **HTTP**. One process.

## Window behavior (menu-bar app)

dinner runs as a **menu-bar app**, not a normal windowed app:

- On macOS the activation policy is `Accessory` — **no Dock icon**, not in the
  app switcher.
- **Closing the window hides it** (`CloseRequested` → `hide()` + `prevent_close()`)
  rather than quitting; the app keeps running in the menu bar.
- The **tray icon** left-click shows/focuses the window; right-click opens a menu
  with **Open** / **Quit**. Quit (`app.exit(0)`) is the only thing that exits.

Set in `desktop/src-tauri/src/lib.rs` (`set_activation_policy`, `on_window_event`,
the `TrayIconBuilder`).

## IPC commands

Defined in `desktop/src-tauri/src/lib.rs`, wrapped in `desktop/src/api.ts`.

| Command | Returns | Purpose |
|---|---|---|
| `status` | `{prover, ready, version, bind, url}` | header/status badge |
| `activity` | `Activity[]` | activity feed |
| `test_prove` | `job_id` | enqueue a throwaway proof |
| `get_settings` | `Settings` | load per-network config |
| `set_settings` | `()` | save + persist per-network config |
| `storage_stats` | `{records, bytes}` | storage usage |
| `clear_storage` | `count` | delete all stored records |
| `list_proofs` | `ProofSummary[]` | generated proofs (metadata, newest first) — Activity list |
| `proof_detail` | `ProofRecord?` | full record for one job — Activity detail |

Settings/storage commands are **trusted IPC only** — they are deliberately not
HTTP routes, because settings carry API keys.

## UI

`desktop/src/`:

- `App.tsx` — header (status dot) + tabs.
- `components/StatusPanel.tsx` — backend/readiness, local endpoint, "Run a test
  proof", and a copy-paste **agent prompt** (built from the live endpoint URL)
  for pointing an agent at dinner.
- `components/ActivityPanel.tsx` — generated proofs from storage (status,
  network, proof-generation time, size, time-ago; click a row for detail —
  timestamp, proof_facts/L2→L1 counts) via `list_proofs`/`proof_detail`, plus
  any in-progress jobs from the live `activity` feed at the top.
- `components/SettingsPanel.tsx` — prover-backend selector (companion/docker,
  applied on restart), editable per-network fields (RPC / prover URL / API key),
  and the Storage section (usage + Clear).
- `api.ts` — typed `invoke` wrappers. `styles.css` — theme.

## Build & run

```sh
cd desktop
npm install
npm run tauri icon ./app-icon.png   # one-time: generates required icons
npm run tauri dev                   # dev window (native backend uses the sibling checkout)

# For a self-contained build, stage the prover bundle first (see
# reference/native-prover.md → Bundling), then build:
SNIP36_REPO=/path/to/snip-36-prover-backend ./scripts/stage-prover.sh
npm run tauri build                 # installers in src-tauri/target/release/bundle/
```

Prereqs: Rust, Node 18+, platform webview deps (see
https://tauri.app/start/prerequisites/).

## Data location

The desktop app uses the same `<data_dir>` as the core (default `~/.dinner`):
`settings.json` + `storage/`. See [`core.md`](core.md) and
[`architecture.md`](../architecture.md).

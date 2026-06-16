# dinner — desktop app (Tauri 2)

The installable companion: a small window (Status / Activity / Settings) + a
system tray, wrapping the generic `dinner` proving core. The Rust side starts
`dinner`'s HTTP server (so external web apps prove on `http://127.0.0.1:9909`)
and exposes IPC commands for this app's own UI. Runs on the **mock** prover
today; the real on-device backend — the native `snip36` prover, which runs on
the user's own architecture (Apple Silicon included) — swaps in behind `dinner`'s
`Prover` seam.

## Architecture

```
┌──────────────── dinner.app (one process) ─────────────────┐
│  webview UI ──IPC(invoke)──► Tauri commands (status/…)     │
│  Tauri (Rust) ── spawns ──► dinner HTTP server :9909  ◄────┼── external web apps
│                              (generic /v1/prove)           │
└────────────────────────────────────────────────────────────┘
```

- UI ↔ core: Tauri IPC (`src/api.ts` → commands in `src-tauri/src/lib.rs`).
- external apps ↔ core: HTTP (`POST /v1/prove`), same as the headless `dinner`.

## Prerequisites

- Rust + Cargo, Node 18+.
- Platform webview deps (macOS: Xcode CLT; Linux: webkit2gtk; Windows: WebView2).
  See https://tauri.app/start/prerequisites/.

## First run

```sh
cd desktop
npm install

# One-time: generate app/tray icons from a square PNG (≥512px). Tauri needs them.
npm run tauri icon ./app-icon.png   # writes src-tauri/icons/*

npm run tauri dev                   # builds the Rust side + opens the window
```

`npm run tauri dev` runs `vite` (frontend) and `cargo` (the Tauri crate, which
pulls in the `dinner` core via `dinner = { path = "../.." }`).

## Build installers

```sh
npm run tauri build   # -> src-tauri/target/release/bundle/ (.dmg/.app, .msi, .deb/.AppImage)
```

## Config

The core reads env vars (`DINNER_BIND`, `DINNER_WEB_ORIGIN`, `DINNER_PROVER`,
`DINNER_MOCK_PROVE_MS`) — see the root `.env.example`. Editable, persisted
settings in the UI arrive with the real backend.

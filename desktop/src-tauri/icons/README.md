# icons

Tauri needs real icon files here (referenced in `tauri.conf.json` and used for
the window + tray). They're binary, so they're not checked in by the scaffold.

Generate them once from a square PNG (≥512px, ideally 1024px) — run from the
`desktop/` directory:

```sh
npm run tauri icon ./app-icon.png
```

This writes `32x32.png`, `128x128.png`, `128x128@2x.png`, `icon.icns`,
`icon.ico`, and the Windows Store logos into this folder. Until you do, the
Tauri build will fail at icon resolution.

# Releasing dinner

> How a downloadable release is built and published. Source of truth:
> [`.github/workflows/release.yml`](../../.github/workflows/release.yml) and the
> `desktop/scripts/` staging scripts. Why it's shaped this way:
> [`../project/decisions.md`](../project/decisions.md) (2026-06-17).

## What ships

A tagged GitHub Release with desktop installers, built on GitHub-hosted runners:

| Platform | Artifacts |
|---|---|
| macOS (Apple Silicon → `darwin-arm64`) | `dinner_<ver>_aarch64.dmg`, `dinner_aarch64.app.tar.gz` |
| Linux x86_64 (`ubuntu-24.04`) | `dinner_<ver>_amd64.deb`, `dinner_<ver>_amd64.AppImage`, `dinner-<ver>-1.x86_64.rpm` |

Each bundles a **self-contained prover** (no Docker, no separate runtime). **No
Windows / Intel-mac** — the prover backend has no prebuilt for those, and Windows
likely can't run the sequencer stack at all.

## Cut a release

1. Confirm `desktop/scripts/prover-pin.env` points at the right prover (see
   **Prover version** below — do not bump blindly).
2. Tag and push:
   ```sh
   git tag vX.Y.Z && git push origin vX.Y.Z
   ```
   (Or **Actions → Release → Run workflow** with a `tag` input for a dry run.)
3. The workflow builds both platforms (~30-40 min each — see below) and creates a
   **draft** release with the installers.
4. Review the draft + notes, then **Publish**. (The draft is the human-in-the-loop
   gate; nothing is public until you publish.)

To re-cut an existing tag, delete the old draft + tag first:
`gh release delete vX.Y.Z --yes --cleanup-tag`, then re-tag.

## Why the prover is built from source (and pinned to v1.1.3)

The deployed Starknet **Sepolia gateway verifier runs the RC.6 stack and accepts
only the "PROOF0" proof envelope.** `v1.1.3` emits PROOF0; `v1.2.x` (sequencer
`ac43943`) emits **PROOF1**, which the live gateway **rejects** (node code 69) —
the prover ran ahead of the verifier (same skew class as the RC.3-vs-RC.6 incident).
So dinner pins **`v1.1.3`**.

`v1.1.3`'s *prebuilt* binaries bake the build-machine path for `sierra-compile`
(compile-time `env!("RUNTIME_ACCESSIBLE_OUT_DIR")`), so a relocated bundle fails
`Failed to compile Sierra to Casm`. The relative-path fix only exists in the newer
(PROOF1) sequencer. So `release.yml` runs **`stage-prover-source.sh`**, which:

1. clones the backend at the pinned release and runs `snip36 setup` (full RC.6
   build: proving-utils + sequencer + venv + stwo + runner);
2. applies **`patch-sequencer-relocatable.py`** — rewrites `out_dir()` in
   `apollo_compile_to_{casm,native}` to resolve `sierra-compile` relative to
   `current_exe()` (its sibling in the staged bundle) instead of the baked path;
3. rebuilds the runner and stages a lean bundle into
   `desktop/src-tauri/resources/prover` (the patched runner under **both**
   `config::runner_bin()` names — it prefers `starknet_os_runner`).

The app resolves this bundle at startup (`desktop/src-tauri/src/lib.rs` sets
`DINNER_SNIP36_BIN` / `DINNER_SNIP36_WORK_DIR`). `stage-prover-prebuilt.sh` is the
lightweight download alternative, **retained for a future verifier that accepts
PROOF1** but not used today.

**Build time:** ~30-40 min/platform (full sequencer compile). No CI cache yet —
GitHub's 10 GB cache limit + 7-day eviction make it marginal for infrequent
releases; add `actions/cache` if release cadence increases.

## Bumping the prover version

`prover-pin.env`'s `SNIP36_RELEASE` is the single source of truth. **Before
bumping it:** prove a tx with the new bundle and submit a SNIP-36 proof-carrying
verify on Sepolia — confirm the tx is **ACCEPTED**. A version ahead of the deployed
verifier is rejected with no version hint. See `decisions.md` (2026-06-17).

## Signing (TODO)

Releases are **unsigned** today (macOS: right-click → Open). To ship signed +
notarized `.dmg`s, add the `APPLE_*` repo secrets (Developer ID cert as base64
`.p12` + password, signing identity, notarization creds) and re-add the signing
`env:` block to `release.yml`. Note: the ~5 bundled prover binaries must each be
signed with a hardened runtime (+ likely entitlements) for notarization to pass.
Windows code signing (Authenticode) only becomes relevant if a Windows build ships.

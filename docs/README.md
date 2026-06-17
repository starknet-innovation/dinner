# dinner documentation

The index for all dinner docs. Two halves: **reference** (how the code works) and
**project** (how the work is run). Start here.

## Map

### Reference — how the code works
| Doc | Read it when you need… |
|---|---|
| [`architecture.md`](architecture.md) | the big picture: components, the proving seam, request flow, the HTTP-vs-IPC split, the security model |
| [`reference/core.md`](reference/core.md) | what each Rust module/type in `src/` does |
| [`reference/http-api.md`](reference/http-api.md) | the HTTP endpoints external apps call (source of truth: `GET /openapi.json`) |
| [`reference/desktop.md`](reference/desktop.md) | the Tauri app: IPC commands, UI, build/run |
| [`reference/native-prover.md`](reference/native-prover.md) | the `native` backend (local `snip36` CLI, no Docker — preferred) |
| [`reference/docker-prover.md`](reference/docker-prover.md) | the `docker` backend (x86_64 prover container — fallback) + how to remove it |
| [`reference/release.md`](reference/release.md) | how downloadable releases are built + published (CI, from-source PROOF0 prover, signing TODO) |

### Project — how the work is run
| Doc | Read it when you need… |
|---|---|
| [`project/README.md`](project/README.md) | **the process** — how to log progress and resume work (read first) |
| [`project/status.md`](project/status.md) | what's done and what remains (the board) |
| [`project/worklog.md`](project/worklog.md) | what happened, session by session |
| [`project/decisions.md`](project/decisions.md) | why the important choices were made |

## How to find information (by question)

- *"What does dinner do / how do the pieces fit?"* → `architecture.md`.
- *"How do I call it from my app?"* → `reference/http-api.md` (or `GET /openapi.json`).
- *"Where is X implemented?"* → `reference/core.md` module map → the file.
- *"How does the app store settings / what's persisted?"* → `architecture.md`
  (Data & storage) + `reference/core.md` (`settings`, `storage`).
- *"What should I work on next / where did the last session stop?"* →
  `project/status.md` then the latest `project/worklog.md` entry.
- *"Why is it built this way?"* → `project/decisions.md`.

## How to contribute to the docs (rules — follow these)

Keep the docs navigable by keeping them **boring and predictable**:

1. **Two homes only.** Reference docs (what the code *is*) go under
   `docs/` and `docs/reference/`. Project/process docs go under `docs/project/`.
   Don't invent new top-level doc folders without updating this index.
2. **One topic per file.** File names are `kebab-case` nouns. If a file grows
   past ~two screens or covers two topics, split it and add both to the Map above.
3. **Index every doc.** When you add or remove a doc, update the **Map** in this
   file in the same change. A doc not in the Map effectively doesn't exist.
4. **Reference ≠ history.** Reference docs describe **what is**, in the present
   tense, matching the code. Roadmap, progress, and rationale belong in
   `docs/project/`, not in reference docs.
5. **Stay in sync with code.** When you change code, update its reference section
   in the **same commit**. Each doc carries a "Status: current as of <date>
   (commit)" line — bump it when you materially change the doc.
6. **Don't duplicate the API schema.** The HTTP contract's source of truth is
   `src/openapi.rs` (`GET /openapi.json`). `http-api.md` explains and links it;
   it must not restate schemas that can drift.
7. **Link, don't copy.** Cross-reference with relative links instead of repeating
   content; each fact has one home.
8. **No secrets** in docs (no real keys, tokens, or private URLs).

For the **project** docs specifically, follow the stricter mutation rules in
[`project/README.md`](project/README.md) (status is edited in place; worklog and
decisions are append-only).

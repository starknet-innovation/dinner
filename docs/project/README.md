# Project management

> Purpose: how development of dinner is tracked, logged, and resumed. **Read this
> first** before picking up or logging work. The process is deliberately small —
> three living files — but follow it exactly so anyone (including a future you or
> an agent) can resume cold.

## The files and their roles

| File | What it is | Mutation rule |
|---|---|---|
| [`status.md`](status.md) | The board: done / in progress / backlog. The single source of truth for **what remains**. | Edited in place — keep it current. |
| [`worklog.md`](worklog.md) | Chronological log of work sessions: what changed, why, commits, next step. | **Append-only.** Never edit past entries. |
| [`decisions.md`](decisions.md) | Why the important/irreversible choices were made (ADR-lite). | **Append-only.** Supersede with a new entry, don't rewrite. |

If these three disagree, **`status.md` wins for "what's true now"**, and
`worklog.md`/`decisions.md` explain how it got there.

## How to pick up work (resume procedure)

Do this, in order, before writing any code:

1. Read this file.
2. Read [`status.md`](status.md) → take the top item under **In progress**, or if
   empty, the top of **Backlog**.
3. Read the **latest** [`worklog.md`](worklog.md) entry → that's exactly where the
   last session stopped and what it intended next.
4. Skim [`decisions.md`](decisions.md) for constraints that bound your task
   (e.g. "proving must be x86_64", "settings are IPC-only").
5. Read the relevant [code reference](../README.md) doc for the area you'll touch.

## How to log progress (end of every session)

Before you stop, do **both**:

1. **Append a worklog entry** using the template below.
2. **Update `status.md`**: move what you finished to Done (with commit), update
   In progress, add any newly-discovered work to Backlog.

Worklog entry template:

```markdown
## YYYY-MM-DD — <short title>

- **Did:** <what changed, in plain terms>
- **Why:** <the reason / what it unblocks>
- **Commits:** <hashes>
- **Verified:** <how you checked it — tests, smoke test, or "not built">
- **Next:** <the single most useful next step>
- **Notes/risks:** <anything a resumer must know>
```

## Definition of done (a task is "Done" when)

- Code compiles and is smoke-tested (or the gap is stated in the worklog).
- The matching [code reference](../README.md) doc is updated in the same change.
- `status.md` and `worklog.md` are updated.
- Committed (see conventions below).

## Conventions

- **Commits:** imperative subject; body explains what + why; reference the area.
  Include the `Co-Authored-By` trailer if produced with an assistant.
- **Status dates:** every doc carries a "Status: current as of <date> (commit)"
  line — bump it when you materially change the doc.
- **One change, one concern:** keep commits scoped; don't mix a feature with a
  docs reorg.
- **Decisions:** if you make a choice that's costly to reverse or that future
  work must respect, add a `decisions.md` entry — don't bury it in a commit.

## Scope note

dinner is a generic proving companion (not Hexposed-specific). Keep app-specific
concepts out of the core; they belong in the consuming app.

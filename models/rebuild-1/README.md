# An executable model of the kernel specification (draft 1)

A small state machine built from the first draft of the kernel specification alone, with a checker for the
properties of its §11 and an explorer that searches interleavings and faults.

## Run

```
uv run pytest -q            # everything: 128 tests, about 8 seconds
uv run python report.py     # every switch on and off with its trace, the H3 grid,
                            # the H2 counts, and 400 random walks (pass a number for more)
```

Python 3.13, the standard library, `pytest` and `hypothesis`. Nothing reads a clock, the
network or unseeded randomness.

## Shape

`step(state, event) -> state` in `kernel/machine.py` is pure and deterministic. An event is a
tuple: an act arriving at admission, a signal, a tick, one reaction of the courier, a step of
a runtime behind a door, a fault. Time is an input (`("tick", n)`).

| File | What it holds |
|---|---|
| `state.py` | the records, the ledger's fields and what lies outside it, the switches (`Cfg`) |
| `ledger.py` | entries, the hash chain, the id table, backup and restore |
| `holding.py` | **the one path for every hold**: `take`, `renew`, `end`, `fence` (§3) |
| `admit.py` | the six steps of §8.1; `take`, `release`, `hand`, `assign`, `revoke`, `rule` |
| `courier.py` | the level-triggered courier and its derived ids (§8.2) |
| `tasks.py`, `saying.py` | the task, its places and line; `send`, `answer`, `report`, ... (§4) |
| `doors.py`, `serving.py` | the door, the runtime, heads, cursors, the brief (§8.4) |
| `waiting.py` | gated acts and their pass, `--plan`/`--apply`, `witness`, `distinct_from` (§5, §6) |
| `reading.py` | the projection and a search index that lags (§8.3) |
| `props.py` | P1 to P14, the cap, the chain, clause 2, retries: checks on `(before, event, after)` |
| `fair.py` | a fair courier and fair runtimes run to quiescence: the bounded check of L1 |
| `explore.py` | breadth-first search with visited states, shortest trace; seeded walks |
| `scenarios.py`, `h1.py`, `h2.py`, `h3.py`, `h3_alt.py`, `alphabet.py` | the scenarios |

## Switches

`Cfg(C1=..., ..., C9=...)`: `True` is the specification's rule, `False` the flaw. `Cfg(H2=False)` drops the message kind. `fix_*` flags are the smallest fixes for the
errors found in the specification; all are `False` by default, so the default is the
literal specification. `mutate={...}` holds the deliberate mutations that give each property
its teeth.

## Conventions

- A generation of `None` on an act means "as just read". Stale reads are written explicitly.
- A retry after a lost reply is the same act event again, with the same id.
- The checker keeps a ghost history (every take ever made, in real order; what a turn truly
  showed) that a restore does not bring back. The plane never reads it.

See `RESULTS.md` for what was found.

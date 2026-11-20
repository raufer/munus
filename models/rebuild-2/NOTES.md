# NOTES (model of SPEC.md, version 2)

Run: `uv run pytest -q` (135 tests, about 35 s; it prints the walks and checked steps it explored).

## State (one space; `step(state, event) -> state` clones, then changes the clone)
- `kernel/state.py`: `gen` (kept apart from the backup), `rev`, `time`, `entries`, `ids`, roles, holds,
  lapsed places, the resource's largest tokens, signals, refusal counts, the backup, notices, and `x`:
  tasks, msgs, heads, cursors, sets, gated acts, clauses, kinds, records, budgets, costs, wakes.

## Events (time and every fault are events)
- `Act` (admission, §8.1, `kernel/admit.py`), `Tick`, `Courier` (a late courier is its absence),
  `Heartbeat`, `Cursor`, `Signal`, `DoorReply` (taken, refused, gone, none), `Crash`, `Outage`,
  `Backup`, `Restore` (also a failover that lost entries), `Show` (a token at a resource).
- A lost reply is the same `Act` sent again.

## Stages and files
1. `ledger.py`, `holds.py`, `acts_holds.py`, `step.py`, `props.py` (P1, P3, P7, P8, P10, P14)
2. `tasks.py`, `acts_say.py`, `acts_tasks.py`, `sets.py`, `events2.py`, `props2.py`
   (P1, P2, P4, P6, P8, P11, P12, P16; L1, L2, L3 in `liveness`)
3. `rules.py`, `records.py`, `budgets.py`, `props3.py` (P3 at the pass, P5, P13, P17, P18, P19)
4. `machine.py`, `props4.py` (P9, P15, L4); L5 by scenario in `tests/test_stage1_holds.py`
- `explore.py` (checked runs, every order, seeded walks, shrinking), `alphabets.py`, `world.py`.

## Switches (`world(fixes={...})`; off = the literal text)
- `p19_budget_less_used` (E1), `cost_capped` (E2), `detach_deadline` (E3), `none_runs_to_deadline` (E4),
  `pause_bounded` (E5), `witness_stays_out` (E6), `judged_never_gates_take` (E9).
- E7 (P7 across a restore) and E8 (P13's missing exception) are fixed in the checker, not in the model.

## Planted mistakes (`world(bugs={...})`), each caught by the property named
- P1 overfill, two_copies; P2 lose_custody; P3 dead_chain, skip_due, pass_unchecked; P4 double_end;
  P5 pass_twice, pass_after_expiry, pass_no_condition; P6 count_twice, count_late, close_twice,
  tell_copies; P7 dup_id; P8 time_back, early_end, early_expiry, restore_gen; P9 leak;
  P10 token_binding_only; P11 take_is_debt; P12 join_opens; P13 witness_is_performer;
  P14 ineligible; P15 claim_reads; P16 drop_joined; P17 judged_refuses; P18 belief_from_signal;
  P19 overspend; L4 no_wake.

## Where a finding's trace lives
- Tests named `test_E<n>_...` and `test_A<n>_...`; comments tagged `A<n>` or `E<n>` in `kernel/`.
- The findings themselves are in the final message: the harness refused to let this agent create
  `FINDINGS.md` ("Subagents should return findings as text, not write report files").

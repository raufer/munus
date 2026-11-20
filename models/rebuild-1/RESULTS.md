# Results

Run everything: `uv run pytest -q`. This file is written after each stage.

## Stage 1: the ledger and holding (done)

Built: entries with the fields of §1.1, the revision, the space's generation, time as an
input, the id table, the hash chain; one declaration form (§3.2) and one holding path
(`kernel/holding.py`: `take`, `renew`, `end`, `fence`); `take`, `release`, `hand`,
`assign`, `revoke`; a lapse, a term, the lock-delay, a cool-off; the token and a resource
outside the ledger that keeps the largest token it has seen; backup, restore, failover of
entries not yet durable, an outage longer than a lease.

Properties checked after every step: P1, P7, P8, P10, P14, the chain, and "an entry
answered ok is not lost by a failover" (§9 clause 2).

| Switch | On | Off: shortest trace found |
|---|---|---|
| C1 (claims) | P1 holds, exhaustive | P1: judge p1 `/a`; judge p2 `/a/b`; commit; commit |
| C3 | P10 holds, exhaustive | P10: tick 6; p2 takes `/a/b`; p2 shows token 1 (refused); p1 shows token 4 (accepted) |
| C4 (a hold) | P8 and P10 hold, exhaustive | P8: p1 releases; restore (revision 6 to 5). P10: release; p2 takes; restore; release; p3 takes with the same token; p3 shows; p2 shows and is accepted |
| C7 | P14 holds, exhaustive | P14: tick 5; p3 registers at p1's key |

Teeth (one mutation for each property, each caught): P1 `no_room`; P7 `no_id_lookup`;
P8 `lapse_early` and `time_back`; P10 = C3 off; P14 = C7 off; chain `break_chain`;
clause 2 `ack_early`.

Errors found so far (tests in `tests/test_errors.py`, each with its fix flag):

- **E1.** §8.1 resolves the author's binding (step 1) before it looks up the id (step 2).
  A `release` whose reply was lost is refused on retry though it landed. Fix: `fix_id_first`.
- **E2.** A token is the revision of the holder's own take (§3.3 rule 3), and a holder may
  be a seat (§3.4). When the seat's holder changes the token does not, so the resource
  accepts the former session after it has seen the successor. Fix: `fix_chain_token`.
- **E3.** P10 as written ("never accepts a former holder") cannot be kept by "keeps the
  largest token it has seen": a lapsed holder is accepted until a later holder shows a
  token. The model checks the form that the mechanism can keep.

## Stage 2: saying and owing (done)

Built: `send` (a message and one task in one step), the hand at a door (recorded before
the call), the door's replies (`taken`, `refused`, `gone`, lost, none), the take by a reply
or by any act, heads and the two cursors, a turn (`show`, acts, `endturn`), attention,
taking on (a report, a message about the task to its sender), `answer`, `report`, `cancel`,
`refuse`, `promise`, `post`, expiry, the one pause, set aside, the brief, a runtime that
crashes and comes back, a successor, retirement from storage.

Properties added: P2, P4, P11, P12, the cap, "a retry gets its recorded outcome", and L1 as
a bounded check: from every explored state a fair courier and fair runtimes are run to
quiescence, and every ending must have been truly shown in a turn at the sender's seat.

| Switch | On | Off: shortest trace found |
|---|---|---|
| C1 (cap) | the cap holds, exhaustive | 4 open tasks under a cap of 3: judge s3; judge s4; commit; commit |
| C4 (cursor) | cursors cut to the head, a brief handed | after the restore the cursor (1) points past the head (0): P8 |
| C5 (lost reply) | the retry gets its recorded outcome | the cap runs first and refuses the retry of s3 though it landed |
| C5 (retired) | the id outlives the task | retire; retry of s1: a second entry for one author and id (P7) |
| C6 | L1 holds with a crash at any point of the turn | pull; crash: the cursor was saved at take-in, the brief lists only what is open, the ending is never shown |

Teeth: P2 `lose_task`; P4 `end_twice`; P11 `take_is_debt`; P12 `send_two_tasks` and
`message_debt`; the cap = C1 off; L1 = C6 off.

More errors (tests in `tests/test_errors.py`):

- **E4.** P11 admits "a holder acted on it" or "its speaker promised it". §4.3 also takes a
  task on at admission under `assigns: at-once`. Fix: `fix_p11_assign` (a third case in P11).
- **E5.** A restore loses a task that was answered `ok`: it is neither open nor ended (P2,
  L1), and the brief of clause 4 lists what stands, not what was lost. The only fix is the
  sender's: send again under the same id.

## Stage 3: waiting, witnessing, reading (done)

Built: a gated act (by a rule, `--not-before`, `--plan` and `--apply`, `on_full: gate`), its
pass as the plane's entry with the act read again, its expiry; `witness` and a record;
`distinct_from`; "unverified until the record exists"; `revoke` of a gated act, of a grant
and of a principal since a revision; `grant`; the projection; a search index that lags.

Properties added: P3, P5, P9, P13.

| Switch | On | Off: shortest trace found |
|---|---|---|
| C2 | P3 holds, exhaustive | owner revokes p1; owner's record arrives; the pass: the send takes effect though p1 no longer holds the seat |
| C8 | P13 holds, exhaustive | p1 hands the task from K1 to its own K2; takes it there; completes it; witnesses it as K1: the record counts |
| C9 | P9 holds, exhaustive | the former grantee searches an index 20 revisions behind and is served the fact |

Teeth: P3 = C2 off; P5 `pass_twice` and `pass_late`; P9 = C9 off; P13 = C8 off.

## Stage 4: to more than one (done)

Built: a task with places and a closing line; `send --takers`; `ask` with its expected set,
the kind that counts, the line (`one`, a number, `majority`, `all`, `none`), a kind that
stops it, a default at the deadline with its quorum of shown, sealed answers; a later answer
that replaces; a late answer recorded and not counted; `amend` (a later deadline, one more
member); a send to a selection, planned, applied and opened one seat at a time.

Property added: P6. Teeth: `count_late`, `count_twice`. The grid of H3 is below.

## Found by the explorer and not by reading

- **E6.** `distinct_from` is judged when the record is made. A principal witnesses an open
  task, then takes and completes it: the task closes as verified by its own performer (P13).
  Found by a random walk. Fix: `fix_distinct_later`.
- **E7.** "After an interruption, every lease starts again" (§5) revives a hold that was dead
  by the clock with no end recorded (the courier may be late). If the place was retaken, two
  holds are live (P1). Found by a random walk, after a restore and after an outage. Fix:
  `fix_restart_live`.
- A task's places must stop existing when the task ends, or the one hold path lets a place
  of a closed task be taken (P4). The model retires the declaration at the close.

Random walks under the literal specification (300 walks of 100 events): RETRY fails in 53
(E1), P1 in 20 (E7), P13 in 8 (E6). With one fix off at a time: only that error's property
fails. With all fixes on: none, in 1,000 walks.

## The hypotheses

- **H1.** One path (`holding.py`) serves the twelve scenarios (`tests/test_h1.py`). It reads
  ten fields of §3.2 and needs six that the table does not list: `matcher`, `delay`, `under`,
  `eligible_holders_of`, `offer_confers`, `assigns`. Two listed fields are read by nothing:
  `carries`, `vacant`. The fixed settings of an earlier design cannot say three of the twelve: the stranger at an
  unattended key (eligibility), the engine that attends by prefix (a matcher on a
  registration), 5 of 20 units (a number of places on a claim).
- **H2.** P12 holds under both forms on every step of the five conversations. The message
  kind costs one fact for each thing said and no entries. Only it can say "a reply in the
  thread that takes on nothing": without a message kind, thirty sends that each reply to the
  last leave 29 tasks working.
- **H3.** P1, P2, P4, P6 hold at the five settings under the five disturbances (25
  exhaustive searches, 4,498 states). The same ask with one custodian for each task takes 3
  tasks and 10 entries against 1 and 4, two cancels by hand, and cannot record a late answer
  or replace an answer.

# Appendix: the output of `uv run python report.py 1000`

## The nine switches

### C1 claims
- on: holds; 5 states, 4 steps, depth 2, exhaustive
- off: P1 fails after 4 events (10 states searched): 2 live holds of edit at /a/b, places 1
```
  1. judge:p1: take(key=/a,role=edit) #p1-take-edit/a
  2. judge:p2: take(key=/a/b,role=edit) #p2-take-edit/a/b
  3. commit:p1: take(key=/a,role=edit) #p1-take-edit/a
  4. commit:p2: take(key=/a/b,role=edit) #p2-take-edit/a/b
```
### C1 the cap
- on: holds; 5 states, 4 steps, depth 2, exhaustive
- off: CAP fails after 4 events (10 states searched): 4 open tasks at desk/K2 under a cap of 3
```
  1. judge:p1 as desk/K1: send(to=desk/K2) #s3
  2. judge:p1 as desk/K1: send(to=desk/K2) #s4
  3. commit:p1 as desk/K1: send(to=desk/K2) #s3
  4. commit:p1 as desk/K1: send(to=desk/K2) #s4
```
### C2
- on: holds; 14 states, 13 steps, depth 4, exhaustive
- off: P3 fails after 3 events (7 states searched): the pass at revision 10 took effect; p1 no longer held edit//a
```
  1. own as owner/-: revoke(ground=removed,hid=3) #rv
  2. own as owner/-: witness(about=('gated', 7)) #ap
  3. react ('pass', 7)
```
### C3
- on: holds; 24 states, 36 steps, depth 5, exhaustive
- off: P10 fails after 4 events (20 states searched): the resource accepted take 4 ('edit', '/a', 'p1') after a later holder of an overlapping place had shown its token
```
  1. tick 6
  2. p2: take(key=/a/b,role=edit) #p2-take-edit/a/b
  3. token p2 edit /a/b
  4. token p1 edit /a
```
### C4 a hold, P10
- on: holds; 128 states, 220 steps, depth 8, exhaustive
- off: P10 fails after 7 events (122 states searched): the resource accepted take 2 ('edit', '/a', 'p2') after a later holder of an overlapping place had shown its token
```
  1. p1 as edit//a: release(key=/a,role=edit) #r1
  2. p2: take(key=/a,role=edit) #p2-take-edit/a
  3. restore
  4. p1 as edit//a: release(key=/a,role=edit) #r2
  5. p3: take(key=/a,role=edit) #p3-take-edit/a
  6. token p3 edit /a
  7. token p2 edit /a
```
### C4 a hold, P8
- on: holds; 128 states, 220 steps, depth 8, exhaustive
- off: P8 fails after 2 events (8 states searched): the revision went back: (1,6) to (1,5)
```
  1. p1 as edit//a: release(key=/a,role=edit) #r1
  2. restore
```
### C5 lost reply
- on: holds; 3 states, 2 steps, depth 2, exhaustive
- off: RETRY fails after 2 events (2 states searched): the retry of s3 got ('refused', 'cap') though its first attempt landed
```
  1. p1 as desk/K1: send(to=desk/K2) #s3
  2. p1 as desk/K1: send(to=desk/K2) #s3
```
### C5 retired task
- on: holds; 4 states, 4 steps, depth 2, exhaustive
- off: P7 fails after 2 events (4 states searched): two entries for author p1 and id s1
```
  1. retire 5
  2. p1 as desk/K1: send(to=desk/K2) #s1
```
### C6
- on: holds; 3 states, 2 steps, depth 2, exhaustive
- off: L fails after 2 events (3 states searched): the ending of task 5 (completed) was never shown at desk/K1
```
  1. pull p1 desk/K1
  2. crash p1
```
### C6 crash anywhere
- on: holds; 8 states, 7 steps, depth 4, exhaustive
- off: L fails after 1 events (5 states searched): the ending of task 5 (completed) was never shown at desk/K1
```
  1. crash p1
```
### C7
- on: holds; 6 states, 7 steps, depth 3, exhaustive
- off: P14 fails after 2 events (4 states searched): p3 holds desk/K1 and was not eligible when it took it
```
  1. tick 5
  2. p3: take(door=d3,key=K1,role=desk) #p3-take-deskK1
```
### C8
- on: holds; 5 states, 4 steps, depth 4, exhaustive
- off: P13 fails after 4 events (4 states searched): the record 9 counts, and its witness p1 held custody of task 6
```
  1. p1 as desk/K1: hand(role=T6,to=desk/K2) #h
  2. p1 as desk/K2: take(offer=True,role=T6) #t
  3. p1 as desk/K2: report(final=True,task=6) #r
  4. p1 as desk/K1: witness(about=('task', 6)) #w
```
### C9
- on: holds; 4 states, 4 steps, depth 2, exhaustive
- off: P9 fails after 1 events (1 states searched): desk/K2 was served [('fact', 4)], which it cannot see at this revision
```
  1. search p2 desk/K2
```

States explored over the switch scenarios: 537

## Faults on one tell (every property, and L1 from every state)

- fixes on, default: faults on one tell: 226 states, 401 steps, depth 10, exhaustive; violations: none
- literal, default: faults on one tell: 226 states, 401 steps, depth 10, exhaustive; violations: none
- fixes on, {'safe': True}: faults on one tell (repeat-safe door): 1226 states, 2313 steps, depth 15, exhaustive; violations: none
- literal, {'safe': True}: faults on one tell (repeat-safe door): 1226 states, 2313 steps, depth 15, exhaustive; violations: none
- fixes on, {'ticks': 2}: faults on one tell: 1114 states, 2455 steps, depth 13, exhaustive; violations: none
- literal, {'ticks': 2}: faults on one tell: 1114 states, 2455 steps, depth 13, exhaustive; violations: none
- fixes on, {'safe': True, 'ticks': 2}: faults on one tell (repeat-safe door): 6040 states, 14250 steps, depth 18, exhaustive; violations: none
- literal, {'safe': True, 'ticks': 2}: faults on one tell (repeat-safe door): 6040 states, 14250 steps, depth 18, exhaustive; violations: none

## H3 grid: (places, line) x disturbance

| Setting | cancel | late answer | replaced answer | release | silence |
|---|---|---|---|---|---|
| (1, all taken ended) | ok 33st: canceled/completed | ok 21st: completed | ok 21st: completed | ok 27st: completed/open | ok 6st: completed/expired |
| (2, all taken ended) | ok 33st: canceled/completed | ok 21st: completed | ok 21st: completed | ok 29st: completed | ok 6st: completed/expired |
| (all, one answer) | ok 47st: canceled/completed | ok 35st: completed | ok 35st: completed | ok 27st: completed | ok 6st: completed/expired |
| (all, all answers) | ok 65st: canceled/completed | ok 35st: completed/open | ok 35st: completed | ok 35st: open | ok 7st: expired/open |
| (5 members, 2 answers) | ok 1297st: canceled/completed | ok 1011st: completed | ok 1011st: completed | ok 627st: completed | ok 7st: expired/open |

States explored over the grid: 4498. P1, P2, P4, P6, P7, P12 and the chain after every event.

## H2 counts (facts / entries)

| Conversation | message kind | no message kind |
|---|---|---|
| a tell that is attended | 2 / 5 | 1 / 5 |
| a question and its answer | 3 / 5 | 2 / 5 |
| thirty turns: 15 sends, 15 answers | 45 / 75 | 30 / 75 |
| thirty turns: 30 sends, each about the last | 60 / 150 | 30 / 92, 29 left working |
| a send to five | 7 / 28 | 6 / 28 |
| a post read by five | 1 / 1 | 1 / 1 |

## H3: two realisations of (all, one answer), three members

- places and a line: {'tasks': 1, 'entries': 4, 'closed by': 'close', 'closed': True, 'late answer': 'late'}
- one custodian for each task: {'tasks': 3, 'entries': 10, 'closed by hand': 2, 'late answer': ('refused', 'closed'), 'replaced answer': ('refused', 'closed'), 'facts': 6}
## Random walks

1000 seeded walks of 100 events over the whole alphabet (faults included): 100000 events, 95399 distinct states, 18 properties after each, no violation (22s).


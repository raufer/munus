# FINDINGS

*The report of the implementer who rebuilt this model from `SPEC.md` (the kernel specification, version 2) and nothing else. Saved here by the coordinator from the implementer's final message, word for word: the implementer's own write of this file was refused by the harness. The coordinator ran the tests afterwards: 135 passed.*

## 1. What was built

`kernel/`, 23 files, 2,638 lines: state, ledger, admission in six steps, holds, tasks, sets, gates and clauses, records, budgets and guards, projection, wake, revoke, four property modules, `explore.py`, `alphabets.py`. `tests/`, 14 files, 1,274 lines: 135 tests, all pass. Exhaustive: 2,882 orders of two to six events. Walks: 3,680 seeded walks of 60 to 80 events. 227,631 steps, each followed by the checker. 31 planted mistakes, each caught by the property it breaks. 7 named switches (`world(fixes={...})`).

## 2. Ambiguities

| # | Where | What it does not say, or the two things it says | Chosen / alternative |
|---|---|---|---|
| A1 | §1.1 `revision` | Whether it restarts or resumes after a restore; how pairs are ordered | resumes at the backup's, generation first / continues |
| A2 | §1.2, §1.3 | A heartbeat "changes no fact" yet moves a lease's end; a generation advances when "its end" changes | no advance / advance |
| A3 | §2, §3.1, §3.4 | A binding is held "by a party", yet its holder is always an agent's seat; "and so on down" | chain of two holds / deeper |
| A4 | §3.1 `places` | Upper end counts units, lower end "holders" | units; lower end not modelled |
| A5 | §3.2 `delay` | "lapsed" is undefined: lease, term, revoke, restore | lease or term / every end but release |
| A6 | §3.2 `lease` | No default silence; "work under the hold" undefined; `extend` is not in §7's closed set | parameter; any admitted act under the hold; `extend` is an act |
| A7 | §3.3 | "incarnation" undefined: who makes it, what an equal one does. With equal ones two runtimes evict each other in turn (test) | integer, equal renews / equal refused |
| A8 | §3.3 rule 3 | Where places > 1 (footprint default `any`; a pool) "a token says nothing", yet the resource keeps the largest and refuses a live co-holder (tests) | literal |
| A9 | §3.3 rule 1, §4.4 | Only a hand or an assign makes a taker eligible; at a seat with no door the plane "tells". May an agent act on a task before the courier hands it? | telling is the offer; refused before the hand / allowed |
| A10 | §3.3 rule 4 | The source of a binding | it stays at the seat when the registration ends; the next principal there acts under it |
| A11 | §4.3 | A send about an open task by a party: does `to` matter | joins whatever `to` / only if `to` is the other party |
| A12 | §4.4, §7 | Signals are in the closed set of acts: does progress land a take or take on | no |
| A13 | §4.4 | Is the list of acts that take on closed | closed; `hand` and a take at an agent's seat do not |
| A14 | §4.5 | A task taken on whose holder ended is both `waiting` and `working` | `working` / `waiting` |
| A15 | §4.5 | The number of hands that sets aside; whether a hand after a release counts | 3; yes |
| A16 | §1.1, §4.6 | A cursor is a (generation, revision) pair, and a position against a head counter | head position / pair |
| A17 | §4.7, §6.3, P1 | "One principal, one copy": ever held (§6.3), or holds or completed (P1) | P1's |
| A18 | §4.7 | What crosses a line over copies; `majority` of what | every `completed`; of the copies |
| A19 | §4.7 | "the stated number", "the next party named": stated where | `quorum` parameter; `escalate` not modelled |
| A20 | §5, §4.5 | Refusal for "the sender's silence" is none of `declined`, `failed`, `gone` | a fourth reason / `declined` |
| A21 | §5 | "interruption" undefined; deadlines and terms during it; "starts again" | outage of the plane; whole silence restarts; they run on |
| A22 | §6.3 | Is the opening message "evidence about" its task; "descent through `source`" | no; not modelled |
| A23 | §6.4 | What a record below the floor does; whether one answerer is enough; a second record under a new id | stays gated, ends with `wait`; one; allowed |
| A24 | §6.4 rule 3 | After `escalate` "waits once more" | the act ends |
| A25 | §6.5, §8.1 | "A refusal carries ... the fix" vs "never what it says"; may it be in `log` | code and name only; yes |
| A26 | §6.6 | A field lists its readers when declared, and a reader must name a declared field: circular | readers stated, not checked |
| A27 | §6.7 | "unattended" and "share" undefined; the effect past 100 gated, and of the pair budget | open and not taken on; the cap; pair budget refuses |
| A28 | §1.1, §8.1 | "A refused act changed nothing" vs step 4 recording ends first | the plane's entries stay / dropped |
| A29 | §8.1 step 4 | Is the author's own chain among "the facts the act names" | yes / no, and then P3 fails under a late courier |
| A30 | §8.1 step 5 | How refuse, gate and log combine | refuse over gate over log / first by layer |
| A31 | §8.4 rule 2 | Does "unless another door attends" cover `refused` | both |
| A32 | §9.4 | Delay after a restore; a re-made act that names a lost fact | none; refused |
| A33 | §8.3, P15 | "reader": a principal or a party. A holder sees what is owed to its seat, which is neither `carries` nor `listed` | principal; allowed |
| A34 | §10 | "its holds": a binding is a seat's. Nothing bars a revoked principal from taking again (test) | registrations end, bindings stay; it may |
| A35 | §4.4, §3.2 | "owes only by its own act" vs `assigns: at-once` | duty at once, custody on take |
| A36 | §1.3, §4.7 | `wait` is a signal, and an act that names a message | not modelled |
| A37 | §4.7 | The default of `rest` | `cancel` |
| A38 | §4.7 | A cancel of a root: the set's ending | `canceled`, a third way |
| A39 | §1.5, §10 | Who records on `money` and `tokens`; who may name a parent | anyone; the parent's address |
| A40 | §8.4, §3.2 | `gone` ends the task; a lapsed registration leaves it waiting | literal |
| A41 | §3.3, P10 | When a token is "issued": at a take, or to each runtime | at a take |
| A42 | §8.2 | What a derived id derives from; a repeated hand needs a count | kind, fact, generation or count |
| A43 | §5 | Default expiry of a wait; order of a gate's queue | parameter; by revision |
| A44 | §4.3 | A question while one is open; does asking advance the generation | replaces the time; no |
| A45 | §4.2 | A promise: owed to whom, held by whom, what when its author's hold ends | its `to`; its author; stays `working`, with the plane |
| A46 | §3.3 | A seat taking again a binding it holds | refused / renews |
| A47 | §1.1 | A clock input behind the ledger's time | clamped / refused |
| A48 | §4.5 | What happens to a task set aside | it expires at its deadline |
| A49 | §4.1 | A message `about` a fact that does not exist | refused / about nothing |
| A50 | §8.1 step 2 | A retry of a gated act that has since passed | `gated` / its present state |

Words used and never defined: incarnation, lapse, interruption, unattended, share, work (under a hold), canonical form, notice period (its length), sanction, legal hold, offer (the act that makes one for a seat), settles, missing, collision.

## 3. Errors

**E1.** Text: §1.5 "What it has *left* is the budget less both. A child must never be given more than its parent has left"; P19 "what a task's open children were given never exceeds what the task has left". Breaks P19. Trace (2 events, found by walks): `send(budget tokens 4)` opens task 1; `send(parent 1, budget tokens 3)` is admitted, since 3 ≤ 4. Now 3 is allotted, 1 is left, and 3 > 1. Fix: P19 compares with the budget less what is used. Switch `p19_budget_less_used`.

**E2.** Text: §1.5 "A cost is an amount on a meter. It is written as a record, by a party that the meter names"; §6.7 spend, "no line until an owner sets one". Breaks P19 under either reading. Trace (2 events): `send(budget tokens 4)`; `cost(task 1, tokens 5)` is admitted. Left is −1, and 0 > −1. Fix: a cost above what the task has left is refused. Switch `cost_capped`.

**E3.** Text: §4.7 "`detach` leaves each to an ending of its own" and "A copy has no deadline of its own under a line, and never outlives its set". Breaks L1, and §4.2 "Every task has a deadline". Trace: `send(to desk/1, copies 2, line one, rest detach)`; a holder answers copy 1; the set closes `completed`; copy 2 is open, has no deadline and never ends. Fix: a detached copy takes the set's deadline. Switch `detach_deadline`.

**E4.** Text: §4.7 "`none`, which closes on no number, so that the set runs to its deadline" and "as soon as every copy has ended with the line unmet, it ends `expired`". Breaks P8, "No end is recorded before its time" (§4.5: `expired` is "its deadline passed"). Trace (3 events, found by walks): `send(copies 2, line none, deadline 30)`; copy 1 ends; copy 2 ends; the set ends `expired` at once. Fix: under `none` the set waits for its deadline. Switch `none_runs_to_deadline`. Under the other lines the same early end is still named `expired`.

**E5.** Text: §4.3 "its own deadline does not run until the sender's next message about the task, or that time". Nothing bounds that time. Breaks L1 by repetition, and §5 "a deadline, the party owed, by `amend`". Trace: `send(deadline 10)`; hand; the custodian sends `about` it with `reply_by 10000`; at 9,999 the task is open. Fix: questions stop the clock for at most the task's own length. Switch `pause_bounded`.

**E6.** Text: §6.3 "a record already made stops counting in the step in which its witness's principal does either". Breaks P13 ("before the record or after") or P4 ("a closed task never changes"). Trace (5 events): `send(witness required)`; hand; `answer`, which is gated and reads `unverified`; `witness` by j, and the task ends `completed`; j sends a message about the task. j has supplied evidence about it, its record counted, and the task stays closed. Fix: evidence about a closed task from the principal whose record closed it is refused. Switch `witness_stays_out`. Alternative: P13 runs until the thing ends.

**E7.** Text: P7 "a retry of an act that landed returns what was recorded"; §9 clause 4 "an author makes again, under their ids, the acts it made after it". Breaks P7. Trace: `Backup`; `register(id a-1)` admitted; `Restore`; `register(id a-1)` is admitted again, as a new entry of generation 2. Fix: P7 holds "within one generation", as P2 and L1 say. Applied in the checker; no switch.

**E8.** Text: P13 "No record counts where its witness's principal ... supplied evidence about it"; §1.2, a record is evidence; §6.3 "A witness's own earlier records about a thing are no evidence against it". Breaks P13 as written, for every record: a record is its witness's evidence about the thing. Fix: P13 excepts the witness's own records. Applied in the checker; no switch.

**E9.** Text: §6.4 rule 1 "Its effect is `gate`, `log`, or an objective's consequence"; P17 "No hold begins ... by a judged record". Breaks P17's second sentence. Trace: a judged clause on `take`, raised to `enforce`; `take(file/x)` is gated; the judge records 0.9; the take passes and the hold begins in that step. Fix: a judged clause never gates a `take`. Switch `judged_never_gates_take`. Alternative: P17 says "that would not begin without it".

## 4. The properties

| | Checked how | Result |
|---|---|---|
| P1 | walks, every order, scenario | holds |
| P2 | walks with restores | holds within a generation |
| P3 | walks, at admission and at the pass | holds |
| P4 | walks, every order | holds; conflicts with P13 (E6) |
| P5 | walks, scenario | holds |
| P6 | walks, every order over three lines | holds |
| P7 | walks | holds within a generation; fails across a restore (E7) |
| P8 | walks | fails literally under `none` (E4); otherwise holds |
| P9 | walks, scenario | holds; the checker shares the model's reading of the envelope |
| P10 | walks, scenario | holds where places = 1 (A8) |
| P11 | walks | holds |
| P12 | walks | holds |
| P13 | walks | fails literally (E6); its text is also E8 |
| P14 | walks | holds; judged at the take only |
| P15 | walks, scenario | holds under A33 |
| P16 | walks, as "served, or in the brief" | holds |
| P17 | counterfactual step on walks; scenario | first sentence holds; second fails literally (E9) |
| P18 | walks, scenario | holds; no replay was built |
| P19 | walks | fails literally (E1), and under its fix by E2 |
| L1 | bounded, at the end of each walk | fails literally (E3, E5); holds with the fixes |
| L2 | bounded | holds; no planted mistake |
| L3 | bounded | holds; no planted mistake |
| L4 | after each courier pass | holds |
| L5 | scenario | holds if incarnations differ (A7) |

## 5. What the model does not cover

CEL and its type check. Measures beyond counts. More than one layer, conventions, commitments, `freeze`. Protocols, enactments, `open`. Selections, scopes as parties, guests and other spaces. `grant`, `watch`, `redact`, `amend` as an offer. `appoint`, `confirm`, `lot`, `cooloff`, `removable`, `crossings`, notice periods, the lower end of `places`. The guards hops, rate, repeats, spend, and the 100 gated. Storage life and legal hold. The Signer, receipts, and checking the hash chain. The age of the authorization seam's answer. A failover that loses n entries (modelled as a restore). `escalate` on a set. The courier's rate limit. `reveal` other than a sealed answer. A replay from entries. Ran out of time for: walks with leases on in stages 2 to 4, and planted mistakes for L2, L3 and L5.

## 6. Judgement

No. Two teams would build the same ledger, ids, holds, endings and judged-record rules, where the text is exact. They would differ on about fifty points where a word is undefined or a default is missing. On budgets, set closing and distinct parties the text breaks its own properties, and an implementer cannot choose for the author. With those nine decided, the text is close: the model with the switches on holds every property.

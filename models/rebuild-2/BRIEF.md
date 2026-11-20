# Brief: build a model of the kernel from its specification, and report what the text does not say

You are an implementer who has been handed one document, `SPEC.md` in this folder, and nothing else. Your job is to find out whether that text says what to build. You do it by building a small executable model of it and reporting every place where the text was silent, said two things, or was wrong.

## How to work here: short steps only

Long single responses are being lost on this machine's network: a response that runs for more than about three minutes is cut and retried from nothing, and an earlier attempt at this brief produced nothing for that reason. So:

- **Never plan or write the whole model in one response.** After reading the text, write a file `NOTES.md` of at most 40 lines (the state you will keep, the events, the stage order), and then build.
- **One small thing per response:** one file of at most about 120 lines, or one edit, or one command. Add to a file with further edits rather than writing a long file at once.
- **Think briefly before each step.** If a question about the text needs long thought, write it into `FINDINGS.md` as an ambiguity, choose the reading that changes least, and go on.
- Read `SPEC.md` in three or four parts (by line range) rather than all at once, and note findings as you read.

## What you may read, and what you may not

- Read `SPEC.md`, all of it, first. It is the only description of the system you are given.
- **Open no other file outside this folder.** Nothing else on this machine, no other folder of its projects, no notes, no earlier models, no reports. If the text leaves something unsaid, that is a finding: write it down, choose the reading that changes least, and go on. Do not go looking for the answer.
- No web access. Start no other agents. Change no file outside this folder.

## What to build

A pure state machine, in Python (use `uv`: `uv init --bare`, `uv add --dev pytest`, `uv run pytest -q`). `step(state, event) -> state`. Time is an input. Every fault is an event: a lost reply, a crash of a runtime, a courier that is late, an outage, a backup and a restore. Keep it small: a world of a few principals and a few seats is enough.

Build in four stages, and **write `FINDINGS.md` as you go, after each stage**, so that a stop at any moment loses little.

1. **The ledger and holding** (§1, §2, §3): entries, the space's generation, the revision, ids, signals; roles and seats; a registration, a binding and custody under the six rules; regions and units; leases, terms, the delay; tokens and a resource that keeps the largest it has seen; a backup and a restore.
2. **Saying and owing** (§4): the message and the task; joining; custody that is not debt, at an agent's seat and at a seat that parties hold; endings, positions and milestones; heads, cursors and the brief; copies and a line; an ask.
3. **Waiting and rules** (§5, §6): a gated act and its pass; measures and lines; `distinct_from`; judged records with their four rules; meters and budgets; declared names, with candidates on a miss, the reader check and a field required from an epoch; a confidential clause; and of the default guards at least the cap on open tasks and the budget for a pair.
4. **The machine** (§8, §9, §10): the six steps of admission; the courier's reactions; the seven rules of the door; an outage longer than a lease; a restore; revoking a principal.

For each stage:

- write tests for what the text says must happen;
- write a checker that evaluates, after every step, each property of §11 that the stage makes checkable (P1 to P19; and L1 to L5 as bounded checks from the states you reach);
- explore: exhaustively where the scenario is small (every order of a handful of events), and by seeded random walks over the whole alphabet of events otherwise;
- for each property, plant one deliberate mistake in the model and confirm that the checker catches it. A checker that cannot fail proves nothing.

Follow the text **literally** by default. Where the literal text breaks one of its own properties, keep the literal behaviour as the default, add a named switch that turns your fix on, and report it as an error with the shortest trace you found.

## What to report: `FINDINGS.md`, at most 3,500 words

1. **What was built:** files, lines, tests, states explored, walks run. One short paragraph.
2. **Ambiguities,** as a table: `A1, A2, …` | where in the text (section and sentence) | what it does not say, or the two things it says | what you chose, and the alternative. Include words that the text uses and never defines.
3. **Errors,** each with: `E1, E2, …`; the sentence of the text; the property it breaks; the shortest trace, event by event; your fix, and the name of its switch.
4. **The properties,** as a table: P1 to P19 and L1 to L5 | checked how (exhaustive, walk, scenario, or not checked and why) | result.
5. **What the model does not cover,** and what you ran out of time for.
6. **Your judgement,** in five sentences at most: could two teams build the same system from this text?

Be exact and plain: short sentences, the text's own words, and no praise. A finding that is a matter of taste is not a finding.

## Time

Aim to finish in about 75 minutes of work. Stages 1 and 2 matter most, then the judged records and the budgets of stage 3. If you are running long, stop building, make sure `uv run pytest -q` passes, and finish `FINDINGS.md`.

## Your final message

In at most 300 words: how many ambiguities and errors, the three errors that matter most with one line each, which properties you could not check, and your judgement.

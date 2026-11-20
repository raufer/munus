# Python: the models

The Python on `main` is the three models under `models/`. `models/AGENTS.md`
holds their rules and their words.
This file says how a change to a model is written. No linter of Python style
runs here: a model is held by its own tests, which `verify` runs as one stage
for each model.

## Run everything through `uv`

A model is a `uv` project of its own (`models/AGENTS.md`). Run its code and
its tests from its folder, through `uv run`:

```sh
(cd models/reference && uv run pytest -q)
```

`uv run` is the one way to run anything in a model: never the system's
Python, and never a package installed beside the lock.

## Every file opens the same way

```python
# SPDX-License-Identifier: Apache-2.0
"""The state of one space, and the switches that turn a rule of the contract off.
```

Read `models/reference/kernel/world.py`: the licence line, then a docstring
whose first line is one sentence that says what the module holds.

## A model is a pure state machine

- **An event returns a new state, and time is an input.** Read
  `models/reference/kernel/world.py`: every event returns a new `World`.
- **Randomness is seeded,** so that a trace repeats. Read `walk` in
  `models/reference/kernel/explore.py`: it takes `seed` and draws from
  `random.Random(seed)` alone.
- **A rule that can be turned off is a switch,** one entry of `SWITCHES` in
  `models/reference/kernel/world.py`, its comment naming the rule it is. The
  rule is `True`.
- **A property cites its number in the specification,** P1 to P19 and L1 to
  L5 (§11), so that a failure names the property it breaks.

## Words

The words are the specification's, with the meanings that `models/AGENTS.md`
gives: a *switch*, never a flag; a *deliberate mistake*, never a mutation or a
planted mistake.

## Tests of a model

`writing-tests` says how a model's tests are written and what `verify` holds
of them, in [its reference on changing tests](../../writing-tests/references/changing-tests.md).

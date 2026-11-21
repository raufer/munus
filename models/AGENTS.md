The three executable models of the kernel, in Python: the oracle that the code is tested against.
A member outside the Rust workspace. It imports nothing of the workspace, and nothing imports it.

## Rules

- **A change to the kernel lands here first,** in the same pull request as the specification, because the models are what the code is checked against.
- **A model is a pure state machine: time is an input, and randomness is seeded,** so that every trace it finds repeats.
- **Each model is its own `uv` project, with its own lock, and no model imports another,** so that each stands as built.
- **A checker is shown to fail:** each model plants deliberate mistakes, and its tests catch them, because a checker that cannot fail proves nothing.
- **A switch is tested on both sides:** a test shows the property holding on one side and failing on the other, so that each rule is seen to matter.
- **The conformance kit's vectors are recorded from `reference/`'s suite, never written by hand,** so that each is what the model observed: `reference/record/` records every test it can into `../spec/vectors/` and lists every test, with its vectors or why it has none, in `../spec/recorded.json`. The tests of `reference/tests/test_vectors.py` hold them: each vector replays through the surface, by a comparison that is shown to find each kind of difference; the report accounts for every test and each vector's steps; and every section of the text is carried by a vector or marked. They do not catch a test whose steps changed while its old vector still replays, nor a case of a parametrised test whose row is gone: record again after any change to the suite. `reference/record/walk.py` walks the model from a seed one step at a time, for the replayer's walk of the model and the kernel, which may withdraw a step (`../docs/kit.md`).

## Map

- `reference/`: a reference model of the kernel specification (version 6), by its author. It runs, through one surface, every rule that the text does not mark `[awaits the model]`, and it writes the text's generated tables (`reference/tables/`) and the conformance kit's vectors (`reference/record/`).
- `rebuild-1/`: an executable model of the kernel specification (draft 1), built from that text alone.
- `rebuild-2/`: an executable model of the kernel of `SPEC.md` (version 2): a pure state machine, built from that text alone.

## Language

Owns:

- **model**: an executable state machine built from the specification, with a checker for its properties (§11).
- **rebuild**: a model built by an implementer who was given the specification's text and nothing else.
- **switch**: a named setting that turns one rule of the specification on or off.
- **the literal text**: the specification read as it is written, which is each rebuild's default.
- **deliberate mistake**: a fault planted in a model to show that a property's checker catches it.
- **walk**: a seeded random walk over the whole alphabet of events, with every property checked after each step.

Synonyms to avoid: mutation, teeth and planted mistake, for deliberate mistake (planted belongs to the specification's planted case, §6.4); flag, for switch.

## Commands

```sh
(cd reference && uv run pytest -q)          # about 30 seconds
(cd rebuild-1 && uv run pytest -q)
(cd rebuild-2 && uv run pytest -q)          # about 30 seconds
(cd rebuild-1 && uv run python report.py)   # every switch on and off, with its trace
(cd reference && uv run python tables/write.py)   # writes the text's generated tables again
(cd reference && uv run python record/record.py)  # records the kit's vectors and their report again, about 3 minutes
```

## Pointers

- [The kernel specification](../docs/spec/kernel.md), §11 for the properties

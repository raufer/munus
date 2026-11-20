# SPDX-License-Identifier: Apache-2.0
"""Exploration: run events with the checker after every step; every order of a handful of
events; seeded random walks over an alphabet of events."""
from __future__ import annotations

import itertools
import random

from .props import check
from .state import State
from .step import step


def checked(s: State, events) -> tuple:
    """Returns (last state, None) or (state, (index, event, violations)) at the first violation."""
    for i, ev in enumerate(events):
        after = step(s, ev)
        bad = check(s, ev, after)
        if bad:
            return after, (i, ev, bad)
        s = after
    return s, None


def orders(s: State, events, prefix=()) -> tuple:
    """Every order of `events` after `prefix`. Returns (states reached, first violation)."""
    s, bad = checked(s, prefix)
    assert bad is None, bad
    seen, steps = set(), 0
    for perm in itertools.permutations(events):
        end, bad = checked(s, perm)
        steps += len(perm)
        if bad:
            return steps, (perm, bad)
        seen.add(fingerprint(end))
    return len(seen), None


def fingerprint(s: State) -> tuple:
    holds = tuple((h.hid, h.holder, h.gen, h.ended) for h in s.holds.values())
    tasks = tuple(sorted((k, repr(v)) for k, v in s.x.get("tasks", {}).items()))
    return (s.gen, s.rev, s.time, holds, tasks)


def walk(s: State, alphabet, seed: int, length: int) -> tuple:
    """A seeded random walk. `alphabet(state, rng)` returns the next event."""
    rng, trace = random.Random(seed), []
    for _ in range(length):
        ev = alphabet(s, rng)
        after = step(s, ev)
        trace.append(ev)
        bad = check(s, ev, after)
        if bad:
            return after, (trace, bad)
        s = after
    return s, None


def shortest(s: State, alphabet, seeds, length: int):
    """The shortest violating trace over many seeds, then shrunk by dropping events."""
    best = None
    for seed in seeds:
        _, bad = walk(s, alphabet, seed, length)
        if bad and (best is None or len(bad[0]) < len(best[0])):
            best = bad
    if best is None:
        return None
    trace, names = list(best[0]), {b.split(":")[0] for b in best[1]}
    i = 0
    while i < len(trace):
        cut = trace[:i] + trace[i + 1:]
        _, bad = checked(s, cut)
        if bad and names & {b.split(":")[0] for b in bad[2]}:
            trace = cut[:bad[0] + 1]
            i = 0
        else:
            i += 1
    return trace, checked(s, trace)[1][2]

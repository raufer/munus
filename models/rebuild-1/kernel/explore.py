# SPDX-License-Identifier: Apache-2.0
"""The explorer: a bounded exhaustive search over interleavings, and random walks.

A scenario gives each actor a script (its events, in order) and names the free
events that may happen at any time (ticks, the courier's reactions, faults),
each with a budget. The search is breadth-first with visited states remembered,
so the first trace found to a violation is a shortest one.
"""
from __future__ import annotations

import random
from collections import deque
from dataclasses import dataclass, field
from typing import Callable

from .courier import due
from .ledger import Act
from .machine import Disabled, step
from .props import check
from .state import State


@dataclass
class Scenario:
    name: str
    init: State
    scripts: dict = field(default_factory=dict)       # actor -> [event, ...]
    free: Callable | None = None                      # state -> [event, ...]
    budget: dict = field(default_factory=dict)        # kind of free event -> how many
    props: tuple | None = None                        # which properties; None = all
    final: Callable | None = None                     # state -> message | None, at the end
    reactions: bool = True                            # the courier's due reactions are free
    eager: bool = False                               # the courier is never late
    collect: Callable | None = None                   # state -> what to note at the end


@dataclass
class Report:
    name: str
    states: int = 0
    edges: int = 0
    depth: int = 0
    complete: bool = True
    violations: dict = field(default_factory=dict)    # property -> (message, trace)
    outcomes: set = field(default_factory=set)        # what `collect` saw at the ends

    def ok(self) -> bool:
        return not self.violations

    def line(self) -> str:
        v = ", ".join(sorted(self.violations)) or "none"
        return (f"{self.name}: {self.states} states, {self.edges} steps, depth {self.depth}, "
                f"{'exhaustive' if self.complete else 'cut off'}; violations: {v}")


def fmt(ev: tuple) -> str:
    if ev[0] in ("act", "judge", "commit") and isinstance(ev[1], Act):
        a = ev[1]
        args = ",".join(f"{k}={getattr(v, 'name', v)}" for k, v in a.args)
        how = f" as {a.as_seat}" if a.as_seat else ""
        how += f" in {a.cap}" if a.cap else ""
        how += f" wait={a.wait}" if a.wait else ""
        pre = "" if ev[0] == "act" else ev[0] + ":"
        return f"{pre}{a.p}{how}: {a.verb}({args}) #{a.id}"
    return " ".join(str(x) for x in ev)


def show(trace: list) -> str:
    return "\n".join(f"  {i + 1}. {fmt(ev)}" for i, ev in enumerate(trace))


def _moves(sc: Scenario, s: State, pcs: tuple, used: tuple, kinds: tuple):
    actors = sorted(sc.scripts)
    if sc.eager and due(s):
        yield ("courier",), pcs, used
        return
    for i, name in enumerate(actors):
        if pcs[i] < len(sc.scripts[name]):
            yield sc.scripts[name][pcs[i]], pcs[:i] + (pcs[i] + 1,) + pcs[i + 1:], used
    if sc.reactions and not sc.eager:
        for r in due(s):
            yield ("react", r), pcs, used
    if sc.free is not None:
        for ev in sc.free(s):
            k = kinds.index(ev[0])
            if used[k] < sc.budget[ev[0]]:
                yield ev, pcs, used[:k] + (used[k] + 1,) + used[k + 1:]


def explore(sc: Scenario, max_states: int = 300_000, max_depth: int = 60,
            stop_first: bool = True) -> Report:
    rep = Report(sc.name)
    kinds = tuple(sorted(sc.budget))
    start = (sc.init, tuple(0 for _ in sc.scripts), tuple(0 for _ in kinds))
    nodes = [(None, None)]                 # index -> (parent index, event)
    seen = {(start[0].key(), start[1], start[2]): 0}
    queue = deque([(start, 0, 0)])

    def trace(i: int, last=None) -> list:
        out = [] if last is None else [last]
        while nodes[i][0] is not None:
            out.append(nodes[i][1])
            i = nodes[i][0]
        return out[::-1]

    while queue:
        (s, pcs, used), i, depth = queue.popleft()
        rep.depth = max(rep.depth, depth)
        at_end = all(pcs[j] == len(sc.scripts[n]) for j, n in enumerate(sorted(sc.scripts)))
        if sc.collect is not None and at_end:
            rep.outcomes.add(sc.collect(s))
        if sc.final is not None:        # liveness is checked from every state reached
            msg = sc.final(s)
            if msg and "L" not in rep.violations:
                rep.violations["L"] = (msg, trace(i))
                if stop_first:
                    break
        if depth >= max_depth:
            rep.complete = False
            continue
        for ev, pcs2, used2 in _moves(sc, s, pcs, used, kinds):
            try:
                t = step(s, ev)
            except Disabled:
                continue
            rep.edges += 1
            bad = check(s, ev, t, sc.props)
            for name, msg in bad:
                if name not in rep.violations:
                    rep.violations[name] = (msg, trace(i, ev))
            if bad:
                if stop_first:
                    rep.states = len(seen)
                    return rep
                continue                    # do not search past a violation
            k = (t.key(), pcs2, used2)
            if k in seen:
                continue
            if len(seen) >= max_states:
                rep.complete = False
                continue
            seen[k] = len(nodes)
            nodes.append((i, ev))
            queue.append(((t, pcs2, used2), len(nodes) - 1, depth + 1))
    rep.states = len(seen)
    return rep


def walk(init: State, alphabet: Callable, steps: int, seed: int, props=None):
    """One seeded random walk over the alphabet. Returns (steps taken, violation, trace)."""
    rng = random.Random(seed)
    s, done = init, []
    for _ in range(steps):
        evs = alphabet(s, rng)
        rng.shuffle(evs)
        for ev in evs:
            try:
                t = step(s, ev)
            except Disabled:
                continue
            bad = check(s, ev, t, props)
            done.append(ev)
            if bad:
                return len(done), bad[0], done
            s = t
            break
        else:
            break
    return len(done), None, done


def walks(init: State, alphabet: Callable, n: int, steps: int, seed: int = 0, props=None):
    """``n`` walks. Returns (total steps, distinct states are not counted, first violation)."""
    total = 0
    for i in range(n):
        k, bad, tr = walk(init, alphabet, steps, seed + i, props)
        total += k
        if bad:
            return total, (bad, tr)
    return total, None

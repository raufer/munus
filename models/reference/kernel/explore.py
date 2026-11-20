# SPDX-License-Identifier: Apache-2.0
"""A bounded exhaustive search over interleavings, and seeded random walks."""
import random

from .world import Refused


def _apply(fn, w):
    out = fn(w)
    return out[0] if isinstance(out, tuple) else out


def explore(start, events, check, depth):
    """`events(w)` gives the (label, fn) pairs enabled in w. Returns the shortest trace to a violation, if any."""
    seen, frontier, states = {start.key()}, [(start, [])], 1
    for _ in range(depth):
        nxt = []
        for w, trace in frontier:
            for label, fn in events(w):
                try:
                    w2 = _apply(fn, w)
                except Refused:
                    continue
                bad = check(w2)
                if bad:
                    return dict(violations=bad, trace=trace + [label], states=states)
                k = w2.key()
                if k not in seen:
                    seen.add(k)
                    states += 1
                    nxt.append((w2, trace + [label]))
        frontier = nxt
    return dict(violations=[], trace=None, states=states)


def walk(start, events, check, steps, seed):
    rng, w, trace = random.Random(seed), start, []
    for _ in range(steps):
        options = events(w)
        if not options:
            break
        label, fn = rng.choice(options)
        try:
            w = _apply(fn, w)
        except Refused:
            continue
        trace.append(label)
        bad = check(w)
        if bad:
            return dict(violations=bad, trace=trace)
    return dict(violations=[], trace=None)

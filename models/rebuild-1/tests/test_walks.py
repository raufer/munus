# SPDX-License-Identifier: Apache-2.0
"""Seeded random walks over the whole alphabet, faults included, with every property
checked after every event. The rules of the specification are on and E1, E2, E4 are fixed."""
from hypothesis import given, settings
from hypothesis import strategies as st

from kernel.alphabet import alphabet, events, start
from kernel.explore import show, walks
from kernel.machine import Disabled, step
from kernel.props import check


def test_random_walks_hold_every_property():
    total, bad = walks(start(), alphabet, n=150, steps=80, seed=1)
    assert bad is None, f"{bad[0]}\n{show(bad[1])}"
    assert total > 5000


def test_random_walks_with_a_witness_rule():
    total, bad = walks(start(witness_rule=True), alphabet, n=60, steps=80, seed=500)
    assert bad is None, f"{bad[0]}\n{show(bad[1])}"


@settings(max_examples=120, deadline=None)
@given(st.lists(st.integers(0, 10**6), max_size=60))
def test_hypothesis_drives_the_alphabet(choices):
    s = start()
    it = iter(choices)
    for c in choices:
        evs = events(s, lambda n: next(it, c) % n)
        ev = evs[c % len(evs)]
        try:
            t = step(s, ev)
        except Disabled:
            continue
        assert check(s, ev, t) == [], ev
        s = t

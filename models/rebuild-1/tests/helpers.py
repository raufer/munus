# SPDX-License-Identifier: Apache-2.0
"""What the tests share: run a scenario, and say what was found."""
from kernel.explore import explore, show

SEEN = []   # (name, on/off, report) for RESULTS.md


def holds(sc, **kw):
    rep = explore(sc, **kw)
    assert rep.ok(), f"{sc.name}: {list(rep.violations.items())[0][0]} fails:\n" + show(
        list(rep.violations.values())[0][1])
    assert rep.complete, f"{sc.name}: the search was cut off at {rep.states} states"
    SEEN.append((sc.name, "holds", rep))
    return rep


def caught(sc, prop, **kw):
    rep = explore(sc, **kw)
    assert prop in rep.violations, f"{sc.name}: expected {prop} to fail; {rep.line()}"
    SEEN.append((sc.name, f"{prop} fails", rep))
    return rep.violations[prop]

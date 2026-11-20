# SPDX-License-Identifier: Apache-2.0
"""Stage 3: planted mistakes are caught by P3, P5, P13, P17, P18, P19; seeded walks."""
import pytest

import kernel.props2  # noqa: F401
import kernel.props3  # noqa: F401
from kernel import Client, Courier, Role, Signal, Tick, run, world
from kernel.alphabets import stage3
from kernel.explore import checked, shortest, walk
from kernel.props2 import liveness

FIXES = {"detach_deadline", "none_runs_to_deadline", "p19_budget_less_used", "cost_capped", "witness_stays_out"}
PLANTED = (("case-yes", "holds"), ("case-no", "not"))


def start(fixes=(), bugs=(), effect="gate"):
    a, b, c, j, root = (Client(p) for p in ("a", "b", "c", "j", "root"))
    own = lambda **args: root("rule", capacity="owner/space", **args)  # noqa: E731
    s = world(fixes=fixes, bugs=bugs, agent=Role("agent", lease=None), desk=Role("desk", kind="role", hi=3, carries=frozenset({"witness"})))
    s.x.update(cap=4, pair_limit=12)
    s = run(s, *[x.register() for x in (a, b, c, j, root)], root("take", seat="owner/space"), j("take", seat="desk/9"),
            b("take", seat="desk/1"), c("take", seat="desk/1"),
            own(what="kind", name="safe", judged=True, planted=PLANTED), own(what="kind", name="done"),
            own(what="clause", name="safe-send", on="send", cond=("size", "gt", 5), effect=effect, judged="safe", accepts=(("m1", 0.7),), wait=15),
            j("witness", capacity="desk/9", kind="safe", about=("case", 1), over="case-yes", belief=0.9, by="m1"),
            j("witness", capacity="desk/9", kind="safe", about=("case", 2), over="case-no", belief=0.2, by="m1"),
            own(what="rollout", name="safe-send", to="enforce"))
    return s, a, b, j


def scenario(bug, a, b, j):
    later, big = a("send", to="agent/b", body="x", not_before=10, expires=12), a("send", to="agent/b", size=9, body="big")
    parent = a("send", to="agent/b", budget=(("tokens", 10),), body="p")
    return {
        "pass_twice": [later, Tick(10), Courier(), Courier()],
        "pass_after_expiry": [later, Tick(13), Courier()],
        "pass_no_condition": [later, Courier()],
        "pass_unchecked": [later, a.register(incarnation=1), Tick(10), Courier()],
        "witness_is_performer": [a("send", to="agent/b", witness=True, body="w"), Courier(), b("answer", task=1, body="done"),
                                 b("witness", capacity="desk/1", kind="done", about=("task", 1))],
        "judged_refuses": [big],
        "belief_from_signal": [big, Signal(("belief", 16), 0.9), Courier()],
        "overspend": [parent, Courier(), b("send", to="agent/j", parent=1, budget=(("tokens", 6),), body="c1"),
                      b("send", to="agent/j", parent=1, budget=(("tokens", 5),), body="c2")],
    }[bug]


CAUGHT_BY = {"pass_twice": "P5", "pass_after_expiry": "P5", "pass_no_condition": "P5", "pass_unchecked": "P3",
             "witness_is_performer": "P13", "judged_refuses": "P17", "belief_from_signal": "P18", "overspend": "P19"}


@pytest.mark.parametrize("bug", sorted(CAUGHT_BY))
def test_a_planted_mistake_is_caught_and_the_fixed_model_is_not(bug):
    effect = "refuse" if bug == "judged_refuses" else "gate"
    s, a, b, j = start(fixes=FIXES, bugs={bug}, effect=effect)
    _, bad = checked(s, scenario(bug, a, b, j))
    assert bad is not None and any(m.startswith(CAUGHT_BY[bug] + ":") for m in bad[2]), bad
    s, a, b, j = start(fixes=FIXES)
    _, bad = checked(s, scenario(bug, a, b, j))
    assert bad is None, bad


def test_walks_of_the_fixed_model_break_no_property_and_nothing_waits_for_ever():
    for seed in range(100):
        end, bad = walk(start(fixes=FIXES)[0], stage3(), seed, 70)
        assert bad is None, (seed, bad[1], bad[0][-2:])
        assert liveness(end) == [], (seed, liveness(end))


def test_walks_of_the_literal_model_find_only_the_reported_errors():
    found = set()
    for seed in range(100):
        _, bad = walk(start(fixes={"detach_deadline", "none_runs_to_deadline"})[0], stage3(), seed, 70)
        found |= {m.split(":")[0] for m in bad[1]} if bad else set()
    assert found == {"P19", "P13"} or found == {"P19"}, found


def test_the_shortest_trace_of_E1_from_walks_is_two_events():
    trace, bad = shortest(start(fixes={"detach_deadline", "none_runs_to_deadline"})[0], stage3(), range(100), 70)
    assert bad[0].startswith("P19") and [ev.kind for ev in trace] == ["send", "send"], (trace, bad)

# SPDX-License-Identifier: Apache-2.0
"""The switches that stage 2 can show: C1 (the cap), C5, C6, and C4's cursor."""
from kernel import Cfg, scenarios as S, step
from kernel.explore import fmt
from kernel.props import check
from kernel.worlds import run

from helpers import caught, holds


def test_c1_cap():
    holds(S.c1_cap(True))
    msg, trace = caught(S.c1_cap(False), "CAP")
    assert "4 open tasks" in msg and len(trace) == 4


def test_c5_retry_after_a_lost_reply():
    holds(S.c5_reply(True))
    msg, trace = caught(S.c5_reply(False), "RETRY")
    assert "('refused', 'cap')" in msg and len(trace) == 2


def test_c5_retry_after_the_task_was_retired():
    holds(S.c5_retired(True))
    msg, trace = caught(S.c5_retired(False), "P7")
    assert [fmt(e).split(" ")[0] for e in trace] == ["retire", "p1"]


def test_c6_a_crash_between_taking_in_and_showing():
    holds(S.c6(True))
    holds(S.c6(True, crash_anywhere=True))
    msg, trace = caught(S.c6(False), "L")
    assert "never shown" in msg


def test_c4_a_cursor_points_past_the_head():
    for on in (True, False):
        s = S.two_desks(Cfg(C4=on))
        s = run(s, ("backup",), S.send("p1", S.K1, S.K2, "s1"), ("courier",),
                ("door", "p2", S.K2, "taken"), ("show", "p2"), ("endturn", "p2"),
                ("pull", "p1", S.K1))
        assert s.taken[(S.K1, "p1")] == 1
        t = step(s, ("restore",))
        past = t.taken[(S.K1, "p1")] > t.head(S.K1)
        assert past is (not on)
        assert ("P8" in [n for n, _ in check(s, ("restore",), t)]) is (not on)

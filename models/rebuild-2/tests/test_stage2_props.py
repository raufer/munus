# SPDX-License-Identifier: Apache-2.0
"""Stage 2: planted mistakes are caught; every order of a handful of events; seeded walks."""
import pytest

import kernel.props2  # noqa: F401  (registers the checks)
from kernel import Client, Courier, DoorReply, Role, Tick, run, world
from kernel.alphabets import stage2
from kernel.explore import checked, orders, shortest, walk
from kernel.props2 import liveness

FIXES = {"detach_deadline", "none_runs_to_deadline"}


def start(fixes=(), bugs=(), lease=None):
    a, b, c = Client("a"), Client("b"), Client("c")
    s = run(world(fixes=fixes, bugs=bugs, agent=Role("agent", lease=lease), desk=Role("desk", kind="role", lo=1, hi=2)),
            a.register(), b.register(), c.register(), b("take", seat="desk/1"), c("take", seat="desk/1"))
    return s, a, b, c


def scenario(bug, a, b, c):
    send, two = a("send", to="agent/b", deadline=10, body="x"), a("send", to="desk/1", copies=2, body="y")
    ask = a("ask", to=("agent/b", "agent/c", "desk/1"), line="one", body="?")
    return {
        "two_copies": [two, b("take", capacity="desk/1", task=1), b("take", capacity="desk/1", task=2)],
        "lose_custody": [send, Courier(), DoorReply("b", "agent/b", "taken"), b("release", seat="agent/b")],
        "double_end": [send, a("cancel", task=1), b("answer", task=1, body="late")],
        "count_twice": [a("ask", to=("agent/b", "desk/1"), line="k_of_n", k=2, body="?"),
                        b("answer", ask=1), b("answer", capacity="desk/1", ask=1)],
        "count_late": [ask, b("answer", ask=1), c("answer", ask=1, kind="no")],
        "close_twice": [a("send", to="desk/1", copies=2, line="one", body="y"), b("answer", capacity="desk/1", task=2)],
        "tell_copies": [a("send", to="desk/1", copies=2, line="one", body="y"), b("answer", capacity="desk/1", task=2)],
        "early_expiry": [send, Tick(8), Courier()],
        "take_is_debt": [send, Courier(), DoorReply("b", "agent/b", "taken")],
        "join_opens": [send, a("send", about=1, to="agent/b", body="more")],
        "drop_joined": [send, a("send", about=1, to="agent/b", body="more")],
    }[bug]


CAUGHT_BY = {"two_copies": "P1", "lose_custody": "P2", "double_end": "P4", "count_twice": "P6", "count_late": "P6",
             "close_twice": "P6", "tell_copies": "P6", "early_expiry": "P8", "take_is_debt": "P11",
             "join_opens": "P12", "drop_joined": "P16"}


@pytest.mark.parametrize("bug", sorted(CAUGHT_BY))
def test_a_planted_mistake_is_caught_and_the_literal_model_is_not(bug):
    s, a, b, c = start(bugs={bug})
    _, bad = checked(s, scenario(bug, a, b, c))
    assert bad is not None and any(m.startswith(CAUGHT_BY[bug] + ":") for m in bad[2]), bad
    s, a, b, c = start()
    _, bad = checked(s, scenario(bug, a, b, c))
    assert bad is None, bad


def test_every_order_of_a_handful_of_events_at_an_agents_seat():
    s, a, b, c = start()
    events = [Courier(), DoorReply("b", "agent/b", "taken"), b("answer", task=1, body="done"), a("cancel", task=1),
              b("send", about=1, body="q", reply_by=30), Tick(12)]
    states, bad = orders(s, events, prefix=[a("send", to="agent/b", deadline=10, body="x")])
    assert bad is None and states > 10, (states, bad)


def test_every_order_of_a_handful_of_events_on_a_set():
    s, a, b, c = start(fixes=FIXES)
    events = [c("take", capacity="desk/1", task=3), a("cancel", task=1),
              b("answer", capacity="desk/1", task=2, body="1"), c("answer", capacity="desk/1", task=3, body="2"),
              c("refuse", capacity="desk/1", task=3), Tick(31)]
    for line in ("one", "all", "none"):
        states, bad = orders(s, events, prefix=[a("send", to="desk/1", copies=2, line=line, deadline=30, body="x")])
        assert bad is None and states > 20, (line, states, bad)


def test_walks_of_the_fixed_model_break_no_property_and_every_task_ends():
    for seed in range(120):
        end, bad = walk(start(fixes=FIXES)[0], stage2(), seed, 70)
        assert bad is None, (seed, bad[1], bad[0][-3:])
        assert liveness(end) == [], seed


def test_walks_of_the_literal_model_break_only_L1_by_a_detached_copy():
    stuck = 0
    for seed in range(60):
        end, bad = walk(start()[0], stage2(lines=("one", "all", "k_of_n", None)), seed, 70)
        assert bad is None, (seed, bad[1])
        stuck += bool(liveness(end))
    assert stuck > 0  # E3, L1: a detached copy never ends


def test_walks_of_the_literal_model_find_E4_and_its_shortest_trace_is_three_events():
    trace, bad = shortest(start()[0], stage2(lines=("none",)), range(60), 70)
    assert all(m.startswith("P8") and "under `none`" in m for m in bad) and len(trace) == 3, trace
    assert [ev.kind for ev in trace] == ["send", "refuse", "refuse"] or [ev.kind for ev in trace][0] == "send"


@pytest.mark.parametrize("bug", ["two_copies", "double_end", "close_twice", "take_is_debt", "join_opens", "drop_joined"])
def test_walks_find_each_planted_mistake(bug):
    found = [seed for seed in range(60) if walk(start(fixes=FIXES, bugs={bug})[0], stage2(), seed, 60)[1]]
    assert found, bug

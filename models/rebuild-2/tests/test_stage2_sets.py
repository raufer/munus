# SPDX-License-Identifier: Apache-2.0
"""Stage 2, §4.4 at a seat that parties hold, and §4.7: copies, a line, an ask."""
from kernel import Client, Courier, Cursor, Role, Tick, run, world
from kernel.tasks import position


def desk(fixes=(), **args):
    a, b, c = Client("a"), Client("b"), Client("c")
    s = run(world(fixes=fixes, agent=Role("agent", lease=None), desk=Role("desk", kind="role", lo=1, hi=2)),
            a.register(), b.register(), c.register(), b("take", seat="desk/1"), c("take", seat="desk/1"))
    return (run(s, a("send", to="desk/1", body="review", **args)) if args else s), a, b, c


def endings(s, seat="agent/a"):
    return [ref for (kind, ref, _) in s.x["heads"].get(seat, []) if kind == "ending"]


def test_at_a_seat_that_parties_hold_the_task_is_told_to_each_holder_and_a_take_is_a_taking_on():
    s, a, b, c = desk(copies=1)
    assert [k for (k, _, _) in s.x["heads"]["agent/b"]] == ["task"] == [k for (k, _, _) in s.x["heads"]["agent/c"]]
    s = run(s, Courier(), b("refuse", capacity="desk/1", task=1))
    assert s.reply["code"] == "not_taken" and not [e for e in s.entries if e.act == "hand"]  # no door
    s = run(s, b("take", capacity="desk/1", task=1))
    t = s.x["tasks"][1]
    assert t.custodian == ("b", "agent/b") and position(s, t) == "working" and t.taken_on == "act"
    s = run(s, c("take", capacity="desk/1", task=1))
    assert s.reply["code"] == "held_by_another"


def test_copies_one_principal_takes_one_copy_and_more_copies_than_places_is_refused():
    s, a, b, c = desk(copies=2)
    assert len(s.x["tasks"]) == 2
    s = run(s, b("take", capacity="desk/1", task=1), b("take", capacity="desk/1", task=2))
    assert s.reply["code"] == "one_copy"
    s = run(s, a("send", to="desk/1", copies=3, body="x"))
    assert s.reply["code"] == "more_copies_than_places"
    s = run(s, a("send", to="agent/b", copies=2, body="x"))
    assert s.reply["code"] == "more_copies_than_places"
    s = run(s, a("send", to="agent/b", line="one", body="x"))
    assert s.reply["code"] == "line_over_one"  # a line over a single copy is refused


def test_a_line_closes_the_set_once_and_its_sender_is_told_one_ending():
    s, a, b, c = desk(copies=2, line="one")
    assert len(s.x["tasks"]) == 3 and s.x["tasks"][1].address == "plane"  # one more task, for the set
    assert s.x["tasks"][2].deadline is None  # a copy has no deadline of its own under a line
    s = run(s, b("answer", capacity="desk/1", task=2, body="lgtm"))
    st = s.x["sets"][1]
    assert st["closed"][:2] == ("completed", "met") and st["closes"] == 1
    assert s.x["tasks"][3].ending[0] == "canceled" and s.x["tasks"][1].ending[0] == "completed"
    assert endings(s) == [("set", 1, "completed", "met")]  # never the copies' endings apart
    s = run(s, c("answer", capacity="desk/1", task=3, body="late"))
    assert s.x["sets"][1]["counted"] == ["b"] and s.x["tasks"][3].ending[0] == "canceled"


def test_without_a_line_each_copy_ends_by_itself():
    s, a, b, c = desk(copies=2)
    s = run(s, b("answer", capacity="desk/1", task=1, body="ok"), c("refuse", capacity="desk/1", task=2))
    assert s.reply["code"] == "not_taken"
    s = run(s, c("take", capacity="desk/1", task=2), c("refuse", capacity="desk/1", task=2, reason="failed"))
    assert endings(s) == [1, 2] and s.x["tasks"][2].ending[:2] == ("refused", "failed")


def test_at_the_deadline_a_set_ends_expired_and_its_default_applies():
    s, a, b, c = desk(copies=2, line="all", deadline=30, default="proceed")
    s = run(s, b("answer", capacity="desk/1", task=2, body="ok"), Tick(30), Courier())
    assert s.x["sets"][1]["closed"] == ("expired", "proceed", 30) and s.x["tasks"][3].ending[0] == "canceled"
    assert endings(s) == [("set", 1, "expired", "proceed")]


def test_E3_a_detached_copy_has_no_deadline_and_outlives_its_set():
    """§4.7: `detach` "leaves each to an ending of its own", but "a copy has no deadline of its
    own under a line, and never outlives its set". L1: every task ends."""
    s, a, b, c = desk(copies=2, line="one", rest="detach", deadline=30)
    s = run(s, b("answer", capacity="desk/1", task=2, body="ok"), Tick(10_000), Courier())
    t = s.x["tasks"][3]
    assert s.x["sets"][1]["closed"] is not None and t.ending is None and t.deadline is None
    s, a, b, c = desk(fixes={"detach_deadline"}, copies=2, line="one", rest="detach", deadline=30)
    s = run(s, b("answer", capacity="desk/1", task=2, body="ok"), Tick(30), Courier())
    assert s.x["tasks"][3].ending == ("expired", "deadline", 30)


def test_E4_a_set_under_none_ends_expired_before_its_deadline():
    """§4.7: `none` "closes on no number, so that the set runs to its deadline", and a set ends
    `expired` "as soon as every copy has ended with the line unmet"."""
    s, a, b, c = desk(copies=2, line="none", deadline=30)
    acts = [b("answer", capacity="desk/1", task=2, body="1"), c("answer", capacity="desk/1", task=3, body="2")]
    s = run(s, Tick(4), *acts)
    assert s.x["sets"][1]["closed"] == ("expired", "stop", 4)
    s, a, b, c = desk(fixes={"none_runs_to_deadline"}, copies=2, line="none", deadline=30)
    s = run(s, Tick(4), *acts)
    assert s.x["sets"][1]["closed"] is None
    assert run(s, Tick(30), Courier()).x["sets"][1]["closed"] == ("expired", "stop", 30)


def test_an_ask_counts_each_principal_once_and_nothing_after_the_close():
    s, a, b, c = desk()
    s = run(s, a("ask", to=("agent/b", "agent/c", "desk/1"), line="k_of_n", k=2, body="ship?"))
    assert s.x["tasks"][1].address == "plane" and len(s.x["tasks"]) == 1  # no copies
    s = run(s, a("answer", ask=1, body="me"))
    assert s.reply["code"] == "not_expected"
    s = run(s, b("answer", ask=1, kind="no"), b("answer", ask=1, kind="yes"), b("answer", capacity="desk/1", ask=1))
    st = s.x["sets"][1]
    assert st["closed"] is None and len(st["answers"]) == 2  # one principal, two seats: counted once
    s = run(s, c("answer", ask=1, kind="yes"))
    assert s.x["sets"][1]["closed"][:2] == ("completed", "met") and s.x["sets"][1]["counted"] == ["b", "c"]
    s = run(s, c("answer", capacity="desk/1", ask=1, kind="yes"))
    assert len(s.x["sets"][1]["late"]) == 1 and s.x["sets"][1]["counted"] == ["b", "c"]


def test_an_ask_stops_on_its_stop_kind_and_proceeds_on_silence_only_if_shown():
    s, a, b, c = desk()
    ask = dict(to=("agent/b", "agent/c"), line="all", stop="veto", deadline=20, default="proceed", quorum=1)
    s1 = run(s, a("ask", body="ok?", **ask), b("answer", ask=1, kind="veto"))
    assert s1.x["sets"][1]["closed"][:2] == ("completed", "stopped")
    s2 = run(s, a("ask", body="ok?", **ask), Tick(20), Courier())
    assert s2.x["sets"][1]["closed"][:2] == ("expired", "stop")  # nobody was shown the question
    s3 = run(s, a("ask", body="ok?", **ask), Cursor("b", "agent/b", 1, 1), Tick(20), Courier())
    assert s3.x["sets"][1]["closed"][:2] == ("expired", "proceed")

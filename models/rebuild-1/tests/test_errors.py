# SPDX-License-Identifier: Apache-2.0
"""Errors: where following the specification literally breaks one of its own
properties. Each test keeps the failing trace, then shows the smallest fix
behind a named flag."""
from dataclasses import replace

from kernel import Cfg, act, step
from kernel.props import check
from kernel.worlds import ALL, release, run, take, world


def test_e1_a_retried_release_is_refused_though_the_first_landed():
    """§8.1 puts "p must hold a live binding" (step 1) before the id lookup (step 2).
    §9 clause 3 says the id is looked up before any rule."""
    for fix, want in ((False, ("refused", "resolve")), (True, ("ok",))):
        s = run(world(Cfg(fix_id_first=fix)), take("p1", "edit", "/a"))
        s = step(s, release("p1", "edit", "/a", id="r"))
        assert s.last[0] == "ok"
        first = s.last
        s = step(s, release("p1", "edit", "/a", id="r"))        # the reply was lost: a retry
        assert s.last[: len(want)] == want
        if fix:
            assert s.last == first


def chain_world(fix):
    seats = ALL | {"desk/K1"}
    s = world(Cfg(fix_chain_token=fix), desk={"eligible": frozenset({"p1", "p2"})},
              edit={"eligible": seats, "lease": None})
    s = run(s, take("p1", "desk", "K1"),
            ("act", act("p1", "take", "claim", as_seat="desk/K1", role="edit", key="/a")))
    assert s.last[0] == "ok" and s.holds[max(s.holds)].holder == "desk/K1"
    return run(s, ("tick", 5), take("p2", "desk", "K1"))          # the session lapsed; a successor


def test_e2_a_token_names_one_link_of_the_chain():
    """§3.4: a holder may be a seat. §3.3 rule 3: the token is the revision of *its* take.
    When the seat's own holder changes, the claim's token does not."""
    for fix in (False, True):
        s = chain_world(fix)
        assert s.last[0] == "ok"
        s = step(s, ("token", "p2", "edit", "/a", "desk", "K1"))   # the successor acts outside
        assert s.last[1] is True
        t = step(s, ("token", "p1", "edit", "/a", "desk", "K1"))   # the former session
        bad = [n for n, _ in check(s, ("token",), t, ("P10",))]
        if fix:
            assert t.last[1] is False and bad == []
        else:
            assert t.last[1] is True and bad == ["P10"]


def test_e4_p11_is_broken_by_an_assignment_at_once():
    """§4.3: an assignment under `assigns: at-once` is taken on when it is admitted.
    P11 admits only a holder's act on the task, or a promise."""
    from kernel.admit import OWNER
    from kernel.worlds import OWN

    for fix in (False, True):
        s = world(Cfg(fix_p11_assign=fix), team={"assigns": "at-once"})
        s = run(s, take("p1", "team", door="d1"))
        ev = ("act", act(OWN, "send", "as1", as_seat=OWNER, to="team/-", assign=True))
        t = step(s, ev)
        assert t.last[0] == "ok" and t.tasks[max(t.tasks)].taken_on
        assert [n for n, _ in check(s, ev, t)] == ([] if fix else ["P11"])


def test_e5_a_restore_loses_a_task_that_was_acknowledged_and_tells_nobody():
    """P2 says nothing is lost and L1 says every task ends. A task admitted after the
    backup has neither an ending nor a notice: clause 4's brief lists what stands."""
    from kernel import scenarios as S

    s = S.two_desks(Cfg())
    s = run(s, ("backup",), S.send("p1", S.K1, S.K2, "s1"))
    assert s.last[0] == "ok" and ("p1", "s1") in s.g_acked
    tid = s.last[2][1]
    t = step(s, ("restore",))
    assert tid not in t.tasks and ("p1", "s1") not in t.ids      # neither open nor ended
    assert all("ending" != it[2][0] for it in t.rts["p1"].inbox)  # and no notice of it
    u = step(t, S.send("p1", S.K1, S.K2, "s1"))                    # the smallest fix is the
    assert u.last[0] == "ok" and u.last[1][0] == 2                 # sender's: send it again


def test_e6_a_witness_may_perform_afterwards():
    """§6 judges `distinct_from` when the record is made. Nothing stops the witness
    from taking the task later: it then verifies its own work (P13)."""
    from kernel import scenarios as S

    for fix in (False, True):
        s = S.two_desks(Cfg(witness_rule=True, fix_distinct_later=fix))
        s = run(s, S.send("p1", S.K1, S.K2, "s1", by=30))
        tid = max(s.tasks)
        s = step(s, ("act", act("p2", "witness", "w", as_seat=S.K2, about=("task", tid))))
        assert s.last[0] == "ok"                       # it has not performed: allowed
        ev = ("act", act("p2", "answer", "a", as_seat=S.K2, task=tid))
        t = step(s, ev)
        bad = [n for n, _ in check(s, ev, t)]
        if fix:
            assert bad == [] and t.tasks[tid].ending is None      # unverified: no record counts
        else:
            assert bad == ["P13"] and t.tasks[tid].ending[0] == "completed"


def test_e7_every_lease_starts_again_revives_a_hold_that_had_lapsed():
    """§5: "After an interruption, every lease starts again." The courier may be late by
    any number of ticks, so a hold can be dead by the clock with no end recorded. If the
    place was retaken, an outage brings the first hold back beside the second (P1)."""
    for fix in (False, True):
        s = run(world(Cfg(fix_restart_live=fix)), take("p1", "edit", "/a"), ("tick", 6),
                take("p2", "edit", "/a"))
        assert s.last[0] == "ok"                        # lapsed at 4, free at 6; no end recorded
        t = step(s, ("outage", 1))
        assert [n for n, _ in check(s, ("outage", 1), t)] == ([] if fix else ["P1"])

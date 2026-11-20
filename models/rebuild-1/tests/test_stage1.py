# SPDX-License-Identifier: Apache-2.0
"""Stage 1: the ledger and holding (§1, §3, §9 clauses 1 to 4)."""
from dataclasses import replace

from kernel import Cfg, act, step
from kernel import holding as H
from kernel.admit import OWNER
from kernel.props import check, p10_strict
from kernel.worlds import OWN, hold_of, release, run, take, take_index, world


def ok(s):
    assert s.last[0] == "ok", s.last
    return s


def refused(s, rule):
    assert s.last[:2] == ("refused", rule), s.last
    return s


def clean(before, ev, after):
    assert check(before, ev, after) == []


# -- the ledger ---------------------------------------------------------------
def test_entries_take_the_next_revision_and_chain():
    s = world()
    revs = [e.rev for e in s.entries]
    assert revs == list(range(1, len(revs) + 1))
    assert all(e.previous == p.h for p, e in zip(s.entries, s.entries[1:]))
    assert all(e.outcome == "admitted" for e in s.entries)


def test_a_refused_act_makes_no_entry_and_is_counted():
    s = world()
    n = len(s.entries)
    t = refused(step(s, take("stranger", "desk", "K1")), "eligible")
    assert len(t.entries) == n and t.rev == s.rev
    assert t.refused[("eligible", "stranger")] == 1


def test_the_id_returns_the_recorded_outcome_and_refuses_another_digest():
    s = ok(step(world(), take("p1", "edit", "/a", id="x")))
    first, n = s.last, len(s.entries)
    again = step(s, take("p1", "edit", "/a", id="x"))
    assert again.last == first and len(again.entries) == n
    refused(step(s, take("p1", "edit", "/c", id="x")), "id-digest")


def test_a_refusal_is_not_remembered():
    s = ok(step(world(), take("p1", "edit", "/a")))
    s = refused(step(s, take("p2", "edit", "/a/b", id="y")), "full")
    s = ok(step(s, release("p1", "edit", "/a")))
    ok(step(s, take("p2", "edit", "/a/b", id="y")))   # the same id lands later


# -- holding ------------------------------------------------------------------
def test_prefix_regions_share_capacity():
    s = ok(step(world(), take("p1", "edit", "/a")))
    refused(step(s, take("p2", "edit", "/a/b")), "full")
    ok(step(s, take("p2", "edit", "/c")))
    t = ok(step(world(), take("p2", "edit", "/a/b")))
    refused(step(t, take("p1", "edit", "/a")), "full")


def test_a_take_by_the_holder_renews_under_a_new_generation_and_a_larger_token():
    s = ok(step(world(), take("p1", "edit", "/a", id="t1")))
    h1 = hold_of(s, "p1", "edit", "/a")
    s = ok(step(s, take("p1", "edit", "/a", id="t2")))
    h2 = hold_of(s, "p1", "edit", "/a")
    assert (h2.hid, h2.gen) == (h1.hid, h1.gen + 1) and h2.token > h1.token
    assert h2.token == (s.G, s.rev)


def test_a_generation_fences_the_former_holder_inside_the_ledger():
    s = ok(step(world(), take("p1", "edit", "/a", id="t1")))
    s = ok(step(s, take("p1", "edit", "/a", id="t2")))       # a restart: generation 2
    old = act("p1", "release", "r", as_seat="edit//a", seat_gen=1, role="edit", key="/a")
    refused(step(s, ("act", old)), "resolve")


def test_a_released_place_is_free_at_once_and_a_lapsed_one_after_the_delay():
    s = ok(step(world(), take("p1", "edit", "/a")))
    ok(run(s, release("p1", "edit", "/a"), take("p2", "edit", "/a")))
    lapsed = run(s, ("tick", 4))                              # the lease is 4
    assert not H.live(lapsed, hold_of(lapsed, "p1", "edit", "/a"))
    refused(step(lapsed, take("p2", "edit", "/a")), "full")   # the delay is 2
    refused(run(lapsed, ("tick", 1), take("p2", "edit", "/a")), "full")
    late = ok(run(lapsed, ("tick", 2), take("p2", "edit", "/a")))
    assert [e.act for e in late.entries[-2:]] == ["take"] or late.entries[-1].act == "take"


def test_the_courier_records_a_lapse_with_the_time_it_fell_due():
    s = run(ok(step(world(), take("p1", "edit", "/a"))), ("tick", 9))
    t = step(s, ("courier",))
    e = t.entries[-1]
    assert (e.act, e.outcome, e.due, e.time) == ("end", "applied", 4, 9)
    assert hold_of(t, "p1", "edit", "/a") is None
    assert step(t, take("p2", "edit", "/a")).last[0] == "ok"   # 9 >= 4 + 2


def test_a_heartbeat_renews_only_where_the_declaration_says_so():
    s = ok(step(world(edit={"lease": 4}), take("p1", "edit", "/a")))
    s = run(s, ("tick", 3), ("beat", "p1", "edit//a"), ("tick", 3))
    assert H.live(s, hold_of(s, "p1", "edit", "/a"))
    assert len(s.entries) == len(world().entries) + 1           # a signal takes no revision
    t = ok(step(world(team={"lease": 4}), take("p1", "team")))
    import pytest
    from kernel import Disabled
    with pytest.raises(Disabled):
        step(run(t, ("tick", 3)), ("beat", "p1", "team/-"))


def test_a_term_ends_the_hold_whoever_holds_it_and_a_renewal_does_not_move_it():
    s = ok(step(world(team={"term": 5}), take("p1", "team")))
    s = ok(run(s, ("tick", 3), take("p1", "team", id="again")))
    assert hold_of(s, "p1", "team").term_end == 5
    s = run(s, ("tick", 2), ("courier",))
    assert s.entries[-1].declared[-1] == "term" and hold_of(s, "p1", "team") is None


def test_a_hand_moves_nothing_until_the_successor_takes():
    s = ok(step(world(), take("p1", "edit", "/a")))
    s = ok(step(s, ("act", act("p1", "hand", "h", as_seat="edit//a", role="edit", key="/a", to="p2"))))
    assert hold_of(s, "p1", "edit", "/a") is not None
    refused(step(s, take("p3", "edit", "/a", offer=True)), "full")
    before = s
    s = ok(step(s, take("p2", "edit", "/a", offer=True)))
    clean(before, ("x",), s)
    assert hold_of(s, "p1", "edit", "/a") is None and hold_of(s, "p2", "edit", "/a") is not None


def test_revoke_needs_the_power_and_a_ground_and_takes_effect_at_its_entry():
    s = ok(step(world(), take("p1", "edit", "/a")))
    hid = hold_of(s, "p1", "edit", "/a").hid
    s2 = ok(step(s, take("p2", "edit", "/c")))
    refused(step(s2, ("act", act("p2", "revoke", "v", as_seat="edit//c", hid=hid, ground="mine"))), "power")
    refused(step(s, ("act", act(OWN, "revoke", "v", as_seat=OWNER, hid=hid))), "ground")
    s = ok(step(s, ("act", act(OWN, "revoke", "v", as_seat=OWNER, hid=hid, ground="left the team"))))
    assert hold_of(s, "p1", "edit", "/a") is None
    ok(step(s, take("p2", "edit", "/a")))                       # not a lapse: no delay


def test_a_cooloff_keeps_the_former_holder_out():
    s = ok(step(world(team={"cooloff": 3, "places": 1}), take("p1", "team")))
    s = ok(step(s, release("p1", "team")))
    refused(step(s, take("p1", "team", id="back")), "cooloff")
    ok(step(s, take("p2", "team")))
    ok(run(s, ("tick", 3), take("p1", "team", id="back")))


# -- the token and the resource outside the ledger ------------------------------
def test_the_resource_refuses_a_former_holder_once_it_has_seen_a_later_one():
    s = ok(step(world(), take("p1", "edit", "/a")))
    i1 = take_index(s, "p1", "edit", "/a")
    s = run(s, ("present", i1), ("tick", 6), take("p2", "edit", "/a/b"))
    i2 = take_index(s, "p2", "edit", "/a/b")
    s = step(s, ("present", i2))
    assert s.last[1] is True
    t = step(s, ("present", i1))
    assert t.last[1] is False and check(s, ("present", i1), t) == []


def test_p10_as_written_fails_before_the_later_holder_is_seen():
    """E3. A lapsed holder is accepted until a later holder has shown its token."""
    s = ok(step(world(), take("p1", "edit", "/a")))
    i1 = take_index(s, "p1", "edit", "/a")
    s = run(s, ("tick", 6), ("courier",))
    t = step(s, ("present", i1))
    assert t.last[1] is True
    assert p10_strict(s, ("present", i1), t) is not None
    assert check(s, ("present", i1), t, ("P10",)) == []


def test_one_largest_token_for_the_whole_resource_refuses_a_live_holder_elsewhere():
    """A-resource. The literal reading of "keeps the largest it has seen"."""
    for keeps, accepted in (("one", False), ("region", True)):
        s = ok(step(world(Cfg(resource_keeps=keeps)), take("p1", "edit", "/c")))
        s = ok(step(s, take("p2", "edit", "/a")))
        s = step(s, ("present", take_index(s, "p2", "edit", "/a")))
        s = step(s, ("present", take_index(s, "p1", "edit", "/c")))
        assert s.last[1] is accepted


def test_a_largest_token_refuses_a_live_co_holder_of_a_role_with_two_places():
    """A-coholder. Rule 3's token fences only a place for one."""
    s = run(world(), take("p1", "team"), take("p2", "team"))
    s = step(s, ("present", take_index(s, "p2", "team", "-")))
    s = step(s, ("present", take_index(s, "p1", "team", "-")))
    assert s.last[1] is False and H.live(s, hold_of(s, "p1", "team"))


# -- restores, failover and outages ----------------------------------------------
def test_a_restore_advances_the_generation_and_the_revision_jumps():
    s = run(world(), take("p1", "edit", "/a"), ("backup",), take("p2", "edit", "/c"),
            take("p3", "team"))
    top = s.rev
    t = step(s, ("restore",))
    assert (t.G, t.rev) == (2, top) and check(s, ("restore",), t) == []
    u = ok(step(t, take("p2", "edit", "/c", id="new")))
    assert u.entries[-1].rev == top + 1 and u.entries[-1].G == 2
    assert check(t, ("x",), u) == []


def test_c4_off_the_counters_are_simply_restored_and_p8_fails():
    s = run(world(Cfg(C4=False)), ("backup",), take("p2", "edit", "/c"))
    t = step(s, ("restore",))
    assert [n for n, _ in check(s, ("restore",), t)] == ["P8"]


def test_a_failover_loses_only_what_was_not_acknowledged():
    s = world()
    s = replace_cfg(s, async_durable=True)
    s = run(s, take("p1", "edit", "/a"), ("replicate",), take("p2", "edit", "/c"))
    assert ("p1", "p1-take-edit/a") in s.g_acked and ("p2", "p2-take-edit/c") not in s.g_acked
    t = step(s, ("failover",))
    assert t.G == 2 and hold_of(t, "p2", "edit", "/c") is None
    assert check(s, ("failover",), t) == []
    ok(step(t, take("p2", "edit", "/c")))                       # the retry lands afresh


def test_an_outage_longer_than_a_lease_does_not_lapse_anything():
    s = ok(step(world(), take("p1", "edit", "/a")))
    t = step(s, ("outage", 10))
    assert H.live(t, hold_of(t, "p1", "edit", "/a"))
    u = step(replace_cfg(s, outage_restarts=False), ("outage", 10))
    assert not H.live(u, hold_of(u, "p1", "edit", "/a"))


def replace_cfg(s, **kw):
    t = s.clone()
    t.cfg = replace(s.cfg, **kw)
    return t

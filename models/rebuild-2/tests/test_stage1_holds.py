# SPDX-License-Identifier: Apache-2.0
"""Stage 1, §3: a registration, a binding, the six rules, regions, units, lease, term, delay."""
from kernel import Client, Courier, Heartbeat, Outage, Role, Tick, run, world
from kernel.explore import orders


def pair(**roles):
    a, b = Client("a"), Client("b")
    return run(world(**roles), a.register(), b.register()), a, b


def test_rule1_of_two_takes_of_the_last_place_the_order_admits_one():
    s, a, b = pair()
    takes = [a("take", role="file", region=("prefix", "src")), b("take", role="file", region=("prefix", "src"))]
    for first, second in (takes, takes[::-1]):
        end = run(s, first, second)
        assert end.reply["code"] == "full" and end.holds[3].holder == f"agent/{first.principal}"
    states, bad = orders(s, takes)
    assert bad is None and states == 2


def test_rule2_regions_and_units():
    s, a, b = pair(rack=Role("rack", kind="footprint", scope="interval", hi=2, eligible=None))
    s = run(s, a("take", role="file", region=("prefix", "src")), b("take", seat="file/src/x"))
    assert s.reply["code"] == "full"  # a prefix covers the seats under it, by whole segments
    s = run(s, b("take", seat="file/srcx"))
    assert s.reply["outcome"] == "admitted"
    s = run(s, a("take", role="rack", region=("interval", 0, 10), units=2), b("take", seat="rack/5"))
    assert s.reply["code"] == "full"  # the units of the holds that cover seat 5 would be 3
    s = run(s, b("take", seat="rack/10"))
    assert s.reply["outcome"] == "admitted"


def test_rule3_a_generation_fences_the_former_holder():
    s, a, _ = pair()
    old = ((1, 1),)
    s = run(s, a.register(incarnation=1))  # the same principal supersedes itself
    assert s.holds[1].gen == 2 and ("a", ("superseded", 1, 2)) in s.notices
    s = run(s, a("take", seat="file/x", gens=old))
    assert s.reply["code"] == "generation_moved" and (1, 2) in s.reply["nearest"]
    s = run(s, a.register(incarnation=0))
    assert s.reply["code"] == "older_incarnation"  # L5: one attends, the other has stopped


def test_rule4_lease_by_presence_ends_at_its_time_whenever_it_is_recorded():
    s, a, _ = pair()
    s = run(s, Tick(6), Heartbeat("a", "agent/a"), Tick(30), Courier())
    assert (s.holds[1].ended, s.holds[1].end_time) == ("lease", 16)
    assert (s.holds[2].ended, s.holds[2].end_time) == ("lease", 10)
    due = {e.declared[0][1]: (e.due, e.time, e.outcome) for e in s.entries if e.act == "end"}
    assert due == {1: (16, 30, "applied"), 2: (10, 30, "applied")}
    s = run(s, Heartbeat("a", "agent/a"))  # a signal after the lease ran out renews nothing
    assert s.reply["outcome"] == "refused"


def test_a_late_courier_does_not_keep_a_lapsed_hold_alive():
    s, a, _ = pair()
    s = run(s, Tick(11), Heartbeat("a", "agent/a"))
    assert s.holds[1].ended == "lease" and s.holds[1].end_time == 10
    s = run(s, a("take", seat="file/x"))
    assert s.reply["code"] == "not_attending"


def test_term_counts_from_the_take_and_a_successor_has_what_is_left():
    s, a, b = pair(shift=Role("shift", kind="role", term=20, eligible=None))
    s = run(s, a("take", seat="shift/night"), Tick(8), a("hand", seat="shift/night", to="agent/b"))
    assert s.holds[3].ended is None  # an offer moves nothing until it is taken
    s = run(s, b("take", seat="shift/night"))
    assert s.holds[3].ended == "handed" and s.holds[4].first_time == 0
    s = run(s, Tick(19), Heartbeat("a", "agent/a"), Heartbeat("b", "agent/b"), Courier(), Tick(20), Courier())
    assert (s.holds[4].ended, s.holds[4].end_time) == ("term", 20)


def test_a_lapsed_place_stays_unavailable_for_its_delay_and_a_released_one_does_not():
    s, a, b = pair()
    s = run(s, a("take", seat="file/x"), Tick(9), Heartbeat("b", "agent/b"), Tick(12), b("take", seat="file/x"))
    assert s.reply["code"] == "full" and s.holds[3].end_time == 10  # lapsed at 10, delay 5
    s = run(s, Tick(14), Heartbeat("b", "agent/b"), b("take", seat="file/x"))
    assert s.reply["code"] == "full"
    s = run(s, Tick(15), b("take", seat="file/x"))
    assert s.reply["outcome"] == "admitted"
    s = run(s, b("release", seat="file/x"), Heartbeat("b", "agent/b"), b("take", seat="file/x"))
    assert s.reply["outcome"] == "admitted"


def test_an_offer_does_not_make_its_taker_eligible():
    s, a, b = pair(vault=Role("vault", kind="role", eligible=frozenset({"agent/a"})))
    s = run(s, a("take", seat="vault/1"), a("hand", seat="vault/1", to="agent/b"), b("take", seat="vault/1"))
    assert s.reply["code"] == "not_eligible" and s.holds[3].ended is None


def test_revoke_needs_a_named_power_and_takes_effect_at_its_entry():
    s, a, b = pair()
    root = Client("root")
    s = run(s, root.register(), root("take", seat="owner/space"), b("revoke", hold=1))
    assert s.reply["code"] == "no_power"
    s = run(s, root("revoke", hold=1))  # it holds the power, and did not name the seat
    assert s.reply["code"] == "no_power"
    s = run(s, root("revoke", capacity="owner/space", hold=1, ground="abuse"))
    assert s.reply["outcome"] == "admitted" and s.holds[1].ended == "revoked"
    s = run(s, a("take", seat="file/x"))
    assert s.reply["code"] == "not_attending"


def test_an_outage_longer_than_a_lease_does_not_lapse_it():
    s, a, b = pair()
    s = run(s, Tick(4), Heartbeat("a", "agent/a"), Tick(11), Outage(True), Tick(40), Outage(False), Courier())
    assert s.holds[1].ended is None and s.holds[1].last_break == 40  # it starts again
    assert (s.holds[2].ended, s.holds[2].end_time) == ("lease", 10)  # had run out before it
    s = run(s, Tick(50), Courier())
    assert (s.holds[1].ended, s.holds[1].end_time) == ("lease", 50)

# SPDX-License-Identifier: Apache-2.0
"""Nine critical flaws: each rule on holds its property, and off breaks it."""
import pytest

from seats import attended
from kernel import holds as H, rules as R, tasks as T
from kernel.explore import explore
from kernel.props import check
from kernel.world import Refused, World

K1, K2, K3 = ("agent", "k1"), ("agent", "k2"), ("agent", "k3")


def fleet(**sw):
    w = World(**sw)
    H.declare(w, "agent", "owner", carries=("witness",), scope="key", eligible="any")
    for p, k in (("p1", "k1"), ("p2", "k2"), ("p3", "k3")):
        w, _ = H.take(w, p, "agent", k)
    return w


def first(v, prefix):
    return [x for x in v if x.startswith(prefix)]


# ---- C1: admission is one serialisable step ----
def c1_events(serialisable):
    acts = {"A": ("p1", "edit", "/a", K1), "B": ("p2", "edit", "/a/b", K2)}

    def events(w):
        out = []
        for key, (p, role, region, seat) in acts.items():
            done = w.counts.get(("done", key))
            if serialisable:
                if not done:
                    out.append(("take " + key, lambda w, key=key, p=p, role=role, region=region, seat=seat: mark(H.take(w, p, role, region, as_seat=seat)[0], key)))
            else:
                if not done and key not in w.pending:
                    out.append(("judge " + key, lambda w, key=key, p=p, role=role, region=region, seat=seat: mark(H.judge(w, key, p, role, region, as_seat=seat), key)))
                if key in w.pending:
                    out.append(("commit " + key, lambda w, key=key: H.commit(w, key)[0]))
        return out
    return events


def mark(w, key):
    w.counts[("done", key)] = True
    return w


@pytest.mark.parametrize("on", [True, False])
def test_c1_two_overlapping_exclusive_claims(on):
    w = fleet(serialisable=on)
    H.declare(w, "edit", "owner", scope="path", match="prefix", places=1)
    r = explore(w, c1_events(on), check, depth=4)
    assert bool(first(r["violations"], "P1 capacity")) is (not on), r


@pytest.mark.parametrize("on", [True, False])
def test_c1_a_fourth_send_under_a_cap_of_three(on):
    w = fleet(serialisable=on)
    w.counts["unattended_cap"] = 3                    # §6.7: the cap of unattended tasks
    w, _ = T.send(w, "p3", K3, K1, "one")
    w, _ = T.send(w, "p3", K3, K1, "two")

    def events(w):
        out = []
        for key, (p, seat) in {"A": ("p2", K2), "B": ("p3", K3)}.items():
            done = w.counts.get(("done", key))
            if on and not done:
                out.append(("send " + key, lambda w, key=key, p=p, seat=seat: mark(T.send(w, p, seat, K1, "more " + key)[0], key)))
            if not on and not done and key not in w.pending:
                out.append(("judge " + key, lambda w, key=key, p=p, seat=seat: mark(T.judge(w, key, p, seat, K1, "more " + key), key)))
            if not on and key in w.pending:
                out.append(("commit " + key, lambda w, key=key: T.commit(w, key)[0]))
        return out
    r = explore(w, events, check, depth=4)
    assert bool(first(r["violations"], "P1 line")) is (not on), r


# ---- C2: a gated act's capacity is read again at its pass ----
@pytest.mark.parametrize("on", [True, False])
def test_c2_a_gated_act_outlives_its_author(on):
    w = fleet(recheck_at_pass=on)
    H.declare(w, "desk", "owner", places=1)
    w, desk1 = H.take(w, "p1", "desk", "d1", as_seat=K1)
    w, gid = T.send(w, "p1", K1, K3, "bind with market M", gate="approval", capacity=desk1)
    w = H.revoke(w, "owner", desk1, "removed")
    w, desk2 = H.take(w, "p2", "desk", "d1", as_seat=K2)
    w, _ = T.send(w, "p2", K2, K3, "bind with market N", capacity=desk2)
    w = R.approve(w, "owner", gid)
    assert bool(first(check(w), "P3 authority")) is (not on)
    assert w.gated[gid]["state"] == ("ended" if on else "passed")


# ---- C3: a token is the space's generation and the revision of the take ----
@pytest.mark.parametrize("on", [True, False])
def test_c3_a_former_holder_at_a_resource(on):
    w = fleet(token_is_revision=on)
    H.declare(w, "edit", "owner", scope="path", match="prefix", places=1, lease=5)
    w, c1 = H.take(w, "p1", "edit", "/a", as_seat=K1)
    for _ in range(3):                                  # its own generation climbs to 4
        w, c1 = H.take(w, "p1", "edit", "/a", as_seat=K1)
    w = H.tick(w, 10)                                   # p1 goes silent, and the claim lapses
    w, c2 = H.take(w, "p2", "edit", "/a/b", as_seat=K2)
    assert not w.bindings[c1]["live"]
    w, ok2 = H.effect(w, "p2", c2, "repo")
    w, ok1 = H.effect(w, "p1", c1, "repo")              # the former holder acts
    assert ok2 and ok1 is (not on)
    assert bool(first(check(w), "P10 fencing")) is (not on)


# ---- E2 (found by the second model): the token covers the whole chain of holds ----
@pytest.mark.parametrize("on", [True, False])
def test_e2_a_new_runtime_at_a_seat_that_holds(on):
    w = fleet(chain_token=on)
    H.declare(w, "edit", "owner", scope="path", match="prefix", places=1)
    w, c = H.take(w, "p1", "edit", "/a", as_seat=K1)    # the seat k1 holds the claim, and p1 attends k1
    w, _ = H.effect(w, "p1", c, "repo")
    reg = [b["id"] for b in w.bindings.values() if b["holder"] == "p1" and b["role"] == "agent" and b["live"]][0]
    w = H.release(w, "p1", reg)                         # p1 gives the seat up, and its process lives on
    w, _ = H.take(w, "p4", "agent", "k1")               # a new runtime takes the seat; the claim stays the seat's
    assert w.bindings[c]["live"] and not H.holds(w, "p1", K1)
    w, ok4 = H.effect(w, "p4", c, "repo")
    w, ok1 = H.effect(w, "p1", c, "repo")               # the runtime that was replaced acts
    assert ok4 and ok1 is (not on)
    assert bool(first(check(w), "P10 fencing")) is (not on)


# ---- C4: a restore advances the space's generation ----
@pytest.mark.parametrize("on", [True, False])
def test_c4_a_restore(on):
    w = fleet(restore_advances_G=on)
    H.declare(w, "edit", "owner", scope="path", match="prefix", places=1, lease=5)
    w, x = H.take(w, "p1", "edit", "/a", as_seat=K1)
    w = H.backup(w)
    w = H.tick(w, 10)
    w, y = H.take(w, "p2", "edit", "/a", as_seat=K2)    # X lapsed after the backup; Y holds
    w, _ = H.effect(w, "p2", y, "repo")
    w = H.restore(w)
    bad = check(w)
    assert bool(first(bad, "P8 order")) is (not on)
    if on:
        assert w.G == 2 and not w.bindings[x]["live"]   # the hold the backup brought back is fenced
        w, _ = H.take(w, "p3", "agent", "k3")           # every hold of the old generation is taken again
        w, z = H.take(w, "p3", "edit", "/a", as_seat=K3)
        w, ok = H.effect(w, "p3", z, "repo")
        w, stale = H.effect(w, "p1", x, "repo")         # the hold that the backup brought back is refused
        assert ok and not stale and check(w) == []
    else:
        assert w.bindings[x]["live"]                    # a hold that was lost is live again


# ---- C5: the id is looked up first, and kept for ever ----
@pytest.mark.parametrize("on", [True, False])
def test_c5_a_retry_after_a_lost_reply(on):
    w = fleet(id_first=on)
    w, t1 = T.send(w, "p1", K1, K2, "status?", id="i1")
    try:
        w2, again = T.send(w, "p1", K1, K2, "status?", id="i1")
        assert on and again == t1 and check(w2) == []
    except Refused as r:
        assert not on and r.code == "repeat"


@pytest.mark.parametrize("on", [True, False])
def test_c5_a_retry_after_the_task_was_retired(on):
    w = fleet(id_forever=on)
    w, t1 = T.send(w, "p1", K1, K2, "bind", id="b7")
    w = attended(T.show(T.take_task(w, "p2", t1), "p2", t1), "p2", t1)
    w = T.retire(w, t1)
    w, again = T.send(w, "p1", K1, K2, "bind", id="b7")
    assert (again == t1) is on
    assert bool(first(check(w), "P7 identity")) is (not on)


# ---- C6: the cursor is reported after showing, and a brief includes what ended ----
def an_ending_for_p1(**sw):
    w = fleet(**sw)
    w, t1 = T.send(w, "p1", K1, K2, "please refuse this")
    w = T.refuse_task(T.take_task(w, "p2", t1), "p2", t1)
    return w


@pytest.mark.parametrize("on", [True, False])
def test_c6_an_ending_taken_in_and_never_shown(on):
    w = an_ending_for_p1(cursor_after_show=on)
    w = R.take_in(w, "p1", K1)                           # the runtime takes the notice in
    w = R.crash(w, "p1", K1)                             # and dies before any turn
    w = R.show_all(R.take_in(w, "p1", K1), "p1", K1)     # it comes back and runs a turn
    assert bool(R.untold(w, K1)) is (not on)


@pytest.mark.parametrize("on", [True, False])
def test_c6_a_successor_is_briefed_on_what_ended(on):
    w = an_ending_for_p1(brief_has_endings=on)
    w = R.take_in(w, "p1", K1)                           # taken in, never shown
    w = H.release(w, "p1", [b for b in w.bindings.values() if b["region"] == "k1"][0]["id"])
    w, _ = H.take(w, "p3", "agent", "k1")                # a successor comes to the address
    w = R.brief(w, "p3", K1)
    assert bool(R.untold(w, K1)) is (not on)


# ---- C7: only an eligible principal takes an agent's seat ----
@pytest.mark.parametrize("on", [True, False])
def test_c7_a_stranger_at_an_unattended_address(on):
    w = World(registrant_only=on)
    H.declare(w, "assistant", "alice", scope="key", eligible="registrant", lease=5)
    w, a = H.take(w, "alice", "assistant", "alice")
    w = H.tick(w, 10)                                    # the laptop closes; the lease lapses
    try:
        w, b = H.take(w, "mallory", "assistant", "alice")
        assert not on and first(check(w), "P14 eligibility")
    except Refused as r:
        assert on and r.code == "not_eligible"


def test_c7_the_registrant_itself_comes_back():
    w = World()
    H.declare(w, "assistant", "alice", scope="key", eligible="registrant", lease=5)
    w, a = H.take(w, "alice", "assistant", "alice")
    w = H.tick(w, 10)
    w, b = H.take(w, "alice", "assistant", "alice")
    assert w.bindings[b]["live"] and check(w) == []


# ---- C8: distinct_from compares principals, over everyone who held the thing ----
@pytest.mark.parametrize("on", [True, False])
def test_c8_a_performer_witnesses_its_own_work(on):
    w = fleet(distinct_by_principal=on)
    w, _ = H.take(w, "p1", "agent", "k9")                # a second address of the same principal
    w, t1 = T.send(w, "p3", K3, K1, "write the change")
    w = T.take_on(T.take_task(w, "p1", t1), "p1", t1)
    w = T.complete(w, "p1", t1)
    try:
        w = R.witness(w, "p1", ("agent", "k9"), t1)    # as its second address (a transfer no longer moves a task's seat)
        assert not on and first(check(w), "P13 distinct")
    except Refused as r:
        assert on and r.code == "not_distinct"


# ---- E6 (found by the second model): distinct_from is judged both ways ----
@pytest.mark.parametrize("on", [True, False])
def test_e6_a_witness_that_later_performs(on):
    w = fleet(distinct_later=on)
    w, t1 = T.send(w, "p1", K1, K2, "fix the build")
    w = R.witness(w, "p2", K2, t1)                       # allowed: p2 has not held the task yet
    w = T.complete(T.take_on(T.take_task(w, "p2", t1), "p2", t1), "p2", t1)
    records = [f for f in w.evidence if f["kind"] == "record" and f["task"] == t1]
    assert bool(records[0].get("void")) is on            # its record stops counting when it takes custody
    assert bool(first(check(w), "P13 distinct")) is (not on)


# ---- E7 (found by the second model): only a lease that had not run out starts again ----
@pytest.mark.parametrize("on", [True, False])
def test_e7_an_outage_does_not_revive_a_lapsed_hold(on):
    w = fleet(restart_live_only=on)
    H.declare(w, "edit", "owner", scope="path", match="prefix", places=1, lease=5)
    w, c = H.take(w, "p1", "edit", "/a", as_seat=K1)
    w = H.tick(w, 10)                                    # dead by the clock, and the courier is late
    w = H.outage(w, 1)
    w = H.courier(w)
    assert w.bindings[c]["live"] is (not on)             # with the rule off, the outage brought it back


# ---- C9: a search hit is read again through the projection ----
@pytest.mark.parametrize("on", [True, False])
def test_c9_a_stale_audience_in_search(on):
    w = fleet(reread_hits=on)
    w, t1 = T.send(w, "p1", K1, K2, "what did we decide?")
    w = T.answer(T.take_task(w, "p2", t1), "p2", t1)
    fact = [m["id"] for m in w.messages.values() if m.get("kind") == "answer"][-1]
    w = R.reindex(R.grant(w, fact, "p3"))                # p3 is given a read, and the index sees it
    w = R.revoke_grant(w, fact, "p3")                    # the grant is revoked; the index lags
    w, hits = R.search(w, "p3")
    assert bool(hits) is (not on)
    assert bool(first(check(w), "P9 projection")) is (not on)


# ---- with nothing set, every switch and every setting takes the form that the specification states ----
from kernel.world import OWNER, SWITCHES  # noqa: E402

STATED = {"pair_unit": "seats", "rate_selection": "each_address", "showings_count": "in_a_row",
            "pool_mixed": "declined", "notices_wake": True, "unordered_mark": "accepted", "parent_by": "turn",
            "turn_while_open": "say", "ended_child_budgets": "kept"}


@pytest.mark.parametrize("name", sorted(STATED))
def test_with_nothing_set_the_model_takes_the_form_the_text_states(name):
    assert OWNER[name] == STATED[name] and name not in World().counts


@pytest.mark.parametrize("name", sorted(SWITCHES))
def test_with_nothing_set_every_switch_takes_the_texts_form(name):
    assert World().sw[name] is True

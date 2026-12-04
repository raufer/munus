# SPDX-License-Identifier: Apache-2.0
"""Acting in a person's name under a grant, and who may approve what a delegate does (§6.3)."""
import copy

import pytest

from kernel import grants as G, holds as H, surface as S
from kernel.entry import brief, stated
from kernel.props import check, for_whom
from kernel.world import Refused, World
from seats import seat_of

ASSISTANT, RUN = ("agent", "assistant"), ("agent", "run")
ELI, RUN = ("agent", "eli"), ("agent", "run")


def space():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p, k in (("eli", "eli"), ("runtime", "run"), ("ana", "ana"), ("bo", "bo")):
        w, _ = H.take(w, p, "agent", k)
    return S.grant(w, "ana", "eli", {"send"}, as_seat=seat_of(w, "ana"))


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


# ---- an act under a grant to act in the grantor's name records both parties (§6.3) ----
def test_an_act_under_a_grant_records_its_grantor_and_a_revoked_grant_refuses_the_next():
    w, g = space()
    w, t = S.send(w, "eli", ELI, RUN, "for Ana", grant=g)
    e = [e for e in w.entries if e["act"] == "send"][-1]
    assert stated(e)["for"] == "ana" and e["author"]["seat"] == ELI
    w = S.revoke(w, "ana", g, as_seat=("agent", "ana"))
    assert code(S.send, w, "eli", ELI, RUN, "again", grant=g) == "grant_ended"


def test_under_a_gate_that_asks_a_distinct_witness_the_grantor_is_no_witness_of_her_delegate():
    w, g = space()
    w, gid = S.send(w, "eli", ELI, RUN, "to many, for Ana", grant=g, gate=("approval", {"ana", "eli", "bo"}))
    assert code(S.witness, w, "ana", ("agent", "ana"), gid) == "not_distinct"
    assert code(S.witness, w, "eli", ELI, gid) == "not_distinct"
    w = S.witness(w, "bo", ("agent", "bo"), gid)
    assert w.gated[gid]["state"] == "passed" and check(w) == []


def test_a_gate_that_asks_for_the_grantor_takes_her_yes_and_nobody_elses():
    w, g = space()
    w, gid = S.send(w, "eli", ELI, RUN, "to many, for Ana", grant=g, gate="approval")
    assert code(G.approve, w, "bo", gid, witness="grantor") == "not_the_grantor"
    w = G.approve(w, "ana", gid, witness="grantor")
    assert w.gated[gid]["state"] == "passed"


def test_an_approval_of_an_act_under_a_grant_tells_whose_before_what_state():
    """An approval of an act made under a grant tells one that may not approve it so, whether the act waits or has
    passed; only one that may is told the act has closed.

    Scenario: ana granted eli `send`; eli, under the grant, sends `agent/run` a message gated on bo's approval, and a
    second one gated on the grantor's. bo approves the first and ana the second, so each passes. Before and after the
    passes: runtime, no witness, approves the first; eli and ana approve it; bo asks the grantor's yes of the second
    (§5: until it passes, only its author and its witnesses can see a gated act; §6.3; §8.1: whose before what).

    Expected behavior:
    - runtime is told `no_power`, eli and ana `not_distinct`, and bo `not_the_grantor`, before and after the passes;
    - after the passes, bo's approval of the first and ana's yes to the second are each refused `closed`.
    """
    w, g = space()
    w, first = S.send(w, "eli", ELI, RUN, "to many, for Ana", grant=g, gate=("approval", {"bo"}))
    w, second = S.send(w, "eli", ELI, RUN, "again, for Ana", grant=g, gate="approval")
    passed = G.approve(S.witness(w, "bo", ("agent", "bo"), first), "ana", second, witness="grantor")
    for at in (w, passed):
        assert [code(G.approve, at, p, first) for p in ("runtime", "eli", "ana")] == ["no_power"] + ["not_distinct"] * 2
        assert code(G.approve, at, "bo", second, witness="grantor") == "not_the_grantor"
    assert [code(G.approve, passed, "bo", first), code(G.approve, passed, "ana", second, witness="grantor")] == \
        ["closed"] * 2


# ---- a plan under a grant, and for whom an entry is made (§1.1, §5, §10) ----
def test_a_plan_under_a_grant_is_read_again_at_its_pass_and_applied_in_the_grant():
    """A plan of a send under a grant keeps its grant: the grant is read again at its pass, and one revoked by then ends
    the plan `capacity_gone`; with the grant live, its apply is made in the grant and records for whom; and a plan to
    one seat under a grant expires at the deadline it states.

    Scenario: ana granted eli `send`; eli, as `agent/eli` under that grant, plans a send to `agent/run` and `agent/bo`.
    From that state ana revokes the grant and eli applies the plan, then applies it again; and, apart, eli applies it
    with the grant live. From the first state eli plans a send to `agent/run` alone under the grant, stating a deadline
    of 500 (§5: at the pass the plane reads again the capacity the act was made in, a hold or a grant, and one that has
    ended ends the act `capacity_gone`; an apply of a plan that no longer waits is refused `plan_ended`, saying how it
    stopped; its tasks open in its author's `send`, in that capacity; §1.1: an entry under a grant declares last for
    whom it is made; §10).

    Expected behavior:
    - applied after the revoke, the plan opens nothing, and records the plane's end of it, stating `capacity_gone`;
      applied again after that, it is refused `plan_ended`, stating how it stopped waiting, `capacity_gone`;
    - applied with the grant live, it records one entry, its `send`, by eli as `agent/eli` in the grant's capacity,
      declaring last `[for, ana]`;
    - the plan to `agent/run` alone reads as expiring at 500.
    """
    w, g = space()
    planned, plan = S.send(w, "eli", ELI, [RUN, ("agent", "bo")], "for Ana", plan=True, grant=g)
    (gid,) = planned.gated                               # the plan is the space's one gated act
    revoked = S.revoke(planned, "ana", g, as_seat=("agent", "ana"))
    ended, opened = S.apply(revoked, "eli", ELI, plan["plan"])
    assert (opened, [brief(e) for e in ended.entries[len(revoked.entries):]]) == (None, [("end", gid, "capacity_gone")])
    with pytest.raises(Refused) as again:
        S.apply(ended, "eli", ELI, plan["plan"])
    assert (again.value.code, again.value.details) == ("plan_ended", {"state": "capacity_gone"})
    applied, _ = S.apply(planned, "eli", ELI, plan["plan"])
    (sent,) = applied.entries[len(planned.entries):]
    assert (sent["act"], sent["author"], sent["declared"][-1]) == \
        ("send", dict(principal="eli", seat=ELI, capacity=g), ["for", "ana"])
    late, _ = S.send(w, "eli", ELI, RUN, "by 500", plan=True, grant=g, deadline=500)
    (one,) = late.gated
    assert S.read(late, {"gated": one})["expires"] == 500


@pytest.mark.parametrize("first, second", [("anas_grant", "none"), ("anas_grant", "bos_grant"),
                                           ("anas_grant", "anas_other_grant"), ("the_hold", "none")])
def test_a_plans_digest_holds_its_capacity_so_the_same_send_planned_in_another_capacity_is_another_plan(first, second):
    """The capacity a plan is made in, a hold or a grant, is part of its digest: the same send planned in one capacity
    and then in another, or in none, is two plans, and the first one's digest never applies the second.

    Scenario: ana granted eli `send`, then granted it `send` again, and bo granted eli `send`; `lock` is declared, and
    eli holds `lock/x` as `agent/eli`. Eli, as `agent/eli`, plans a send to `agent/run` under ana's first grant, or in
    the hold's capacity; that capacity ends (ana revokes the grant, or eli releases the hold), and eli applies the plan,
    which ends `capacity_gone`. Eli then plans the same send to `agent/run` again, in its own name, under bo's grant,
    or under ana's other grant. Eli applies the first digest, and then the second (§5: a plan waits for its author's
    own `apply` of the same digest, and its capacity, a hold or a grant, is read again at its pass; an apply of a plan
    that no longer waits is refused `plan_ended`, carrying how it stopped; §10).

    Expected behavior:
    - the second plan's digest is not the first's;
    - the first digest, applied again, is refused `plan_ended`, carrying `capacity_gone`, and opens nothing;
    - the second digest, applied, opens one task at `agent/run` in the second plan's capacity: in eli's own name with
      no `[for]`, and under a grant declaring last `[for, <its grantor>]`.
    """
    w, g = space()
    w, again = S.grant(w, "ana", "eli", {"send"}, as_seat=("agent", "ana"))
    w, by_bo = S.grant(w, "bo", "eli", {"send"}, as_seat=("agent", "bo"))
    w = S.rule(w, "owner", "role", "lock", eligible="any")
    w, hold = S.take(w, "eli", "lock", "x", as_seat=ELI)
    capacity = {"anas_grant": dict(grant=g), "the_hold": dict(capacity=hold), "none": {},
                "bos_grant": dict(grant=by_bo), "anas_other_grant": dict(grant=again)}
    w, made = S.send(w, "eli", ELI, [RUN], "planned", plan=True, **capacity[first])
    if first == "anas_grant":
        w = S.revoke(w, "ana", g, as_seat=("agent", "ana"))
    else:
        w = S.release(w, "eli", hold, as_seat=ELI)
    w, _ = S.apply(w, "eli", ELI, made["plan"])
    w, remade = S.send(w, "eli", ELI, [RUN], "planned", plan=True, **capacity[second])
    assert remade["plan"] != made["plan"]
    with pytest.raises(Refused) as stale:
        S.apply(w, "eli", ELI, made["plan"])
    assert (stale.value.code, stale.value.details) == ("plan_ended", {"state": "capacity_gone"})
    applied, opened = S.apply(w, "eli", ELI, remade["plan"])
    (sent,) = applied.entries[len(w.entries):]
    fors = [d for d in sent["declared"] if isinstance(d, list) and d[:1] == ["for"]]
    grant = capacity[second].get("grant")
    assert (sent["act"], applied.tasks[opened]["to"], sent["author"]["capacity"], fors) == \
        ("send", RUN, grant, [["for", "bo" if second == "bos_grant" else "ana"]] if grant else [])


def test_a_plan_under_a_revoked_grant_or_one_not_given_for_it_is_refused_when_it_is_made():
    """A plan of a send under a grant is looked up when it is made, as the send made at once is: under a revoked grant it
    is refused `grant_ended`; under a grant given to another, or not given for `send`, `not_granted`; and it records
    nothing.

    Scenario: ana granted eli `send`. From that state: ana revokes it; ana grants bo `send`; ana grants eli `ask`. In
    each, eli, as `agent/eli`, plans a send to `agent/run` under the grant revoked, bo's, and the one for `ask`
    (§8.1: a plan of a send is refused at its first refusal among the checks made when it is made, its capacity among
    them; §10).

    Expected behavior:
    - the plans are refused `grant_ended`, `not_granted` and `not_granted`, each leaving no entry and no gated act.
    """
    w, g = space()
    revoked = S.revoke(w, "ana", g, as_seat=("agent", "ana"))
    to_bo, for_bo = S.grant(w, "ana", "bo", {"send"}, as_seat=("agent", "ana"))
    to_ask, for_ask = S.grant(w, "ana", "eli", {"ask"}, as_seat=("agent", "ana"))
    met = []
    for at, grant in ((revoked, g), (to_bo, for_bo), (to_ask, for_ask)):
        with pytest.raises(Refused) as r:
            S.send(at, "eli", ELI, [RUN], "for Ana", plan=True, grant=grant)
        met.append((r.value.code, (r.value.world or at).entries == at.entries, len((r.value.world or at).gated)))
    assert met == [("grant_ended", True, 0), ("not_granted", True, 0), ("not_granted", True, 0)]


def test_an_entry_declares_for_whom_exactly_when_its_capacity_is_a_grant():
    """An entry declares `[for, <grantor>]`, once and last, exactly when its capacity is a grant: the `send` at a gated
    act's pass, a plan's entry and its apply's `send` among them; an entry in a hold's capacity does not; and the law
    that says so finds an entry that breaks it either way.

    Scenario: ana granted eli `send`, and `lock` is declared, eli holding `lock/x` as `agent/eli`. From that state:
    eli, under the grant, sends `agent/run` a message gated on bo's approval, and bo approves it; eli, under the grant,
    plans a send to `agent/run` and applies it; eli, in the hold's capacity, plans a send to `agent/run` and applies it
    (§1.1: last, exactly when its capacity is a grant, `[for, <grantor>]`, and no other entry; §5; §10).

    Expected behavior:
    - the `send` at the gated act's pass, the plan's entry and the apply's `send` under the grant each declare last
      `[for, ana]`, and once;
    - the apply's `send` in the hold's capacity declares no `[for]`;
    - the law holds of each state; it fails where the apply's `[for]` is taken off the entry under the grant, where
      `[for, ana]` is put on the entry in the hold's capacity, where the plan's entry declares `[for, ana]` before its
      `[waits, apply]` and so not last, and where it declares `[for, bo]`, a grantor that is not the grant's.
    """
    w, g = space()
    w = S.rule(w, "owner", "role", "lock", eligible="any")
    w, hold = S.take(w, "eli", "lock", "x", as_seat=ELI)
    gated, gid = S.send(w, "eli", ELI, RUN, "for Ana", grant=g, gate=("approval", {"bo"}))
    passed = S.witness(gated, "bo", ("agent", "bo"), gid)
    planned, plan = S.send(w, "eli", ELI, [RUN], "planned for Ana", plan=True, grant=g)
    applied, _ = S.apply(planned, "eli", ELI, plan["plan"])
    in_hold, held = S.send(w, "eli", ELI, [RUN], "from the lock", plan=True, capacity=hold)
    in_hold, _ = S.apply(in_hold, "eli", ELI, held["plan"])
    made = [e for e in passed.entries[len(gated.entries):] if e["act"] == "send"] + [planned.entries[-1]] + \
        applied.entries[len(planned.entries):]
    assert [(e["act"], e["declared"][-1], sum(d[0] == "for" for d in e["declared"] if isinstance(d, list)))
            for e in made] == [("send", ["for", "ana"], 1)] * 3
    assert [d for d in in_hold.entries[-1]["declared"] if isinstance(d, list) and d[:1] == ["for"]] == []
    assert [for_whom(x) for x in (passed, applied, in_hold)] == [[], [], []]
    not_last, wrong = copy.deepcopy(planned), copy.deepcopy(planned)
    declared = not_last.entries[-1]["declared"]
    declared.insert(-2, declared.pop())                  # `[for, ana]` before `[waits, apply]`
    wrong.entries[-1]["declared"][-1] = ["for", "bo"]
    applied.entries[-1]["declared"].pop()
    in_hold.entries[-1]["declared"].append(["for", "ana"])
    assert [len(for_whom(x)) for x in (applied, in_hold, not_last, wrong)] == [1, 1, 1, 1]

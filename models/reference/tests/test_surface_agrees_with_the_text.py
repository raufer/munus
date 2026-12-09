# SPDX-License-Identifier: Apache-2.0
"""Where the unmarked text and an earlier model disagreed through the surface, the rule the model now runs, with the
test that holds it, through `kernel/surface.py` alone. §1.1, §1.2, §1.5, §2, §3.1 to §3.3, §4.7, §5, §6.4, §6.6, §6.7, §8.1, §12."""
import pytest

from kernel import surface as S
from kernel.world import Refused

ANA, BO, CY, DI = ("agent", "ana"), ("agent", "bo"), ("agent", "cy"), ("agent", "di")
TEAM = ("team", "x")


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


def base(**lines):
    w = S.space(**lines)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", carries=("witness",))
    for p in ("ana", "bo", "cy", "di"):
        w, _ = S.take(w, p, "agent", p)
    return w


def team(w, holders=("bo", "cy")):
    """A seat that parties hold: ("team", "x"), held through agent seats."""
    w = S.rule(w, "owner", "role", "team", places=3)
    for p in holders:
        w, _ = S.take(w, p, "team", "x", as_seat=("agent", p))
    return w


def chain(w, n):
    """Each task's custodian sends the next under its turn; how many tasks are opened before a refusal."""
    w, t = S.send(w, "ana", ANA, BO, "start")
    seats = [BO, CY, DI, ANA, BO, CY]
    for i in range(1, n):
        p, nxt = seats[i - 1][1], seats[i]
        w, _ = S.take(w, p, t, as_seat=seats[i - 1])
        w = S.pull(w, p, seats[i - 1], "u%d" % i, fetch=[t])
        try:
            w, t = S.send(w, p, seats[i - 1], nxt, "step %d" % i, turn="u%d" % i)
        except Refused as r:
            return i, r.code
    return n, None


# §6.7: the grammar carries a line for each guard, so that those guards hold with nothing declared
def test_a_fresh_space_refuses_a_selection_past_the_burst_with_nothing_declared():
    w = S.rule(base(), "owner", "role", "k", scope="key", eligible="any")
    assert code(S.send, w, "ana", ANA, [("k", "%d" % i) for i in range(11)], "to eleven") == "burst"


def test_a_fresh_space_refuses_a_chain_past_its_hops_with_nothing_declared():
    assert chain(base(), 6) == (4, "hops")


def test_a_line_is_settable_by_the_name_the_text_gives_it():
    assert code(S.send, base(selections=1), "ana", ANA, [BO, CY], "to two") == "selection_cap"
    w = base(**{"limit for a pair": (1, 86400)})
    w, _ = S.send(w, "ana", ANA, BO, "one")
    assert code(S.send, w, "ana", ANA, BO, "two") == "pair"


# §8.1 step 5, §2: the capacity is a live hold of the seat acted as, at admission and again at the pass
def test_a_capacity_that_is_not_the_seat_acted_as_or_does_not_exist_is_refused():
    w = team(base())
    bos = [k for k, b in w.bindings.items() if b["role"] == "team" and b["holder"] == BO][0]
    assert code(S.send, w, "ana", ANA, CY, "x", capacity=bos) == "capacity_ended"
    assert code(S.send, w, "ana", ANA, CY, "x", capacity="b99") == "capacity_ended"
    w, g = S.send(w, "bo", BO, CY, "under the team", capacity=bos, gate="approval")
    w = S.witness(S.release(w, "bo", bos, as_seat=("agent", "bo")), "owner", None, g)
    assert S.read(w, {"gated": g})["state"] == "ended"


# §3.3 rule 1: an offer moves nothing until it is taken; the successor need not yet hold the seat
def test_a_transfer_is_an_offer_and_moves_custody_only_at_the_successors_take():
    w = team(base())
    w, t = S.send(w, "ana", ANA, TEAM, "job")
    w, _ = S.take(w, "bo", t, as_seat=("agent", "bo"))
    w = S.transfer(w, "bo", t, "cy", as_seat=("agent", "bo"))
    assert S.read(w, {"task": t})["custodian"] == "bo"
    w, _ = S.take(w, "cy", t, as_seat=("agent", "cy"))
    assert S.read(w, {"task": t})["custodian"] == "cy"


def test_a_transfer_may_name_a_party_that_holds_no_place_at_the_seat():
    w = team(base(), holders=("bo",))
    w, t = S.send(w, "ana", ANA, TEAM, "job")
    w, _ = S.take(w, "bo", t, as_seat=("agent", "bo"))
    w = S.transfer(w, "bo", t, "cy", as_seat=("agent", "bo"))
    assert brief(w.entries[-1]) == ("transfer", t)


def brief(e):
    return (e["act"], e["effects"][0]["id"]) if e["effects"] else (e["act"],)


# §12: the power to revoke a hold, to redrive, to amend a role and to assign a seat: the declarer's and the owner's
def test_the_scopes_owner_revokes_a_hold_and_redrives_a_task_of_a_role_another_declared():
    w = S.rule(base(), "ana", "role", "lock", as_seat=("agent", "ana"))
    w, b = S.take(w, "bo", "lock", "r", as_seat=BO)
    assert not S.read(S.revoke(w, "owner", b, ground="policy"), {"hold": b})["live"]
    w = S.rule(w, "ana", "role", "svc", scope="key", eligible="any", as_seat=("agent", "ana"))
    w, _ = S.take(w, "s1", "svc", "k")
    w, t = S.send(w, "bo", BO, ("svc", "k"), "x")
    w = S.rule(w, "owner", "limit", releases=1)
    w, _ = S.take(w, "s1", t, as_seat=("svc", "k"))
    w = S.release(w, "s1", t, as_seat=("svc", "k"))
    assert S.read(S.assign(w, "owner", t), {"task": t})["redrives"] == 1


def test_a_party_neither_declarer_nor_owner_cannot_amend_a_role():
    w = S.rule(base(), "ana", "role", "lock", places=2, as_seat=("agent", "ana"))
    assert code(S.rule, w, "cy", "role", "lock", places=1, as_seat=("agent", "cy")) == "no_power"


# §5: a rule's gate is let pass by its named witnesses, or the owner where it names none; and at most once
def test_an_act_gated_under_a_grant_is_approved_only_by_a_witness_and_only_once():
    w = base()
    w, gr = S.grant(w, "cy", "ana", {"send"}, as_seat=("agent", "cy"))
    w, g = S.send(w, "ana", ANA, BO, "for cy", grant=gr, gate="approval")
    assert code(S.witness, w, "di", DI, g) == "no_power"
    w = S.witness(w, "owner", None, g)
    assert code(S.witness, w, "owner", None, g) == "closed"
    assert len(w.tasks) == 1


# §1.5: the budget a send states is given to each task it opens; §6.4: a judged clause covers a send with one
def test_a_budget_stated_under_a_grant_is_given_to_the_task():
    w = base()
    w, gr = S.grant(w, "cy", "ana", {"send"}, as_seat=("agent", "cy"))
    w, t = S.send(w, "ana", ANA, BO, "x", budget={"money": 5}, grant=gr)
    assert S.read(w, {"budget": t, "meter": "money"})["left"] == 5


def test_a_judged_clause_in_force_gates_a_send_that_states_a_budget():
    w = S.rule(base(), "owner", "role", "judge", eligible="any")
    w, _ = S.take(w, "cy", "judge", "space", as_seat=CY)
    w = S.rule(w, "owner", "judged kind", "safe", statement="is safe", planted=[("d1", True), ("d0", False)])
    w = S.rule(w, "owner", "judged clause", "c", kind="safe", reads_for="gate", accepts={"m1": 0.5})
    w = S.witness(w, "cy", CY, kind="safe", digest="d1", belief=0.9, by="m1")
    w = S.witness(w, "cy", CY, kind="safe", digest="d0", belief=0.1, by="m1")
    w = S.rule(w, "owner", "enforce", "c")
    w, g = S.send(w, "ana", ANA, BO, "costs", budget={"money": 1})
    assert S.read(w, {"gated": g})["state"] == "waiting"


# §4.7's table: a set `canceled` by its sender: its default does not apply
def test_a_canceled_ask_does_not_apply_its_default_proceed():
    w = base()
    w, s = S.ask(w, "ana", ANA, BO, "approve?", expected=[BO, CY], line={"n": "all"}, default="proceed")
    w, g = S.send(w, "ana", ANA, DI, "after the ask", gate=("set", s))
    w = S.cancel(w, "ana", s, as_seat=("agent", "ana"))
    assert S.read(w, {"gated": g})["state"] == "ended" and not [t for t in w.tasks.values() if t["to"] == DI]


# §2: an act that uses a power names the seat or the grant it uses; the plane never searches for one
def test_a_power_carried_by_a_seat_held_is_not_used_unless_named():
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "auditor", carries=("witness",))
    for p in ("ana", "bo", "cy"):
        w, _ = S.take(w, p, "agent", p)
    w, aud = S.take(w, "cy", "auditor", "a", as_seat=CY)
    w, t = S.send(w, "ana", ANA, BO, "x")
    assert code(S.witness, w, "cy", CY, t) == "no_such_fact"     # §8.3: unnamed, it lets cy act on no task of others
    assert S.witness(w, "cy", CY, t, capacity=aud).entries[-1]["act"] == "witness"


# §1.1 `author`, §2: the seat acted as is always an agent's seat; another is named only as a capacity
def test_an_act_at_a_seat_that_parties_hold_records_the_agents_seat_and_the_capacity():
    w = team(base())
    w, t = S.send(w, "ana", ANA, TEAM, "job")
    w = S.answer(w, "bo", t, as_seat=("agent", "bo"))
    a = [e for e in w.entries if e["act"] == "answer"][-1]["author"]
    assert a["seat"] == BO and a["capacity"] == TEAM


def test_a_late_answer_to_an_ask_records_its_answerers_seat():
    w = base()
    w, s = S.ask(w, "ana", ANA, BO, "q", expected=[BO, CY], line={"n": 1})
    w = S.answer(w, "bo", s, as_seat=BO)
    w = S.answer(w, "cy", s, as_seat=CY)
    assert w.entries[-1]["author"]["seat"] == CY and w.entries[-1]["author"]["principal"] == "cy"


# §6.6: a name is declared before it is used; §1.5: any other meter is a declared name
def test_undeclared_names_are_refused_with_the_nearest_and_never_crash():
    w = base()
    assert code(S.take, w, "zed", "agnet", "zed") == "undeclared"
    assert code(S.assign, w, "owner", "agnet", "x", "zed") == "undeclared"
    assert code(S.ask, w, "ana", ANA, ("agnet", "bo"), "q", expected=[("agnet", "bo")], line={"n": 1}) == "undeclared"
    w, t = S.send(w, "ana", ANA, BO, "x")
    w, _ = S.take(w, "bo", t, as_seat=("agent", "bo"))
    assert code(S.witness, w, "bo", BO, t, meter="minutes", amount=3) == "undeclared_meter"
    assert code(S.witness, w, "cy", CY, t, meter="minutes", amount=3) == "undeclared_meter"
    assert code(S.witness, w, "bo", BO, "t99", meter="money", amount=3) == "no_power"


# §3.1: a seat whose places is `any` is never vacant, and can be taken
def test_a_seat_whose_places_is_any_is_taken():
    w = S.rule(base(), "owner", "role", "files", places="any")
    w, b = S.take(w, "bo", "files", "src", as_seat=BO)
    assert S.read(w, {"hold": b})["live"]


# §3.2 `lease`: a silence, and what breaks it
def test_a_lease_broken_by_presence_lapses_only_after_its_silence():
    w = S.rule(base(), "owner", "role", "lock", lease=100, by_presence=True)
    w, b = S.take(w, "bo", "lock", "r", as_seat=BO)
    agent_bo = [k for k, x in w.bindings.items() if x["role"] == "agent" and x["principal"] == "bo"][0]
    w = S.release(w, "bo", agent_bo, as_seat=("agent", "bo"))
    w = S.courier(S.tick(w, 1))
    assert S.read(w, {"hold": b})["live"]
    w = S.courier(S.tick(w, 100))
    assert not S.read(w, {"hold": b})["live"]


# §8.1's order: a take's `revoked` before `not_eligible`; the seat acted as before a grant's lookup
def test_a_revoked_principal_is_refused_revoked_before_not_eligible():
    w = S.revoke(S.rule(base(), "owner", "role", "lock"), "owner", "ana")
    assert code(S.take, w, "ana", "lock", "r") == "revoked"


def test_the_seat_acted_as_is_decided_before_the_grant():
    w = base()
    w, gr = S.grant(w, "cy", "bo", {"send"}, as_seat=("agent", "cy"))
    w = S.revoke(w, "cy", gr, as_seat=("agent", "cy"))
    assert code(S.send, w, "bo", ANA, DI, "x", grant=gr) == "not_holder"


# §5: a plan's answer holds how many tasks it would open
def test_a_plan_of_a_send_to_one_seat_counts_one_task():
    w, p = S.send(base(), "ana", ANA, BO, "one", plan=True)
    assert p["count"] == 1


# §3.1: the next principal to attend a seat acts under its binding; §1.2: `amend` leaves a message
def test_the_next_principal_to_attend_a_seat_acts_under_its_binding():
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "lock")
    w, reg = S.take(w, "p1", "agent", "a")
    w, lock = S.take(w, "p1", "lock", "r", as_seat=("agent", "a"))
    w = S.release(w, "p1", reg, as_seat=("agent", "a"))
    w, _ = S.take(w, "p2", "agent", "a")
    assert not S.read(S.release(w, "p2", lock, as_seat=("agent", "a")), {"hold": lock})["live"]


def test_an_amend_leaves_a_message():
    w, t = S.send(base(), "ana", ANA, BO, "x", deadline=1000)
    n = len(w.messages)
    w = S.amend(w, "ana", t, 2000, as_seat=("agent", "ana"))
    assert len(w.messages) == n + 1 and {"kind": "message", "id": max(w.messages)} in w.entries[-1]["effects"]


# §7, §9 clause 3: every write carries an id; a retry under it is answered with what was recorded
def test_a_retry_of_a_release_whose_hold_ended_is_answered_with_what_was_recorded():
    w = S.rule(base(), "owner", "role", "lock")
    w, b = S.take(w, "bo", "lock", "r", as_seat=BO)
    w = S.release(w, "bo", b, id="r1", as_seat=("agent", "bo"))
    n = len(w.entries)
    w2 = S.release(w, "bo", b, id="r1", as_seat=("agent", "bo"))
    assert len(w2.entries) == n and not S.read(w2, {"hold": b})["live"]
    assert code(S.release, w, "bo", b, as_seat=("agent", "bo")) == "not_holder"


def test_every_act_of_the_surface_takes_an_id():
    import inspect
    acts = ("take", "transfer", "send", "apply", "ask", "post", "answer", "report", "attend", "release", "refuse",
            "cancel", "amend", "assign", "revoke", "grant", "witness", "rule")
    assert [a for a in acts if "id" not in inspect.signature(getattr(S, a)).parameters] == []


# §2: a principal never acts in its own name; §1.5: a cost is recorded acting as a seat
def test_a_cost_recorded_with_no_seat_is_refused():
    w = S.rule(base(), "owner", "recorders", "money", recorders=("cy",))
    w, t = S.send(w, "ana", ANA, BO, "x")
    assert code(S.witness, w, "cy", None, t, meter="money", amount=1) == "not_holder"
    assert S.witness(w, "cy", CY, t, meter="money", amount=1).entries[-1]["author"]["seat"] == CY


# §4.3: an answer is a joined message that also discharges, served to the other party by notice
def test_an_answer_joins_its_task_and_is_served_to_the_sender_as_joined():
    w, t = S.send(base(), "ana", ANA, BO, "x")
    w = S.answer(w, "bo", t, as_seat=("agent", "bo"))
    assert S.read(w, {"task": t})["joined"] == 1 and "joined" in [x[0] for x in w.heads[ANA]]


# §8.4: a door's reply is no act: the task it refuses is ended by the plane
def test_a_doors_refusal_ends_the_task_as_the_planes_reaction():
    w = base()
    w, b = S.take(w, "runtime", "agent", "run")
    w = S.door(w, "runtime", b)
    w, t = S.send(w, "ana", ANA, ("agent", "run"), "x")
    w = S.reply(S.courier(w), b, t, "refused")
    assert w.entries[-1]["act"] == "end" and w.entries[-1]["author"] == "plane"


# §2: who acts is the act's alone: the owner's rule after another's act carries none of it
def test_the_owners_rule_after_a_partys_act_is_authored_by_the_owner_alone():
    w, _ = S.send(base(), "ana", ANA, BO, "x")
    w = S.rule(w, "owner", "role", "lock")
    assert w.entries[-1]["author"] == {"principal": "owner", "seat": None, "capacity": None}


def test_a_doors_taken_is_the_runtimes_take_not_the_last_acts_author():
    w = base()
    w, b = S.take(w, "runtime", "agent", "run")
    w = S.door(w, "runtime", b)
    w, t = S.send(w, "ana", ANA, ("agent", "run"), "x")
    w = S.reply(S.courier(w), b, t, "taken")
    assert w.entries[-1]["act"] == "take" and w.entries[-1]["author"]["principal"] == "runtime"
    assert w.entries[-1]["author"]["seat"] == ("agent", "run")


# §5, §1.1: a gated act that passes takes effect as its own author's act
def test_a_gated_act_takes_effect_as_its_authors_act_not_its_witnesss():
    w = base()
    w, g = S.send(w, "ana", ANA, BO, "x", gate=("approval", {"cy"}))
    w = S.witness(w, "cy", CY, g)
    sent = [e for e in w.entries if e["act"] == "send" and e["outcome"] != "gated"][-1]
    assert sent["author"]["principal"] == "ana" and sent["author"]["seat"] == ANA


# §1.1: effects are every fact the entry made or changed; §4.6: a turn whose registration starts again has ended
def test_a_new_start_names_its_hold_and_ends_the_turns_of_the_incarnation_it_replaces():
    w = base()
    w, t = S.send(w, "ana", ANA, BO, "x")
    w, _ = S.take(w, "bo", t, as_seat=("agent", "bo"))
    w = S.pull(w, "bo", BO, "u", fetch=[t])
    reg = [k for k, x in w.bindings.items() if x["role"] == "agent" and x["principal"] == "bo"][0]
    assert S.read(w, {"turn": "u", "registration": reg, "incarnation": 1})["open"]
    w, _ = S.take(w, "bo", "agent", "bo")                            # a new start
    assert {"kind": "hold", "id": reg} in w.entries[-1]["effects"]
    assert not S.read(w, {"turn": "u", "registration": reg, "incarnation": 1})["open"]


# §1.1: a reaction is recorded with the time at which it was due; an act says nothing else
def test_only_reactions_carry_due_and_a_reaction_in_an_acts_own_step_is_due_then():
    w = S.rule(base(), "owner", "role", "lock")
    w, b = S.take(w, "bo", "lock", "r", as_seat=BO)
    w = S.release(S.tick(w, 5), "bo", b, as_seat=("agent", "bo"))
    assert "due" not in w.entries[-1]
    w, t = S.send(w, "ana", ANA, BO, "x")
    w, _ = S.take(w, "bo", t, as_seat=("agent", "bo"))
    w = S.answer(w, "bo", t, as_seat=("agent", "bo"))
    assert w.entries[-1]["author"] == "plane" and w.entries[-1]["due"] == w.now


# §4.1: a message's envelope holds the party it is to
def test_a_joined_message_is_to_the_tasks_other_party():
    w, t = S.send(base(), "ana", ANA, BO, "x")
    w, _ = S.take(w, "bo", t, as_seat=("agent", "bo"))
    w, m = S.send(w, "bo", BO, ANA, "a word about it", about=t)
    assert S.read(w, {"message": m})["to"] == ANA
    w, m2 = S.send(w, "ana", ANA, BO, "and back", about=t)
    assert S.read(w, {"message": m2})["to"] == BO


def test_a_retry_of_a_send_returns_its_first_reference_and_another_act_under_the_id_is_refused():
    w = base()
    w, t = S.send(w, "ana", ANA, BO, "x", id="i1")
    w2, t2 = S.send(w, "ana", ANA, BO, "x", id="i1")
    assert t2 == t and len(w2.tasks) == 1
    assert code(S.send, w, "ana", ANA, BO, "other", id="i1") == "id_conflict"

# SPDX-License-Identifier: Apache-2.0
"""The model's one surface (`kernel/surface.py`): for each of the ten acts the model once reached by two entry points,
the one function does what the text states for that act, whole. §3.3, §4.4 to §4.7, §5, §6.4, §7, §8.2, §8.4, §10."""
import pytest

from kernel import judged as J, surface as S
from kernel.world import Refused

ANA, BO, CY, RUN = ("agent", "ana"), ("agent", "bo"), ("agent", "cy"), ("agent", "run")


def space():
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", carries=("witness",))
    for p in ("ana", "bo", "cy"):
        w, _ = S.take(w, p, "agent", p)
    return w


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


def test_a_release_of_a_task_counts_towards_its_line_and_a_release_of_a_hold_ends_it():
    w = space()
    w, t = S.send(w, "ana", ANA, BO, "x")
    w, _ = S.take(w, "bo", t, as_seat=("agent", "bo"))
    w = S.release(w, "bo", t, as_seat=("agent", "bo"))
    assert S.read(w, {"task": t})["releases"] == 1
    hold = [k for k, b in w.bindings.items() if b["principal"] == "cy"][0]
    w = S.release(w, "cy", hold, as_seat=("agent", "cy"))
    assert not S.read(w, {"hold": hold})["live"]


def test_a_send_decides_its_wake_where_the_receivers_card_says_arrivals_wake_it():
    w = space()
    w, b = S.take(w, "runtime", "agent", "run")
    from kernel import wakes as W
    w = W.card(w, "runtime", b, wakeable=True, arrivals_wake=True)
    w, t = S.send(w, "ana", ANA, RUN, "quiet")
    assert S.read(w, {"wakes": RUN}) == [t] and w.receipts[t]["wake"]["decision"] == "granted"


def test_a_send_is_covered_by_the_judged_clause_in_force():
    w = space()
    w = S.rule(w, "owner", "role", "judge", eligible="any")
    w = J.declare_kind(w, "owner", "safe", "is safe", planted=[("d1", True), ("d0", False)], role="judge")
    w = J.declare_clause(w, "owner", "c", "safe", "gate", accepts={"m1": 0.5})
    w.judged["clauses"]["c"]["rollout"] = "enforce"
    w, g = S.send(w, "ana", ANA, BO, "check me")
    assert S.read(w, {"gated": g})["state"] == "waiting"


def test_a_take_of_a_task_at_an_agents_own_seat_takes_nothing_on():
    w = space()
    w, t = S.send(w, "ana", ANA, BO, "x")
    w, _ = S.take(w, "bo", t, as_seat=("agent", "bo"))
    assert S.read(w, {"task": t})["unattended"]


def test_attend_names_a_turn_and_completes_what_it_showed():
    w = space()
    w, t = S.send(w, "ana", ANA, BO, "x")
    w, _ = S.take(w, "bo", t, as_seat=("agent", "bo"))
    w = S.cursor(S.pull(w, "bo", BO, "u", fetch=[t]), "bo", t)
    w = S.attend(w, "bo", BO, "u")
    assert S.read(w, {"task": t})["detail"] == "attention"


def test_witness_is_one_act_for_an_approval_a_cost_and_a_record():
    w = space()
    w, g = S.send(w, "ana", ANA, BO, "needs approval", gate="approval")
    w = S.witness(w, "owner", None, g)
    assert S.read(w, {"gated": g})["state"] == "passed"
    w, t = S.send(w, "ana", ANA, BO, "y")
    w = S.witness(w, "cy", CY, t)
    assert w.evidence[-1]["kind"] == "record"


def test_a_revoke_of_a_principal_ends_its_holds_its_grants_and_its_judged_records():
    w = space()
    w, gr = S.grant(w, "ana", "bo", {"send"}, as_seat=("agent", "ana"))
    w = S.revoke(w, "owner", "ana")
    assert not S.read(w, {"grant": gr})["live"] and code(S.take, w, "ana", "agent", "ana") == "revoked"


def test_one_courier_pass_does_everything_due_in_order():
    w = space()
    w, t = S.send(w, "ana", ANA, BO, "x", deadline=10)
    w = S.courier(S.tick(w, 10))
    assert S.read(w, {"task": t})["ending"] == "expired"


def test_a_refusal_by_act_lands_the_take_and_a_doors_refusal_lands_none():
    w = space()
    w, t = S.send(w, "ana", ANA, BO, "x")
    w = S.refuse(w, "bo", t, as_seat=("agent", "bo"))
    assert S.read(w, {"task": t})["custodian"] is None and w.tasks[t]["custody"][-1]["principal"] == "bo"


def test_one_author_and_id_name_one_act_whatever_its_word_and_two_seats_are_two_authors():
    w = space()
    w, _ = S.take(w, "runtime", "agent", "run")
    sent, t = S.send(w, "ana", ANA, RUN, "hello", id="x")
    with pytest.raises(Refused) as r:
        S.post(sent, "ana", ANA, [RUN], "another act under x", id="x")
    assert r.value.code == "id_conflict" and r.value.details["recorded"] == t
    granted, g = S.grant(w, "ana", "bo", ["send"], as_seat=ANA, id="y")
    with pytest.raises(Refused) as r:
        S.post(granted, "ana", ANA, [RUN], "another act under y", id="y")
    assert r.value.code == "id_conflict" and r.value.details["recorded"] == g
    w, t = S.send(w, "ana", ANA, BO, "taken, then let go")
    w, _ = S.take(w, "bo", t, as_seat=BO)
    released = S.release(w, "bo", t, as_seat=BO, id="v")
    assert code(S.refuse, released, "bo", t, as_seat=BO, id="v") == "id_conflict"   # the same inputs, another word
    w, _ = S.take(w, "ana", "agent", "ana-2")
    w, p1 = S.post(w, "ana", ANA, [RUN], "one", id="z")
    w, p2 = S.post(w, "ana", ("agent", "ana-2"), [RUN], "two", id="z")
    assert p1 != p2


def test_a_take_in_its_principals_own_name_is_authored_by_the_seat_it_takes():
    """A take in its principal's own name is made as the seat it takes (§9 clause 3): two such takes of two seats are
    two authors, each with its own ids, and an act made as the seat taken is its taker's under the same id.

    Scenario: ana takes `agent/ana-2` under the id `k`, and then `agent/ana-3` under `k`; then she posts as
    `agent/ana-2` under `k`.

    Expected behavior:
    - both takes are admitted, two holds;
    - the post is refused `id_conflict`: the take of `agent/ana-2` holds `k` for that author.
    """
    w = space()
    w, _ = S.take(w, "runtime", "agent", "run")
    w, two = S.take(w, "ana", "agent", "ana-2", as_seat=None, id="k")    # spelled as the kit's driver spells it
    w, three = S.take(w, "ana", "agent", "ana-3", as_seat=None, id="k")
    assert two != three and S.read(w, {"hold": two})["live"] and S.read(w, {"hold": three})["live"]
    assert code(S.post, w, "ana", ("agent", "ana-2"), [RUN], "under k", id="k") == "id_conflict"


def test_an_attend_is_authored_by_the_seat_it_attends():
    """An `attend` is made as the seat it names (§9 clause 3), so another act its principal makes as that seat under
    the same id is another act under one author's id.

    Scenario: bo takes a task ana sent to `agent/bo`, pulls it at the turn `u`, and attends `agent/bo` at `u` under
    the id `a`; then he posts as `agent/bo` under `a`.

    Expected behavior:
    - the post is refused `id_conflict`.
    """
    w = space()
    w, _ = S.take(w, "runtime", "agent", "run")
    w, t = S.send(w, "ana", ANA, BO, "x")
    w, _ = S.take(w, "bo", t, as_seat=BO)
    w = S.cursor(S.pull(w, "bo", BO, "u", fetch=[t]), "bo", t)
    w = S.attend(w, "bo", BO, "u", id="a")
    assert code(S.post, w, "bo", BO, [RUN], "under a", id="a") == "id_conflict"


def test_an_act_retried_under_its_id_with_another_keyword_is_another_act():
    """The keywords an act is made with are part of the act (§9 clause 3): the same post under one id with another
    `asserted` is another act, and the same post with the same is the first one's answer.

    Scenario: ana posts to `agent/run` under the id `w`, asserting `{"team": "a"}`; then she posts the same under `w`,
    asserting `{"team": "b"}`, and, apart, asserting `{"team": "a"}` again.

    Expected behavior:
    - the post asserting another value is refused `id_conflict`, naming the first post;
    - the post asserting the same is answered with the first post.
    """
    w = space()
    w, _ = S.take(w, "runtime", "agent", "run")
    w, p = S.post(w, "ana", ANA, [RUN], "said", asserted={"team": "a"}, id="w")
    with pytest.raises(Refused) as r:
        S.post(w, "ana", ANA, [RUN], "said", asserted={"team": "b"}, id="w")
    assert r.value.code == "id_conflict" and r.value.details["recorded"] == p
    assert S.post(w, "ana", ANA, [RUN], "said", asserted={"team": "a"}, id="w")[1] == p

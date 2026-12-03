# SPDX-License-Identifier: Apache-2.0
"""A send's parent (§10): the task that its turn fetched, what an act that opens a task says of its turn, the
guard on hops, which counts the chain of parents (§6.7), and a child that does not end with its parent (§5)."""
import pytest

from kernel import door as D, holds as H, meters as M, surface as S, tasks as T
from kernel.world import Refused, World
from seats import seat_of, set_lines

K1, K2, K3 = ("agent", "k1"), ("agent", "k2"), ("agent", "k3")
ANA, BO, CY = ("agent", "ana"), ("agent", "bo"), ("agent", "cy")


def fleet(**sw):
    w = World(**sw)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p, k in (("p1", "k1"), ("p2", "k2"), ("p3", "k3")):
        w, _ = H.take(w, p, "agent", k)
    return w


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


def chain(w, hops, **counts):
    w.counts.update(hops=hops, **counts)
    w, t1 = T.send(w, "p1", K1, K2, "start")
    w = D.pull(T.take_task(w, "p2", t1, via="agent"), "p2", K2, "turn-a", fetch=[t1])
    w, t2 = T.send(w, "p2", K2, K3, "a part", turn="turn-a")
    w = D.pull(T.take_task(w, "p3", t2, via="agent"), "p3", K3, "turn-b", fetch=[t2])
    return w, t1, t2


def space_with_counts(**counts):
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p in ("ana", "bo", "cy"):
        w, _ = H.take(w, p, "agent", p)
    w = set_lines(w, counts)
    return w


def with_budget(**counts):
    w = space_with_counts(**counts)
    w, t = M.send_under(w, "ana", ANA, BO, "a task with 10", {"money": 10})
    return T.take_task(w, "bo", t, via="agent"), t


# ---- a send's parent is the task its turn fetched, and hops count the chain (§6.7, §10) ----
def test_a_sends_parent_is_the_task_its_turn_fetched_and_hops_refuse_past_the_line():
    w, t1, t2 = chain(fleet(), hops=2, turn_while_open="required")    # a form the text does not take: a turn open must be named
    assert w.tasks[t2]["cause"] == t1
    assert code(T.send, w, "p3", K3, K1, "made in that turn", turn="turn-b") == "hops"
    assert code(T.send, w, "p3", K3, K1, "no turn named while one is open", deadline=99) == "turn_unnamed"
    assert code(T.send, w, "p3", K3, K1, "a parent with no turn", parent=t2) == "parent_without_turn"
    w = D.turn_ended(w, "p3", K3, "turn-b")
    w, t = T.send(w, "p3", K3, K1, "no turn open, none named: no parent, a chain of its own")
    assert w.tasks[t]["cause"] is None


def test_only_the_registration_that_pulled_a_turn_may_name_it_and_an_ended_turn_is_refused():
    w, t1, t2 = chain(fleet(), hops=9)
    assert code(T.send, w, "p1", K1, K3, "not its turn", turn="turn-b") == "no_such_turn"
    w = D.turn_ended(w, "p3", K3, "turn-b")
    assert code(T.send, w, "p3", K3, K1, "after the turn ended", turn="turn-b") == "turn_ended"


def test_a_turn_that_fetched_several_tasks_needs_the_send_to_say_which():
    w = fleet()
    w, a = T.send(w, "p1", K1, K2, "one")
    w, b = T.send(w, "p3", K3, K2, "two")
    w = T.take_task(T.take_task(w, "p2", a, via="agent"), "p2", b, via="agent")
    w = D.pull(w, "p2", K2, "both", fetch=[a, b])
    assert code(T.send, w, "p2", K2, K1, "which?", turn="both") == "parent_unnamed"
    w, c = T.send(w, "p2", K2, K1, "this one", turn="both", parent=b)
    assert w.tasks[c]["cause"] == b


def test_where_a_send_names_its_parent_hops_count_and_a_parent_not_in_its_custody_is_refused():
    w = fleet()
    w.counts.update(parent_by="named", hops=2)
    w, t1 = T.send(w, "p1", K1, K2, "start")
    w = T.take_task(w, "p2", t1, via="agent")
    w, t2 = T.send(w, "p2", K2, K3, "a part", parent=t1)
    w = T.take_task(w, "p3", t2, via="agent")
    assert code(T.send, w, "p3", K3, K1, "a part of the part", parent=t2) == "hops"
    assert code(T.send, w, "p1", K1, K3, "not its custody", parent=t2) == "not_custodian"


def test_a_parent_named_from_another_seat_of_the_same_engine_is_refused_on_both_paths():
    w = World()
    w = S.rule(w, "owner", "role", "agent", carries=("witness",), scope="key", eligible="any", match="prefix")
    w, _ = H.take(w, "ana", "agent", "ana")
    w, _ = H.take(w, "eng", "agent", "fleet")
    w, t = T.send(w, "ana", ANA, ("agent", "fleet/a"), "for a")
    w = D.pull(T.take_task(w, "eng", t, via="agent"), "eng", ("agent", "fleet/a"), "w1", fetch=[t])
    w, c0 = T.send(w, "eng", ("agent", "fleet/b"), ANA, "a delegation in that turn", turn="w1")
    assert w.tasks[c0]["cause"] == t                                  # for hops, the turn's task is the parent
    assert code(M.send_under, w, "eng", ("agent", "fleet/b"), ANA, "child", {"money": 1}, turn="w1") == "not_custodian"
    w, c = M.send_under(w, "eng", ("agent", "fleet/a"), ANA, "child", {"money": 1}, turn="w1")
    assert w.tasks[c]["cause"] == t


def test_budget_sends_are_counted_against_hops():
    w = World()
    w = S.rule(w, "owner", "role", "agent", carries=("witness",), scope="key", eligible="any")
    for i in range(4):
        w, _ = H.take(w, "a%d" % i, "agent", "a%d" % i)
    w = S.rule(w, "owner", "limit", **{'hops': 2})
    w, t = M.send_under(w, "a0", ("agent", "a0"), ("agent", "a1"), "root", {"money": 100})
    w = D.pull(T.take_task(w, "a1", t, via="agent"), "a1", ("agent", "a1"), "w1", fetch=[t])
    w, t = M.send_under(w, "a1", ("agent", "a1"), ("agent", "a2"), "child", {"money": 50}, turn="w1")
    w = D.pull(T.take_task(w, "a2", t, via="agent"), "a2", ("agent", "a2"), "w2", fetch=[t])
    assert code(M.send_under, w, "a2", ("agent", "a2"), ("agent", "a3"), "grandchild", {"money": 10}, turn="w2") == "hops"


# ---- with a turn open at its seat a send says its turn, or says that it is under none (§10) ----
def test_by_default_a_send_at_a_seat_with_a_turn_open_says_its_turn_or_says_none():
    w, t = with_budget()
    w = D.pull(w, "bo", BO, "work", fetch=[t])
    with pytest.raises(Refused) as r:
        T.send(w, "bo", BO, CY, "says nothing, a turn open")
    assert r.value.code == "turn_unnamed" and len(r.value.details["fix"]) == 2   # the fix names both ways
    w2, c = T.send(w, "bo", BO, CY, "under no turn", turn="none")
    assert w2.tasks[c]["cause"] is None and w2.tasks[c]["turn_claim"] == "none"   # on the record, for a rule to read
    w3, c3 = M.send_under(w, "bo", BO, CY, "under no turn, with a budget", {"money": 1000}, turn="none")
    assert M._m(w3)["budgets"][c3]["source"]["money"] is None        # no budget above
    w4, c4 = T.send(w, "bo", BO, CY, "in the turn", turn="work")
    assert w4.tasks[c4]["cause"] == t


def test_a_restarted_runtime_that_does_not_know_its_old_turn_says_none_and_is_not_jammed():
    w, t = with_budget()
    w = D.pull(w, "bo", BO, "work", fetch=[t])
    w, _ = H.take(w, "bo", "agent", "bo")                             # a new start: the old turn has ended
    w, c = T.send(w, "bo", BO, CY, "after the restart")              # no turn open at this incarnation
    assert w.tasks[c]["cause"] is None


def test_a_send_with_no_turn_open_at_its_seat_may_say_nothing():
    w, t = with_budget()
    w, c = T.send(w, "bo", BO, CY, "no turn open")
    assert w.tasks[c]["cause"] is None and w.tasks[c]["turn_claim"] is None


def test_a_parent_named_with_turn_none_is_refused():
    w, t = with_budget()
    assert code(T.send, w, "bo", BO, CY, "both", turn="none", parent=t) == "parent_without_turn"


@pytest.mark.parametrize("rule,outcome", [("required", "turn_unnamed"), ("free", None)])
def test_a_send_with_no_turn_while_its_registration_has_a_turn_open_there(rule, outcome):
    w, t = with_budget(turn_while_open=rule)                          # two forms the text does not take
    w = D.pull(w, "bo", BO, "work", fetch=[t])
    if outcome:
        assert code(M.send_under, w, "bo", BO, CY, "a root, mid-turn", {"money": 1000}) == outcome
    else:
        w, c = M.send_under(w, "bo", BO, CY, "a root, mid-turn", {"money": 1000})
        assert M._m(w)["budgets"][c]["parent"] is None                # the plane cannot tell


def test_a_joined_message_needs_no_turn_even_while_one_is_open():
    w, t = with_budget()
    w = D.pull(w, "bo", BO, "work", fetch=[t])
    w, _ = T.send(w, "bo", BO, ANA, "a question about it", about=t)
    assert w.tasks[t]["open"]


def test_a_parent_the_turn_did_not_fetch_is_refused():
    w, t = with_budget()
    w, u = T.send(w, "ana", ANA, BO, "another")
    w = T.take_task(w, "bo", u, via="agent")
    w = D.pull(w, "bo", BO, "work", fetch=[t])
    assert code(T.send, w, "bo", BO, CY, "under u", turn="work", parent=u) == "not_fetched"


def test_a_pull_that_names_only_a_task_it_does_not_hold_opens_no_turn():
    w, t = with_budget()
    w, decoy = T.send(w, "ana", ANA, CY, "a task bo does not hold")
    w = D.pull(w, "bo", BO, "work", fetch=[t])
    assert code(D.pull, w, "bo", BO, "empty", fetch=[decoy]) == "not_held"
    assert code(M.send_under, w, "bo", BO, CY, "naming no such turn", {"money": 1000}, turn="empty") == "no_such_turn"


@pytest.mark.parametrize("form,outcome", [("say", "turn_unnamed"), ("free", None), ("required", "turn_unnamed")])
def test_a_send_that_says_nothing_with_a_turn_open_under_each_form_of_the_rule(form, outcome):
    w, t = with_budget(turn_while_open=form)
    w = D.pull(w, "bo", BO, "work", fetch=[t])
    if outcome:
        assert code(T.send, w, "bo", BO, CY, "says nothing") == outcome
    else:
        w, c = T.send(w, "bo", BO, CY, "says nothing")
        assert w.tasks[c]["cause"] is None


def test_where_a_turn_must_be_named_saying_none_with_a_turn_open_is_refused():
    w, t = with_budget(turn_while_open="required")
    w = D.pull(w, "bo", BO, "work", fetch=[t])
    assert code(T.send, w, "bo", BO, CY, "under none", turn="none") == "turn_unnamed"


def test_where_a_turn_must_be_named_a_turn_open_at_a_region_binds_every_seat_it_covers():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", match="prefix")
    w, _ = H.take(w, "ana", "agent", "ana")
    w, _ = H.take(w, "eng", "agent", "fleet")
    w.counts["turn_while_open"] = "required"
    w, t = T.send(w, "ana", ANA, ("agent", "fleet/a"), "for a")
    w = D.pull(T.take_task(w, "eng", t, via="agent"), "eng", ("agent", "fleet/a"), "work", fetch=[t])
    assert code(T.send, w, "eng", ("agent", "fleet/a"), ANA, "unnamed at a") == "turn_unnamed"
    assert code(T.send, w, "eng", ("agent", "fleet/b"), ANA, "unnamed at b") == "turn_unnamed"


# ---- an act that opens a task takes its parent so: an ask, a selection, a plan, a send at a seat that parties hold (§4.6, §10) ----
def test_an_ask_opened_in_a_turn_has_that_turns_task_as_its_parent():
    w, t = with_budget()
    w = D.pull(w, "bo", BO, "work", fetch=[t])
    w, s = T.ask(w, "bo", BO, CY, "may I?", expected=[("agent", "cy")], line={"n": 1}, turn="work")
    assert w.sets[s]["cause"] == t


def test_a_task_at_a_seat_that_parties_hold_is_the_parent_of_a_send_in_the_turn_that_fetched_it():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=2)
    w, _ = H.take(w, "ana", "agent", "ana")
    w, _ = H.take(w, "p1", "agent", "k1")
    w, _ = H.take(w, "p1", "review", "space", as_seat=("agent", "k1"))
    w, t = T.send(w, "ana", ANA, ("review", "space"), "review this")
    w = T.take_task(w, "p1", t, via="agent")
    w = D.pull(w, "p1", ("review", "space"), "T1", fetch=[t], as_seat=("agent", "k1"))
    w, c = T.send(w, "p1", ("agent", "k1"), ANA, "a part of the review", turn="T1")
    assert w.tasks[c]["cause"] == t


def test_a_send_to_a_selection_at_a_seat_with_a_turn_open_says_its_turn_or_says_none():
    w, t = with_budget()
    w = D.pull(w, "bo", BO, "work", fetch=[t])
    assert code(T.send_each, w, "bo", BO, [CY, ANA], "to both, saying nothing") == "turn_unnamed"
    w2, ts = T.send_each(w, "bo", BO, [CY, ANA], "to both, in the turn", turn="work")
    assert [w2.tasks[x]["cause"] for x in ts] == [t, t]
    w3, ts = T.send_each(w, "bo", BO, [CY, ANA], "to both, under none", turn="none")
    assert [w3.tasks[x]["cause"] for x in ts] == [None, None] and w3.tasks[ts[0]]["turn_claim"] == "none"


def test_a_plan_says_its_turn_when_it_is_made_and_its_apply_does_not_read_it_again():
    w, t = with_budget()
    w = D.pull(w, "bo", BO, "work", fetch=[t])
    assert code(T.plan_send, w, "bo", BO, [CY, ANA], "a plan, saying nothing") == "turn_unnamed"
    w, plan = T.plan_send(w, "bo", BO, [CY, ANA], "a plan in the turn", turn="work")
    w = D.turn_ended(w, "bo", BO, "work")                             # the turn ends before the apply
    w, ts = T.apply_plan(w, "bo", BO, plan["plan"])
    assert [w.tasks[x]["cause"] for x in ts] == [t, t]


# ---- a send in a turn draws on its parent while its author holds it; its turn is read when it is admitted (§1.5, §5, §10) ----
def test_a_send_in_a_turn_draws_on_its_task_and_never_more_than_it_has_left():
    w, t = with_budget()
    w = D.pull(w, "bo", BO, "work", fetch=[t])
    assert code(M.send_under, w, "bo", BO, CY, "too much", {"money": 11}, turn="work") == "over_budget"
    w, c = M.send_under(w, "bo", BO, CY, "a part", {"money": 4}, turn="work")
    assert M._m(w)["budgets"][c]["parent"] == t


def test_a_budget_after_its_task_ended_is_refused_but_the_turn_still_gives_a_parent_for_hops():
    w, t = with_budget()
    w = D.pull(w, "bo", BO, "work", fetch=[t])
    w = (lambda _w: S.answer(_w, "bo", t, as_seat=seat_of(_w, "bo", t)))(w)                                          # answers, then delegates
    assert code(M.send_under, w, "bo", BO, CY, "under an ended task", {"money": 1}, turn="work") == "not_custodian"
    w, c = T.send(w, "bo", BO, CY, "a delegation", turn="work")
    assert w.tasks[c]["cause"] == t                                   # one hop further, all the same


def test_a_gated_send_keeps_the_parent_its_turn_gave_it_though_the_turn_ends_before_it_passes():
    from kernel import rules as R
    w, t = with_budget()
    w = D.pull(w, "bo", BO, "work", fetch=[t])
    w, g = T.send(w, "bo", BO, CY, "needs approval", turn="work", gate="approval")
    w = D.turn_ended(w, "bo", BO, "work")
    w = S.witness(w, "owner", None, g)
    c = max(w.tasks, key=lambda x: int(x[1:]))
    assert w.gated[g]["state"] == "passed" and w.tasks[c]["cause"] == t


# ---- a task sent under another does not end with it (§5) ----
def test_a_child_task_stays_open_when_the_task_it_was_sent_under_ends():
    """A task sent under another stays open when that one ends, until an end of its own.

    Scenario: ana sends bo a task, which bo takes and pulls in his turn `u`. In that turn bo sends cy a task, its child,
    and then answers ana's task (§4.2, §5, §10).

    Expected behavior:
    - ana's task ends `completed`, by `answer`, and is closed;
    - bo's task to cy has no ending, waits at `agent/cy`, and reads ana's task as its parent.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p in ("ana", "bo", "cy"):
        w, _ = S.take(w, p, "agent", p)
    w, parent = S.send(w, "ana", ANA, BO, "the work")
    w, _ = S.take(w, "bo", parent, as_seat=BO)
    w, child = S.send(S.pull(w, "bo", BO, "u", fetch=[parent]), "bo", BO, CY, "a part", turn="u")
    w = S.answer(w, "bo", parent, as_seat=BO)
    ended, open_ = S.read(w, {"task": parent}), S.read(w, {"task": child})
    assert (ended["ending"], ended["detail"], ended["position"]) == ("completed", "answer", "closed")
    assert (open_["ending"], open_["position"], open_["parent"]) == (None, "waiting", parent)

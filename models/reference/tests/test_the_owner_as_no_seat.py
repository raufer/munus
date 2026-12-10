# SPDX-License-Identifier: Apache-2.0
"""The scope's owner acting as no seat (§1.1, §2, §4.5, §4.7, §8.1): only the owner acts so, and any other party
acting as no seat is refused `not_holder` before anything else. The owner's act on a task as its holder is decided by
whether it holds the task's seat; its answer of an ask is made as no member seat; and its addition to an ask looks up
the set and the members it adds, then is decided by who asked."""
import pytest

from kernel import surface as S
from kernel.world import Refused, World

ANA, BO, CY, OWN = ("agent", "ana"), ("agent", "bo"), ("agent", "cy"), ("agent", "owner")
REVIEW = ("review", "space")


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


def space():
    """ana, bo, cy, di and the owner each register their agent's seat, and ana and bo bind `review/space`."""
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=2)
    for p in ("ana", "bo", "cy", "di", "owner"):
        w, _ = S.take(w, p, "agent", p)
    for p, at in (("ana", ANA), ("bo", BO)):
        w, _ = S.take(w, p, "review", "space", as_seat=at)
    return w


def asked(w, principal, at):
    """`principal`, as `at`, asks bo, expecting ana and bo, under a line of two."""
    return S.ask(w, principal, at, BO, "q", expected=[ANA, BO], line={"n": 2})


def test_the_owners_act_as_no_seat_on_a_task_at_a_seat_it_does_not_hold_is_refused_as_a_strangers():
    """The scope's owner, acting as no seat on a task at a seat it does not hold, is no holder of the task: its take
    is refused `not_holder`, its take of the amendment `no_offer`, and each other act of a holder `not_custodian`; any
    other party acting as no seat is refused `not_holder`, before anything else.

    Scenario: cy, as `agent/cy`, sends bo a task. The owner, as no seat, takes it, takes its amendment, reports on it,
    reports it complete, answers it, refuses it and releases it; di, as no seat, does each too (§1.1, §2, §4.4, §4.5,
    §8.1).

    Expected behavior:
    - the owner's take is refused `not_holder`, its take of the amendment `no_offer`, and its reports, answer, refuse
      and release `not_custodian`;
    - di's are each refused `not_holder`.
    """
    w = space()
    w, t = S.send(w, "cy", CY, BO, "x")
    acts = (lambda who: S.take(w, who, t, task=True), lambda who: S.take(w, who, t, amend=True),
            lambda who: S.report(w, who, t), lambda who: S.report(w, who, t, completion=True),
            lambda who: S.answer(w, who, t), lambda who: S.refuse(w, who, t), lambda who: S.release(w, who, t))
    assert [code(act, "owner") for act in acts] == ["not_holder", "no_offer"] + ["not_custodian"] * 5
    assert [code(act, "di") for act in acts] == ["not_holder"] * 7


def test_the_owners_answer_as_no_seat_of_a_task_at_its_own_agents_seat_is_that_seats():
    """The scope's owner, acting as no seat, answers a task at the agent's seat it holds: the answer lands the take and
    ends the task, each recorded as that seat, as its holder's own act.

    Scenario: cy, as `agent/cy`, sends the owner's agent's seat `agent/owner` a task; the owner, as no seat, answers it
    (§1.1, §4.3, §4.5, §8.4, rule 3).

    Expected behavior:
    - the answer is admitted: the take and then the answer, each by the owner as `agent/owner`;
    - the task is closed.
    """
    w = space()
    w, t = S.send(w, "cy", CY, OWN, "x")
    before = len(w.entries)
    w = S.answer(w, "owner", t)
    assert [(e["author"]["seat"], e["act"]) for e in w.entries[before:before + 2]] == [(OWN, "take"), (OWN, "answer")]
    assert not w.tasks[t]["open"]


def test_the_owners_answer_of_an_ask_as_no_seat_is_refused_not_custodian_whoever_asked():
    """The scope's owner, acting as no seat, answers no ask: no seat sees a set, so each answer naming one is refused as
    an answer of a task it may not read, whoever asked, open or closed, and a set of copies alike; any other party
    acting as no seat is refused `not_holder`.

    Scenario: cy, as `agent/cy`, asks bo, expecting ana and bo; the owner does the same as `agent/owner`; cy sends
    `review/space` two copies under a line of one. The owner, as no seat, answers each set; di, as no seat, answers
    cy's ask. Then cy cancels its ask, and the owner answers it again (§4.7, §8.1, §8.3).

    Expected behavior:
    - each of the owner's answers is refused `not_custodian`;
    - di's is refused `not_holder`.
    """
    w = space()
    w, theirs = asked(w, "cy", CY)
    w, own = asked(w, "owner", OWN)
    w, lined = S.send(w, "cy", CY, REVIEW, "x", copies=2, line={"n": 1})
    assert [code(S.answer, w, "owner", s) for s in (theirs, own, lined)] == ["not_custodian"] * 3
    assert code(S.answer, w, "di", theirs) == "not_holder"
    w = S.cancel(w, "cy", theirs, as_seat=CY)
    assert code(S.answer, w, "owner", theirs) == "not_custodian"


def test_the_owners_answer_as_no_seat_naming_no_fact_is_refused_not_custodian():
    """The scope's owner's answer made as no seat of an id that names no task and no set is refused as an answer of a
    task it may not read, as any answer of a set it does not see is.

    Scenario: the owner, as no seat, answers `s99`, which names nothing (§4.7, §8.1, "Whose before what").

    Expected behavior:
    - the answer is refused `not_custodian`.
    """
    assert code(S.answer, space(), "owner", "s99") == "not_custodian"


def test_the_owners_addition_as_no_seat_to_an_ask_another_made_is_refused_not_owed_open_or_closed():
    """The scope's owner, acting as no seat, adds to an ask another principal made: whose it is comes before whether it
    is open, so the addition is refused `not_owed` before and after the ask's close; any other party acting as no seat
    is refused `not_holder`.

    Scenario: cy, as `agent/cy`, asks bo, expecting ana and bo. The owner, as no seat, adds `agent/di`; di, as no seat,
    does too. Then cy cancels its ask, and the owner adds `agent/di` again (§1.1, §4.7, §8.1).

    Expected behavior:
    - the owner's additions are each refused `not_owed`;
    - di's is refused `not_holder`.
    """
    w = space()
    w, s = asked(w, "cy", CY)
    assert code(S.ask, w, "owner", None, add_to=s, members=[("agent", "di")]) == "not_owed"
    assert code(S.ask, w, "di", None, add_to=s, members=[("agent", "di")]) == "not_holder"
    w = S.cancel(w, "cy", s, as_seat=CY)
    assert code(S.ask, w, "owner", None, add_to=s, members=[("agent", "di")]) == "not_owed"


def test_the_owners_addition_as_no_seat_looks_up_the_set_and_its_members_before_whose_the_ask_is():
    """The scope's owner's addition to an ask made as no seat looks up what it names first: an id that names no set is
    a lookup that missed, a set of copies has no expected set to add to, and each member it adds is looked up in turn,
    a name that is no seat and a seat of a role not declared each refused `undeclared`, whoever asked.

    Scenario: cy, as `agent/cy`, asks bo, expecting ana and bo; the owner does the same as `agent/owner`; cy sends
    `review/space` two copies under a line of one. The owner, as no seat, adds `agent/di` to `s99` and to the set of
    copies; then, to each ask, adds `agnet/x`, a seat of a role not declared, and `di`, a name that is no seat (§4.7,
    §6.6, §8.1).

    Expected behavior:
    - the addition to `s99` is refused `no_such_fact`, and to the set of copies `not_an_ask`;
    - each addition of `agnet/x` or of `di` is refused `undeclared`, to cy's ask and to the owner's alike.
    """
    w = space()
    w, theirs = asked(w, "cy", CY)
    w, own = asked(w, "owner", OWN)
    w, lined = S.send(w, "cy", CY, REVIEW, "x", copies=2, line={"n": 1})
    di = [("agent", "di")]
    assert [code(S.ask, w, "owner", None, add_to=s, members=di) for s in ("s99", lined)] == ["no_such_fact",
                                                                                            "not_an_ask"]
    assert [code(S.ask, w, "owner", None, add_to=s, members=m)
            for s in (theirs, own) for m in ([("agnet", "x")], ["di"])] == ["undeclared"] * 4


def test_the_owners_addition_as_no_seat_to_an_ask_it_made_as_its_agents_seat_is_the_askers():
    """The scope's owner, acting as no seat, adds to an ask it made as its agent's seat: the addition is that asker's,
    recorded as the seat it asked as; once the ask has closed, it is refused `closed`.

    Scenario: the owner, as `agent/owner`, asks bo, expecting ana and bo, and then, as no seat, adds `agent/di`. In a
    second space the owner cancels its ask as `agent/owner` and then adds `agent/di` as no seat (§1.1, §4.7).

    Expected behavior:
    - the first addition is admitted, recorded as `agent/owner`, and `agent/di` joins the expected set;
    - the second is refused `closed`.
    """
    w = space()
    w, s = asked(w, "owner", OWN)
    closed = S.cancel(w, "owner", s, as_seat=OWN)
    added = S.ask(w, "owner", None, add_to=s, members=[("agent", "di")])
    added = added[0] if isinstance(added, tuple) else added
    assert added.entries[-1]["author"]["seat"] == OWN and ("agent", "di") in added.sets[s]["expected"]
    assert code(S.ask, closed, "owner", None, add_to=s, members=[("agent", "di")]) == "closed"

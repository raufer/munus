# SPDX-License-Identifier: Apache-2.0
"""A transfer and its successor, by seat (§3.3, §4.4, §8.1): custody is held as the agent's seat a take was made as, a
transfer is its custodian's act as that seat, a successor's acts are recorded as the seat it took the task as, and a
former custodian's late act is decided by the seat it held the task as."""
import pytest

from kernel import surface as S
from kernel.props import check
from kernel.world import Refused, World

MO, NIA, OLA = ("agent", "mo"), ("agent", "nia"), ("agent", "ola")
NIA2 = ("agent", "nia-2")


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


def space():
    """mo at `agent/mo`, nia at `agent/nia` and `agent/nia-2`, ola at `agent/ola`; mo sends `agent/nia` a task, and
    nia's runtime takes it as `agent/nia`."""
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p, k in (("mo", "mo"), ("nia", "nia"), ("nia", "nia-2"), ("ola", "ola")):
        w, _ = S.take(w, p, "agent", k)
    w, t = S.send(w, "mo", MO, NIA, "a job")
    w, _ = S.take(w, "nia", t, as_seat=NIA)
    return w, t


def author(w):
    a = w.entries[-1]["author"]
    return w.entries[-1]["act"], a["principal"], a["seat"]


def test_a_transfer_is_its_custodians_act_as_the_seat_it_holds_the_custody_as():
    """A transfer of a task is decided by the seat it is made as, as every act on the task is: made as another seat of
    the custodian's principal, it is refused as the answer is.

    Scenario: nia holds mo's task as `agent/nia`. nia transfers it to ola as `agent/nia-2`, and answers it as
    `agent/nia-2`; then transfers it to ola as `agent/nia` (§3.3 rule 1; §4.4: the custody is held as the seat the take
    was made as).

    Expected behavior:
    - the transfer as `agent/nia-2` is refused `cannot_hand`, and the answer as `agent/nia-2` `not_custodian`;
    - the transfer as `agent/nia` is admitted, recorded as nia at `agent/nia`.
    """
    w, t = space()
    assert code(S.transfer, w, "nia", t, "ola", as_seat=NIA2) == "cannot_hand"
    assert code(S.answer, w, "nia", t, as_seat=NIA2) == "not_custodian"
    w = S.transfer(w, "nia", t, "ola", as_seat=NIA)
    assert author(w) == ("transfer", "nia", NIA) and check(w) == []


@pytest.mark.parametrize("act", ["report", "answer", "release", "refuse", "complete"])
def test_a_successors_acts_are_each_recorded_as_the_seat_it_took_the_task_as(act):
    """A successor that holds no place at the task's seat takes the task as the agent's seat it names, and each of its
    acts on the task is recorded as that seat, by its principal.

    Scenario: nia, holding mo's task as `agent/nia`, transfers it to ola, who takes it as `agent/ola`; then ola makes
    one act on it as `agent/ola`: a report, an answer, a release, a refusal or a completion report (§4.4: a successor
    acts on the task only as the seat it took it as; §2: an act is recorded as the seat it is made as).

    Expected behavior:
    - the take is recorded as ola at `agent/ola`;
    - the act is recorded as ola at `agent/ola`, never at the task's seat `agent/nia`.
    """
    w, t = space()
    w = S.transfer(w, "nia", t, "ola", as_seat=NIA)
    w, _ = S.take(w, "ola", t, as_seat=OLA)
    assert author(w) == ("take", "ola", OLA)
    made = {"report": lambda w: S.report(w, "ola", t, as_seat=OLA),
            "answer": lambda w: S.answer(w, "ola", t, as_seat=OLA),
            "release": lambda w: S.release(w, "ola", t, as_seat=OLA),
            "refuse": lambda w: S.refuse(w, "ola", t, as_seat=OLA),
            "complete": lambda w: S.report(S.report(w, "ola", t, as_seat=OLA), "ola", t, completion=True, as_seat=OLA)}
    n = len(w.entries)
    w = made[act](w)
    authors = {(e["act"], e["author"]["principal"], e["author"]["seat"])
               for e in w.entries[n:] if e["author"] != "plane"}
    assert authors and all((p, seat) == ("ola", OLA) for _, p, seat in authors) and check(w) == []


def test_a_successors_take_of_an_amendment_is_recorded_as_the_seat_it_took_the_task_as():
    """A successor's take of an amendment offered is its act as the seat it holds the custody as, recorded so.

    Scenario: nia transfers mo's task to ola, who takes it as `agent/ola`; mo amends the task to an earlier deadline,
    which is an offer; ola takes the amendment as `agent/ola` (§7: an earlier deadline is offered, and taken by the
    custodian; §4.4: a successor acts on the task only as the seat it took it as).

    Expected behavior:
    - the take of the amendment is recorded as ola at `agent/ola`, and the deadline is the one offered.
    """
    w, t = space()
    w = S.transfer(w, "nia", t, "ola", as_seat=NIA)
    w, _ = S.take(w, "ola", t, as_seat=OLA)
    w = S.amend(w, "mo", t, 3_600, as_seat=MO)
    w, _ = S.take(w, "ola", t, as_seat=OLA, amend=True)
    assert author(w) == ("take", "ola", OLA)
    assert w.tasks[t]["deadline"] == 3_600 and check(w) == []


def ended(how):
    """mo's task, once nia's custody of it as `agent/nia` has ended: mo canceled it; or nia handed it on to ola, who
    took it as `agent/ola` and answered it."""
    w, t = space()
    if how == "canceled":
        return S.cancel(w, "mo", t, as_seat=MO), t
    w = S.transfer(w, "nia", t, "ola", as_seat=NIA)
    w, _ = S.take(w, "ola", t, as_seat=OLA)
    return S.answer(w, "ola", t, as_seat=OLA), t


LATE = {"answer": lambda w, t, seat: S.answer(w, "nia", t, as_seat=seat),
        "completion report": lambda w, t, seat: S.report(w, "nia", t, completion=True, as_seat=seat)}


@pytest.mark.parametrize("how", ["canceled", "handed on"])
@pytest.mark.parametrize("act", list(LATE))
def test_a_late_act_is_decided_by_the_seat_its_author_held_the_task_as(act, how):
    """A late answer or completion report by a former custodian is decided by the seat it held the task as, as every
    act on a custody is: made as another of its principal's seats it is refused, and made as that seat it is recorded
    as that seat.

    Scenario: nia holds mo's task as `agent/nia`; the task ends, canceled by mo, or answered by ola once nia handed it
    on. nia then makes the late act as `agent/nia-2`, then as `agent/nia` (§4.5: an act after the end is late, and
    counts for nothing; §8.1: of a task its author held, as the seat it held it as; §2, §4.4).

    Expected behavior:
    - the act as `agent/nia-2` is refused `not_custodian`;
    - the act as `agent/nia` is admitted, late, recorded as nia at `agent/nia`.
    """
    w, t = ended(how)
    assert code(LATE[act], w, t, NIA2) == "not_custodian"
    w = LATE[act](w, t, NIA)
    assert author(w) == (w.entries[-1]["act"], "nia", NIA) and "late" in w.entries[-1]["declared"]
    assert check(w) == []

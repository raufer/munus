# SPDX-License-Identifier: Apache-2.0
"""Who sees a fact (§8.3): as the seat an act is made as, a party sees a fact exactly when the plane would
let it, as that seat, act on the fact or read it. Each test names one party the plane lets act on a thread, and holds
that it sees the thread, by a message about it, an answer naming it or a record over it; and one it does not let, which
is refused as about an id that names nothing."""
import pytest

from kernel import surface as S
from kernel.entry import brief
from kernel.world import Refused, World

PIA, QUIN, RAE, UMA = ("agent", "pia"), ("agent", "quin"), ("agent", "rae"), ("agent", "uma")
FRONT = ("desk", "front")


def space(**desk):
    """pia, quin, rae and uma, each at its own agent's seat; `desk`, a role whose seats parties hold, declared as
    given."""
    w = S.rule(World(), "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "desk", eligible="any", **desk)
    for p in ("pia", "quin", "rae", "uma"):
        w, _ = S.take(w, p, "agent", p)
    return w


def code(fn, *a, **kw):
    """The act's outcome: `admitted`, or the code it is refused with."""
    try:
        fn(*a, **kw)
    except Refused as r:
        return r.code
    return "admitted"


def told(fn, w, *a, **kw):
    """A refused act's code and the words of each entry it recorded on its way."""
    with pytest.raises(Refused) as r:
        fn(w, *a, **kw)
    kept = r.value.world if r.value.world is not None else w
    return r.value.code, [brief(e) for e in kept.entries[len(w.entries):]]


def test_a_hold_that_covers_a_tasks_seat_sees_the_task_as_it_may_take_it():
    """A seat that holds a region covering a task's seat sees the task, as it may take it.

    Scenario: `desk` matches by prefix; quin holds `desk/front` as `agent/quin`. pia sends `desk/front/a` a task. As
    `agent/quin`, quin sends uma a message about the task, and takes the task; rae, as `agent/rae`, sends uma a message
    about it (§3.1: a region covers the seats under it; §4.3; §8.3).

    Expected behavior:
    - quin's message is admitted, opening a task of its own, and quin's take is admitted;
    - rae's is refused `no_such_fact`.
    """
    w = space(match="prefix")
    w, _ = S.take(w, "quin", "desk", "front", as_seat=QUIN)
    w, t = S.send(w, "pia", PIA, ("desk", "front/a"), "at a key under front")
    assert [code(S.send, w, "quin", QUIN, UMA, "about it", about=t), code(S.take, w, "quin", t, as_seat=QUIN, task=True),
            code(S.send, w, "rae", RAE, UMA, "about it", about=t)] == ["admitted", "admitted", "no_such_fact"]


def test_a_hold_past_its_term_is_ended_before_sight_rests_on_it():
    """A hold that sight would rest on is brought up to date first: one past its term has ended, so it lets nothing be
    seen, and its end, the author's own fact, is recorded.

    Scenario: `desk` holds for a term of 50; quin holds `desk/front` as `agent/quin`, and pia sends `desk/front` a task,
    and a selection of `desk/front` and `agent/uma` under the line `one`. At 100, as `agent/quin`, quin sends rae a
    message about the task, and answers the selection (§8.1, step 4: what is due comes first; "Whose before what").

    Expected behavior:
    - the message is refused `no_such_fact`, recording the end of quin's hold, `expired`, alone;
    - the answer is refused `not_custodian`, recording the same.
    """
    w = space(term=50)
    w, _ = S.take(w, "quin", "desk", "front", as_seat=QUIN)
    hold = next(b for b, x in w.bindings.items() if x["holder"] == QUIN)
    w, t = S.send(w, "pia", PIA, FRONT, "for the desk")
    w, s = S.send(w, "pia", PIA, [FRONT, UMA], "either of you", line={"n": 1})
    w = S.tick(w, 100)
    assert told(S.send, w, "quin", QUIN, RAE, "re", about=t) == ("no_such_fact", [("end", hold, "expired")])
    assert told(S.answer, w, "quin", s, as_seat=QUIN) == ("not_custodian", [("end", hold, "expired")])


def test_a_copys_stakeholders_see_its_message():
    """A copy's stakeholders see its message: a holder of the copy's seat, its custodian, and a former custodian.

    Scenario: quin holds `desk/front` as `agent/quin`; pia sends `desk/front` a task. As `agent/quin`, quin sends rae a
    message about the task's message while it waits; again once quin has taken the task; and again once quin has
    released the task and the hold. uma, as `agent/uma`, sends rae a message about it (§4.2: a copy's stakeholders may
    read its message; §8.3).

    Expected behavior:
    - quin's three are admitted;
    - uma's is refused `no_such_fact`.
    """
    w = space()
    w, hold = S.take(w, "quin", "desk", "front", as_seat=QUIN)
    w, t = S.send(w, "pia", PIA, FRONT, "for the desk")
    m = w.tasks[t]["message"]
    taken, _ = S.take(w, "quin", t, as_seat=QUIN)
    former = S.release(S.release(taken, "quin", t, as_seat=QUIN), "quin", hold, as_seat=QUIN)
    assert [code(S.send, x, "quin", QUIN, RAE, "re", about=m) for x in (w, taken, former)] == ["admitted"] * 3
    assert code(S.send, w, "uma", UMA, RAE, "re", about=m) == "no_such_fact"


def test_a_former_custodian_sees_the_task_and_the_holders_of_a_copys_seat_see_its_set():
    """A former custodian sees the task it held, and its set; the holders of a copy's seat see the copy's set, and
    answer it on the copy.

    Scenario: quin holds `desk/front` as `agent/quin`; pia sends a selection of `desk/front` and `agent/uma` under the
    line `one`. As `agent/quin`, quin sends rae a message about the set, and answers the set; then quin takes the copy
    at `desk/front`, releases it and the hold, and sends rae a message about the copy and about the set. rae, as
    `agent/rae`, sends uma a message about the set (§4.7; §8.3).

    Expected behavior:
    - quin's message about the set is admitted and its answer refused `answer_a_copy`, holder of the copy's seat;
    - once a former custodian, quin's messages about the copy and the set are admitted;
    - rae's is refused `no_such_fact`.
    """
    w = space()
    w, hold = S.take(w, "quin", "desk", "front", as_seat=QUIN)
    w, s = S.send(w, "pia", PIA, [FRONT, UMA], "either of you", line={"n": 1})
    copy = next(c for c in w.sets[s]["copies"] if w.tasks[c]["to"] == FRONT)
    assert [code(S.send, w, "quin", QUIN, RAE, "re", about=s), code(S.answer, w, "quin", s, as_seat=QUIN)] == \
        ["admitted", "answer_a_copy"]
    held, _ = S.take(w, "quin", copy, as_seat=QUIN)
    former = S.release(S.release(held, "quin", copy, as_seat=QUIN), "quin", hold, as_seat=QUIN)
    assert [code(S.send, former, "quin", QUIN, RAE, "re", about=x) for x in (copy, s)] == ["admitted"] * 2
    assert code(S.send, w, "rae", RAE, UMA, "re", about=s) == "no_such_fact"


def test_a_selections_addressee_sees_its_message():
    """Each addressee of a selection sees the selection's message, as it is one of the seats the message is to.

    Scenario: pia sends a selection of `agent/quin` and `agent/uma` under the line `one`. As `agent/quin`, quin sends
    rae a message about the selection's message; rae, as `agent/rae`, sends uma one (§4.2: a copy's addressee is one of
    its message's `to`; §8.3).

    Expected behavior:
    - quin's is admitted; rae's is refused `no_such_fact`.
    """
    w = space()
    w, s = S.send(w, "pia", PIA, [QUIN, UMA], "either of you", line={"n": 1})
    m = w.sets[s]["message"]
    assert [code(S.send, w, "quin", QUIN, RAE, "re", about=m), code(S.send, w, "rae", RAE, UMA, "re", about=m)] == \
        ["admitted", "no_such_fact"]


def test_a_selections_addressee_sees_its_message_once_its_copy_has_left_storage():
    """A selection's addressee sees its message as a seat it is to, and not only through its copy: once the copies
    have closed and left storage, it still sees the message.

    Scenario: pia sends a selection of `agent/quin` and `agent/uma` under the line `one`, and cancels it; both copies
    then leave storage (the model's own step; §4.2). As `agent/quin`, quin sends rae a message about the selection's
    message; rae, as `agent/rae`, sends uma one (§8.3: a message is seen by each seat it is to).

    Expected behavior:
    - quin's is admitted; rae's is refused `no_such_fact`.
    """
    from kernel import tasks as T
    w = space()
    w, s = S.send(w, "pia", PIA, [QUIN, UMA], "either of you", line={"n": 1})
    m, copies = w.sets[s]["message"], list(w.sets[s]["copies"])
    w = S.cancel(w, "pia", s, as_seat=PIA)
    for c in copies:
        w = T.retire(w, c)
    assert [code(S.send, w, "quin", QUIN, RAE, "re", about=m), code(S.send, w, "rae", RAE, UMA, "re", about=m)] == \
        ["admitted", "no_such_fact"]


@pytest.mark.parametrize("who", ["the seat it is served at", "a holder of a member seat"])
def test_the_seat_an_ask_is_served_at_and_a_holder_of_a_member_seat_see_the_ask(who):
    """An ask is seen as the seat it is served at and as a seat that holds a member seat, as it is in their head or
    their seat's: their answer is refused `not_asked`, the answer of one that sees it, and their message about it is
    admitted. Its message is to the seat it is served at alone, so a member sees the ask and not its message.

    Scenario: quin holds `desk/front` as `agent/quin`. pia asks `agent/quin`, expecting `agent/uma`; or asks
    `agent/uma`, expecting `desk/front`. As `agent/quin`, quin answers the ask, and sends rae a message about it and
    about its message (§4.7: it is served at the seat it is `to`; §8.3).

    Expected behavior:
    - the answer is refused `not_asked`, and the message about the ask is admitted;
    - the message about its message is admitted as the seat it is served at, and refused `no_such_fact` as the
      holder of a member seat.
    """
    w = space()
    w, _ = S.take(w, "quin", "desk", "front", as_seat=QUIN)
    if who == "the seat it is served at":
        w, s = S.ask(w, "pia", PIA, QUIN, "agree?", expected=[UMA], line={"n": 1})
    else:
        w, s = S.ask(w, "pia", PIA, UMA, "agree?", expected=[FRONT], line={"n": 1})
    m = w.sets[s]["message"]
    assert [code(S.answer, w, "quin", s, as_seat=QUIN), code(S.send, w, "quin", QUIN, RAE, "re", about=s),
            code(S.send, w, "quin", QUIN, RAE, "re", about=m)] == \
        ["not_asked", "admitted", "admitted" if who == "the seat it is served at" else "no_such_fact"]


def test_a_posts_audience_sees_the_post():
    """A post is seen as a seat of its audience.

    Scenario: pia posts to the audience `agent/quin`. As `agent/quin`, quin sends rae a message about the post; rae,
    as `agent/rae`, sends uma one (§4.3; §8.3: a fact's audience).

    Expected behavior:
    - quin's is admitted; rae's is refused `no_such_fact`.
    """
    w = space()
    w, p = S.post(w, "pia", PIA, {QUIN}, "for quin to read")
    assert [code(S.send, w, "quin", QUIN, RAE, "re", about=p), code(S.send, w, "rae", RAE, UMA, "re", about=p)] == \
        ["admitted", "no_such_fact"]


def test_a_witness_of_a_task_it_may_not_see_is_refused_as_of_no_task_and_records_nothing():
    """The power to witness lets a seat act on any task, so a seat that holds it sees the task; a record by one that
    neither holds it nor sees the task, as the seat it is made as, is refused as one over an id that names no task,
    and records nothing; one that sees the task without the power is refused `no_power`.

    Scenario: `review`, a role of two places, carries `witness`, and rae holds `review/space` as `agent/rae`. pia sends
    `agent/quin` a task. rae witnesses it as `agent/rae`, in the capacity of her review hold; uma, as `agent/uma`,
    witnesses it, and witnesses `t99`, which names nothing; pia, as `agent/pia`, witnesses it (§6.3; §12: the power to
    witness; §8.1, "Whose before what").

    Expected behavior:
    - rae's is admitted;
    - uma's two are refused `no_such_fact`, alike, recording nothing;
    - pia's is refused `no_power`.
    """
    w = space()
    w = S.rule(w, "owner", "role", "review", eligible="any", places=2, carries=("witness",))
    w, review = S.take(w, "rae", "review", "space", as_seat=RAE)
    w, t = S.send(w, "pia", PIA, QUIN, "x")
    assert code(S.witness, w, "rae", RAE, t, capacity=review) == "admitted"
    assert told(S.witness, w, "uma", UMA, t) == told(S.witness, w, "uma", UMA, "t99") == ("no_such_fact", [])
    assert code(S.witness, w, "pia", PIA, t) == "no_power"


def test_a_fact_that_is_no_thread_is_seen_as_the_seat_that_may_act_on_it():
    """A hold is seen as the seat that holds it or that it is a registration of, not as another seat of the same
    principal; a grant, by its grantor and its grantee as any seat they attend.

    Scenario: pia also registers `agent/pia2`; pia grants quin `send` as `agent/pia`. pia sends rae a message about her
    registration of `agent/pia`, as `agent/pia` and as `agent/pia2`; quin, as `agent/quin`, and uma, as `agent/uma`,
    send rae a message about the grant (§4.3: about a fact that is no thread, `not_a_thread`; §8.3).

    Expected behavior:
    - as `agent/pia`, `not_a_thread`; as `agent/pia2`, `no_such_fact`;
    - quin's `not_a_thread`, uma's `no_such_fact`.
    """
    w = space()
    w, _ = S.take(w, "pia", "agent", "pia2")
    mine = next(b for b, x in w.bindings.items() if x["holder"] == "pia" and (x["role"], x["region"]) == PIA)
    w, g = S.grant(w, "pia", "quin", {"send"}, as_seat=PIA)
    assert [code(S.send, w, "pia", PIA, RAE, "re", about=mine),
            code(S.send, w, "pia", ("agent", "pia2"), RAE, "re", about=mine)] == ["not_a_thread", "no_such_fact"]
    assert [code(S.send, w, "quin", QUIN, RAE, "re", about=g), code(S.send, w, "uma", UMA, RAE, "re", about=g)] == \
        ["not_a_thread", "no_such_fact"]


def test_a_send_about_a_task_its_author_does_not_see_looks_its_address_up_first():
    """The address's role is looked up before the fact a send is about: one about a task its author does not see, to a
    seat of a role not declared, is refused `undeclared`.

    Scenario: pia sends quin a task; rae, as `agent/rae`, sends a message about it to `nobody/x`, whose role is not
    declared, and one to `agent/quin` (§8.1, step 5: the lookups an act needs, the address's first; §8.3).

    Expected behavior:
    - the first is refused `undeclared`, and the second `no_such_fact`.
    """
    w, t = S.send(space(), "pia", PIA, QUIN, "x")
    assert [code(S.send, w, "rae", RAE, to, "re", about=t) for to in (("nobody", "x"), QUIN)] == \
        ["undeclared", "no_such_fact"]

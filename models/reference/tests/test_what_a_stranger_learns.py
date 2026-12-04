# SPDX-License-Identifier: Apache-2.0
"""What a stranger learns from a refusal (§5, §8.1): an act by a party that holds neither a fact nor its seat is
refused the same, code, rule and details, and records the same, whatever state the fact is in and whether it exists,
so neither its refusal nor the ledger tells it a seat, a state or an existence it may not see."""
import pytest

from kernel import surface as S
from kernel.entry import brief
from kernel.world import Refused, World

PIA, QUIN, RAE, UMA = ("agent", "pia"), ("agent", "quin"), ("agent", "rae"), ("agent", "uma")
FRONT = ("desk", "front")
NAMED = "<the id named>"


def space(**limit):
    """pia, quin, rae and uma, each at its own agent's seat, and `desk/front`, a seat that parties hold, held by quin's
    `agent/quin`; an owner's limit only where a state needs one."""
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "desk", eligible="any")
    for p in ("pia", "quin", "rae", "uma"):
        w, _ = S.take(w, p, "agent", p)
    w, _ = S.take(w, "quin", "desk", "front", as_seat=QUIN)
    return S.rule(w, "owner", "limit", **limit) if limit else w


def set_aside(w, t):
    """quin takes and releases the task until its twelfth release sets it aside (§4.5: the line of releases)."""
    for _ in range(12):
        w, _ = S.take(w, "quin", t, as_seat=QUIN)
        w = S.release(w, "quin", t, as_seat=QUIN)
    assert S.read(w, {"task": t})["position"] == "set aside"
    return w


def tasks():
    """pia's task in each state a stranger might probe, by name: at quin's agent's seat waiting, taken, taken on,
    answered, completed by report, released, refused, offered to uma by transfer, offered an earlier deadline,
    canceled, set aside, and past its deadline; at `desk/front` waiting and taken; and gated at the cap, behind a first
    task, in a space whose limit makes one."""
    w = space()
    out = {}
    w0, t = S.send(w, "pia", PIA, QUIN, "x")
    out["waiting"] = (w0, t)
    w1, _ = S.take(w0, "quin", t, as_seat=QUIN)
    out["taken"] = (w1, t)
    on = S.report(w1, "quin", t, as_seat=QUIN)
    out["taken on"] = (on, t)
    out["answered"] = (S.answer(w1, "quin", t, as_seat=QUIN), t)
    out["completed by report"] = (S.report(on, "quin", t, completion=True, as_seat=QUIN), t)
    out["released"] = (S.release(w1, "quin", t, as_seat=QUIN), t)
    out["refused"] = (S.refuse(w1, "quin", t, as_seat=QUIN), t)
    out["offered by transfer"] = (S.transfer(w1, "quin", t, "uma", as_seat=QUIN), t)
    out["offered an earlier deadline"] = (S.amend(w1, "pia", t, 3_600, as_seat=PIA), t)
    out["canceled"] = (S.cancel(w0, "pia", t, as_seat=PIA), t)
    out["set aside"] = (set_aside(w0, t), t)
    w2, due = S.send(w, "pia", PIA, QUIN, "by then", deadline=100)
    out["past its deadline"] = (S.tick(w2, 200), due)
    w3, front = S.send(w, "pia", PIA, FRONT, "at the desk")
    out["waiting at a seat that parties hold"] = (w3, front)
    out["taken at a seat that parties hold"] = (S.take(w3, "quin", front, as_seat=QUIN)[0], front)
    capped = space(unattended=1)
    w4, _ = S.send(capped, "pia", PIA, QUIN, "x")
    w4, gated = S.send(w4, "pia", PIA, QUIN, "y")
    assert S.read(w4, {"task": gated})["position"] == "gated"
    out["gated"] = (w4, gated)
    return out


def gated_acts():
    """pia's message to quin gated on quin's approval, expiring at 50, in each state: waiting, at 10; passed; and at
    60, past its expiry with no courier since."""
    w = space()
    w0, g = S.send(w, "pia", PIA, QUIN, "z", gate=("approval", {"quin"}), expires=50)
    w0 = S.tick(w0, 10)
    return {"waiting": (w0, g), "passed": (S.witness(w0, "quin", QUIN, g), g), "ended": (S.tick(w0, 50), g)}


ACTS = {   # each act rae, a stranger, may make on what an id names, and whether it names an id that names nothing too
    "take": (lambda w, x: S.take(w, "rae", x, as_seat=RAE, task=True), True),
    "take of an amendment": (lambda w, x: S.take(w, "rae", x, as_seat=RAE, amend=True), False),
    "report": (lambda w, x: S.report(w, "rae", x, as_seat=RAE), False),
    "completion report": (lambda w, x: S.report(w, "rae", x, completion=True, as_seat=RAE), False),
    "answer": (lambda w, x: S.answer(w, "rae", x, as_seat=RAE), True),
    "release": (lambda w, x: S.release(w, "rae", x, as_seat=RAE), False),
    "refuse": (lambda w, x: S.refuse(w, "rae", x, as_seat=RAE), False),
    "transfer": (lambda w, x: S.transfer(w, "rae", x, "pia", as_seat=RAE), False),
    "cancel": (lambda w, x: S.cancel(w, "rae", x, as_seat=RAE), False),
    "amend": (lambda w, x: S.amend(w, "rae", x, 9_999, as_seat=RAE), False),
    "cost": (lambda w, x: S.witness(w, "rae", RAE, x, meter="money", amount=1), True),
}


def refusal(fn, w, x):
    """The whole refusal of `fn` on `x`, and what it records: its code, its rule and its details, the id it named
    written as one word; and each entry it leaves in the ledger (§1.1: a refused act makes no entry, and keeps only
    what fell due on its author's own facts; §8.1, "Whose before what")."""
    with pytest.raises(Refused) as r:
        fn(w, x)
    def masked(v):
        return NAMED if v == x else [masked(i) for i in v] if isinstance(v, (list, tuple)) else v
    kept = r.value.world
    records = () if kept is None else tuple(repr(brief(e)) for e in kept.entries[len(w.entries):])
    details = tuple(sorted((k, repr(masked(v))) for k, v in r.value.details.items()))
    return r.value.code, r.value.rule, details, records


def seats(w):
    return {b["holder"] for b in w.bindings.values() if isinstance(b["holder"], tuple)} | \
        {(b["role"], b["region"]) for b in w.bindings.values()}


@pytest.mark.parametrize("act", list(ACTS))
def test_a_strangers_act_on_a_task_is_refused_the_same_whatever_its_state_and_whether_it_exists(act):
    """A stranger's act on a task is refused with one code, rule and details, and records the same, for every state of
    the task, and, where the act may name an id that names nothing, for that too; its details name no seat.

    Scenario: rae holds no seat of pia's task. rae makes the act, as `agent/rae`, on the task in each of its states: at
    quin's agent's seat waiting, taken, taken on, answered, completed by report, released, refused, offered to uma by
    transfer, offered an earlier deadline, canceled, set aside, past its deadline, and gated at the cap; at
    `desk/front`, a seat that parties hold, waiting and taken; and, for a take, an answer and a cost, on an id that
    names nothing (§5; §8.1, "Whose before what": a stranger learns no seat, and a refused act commits only what fell
    due on its author's own facts; the other acts' unknown id stops the model today, and is owed).

    Expected behavior:
    - every refusal is the same, the id named aside, and records nothing: not the end of the task past its deadline;
    - no detail of it is a seat.
    """
    fn, unknown = ACTS[act]
    probes = list(tasks().values()) + ([(space(), "task-none")] if unknown else [])
    told = {refusal(fn, w, x) for w, x in probes}
    assert len(told) == 1 and next(iter(told))[3] == (), told
    every = set().union(*(seats(w) for w, _ in probes))
    assert not any(repr(s) in value for _, _, details, _ in told for _, value in details for s in every)


def test_a_strangers_approval_of_a_gated_act_is_refused_the_same_whatever_its_state():
    """A stranger's approval of a gated act is refused with one code, rule and details, and records the same, whether
    the act waits, has passed, or is past its expiry.

    Scenario: pia sends quin a message gated on quin's approval, expiring at 50. rae, no witness, approves it as
    `agent/rae` at 10 while it waits, after quin's approval let it pass, and at 60, past its expiry with no courier
    since (§5: until it passes, only its author and its witnesses can see it; §8.1, "Whose before what": a refused act
    commits nothing of what it acts on, the act's expiry among it).

    Expected behavior:
    - every refusal is the same, `no_power`, the id named aside, and records nothing.
    """
    told = {refusal(lambda w, g: S.witness(w, "rae", RAE, g), w, g) for w, g in gated_acts().values()}
    assert len(told) == 1 and next(iter(told))[0] == "no_power" and next(iter(told))[3] == (), told


def sets():
    """pia's sets in each state a stranger might probe, by name: copies to quin's agent's seat and to `desk/front`
    under the line `one`, open, completed by quin's answer of a copy, canceled, and past its deadline with no courier
    since; and an ask of `agent/quin` alone, open, completed by quin's answer, and past its deadline."""
    w = space()
    out = {}
    w0, copies = S.send(w, "pia", PIA, [QUIN, FRONT], "either of you", line={"n": 1}, deadline=100)
    out["copies, open"] = (w0, copies)
    first = S.read(w0, {"set": copies})["copies"][0]
    taken, _ = S.take(w0, "quin", first, as_seat=QUIN)
    out["copies, completed"] = (S.answer(taken, "quin", first, as_seat=QUIN), copies)
    out["copies, canceled"] = (S.cancel(w0, "pia", copies, as_seat=PIA), copies)
    out["copies, past its deadline"] = (S.tick(w0, 200), copies)
    w1, asked = S.ask(w, "pia", PIA, QUIN, "agree?", expected=[QUIN], line={"n": 1}, deadline=100)
    out["ask, open"] = (w1, asked)
    out["ask, completed"] = (S.answer(w1, "quin", asked, as_seat=QUIN), asked)
    out["ask, past its deadline"] = (S.tick(w1, 200), asked)
    return out


def test_a_strangers_answer_naming_a_set_is_refused_as_a_task_it_may_not_read_whatever_the_set():
    """A stranger's answer naming a set is refused as an answer of a task it may not read, with one code, rule and
    details, and records the same, whatever the set is, whatever state it is in, and whether the id names anything.

    Scenario: rae is no party to pia's sets. rae answers, as `agent/rae`, each set: copies to `agent/quin` and
    `desk/front` under the line `one`, open, completed, canceled, and past its deadline with no courier since; an ask
    of `agent/quin`, open, completed, and past its deadline; then a task of pia's she may not read, and an id that names
    nothing (§4.7; §8.1, "Whose before what": a set its author may not see is answered as a fact it is not party to,
    and its kind is told only to one who may see it).

    Expected behavior:
    - every refusal is `not_custodian`, the same, the id named aside, and records nothing.
    """
    answer = ACTS["answer"][0]
    probes = list(sets().values()) + [tasks()["waiting"], (space(), "set-none")]
    told = {refusal(answer, w, x) for w, x in probes}
    assert len(told) == 1 and next(iter(told))[0] == "not_custodian" and next(iter(told))[3] == (), told


def facts():
    """The facts no thread a stranger might name as what a message is about, by name: quin's binding of `desk/front`,
    live and released; pia's message gated on quin's approval, waiting, passed and past its expiry; pia's grant to quin,
    live and revoked; and uma's record on pia's task."""
    w = space()
    out = {}
    front = next(k for k, b in w.bindings.items() if b["role"] == "desk")
    out["a binding"] = (w, front)
    out["a released binding"] = (S.release(w, "quin", front, as_seat=QUIN), front)
    for state, (wg, g) in gated_acts().items():
        out["a gated act, %s" % state] = (wg, g)
    wg, grant = S.grant(w, "pia", "quin", {"send"}, as_seat=PIA)
    out["a grant"] = (wg, grant)
    out["a revoked grant"] = (S.revoke(wg, "pia", grant, as_seat=PIA), grant)
    w1 = S.rule(w, "owner", "role", "agent", carries=("witness",))
    w1, t = S.send(w1, "pia", PIA, QUIN, "x")
    w1 = S.witness(w1, "uma", UMA, t)
    out["a record"] = (w1, w1.evidence[-1]["id"])
    return out


def test_a_strangers_message_about_a_fact_it_may_not_see_is_refused_as_about_no_fact_whatever_the_fact():
    """A stranger's message about a fact that is no thread and that it may not see is refused as one about an id that
    names nothing, with one code, rule and details, and records the same, whatever the fact is and its state.

    Scenario: rae holds none of these facts and is no party to them. rae sends `agent/uma`, as `agent/rae`, a message
    about each of: quin's binding of `desk/front`, live and released; pia's message gated on quin's approval, waiting,
    passed and past its expiry; pia's grant to quin, live and revoked; uma's record on pia's task; and an id that names
    nothing (§4.3; §8.1, "Whose before what": a fact its sender may not see is a lookup that missed).

    Expected behavior:
    - every refusal is `no_such_fact`, the same, the id named aside, and records nothing.
    """
    def about(w, x):
        return S.send(w, "rae", RAE, UMA, "about it", about=x)
    probes = list(facts().values()) + [(space(), "fact-none")]
    told = {refusal(about, w, x) for w, x in probes}
    assert len(told) == 1 and next(iter(told))[0] == "no_such_fact" and next(iter(told))[3] == (), told


def messages():
    """The messages a stranger might name as what a message is about, by name: the message behind pia's task in each of
    its states; quin's answer, joined to it; the message of pia's ask of `agent/quin`; and pia's post to quin's agent's
    seat."""
    out = {"the message of a task %s" % state: (w, w.tasks[t]["message"]) for state, (w, t) in tasks().items()}
    w, t = tasks()["answered"]
    out["an answer"] = (w, w.tasks[t]["joined"][-1])
    w, asked = sets()["ask, open"]
    out["the message of an ask"] = (w, w.sets[asked]["message"])
    w, posted = S.post(space(), "pia", PIA, {QUIN}, "for quin")
    out["a post"] = (w, posted)
    return out


def test_a_strangers_message_about_a_thread_it_may_not_see_is_refused_as_about_no_fact_whatever_the_thread():
    """A stranger's message about a task, a set or a message that it may not see is refused as one about an id that
    names nothing, with one code, rule and details, and records the same, whatever the thread is and its state.

    Scenario: rae is no party to pia's threads and in none of their audiences. rae sends `agent/uma`, as `agent/rae`, a
    message about each of: pia's task in each state the act on a task meets; pia's sets, copies and an ask, in each
    state; the message behind the task in each of those states, quin's answer joined to it, the message of pia's ask,
    and pia's post to `agent/quin`; and an id that names nothing (§4.3: a thread is seen by its parties, its
    custodians and its audience; §8.1, "Whose before what": a thread its sender may not see is a lookup that missed).

    Expected behavior:
    - every refusal is `no_such_fact`, the same, the id named aside, and records nothing: not the end of a task or a
      set past its deadline.
    """
    def about(w, x):
        return S.send(w, "rae", RAE, UMA, "about it", about=x)
    probes = list(tasks().values()) + list(sets().values()) + list(messages().values()) + [(space(), "fact-none")]
    told = {refusal(about, w, x) for w, x in probes}
    assert len(told) == 1 and next(iter(told))[0] == "no_such_fact" and next(iter(told))[3] == (), told

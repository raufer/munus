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
    "answer": (lambda w, x: S.answer(w, "rae", x, as_seat=RAE), False),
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
    `desk/front`, a seat that parties hold, waiting and taken; and, for a take and a cost, on an id that names nothing
    (§5; §8.1, "Whose before what": a stranger learns no seat, and a refused act commits only what fell due on its
    author's own facts; the other acts' unknown id stops the model today, and is owed).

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

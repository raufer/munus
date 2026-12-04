# SPDX-License-Identifier: Apache-2.0
"""What a stranger learns from a refusal (§5, §8.1): an act by a party that holds neither a fact nor its seat is
refused the same, code, rule and details, whatever state the fact is in and whether it exists, so its refusal tells it
no seat, no state and no existence it may not see."""
import pytest

from kernel import surface as S
from kernel.world import Refused, World

PIA, QUIN, RAE = ("agent", "pia"), ("agent", "quin"), ("agent", "rae")
NAMED = "<the id named>"


def space():
    """pia, quin and rae, each at its own agent's seat; the limit of unattended tasks is 1."""
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p in ("pia", "quin", "rae"):
        w, _ = S.take(w, p, "agent", p)
    return S.rule(w, "owner", "limit", unattended=1)


def tasks():
    """pia's task to quin in each state a stranger might probe, by name: waiting; taken; taken on; answered; canceled;
    and gated at the cap, behind a first task."""
    w = space()
    out = {}
    w0, t = S.send(w, "pia", PIA, QUIN, "x")
    out["waiting"] = (w0, t)
    w1, _ = S.take(w0, "quin", t, as_seat=QUIN)
    out["taken"] = (w1, t)
    out["taken on"] = (S.report(w1, "quin", t, as_seat=QUIN), t)
    out["answered"] = (S.answer(w1, "quin", t, as_seat=QUIN), t)
    out["canceled"] = (S.cancel(w0, "pia", t, as_seat=PIA), t)
    w2, gated = S.send(w0, "pia", PIA, QUIN, "y")
    assert S.read(w2, {"task": gated})["position"] == "gated"
    out["gated"] = (w2, gated)
    return out


def gated_acts():
    """pia's message to quin gated on quin's approval, in each state: waiting; passed; ended at its expiry."""
    w = space()
    w0, g = S.send(w, "pia", PIA, QUIN, "z", gate=("approval", {"quin"}), expires=50)
    w0.now = 10
    out = {"waiting": (w0, g), "passed": (S.witness(w0, "quin", QUIN, g), g)}
    w1 = w0.clone()
    w1.now = 60
    out["ended"] = (w1, g)
    return out


ACTS = {   # each act rae, a stranger, may make on what an id names, and whether it names an id that names nothing too
    "take": (lambda w, x: S.take(w, "rae", x, as_seat=RAE, task=True), True),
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
    """The whole refusal of `fn` on `x`: its code, its rule and its details, the id it named written as one word."""
    with pytest.raises(Refused) as r:
        fn(w, x)
    def masked(v):
        return NAMED if v == x else [masked(i) for i in v] if isinstance(v, (list, tuple)) else v
    return r.value.code, r.value.rule, tuple(sorted((k, repr(masked(v))) for k, v in r.value.details.items()))


def seats(w):
    return {b["holder"] for b in w.bindings.values() if isinstance(b["holder"], tuple)} | \
        {(b["role"], b["region"]) for b in w.bindings.values()}


@pytest.mark.parametrize("act", list(ACTS))
def test_a_strangers_act_on_a_task_is_refused_the_same_whatever_its_state_and_whether_it_exists(act):
    """A stranger's act on a task is refused with one code, rule and details for every state of the task, and, where
    the act may name an id that names nothing, for that too; its details name no seat.

    Scenario: rae holds no seat of pia's task to quin. rae makes the act, as `agent/rae`, on the task in each of its
    states: waiting, taken, taken on, answered, canceled, and gated at the cap; and, for a take and a cost, on an id
    that names nothing (§5; §8.1: whose before what state, a stranger learns no seat; R218 owes the other acts' unknown
    id, which stops the model today).

    Expected behavior:
    - every refusal is the same, the id named aside;
    - no detail of it is a seat.
    """
    fn, unknown = ACTS[act]
    probes = list(tasks().values()) + ([(space(), "task-none")] if unknown else [])
    told = {refusal(fn, w, x) for w, x in probes}
    assert len(told) == 1, told
    every = set().union(*(seats(w) for w, _ in probes))
    assert not any(repr(s) in value for _, _, details in told for _, value in details for s in every)


def test_a_strangers_approval_of_a_gated_act_is_refused_the_same_whatever_its_state():
    """A stranger's approval of a gated act is refused with one code, rule and details, whether the act waits, has
    passed, or has ended at its expiry.

    Scenario: pia sends quin a message gated on quin's approval, expiring at 50. rae, no witness, approves it as
    `agent/rae` while it waits, after quin's approval let it pass, and at 60, after its expiry (§5: until it passes,
    only its author and its witnesses can see it; §8.1: whose before what state).

    Expected behavior:
    - every refusal is the same, `no_power`, the id named aside.
    """
    told = {refusal(lambda w, g: S.witness(w, "rae", RAE, g), w, g) for w, g in gated_acts().values()}
    assert len(told) == 1 and next(iter(told))[0] == "no_power", told

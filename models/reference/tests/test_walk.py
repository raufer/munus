# SPDX-License-Identifier: Apache-2.0
"""The walk of this model for the replayer (`record/walk.py`), driven here as the replayer drives it: a seed fixes
every draw; a recorded walk is what its seed gives today; a step withdrawn leaves the names, the reads stated and the
state as they were; a read named unread is never stated again; and each known difference holds where its clause says.
These tests walk the model and are no scenarios: the recorder leaves each out of the recording, and the report
names each as excluded, with that reason."""
import ast
import copy
import inspect
import json

import spec
from record import driver as DM
from record import walk as WALK

RECORDED = spec.MODEL.parent.parent / "tools" / "replay" / "tests" / "replay" / "vectors"


def walk(seed, steps, answer):
    """Walks `seed` for `steps` steps, `answer` giving the replayer's answer to each step; returns the head and the
    steps it kept, in order, each without the reads it named unread, as the replayer keeps them."""
    walker = WALK.Walk(seed, steps)
    lines = [walker.head]
    while True:
        line = walker.candidate()
        if line is None:
            return lines
        if "known" in line:
            continue
        reply = answer(line)
        walker.answered(reply)
        if reply.get("kept"):
            unread = reply.get("unread", [])
            line["expect"]["reads"] = [read for read in line["expect"]["reads"] if read["read"] not in unread]
            lines.append(line)


def kept(_line):
    return {"kept": True}


def reads(line):
    return [json.dumps(read["read"], sort_keys=True) for read in line["expect"]["reads"]]


def test_a_seed_walked_twice_gives_the_same_lines():
    """A seed walked twice gives the same lines, so a difference a walk finds is walked again from its seed alone.

    Scenario: the seed 7 walked twice for 30 steps, every step kept, as a replayer that has built every input would
    answer.

    Expected behavior:
    - the two walks give the same head and the same 30 steps, line for line.
    """
    first, second = walk(7, 30, kept), walk(7, 30, kept)

    assert len(first) == 31
    assert first == second


def test_a_recorded_walk_is_what_its_seed_gives_today():
    """A walk recorded for the replayer's tests is what its seed gives today, line for line.

    Scenario: the walk of the seed 15 recorded in `tools/replay/tests/replay/vectors/walk-15.jsonl`, of 60 steps, and a
    replayer that answers from that file: a step that is the file's next step, with the reads the file does not state
    left unread, is kept; any other is withdrawn, as the kernel withdrew it when the walk was recorded.

    Expected behavior:
    - the walk gives the file's head and each of its 60 steps, line for line.
    """
    recorded = [json.loads(line) for line in (RECORDED / "walk-15.jsonl").read_text().splitlines() if line]
    wanted = iter(recorded[1:])
    state = {"next": next(wanted, None)}

    def from_the_file(line):
        target = state["next"]
        stated = [read["read"] for read in target["expect"]["reads"]] if target else []
        unread = [read["read"] for read in line["expect"]["reads"] if read["read"] not in stated]
        shown = copy.deepcopy(line)
        shown["expect"]["reads"] = [read for read in line["expect"]["reads"] if read["read"] in stated]
        if shown != target:
            return {"withdrawn": True}
        state["next"] = next(wanted, None)
        return {"kept": True, "unread": unread} if unread else {"kept": True}

    assert walk(15, 60, from_the_file) == recorded


def test_a_step_withdrawn_leaves_the_names_the_reads_and_the_state_as_they_were():
    """A step withdrawn leaves the names given, the reads stated and the state as they were before it was drawn.

    Scenario: the seed 3 walked with every step kept until the first step the model admits with a receipt, a take or a
    send that names a new id; that step is withdrawn, and the walk goes on for 20 steps, each kept. Beside it, a walk
    of the same seed that never drew the withdrawn step: the same steps kept before it, then the draws moved on as far
    as the withdrawn step took them, and nothing else (§13).

    Expected behavior:
    - the withdrawn step names a new id;
    - after it, the model's state is the state of the walk that never drew it;
    - the next 20 steps of the two walks are the same, line for line.
    """
    withdrawing = WALK.Walk(3, 80)
    while True:
        before = copy.deepcopy(withdrawing)
        line = withdrawing.candidate()
        if "known" in line:
            continue
        if line["expect"]["outcome"] == "admitted" and "receipt" in line["expect"]:
            break
        withdrawing.answered({"kept": True})
    withdrawing.answered({"withdrawn": True})
    never = before
    never.rng.setstate(withdrawing.rng.getstate())
    never.draws = withdrawing.draws

    def next_lines(walker):
        out = []
        while len(out) < 20:
            line = walker.candidate()
            if "known" in line:
                continue
            walker.answered({"kept": True})
            out.append(line)
        return out

    assert line["expect"]["receipt"]["ref"].startswith("@")
    assert DM.fingerprint(withdrawing.w) == DM.fingerprint(never.w)
    assert next_lines(withdrawing) == next_lines(never)


def test_a_read_named_unread_is_never_stated_again():
    """A read that the replayer names unread is never stated again in the walk.

    Scenario: the seed 4 walked for 60 steps with every step kept; the first read that the walk states at two steps or
    more; then the same seed walked again, the replayer naming that read unread at the first step that states it; and
    walked a third time, the replayer naming it unread at the step after that, which does not state it, as a replayer
    does with a read that an earlier step answered and that the state now leaves no reader for.

    Expected behavior:
    - in the first walk, the read is stated again after its first step;
    - in the second, it is stated at no step after its first;
    - in the third, it is stated at no step after the one it was named unread at, and the walk keeps it neither as
      stated nor as last answered, and holds it as unread.
    """
    walked = walk(4, 60, kept)
    stated = [(line["step"], read) for line in walked[1:] for read in reads(line)]
    query = next(read for _, read in stated if sum(1 for _, other in stated if other == read) > 1)
    first = next(step for step, read in stated if read == query)

    def unread_at(step):
        def answer(line):
            if line["step"] == step:
                return {"kept": True, "unread": [json.loads(query)]}
            return {"kept": True}
        return answer

    again = walk(4, 60, unread_at(first))
    walker = WALK.Walk(4, 60)
    later = []
    while (line := walker.candidate()) is not None:
        if "known" in line:
            continue
        walker.answered(unread_at(first + 1)(line))
        later.append(line)
    raw = walker.raw.get(query)

    assert any(step > first for step, read in stated if read == query)
    assert [line["step"] for line in again[1:] if line["step"] > first and query in reads(line)] == []
    assert query not in reads(later[first])
    assert [line["step"] for line in later if line["step"] > first + 1 and query in reads(line)] == []
    assert raw is not None and raw in walker.unread
    assert raw not in walker.stated and raw not in walker.last


def rule(name, declaration):
    return {"do": "act", "act": "rule", "by": "owner", "declares": "role", "name": name, "declaration": declaration,
            "as": None}


def take(by, seat, as_seat=None):
    return {"do": "act", "act": "take", "by": by, "seat": seat, "as": as_seat}


def state(steps):
    w = DM.new({})
    for step in steps:
        w, _ = DM.step(w, step)
    return w


def test_a_heartbeat_on_a_binding_from_one_that_attends_its_seat_and_did_not_take_it_is_walked():
    """A heartbeat on a binding from a principal that attends its seat and did not take it is walked, as one from
    the principal that took it is.

    Scenario: `agent` of two places and `review` declared; p1 and p2 each register `agent/k1`, and p1 binds
    `review/space` as `agent/k1`; then a heartbeat on that binding from p2, who attends the seat and did not take it,
    and one from p1, who took it (§3.1).

    Expected behavior:
    - p2's heartbeat is not known;
    - nor is p1's.
    """
    w = state([rule("agent", {"scope": "key", "eligible": "any", "places": 2}), rule("review", {"eligible": "any"}),
               take("p1", "agent/k1"), take("p2", "agent/k1"), take("p1", "review/space", "agent/k1")])
    binding = next(k for k, b in w.bindings.items() if not isinstance(b["holder"], str))
    beat = {"do": "signal", "signal": "heartbeat", "hold": binding}

    assert WALK.known(w, dict(beat, by="p2")) is None
    assert WALK.known(w, dict(beat, by="p1")) is None


def test_a_release_with_something_due_on_what_it_names_is_known():
    """A release of a hold with something due on it is a known difference, and one with nothing due is not.

    Scenario: `agent` declared with a lease of 10 seconds and p1's registration of `agent/k1`; a release of it after
    60 seconds, when the lease has run out; and one at once, before it has (§3.2, §8.1, step 4).

    Expected behavior:
    - the release after 60 seconds is known, by the clause of §8.1, step 4;
    - the release at once is not.
    """
    start = [rule("agent", {"scope": "key", "eligible": "any", "lease": 10}), take("p1", "agent/k1")]
    late, early = state(start + [{"do": "time", "advance": 60}]), state(start)
    hold = next(iter(late.bindings))
    release = {"do": "act", "act": "release", "by": "p1", "as": "agent/k1", "hold": hold}

    assert WALK.known(late, release) == WALK.RELEASE
    assert WALK.known(early, release) is None


def test_an_act_that_names_a_task_past_its_deadline_is_known_where_the_model_applies_nothing():
    """An act that names a task past its deadline is a known difference where the model brings nothing up to date for
    it, and is walked where it does.

    Scenario: `agent` declared; p1 registers `agent/k1`, p2 `agent/k2`; p1 sends p2 a task with a deadline of 10, and a
    send gated on an approval that expires at 10; p2 takes the task; then, after 20 seconds, each act that names the
    task or the gated act (§5; §8.1, step 4).

    Expected behavior:
    - p2's release, refuse, report on work and cost of the task, and p1's cancel and amend of it, are each known, by the
      clause of §8.1, step 4;
    - p2's take and answer of the task, his completion report, and the owner's approval of the gated act are not.
    """
    start = [rule("agent", {"scope": "key", "eligible": "any"}), take("p1", "agent/k1"), take("p2", "agent/k2"),
             {"do": "act", "act": "send", "by": "p1", "as": "agent/k1", "to": "agent/k2", "content": "x",
              "deadline": 10},
             {"do": "act", "act": "send", "by": "p1", "as": "agent/k1", "to": "agent/k2", "content": "g",
              "gate": "approval", "expires": 10}]
    sent = state(start)
    task, gated = next(iter(sent.tasks)), next(iter(sent.gated))
    w = state(start + [{"do": "act", "act": "take", "by": "p2", "as": "agent/k2", "task": task},
                       {"do": "time", "advance": 20}])
    by_p2 = {"do": "act", "by": "p2", "as": "agent/k2"}
    by_p1 = {"do": "act", "by": "p1", "as": "agent/k1"}
    cost = {"task": task, "meter": "money", "amount": 1}
    known = [dict(by_p2, act="release", task=task), dict(by_p2, act="refuse", task=task),
             dict(by_p2, act="report", task=task), dict(by_p2, act="witness", cost=cost),
             dict(by_p1, act="cancel", task=task), dict(by_p1, act="amend", task=task, deadline=100)]
    walked = [dict(by_p2, act="take", task=task), dict(by_p2, act="answer", to=task),
              dict(by_p2, act="report", task=task, kind="completion"),
              {"do": "act", "act": "witness", "by": "owner", "as": None, "gated": gated}]

    assert [WALK.known(w, raw) for raw in known] == [WALK.RELEASE] * len(known)
    assert [WALK.known(w, raw) for raw in walked] == [None] * len(walked)


def test_an_act_whose_own_chain_holds_a_hold_past_its_term_is_known_where_the_model_applies_nothing():
    """An act for which the model applies nothing that is due is a known difference where a hold of its own chain is
    past its term, though nothing is due on the fact it names: the binding of the task's seat under which a release, a
    refuse or a report on work is made, whether its author holds the task or would land its take, and the registration
    of a cancel's and an amend's author. The same acts while each hold is live are not; nor is a release by a principal
    that no longer attends the seat that holds the binding, nor a cancel or an amend by that seat of a task it sent,
    which is not made under the binding.

    Scenario: `agent` declared, and `lock` of two places with a term of 300; p1 registers `agent/k3` and releases its
    registration, then p3 registers `agent/k3` and binds `lock/space` as that seat; p2 registers `agent/k2` and sends two
    tasks to `lock/space`, the first of which p3 takes, and p3 sends a third there; then each of p3's release, refuse
    and report on work of each of p2's tasks, as `agent/k3`, at 660, when the binding is past its term, and at 60, when
    it is not; and, at 660, p1's release of the second task as `agent/k3`, and p3's cancel and amend of the third.
    Beside it, `agent` with a term of 300; p2 registers `agent/k2` and sends a task to `agent/k1`; then p2's cancel and
    amend of it at 400, when its registration is past its term, and at 100, when it is not (§2: each hold is a link of
    the act's chain; §3.3, rules 4 and 5; §8.1, steps 3 and 4).

    Expected behavior:
    - at 660, each of p3's six acts is known, by the clause of §8.1, step 4;
    - at 60, none of them is;
    - p1's release, refused for its seat before anything is brought up to date, is not;
    - p3's cancel and amend of the task it sent are not;
    - p2's cancel and amend at 400 are known, by the same clause, and at 100 they are not.
    """
    start = [rule("agent", {"scope": "key", "eligible": "any"}),
             rule("lock", {"eligible": "any", "places": 2, "term": 300}), take("p1", "agent/k3")]
    left = next(iter(state(start).bindings))
    start += [{"do": "act", "act": "release", "by": "p1", "as": "agent/k3", "hold": left}, take("p3", "agent/k3"),
              take("p3", "lock/space", "agent/k3"), take("p2", "agent/k2")]
    for by, content in (("p2", "c"), ("p2", "d"), ("p3", "e")):
        start.append({"do": "act", "act": "send", "by": by, "as": "agent/k" + by[1:], "to": "lock/space",
                      "content": content})
    held, waiting, own = list(state(start).tasks)
    start.append({"do": "act", "act": "take", "by": "p3", "as": "agent/k3", "task": held})
    late, early = state(start + [{"do": "time", "advance": 660}]), state(start + [{"do": "time", "advance": 60}])
    by_p3 = {"do": "act", "by": "p3", "as": "agent/k3"}
    acts = [dict(by_p3, act=act, task=task) for task in (held, waiting) for act in ("release", "refuse", "report")]
    sender = [dict(by_p3, act="cancel", task=own), dict(by_p3, act="amend", task=own, deadline=5000)]
    sent = [rule("agent", {"scope": "key", "eligible": "any", "term": 300}), take("p2", "agent/k2"),
            {"do": "act", "act": "send", "by": "p2", "as": "agent/k2", "to": "agent/k1", "content": "c"}]
    task = next(iter(state(sent).tasks))
    lapsed, live = state(sent + [{"do": "time", "advance": 400}]), state(sent + [{"do": "time", "advance": 100}])
    by_p2 = {"do": "act", "by": "p2", "as": "agent/k2", "task": task}
    owed = [dict(by_p2, act="cancel"), dict(by_p2, act="amend", deadline=5000)]

    assert [WALK.known(late, raw) for raw in acts] == [WALK.RELEASE] * len(acts)
    assert [WALK.known(early, raw) for raw in acts] == [None] * len(acts)
    assert WALK.known(late, dict(by_p3, act="release", task=waiting, by="p1")) is None
    assert [WALK.known(late, raw) for raw in sender] == [None] * 2
    assert ([WALK.known(lapsed, raw) for raw in owed], [WALK.known(live, raw) for raw in owed]) == (
        [WALK.RELEASE] * 2, [None] * 2)


def test_an_act_the_model_brings_nothing_up_to_date_for_is_walked_where_only_a_hold_outside_its_own_chain_is_due():
    """A release, a refuse and a report on work for which the model applies nothing that is due are walked where the
    hold that is past its term lies outside the author's own chain, since the text brings it up to date no more than
    the model does.

    Scenario: three spaces, each with p3 registered at `agent/k3`, binding `lock/space` as that seat, and p2
    registered at `agent/k2` and sending a task to `lock/space`; at 400 one hold outside p3's chain is past its term of
    300, and nothing of the chain is: in the first, p3's registration of `bot/k3`, a seat of another role whose keys
    are its seats; in the second, p3's registration of `agent/k5`, the same role at another point, `agent` declared
    with that term and the other registrations taken at 200; in the third, p4's binding of `lock/space` as
    `agent/k4`, taken at 0 where p3's was taken at 200. In each, p3's release, refuse and report on work of the task,
    as `agent/k3` (§2; §8.1, step 4: what falls due elsewhere is the courier's).

    Expected behavior:
    - in each space, the courier's sweep at 400 ends that hold;
    - in each, none of p3's three acts is known.
    """
    key = {"scope": "key", "eligible": "any"}
    term = {"eligible": "any", "term": 300}
    later = [{"do": "time", "advance": 200}]
    spaces = {
        "another role": ([rule("agent", key), rule("bot", dict(key, term=300)),
                          rule("lock", {"eligible": "any", "places": 2}), take("p3", "agent/k3"),
                          take("p3", "bot/k3"), take("p3", "lock/space", "agent/k3")] + later,
                         lambda b: b["role"] == "bot"),
        "another point": ([rule("agent", dict(key, term=300)), rule("lock", {"eligible": "any", "places": 2}),
                           take("p3", "agent/k5")] + later + [take("p3", "agent/k3"),
                                                               take("p3", "lock/space", "agent/k3")],
                          lambda b: b["region"] == "k5"),
        "another seat": ([rule("agent", key), rule("lock", dict(term, places=2)), take("p4", "agent/k4"),
                          take("p4", "lock/space", "agent/k4")] + later + [take("p3", "agent/k3"),
                                                                           take("p3", "lock/space", "agent/k3")],
                         lambda b: b["holder"] == ("agent", "k4")),
    }
    swept, verdicts = {}, {}
    for name, (start, outside) in spaces.items():
        start = start + [take("p2", "agent/k2"),
                         {"do": "act", "act": "send", "by": "p2", "as": "agent/k2", "to": "lock/space", "content": "c"}]
        task = next(iter(state(start).tasks))
        w = state(start + later)
        hold = next(k for k, b in w.bindings.items() if outside(b))
        _, sweep = DM.step(w, {"do": "courier"})
        swept[name] = any(effect.get("id") == hold for entry in sweep["entries"] for effect in entry["effects"])
        verdicts[name] = [WALK.known(w, {"do": "act", "act": act, "by": "p3", "as": "agent/k3", "task": task})
                          for act in ("release", "refuse", "report")]

    assert swept == dict.fromkeys(spaces, True)
    assert verdicts == dict.fromkeys(spaces, [None] * 3)


def test_an_act_on_a_task_that_ends_the_binding_it_is_made_under_is_walked_and_so_is_one_beside_another_seat_s_binding():
    """A take, an answer and a completion report of a task at a seat that parties hold, on whose way the model ends the
    binding of the task's seat they are made under, are walked, since that binding is a link of their chain; so are the
    same acts beside a binding of another seat past its term, which the model leaves to the courier.

    Scenario: `agent` declared, and `lock` of two places with a term of 300; p3 registers `agent/k3` and binds
    `lock/space` as that seat; p2 registers `agent/k2` and sends two tasks to `lock/space`, the first of which p3 takes;
    at 660, when the binding is past its term, p3's take of the second task, and his answer and completion report of
    each, as `agent/k3`. Beside it, the same with `desk` declared with a term of 300 and bound as `agent/k3` too, a
    binding of no seat these acts name (§2; §3.3, rule 5; §8.1, step 4: what falls due elsewhere is the courier's).

    Expected behavior:
    - without the binding of `desk`, none of the five acts is known;
    - with it, none is known either.
    """
    def late(desk):
        start = [rule("agent", {"scope": "key", "eligible": "any"}),
                 rule("lock", {"eligible": "any", "places": 2, "term": 300}), take("p3", "agent/k3"),
                 take("p3", "lock/space", "agent/k3"), take("p2", "agent/k2")]
        if desk:
            start += [rule("desk", {"eligible": "any", "term": 300}), take("p3", "desk/x", "agent/k3")]
        for content in ("c", "d"):
            start.append({"do": "act", "act": "send", "by": "p2", "as": "agent/k2", "to": "lock/space",
                          "content": content})
        held, waiting = list(state(start).tasks)
        start.append({"do": "act", "act": "take", "by": "p3", "as": "agent/k3", "task": held})
        w = state(start + [{"do": "time", "advance": 660}])
        by_p3 = {"do": "act", "by": "p3", "as": "agent/k3"}
        acts = [dict(by_p3, act="take", task=waiting)]
        for task in (held, waiting):
            acts += [dict(by_p3, act="answer", to=task), dict(by_p3, act="report", task=task, kind="completion")]
        return [WALK.known(w, raw) for raw in acts]

    assert late(False) == [None] * 5
    assert late(True) == [None] * 5


def test_an_act_on_a_task_made_as_another_seat_its_principal_attends_is_known():
    """An act on a task at another agent's seat its principal attends, made as the seat it names, is a known
    difference; made as the task's own seat, or by a principal that attends only the seat it names, it is not.

    Scenario: `agent` declared; p1 registers `agent/k1` and `agent/k2`, p2 `agent/k3` and p3 `agent/k4`; p2 sends to
    `agent/k2`; then a refusal of that task by p1 as `agent/k1`, by p1 as `agent/k2`, and by p3 as `agent/k4` (§2).

    Expected behavior:
    - p1's refusal as `agent/k1` is known, by the clause of §2;
    - p1's as `agent/k2`, the task's own seat, is not;
    - p3's, who attends only `agent/k4`, is not.
    """
    w = state([rule("agent", {"scope": "key", "eligible": "any"}), take("p1", "agent/k1"), take("p1", "agent/k2"),
               take("p2", "agent/k3"), take("p3", "agent/k4"),
               {"do": "act", "act": "send", "by": "p2", "as": "agent/k3", "to": "agent/k2", "content": "x"}])
    task = next(iter(w.tasks))
    refuse = {"do": "act", "act": "refuse", "task": task}

    assert WALK.known(w, dict(refuse, by="p1", **{"as": "agent/k1"})) == WALK.OTHER_SEAT
    assert WALK.known(w, dict(refuse, by="p1", **{"as": "agent/k2"})) is None
    assert WALK.known(w, dict(refuse, by="p3", **{"as": "agent/k4"})) is None


def test_a_take_that_ends_a_hold_whose_term_ran_out_before_its_lease_is_walked():
    """A step on whose way the model ends a hold whose lease and term have both run out is walked: the model ends it at
    the first of its ends.

    Scenario: `agent` declared with a lease of 100 seconds and a term of 300, and p1's registration of `agent/k1`; p1
    takes the seat again at 90, 180 and 270, each a new start that renews the lease; then, at 400, p2 takes it, on whose
    way the model ends p1's hold at its term, at 300, before its lease ran out at 370; at 180, before either has,
    p2's take; and, beside them, `agent` with a lease of 100 and a term of 100, p1's registration never renewed, and
    p2's take at 150, on whose way the model ends p1's hold by its lease at 100, the instant its term ends too (§5, a
    fact ends at the first of its ends, and at one instant by its lease; §8.1, step 4).

    Expected behavior:
    - p2's take at 400 is not known;
    - p2's take at 180 is not;
    - p2's take where the lease and the term run out at one instant is not.
    """
    declared = rule("agent", {"scope": "key", "eligible": "any", "lease": 100, "term": 300})
    renewed = [declared, take("p1", "agent/k1")]
    for _ in range(3):
        renewed += [{"do": "time", "advance": 90}, take("p1", "agent/k1")]
    late = state(renewed + [{"do": "time", "advance": 130}])
    early = state([declared, take("p1", "agent/k1"), {"do": "time", "advance": 180}])
    together = state([rule("agent", {"scope": "key", "eligible": "any", "lease": 100, "term": 100}),
                      take("p1", "agent/k1"), {"do": "time", "advance": 150}])

    assert WALK.known(late, take("p2", "agent/k1")) is None
    assert WALK.known(early, take("p2", "agent/k1")) is None
    assert WALK.known(together, take("p2", "agent/k1")) is None


def test_a_step_while_a_hold_whose_lease_presence_breaks_is_past_its_term_is_walked():
    """A step while a hold of a role whose lease presence breaks is past its term is walked: the model ends such a hold at
    its term, as the text does.

    Scenario: `agent` declared with a lease broken by presence and a term of 100, and p1's registration of `agent/k1`;
    p2's take of `agent/k2` at 150, when p1's hold is past its term, and at 50, when it is not (§3.2).

    Expected behavior:
    - the take at 150 is not known;
    - the take at 50 is not.
    """
    declared = rule("agent", {"scope": "key", "eligible": "any", "by_presence": True, "term": 100})
    start = [declared, take("p1", "agent/k1")]
    late, early = state(start + [{"do": "time", "advance": 150}]), state(start + [{"do": "time", "advance": 50}])

    assert WALK.known(late, take("p2", "agent/k2")) is None
    assert WALK.known(early, take("p2", "agent/k2")) is None


def test_a_step_beside_a_hold_past_its_term_outside_its_chain_and_its_place_is_walked_and_so_is_one_inside():
    """A step beside a hold past its term outside the act's chain and the place it takes is walked, since the model
    leaves that hold to the courier; so is one whose due hold is in its chain, or covers the place it takes.

    Scenario: `agent` declared, and `review` with a term of 300; p2 registers `agent/k2` and binds `review/x` as that
    seat, and p3 registers `agent/k3`; at 400, when p2's binding is past its term: p2's take of `agent/k4` in its own
    name; p2's take of `review/y` as `agent/k2`, whose seat holds the binding, which it names in no capacity; and
    p3's take of `review/x` as `agent/k3`, whose place the binding covers. Beside them, `agent` with a term of 300,
    and p2's take of `review/y` as `agent/k2` at 400, when its own registration, its chain, is past its term (§2;
    §8.1, step 4: what falls due elsewhere is the courier's).

    Expected behavior:
    - p2's take of `agent/k4`, and of `review/y` beside its binding, are not known;
    - p3's take of `review/x`, and p2's beside its own registration past its term, are not.
    """
    w = state([rule("agent", {"scope": "key", "eligible": "any"}), rule("review", {"eligible": "any", "term": 300}),
               take("p2", "agent/k2"), take("p2", "review/x", "agent/k2"), take("p3", "agent/k3"),
               {"do": "time", "advance": 400}])
    chained = state([rule("agent", {"scope": "key", "eligible": "any", "term": 300}), rule("review", {"eligible": "any"}),
                     take("p2", "agent/k2"), {"do": "time", "advance": 400}])

    assert WALK.known(w, take("p2", "agent/k4")) is None
    assert WALK.known(w, take("p2", "review/y", "agent/k2")) is None
    assert WALK.known(w, take("p3", "review/x", "agent/k3")) is None
    assert WALK.known(chained, take("p2", "review/y", "agent/k2")) is None


def test_a_step_the_model_refuses_right_after_an_act_that_ended_a_hold_is_walked():
    """A step the model refuses right after an act that ended a hold on its way is walked, as the same refusal is where
    nothing ended: the model answers it from the world that act left.

    Scenario: `agent` declared, and `desk` with a term of 100; p1 registers `agent/k1` and binds `desk/x` as that seat;
    at 200, p2 registers `agent/k2` and takes `desk/x` as that seat, which ends p1's binding on its way and lands; then
    p4's rule that declares `desk`, which the model refuses `not_holder` before anything falls due on its way. Beside
    it, the same rule where nothing ended on an earlier act's way (§1.1: a refused act changes nothing).

    Expected behavior:
    - the rule after the take is not known;
    - the rule with nothing ended before it is not.
    """
    start = [rule("agent", {"scope": "key", "eligible": "any"}), rule("desk", {"eligible": "any", "term": 100}),
             take("p1", "agent/k1"), take("p1", "desk/x", "agent/k1"), {"do": "time", "advance": 200},
             take("p2", "agent/k2")]
    after_an_end = state(start + [take("p2", "desk/x", "agent/k2")])
    nothing_ended = state(start)
    refused = dict(rule("desk", {"eligible": "any"}), by="p4")

    assert WALK.known(after_an_end, refused) is None
    assert WALK.known(nothing_ended, refused) is None


def test_a_send_or_a_take_refused_for_its_seat_is_walked_whatever_falls_due_on_its_way():
    """A send or a take that the model refuses for the seat it is made as is walked, whatever falls due on its way on a
    hold it names: the model refuses either before anything is brought up to date, as the text does, so neither is a
    known difference.

    Scenario: `agent` declared, and `lock` with a term of 100; p1 registers `agent/k1` and binds `lock/x` as that seat,
    then releases its registration, and p2 registers `agent/k1`; at 200, when the binding is past its term, a send as
    `agent/k1` that names the binding as its capacity, by p1, who no longer attends the seat, which the model refuses
    `not_holder` with nothing ended; the same send by p2, who attends it; and p1's send at once, when nothing is due,
    which the model refuses with nothing ended. Beside them, `agent` with a lease of 10, and p1's send at 200, when its
    own registration of `agent/k1` is past its lease too: p1 attends the seat when the act is made, and the model ends
    the registration on its way before it refuses `not_holder`. Beside them, at 200, p1's take of `lock/x` as
    `agent/k1`, whose place the binding covers, which the model refuses `not_holder` with nothing ended, and the same
    take by p2; and at once, with nothing due, p1's take of `lock/x` as `agent/k1` presenting the incarnation 0, below
    the binding's, which the model refuses `not_holder` before it reads the incarnation, and the same take by p2
    (§8.1, steps 3 and 4: the seat an act is made as is checked before anything is brought up to date, and before step
    5's generation).

    Expected behavior:
    - p1's send at 200 is not known;
    - p2's send at 200 is not;
    - p1's send at once is not;
    - p1's send beside its own registration past its lease is not;
    - p1's take of `lock/x` at 200 is not known, and nor is p2's;
    - p1's take presenting the incarnation 0 is not known, and nor is p2's.
    """
    w = state([rule("agent", {"scope": "key", "eligible": "any"}), rule("lock", {"eligible": "any", "term": 100}),
               take("p1", "agent/k1"), take("p1", "lock/x", "agent/k1")])
    registration = next(k for k, b in w.bindings.items() if b["holder"] == "p1")
    binding = next(k for k, b in w.bindings.items() if not isinstance(b["holder"], str))
    for step in ({"do": "act", "act": "release", "by": "p1", "as": "agent/k1", "hold": registration},
                 take("p2", "agent/k1")):
        w, _ = DM.step(w, step)
    late, _ = DM.step(w, {"do": "time", "advance": 200})
    lapsing = state([rule("agent", {"scope": "key", "eligible": "any", "lease": 10}),
                     rule("lock", {"eligible": "any", "term": 100}), take("p1", "agent/k1"),
                     take("p1", "lock/x", "agent/k1"), {"do": "time", "advance": 200}])
    lapsing_binding = next(k for k, b in lapsing.bindings.items() if not isinstance(b["holder"], str))
    send = {"do": "act", "act": "send", "by": "p1", "as": "agent/k1", "content": "a", "to": "agent/k2",
            "capacity": binding}

    assert WALK.known(late, send) is None
    assert WALK.known(late, dict(send, by="p2")) is None
    assert WALK.known(w, send) is None
    assert WALK.known(lapsing, dict(send, capacity=lapsing_binding)) is None
    assert WALK.known(late, take("p1", "lock/x", "agent/k1")) is None
    assert WALK.known(late, take("p2", "lock/x", "agent/k1")) is None
    assert WALK.known(w, dict(take("p1", "lock/x", "agent/k1"), incarnation=0)) is None
    assert WALK.known(w, dict(take("p2", "lock/x", "agent/k1"), incarnation=0)) is None


def test_an_answer_naming_a_set_made_as_a_seat_its_author_does_not_attend_is_walked():
    """An answer naming a set of copies, or an ask as no member, made as a seat its author does not attend, is walked,
    as the same answer of copies by the principal that attends that seat is, and an answer of an ask as a member,
    before its deadline and at it: the model and the text refuse each before anything is brought up to date.

    Scenario: `agent` and `review`, a seat of two places, declared; p1 registers `agent/k1` and binds `review/space`
    as it, and p2 registers `agent/k2`; p2 sends `x` to `review/space` in two copies under the line `k_of_n(1)`, which
    opens a set; then an answer naming that set by p1 as `agent/k2`, and by p2 as `agent/k2`. Beside it, p2 asks
    `review/space`, expecting `agent/k1` and `agent/k2`, under `majority`, its deadline at 100; then an answer naming
    the ask's set by p2 as `agent/k1`, a member it does not attend, and as `agent/k9`, no member, which it does not
    attend; and at 100, before the courier, p2's answer as `agent/k1` again (§8.1, step 3, before step 4; §4.7; §13,
    where a sentence reads two ways: "an answer to an ask made as a member seat its author does not attend", refused
    `not_asked`).

    Expected behavior:
    - p1's answer of copies, as a seat p1 does not attend, is not known;
    - nor is p2's, as the seat p2 attends;
    - nor is p2's answer of the ask as `agent/k1`, nor as `agent/k9`;
    - nor is p2's answer of the ask as `agent/k1` at 100.
    """
    w = state([rule("agent", {"scope": "key", "eligible": "any"}), rule("review", {"places": 2}),
               take("p1", "agent/k1"), take("p1", "review/space", "agent/k1"), take("p2", "agent/k2"),
               {"do": "act", "act": "send", "by": "p2", "as": "agent/k2", "to": "review/space", "content": "x",
                "copies": 2, "line": {"k_of_n": 1}}])
    answer = {"do": "act", "act": "answer", "to": next(iter(w.sets)), "as": "agent/k2"}
    asked = state([rule("agent", {"scope": "key", "eligible": "any"}), rule("review", {"places": 2}),
                   take("p1", "agent/k1"), take("p1", "review/space", "agent/k1"), take("p2", "agent/k2"),
                   {"do": "act", "act": "ask", "by": "p2", "as": "agent/k2", "to": "review/space", "content": "?",
                    "expected": ["agent/k1", "agent/k2"], "line": "majority", "deadline": 100}])
    late, _ = DM.step(asked, {"do": "time", "advance": 100})
    of_the_ask = {"do": "act", "act": "answer", "by": "p2", "to": next(iter(asked.sets))}

    assert WALK.known(w, dict(answer, by="p1")) is None
    assert WALK.known(w, dict(answer, by="p2")) is None
    assert WALK.known(asked, dict(of_the_ask, **{"as": "agent/k1"})) is None
    assert WALK.known(asked, dict(of_the_ask, **{"as": "agent/k9"})) is None
    assert WALK.known(late, dict(of_the_ask, **{"as": "agent/k1"})) is None


def test_a_step_whose_answer_made_a_message_no_entry_names_is_walked_as_a_send_s_is():
    """An answer, whose message no entry of its step names, is walked, as a send, whose entry names the message it
    made, is: the read of the answer's message is bound by the head it is served to, and where the replayer leaves that
    head unread it leaves the message's read unread with it.

    Scenario: `agent` declared; p1 registers `agent/k1` and p2 `agent/k2`; p2 sends `x` to `agent/k1`, and then p1,
    as `agent/k1`, answers the task it opened (§1.1: the table's rows for an answer name its task or set alone, while
    an answer makes its message).

    Expected behavior:
    - p2's send, whose entry names its message, is not known;
    - p1's answer is not known either.
    """
    w = state([rule("agent", {"scope": "key", "eligible": "any"}), take("p1", "agent/k1"), take("p2", "agent/k2")])
    send = {"do": "act", "act": "send", "by": "p2", "as": "agent/k2", "to": "agent/k1", "content": "x"}
    sent = state([rule("agent", {"scope": "key", "eligible": "any"}), take("p1", "agent/k1"), take("p2", "agent/k2"),
                  send])
    answer = {"do": "act", "act": "answer", "by": "p1", "as": "agent/k1", "to": next(iter(sent.tasks))}

    assert WALK.known(w, send) is None
    assert WALK.known(sent, answer) is None


def test_an_end_of_a_task_under_a_hold_whose_lease_work_breaks_is_walked_as_a_take_and_a_report_on_work_are():
    """An answer, a completion report, a refuse, a release and a take of an amendment, made under the hold of the
    task's seat where that hold's role states a lease work breaks, are each walked, since the model counts each as
    work as the text does; so are a take of the task and a report on work, a refused act and a completion once the
    task has ended, and each of them under a hold of no lease, or of a lease presence breaks.

    Scenario: `agent` declared, and `review` with a lease of 100 seconds; p1 registers `agent/k1` and binds
    `review/space` as that seat, and p2 registers `agent/k2` and sends `x` to `review/space`, which p1 takes, and whose
    deadline p2 then offers to amend; beside the five, p1's refuse for a reason of no class, and his completion report
    after p2 cancels the task. Beside it, the same with `agent` declared with a lease of 100 and the task sent to
    `agent/k1`, held under p1's registration; and the same as the first with `review` declared with no lease, and with
    a lease of 100 that presence breaks (§3.2: work under a hold is any admitted act that names it as its custody).
    Each act is p1's, as `agent/k1`.

    Expected behavior:
    - under the binding and under the registration, none of the five is known;
    - under each, nor are p1's take of the task before he holds it, his report on work, his refused refuse and his
      late completion;
    - under the binding of no lease, and of a lease presence breaks, none of the nine is known.
    """
    def held(agent, review, to):
        start = [rule("agent", agent), rule("review", review), take("p1", "agent/k1"),
                 take("p1", "review/space", "agent/k1"), take("p2", "agent/k2"),
                 {"do": "act", "act": "send", "by": "p2", "as": "agent/k2", "to": to, "content": "x"}]
        sent = state(start)
        task = next(iter(sent.tasks))
        taken = state(start + [{"do": "act", "act": "take", "by": "p1", "as": "agent/k1", "task": task}])
        offered, _ = DM.step(taken, {"do": "act", "act": "amend", "by": "p2", "as": "agent/k2", "task": task,
                                     "deadline": 500})
        by_p1 = {"do": "act", "by": "p1", "as": "agent/k1"}
        ends = [(taken, dict(by_p1, act="answer", to=task)),
                (taken, dict(by_p1, act="report", task=task, kind="completion")),
                (taken, dict(by_p1, act="refuse", task=task)), (taken, dict(by_p1, act="release", task=task)),
                (offered, dict(by_p1, act="take", amend=task))]
        canceled, _ = DM.step(taken, {"do": "act", "act": "cancel", "by": "p2", "as": "agent/k2", "task": task})
        works = [(sent, dict(by_p1, act="take", task=task)), (taken, dict(by_p1, act="report", task=task)),
                 (taken, dict(by_p1, act="refuse", task=task, reason="bored")),
                 (canceled, dict(by_p1, act="report", task=task, kind="completion"))]
        return [WALK.known(w, raw) for w, raw in ends], [WALK.known(w, raw) for w, raw in works]

    key = {"scope": "key", "eligible": "any"}
    bound = held(key, {"eligible": "any", "lease": 100}, "review/space")
    registered = held(dict(key, lease=100), {"eligible": "any"}, "agent/k1")
    unleased = held(key, {"eligible": "any"}, "review/space")
    present = held(key, {"eligible": "any", "lease": 100, "by_presence": True}, "review/space")

    assert bound == ([None] * 5, [None] * 4)
    assert registered == ([None] * 5, [None] * 4)
    assert unleased == ([None] * 5, [None] * 4)
    assert present == ([None] * 5, [None] * 4)


def test_a_pass_of_the_courier_or_a_restore_that_ends_a_hold_is_walked():
    """A pass of the courier, or a restore, that ends a hold is given to the replayer as any step is, and never as known.

    Scenario: `agent` declared with a term of 300 and p2's registration of `agent/k2`, 400 seconds later, when its
    term has run out, and a pass of the courier; and, apart, `agent` with no term, p1's registration of `agent/k1`, a
    backup, and a restore of it (§5, §8.2; §9, clause 4).

    Expected behavior:
    - the courier's pass ends p2's registration, and is not known;
    - the restore ends p1's registration, and is not known.
    """
    courier, restore = {"do": "courier"}, {"do": "restore"}
    late = state([rule("agent", {"scope": "key", "eligible": "any", "term": 300}), take("p2", "agent/k2"),
                  {"do": "time", "advance": 400}])
    backed = state([rule("agent", {"scope": "key", "eligible": "any"}), take("p1", "agent/k1"), {"do": "backup"}])

    def ended(w, raw):
        after, _ = DM.step(w, raw)
        return [k for k, b in w.bindings.items() if b["live"] and not after.bindings[k]["live"]]

    assert (ended(late, courier), WALK.known(late, courier)) == (list(late.bindings), None)
    assert (ended(backed, restore), WALK.known(backed, restore)) == (list(backed.bindings), None)


def test_every_step_the_walk_gives_as_known_is_under_release_or_other_seat():
    """Every step the walk gives as known is under one of two clauses, `RELEASE` and `OTHER_SEAT`, and it gives both.

    Scenario: the walks of the seeds 0 to 39, of 60 steps each, every step that is not known kept.

    Expected behavior:
    - the clauses given, over every step drawn, are those two and no other.
    """
    given = set()
    for seed in range(40):
        walker = WALK.Walk(seed, 60)
        while (line := walker.candidate()) is not None:
            if "known" in line:
                given.add(line["known"])
            else:
                walker.answered({"kept": True})

    assert given == {WALK.RELEASE, WALK.OTHER_SEAT}


def test_no_answer_that_known_can_return_is_a_clause_but_release_and_other_seat():
    """Whatever its state, `known` returns none or one of two clauses: a clause that no state reaches is found too.

    Scenario: the source of `known`, and the value of each of its `return`s, a literal's or a name's of its module.

    Expected behavior:
    - the values are none, `RELEASE` and `OTHER_SEAT`, and each `return` is a literal or such a name.
    """
    returns = [node.value for node in ast.walk(ast.parse(inspect.getsource(WALK.known))) if isinstance(node, ast.Return)]
    values = {vars(WALK)[x.id] if isinstance(x, ast.Name) else ast.literal_eval(x) for x in returns}

    assert values == {None, WALK.RELEASE, WALK.OTHER_SEAT}


def other_seat():
    """A space in which p1 attends `agent/k1` and `agent/k2`, and p2, as `agent/k3`, sent `agent/k2` a task; the task."""
    w = state([rule("agent", {"scope": "key", "eligible": "any"}), take("p1", "agent/k1"), take("p1", "agent/k2"),
               take("p2", "agent/k3"),
               {"do": "act", "act": "send", "by": "p2", "as": "agent/k3", "to": "agent/k2", "content": "x"}])
    return w, next(iter(w.tasks))


def test_a_take_of_a_task_made_as_another_seat_its_principal_attends_is_known():
    """A take of a task, made as another agent's seat than the task's, which its principal also attends, is a known
    difference; made as the task's own seat it is not.

    Scenario: p1 attends `agent/k1` and `agent/k2`, and a task stands at `agent/k2`; p1's act as each (§2).

    Expected behavior:
    - as `agent/k1` it is known, by the clause of §2;
    - as `agent/k2` it is not.
    """
    w, task = other_seat()
    raw = {"do": "act", "act": "take", "by": "p1", "task": task}

    assert WALK.known(w, dict(raw, **{"as": "agent/k1"})) == WALK.OTHER_SEAT
    assert WALK.known(w, dict(raw, **{"as": "agent/k2"})) is None


def test_an_answer_of_a_task_made_as_another_seat_its_principal_attends_is_known():
    """An answer of a task, made as another agent's seat than the task's, which its principal also attends, is a known
    difference; made as the task's own seat it is not.

    Scenario: p1 attends `agent/k1` and `agent/k2`, and a task stands at `agent/k2`; p1's act as each (§2).

    Expected behavior:
    - as `agent/k1` it is known, by the clause of §2;
    - as `agent/k2` it is not.
    """
    w, task = other_seat()
    raw = {"do": "act", "act": "answer", "by": "p1", "to": task}

    assert WALK.known(w, dict(raw, **{"as": "agent/k1"})) == WALK.OTHER_SEAT
    assert WALK.known(w, dict(raw, **{"as": "agent/k2"})) is None


def test_a_completion_report_made_as_another_seat_its_principal_attends_is_known():
    """A completion report on a task, made as another agent's seat than the task's, which its principal also attends, is a known
    difference; made as the task's own seat it is not.

    Scenario: p1 attends `agent/k1` and `agent/k2`, and a task stands at `agent/k2`; p1's act as each (§2).

    Expected behavior:
    - as `agent/k1` it is known, by the clause of §2;
    - as `agent/k2` it is not.
    """
    w, task = other_seat()
    raw = {"do": "act", "act": "report", "by": "p1", "task": task, "kind": "completion"}

    assert WALK.known(w, dict(raw, **{"as": "agent/k1"})) == WALK.OTHER_SEAT
    assert WALK.known(w, dict(raw, **{"as": "agent/k2"})) is None


def test_a_release_of_a_task_made_as_another_seat_its_principal_attends_is_known():
    """A release of a task, made as another agent's seat than the task's, which its principal also attends, is a known
    difference; made as the task's own seat it is not.

    Scenario: p1 attends `agent/k1` and `agent/k2`, and a task stands at `agent/k2`; p1's act as each (§2).

    Expected behavior:
    - as `agent/k1` it is known, by the clause of §2;
    - as `agent/k2` it is not.
    """
    w, task = other_seat()
    raw = {"do": "act", "act": "release", "by": "p1", "task": task}

    assert WALK.known(w, dict(raw, **{"as": "agent/k1"})) == WALK.OTHER_SEAT
    assert WALK.known(w, dict(raw, **{"as": "agent/k2"})) is None


def test_an_act_on_a_task_at_a_seat_whose_role_s_seats_are_no_longer_keys_is_walked():
    """An act on a task at a seat of a role that declares its seats as keys no more is walked, made as another seat its
    principal attends too.

    Scenario: p1 attends `agent/k1` and `agent/k2`, and a task stands at `agent/k2`; the owner declares `agent` again,
    with its `scope` a path, and p1, whose registrations stand, refuses the task as `agent/k1` (§2, §3.2).

    Expected behavior:
    - before the declaration p1's refusal is known, by the clause of §2;
    - after it p1 still attends `agent/k2`, and the refusal is not known.
    """
    w, task = other_seat()
    refuse = {"do": "act", "act": "refuse", "by": "p1", "as": "agent/k1", "task": task}
    after, _ = DM.step(w, rule("agent", {"scope": "path", "eligible": "any"}))

    assert WALK.known(w, refuse) == WALK.OTHER_SEAT
    assert DM.H.acts_as(after, "p1", ("agent", "k2"))
    assert WALK.known(after, refuse) is None


def test_an_act_is_not_known_where_the_courier_s_pass_fails(monkeypatch):
    """An act the model brings nothing up to date for is not known where the courier's pass, by which the walk reads
    what is due, fails.

    Scenario: p1's registration of `agent/k1` under a lease of 10, 60 seconds later, and its release, which is known by
    the clause of §8.1; then the same, where the driver's pass of the courier raises.

    Expected behavior:
    - the release is known, by the clause of §8.1, step 4;
    - where the pass raises, it is not.
    """
    w = state([rule("agent", {"scope": "key", "eligible": "any", "lease": 10}), take("p1", "agent/k1"),
               {"do": "time", "advance": 60}])
    release = {"do": "act", "act": "release", "by": "p1", "as": "agent/k1", "hold": next(iter(w.bindings))}

    assert WALK.known(w, release) == WALK.RELEASE

    def fails(_w, _step):
        raise ValueError("no pass")
    monkeypatch.setattr(WALK.DM, "step", fails)
    assert WALK.known(w, release) is None

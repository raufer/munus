# SPDX-License-Identifier: Apache-2.0
"""Stage 3, §6.3 and §6.4: distinct parties, judged records and their four rules."""
from kernel import Client, Courier, Role, Tick, run, world

PLANTED = (("case-yes", "holds"), ("case-no", "not"))
CLAUSE = dict(what="clause", name="safe-send", on="send", effect="gate", judged="safe", accepts=(("m1", 0.7),), wait=20)


def space(fixes=(), bugs=(), enforce=True, **clause):
    a, b, j, root = Client("a"), Client("b"), Client("j"), Client("root")
    own = lambda **args: root("rule", capacity="owner/space", **args)  # noqa: E731
    s = run(world(fixes=fixes, bugs=bugs, agent=Role("agent", lease=None)), a.register(), b.register(), j.register(),
            root.register(), root("take", seat="owner/space"), j("take", seat="desk/1"),
            own(what="kind", name="safe", judged=True, planted=PLANTED), own(what="kind", name="done"),
            own(**{**CLAUSE, **clause}))
    if enforce:
        s = run(s, j("witness", capacity="desk/1", kind="safe", about=("case", 1), over="case-yes", belief=0.9, by="m1"),
                j("witness", capacity="desk/1", kind="safe", about=("case", 2), over="case-no", belief=0.2, by="m1"),
                own(what="rollout", name=clause.get("name", "safe-send"), to="enforce"))
        assert s.reply["outcome"] == "admitted"
    return s, a, b, j, own


def judge(j, key, belief, by="m1", **more):
    return j("witness", capacity="desk/1", kind="safe", about=("act", key), belief=belief, by=by, **more)


def test_rule1_and_rule2_are_checked_when_the_clause_is_declared():
    s, a, b, j, own = space(enforce=False)
    bad = {"judged_only_narrows": dict(effect="refuse"), "judged_starts_in_log": dict(rollout="enforce"),
           "no_accepts": dict(accepts=()), "undeclared_kind": dict(judged="done")}
    for code, change in bad.items():
        assert run(s, own(**{**CLAUSE, "name": "x", **change})).reply["code"] == code
    s = run(s, own(what="kind", name="one-sided", judged=True, planted=PLANTED[:1]), own(**{**CLAUSE, "judged": "one-sided"}))
    assert s.reply["code"] == "no_planted_cases"


def test_rule2_it_starts_in_log_and_is_raised_only_when_every_planted_case_lies_on_its_side():
    s, a, b, j, own = space(enforce=False)
    s = run(s, a("send", to="agent/b", body="x"))
    assert s.reply["outcome"] == "admitted" and s.x["breaches"] == [("safe-send", "a", "a-2")]
    s = run(s, own(what="rollout", name="safe-send", to="enforce"))
    assert s.reply["code"] == "not_calibrated"
    s = run(s, j("witness", capacity="desk/1", kind="safe", about=("case", 1), over="case-yes", belief=0.9, by="m1"),
            j("witness", capacity="desk/1", kind="safe", about=("case", 2), over="case-no", belief=0.8, by="m1"),
            own(what="rollout", name="safe-send", to="enforce"))
    assert s.reply["code"] == "not_calibrated"  # the planted `not` case lies above the floor


def test_a_judged_gate_passes_on_a_record_at_or_above_the_floor_of_an_accepted_answerer():
    s, a, b, j, own = space()
    s = run(s, a("send", to="agent/b", body="x"))
    key = s.reply["entry"].rev
    assert s.reply["outcome"] == "gated" and s.reply["waits"] == ("judged", "safe-send")
    assert run(s, judge(j, key, 0.9, by="m2")).x["gated"][key]["status"] == "waiting"  # a floor does not travel
    assert run(s, a("witness", kind="safe", about=("act", key), belief=0.9)).reply["code"] == "no_power"
    low = run(s, judge(j, key, 0.4), Courier())
    assert low.x["gated"][key]["status"] == "waiting" and not low.x.get("tasks")
    assert run(low, Tick(20), Courier()).x["gated"][key]["status"] == "expired"  # A23: no silence, it ends
    s = run(s, judge(j, key, 0.8))
    assert s.x["gated"][key]["status"] == "passed" and len(s.x["tasks"]) == 1
    assert s.x["gated"][key]["used"] == (1, s.rev - 1)  # P18: the belief is in an earlier entry


def test_rule3_silence_is_declared():
    for on_silence, status, tasks in (("stop", "expired", 0), ("proceed", "passed", 1), ("escalate", "waiting", 0)):
        s, a, b, j, own = space(on_silence=on_silence)
        s = run(s, a("send", to="agent/b", body="x"), Tick(20), Courier(), Courier())
        g = list(s.x["gated"].values())[0]
        assert (g["status"], len(s.x.get("tasks", {}))) == (status, tasks), on_silence
        if on_silence == "proceed":
            assert ("safe-send", "unjudged", g["key"]) in s.x["breaches"]
            assert [e.act for e in s.entries if e.act == "on_silence"] == ["on_silence"]  # the plane's own entry
        if on_silence == "escalate":
            assert run(s, Tick(40), Courier()).x["gated"][g["key"]]["status"] == "expired"  # A24


def test_a_record_counts_only_if_its_witness_is_not_the_acts_author():
    s, a, b, j, own = space()
    s = run(s, j("send", to="agent/b", body="mine"))
    key = s.reply["entry"].rev
    s = run(s, judge(j, key, 0.9))
    assert s.reply["code"] == "not_distinct" and s.x["gated"][key]["status"] == "waiting"


def test_a_belief_between_needs_a_judged_kind_and_under_one_id_another_belief_is_refused():
    s, a, b, j, own = space()
    s = run(s, j("witness", capacity="desk/1", kind="done", about=("task", 1), belief=0.5))
    assert s.reply["code"] == "belief_needs_a_judged_kind"
    s = run(s, a("send", to="agent/b", body="x"))
    key = s.reply["entry"].rev
    s = run(s, judge(j, key, 0.4, id="v1"), judge(j, key, 0.9, id="v1"))
    assert s.reply["code"] == "id_reused" and s.x["gated"][key]["status"] == "waiting"
    s = run(s, judge(j, key, 0.9, id="v2"))  # A23: under a new id the same witness states another belief
    assert s.x["gated"][key]["status"] == "passed"


def test_a_person_with_the_power_settles_it_with_a_reason():
    s, a, b, j, own = space()
    root = Client("root")
    s = run(s, a("send", to="agent/b", body="x"))
    key = s.reply["entry"].rev
    s = run(s, root("witness", id="settle-1", capacity="owner/space", kind="safe", about=("act", key), belief=1, reason="read it"))
    assert s.x["gated"][key]["status"] == "passed" and s.x["records"][-1]["settles"]


def test_E9_a_judged_gate_on_a_take_makes_a_hold_begin_in_the_step_of_the_record():
    """P17: "No hold begins ... by a judged record." Rule 1 allows the effect `gate` on any act."""
    s, a, b, j, own = space(on="take", name="safe-take")
    s = run(s, a("take", seat="file/x"))
    key = s.reply["entry"].rev
    assert s.reply["outcome"] == "gated" and len(s.holds) == 6
    s = run(s, judge(j, key, 0.9))
    assert s.holds[7].holder == "agent/a" and s.entries[-1].act == "pass"
    s, a, b, j, own = space(fixes={"judged_never_gates_take"}, enforce=False)
    assert run(s, own(**{**CLAUSE, "on": "take", "name": "safe-take"})).reply["code"] == "judged_never_gates_take"

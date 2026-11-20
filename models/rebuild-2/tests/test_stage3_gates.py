# SPDX-License-Identifier: Apache-2.0
"""Stage 3, §5 and §6.5: a gated act and its pass, clauses, rollout, a confidential clause."""
from kernel import Client, Courier, Role, Tick, run, world


def space(**x):
    a, b, root = Client("a"), Client("b"), Client("root")
    s = world(agent=Role("agent", lease=None))
    s.x.update(x)
    s = run(s, a.register(), b.register(), root.register(), root("take", seat="owner/space"))
    return s, a, b, root


def rule(root, **args):
    return root("rule", capacity="owner/space", **args)


def test_a_gated_act_is_an_entry_that_is_not_in_effect_and_passes_once():
    s, a, b, _ = space()
    s = run(s, a("send", to="agent/b", body="later", not_before=10))
    assert s.reply["outcome"] == "gated" and s.entries[-1].outcome == "gated" and not s.x.get("tasks")
    s = run(s, a.last)  # a retry returns what was recorded
    assert s.reply["outcome"] == "gated" and s.reply["retry"]
    s = run(s, Tick(9), Courier())
    assert not s.x.get("tasks")
    s = run(s, Tick(10), Courier(), Courier())
    assert len(s.x["tasks"]) == 1 and [e.act for e in s.entries if e.outcome == "applied"][0] == "pass"
    assert s.x["gated"][5]["passes"] == 1


def test_a_gated_act_never_passes_after_it_expires():
    s, a, b, _ = space()
    s = run(s, a("send", to="agent/b", body="later", not_before=10, expires=12), Tick(13), Courier())
    assert s.x["gated"][5]["status"] == "expired" and not s.x.get("tasks")
    assert ("a", ("gate_expired", 5)) in s.notices


def test_a_plan_waits_for_its_authors_own_apply():
    s, a, b, _ = space()
    s = run(s, a("send", id="plan-1", to="agent/b", body="x", plan=True), b("apply", of="plan-1"))
    assert s.reply["code"] == "no_plan"
    s = run(s, a("apply", of="plan-1"))
    assert s.reply["outcome"] == "admitted" and len(s.x["tasks"]) == 1


def test_at_the_pass_the_capacity_is_read_again_at_the_generation_it_named():
    s, a, b, _ = space()
    s = run(s, a("send", to="agent/b", body="later", not_before=10), a.register(incarnation=1), Tick(10), Courier())
    assert s.x["gated"][5]["status"] == "failed" and not s.x.get("tasks")
    assert ("a", ("gate_failed", 5, "hold_ended")) in s.notices


def test_on_full_gate_is_a_queue_for_a_place():
    s, a, b, _ = space()
    s.roles["lab"] = Role("lab", kind="role", on_full="gate")
    s = run(s, a("take", seat="lab/1"), b("take", seat="lab/1"))
    assert s.reply["outcome"] == "gated" and len(s.holds) == 5
    s = run(s, a("release", seat="lab/1"), Courier())
    assert s.holds[6].holder == "agent/b" and s.x["gated"][6]["status"] == "passed"


def test_a_clause_refuses_with_a_code_the_rule_and_the_fix_and_in_log_it_stops_nothing():
    s, a, b, root = space()
    s = run(s, a("rule", what="clause", name="no-big", on="send", cond=("size", "gt", 5)))
    assert s.reply["code"] == "no_power"
    s = run(s, rule(root, what="clause", name="no-big", on="send", cond=("size", "gt", 5), fix="send less"))
    assert s.x["epoch"] == 1  # every change to a rule starts a new epoch
    s = run(s, a("send", to="agent/b", size=9, body="x"))
    assert (s.reply["by"], s.reply["code"], s.reply["rule"], s.reply["fix"]) == ("plane", "rule", "no-big", "send less")
    s = run(s, rule(root, what="rollout", name="no-big", to="log"), a("send", to="agent/b", size=9, body="x"))
    assert s.reply["outcome"] == "admitted" and s.x["breaches"] == [("no-big", "a", "a-4")]


def test_a_confidential_clause_may_only_refuse_and_never_says_what_it_says():
    s, a, b, root = space()
    s = run(s, rule(root, what="clause", name="hush", on="send", effect="gate", confidential=True))
    assert s.reply["code"] == "confidential_only_refuses"
    s = run(s, rule(root, what="clause", name="hush", on="send", cond=("size", "gt", 5), confidential=True, fix="secret"),
            a("send", to="agent/b", size=9, body="x"))
    assert (s.reply["code"], s.reply["rule"], s.reply["fix"]) == ("confidential", "hush", "")


def test_a_gate_that_reads_a_field_states_what_binds_it_and_a_grouped_measure_states_absence():
    s, a, b, root = space()
    s = run(s, rule(root, what="clause", name="g", on="send", effect="gate", reads=("size",)))
    assert s.reply["code"] == "unbound_field"
    s = run(s, rule(root, what="clause", name="g", on="send", effect="gate", reads=("size",), binds="nothing"))
    assert s.reply["outcome"] == "admitted"
    s = run(s, rule(root, what="kind", name="quote"), rule(root, what="field", kind="quote", field="premium"),
            rule(root, what="measure", name="by-premium", group_by="premium"))
    assert s.reply["code"] == "absence_unstated" and "premium" in s.x["unread"]


def test_a_field_required_from_an_epoch_does_not_bind_an_act_made_earlier():
    s, a, b, root = space()
    s = run(s, rule(root, what="kind", name="quote"), a("send", to="agent/b", mkind="quote", body="old", not_before=10),
            rule(root, what="field", kind="quote", field="premium", readers=("r",)),
            a("send", to="agent/b", mkind="quote", body="new"))
    assert s.reply["code"] == "missing_field"
    s = run(s, Tick(10), Courier())
    assert len(s.x["tasks"]) == 1 and s.x["msgs"][1]["body"] == "old"  # judged by its own epoch


def test_a_miss_carries_the_nearest_valid_values_and_never_picks():
    s, a, b, root = space()
    s = run(s, rule(root, what="kind", name="review"), b("witness", capacity="desk/1", kind="reveiw", about=("task", 1)))
    assert s.reply["code"] == "hold_ended"  # a capacity that is not held
    s = run(s, b("take", seat="desk/1"), b("witness", capacity="desk/1", kind="reveiw", about=("task", 1)))
    assert s.reply["code"] == "undeclared" and s.reply["nearest"] == ("review",)
    s = run(s, a("send", to="agnet/b", body="x"))
    assert s.reply["code"] == "no_such_address" and not s.x.get("tasks")

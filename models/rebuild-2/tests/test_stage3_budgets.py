# SPDX-License-Identifier: Apache-2.0
"""Stage 3: a witnessed completion (§4.5, §6.3), budgets (§1.5), two default guards (§6.7), and
the errors E1, E2, E5, E6 with their traces and switches."""
import kernel.props2  # noqa: F401
import kernel.props3  # noqa: F401
from kernel import Client, Courier, DoorReply, Role, Tick, run, world
from kernel.budgets import left
from kernel.explore import checked
from kernel.tasks import position


def space(fixes=(), **x):
    a, b, j, root = Client("a"), Client("b"), Client("j"), Client("root")
    s = world(fixes=fixes, agent=Role("agent", lease=None))
    s.x.update(x)
    s = run(s, a.register(), b.register(), j.register(), root.register(), root("take", seat="owner/space"),
            j("take", seat="desk/1"), root("rule", capacity="owner/space", what="kind", name="done"))
    return s, a, b, j


def test_a_completion_is_gated_until_its_witness_and_the_witness_is_never_the_performer():
    s, a, b, j = space()
    s = run(s, a("send", to="agent/b", witness=True, deadline=50, body="fix"), Courier(), b("answer", task=1, body="fixed"))
    assert s.reply["outcome"] == "gated" and position(s, s.x["tasks"][1]) == "unverified"
    s = run(s, b("take", seat="desk/1"), b("witness", capacity="desk/1", kind="done", about=("task", 1)))
    assert s.reply["code"] == "not_distinct"  # b was handed the task and answered it
    s, bad = checked(s, [j("witness", capacity="desk/1", kind="done", about=("task", 1))])
    assert bad is None and s.x["tasks"][1].ending[:2] == ("completed", "answer")


def E6(fixes=()):
    s, a, b, j = space(fixes)
    events = [a("send", to="agent/b", witness=True, deadline=50, body="fix"), Courier(), b("answer", task=1, body="fixed"),
              j("witness", capacity="desk/1", kind="done", about=("task", 1)), j("send", about=1, to="agent/a", body="by the way")]
    return checked(s, events)


def test_E6_a_record_stops_counting_after_the_task_it_confirmed_has_closed():
    """§6.3: "a record already made stops counting in the step in which its witness's principal
    does either". P4: "a closed task never changes". P13: "before the record or after"."""
    s, bad = E6()
    assert bad[0] == 4 and bad[2][0].startswith("P13") and s.x["tasks"][1].ending[0] == "completed"
    s, bad = E6(fixes={"witness_stays_out"})
    assert bad is None and s.reply["code"] == "witness_stays_out"


def budget(fixes=()):
    s, a, b, j = space(fixes)
    return run(s, a("send", to="agent/b", budget=(("tokens", 10),), body="parent")), a, b, j


def test_a_child_is_never_given_more_than_its_parent_has_left():
    s, a, b, j = budget(fixes={"p19_budget_less_used"})
    s, bad = checked(s, [Courier(), b("send", to="agent/j", parent=1, budget=(("tokens", 6),), body="child")])
    assert bad is None and left(s, 1, "tokens") == 4
    s, bad = checked(s, [b("send", to="agent/j", parent=1, budget=(("tokens", 5),), body="child 2")])
    assert bad is None and s.reply["code"] == "over_budget"
    s, bad = checked(s, [b("cost", about=2, meter="tokens", amount=3), b("cost", about=2, meter="minutes", amount=3)])
    assert s.reply["code"] == "undeclared" and left(s, 2, "tokens") == 3 and left(s, 1, "tokens") == 4
    s, bad = checked(s, [b("cancel", task=2)])  # the child ends: what it used is its parent's
    assert bad is None and left(s, 1, "tokens") == 7


def test_E1_P19_counts_what_the_children_were_given_twice():
    """§1.5: what is left is "the budget less both". P19: what the "open children were given
    never exceeds what the task has left". 6 of 10 given leaves 4, and 6 exceeds 4."""
    s, a, b, j = budget()
    s, bad = checked(s, [Courier(), b("send", to="agent/j", parent=1, budget=(("tokens", 6),), body="child")])
    assert s.reply["outcome"] == "admitted" and bad[2] == ["P19: task 1: its open children were given 6 tokens, and it has 4 left"]


def test_E2_a_cost_above_what_a_task_has_left_is_admitted():
    """§1.5 bounds what a child is given, and nothing bounds what is recorded as used."""
    events = lambda a, b: [Courier(), b("send", to="agent/j", parent=1, budget=(("tokens", 6),), body="c1"),  # noqa: E731
                           b("send", to="agent/j", parent=1, budget=(("tokens", 4),), body="c2"),
                           b("cost", about=2, meter="tokens", amount=9), a("cancel", task=2)]
    s, a, b, j = budget(fixes={"p19_budget_less_used"})
    s, bad = checked(s, events(a, b))
    assert bad[0] == 3 and bad[2] == ["P19: task 2: its open children were given 0 tokens, and it has -3 left"]
    s, a, b, j = budget(fixes={"p19_budget_less_used", "cost_capped"})
    s, bad = checked(s, events(a, b))
    assert bad is None and not s.x.get("costs")


def test_past_the_cap_new_tasks_are_gated_and_nothing_on_a_reply_path_is():
    s, a, b, j = space(cap=2)
    s = run(s, a("send", to="agent/b", body="1"), j("send", to="agent/b", body="2"), a("send", to="agent/b", body="3"))
    assert s.reply["outcome"] == "gated" and s.reply["waits"] == ("cap", "agent/b") and len(s.x["tasks"]) == 2
    s = run(s, a("send", about=1, to="agent/b", body="joined"))
    assert s.reply["outcome"] == "admitted" and len(s.x["tasks"]) == 2  # a joined message opens no task
    s = run(s, Courier(), DoorReply("b", "agent/b", "taken"), b("answer", task=1, body="done"), Courier())
    assert len(s.x["tasks"]) == 3 and s.x["gated"][10]["status"] == "passed"  # L2


def test_the_budget_for_a_pair_counts_joined_messages_and_never_an_answer():
    s, a, b, j = space(pair_limit=3, pair_window=24)
    s = run(s, a("send", to="agent/b", body="1"), Courier(), b("send", about=1, body="q"), a("send", about=1, to="agent/b", body="r"),
            a("send", to="agent/b", body="4"))
    assert s.reply["code"] == "pair_budget" and len(s.x["exchanges"]) == 3
    s = run(s, b("answer", task=1, body="done"))
    assert s.reply["outcome"] == "admitted" and len(s.x["exchanges"]) == 3
    s = run(s, Tick(24), a("send", to="agent/b", body="next day"))
    assert s.reply["outcome"] == "admitted"


def test_E5_a_question_moves_the_senders_deadline_as_far_as_its_asker_likes():
    """§4.3: the task's "own deadline does not run until the sender's next message about the
    task, or that time". Nothing bounds that time. §5: a deadline is moved by "the party owed"."""
    def trace(fixes=()):
        s, a, b, j = space(fixes)
        return run(s, a("send", to="agent/b", deadline=10, body="x"), Courier(), b("send", about=1, body="?", reply_by=10_000),
                   Tick(9_999), Courier())
    assert trace().x["tasks"][1].ending is None
    assert trace(fixes={"pause_bounded"}).x["tasks"][1].ending == ("expired", "deadline", 9_999)
    assert trace(fixes={"pause_bounded"}).x["tasks"][1].deadline == 20  # stopped for its own length at most

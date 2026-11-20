# SPDX-License-Identifier: Apache-2.0
"""Traces for findings that the staged tests do not already pin."""
from kernel import Client, Courier, Role, run, world
from kernel.explore import checked
from kernel.tasks import position


def test_A7_two_runtimes_that_present_the_same_incarnation_evict_each_other_in_turn():
    """§3.3: "A take that presents an older incarnation is refused, so two runtimes of one
    principal cannot evict each other in turn." The text does not say who makes an incarnation,
    nor what an equal one does. L5 holds only if every runtime presents a larger one."""
    one, two = Client("a"), Client("a")
    two.n = 100  # a second runtime of the same principal: its own ids
    s = run(world(), one.register())
    for turn in range(6):
        runtime = (two, one)[turn % 2]
        s = run(s, runtime.register(incarnation=0))
        assert s.reply["outcome"] == "admitted" and s.holds[1].gen == turn + 2  # each fences the other
    s = run(s, one.register(incarnation=1), two.register(incarnation=0))
    assert s.reply["code"] == "older_incarnation"  # L5: one attends, the other has stopped


def test_A35_an_assignment_at_once_makes_a_task_working_before_its_assignee_has_acted():
    a, b, root = Client("a"), Client("b"), Client("root")
    lead = Role("lead", kind="role", carries=frozenset({"assign"}), assigns="at-once")
    s = run(world(agent=Role("agent", lease=None), lead=lead), a.register(), b.register(), root.register(),
            root("take", seat="lead/1"), a("send", to="desk/1", body="x"))
    s, bad = checked(s, [root("assign", capacity="lead/1", task=1, to="agent/b")])
    t = s.x["tasks"][1]
    assert bad is None and position(s, t) == "working" and t.custodian is None and t.taken_on == "assign"
    s = run(s, b("take", task=1))  # the assign is what makes b eligible to take it (§3.3 rule 1)
    assert s.x["tasks"][1].custodian == ("b", "agent/b")


def test_A9_at_an_agents_seat_a_task_cannot_be_answered_before_the_courier_hands_it():
    a, b = Client("a"), Client("b")
    s = run(world(agent=Role("agent", lease=None)), a.register(), b.register(), a("send", to="agent/b", body="x"),
            b("answer", task=1, body="done"))
    assert s.reply["code"] == "not_handed"
    s = run(s, Courier(), b("answer", task=1, body="done"))
    assert s.x["tasks"][1].ending[:2] == ("completed", "answer")

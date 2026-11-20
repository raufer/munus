# SPDX-License-Identifier: Apache-2.0
"""Stage 2, §4.1 to §4.6: the message and the task, custody that is not debt, endings."""
from kernel import Client, Courier, Cursor, DoorReply, Heartbeat, Role, Tick, run, world
from kernel.tasks import brief, position


def sent(lease=None, **args):
    a, b = Client("a"), Client("b")
    s = run(world(agent=Role("agent", lease=lease)), a.register(), b.register(), a("send", to="agent/b", body="hi", **args))
    return s, a, b


def pos(s, tid=1):
    return position(s, s.x["tasks"][tid])


def test_a_send_opens_one_task_and_the_message_has_no_custodian_or_deadline():
    s, a, b = sent()
    t, m = s.x["tasks"][1], s.x["msgs"][1]
    assert (t.msg, t.address, t.owed_to, t.deadline, t.custodian, pos(s)) == (1, "agent/b", "agent/a", 100, None, "waiting")
    assert not {"custodian", "position", "deadline", "ending"} & set(m)


def test_the_plane_records_the_hand_before_the_call_and_the_take_lays_no_duty():
    s, a, b = sent()
    s = run(s, b("take", task=1))
    assert s.reply["code"] == "not_handed"  # A9: rule 1, only its custodian's hand makes it eligible
    s = run(s, Courier())
    assert [(e.act, e.outcome) for e in s.entries[-2:]] == [("hand", "applied"), ("wake", "applied")] and pos(s) == "waiting"
    s = run(s, DoorReply("b", "agent/b", "taken"))
    t = s.x["tasks"][1]
    assert t.custodian == ("b", "agent/b") and pos(s) == "taken" and t.taken_on is None
    assert set(t.miles) == {"handed", "taken"}
    s = run(s, b("attend", task=1))
    assert s.x["tasks"][1].ending[:2] == ("completed", "attention")
    assert ("ending", 1, s.rev) in s.x["heads"]["agent/a"]  # the party it is owed to is told


def test_a_message_about_it_takes_it_on_and_attention_no_longer_completes_it():
    s, a, b = sent()
    s = run(s, Courier(), b("send", about=1, body="on it"))  # any act on a handed task lands the take
    assert pos(s) == "working" and len(s.x["tasks"]) == 1 and s.x["tasks"][1].joined == [2]
    s = run(s, b("attend", task=1))
    assert s.reply["code"] == "taken_on"
    s = run(s, b("report", task=1, kind="completion"))
    assert s.x["tasks"][1].ending[:2] == ("completed", "report")


def test_joining_opens_no_task_and_a_third_party_or_a_closed_task_opens_its_own():
    s, a, b = sent()
    c = Client("c")
    s = run(s, c.register(), a("send", about=1, to="agent/b", body="more"))
    assert len(s.x["tasks"]) == 1 and ("joined", 2, s.rev) in s.x["heads"]["agent/b"]
    s = run(s, c("send", about=1, to="agent/b", body="me too"))
    assert len(s.x["tasks"]) == 2 and s.x["tasks"][2].owed_to == "agent/c"
    s = run(s, a("cancel", task=1), a("send", about=1, to="agent/b", body="again"))
    assert len(s.x["tasks"]) == 3 and s.x["tasks"][1].ending[0] == "canceled"


def test_a_question_stops_the_tasks_own_clock_until_the_sender_speaks_or_the_time_passes():
    s, a, b = sent(deadline=20)
    s = run(s, Courier(), Tick(5), b("send", about=1, body="which?", reply_by=50))
    assert pos(s) == "input-required"
    s = run(s, Tick(30), Courier())
    assert s.x["tasks"][1].ending is None  # its own deadline does not run
    s2 = run(s, Tick(35), a("send", about=1, body="that one"))
    assert s2.x["tasks"][1].deadline == 50 and pos(s2) == "working"
    s = run(s, Tick(60), Courier())  # no reply: the custodian is told, the clock runs from 50
    assert (("b", "agent/b"), ("no_reply", 1)) in s.notices and s.x["tasks"][1].deadline == 65
    s = run(s, b("refuse", task=1, reason="silence"))
    assert s.x["tasks"][1].ending[:2] == ("refused", "silence")


def test_the_four_endings_and_a_completion_after_the_ending_counts_for_nothing():
    s, a, b = sent(deadline=10)
    s = run(s, Courier())
    assert run(s, DoorReply("b", "agent/b", "refused")).x["tasks"][1].ending[:2] == ("refused", "declined")
    assert run(s, DoorReply("b", "agent/b", "gone")).x["tasks"][1].ending[:2] == ("refused", "gone")
    assert run(s, a("cancel", task=1)).x["tasks"][1].ending[0] == "canceled"
    s = run(s, Tick(10), Courier())
    t = s.x["tasks"][1]
    assert t.ending == ("expired", "deadline", 10) and [e.due for e in s.entries if e.act == "expire"] == [10]
    s = run(s, b("answer", task=1, body="late"))
    assert s.reply["outcome"] == "admitted" and s.x["tasks"][1].ending == t.ending and s.x["tasks"][1].ends == 1
    assert s.x["tasks"][1].late == [("completed", "answer", 10)]


def test_custody_returns_to_the_seat_and_the_next_holder_is_handed_a_brief():
    s, a, b = sent(lease="presence")
    s = run(s, Courier(), DoorReply("b", "agent/b", "taken"), Tick(9), Heartbeat("a", "agent/a"),
            a("send", about=1, body="more"), Tick(12), Courier())
    t = s.x["tasks"][1]
    assert s.holds[2].ended == "lease" and t.custodian is None and pos(s) == "waiting"
    s = run(s, a("send", about=1, body="and more"))  # nobody holds it: it waits at the seat
    assert brief(s, "agent/b") == {"open": {1: [2, 3]}, "ended": [], "owed": []}
    assert brief(s, "agent/a")["owed"] == [1]


def test_a_task_is_set_aside_after_the_stated_number_of_hands():
    s, a, b = sent()
    for _ in range(3):
        s = run(s, Courier(), DoorReply("b", "agent/b", "none"))
    assert s.x["tasks"][1].hands == 1  # the card does not say a repeated hand is safe
    s.x["cards"] = {"b": {"repeat": True}}
    for _ in range(3):
        s = run(s, Courier(), DoorReply("b", "agent/b", "none"))
    s = run(s, Courier())
    assert s.x["tasks"][1].hands == 3 and pos(s) == "set aside"


def test_one_hand_is_outstanding_for_each_door_and_a_cursor_never_runs_ahead():
    s, a, b = sent()
    s = run(s, a("send", to="agent/b", body="two"), Courier())
    assert [t.hands for t in s.x["tasks"].values()] == [1, 0]
    s = run(s, Cursor("b", "agent/b", 0, 3))
    assert s.reply["code"] == "cursor_ahead"
    s = run(s, Cursor("b", "agent/b", 1, 1), DoorReply("b", "agent/b", "taken"), Courier())
    assert [t.hands for t in s.x["tasks"].values()] == [1, 1] and "shown" in s.x["tasks"][1].miles

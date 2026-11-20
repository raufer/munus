# SPDX-License-Identifier: Apache-2.0
"""Stage 4, §8, §9, §10: admission's order, the courier, the door, a restore, revoking a principal."""
import pytest

import kernel.props2  # noqa: F401
import kernel.props3  # noqa: F401
import kernel.props4  # noqa: F401
from kernel import Backup, Client, Courier, DoorReply, Heartbeat, Restore, Role, Tick, run, world
from kernel.alphabets import stage3
from kernel.explore import checked, walk
from kernel.machine import read
from kernel.props2 import liveness
from test_stage3_props import FIXES, start


def space(bugs=(), lease=None, **roles):
    a, b, c, root = (Client(p) for p in ("a", "b", "c", "root"))
    s = run(world(bugs=bugs, agent=Role("agent", lease=lease), **roles), a.register(), b.register(), c.register(),
            root.register(), root("take", seat="owner/space"))
    return s, a, b, c, root


def test_step4_records_what_is_due_before_step5_judges_and_a_refusal_keeps_the_plane_s_entry():
    s, a, b, c, root = space(lease="presence")
    s = run(s, Tick(11), a("take", seat="file/x"))
    assert s.reply["code"] == "not_attending" or s.reply["code"] == "hold_ended"
    assert [(e.act, e.due, e.time) for e in s.entries[-1:]] == [("end", 10, 11)]  # A28: the refused act made none
    assert s.refusals[("§3.3 rule 3", "a")] == 1


def test_two_couriers_at_once_do_no_harm_and_a_late_reaction_is_never_dropped():
    s, a, b, c, root = space(lease="presence")
    s = run(s, a("send", to="agent/b", deadline=5, body="x"), Tick(40), Courier())
    n = len(s.entries)
    assert {(e.act, e.due) for e in s.entries if e.outcome == "applied"} >= {("expire", 5), ("end", 10)}
    assert len(run(s, Courier(), Courier()).entries) == n  # level-triggered, under derived ids


def test_door_rule2_a_refusal_at_one_door_of_a_pool_does_not_end_the_task():
    p, q, a = Client("p", "pool/1"), Client("q", "pool/1"), Client("a")
    s = run(world(agent=Role("agent", lease=None), pool=Role("pool", hi=2)), a.register(), p.register(), q.register(),
            a("send", to="pool/1", body="x"), Courier())
    assert s.x["outstanding"] == {2: 1, 3: 1}  # handed at every attending door: the plane chooses none
    s = run(s, DoorReply("p", "pool/1", "refused"))
    assert s.x["tasks"][1].ending is None
    s = run(s, DoorReply("q", "pool/1", "taken"))
    assert s.x["tasks"][1].custodian == ("q", "pool/1")  # the first take lands
    s = run(s, q("attend", task=1))
    assert [k for (k, _, _) in s.x["heads"]["pool/1"]] == ["task", "ended"]  # rule 5


def test_door_rule7_a_wake_is_owed_while_anything_waits_and_arrivals_fold():
    s, a, b, c, root = space()
    s, bad = checked(s, [a("send", to="agent/b", body="1"), Courier(), Tick(5), c("send", to="agent/b", body="2"), Courier()])
    assert bad is None and s.x["wakes"]["agent/b"] == [0]  # within the fold of 15: one wake
    s, bad = checked(s, [Tick(15), Courier()])
    assert bad is None and s.x["wakes"]["agent/b"] == [0, 15]


def test_a_restore_returns_what_was_in_hand_and_loses_what_came_after_the_backup():
    s, a, b, c, root = space()
    s = run(s, a("send", to="agent/b", body="kept"), Courier(), DoorReply("b", "agent/b", "taken"), Backup(),
            a("send", id="lost-1", to="agent/b", body="lost"))
    s, bad = checked(s, [Restore()])
    t = s.x["tasks"][1]
    assert bad is None and len(s.x["tasks"]) == 1 and t.custodian is None and t.ending is None
    assert ("b", ("brief", "restored", (1, 9))) in s.notices  # the last bookmark that survived
    s = run(s, a("send", id="lost-1", to="agent/b", body="lost"))
    assert s.reply["code"] == "not_attending"  # every hold of the earlier generation has ended
    s = run(s, a.register(incarnation=1), a("send", id="lost-1", to="agent/b", body="lost"))
    assert s.reply["outcome"] == "admitted" and len(s.x["tasks"]) == 2  # made again under its id


def test_revoking_a_principal_ends_its_holds_and_gated_acts_and_voids_its_records():
    s, a, b, c, root = space()
    own = lambda **args: root("rule", capacity="owner/space", **args)  # noqa: E731
    s = run(s, own(what="kind", name="done"), b("take", seat="desk/1"), a("send", to="agent/b", body="x"), Courier(),
            DoorReply("b", "agent/b", "taken"), b("send", to="agent/c", body="later", not_before=50),
            b("witness", capacity="desk/1", kind="done", about=("task", 9)))
    s, bad = checked(s, [root("revoke", capacity="owner/space", principal="b", since=1, ground="compromised")])
    assert bad is None and s.holds[2].ended == "revoked" and s.x["tasks"][1].custodian is None
    assert [g["status"] for g in s.x["gated"].values()] == ["revoked"] and s.x["records"][0]["void"]
    assert s.holds[6].ended is None and s.holds[6].holder == "agent/b"  # A34: the binding stays at the seat
    s = run(s, b.register(incarnation=1), b("witness", capacity="desk/1", kind="done", about=("task", 9), belief=0))
    assert s.reply["outcome"] == "admitted"  # A34: nothing keeps it out: it registers again and has the seat's binding


def test_projection_grades_and_a_claim_confers_nothing():
    s, a, b, c, root = space()
    s = run(s, a("send", to="agent/b", body="secret"), a("ask", to=("agent/b", "agent/c"), line="all", body="?"),
            b("answer", ask=1, kind="yes"))
    assert ("task", 1) not in read(s, "c") and ("msg", 1) not in read(s, "c")
    assert read(s, "b")[("task", 1)] == "envelope" and read(s, "b")[("msg", 1)] == "content"
    assert read(s, "c")[("msg", 3)] == "existence" and read(s, "b")[("msg", 3)] == "content"  # sealed until the close
    before = read(s, "c")
    s, bad = checked(s, [c("take", seat="file/x")])
    assert bad is None and set(read(s, "c")) - set(before) == {("hold", 6)}  # only through `listed`


@pytest.mark.parametrize("bug,name,events", [
    ("leak", "P9", lambda a, b, c: [a("send", to="agent/b", body="secret")]),
    ("claim_reads", "P15", lambda a, b, c: [a("send", to="agent/b", body="secret"), c("take", seat="file/x")]),
    ("no_wake", "L4", lambda a, b, c: [a("send", to="agent/b", body="x"), Courier()]),
])
def test_a_planted_mistake_is_caught(bug, name, events):
    s, a, b, c, root = space(bugs={bug})
    _, bad = checked(s, events(a, b, c))
    assert bad is not None and any(m.startswith(name + ":") for m in bad[2]), bad
    s, a, b, c, root = space()
    assert checked(s, events(a, b, c))[1] is None


def test_walks_over_the_whole_alphabet_with_every_property():
    for seed in range(100, 180):
        end, bad = walk(start(fixes=FIXES)[0], stage3(), seed, 70)
        assert bad is None, (seed, bad[1], bad[0][-2:])
        assert liveness(end) == [], (seed, liveness(end))

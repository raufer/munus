# SPDX-License-Identifier: Apache-2.0
"""Stage 1, §1 and §8.1 step 2: entries, ids, refusals, signals, time."""
from kernel import Backup, Client, Courier, Heartbeat, Restore, State, Tick, run, step, world
from kernel.explore import checked


def test_an_entry_carries_its_fields_and_is_chained():
    a, b = Client("a"), Client("b")
    s = run(world(), a.register(), b.register())
    first, second = s.entries
    assert (first.gen, first.rev, second.rev) == (1, 1, 2)
    assert first.outcome == "admitted" and first.previous == "genesis"
    assert second.previous != first.previous and first.effects == ((("hold", 1), 1),)
    assert first.author[:3] == ("a", "agent/a", None)


def test_a_refused_act_makes_no_entry_and_is_counted():
    a = Client("a")
    s = run(world(), a.register(), a("take", seat="fiel/src"))
    assert s.reply["outcome"] == "refused" and s.reply["by"] == "plane"
    assert len(s.entries) == 1 and s.rev == 1
    assert s.refusals == {("§6.6", "a"): 1}
    assert "file" in s.reply["nearest"]  # a miss carries valid values


def test_empty_charter_first_register_declares_the_agent_in_one_step():
    a = Client("a", "bot/a")
    s = run(State(), a.register())
    assert s.reply["outcome"] == "admitted" and len(s.entries) == 1
    assert s.roles["bot"].eligible == frozenset({"a"}) and s.roles["bot"].hi == 1
    s = run(s, Client("b", "bot/a").register())
    assert s.reply["code"] == "not_eligible"  # eligible: the principal that declared it


def test_a_retry_returns_what_was_recorded_and_another_digest_is_refused():
    a = Client("a")
    s = run(world(), a.register())
    recorded = s.reply["entry"]
    s = run(s, a.last)
    assert s.reply == {"outcome": "admitted", "entry": recorded, "retry": True}
    assert len(s.entries) == 1
    s = run(s, a("take", id="a-1", seat="agent/a", incarnation=3))
    assert s.reply["code"] == "id_reused" and s.reply["entry"] == recorded


def test_a_release_whose_reply_was_lost_is_still_answered():
    a = Client("a")
    s = run(world(), a.register(), a("release", seat="agent/a"))
    assert s.holds[1].ended == "released"
    s = run(s, a.last)  # the retry: its author no longer attends the seat
    assert s.reply["outcome"] == "admitted" and s.reply["retry"] and len(s.entries) == 2
    s = run(s, a("release", seat="agent/a"))  # a new id is a new act, and is refused
    assert s.reply["code"] == "not_attending"


def test_the_id_is_scoped_to_the_principal_and_the_seat():
    a, b = Client("a"), Client("b")
    s = run(world(), a.register(id="same"), b.register(id="same"))
    assert s.reply["outcome"] == "admitted" and len(s.entries) == 2


def test_time_never_runs_back_and_a_signal_takes_no_revision():
    a = Client("a")
    s = run(world(), a.register(), Tick(5), Tick(3))
    assert s.time == 5
    s2 = run(s, Heartbeat("a", "agent/a"))
    assert s2.rev == s.rev and len(s2.entries) == len(s.entries)
    assert s2.signals[("heartbeat", "a", "agent/a")] == 5 and s2.holds[1].gen == s.holds[1].gen


def test_step_is_pure():
    a = Client("a")
    s = run(world(), a.register())
    before = repr(s)
    step(s, a("release", seat="agent/a"))
    step(s, Tick(50))
    step(s, Courier())
    assert repr(s) == before


def test_restore_advances_the_generation_and_never_the_clock_back():
    a, b = Client("a"), Client("b")
    s = run(world(), a.register(), Backup(), Tick(4), b.register())
    old = (s.gen, s.rev)
    s, bad = checked(s, [Restore()])
    assert bad is None
    assert s.gen == 2 and (s.gen, s.rev) > old and s.time == 4
    assert s.holds[1].ended == "restored" and 2 not in s.holds  # b's take was lost
    assert s.entries[-1].act == "end" and s.entries[-1].gen == 2
    s = run(s, Restore())  # a second restore cannot bring the old generation back
    assert s.gen == 3


def test_E7_a_restore_loses_an_entry_and_its_retry_is_admitted_again():
    """§9 clause 4 lets an author make its lost acts again under their ids, and P7 says a
    retry of an act that landed returns what was recorded. P7 holds only within a generation."""
    a, b = Client("a"), Client("b")
    s = run(world(), Backup(), a.register(), b.register())
    landed = s.entries[0]
    s = run(s, Restore(), a.last)
    assert s.reply["outcome"] == "admitted" and not s.reply.get("retry")
    assert s.reply["entry"] != landed and s.reply["entry"].gen == 2

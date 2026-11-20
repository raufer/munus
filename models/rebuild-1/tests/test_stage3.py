# SPDX-License-Identifier: Apache-2.0
"""Stage 3: waiting, witnessing, reading (§5, §6, §8.3)."""
from kernel import Cfg, act, step
from kernel import scenarios as S
from kernel.admit import OWNER
from kernel.ledger import digest_of
from kernel.props import check
from kernel.reading import grade, visible
from kernel.worlds import OWN, hold_of, run, take, world

K1, K2 = S.K1, S.K2


def walk(s, *evs):
    for ev in evs:
        t = step(s, ev)
        assert check(s, ev, t) == [], (ev, check(s, ev, t))
        s = t
    return s


def bad(s, *evs):
    for ev in evs:
        t = step(s, ev)
        found = [n for n, _ in check(s, ev, t)]
        if found:
            return found
        s = t
    return []


def test_a_plan_waits_for_its_authors_apply_of_the_same_digest_and_passes_in_one_step():
    s = S.two_desks(Cfg())
    plan = act("p1", "send", "pl", as_seat=K1, to=K2, wait=("plan",))
    s = walk(s, ("act", plan))
    assert s.last[0] == "gated" and not s.tasks
    wrong = step(s, ("act", act("p1", "apply", "ap0", as_seat=K1, digest="other")))
    assert wrong.last[:2] == ("refused", "no-plan")
    s = walk(s, ("act", act("p1", "apply", "ap", as_seat=K1, digest=digest_of(plan))))
    assert [e.act for e in s.entries[-2:]] == ["apply", "pass"] and len(s.tasks) == 1


def test_not_before_waits_for_its_time_and_a_gated_act_never_passes_after_it_expires():
    s = S.two_desks(Cfg(), desk={**S.DESK, "lease": None})
    s = walk(s, ("act", act("p1", "send", "nb", as_seat=K1, to=K2, wait=("not_before", 3), expires=5)))
    assert not s.tasks and step(s, ("tick", 2)).tasks == {}
    ok = walk(s, ("tick", 3), ("courier",))
    assert len(ok.tasks) == 1
    late = walk(s, ("outage", 6), ("courier",))
    assert not late.tasks and late.entries[-1].act == "void" and late.served[K1][-1][0] == "gated-ended"


def test_on_full_gate_is_a_queue():
    s = walk(world(edit={"on_full": "gate", "lease": None}), take("p1", "edit", "/a"),
             take("p2", "edit", "/a/b"))
    assert s.last[0] == "gated" and hold_of(s, "p2", "edit", "/a/b") is None
    s = walk(s, S.release("p1", "edit", "/a"), ("courier",))
    assert hold_of(s, "p2", "edit", "/a/b") is not None and s.entries[-1].act == "pass"


def test_where_a_rule_requires_a_witness_a_completion_is_unverified_until_the_record_exists():
    from kernel.tasks import unverified
    s = S.two_desks(Cfg(witness_rule=True))
    s = walk(s, take("p3", "team"), S.send("p1", K1, K2, "s1", by=30), ("courier",),
             ("door", "p2", K2, "taken"), ("show", "p2"), ("endturn", "p2"))
    tid = max(s.tasks)
    assert s.tasks[tid].ending is None and unverified(s, s.tasks[tid])
    assert step(s, ("act", act("p2", "witness", "w0", as_seat=K2, about=("task", tid)))).last[:2] == ("refused", "distinct")
    s = walk(s, ("act", act("p3", "witness", "w", as_seat="team/-", about=("task", tid))))
    assert s.tasks[tid].ending[0] == "completed"


def test_revoke_may_name_a_gated_act_or_a_principal_and_a_revision():
    s = world(Cfg(gate_sends_by="edit//a"), desk=S.DESK)
    s = walk(s, take("p2", "desk", "K2"), take("p1", "edit", "/a"), S.send("p1", "edit//a", K2, "g"))
    rev = s.last[1][1]
    one = walk(s, ("act", act(OWN, "revoke", "rg", as_seat=OWNER, gated=rev, ground="no")))
    assert one.gated[rev][3] == "ended"
    all_ = walk(s, ("act", act(OWN, "revoke", "rp", as_seat=OWNER, principal="p1", ground="gone")))
    assert all_.gated[rev][3] == "ended" and hold_of(all_, "p1", "edit", "/a") is None


def test_a_read_is_a_projection_and_a_sealed_answer_stands_at_existence():
    s = S.two_desks(Cfg())
    s = walk(s, ("act", act("p1", "post", "po", as_seat=K1)), ("read", "p2", K2))
    fid = max(s.facts)
    assert ("fact", fid) not in s.g_reads[1] and ("fact", fid) in visible(s, K1)
    s = walk(s, ("act", act("p1", "grant", "g", as_seat=K1, on=fid, to=K2)), ("read", "p2", K2))
    assert ("fact", fid) in s.g_reads[1]
    ask = (("expected", frozenset({"p1", "p2"})), ("line", ("answers", "all")), ("reveal", "sealed"))
    t = walk(world(), take("p1", "team"), take("p2", "team"),
             ("act", act(OWN, "send", "q", as_seat=OWNER, to="team/-", ask=ask)))
    tid = max(t.tasks)
    t = walk(t, ("act", act("p1", "answer", "a1", as_seat="team/-", task=tid)))
    assert t.last[0] == "ok" and t.tasks[tid].ending is None
    answer = max(t.facts)
    assert grade(t, ("fact", answer), OWNER) == "existence"
    assert grade(t, ("fact", answer), "team/-") == "content"


def test_teeth_p5_a_pass_made_twice_and_a_pass_made_late():
    c = Cfg(mutate=frozenset({"pass_twice", "react_twice"}))
    s = S.two_desks(c, desk={**S.DESK, "lease": None})
    s = run(s, ("act", act("p1", "send", "nb", as_seat=K1, to=K2, wait=("not_before", 0))))
    rev = s.last[1][1]
    assert "P5" in bad(s, ("react", ("pass", rev)), ("react", ("pass", rev)))
    c = Cfg(mutate=frozenset({"pass_late"}))
    s = S.two_desks(c, desk={**S.DESK, "lease": None})
    s = run(s, ("act", act("p1", "send", "nb", as_seat=K1, to=K2, wait=("not_before", 0), expires=2)))
    assert bad(s, ("tick", 5), ("courier",)) == ["P5"]

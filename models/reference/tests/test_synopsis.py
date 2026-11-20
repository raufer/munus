# SPDX-License-Identifier: Apache-2.0
"""The synopsis (§1.2): a part of the content with a fixed shape, which admission checks and nothing reads."""
import pytest

from kernel import holds as H, names as N, surface as S
from kernel.props import check
from kernel.world import Refused, World

K1, K2 = ("agent", "k1"), ("agent", "k2")
FULL = dict(question="Which retry policy do we use?", summary="Retries tripped the rate limit.",
            guidance="Back off with jitter, five attempts at most.", entities=["supplier-api", "rate-limit"])


def two():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "p1", "agent", "k1")
    w, _ = H.take(w, "p2", "agent", "k2")
    return w


def refused(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value


# ---- a kind declares whether a synopsis is required, in full or as its first line (§1.2; §8.1, step 5) ----
def test_a_kind_that_requires_a_synopsis_refuses_a_send_without_one_and_shows_the_form():
    w = N.declare_kind(two(), "owner", "decision", fields={"topic"}, synopsis="full")
    r = refused(N.send_kind, w, "p1", K1, K2, "decision", {"topic": "retries"}, "the body")
    assert r.code == "synopsis_required" and r.details["form"] == ["question", "summary", "guidance", "entities"]


def test_admission_checks_the_shape_and_never_the_meaning():
    w = N.declare_kind(two(), "owner", "decision", fields={"topic"}, synopsis="full")
    bad = dict(FULL, entities="supplier-api")                                   # a list, written as a string
    assert refused(N.send_kind, w, "p1", K1, K2, "decision", {"topic": "x"}, "b", synopsis=bad).code == "synopsis_malformed"
    nonsense = dict(question="?", summary="the moon is cheese", guidance="none", entities=[])
    w1, t1 = N.send_kind(w, "p1", K1, K2, "decision", {"topic": "x"}, "b", synopsis=FULL)
    w2, t2 = N.send_kind(w, "p1", K1, K2, "decision", {"topic": "x"}, "b", synopsis=nonsense)
    assert w1.tasks[t1]["open"] and w2.tasks[t2]["open"] and check(w1) == [] and check(w2) == []


def test_a_send_may_carry_the_first_line_alone_and_a_plain_send_needs_none():
    w = N.declare_kind(two(), "owner", "note", fields={"topic"}, synopsis="first_line")
    w, t = N.send_kind(w, "p1", K1, K2, "note", {"topic": "x"}, "b", synopsis=dict(question="Is the mirror read?"))
    assert w.tasks[t]["open"]
    w = N.declare_kind(w, "owner", "plain", fields={"topic"})
    w, t = N.send_kind(w, "p1", K1, K2, "plain", {"topic": "x"}, "another body")
    assert w.tasks[t]["open"]


def test_no_rule_reads_a_synopsis_and_the_task_holds_none():
    w = N.declare_kind(two(), "owner", "decision", fields={"topic"}, synopsis="full")
    assert refused(N.reads, w, "owner", "a gate", "decision", "synopsis", effect="gate", binds="witness").code == "synopsis_unread"
    w, t = N.send_kind(w, "p1", K1, K2, "decision", {"topic": "x"}, "b", synopsis=FULL)
    assert "synopsis" not in w.tasks[t]["fields"] and "synopsis" not in w.tasks[t]       # it is content, with the message
    assert w.messages[w.tasks[t]["message"]]["synopsis"] == FULL

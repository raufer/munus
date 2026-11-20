# SPDX-License-Identifier: Apache-2.0
"""Acting in a person's name under a grant, and who may approve what a delegate does (§6.3)."""
import pytest

from kernel import grants as G, holds as H
from kernel.props import check
from kernel.world import Refused, World

ASSISTANT, RUN = ("agent", "assistant"), ("agent", "run")


def space():
    w = World()
    H.declare(w, "agent", "owner", scope="key", eligible="any")
    for p, k in (("assistant", "assistant"), ("runtime", "run"), ("ana", "ana"), ("bo", "bo")):
        w, _ = H.take(w, p, "agent", k)
    return G.grant(w, "ana", "assistant", acts={"send"})


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


# ---- an act under a grant to act in the grantor's name records both parties (§6.3) ----
def test_an_act_under_a_grant_records_its_grantor_and_a_revoked_grant_refuses_the_next():
    w, g = space()
    w, t = G.send_for(w, "assistant", ASSISTANT, RUN, "for Ana", g)
    e = [e for e in w.entries if e["act"][0] == "send"][-1]
    assert e["effects"]["for"] == "ana" and e["author"] == ASSISTANT
    w = G.revoke(w, "ana", g)
    assert code(G.send_for, w, "assistant", ASSISTANT, RUN, "again", g) == "grant_ended"


def test_under_a_gate_that_asks_a_distinct_witness_the_grantor_is_no_witness_of_her_delegate():
    w, g = space()
    w, gid = G.send_for(w, "assistant", ASSISTANT, RUN, "to many, for Ana", g, gate="approval")
    assert code(G.approve, w, "ana", gid, witness="distinct") == "not_distinct"
    assert code(G.approve, w, "assistant", gid, witness="distinct") == "not_distinct"
    w = G.approve(w, "bo", gid, witness="distinct")
    assert w.gated[gid]["state"] == "passed" and check(w) == []


def test_a_gate_that_asks_for_the_grantor_takes_her_yes_and_nobody_elses():
    w, g = space()
    w, gid = G.send_for(w, "assistant", ASSISTANT, RUN, "to many, for Ana", g, gate="approval")
    assert code(G.approve, w, "bo", gid, witness="grantor") == "not_the_grantor"
    w = G.approve(w, "ana", gid, witness="grantor")
    assert w.gated[gid]["state"] == "passed"

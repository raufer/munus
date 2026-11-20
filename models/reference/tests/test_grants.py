# SPDX-License-Identifier: Apache-2.0
"""Acting in a person's name under a grant, and who may approve what a delegate does (§6.3)."""
import pytest

from kernel import grants as G, holds as H, surface as S
from kernel.entry import stated
from kernel.props import check
from kernel.world import Refused, World
from seats import seat_of

ASSISTANT, RUN = ("agent", "assistant"), ("agent", "run")
ELI, RUN = ("agent", "eli"), ("agent", "run")


def space():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p, k in (("eli", "eli"), ("runtime", "run"), ("ana", "ana"), ("bo", "bo")):
        w, _ = H.take(w, p, "agent", k)
    return S.grant(w, "ana", "eli", {"send"}, as_seat=seat_of(w, "ana"))


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


# ---- an act under a grant to act in the grantor's name records both parties (§6.3) ----
def test_an_act_under_a_grant_records_its_grantor_and_a_revoked_grant_refuses_the_next():
    w, g = space()
    w, t = S.send(w, "eli", ELI, RUN, "for Ana", grant=g)
    e = [e for e in w.entries if e["act"] == "send"][-1]
    assert stated(e)["for"] == "ana" and e["author"]["seat"] == ELI
    w = S.revoke(w, "ana", g, as_seat=("agent", "ana"))
    assert code(S.send, w, "eli", ELI, RUN, "again", grant=g) == "grant_ended"


def test_under_a_gate_that_asks_a_distinct_witness_the_grantor_is_no_witness_of_her_delegate():
    w, g = space()
    w, gid = S.send(w, "eli", ELI, RUN, "to many, for Ana", grant=g, gate=("approval", {"ana", "eli", "bo"}))
    assert code(S.witness, w, "ana", ("agent", "ana"), gid) == "not_distinct"
    assert code(S.witness, w, "eli", ELI, gid) == "not_distinct"
    w = S.witness(w, "bo", ("agent", "bo"), gid)
    assert w.gated[gid]["state"] == "passed" and check(w) == []


def test_a_gate_that_asks_for_the_grantor_takes_her_yes_and_nobody_elses():
    w, g = space()
    w, gid = S.send(w, "eli", ELI, RUN, "to many, for Ana", grant=g, gate="approval")
    assert code(G.approve, w, "bo", gid, witness="grantor") == "not_the_grantor"
    w = G.approve(w, "ana", gid, witness="grantor")
    assert w.gated[gid]["state"] == "passed"

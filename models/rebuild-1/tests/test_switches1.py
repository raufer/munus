# SPDX-License-Identifier: Apache-2.0
"""The switches that stage 1 can show: C1 (claims), C3, C4 (a hold), C7."""
from kernel import scenarios as S
from kernel.explore import fmt

from helpers import caught, holds


def test_c1_claims():
    holds(S.c1_claims(True))
    msg, trace = caught(S.c1_claims(False), "P1")
    assert [fmt(e).split(":")[0] for e in trace] == ["judge", "judge", "commit", "commit"]


def test_c3_token():
    holds(S.c3(True))
    msg, trace = caught(S.c3(False), "P10")
    assert fmt(trace[-1]) == "token p1 edit /a" and fmt(trace[-2]) == "token p2 edit /a/b"


def test_c4_hold():
    holds(S.c4_hold(True, "P10"))
    holds(S.c4_hold(True, "P8"))
    msg, trace = caught(S.c4_hold(False, "P8"), "P8")
    assert fmt(trace[-1]) == "restore"
    msg, trace = caught(S.c4_hold(False, "P10"), "P10")
    assert "restore" in [fmt(e) for e in trace]


def test_c7_stranger():
    holds(S.c7(True))
    msg, trace = caught(S.c7(False), "P14")
    assert [fmt(e).split(":")[0] for e in trace] == ["tick 5", "p3"]

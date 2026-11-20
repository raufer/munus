# SPDX-License-Identifier: Apache-2.0
"""The switches that stage 3 can show: C2, C8, C9."""
from kernel import scenarios as S
from kernel.explore import fmt

from helpers import caught, holds


def test_c2_the_capacity_is_read_again_at_the_pass():
    holds(S.c2(True))
    msg, trace = caught(S.c2(False), "P3")
    assert "no longer held edit//a" in msg
    assert [fmt(e).split(":")[0] for e in trace][-1].startswith("react ('pass'")


def test_c8_distinct_from_compares_principals_over_all_custody():
    holds(S.c8(True))
    msg, trace = caught(S.c8(False), "P13")
    assert len(trace) == 4


def test_c9_each_search_hit_is_read_again():
    holds(S.c9(True))
    msg, trace = caught(S.c9(False), "P9")
    assert fmt(trace[-1]) == "search p2 desk/K2"

# SPDX-License-Identifier: Apache-2.0
"""Faults: crashes between steps, lost replies, repeated hands, a late courier."""
from kernel import scenarios as S
from kernel.alphabet import FIXED
from kernel.state import Cfg

from helpers import caught, holds


def test_one_tell_survives_every_fault_that_touches_it():
    rep = holds(S.faults(Cfg(**FIXED)))
    assert rep.states > 200
    rep = holds(S.faults(Cfg(**FIXED), safe=True))       # the hand may be repeated
    assert rep.states > 1000


def test_the_same_search_under_the_literal_specification():
    """With no fix on, the faults of one tell still break nothing: E1 to E7 need a
    release, a chain, an assignment, a restore, a witness or an outage to show."""
    holds(S.faults(Cfg()))


def test_c6_off_is_caught_among_the_faults_too():
    caught(S.faults(Cfg(C6=False, **FIXED)), "L")
    caught(S.c6(False, crash_anywhere=True), "L")

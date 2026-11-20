# SPDX-License-Identifier: Apache-2.0
"""Stage 4 and H3: places and a closing line (§4.2, §4.6)."""
import pytest

from kernel import Cfg, act, step
from kernel import h3
from kernel.admit import OWNER
from kernel.explore import explore
from kernel.props import check
from kernel.worlds import OWN

from helpers import SEEN, holds

GRID = {}


@pytest.mark.parametrize("setting", list(h3.SETTINGS))
@pytest.mark.parametrize("disturbance", h3.DISTURBANCES)
def test_h3_grid(setting, disturbance):
    rep = holds(h3.scenario(setting, disturbance))
    GRID[(setting, disturbance)] = rep


def run_checked(s, *evs):
    for ev in evs:
        t = step(s, ev)
        assert check(s, ev, t) == [], (ev, check(s, ev, t))
        s = t
    return s


def test_an_ask_closes_once_on_its_line_and_a_later_answer_is_recorded_as_late():
    s, tid, who = h3.panel(Cfg(), 3, {"line": ("answers", 2)})
    s = run_checked(s, h3.answer("p1", tid), h3.answer("p2", tid))
    assert s.tasks[tid].ending[:2] == ("completed", ("count", 2)) and s.entries[-1].act == "close"
    before = s.tasks[tid]
    s = run_checked(s, h3.answer("p3", tid))
    assert s.last[2][0] == "late" and s.tasks[tid] == before          # counts for nothing


def test_a_later_answer_replaces_the_earlier_one_and_the_count_is_of_principals():
    s, tid, who = h3.panel(Cfg(), 3, {"line": ("answers", 2)})
    s = run_checked(s, h3.answer("p1", tid, "no"), h3.answer("p1", tid, "yes", 1))
    assert [(p, k) for p, k, _ in s.tasks[tid].answers] == [("p1", "yes")] and s.tasks[tid].ending is None
    s = run_checked(s, h3.answer("p1", tid, "yes", 2), h3.answer("p2", tid))
    assert s.tasks[tid].ending[1] == ("count", 2)


def test_the_default_on_silence_is_applied_at_the_deadline():
    s, tid, who = h3.panel(Cfg(), 3, {"line": ("answers", "all")})
    s = run_checked(s, h3.answer("p1", tid), ("tick", 11), ("courier",))
    assert s.tasks[tid].ending[:2] == ("expired", ("default", "stop"))


def test_the_asker_may_add_to_the_expected_set_until_the_close():
    s, tid, who = h3.panel(Cfg(), 3, {"line": ("answers", "all")})
    s = run_checked(s, ("act", act(OWN, "amend", "am", as_seat=OWNER, task=tid, add=("own",))))
    assert len(s.tasks[tid].expected) == 4
    s = run_checked(s, *[h3.answer(p, tid) for p in who])
    assert s.tasks[tid].ending is None                                  # all now means four


def test_two_places_close_on_the_first_completion_under_the_literal_line():
    """A-line. "Every place taken has ended" is met when one of two places was taken
    and ended. The other reading waits for both."""
    for reading, closed in (("taken", True), ("places", False)):
        s, tid, who = h3.panel(Cfg(line_all=reading), 3, {"takers": 2})
        s = run_checked(s, h3.answer("p1", tid))
        assert (s.tasks[tid].ending is not None) is closed


def test_teeth_p6_a_late_answer_that_counts_and_a_principal_counted_twice():
    s, tid, who = h3.panel(Cfg(mutate=frozenset({"count_late"})), 3, {"line": ("answers", "one")})
    s = step(s, h3.answer("p1", tid))
    t = step(s, h3.answer("p2", tid))
    assert "P6" in [n for n, _ in check(s, ("x",), t)]
    s, tid, who = h3.panel(Cfg(mutate=frozenset({"count_twice"})), 3, {"line": ("answers", "all")})
    s = step(s, h3.answer("p1", tid))
    t = step(s, h3.answer("p1", tid, "yes", 1))
    assert "P6" in [n for n, _ in check(s, ("x",), t)]

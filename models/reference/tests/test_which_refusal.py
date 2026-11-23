# SPDX-License-Identifier: Apache-2.0
"""Which refusal an act gets when it breaks several checks (§8.1): the id first; then the seat acted as; the lookups;
the act's own shape; its parent and turn (§10), the guard on hops last among them; the guards on messages, repeats,
the rate, the burst and the limit for a pair, in that order; the caps; and the budget (§1.5). An answer naming a set,
made as a seat its author does not attend when the act is made or as none, checks what the set is, and its member seat
with attendance, before the seat acted as; one whose author's registration ends on its way is refused the same way,
with what fell due recorded. Admission stops at the first that refuses. Each test breaks two neighbouring checks and is
refused by the first."""
import pytest

from kernel import surface as S
from seats import set_lines, hold_seat, seat_of
from kernel import door as D, holds as H, meters as M, tasks as T
from kernel.world import Refused, World

ANA, BO, CY = ("agent", "ana"), ("agent", "bo"), ("agent", "cy")
SEAT = ("review", "space")


def space(**lines):
    """ana, bo and cy attend their agents' seats; bo's and cy's seats each hold the review seat."""
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=2, eligible="any")
    regs = {}
    for p in ("ana", "bo", "cy"):
        w, regs[p] = H.take(w, p, "agent", p)
    for p in ("bo", "cy"):
        w, _ = H.take(w, p, "review", "space", as_seat=("agent", p))
    w = set_lines(w, lines)
    return w, regs


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


def under_a_turn(w, budget=None):
    """ana gives bo a task (with a budget, if any), which bo takes and pulls in turn `u`."""
    if budget:
        w, t = M.send_under(w, "ana", ANA, BO, "work", budget)
    else:
        w, t = T.send(w, "ana", ANA, BO, "work")
    return D.pull(T.take_task(w, "bo", t, via="agent"), "bo", BO, "u", fetch=[t]), t


def test_the_id_comes_before_the_seat_acted_as():
    w, regs = space()
    w, t = T.send(w, "ana", ANA, BO, "hello", id="i1")
    w = (lambda _w: S.release(_w, "ana", regs["ana"], as_seat=hold_seat(_w, regs["ana"])))(w)                           # ana no longer attends its seat
    w2, again = T.send(w, "ana", ANA, BO, "hello", id="i1")         # a retry: what was recorded, before anything else
    assert again == t
    assert code(T.send, w, "ana", ANA, BO, "reworded", id="i1") == "id_conflict"


def test_the_seat_acted_as_comes_before_a_lookup_that_missed():
    w, _ = space()
    assert code(T.send, w, "ana", BO, ("agnet", "cy"), "x") == "not_holder"


def test_a_lookup_that_missed_comes_before_the_acts_shape():
    w, _ = space()
    assert code(T.send, w, "ana", ANA, ("agnet", "cy"), "x", copies=2, line={"n": 3}) == "undeclared"


def test_the_acts_shape_comes_before_its_turn():
    w, _ = space()
    assert code(T.send, w, "ana", ANA, SEAT, "x", copies=2, line={"n": 3}, turn="none-such") == "line_past_copies"


def test_the_turn_comes_before_the_guards_on_messages():
    w, _ = space(burst=(1, 60))
    w, _ = T.send(w, "ana", ANA, BO, "one")
    assert code(T.send, w, "ana", ANA, CY, "two", turn="none-such") == "no_such_turn"


def test_hops_come_before_repeats():
    w, _ = space(hops=1)
    w, t = under_a_turn(w)
    w2 = w
    assert code(T.send, w2, "bo", BO, CY, "onward", turn="u") == "hops"


def test_repeats_come_before_the_rate():
    w, _ = space(rate=(1, 3600))
    w, _ = T.send(w, "ana", ANA, BO, "the same")
    assert code(T.send, w, "ana", ANA, BO, "the same") == "repeat"


def test_the_rate_comes_before_the_burst():
    w, _ = space(rate=(1, 3600), burst=(1, 60))
    w, _ = T.send(w, "ana", ANA, BO, "one")
    assert code(T.send, w, "ana", ANA, CY, "two") == "rate"


def test_the_burst_comes_before_the_limit_for_a_pair():
    w, _ = space(burst=(1, 60), pair=(1, 86400))
    w, _ = T.send(w, "ana", ANA, BO, "one")
    assert code(T.send, w, "ana", ANA, BO, "two") == "burst"


def test_the_limit_for_a_pair_comes_before_the_caps():
    w, _ = space(pair=(1, 86400), unattended_cap=1, gated_cap=0)
    w, _ = T.send(w, "ana", ANA, BO, "one")
    assert code(T.send, w, "ana", ANA, BO, "two") == "pair"


def test_the_caps_come_before_the_budget():
    w, _ = space()
    w, t = under_a_turn(w, budget={"money": 5})
    w = S.rule(w, "owner", "limit", **{'unattended': 0, 'gated': 0})
    assert code(M.send_under, w, "bo", BO, CY, "too much", {"money": 9}, turn="u") == "cap"


def test_the_parent_held_check_comes_before_hops():
    w, _ = space(hops=1)
    w, t = under_a_turn(w, budget={"money": 5})
    w = T.release_task(w, "bo", t)
    assert code(M.send_under, w, "bo", BO, CY, "onward", {"money": 1}, turn="u") == "not_custodian"


def test_at_one_address_the_cap_of_unattended_tasks_comes_before_the_share():
    w, _ = space(unattended_cap=2, gated_cap=100, share=0.5)
    w, _ = T.send(w, "ana", ANA, BO, "ana's")
    w, _ = T.send(w, "cy", CY, BO, "cy's")
    w, t = T.send(w, "ana", ANA, BO, "past both")
    assert w.tasks[t]["gated"] == "cap"


def test_at_one_address_the_cap_of_gated_tasks_comes_before_the_share():
    w, _ = space(unattended_cap=0, gated_cap=2, share=0.5)
    w, _ = T.send(w, "cy", CY, BO, "cy's")
    w, _ = T.send(w, "ana", ANA, BO, "ana's")
    assert code(T.send, w, "ana", ANA, BO, "past both") == "cap"


def test_a_selections_repeated_seats_come_before_its_size():
    w, _ = space(selection_cap=1)
    assert code(T.send_each, w, "ana", ANA, [BO, BO], "twice") == "selection_repeats"


def test_copies_against_places_come_before_the_line():
    w, _ = space()
    assert code(T.send, w, "ana", ANA, SEAT, "x", copies=3, line={"n": 4}) == "more_copies_than_places"


def test_a_selections_repeated_seats_come_before_its_line():
    w, _ = space()
    assert code(T.send_each, w, "ana", ANA, [BO, BO], "twice", line={"n": 0}) == "selection_repeats"


def test_an_asks_line_comes_before_its_turn():
    w, _ = space()
    assert code(T.ask, w, "ana", ANA, BO, "q", expected=[BO, CY], line={"n": 3}, turn="none-such") == "line_past_copies"


def test_a_plans_turn_comes_before_repeats():
    w, _ = space()
    w, _ = T.plan_send(w, "ana", ANA, [BO, CY], "the notice")
    assert code(T.plan_send, w, "ana", ANA, [BO, CY], "the notice", turn="none-such") == "no_such_turn"


def test_a_plan_is_refused_by_hops_when_it_is_made():
    w, _ = space(hops=1)
    w, t = under_a_turn(w)
    assert code(T.plan_send, w, "bo", BO, [CY, ANA], "onward", turn="u") == "hops"


# ---- an answer naming a set, as a seat not attended or one that lapses on its way, is refused for the set (§8.1) ----
def test_an_answer_naming_a_set_as_a_seat_its_author_does_not_attend_or_as_none_is_refused_for_the_set():
    """An answer naming a set, made as a seat its author does not attend or as no seat, is refused for what the set
    is, or for the member seat it names.

    Scenario: ana, bo and cy attend their agents' seats, and bo's holds `review/space`, of two places. ana sends two
    copies to `review/space` under the line `one`, which opens a set of copies, and asks `agent/bo`, expecting
    `agent/bo` and `agent/cy`. cy answers the set of copies as `agent/bo`, a seat cy does not attend; answers the ask
    as `agent/zed`, a seat cy does not attend and no member of its expected set; and answers the ask stating no seat
    (§4.7, §8.1).

    Expected behavior:
    - the answer of the set of copies is refused `answer_a_copy`;
    - the answer of the ask as `agent/zed` is refused `not_asked`;
    - the answer of the ask that states no seat is refused `not_asked`.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=2, eligible="any")
    for p in ("ana", "bo", "cy"):
        w, _ = S.take(w, p, "agent", p)
    w, _ = S.take(w, "bo", "review", "space", as_seat=BO)
    w, copies = S.send(w, "ana", ANA, SEAT, "one of two", copies=2, line={"n": 1})
    w, asked = S.ask(w, "ana", ANA, BO, "which?", expected=[BO, CY], line={"n": "all"})
    assert code(S.answer, w, "cy", copies, as_seat=BO) == "answer_a_copy"
    assert code(S.answer, w, "cy", asked, as_seat=("agent", "zed")) == "not_asked"
    assert code(S.answer, w, "cy", asked) == "not_asked"


def test_an_answer_naming_a_set_as_a_seat_whose_registration_ends_on_its_way_is_refused_for_the_set():
    """An answer naming a set, made as a seat whose registration ends on the act's way, is refused for what the set
    is, or for the member seat it names, with that end recorded.

    Scenario: `runner` declared, whose seats are its keys, with a lease of 100 seconds that work or a heartbeat breaks;
    ana and bo attend their agents' seats, bo's holds `review/space`, of two places, and cy registers `runner/cy`. ana
    sends two copies to `review/space` under the line `one`, and asks `agent/bo`, expecting `agent/bo` alone. At 200
    seconds, with no courier since, cy answers the set of copies as `runner/cy`, and the ask as `runner/cy`, no member
    of its expected set (§4.7, §8.1).

    Expected behavior:
    - the answer of the set of copies is refused `answer_a_copy`;
    - the space that refusal leaves holds cy's registration ended `lapsed` at 100 seconds;
    - the answer of the ask is refused `not_asked`;
    - the space that refusal leaves holds the same end.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=2, eligible="any")
    w = S.rule(w, "owner", "role", "runner", scope="key", eligible="any", lease=100)
    for p in ("ana", "bo"):
        w, _ = S.take(w, p, "agent", p)
    w, _ = S.take(w, "bo", "review", "space", as_seat=BO)
    w, runner = S.take(w, "cy", "runner", "cy")
    w, copies = S.send(w, "ana", ANA, SEAT, "one of two", copies=2, line={"n": 1})
    w, asked = S.ask(w, "ana", ANA, BO, "which?", expected=[BO], line={"n": "all"})
    w = S.tick(w, 200)
    lapsed = dict(seat=("runner", "cy"), holder="cy", live=False, ended="lapsed", ended_at=100, generation=1, units=1)
    with pytest.raises(Refused) as of_copies:
        S.answer(w, "cy", copies, as_seat=("runner", "cy"))
    assert of_copies.value.code == "answer_a_copy"
    assert S.read(of_copies.value.world, {"hold": runner}) == lapsed
    with pytest.raises(Refused) as of_ask:
        S.answer(w, "cy", asked, as_seat=("runner", "cy"))
    assert of_ask.value.code == "not_asked"
    assert S.read(of_ask.value.world, {"hold": runner}) == lapsed

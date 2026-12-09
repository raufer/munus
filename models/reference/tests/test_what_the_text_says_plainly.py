# SPDX-License-Identifier: Apache-2.0
"""Where the text is plain, the model does what it says: each test failed on an earlier model, which did
otherwise. §1.1, §3.1, §4.3 to §4.5, §5, §6.3, §6.4, §6.7, §8.1, §8.4, §9."""
import pytest

from kernel import surface as S
from seats import attended, hold_seat, seat_of
from kernel import door as D, holds as H, judged as J, names as N, rules as R, tasks as T, wakes as W
from kernel.props import check
from kernel.world import Refused, World
from kernel.entry import brief, stated

ANA, BO, CY, DI = ("agent", "ana"), ("agent", "bo"), ("agent", "cy"), ("agent", "di")


def space(*names, **decl):
    """ana, bo, cy and di attend their agents' seats."""
    w = World()
    H.declare(w, "agent", "owner", scope="key", eligible="any", carries=("witness",), **decl)
    for p in names or ("ana", "bo", "cy", "di"):
        w, _ = H.take(w, p, "agent", p)
    return w


def pool():
    """r1 and r2 attend one agent's seat of two places; ana attends her own."""
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any", places=2)
    for p, k in (("ana", "ana"), ("r1", "pool"), ("r2", "pool")):
        w, _ = H.take(w, p, "agent", k)
    return w


def with_door(w, principal):
    b = [k for k, x in w.bindings.items() if x["principal"] == principal][0]
    return D.open_door(w, principal, b), b


def code(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value.code


# ---- §1.1: the ends admission recorded on its way to a refusal stay ----
def test_a_refused_act_keeps_the_ends_on_its_authors_own_facts_and_none_on_what_it_acts_on():
    """A refused act keeps what fell due on its author's own facts, and records nothing of what it acts on.

    Scenario: ana sends bo a task due at 10; at 20, with no courier since, bo takes it, and is refused, as it has
    closed (§1.1: a refused act makes no entry, and the ends admission recorded on its author's own facts stay; §8.1,
    "Whose before what": a task's end past its deadline is the plane's own step to record).

    Expected behavior:
    - the take is refused `closed`, and its refusal keeps nothing: the task's end is not recorded by it.
    """
    w = space()
    w, t = T.send(w, "ana", ANA, BO, "x", deadline=10)
    with pytest.raises(Refused) as r:
        T.take_task(H.tick(w, 20), "bo", t, via="agent")
    assert (r.value.code, r.value.world) == ("closed", None)


def kept(fn, *a, **kw):
    """The refusal of `fn`, and the ends it keeps: each as (act, the fact it ends, how, when it was due)."""
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    w = r.value.world
    return r.value.code, [] if w is None else [brief(e) + (e["due"],) for e in w.entries[len(a[0].entries):]]


def locked():
    """At 120, the hold of `lock/x` that `agent/cy` took at 0 has ended at its term of 100, and a delay of 50 keeps its
    place; `agent/di`'s, taken at 60, stands, so the place is full; cy attends `agent/cy` and `agent/cy-2`."""
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "lock", eligible="any", places=2, term=100, delay=50)
    for p, k in (("cy", "cy"), ("cy", "cy-2"), ("di", "di")):
        w, _ = S.take(w, p, "agent", k)
    w, b = S.take(w, "cy", "lock", "x", as_seat=CY)
    w, _ = S.take(S.tick(w, 60), "di", "lock", "x", as_seat=DI)
    return S.tick(w, 60), b


def test_a_refused_take_keeps_the_end_of_a_hold_held_as_the_seat_it_is_made_as_and_of_no_other_seat():
    """Of the holds of the place a refused take would take, it keeps the end of one held as exactly the seat it is made
    as; one held by another seat of the same principal is what it acts on, and its end is left to the plane.

    Scenario: `lock`, of two places, with a term of 100 and a delay of 50; cy takes `lock/x` as `agent/cy` at 0, and di
    as `agent/di` at 60. At 120, with no courier since, cy takes `lock/x` as `agent/cy-2`, and then as `agent/cy`
    (§3.2, §8.1, "Whose before what").

    Expected behavior:
    - each take is refused `full`, the ended hold's delay keeping its place beside di's;
    - made as `agent/cy-2`, the refusal keeps nothing, so the end is still due;
    - made as `agent/cy`, the refusal keeps that hold's end, `expired`, due at 100.
    """
    w, b = locked()
    assert kept(S.take, w, "cy", "lock", "x", as_seat=("agent", "cy-2")) == ("full", [])
    assert kept(S.take, w, "cy", "lock", "x", as_seat=CY) == ("full", [("end", b, "expired", 100)])


def test_a_refused_take_in_its_principals_own_name_keeps_the_end_of_the_principals_own_hold():
    """A take that names no seat is made as its principal, so of the holds of its place it keeps the end of one its
    principal holds in its own name.

    Scenario: `runner`, whose seats are its keys, of two places, with a term of 100, eligible to cy and di; cy takes
    `runner/q` in its own name at 0, and di at 50; the owner then makes `runner` eligible to di alone. At 120, with no
    courier since, cy takes `runner/q` in its own name again (§3.2, §8.1, "Whose before what").

    Expected behavior:
    - the take is refused `not_eligible`, and its refusal keeps the end of cy's hold, `expired`, due at 100.
    """
    w = World()
    w = S.rule(w, "owner", "role", "runner", scope="key", eligible={"cy", "di"}, places=2, term=100)
    w, b = S.take(w, "cy", "runner", "q")
    w, _ = S.take(S.tick(w, 50), "di", "runner", "q")
    w = S.rule(w, "owner", "role", "runner", eligible={"di"})
    assert kept(S.take, S.tick(w, 70), "cy", "runner", "q") == ("not_eligible", [("end", b, "expired", 100)])


def refused_at(w, principal, seat):
    """A take of `lock/x` refused: its code, and each end it keeps as (the fact it ends, when it was due, its
    revision). The kit makes the takes refused on one space one after the other, each on what the one before kept."""
    with pytest.raises(Refused) as r:
        S.take(w, principal, "lock", "x", as_seat=seat)
    kept_by = r.value.world
    return r.value.code, [] if kept_by is None else [(e["effects"][0]["id"], e["due"], e["revision"])
                                                     for e in kept_by.entries[len(w.entries):]]


def three_at_the_lock(first, second):
    """`lock`, of three places, with a term of 100 and a delay of 50: `first` takes `lock/x` at 0, `second` at 10 and
    `agent/di` at 60, each as the seat given; at 120 the first two have ended, their delays keeping their places, and
    the place is full. Returns the space, the head's revision and the two ended holds."""
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "lock", eligible="any", places=3, term=100, delay=50)
    for p, k in (("bo", "bo"), ("cy", "cy"), ("cy", "cy-2"), ("di", "di")):
        w, _ = S.take(w, p, "agent", k)
    w, one = S.take(w, first[0], "lock", "x", as_seat=first[1])
    w, two = S.take(S.tick(w, 10), second[0], "lock", "x", as_seat=second[1])
    w, _ = S.take(S.tick(w, 50), "di", "lock", "x", as_seat=DI)
    w = S.tick(w, 60)
    return w, w.rev, one, two


def test_a_refused_take_numbers_the_end_it_keeps_next_where_another_holders_end_fell_due_before_it():
    """A refused take keeps its own end at the next revision, though another holder's end at its place fell due
    first and is left to the plane; the refusal after it keeps its end at the revision after that.

    Scenario: `lock`, of three places, with a term of 100 and a delay of 50; bo takes `lock/x` as `agent/bo` at 0, cy
    as `agent/cy` at 10, and di as `agent/di` at 60. At 120, with no courier since, cy takes `lock/x` as `agent/cy`,
    and then bo as `agent/bo` (§1.1; §8.1, "Whose before what"; §9, clause 2).

    Expected behavior:
    - both takes are refused `full`;
    - cy's keeps the end of its own hold, due at 110, at the revision after the head;
    - bo's keeps the end of its own hold, due at 100, at the next revision: in the kit, after cy's end.
    """
    w, head, bo, cy = three_at_the_lock(("bo", BO), ("cy", CY))
    assert refused_at(w, "cy", CY) == ("full", [(cy, 110, head + 1)])
    assert refused_at(w, "bo", BO) == ("full", [(bo, 100, head + 1)])


def test_a_take_refused_as_a_second_seat_numbers_its_end_next_where_the_first_seats_end_fell_due_before_it():
    """A take refused as one seat of its principal keeps its own end at the next revision, though the end of a hold
    of another seat of the same principal fell due first and is another's; the refusal as that seat after it keeps
    that end at the revision after.

    Scenario: `lock`, of three places, with a term of 100 and a delay of 50; cy takes `lock/x` as `agent/cy` at 0 and
    as `agent/cy-2` at 10, and di as `agent/di` at 60. At 120, with no courier since, cy takes `lock/x` as
    `agent/cy-2`, and then as `agent/cy` (§1.1; §8.1, "Whose before what"; §9, clause 2).

    Expected behavior:
    - both takes are refused `full`;
    - the take as `agent/cy-2` keeps the end of that seat's hold, due at 110, at the revision after the head;
    - the take as `agent/cy` keeps the end of that seat's hold, due at 100, at the next revision: in the kit, after
      the end the first kept.
    """
    two = ("cy", ("agent", "cy-2"))
    w, head, first, second = three_at_the_lock(("cy", CY), two)
    assert refused_at(w, *two) == ("full", [(second, 110, head + 1)])
    assert refused_at(w, "cy", CY) == ("full", [(first, 100, head + 1)])


def test_an_admitted_take_records_the_ends_at_its_place_in_the_order_their_holds_were_taken():
    """An admitted take records every end that fell due at its place, its taker's own among them, in the order their
    holds were taken.

    Scenario: `lock`, with two places and a term of 10; bo takes `lock/x` as `agent/bo` at 0, and cy as `agent/cy` at
    3. At 20, with no courier since, cy takes `lock/x` as `agent/cy` again (§3.2, §8.1, step 4).

    Expected behavior:
    - the take is admitted, after the end of bo's hold, due at 10, and then of cy's, due at 13.
    """
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "lock", eligible="any", places=2, term=10)
    for p in ("bo", "cy"):
        w, _ = S.take(w, p, "agent", p)
    w, first = S.take(w, "bo", "lock", "x", as_seat=BO)
    w, second = S.take(S.tick(w, 3), "cy", "lock", "x", as_seat=CY)
    w0 = S.tick(w, 17)
    w1, _ = S.take(w0, "cy", "lock", "x", as_seat=CY)
    ends = [brief(e) + (e["due"],) for e in w1.entries[len(w0.entries):] if e["outcome"] == "applied"]
    assert ends == [("end", first, "expired", 10), ("end", second, "expired", 13)]


# ---- §1.1: a reaction of the plane is `applied`, with the time it was due ----
def test_a_reaction_is_applied_with_its_due_time():
    w = space()
    w, t = T.send(w, "ana", ANA, BO, "x", deadline=10)
    w = H.courier(H.tick(w, 25))
    e = w.entries[-1]
    assert brief(e) == ("end", t, "expired") and e["outcome"] == "applied" and e["due"] == 10


# ---- §4.4: a take at an agent's own seat takes nothing on; attention then completes it ----
def test_a_take_at_an_agents_own_seat_takes_nothing_on_and_attention_completes_it():
    w = space()
    w, t = T.send(w, "ana", ANA, BO, "x")
    w = T.take_task(w, "bo", t, via="agent")
    assert not T._custodian(w.tasks[t])["taken_on"] and not w.tasks[t]["attended"]
    w = attended(T.show(w, "bo", t), "bo", t)
    assert w.tasks[t]["ending"] == "completed" and w.tasks[t]["by"] == "attention"


# ---- §4.3: joining is by the task's two seats ----
def test_a_message_joins_by_the_tasks_two_seats_and_not_by_principal():
    w = World()
    H.declare(w, "agent", "owner", scope="key", eligible="any")   # no power to witness: ana2 sees no task of bo's
    for p in ("ana", "bo", "cy", "di"):
        w, _ = H.take(w, p, "agent", p)
    w = S.rule(w, "owner", "role", "desk", eligible="any")
    w, _ = H.take(w, "ana", "agent", "ana2")
    w, t = T.send(w, "ana", ANA, BO, "x")
    w, m = T.send(w, "bo", BO, ANA, "about it, before taking it", about=t)    # the addressed seat: it joins
    assert m not in w.tasks and T._custodian(w.tasks[t])["principal"] == "bo"
    w, n = T.send(w, "ana", ANA, CY, "to a third party", about=t)
    assert n in w.tasks                                                       # to a third party: a task of its own
    assert code(T.send, w, "ana", ("agent", "ana2"), BO, "from another of ana's seats", about=t) == "no_such_fact"


# ---- §4.3: a message about a fact that does not exist is refused ----
def test_a_message_about_a_fact_that_does_not_exist_is_refused():
    w = space()
    assert code(T.send, w, "ana", ANA, BO, "about nothing", about="t999") == "no_such_fact"


# ---- §5: who may let a gated act pass ----
def test_nobodys_approval_passes_an_act_gated_on_a_set_or_a_plan_and_a_bare_gate_takes_the_owners_alone():
    w = space()
    w, s = T.ask(w, "ana", ANA, BO, "q?", expected=[BO, CY], line={"n": "all"}, deadline=100)
    w, g = T.send(w, "ana", ANA, CY, "after the ask", gate=("set", s))
    assert code(R.approve, w, "owner", g) == "no_power"
    w, p = T.plan_send(w, "ana", ANA, [BO], "planned")
    assert code(R.approve, w, "owner", w.plans[(ANA, p["plan"])]["gid"]) == "no_power"
    w, h = T.send(w, "ana", ANA, BO, "needs a witness", gate="review")
    assert code(R.approve, w, "di", h, ("agent", "di")) == "no_power"
    assert S.witness(w, "owner", None, h).gated[h]["state"] == "passed"


# ---- §8.4 rule 3: an act by a holder of the seat on a task handed to it lands the take ----
def test_a_completion_report_or_release_on_a_handed_task_lands_the_take():
    w = space()
    w, t = T.send(w, "ana", ANA, BO, "x")
    w2 = T.complete(w, "bo", t)
    assert w2.tasks[t]["ending"] == "completed" and T._custodian(w2.tasks[t]) is None
    assert w2.tasks[t]["custody"][-1]["principal"] == "bo"
    w3 = T.release_task(w, "bo", t)
    assert w3.tasks[t]["custody"][-1]["outcome"] == "released"
    assert code(T.complete, w, "cy", t) == "not_custodian"


# ---- §4.5, §4.7: a refusal by act lands the take, so the refuser held its copy to its end ----
def test_a_refusal_by_act_at_a_pool_lands_the_take_and_bars_a_second_copy():
    w = pool()
    w, s = T.send(w, "ana", ANA, ("agent", "pool"), "two", copies=2)
    a, b = s
    w = T.refuse_task(w, "r1", a)
    assert w.tasks[a]["custody"][-1]["principal"] == "r1"
    assert code(T.take_task, w, "r1", b, via="agent") == "one_copy_each"


# ---- §8.1: a completion or answer after the ending, by a party that never held the task, is refused ----
def test_a_late_completion_by_a_party_that_never_held_the_task_is_refused():
    w = space()
    w, t = T.send(w, "ana", ANA, BO, "x")
    w = T.cancel(w, "ana", t)
    assert code(T.complete, w, "di", t) == "not_custodian"
    assert code(lambda _w: S.answer(_w, "di", t, as_seat=seat_of(_w, "di", t)), w) == "not_custodian"


# ---- §8.1: an act that would change nothing is refused ----
def test_a_second_cancel_a_revoke_of_an_ended_hold_and_an_amend_to_the_same_deadline_are_refused():
    w = space()
    w, t = T.send(w, "ana", ANA, BO, "x", deadline=100)
    assert code(T.amend, w, "ana", t, 100) == "no_change"
    w = T.cancel(w, "ana", t)
    assert code(T.cancel, w, "ana", t) == "closed"
    w = S.rule(w, "owner", "role", "edit", eligible="any")
    w, bid = H.take(w, "ana", "edit", "/a", as_seat=ANA)
    w = H.revoke(w, "owner", bid, "a ground")
    assert code(H.revoke, w, "owner", bid, "again") == "closed"


# ---- §1.2, §6.7: an amend leaves a message, and counts against the rate ----
def test_an_amend_counts_against_the_rate():
    w = space()
    w = S.rule(w, "owner", "limit", **{'rate': (1, 3600)})
    w, t = T.send(w, "ana", ANA, BO, "x", deadline=1000)
    assert code(T.amend, w, "ana", t, 2000) == "rate"


# ---- §8.2: a judged clause's on_silence (step 2) comes before the start of gated tasks (step 7) ----
def test_a_judged_acts_silence_passes_before_a_gated_task_starts_at_one_instant():
    w = space()
    w = S.rule(w, "owner", "role", "judge", eligible="any")
    w = J.declare_kind(w, "owner", "safe", "is safe", planted=[("d1", True), ("d0", False)], role="judge")
    w = J.declare_clause(w, "owner", "c", "safe", "gate", accepts={"m1": 0.5}, on_silence="proceed", wait=60)
    w.judged["clauses"]["c"]["rollout"] = "enforce"
    w = S.rule(w, "owner", "limit", **{'unattended': 1, 'gated': 10, 'share': None})
    w, t0 = T.send(w, "cy", CY, BO, "filler")
    w, g = J.send(w, "ana", ANA, BO, "judged", "c")
    w = H.tick(w, 30)
    w, t1 = T.send(w, "di", DI, BO, "gated at the cap")
    w = T.take_on(T.take_task(w, "bo", t0, via="door"), "bo", t0)
    w = J.due(H.tick(w, 30))
    new = [k for k in w.tasks if k not in (t0, t1)]
    assert w.gated[g]["state"] == "passed" and w.tasks[t1]["gated"] and not w.tasks[new[0]]["gated"]


# ---- §9 clause 4: a restore ends every older hold, and what was in hand returns to its seat ----
def test_a_restore_returns_what_was_in_hand():
    w = space()
    w, t = T.send(w, "ana", ANA, BO, "x")
    w = H.backup(T.take_task(w, "bo", t, via="door"))
    w = H.restore(w)
    assert T._custodian(w.tasks[t]) is None and any(e["act"] == "restore" for e in w.entries)


# ---- §3.3: a transfer is an offer that its taker's take lands; the task stays owed to its seat ----
def test_a_transfer_keeps_the_task_at_its_seat_and_makes_two_entries():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "review", places=2, eligible="any")
    for p, k in (("ana", "ana"), ("p1", "k1"), ("p2", "k2")):
        w, _ = H.take(w, p, "agent", k)
    for p, k in (("p1", "k1"), ("p2", "k2")):
        w, _ = H.take(w, p, "review", "space", as_seat=("agent", k))
    w, t = T.send(w, "ana", ANA, ("review", "space"), "x")
    w = T.take_task(w, "p1", t, via="agent")
    n = len(w.entries)
    w = R.hand_task(w, "p1", t, ("review", "space"), "p2")
    assert [e["act"] for e in w.entries[n:]] == ["transfer"] and T._custodian(w.tasks[t])["principal"] == "p1"
    w = T.take_task(w, "p2", t, via="agent")
    assert w.tasks[t]["to"] == ("review", "space") and [e["act"] for e in w.entries[n:]] == ["transfer", "take"]
    assert code(R.hand_task, w, "p2", t, ("agent", "ana"), "ana") == "cannot_hand"


# ---- §6.4: a judged record by the act's author's principal is refused ----
def test_a_judged_record_by_the_acts_author_is_refused():
    w = space()
    w = S.rule(w, "owner", "role", "judge", eligible="any")
    w, _ = H.take(w, "ana", "judge", "j", as_seat=ANA)
    w = J.declare_kind(w, "owner", "safe", "is safe", planted=[("d1", True), ("d0", False)], role="judge")
    w = J.declare_clause(w, "owner", "c", "safe", "gate", accepts={"m1": 0.5})
    w.judged["clauses"]["c"]["rollout"] = "enforce"
    w, g = J.send(w, "ana", ANA, BO, "check me", "c")
    assert code(J.record, w, "ana", ANA, "safe", w.gated[g]["digest"], 1.0, "m1") == "not_distinct"


# ---- §1.2, §8.1 step 5: a record needs the power to witness ----
def test_a_record_by_a_party_without_the_power_to_witness_is_refused():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p in ("ana", "bo", "di"):
        w, _ = H.take(w, p, "agent", p)
    w, t = T.send(w, "ana", ANA, BO, "x")
    assert code(R.witness, w, "ana", ANA, t) == "no_power"     # its sender sees it, and may not witness
    assert code(R.witness, w, "di", DI, t) == "no_such_fact"   # §8.3: one that may not witness it does not see it


# ---- §1.1, §8.1 step 2: the digest covers the whole act ----
def test_a_retry_under_its_id_with_another_line_or_deadline_is_refused():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "team", places=3)
    w, _ = H.take(w, "ana", "agent", "ana")
    w, _ = T.send(w, "ana", ANA, ("team", "x"), "three", copies=3, line={"n": 1}, id="i1", deadline=100)
    assert code(T.send, w, "ana", ANA, ("team", "x"), "three", copies=3, line={"n": "all"}, id="i1", deadline=500) == "id_conflict"


# ---- §8.4 rule 2: a reply that is none of the three is no reply, and a reply within the wait still counts ----
def test_a_reply_that_is_none_of_the_three_leaves_the_hand_waiting():
    w, b = with_door(space(), "bo")
    w, t = T.send(w, "ana", ANA, BO, "x")
    w = D.reply(D.react(w), b, t, "maybe")
    w = D.reply(H.tick(w, 5), b, t, "taken")
    assert T._custodian(w.tasks[t])["principal"] == "bo"


# ---- §3.1, §4.7: copies at a seat whose places is a range: its upper end ----
def test_copies_at_a_seat_whose_places_is_a_range_are_held_to_its_upper_end():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "team", places=(1, 3))
    w, _ = H.take(w, "ana", "agent", "ana")
    w, _ = T.send(w, "ana", ANA, ("team", "x"), "two", copies=2)
    assert code(T.send, w, "ana", ANA, ("team", "x"), "four", copies=4) == "more_copies_than_places"


# ---- §8.1: candidates by canonical form, for an address too ----
def test_a_miss_on_an_address_finds_its_candidate_by_canonical_form():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "BIG_DATA_FIX")
    w, _ = H.take(w, "ana", "agent", "ana")
    with pytest.raises(Refused) as r:
        T.send(w, "ana", ANA, ("bigdatafix", "x"), "hi")
    assert r.value.details["candidates"] == ["BIG_DATA_FIX"]


def refused(act, *a, **kw):
    """Returns a refused act's code and the space it leaves: the ends recorded on its way, or the space it was given."""
    with pytest.raises(Refused) as r:
        act(*a, **kw)
    return r.value.code, r.value.world or a[0]


def test_a_refused_act_leaves_the_space_the_act_before_it_left():
    """A refused act changes nothing, even right after an act that ended a hold on its way.

    Scenario: `agent` declared, and `desk` with a term of 100; p1 attends `agent/k1` and binds `desk/x` as that seat; at
    200, p2 attends `agent/k2` and takes `desk/x` as that seat, which ends p1's binding at its term on its way and
    lands; then p4, who acts as no seat, declares a role (§1.1: an act that is refused makes no entry, and changes
    nothing).

    Expected behavior:
    - the declaration is refused `not_holder`;
    - the space it leaves holds p2's binding of `desk/x`, live, and p1's, ended `expired`.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "desk", eligible="any", term=100)
    w, _ = S.take(w, "p1", "agent", "k1")
    w, first = S.take(w, "p1", "desk", "x", as_seat=("agent", "k1"))
    w, _ = S.take(S.tick(w, 200), "p2", "agent", "k2")
    w, second = S.take(w, "p2", "desk", "x", as_seat=("agent", "k2"))
    refusal, left = refused(S.rule, w, "p4", "role", "desk", eligible="any")
    assert refusal == "not_holder"
    assert S.read(left, {"hold": second})["live"] and S.read(left, {"hold": first})["ended"] == "expired"

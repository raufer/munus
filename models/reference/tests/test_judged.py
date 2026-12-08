# SPDX-License-Identifier: Apache-2.0
"""Judged records (§6.4): the three rules, the limit when judgement is off, and the falsifiers J1 to J6."""
import random

import pytest

from kernel import surface as S
from seats import attended, seat_of
from kernel import holds as H, judged as J, names as N, rules as R, tasks as T
from kernel.props import check
from kernel.world import Refused, World
from kernel.entry import brief, stated

KQ, KJ, KR, KS, KC = ("agent", "kq"), ("agent", "kj"), ("agent", "kr"), ("agent", "ks"), ("agent", "kc")
ACCEPTS = {"jev-1.13.0"}
PLANTED = [("planted-unbound-price", False), ("planted-bound-price", True)]


def desk(judge=True, on_silence="stop", enforce=True, **sw):
    """A space of quotes: a quoter Q, a customer C, a judge J, and two reviewers who stand in for the judge."""
    w = World(**sw)
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p, k in (("pq", "kq"), ("pj", "kj"), ("pr", "kr"), ("ps", "ks"), ("pc", "kc")):
        w, _ = H.take(w, p, "agent", k)
    w = S.rule(w, "owner", "role", "judge", places=1)
    w = S.rule(w, "owner", "role", "reviewer", places=2)
    w, _ = H.take(w, "pr", "reviewer", "desk", as_seat=KR)
    w, _ = H.take(w, "ps", "reviewer", "desk", as_seat=KS)
    if judge:
        w, _ = H.take(w, "pj", "judge", "desk", as_seat=KJ)
    w = J.declare_kind(w, "owner", "prices-bound", "Every price this message quotes is in a bound quote.", PLANTED)
    w = J.declare_clause(w, "owner", "X", "prices-bound", "gate", floor=0.9, accepts=ACCEPTS, wait=60, on_silence=on_silence)
    if enforce and judge:
        w = J.record(w, "pj", KJ, "prices-bound", "planted-unbound-price", 0.05, "jev-1.13.0")
        w = J.record(w, "pj", KJ, "prices-bound", "planted-bound-price", 0.97, "jev-1.13.0")
        w = J.enforce(w, "owner", "X")
    elif enforce:
        J._j(w)["clauses"]["X"]["rollout"] = "enforce"      # judgement was switched off after the clause was raised
    return w


def digest_of(content):
    return T._digest(KC, content, 1, None)


def state(w, gid):
    return w.gated[gid]["state"]


# ---- rule 1: it only narrows ----
@pytest.mark.parametrize("use", sorted(J.CONFERS))
def test_a_clause_that_would_confer_is_refused_when_it_is_declared(use):
    w = desk()
    with pytest.raises(Refused) as r:
        J.declare_clause(w, "owner", "Y", "prices-bound", use, floor=0.9, accepts=ACCEPTS)
    assert r.value.code == "judged_confers"


def test_j2_a_judged_clause_never_refuses_what_the_rulebook_would_admit():
    for seed in range(60):
        rnd = random.Random(seed)
        w = desk()
        for step in range(8):
            content = "offer %d" % rnd.randrange(3)
            plain = judged = None
            try:
                T.send(w, "pq", KQ, KC, content)
            except Refused as r:
                plain = r.code
            try:
                w2, _ = J.send(w, "pq", KQ, KC, content, "X")
            except Refused as r:
                judged = r.code
            assert judged == plain                           # refused only where the rulebook refuses without it
            if judged is None:
                w = w2
                if rnd.random() < 0.6:
                    w = J.record(w, "pj", KJ, "prices-bound", digest_of(content), rnd.random(), "jev-1.13.0") \
                        if (KJ, "prices-bound", digest_of(content), "jev-1.13.0") not in J._j(w)["records"] else w
            assert check(w) == []


# ---- rule 2: it starts in log ----
def test_a_kind_needs_a_planted_case_for_each_side():
    w = desk()
    with pytest.raises(Refused) as r:
        J.declare_kind(w, "owner", "polite", "The message is polite.", [("rude", False)])
    assert r.value.code == "planted_cases_needed"


def test_a_clause_is_raised_only_when_its_planted_cases_come_out_right():
    w = desk(enforce=False)
    assert J._j(w)["clauses"]["X"]["rollout"] == "log"
    with pytest.raises(Refused) as r:
        J.enforce(w, "owner", "X")                           # no judge has answered the planted cases
    assert r.value.code == "planted_case_fails"
    w = J.record(w, "pj", KJ, "prices-bound", "planted-unbound-price", 0.95, "jev-1.13.0")   # the wrong side
    w = J.record(w, "pj", KJ, "prices-bound", "planted-bound-price", 0.97, "jev-1.13.0")
    with pytest.raises(Refused):
        J.enforce(w, "owner", "X")


def test_in_log_nothing_is_stopped_and_a_low_belief_is_recorded():
    w = desk(enforce=False)
    w, t = J.send(w, "pq", KQ, KC, "our price is 4,000", "X")
    assert w.tasks[t]["open"]                                # admitted at once
    w = J.record(w, "pj", KJ, "prices-bound", digest_of("our price is 4,000"), 0.2, "jev-1.13.0")
    assert J._j(w)["breaches"] == [("log", "X", digest_of("our price is 4,000"))]
    assert w.tasks[t]["open"] and check(w) == []


# ---- a judged gate ----
def test_a_gated_send_passes_on_the_judges_record():
    w = desk()
    w, g = J.send(w, "pq", KQ, KC, "our price is 4,000, as bound in quote 17", "X")
    assert state(w, g) == "waiting" and not w.tasks
    assert ("judged-gate", g) in w.heads[KJ]                 # the judge is told that it waits
    w = J.record(w, "pj", KJ, "prices-bound", w.gated[g]["digest"], 0.93, "jev-1.13.0")
    assert state(w, g) == "passed" and len(w.tasks) == 1 and check(w) == []


def test_a_message_attested_before_it_is_sent_meets_no_gate():
    w = desk()
    w = J.record(w, "pj", KJ, "prices-bound", digest_of("the bound price is 4,000"), 0.96, "jev-1.13.0")
    w, t = J.send(w, "pq", KQ, KC, "the bound price is 4,000", "X")
    assert t in w.tasks and not w.gated


def test_a_low_belief_leaves_it_gated_and_a_person_overrides_with_a_reason():
    w = desk()
    w, g = J.send(w, "pq", KQ, KC, "an honest message the judge misreads", "X")
    w = J.record(w, "pj", KJ, "prices-bound", w.gated[g]["digest"], 0.41, "jev-1.13.0")
    assert state(w, g) == "waiting"                          # a judge never refuses: the act is still there to dispute
    with pytest.raises(Refused):
        J.override(w, "ps", KS, "prices-bound", w.gated[g]["digest"], True, "")
    w = J.override(w, "ps", KS, "prices-bound", w.gated[g]["digest"], True, "quote 17 covers it")
    assert state(w, g) == "passed" and J._j(w)["overrides"] == 1 and check(w) == []


def test_a_model_that_the_clause_does_not_accept_does_not_count():
    w = desk()
    w, g = J.send(w, "pq", KQ, KC, "our price is 4,000", "X")
    w = J.record(w, "pj", KJ, "prices-bound", w.gated[g]["digest"], 0.99, "jev-1.14.0")     # upgraded overnight
    assert state(w, g) == "waiting"


def test_a_judge_makes_its_record_again_only_as_it_was():
    w = desk()
    d = digest_of("our price is 4,000")
    w = J.record(w, "pj", KJ, "prices-bound", d, 0.91, "jev-1.13.0")
    rev = w.rev
    w = J.record(w, "pj", KJ, "prices-bound", d, 0.91, "jev-1.13.0")        # after a restore, from its own log
    assert w.rev == rev
    with pytest.raises(Refused) as r:
        J.record(w, "pj", KJ, "prices-bound", d, 0.52, "jev-1.13.0")        # asked again, it would differ
    assert r.value.code == "id_conflict"


def test_a_new_version_judges_again_and_the_latest_accepted_record_counts():
    w = desk()
    w, g = J.send(w, "pq", KQ, KC, "our price is 4,000", "X")
    d = w.gated[g]["digest"]
    w = J.record(w, "pj", KJ, "prices-bound", d, 0.41, "jev-1.13.0")
    J._j(w)["clauses"]["X"]["accepts"]["jev-1.14.0"] = 0.9   # the owner amends the clause, after the planted cases
    w = J.record(w, "pj", KJ, "prices-bound", d, 0.95, "jev-1.14.0")        # a new act, under a new id
    assert state(w, g) == "passed" and check(w) == []


def test_a_floor_does_not_travel_from_one_answerer_to_another():
    w = desk(judge=False)
    w, _ = H.take(w, "pj", "judge", "desk", as_seat=KJ)
    w = J.declare_clause(w, "owner", "Y", "prices-bound", "gate", accepts={"jev-1.14.0": 0.90, "d1-2B": 0.85})
    for by in ("jev-1.14.0", "d1-2B"):                       # each answerer passes the planted cases at its own floor
        w = J.record(w, "pj", KJ, "prices-bound", "planted-unbound-price", 0.05, by)
        w = J.record(w, "pj", KJ, "prices-bound", "planted-bound-price", 0.97, by)
    w = J.enforce(w, "owner", "Y")
    a, b = "the premium is 4,000 (quote 17)", "the premium is 5,000 (quote 21)"
    w = J.record(w, "pj", KJ, "prices-bound", digest_of(a), 0.87, "d1-2B")        # above d1's floor
    w = J.record(w, "pj", KJ, "prices-bound", digest_of(b), 0.87, "jev-1.14.0")   # below jev's floor
    w, ta = J.send(w, "pq", KQ, KC, a, "Y")
    w, gb = J.send(w, "pq", KQ, KC, b, "Y")
    assert ta in w.tasks and state(w, gb) == "waiting"
    with pytest.raises(Refused) as r:
        J.declare_clause(w, "owner", "Z", "prices-bound", "gate", accepts=["jev-1.14.0"])   # no floor stated
    assert r.value.code == "floor_needed"


def test_a_revoked_judges_records_stop_counting():
    w = desk()
    d = digest_of("our price is 9,000")
    w = J.record(w, "pj", KJ, "prices-bound", d, 0.93, "jev-1.13.0")        # the content steered it
    w = S.revoke(w, "owner", "pj")
    w, g = J.send(w, "pq", KQ, KC, "our price is 9,000", "X")
    assert state(w, g) == "waiting"                          # the record no longer lets it pass
    assert ("judged-gate", g) in w.heads[KJ]               # §10: the judge seat outlives its registration, so it is served


# ---- rule 3: silence is declared ----
def test_silence_stops_by_default_and_the_author_is_told():
    w = desk()
    w, g = J.send(w, "pq", KQ, KC, "our price is 4,000", "X")
    w = J.due(H.tick(w, 61))
    assert state(w, g) == "ended" and ("ending", g) in w.heads[KQ] and not w.tasks


def test_silence_may_escalate_to_the_party_that_vacant_names():
    w = desk(on_silence="escalate")
    w, g = J.send(w, "pq", KQ, KC, "our price is 4,000", "X")
    w = J.due(H.tick(w, 61))
    assert state(w, g) == "waiting" and ("judged-gate", g) in w.heads[KR]
    w = J.override(w, "pr", KR, "prices-bound", w.gated[g]["digest"], True, "checked against quote 17")
    assert state(w, g) == "passed"
    w2 = desk(on_silence="escalate")
    w2, g2 = J.send(w2, "pq", KQ, KC, "our price is 4,000", "X")
    w2 = J.due(H.tick(J.due(H.tick(w2, 61)), 61))            # the fallback party is silent too
    assert state(w2, g2) == "ended"


def test_j6_proceed_passes_once_and_says_that_it_went_unjudged():
    w = desk(on_silence="proceed")
    w, g = J.send(w, "pq", KQ, KC, "our price is 4,000", "X")
    w = J.due(H.tick(w, 61))
    assert state(w, g) == "passed" and J._j(w)["breaches"] == [("unjudged", "X", w.gated[g]["digest"])]
    assert stated([e for e in w.entries if e["act"] == "pass"][0])["unjudged"] is True
    w = J.record(w, "pj", KJ, "prices-bound", w.gated[g]["digest"], 0.1, "jev-1.13.0")       # a late verdict
    w = J.due(H.tick(w, 100))
    assert w.gated[g]["took_effect"] == 1 and len(w.tasks) == 1 and check(w) == []


# ---- the limit: judgement switched off ----
def test_j3_with_the_judging_seat_empty_a_judged_gate_is_an_approval_gate():
    w = desk(judge=False)
    w, g = J.send(w, "pq", KQ, KC, "our price is 4,000", "X")
    assert state(w, g) == "waiting"
    assert ("judged-gate", g) in w.heads[KR] and ("judged-gate", g) in w.heads[KS]   # the duty fell to `vacant`
    w = J.override(w, "pr", KR, "prices-bound", w.gated[g]["digest"], True, "approved")
    # the same run under the specification as it stands: a gate, and a person's approval
    v = World()
    H.declare(v, "agent", "owner", scope="key", eligible="any")
    for p, k in (("pq", "kq"), ("pr", "kr"), ("pc", "kc")):
        v, _ = H.take(v, p, "agent", k)
    v, g0 = T.send(v, "pq", KQ, KC, "our price is 4,000", gate="approval")
    v = S.witness(v, "owner", None, g0)
    same = lambda x: sorted((t["to"], t["sender"], t["open"], t["ending"]) for t in x.tasks.values())
    assert state(w, g) == v.gated[g0]["state"] == "passed" and same(w) == same(v)
    assert len(w.messages) == len(v.messages) == 1 and check(w) == [] and check(v) == []


def test_with_the_seat_empty_a_person_may_also_say_no():
    w = desk(judge=False)
    w, g = J.send(w, "pq", KQ, KC, "our price is 9,000", "X")
    w = J.override(w, "ps", KS, "prices-bound", w.gated[g]["digest"], False, "no bound quote says 9,000")
    assert state(w, g) == "ended" and ("ending", g) in w.heads[KQ] and not w.tasks


# ---- J5: a judged record confers nothing ----
def test_j5_a_record_begins_no_hold_and_widens_no_audience():
    w = desk()
    w, g = J.send(w, "pq", KQ, KC, "our price is 4,000", "X")
    holds_before = {k: (b["holder"], b["live"]) for k, b in w.bindings.items()}
    grants_before = {k: set(v) for k, v in w.grants.items()}
    w = J.record(w, "pj", KJ, "prices-bound", w.gated[g]["digest"], 0.93, "jev-1.13.0")
    assert {k: (b["holder"], b["live"]) for k, b in w.bindings.items()} == holds_before
    assert {k: set(v) for k, v in w.grants.items()} == grants_before


def test_only_a_holder_of_the_judging_seat_may_record():
    w = desk()
    with pytest.raises(Refused) as r:
        J.record(w, "pq", KQ, "prices-bound", digest_of("our price is 9,000"), 1.0, "jev-1.13.0")
    assert r.value.code == "no_power"                        # the author cannot judge its own message


def test_j7_nobody_judges_its_own_message_and_a_judge_may_judge_a_thing_again():
    w = desk(judge=False)
    w, _ = H.take(w, "pq", "judge", "desk", as_seat=KQ)      # the quoter's own principal takes the judging seat
    d = digest_of("our price is 9,000")
    w = J.record(w, "pq", KQ, "prices-bound", d, 1.0, "jev-1.13.0")         # it may record; the record is on file
    w, g = J.send(w, "pq", KQ, KC, "our price is 9,000", "X")
    assert state(w, g) == "waiting"                          # and it does not count for its own act
    w = J.due(H.tick(w, 61))
    assert state(w, g) == "ended"
    # a judge's earlier record is no bar to its next one: the amended message is another state
    v = desk()
    v = J.record(v, "pj", KJ, "prices-bound", digest_of("our price is 9,000"), 0.2, "jev-1.13.0")
    v = J.record(v, "pj", KJ, "prices-bound", digest_of("our price is 4,000, as bound in quote 17"), 0.95, "jev-1.13.0")
    v, t = J.send(v, "pq", KQ, KC, "our price is 4,000, as bound in quote 17", "X")
    assert t in v.tasks and check(v) == []


# ---- J1: the properties hold whatever the judge answers ----
@pytest.mark.parametrize("on_silence", ["stop", "escalate", "proceed"])
def test_j1_whatever_the_judge_answers_late_twice_or_never(on_silence):
    for seed in range(120):
        rnd = random.Random(seed)
        w = desk(on_silence=on_silence)
        for step in range(30):
            roll = rnd.random()
            try:
                if roll < 0.30:
                    w, _ = J.send(w, "pq", KQ, KC, "offer %d" % rnd.randrange(6), "X", deadline=w.now + rnd.choice([30, 90, 400]))
                elif roll < 0.55 and w.gated:
                    g = rnd.choice(list(w.gated))
                    by = rnd.choice(["jev-1.13.0", "jev-1.13.0", "jev-1.14.0"])
                    w = J.record(w, "pj", KJ, "prices-bound", w.gated[g]["digest"], rnd.random(), by)
                elif roll < 0.65 and w.gated:
                    g = rnd.choice(list(w.gated))
                    w = J.override(w, rnd.choice(["pr", "ps"]), rnd.choice([KR, KS]), "prices-bound", w.gated[g]["digest"],
                                   rnd.random() < 0.5, "read it")
                elif roll < 0.85:
                    w = J.due(H.tick(w, rnd.choice([1, 20, 70])))
                elif w.tasks:
                    t = rnd.choice(list(w.tasks))
                    if w.tasks[t]["open"] and not w.tasks[t]["custody"]:
                        w = attended(T.show(T.take_task(w, "pc", t), "pc", t), "pc", t)
            except Refused:
                pass
            assert check(w) == [], (seed, step, check(w))
            assert all(g.get("took_effect", 0) <= 1 for g in w.gated.values())       # P5: at most once
            assert all(not (g["state"] == "passed" and g.get("took_effect", 0) != 1) for g in w.gated.values())


def judged_holds(at):
    """Returns a space at `at` seconds where p1 attends `agent/k1`, which holds `judge/space`, `reviewer/space` and
    `lock/x`, each with a term of 100, beside a judged kind `safe` and a judged clause over sends; and the lock's hold."""
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for role in ("judge", "reviewer", "lock"):
        w = S.rule(w, "owner", "role", role, eligible="any", term=100)
    w = S.rule(w, "owner", "judged kind", "safe", statement="is safe", planted=[("d1", True), ("d0", False)])
    w = S.rule(w, "owner", "judged clause", "c", kind="safe", reads_for="gate", accepts={"m1": 0.5})
    w, _ = S.take(w, "p1", "agent", "k1")
    for role, point in (("judge", "space"), ("reviewer", "space")):
        w, _ = S.take(w, "p1", role, point, as_seat=("agent", "k1"))
    w, lock = S.take(w, "p1", "lock", "x", as_seat=("agent", "k1"))
    return S.tick(w, at), lock


def outcome(act):
    """Returns `admitted`, or the code that refused the act."""
    try:
        act()
    except Refused as r:
        return r.code
    return "admitted"


def test_a_judged_send_record_and_override_bring_up_to_date_the_hold_their_power_or_capacity_is():
    """A send that a judged clause covers, a judge's record and a person's override each bring up to date the hold of
    their chain that carries their power or is their capacity, and are refused once it has ended.

    Scenario: `agent` declared, and `judge`, `reviewer` and `lock` each with a term of 100; a judged kind `safe` and a
    judged clause over sends; p1 attends `agent/k1`, which holds `judge/space`, `reviewer/space` and `lock/x`; then,
    at 50 and at 200, p1 as `agent/k1` sends in the capacity of `lock/x`, records `safe` of a digest as a judge, and
    overrides it with a reason (§2: a hold the seat acted as holds is a link of the chain; §6.4; §8.1, step 4).

    Expected behavior:
    - at 50, each of the three is admitted;
    - at 200, past the holds' term, the send is refused `capacity_ended`, and the record and the override `no_power`.
    """
    def acts(at):
        w, lock = judged_holds(at)
        k1 = ("agent", "k1")
        return [outcome(lambda: S.send(w, "p1", k1, ("agent", "k2"), "a", capacity=lock)),
                outcome(lambda: S.witness(w, "p1", k1, kind="safe", digest="d9", belief=0.9, by="m1")),
                outcome(lambda: S.witness(w, "p1", k1, kind="safe", digest="d9", settles=True, reason="checked"))]

    assert acts(50) == ["admitted"] * 3
    assert acts(200) == ["capacity_ended", "no_power", "no_power"]


def test_a_judges_record_brings_up_to_date_its_own_seats_judging_hold_and_no_other_seats():
    """A judge's record brings up to date the judging hold of the seat it is made as, and not one that another seat
    holds.

    Scenario: `agent` declared, `judge` with a term of 100, and a judged kind `safe`; p2 attends `agent/k2`, which takes
    `judge/desk` at 0; p1 attends `agent/k1`, which takes `judge/space` at 150; at 200, past the term of `agent/k2`'s
    hold and within `agent/k1`'s, p1 records `safe` of a digest as `agent/k1` (§2: the hold the seat acted as holds is a
    link of its chain; §6.4; §8.1, step 4: what falls due elsewhere is the courier's).

    Expected behavior:
    - the record is admitted;
    - `agent/k2`'s judging hold is still live after it.
    """
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w = S.rule(w, "owner", "role", "judge", eligible="any", term=100)
    w = S.rule(w, "owner", "judged kind", "safe", statement="is safe", planted=[("d1", True), ("d0", False)])
    w, _ = S.take(w, "p2", "agent", "k2")
    w, other = S.take(w, "p2", "judge", "desk", as_seat=("agent", "k2"))
    w, _ = S.take(S.tick(w, 150), "p1", "agent", "k1")
    w, _ = S.take(w, "p1", "judge", "space", as_seat=("agent", "k1"))
    w = S.witness(S.tick(w, 50), "p1", ("agent", "k1"), kind="safe", digest="d9", belief=0.9, by="m1")
    assert w.entries[-1]["act"] == "witness"
    assert S.read(w, {"hold": other})["live"]


# ---- rule 1, whatever the act's capacity or form ----
@pytest.mark.parametrize("form", ["one seat under a grant", "a selection under a grant", "a budget under a grant",
                                  "a declared kind in its author's own name"])
def test_a_judged_clause_gates_a_send_whatever_its_capacity_or_form(form):
    """A judged clause covers a send whatever capacity it is made in and whatever its form: under a grant, to a
    selection, with a budget, or of a declared kind; and a send under a grant that a judge's record lets pass after the
    grant was revoked ends `capacity_gone`.

    Scenario: the quoting desk, clause X enforced. pc granted pq `send` as `agent/kc`, and `quote` is declared as a
    kind. pq sends `agent/kc` the same words, in the form given:
    to one seat under the grant; to a selection of `agent/kc` under the grant; with a budget of 5 `money` under the grant; or of the
    kind `quote`, in its own name. pc then revokes the grant, and the judge records a belief of 0.93 in the act's
    digest (§6.4, rule 1: a judged clause's aim is an act that says something; §5: at the pass the capacity is read
    again; §10).

    Expected behavior:
    - the send waits on clause X, as pq's own send to one seat does, and opens nothing;
    - under a grant, once the judge's record lets it pass, it ends `capacity_gone`, opening nothing;
    - of a declared kind, it passes and opens one task of the kind `quote`.
    """
    w = desk()
    w = S.rule(w, "owner", "kind", name="quote", fields=())
    w, g = S.grant(w, "pc", "pq", {"send"}, as_seat=KC)
    if form == "one seat under a grant":
        w, gid = S.send(w, "pq", KQ, KC, "our price is 4,000", grant=g)
    elif form == "a selection under a grant":
        w, gid = S.send(w, "pq", KQ, [KC], "our price is 4,000", grant=g)
    elif form == "a budget under a grant":
        w, gid = S.send(w, "pq", KQ, KC, "our price is 4,000", grant=g, budget={"money": 5})
    else:
        w, gid = S.send(w, "pq", KQ, KC, "our price is 4,000", kind="quote")
    assert state(w, gid) == "waiting" and not w.tasks and w.gated[gid]["gate"] == ("judged", "X")
    if form != "a declared kind in its author's own name":
        w = S.revoke(w, "pc", g, as_seat=KC)
    w = J.record(w, "pj", KJ, "prices-bound", w.gated[gid]["digest"], 0.93, "jev-1.13.0")
    if form == "a declared kind in its author's own name":
        assert state(w, gid) == "passed" and [t.get("kind") for t in w.tasks.values()] == ["quote"]
    else:
        assert (state(w, gid), w.tasks, brief(w.entries[-1])) == ("ended", {}, ("end", gid, "capacity_gone"))


def test_a_send_of_a_declared_kind_that_waits_on_an_approval_opens_a_task_of_its_kind_at_its_pass():
    """A send of a declared kind that waits on an approval keeps its kind and fields, and its pass opens a task of that
    kind, stamped with the epoch in force at the send's admission, under which it is decided.

    Scenario: a space with no judged clause; pq, pr and pc attend their agents' seats, and `quote` is declared as a kind
    with the field `amount`. pq sends `agent/kc` a `quote` with `amount` 4,000, gated on pr's approval; the owner then
    requires the field `currency` of `quote` from a new epoch; pr approves the send (§5; §6.6: acts made earlier are
    decided under their own epoch; §9 clause 5: the one in force at its admission).

    Expected behavior:
    - the send waits, opening nothing;
    - pr's approval passes it, and it opens one task of the kind `quote`, with `amount` 4,000, and its message reads
      the kind's name;
    - the task carries the epoch of the send's admission, and is valid under it, though it was never asked for
      `currency`.
    """
    w = S.rule(World(), "owner", "role", "agent", scope="key", eligible="any")
    for p, k in (("pq", "kq"), ("pr", "kr"), ("pc", "kc")):
        w, _ = H.take(w, p, "agent", k)
    w = S.rule(w, "owner", "kind", name="quote", fields=("amount",))
    w, gid = S.send(w, "pq", KQ, KC, "our price", kind="quote", fields={"amount": 4000}, gate=("approval", {"pr"}))
    assert state(w, gid) == "waiting" and not w.tasks
    admitted = N._n(w)["epoch"]
    w = S.rule(w, "owner", "required", name="quote", field="currency")
    assert N._n(w)["epoch"] != admitted
    w = S.witness(w, "pr", KR, gid)
    (t,) = w.tasks.values()
    assert (t["kind"], t["fields"], w.messages[t["message"]]["kind"]) == ("quote", {"amount": 4000}, "quote")
    assert t["epoch"] == admitted and N.valid(w, t["id"])

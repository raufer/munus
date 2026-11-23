# SPDX-License-Identifier: Apache-2.0
"""What version 2 of the specification added, beyond judged records: meters and budgets (P19), an id that survives a
rephrase, candidates on a miss, a field required from an epoch, what reads a field, confidential clauses; and the
candidates of a long name, and in what order equal candidates come."""
import pytest

from kernel import surface as S
from seats import seat_of
from kernel import door as D, holds as H, meters as M, names as N, tasks as T
from kernel.props import check
from kernel.world import Refused, World

K1, K2, K3 = ("agent", "k1"), ("agent", "k2"), ("agent", "k3")


def fleet():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    for p, k in (("p1", "k1"), ("p2", "k2"), ("p3", "k3")):
        w, _ = H.take(w, p, "agent", k)
    return w


def done(w, principal, t):
    return T.complete(T.take_on(T.take_task(w, principal, t), principal, t), principal, t)


def refused(fn, *a, **kw):
    with pytest.raises(Refused) as r:
        fn(*a, **kw)
    return r.value


# ---- meters and budgets (specification §1.5; P19) ----
def test_a_child_is_never_given_more_than_its_parent_has_left():
    w = fleet()
    w = S.rule(w, "owner", "recorders", "tokens", recorders={"p2", "p3"})
    w, parent = M.send_under(w, "p1", K1, K2, "migrate the billing tables", budget={"tokens": 1000, "money": 5})
    w = D.pull(T.take_task(w, "p2", parent), "p2", K2, "work", fetch=[parent])   # §10: the parent is its turn's task
    w, c1 = M.send_under(w, "p2", K2, K3, "write the migration", budget={"tokens": 600}, parent=parent, turn="work")
    r = refused(M.send_under, w, "p2", K2, K3, "write the tests", budget={"tokens": 500}, parent=parent, turn="work")
    assert r.code == "over_budget" and r.details["left"] == 400
    assert M.left(w, parent, "tokens") == 400 and M.check(w) == [] and check(w) == []
    # the child spends 200 of its 600 and ends: what it used stays used, and the rest comes back
    w = S.witness(w, "p3", seat_of(w, "p3", c1), c1, meter="tokens", amount=200)
    w = done(w, "p3", c1)
    assert M.left(w, parent, "tokens") == 800
    w, c2 = M.send_under(w, "p2", K2, K3, "write the tests", budget={"tokens": 800}, parent=parent, turn="work")
    assert refused(M.send_under, w, "p2", K2, K3, "one more", budget={"tokens": 1}, parent=parent, turn="work").code == "over_budget"
    assert M.check(w) == [] and check(w) == []


def test_two_meters_are_built_in_and_nothing_converts_between_them():
    w = fleet()
    w, parent = M.send_under(w, "p1", K1, K2, "a task with money only", budget={"money": 5})
    w = D.pull(T.take_task(w, "p2", parent), "p2", K2, "work", fetch=[parent])   # §10: the parent is its turn's task
    w2, c = M.send_under(w, "p2", K2, K3, "a child that asks for tokens", budget={"tokens": 100}, turn="work")
    assert M._m(w2)["budgets"][c]["source"]["tokens"] is None      # five of money pass no tokens down
    assert M.left(w2, parent, "money") == 5                         # and none of the money was converted
    assert refused(M.declare_meter, w, "owner", "tokens", "token", {"p1"}).code == "built_in"
    assert refused(M.send_under, w, "p1", K1, K2, "x", budget={"review_minutes": 30}).code == "undeclared_meter"
    w = M.declare_meter(w, "owner", "review_minutes", "minute", {"p3"})
    w, t = M.send_under(w, "p1", K1, K2, "review the change", budget={"review_minutes": 30})
    assert refused(S.witness, w, "p2", seat_of(w, "p2", t), t, meter="review_minutes", amount=10).code == "no_power"   # only who the meter names
    w = S.witness(w, "p3", seat_of(w, "p3", t), t, meter="review_minutes", amount=10)
    assert M.left(w, t, "review_minutes") == 20 and M.check(w) == []


# ---- an id that survives a rephrase (clause 3) ----
def test_a_retry_that_rewords_is_refused_and_told_what_landed():
    w = fleet()
    w, t1 = T.send(w, "p1", K1, K2, "please review the change", id="i1")
    entries = len(w.entries)
    w, again = T.send(w, "p1", K1, K2, "please review the change", id="i1")          # the same words: the same task
    assert again == t1 and len(w.entries) == entries
    r = refused(T.send, w, "p1", K1, K2, "could you take a look at my change?", id="i1")  # the model reworded it
    assert r.code == "id_conflict" and r.details["recorded"] == t1
    assert len(w.messages) == 1 and len(w.tasks) == 1 and check(w) == []


# ---- candidates on a miss (§8.1) ----
def test_an_exact_lookup_that_misses_answers_with_candidates():
    w = fleet()
    r = refused(T.send, w, "p1", K1, ("agnet", "k2"), "hello")
    assert r.code == "undeclared" and r.details["candidates"] == ["agent"]
    w = S.rule(w, "owner", "kind", "quote-request", fields={"line"})
    r = refused(N.send_kind, w, "p1", K1, K2, "quote-requst", {"line": "GL"}, "terms, please")
    assert r.code == "undeclared" and r.details["candidates"] == ["quote-request"]
    assert not w.tasks                                                   # the plane proposed, and picked nothing


# ---- a field required from an epoch (§6.6; clause 11) ----
def test_a_kind_gains_a_required_field_at_a_new_epoch():
    w = fleet()
    w = S.rule(w, "owner", "kind", "offer", fields={"amount"}, required={"amount"})
    w, old = N.send_kind(w, "p1", K1, K2, "offer", {"amount": 4000}, "our offer")
    w = N.require_from_epoch(w, "owner", "offer", "currency")
    r = refused(N.send_kind, w, "p1", K1, K3, "offer", {"amount": 5000}, "a second offer")
    assert r.code == "field_required" and r.details["fields"] == ["currency"]
    w, new = N.send_kind(w, "p1", K1, K3, "offer", {"amount": 5000, "currency": "USD"}, "a second offer")
    assert N.valid(w, old) and N.valid(w, new)                           # each is judged by its own epoch
    assert refused(N.measure_by, w, "offer", "currency").code == "absence_unstated"
    assert N.measure_by(w, "offer", "currency", absent="skip") == {"USD": 1}
    assert N.measure_by(w, "offer", "currency", absent="own group") == {None: 1, "USD": 1}


# ---- what reads each field, at declaration (§6.6) ----
def test_a_plan_lists_who_reads_each_field():
    w = fleet()
    w = S.rule(w, "owner", "kind", "offer", fields={"amount", "note"}, required={"amount"})
    assert N.plan(w, "offer") == {"amount": "unread", "note": "unread"}
    assert refused(N.reads, w, "owner", "big-offers-need-approval", "offer", "amount", effect="gate").code == "binding_unstated"
    w = N.reads(w, "owner", "big-offers-need-approval", "offer", "amount", effect="gate", binds="witness")
    assert N.plan(w, "offer") == {"amount": [("big-offers-need-approval", "gate", "witness")], "note": "unread"}


# ---- a confidential clause may only refuse (§6.5) ----
@pytest.mark.parametrize("effect", ["gate", "consequence", "log"])
def test_a_confidential_clause_may_only_refuse(effect):
    w = fleet()
    assert refused(N.declare_clause, w, "owner", "abuse-threshold", effect, confidential=True).code == "confidential_refuse_only"
    w = N.declare_clause(w, "owner", "abuse-threshold", "refuse", confidential=True)
    assert N.rules_shown(w, "abuse-threshold") == {"name": "abuse-threshold", "grade": "existence"}
    w = N.declare_clause(w, "owner", "green-ci", effect)
    assert N.rules_shown(w, "green-ci")["grade"] == "content"


# ---- §8.1: candidates are found by canonical form ----
def test_a_miss_finds_its_candidate_by_canonical_form():
    w = fleet()
    w = S.rule(w, "owner", "kind", "quote-request", fields={"line"})
    r = refused(N.send_kind, w, "p1", K1, K2, "QUOTE_REQUESTS", {"line": "GL"}, "terms, please")
    assert r.code == "undeclared" and r.details["candidates"] == ["quote-request"]


def missed(roles, names):
    """The code and the nearest values of a take by bo, as `agent/bo`, of a seat of each name, where the owner has
    declared `roles` in their order."""
    w = S.space()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = S.take(w, "bo", "agent", "bo")
    for role in roles:
        w = S.rule(w, "owner", "role", role)
    found = []
    for name in names:
        r = refused(S.take, w, "bo", name, "x", as_seat=("agent", "bo"))
        found.append((r.code, r.details["candidates"]))
    return found


def test_the_nearest_values_of_a_long_name_are_found_with_no_junk():
    """The nearest valid values of a name of 200 characters or more are found as a short name's are, with no junk.

    Scenario: the owner declares a role named `q` and 209 `r`s. bo takes a seat of the role named 209 `r`s and `q`,
    which is not declared. The two names have a block of 209 characters in common, so their ratio is above 0.6 by
    Ratcliff and Obershelp's method, which treats no character as junk, however often it occurs (§8.1).

    Expected behavior:
    - the take is refused `undeclared`, with the declared role as its one nearest value.
    """
    declared = "q" + "r" * 209
    assert missed([declared], ["r" * 209 + "q"]) == [("undeclared", [declared])]


def test_equal_nearest_values_come_in_descending_canonical_form_and_one_form_keeps_its_first_name():
    """Equal nearest values come in descending order of their canonical forms, and one form keeps its first name.

    Scenario: the owner declares, in this order, the roles `desk`, `abcg`, `abce`, `Desk` and `abcf`: `abce`, `abcf`
    and `abcg` are each as near to `abcd` as the others, and `desk` and `Desk` have one canonical form, `Desk` the first
    of the two in the order of names. bo takes a seat of `abcd`, then one of `dsk`, neither declared (§8.1).

    Expected behavior:
    - the take of `abcd` is refused `undeclared`, its nearest values `abcg`, `abcf` and `abce`, in that order;
    - the take of `dsk` is refused `undeclared`, its one nearest value `Desk`.
    """
    assert missed(["desk", "abcg", "abce", "Desk", "abcf"], ["abcd", "dsk"]) == [
        ("undeclared", ["abcg", "abcf", "abce"]), ("undeclared", ["Desk"])]

# SPDX-License-Identifier: Apache-2.0
"""Judged records: a witness's record that carries a belief (specification §6.4).

The plane never asks a model and never reads content. A judge is a party: it holds a seat, and its verdict
is a record over one exact digest. A clause that reads a judged kind keeps three rules: it only narrows,
it starts in `log`, and what silence does is declared. With the judging seat empty, a judged gate is an
approval gate, held by the party that the seat's `vacant` names.
"""
from .holds import acts_as, admitted, apply_due, attends
from .tasks import _open, commit_send, judge_send, read_again, recorded_under
from .world import PLANE

# What a judged kind may never be read for: each of these would confer something, or choose somebody.
CONFERS = {"eligible", "lands", "audience", "order", "closing", "refuse", "kind"}
NARROWS = {"gate", "log", "objective"}
# What a judged clause may aim at: an act that says something. The rest confer, and nothing is conferred on a belief.
SAYS = {"send", "ask", "answer", "post", "promise", "amend", "report"}


def _j(w):
    if not hasattr(w, "judged"):
        w.judged = dict(kinds={}, clauses={}, records={}, waits={}, breaches=[], overrides=0, voided=set())
    return w.judged


# ---- declarations ----
def declare_kind(w, by, kind, statement, planted, role="judge", vacant="reviewer"):
    """A judged kind is a declared name: a statement, and at least one planted case for each side."""
    w = w.clone()
    if not any(e for _, e in planted) or not any(not e for _, e in planted):
        w.refuse("planted_cases_needed")
    _j(w)["kinds"][kind] = dict(statement=statement, planted=list(planted), role=role, vacant=vacant)
    w.entry(by, ("rule", kind))
    return w


def declare_clause(w, by, name, kind, reads_for, accepts, floor=None, wait=60, on_silence="stop", aim="send"):
    """A clause whose condition reads a judged kind. Checked when it is declared.

    `accepts` names each answerer the clause accepts with its own floor, because a floor does not
    travel from one answerer to another. (A plain collection with one `floor` gives each the same.)"""
    w = w.clone()
    if reads_for in CONFERS:
        w.refuse("judged_confers", use=reads_for)            # rule 1: it only narrows
    if reads_for not in NARROWS:
        w.refuse("unknown_effect", use=reads_for)
    if aim not in SAYS and w.sw["judged_never_confers"]:
        w.refuse("judged_confers", use=aim)                  # rule 1: it never gates a take, an assign or a grant
    floors = dict(accepts) if isinstance(accepts, dict) else {a: floor for a in accepts}
    if not floors or any(f is None for f in floors.values()):
        w.refuse("floor_needed")                             # a floor for each answerer, stated by the clause
    _j(w)["clauses"][name] = dict(kind=kind, effect=reads_for, accepts=floors, wait=wait, aim=aim,
                                  on_silence=on_silence, rollout="log")   # rule 2: it starts in `log`
    w.entry(by, ("rule", name))
    return w


def enforce(w, by, name):
    """An amendment raises a clause to `enforce` only when every planted case lies on its expected side."""
    w = w.clone()
    j = _j(w)
    c = j["clauses"][name]
    for answerer, floor in c["accepts"].items():             # for each answerer it accepts, and each planted case
        for digest, expected in j["kinds"][c["kind"]]["planted"]:
            mine = [r for key, r in j["records"].items() if r["kind"] == c["kind"] and r["over"] == digest
                    and r["by"] == answerer and key not in j["voided"]]
            if not mine or (mine[-1]["belief"] >= floor) != expected:
                w.refuse("planted_case_fails", case=digest, answerer=answerer)
    c["rollout"] = "enforce"
    w.entry(by, ("rule", name, "enforce"))
    return w


# ---- who judges ----
def _role_held(w, as_seat, role):
    """The holds of `role` that the seat acted as holds: the link of the act's chain that carries its power (§2, §8.1
    step 4)."""
    return {k for k, b in w.bindings.items() if b["role"] == role and b["holder"] == as_seat}


def _holds_role(w, principal, as_seat, role):
    if not acts_as(w, principal, as_seat):
        w.refuse("not_holder", seat=as_seat)              # §8.1: the seat the act is made as, before any power
    return any(b["live"] and b["role"] == role and b["holder"] == as_seat for b in w.bindings.values())


def _seats_of(w, role):
    return [b["holder"] for b in w.bindings.values() if b["live"] and b["role"] == role]


def _counting(w, c, digest, author=None):
    """The record that counts for a clause over one state: by an accepted answerer, not voided, and
    never by the principal whose act it would let pass (`distinct_from`, specification §6)."""
    j = _j(w)
    best = None
    for key, r in j["records"].items():
        if author is not None and r["witness"] == author:
            continue                                         # nobody judges its own message
        if r["kind"] == c["kind"] and r["over"] == digest and key not in j["voided"]:
            if r["override"] or r["by"] in c["accepts"]:
                # a person's record settles it, and the latest person's word decides; else the latest judge's record
                if best is None or (r["override"], r["rev"]) > (best["override"], best["rev"]):
                    best = r
    return best


def _floor(c, r):
    return 0.5 if r["override"] else c["accepts"][r["by"]]   # a person's belief is 0 or 1


def _passes(w, c, digest, author=None):
    r = _counting(w, c, digest, author)
    return r is not None and r["belief"] >= _floor(c, r)


# ---- the records ----
def record(w, principal, as_seat, kind, digest, belief, by):
    """A judge's record: an act through admission, like any witness's. The plane asked nothing."""
    w = w.clone()
    attends(w, principal, as_seat)                           # §8.1 step 3 before step 4
    j = _j(w)
    apply_due(w, {("principal", principal)} | _role_held(w, as_seat, j["kinds"][kind]["role"]))
    if not _holds_role(w, principal, as_seat, j["kinds"][kind]["role"]):
        w.refuse("no_power")
    if any(w.gated[g]["principal"] == principal and wt["digest"] == digest and w.gated[g]["state"] == "waiting"
           for g, wt in j["waits"].items() if g[0] != "log"):
        w.refuse("not_distinct")                             # §6.4: a record by the act's author's principal
    key = (as_seat, kind, digest, by)                        # one id: one witness, one state, one version of what answered
    old = j["records"].get(key)
    if old is not None:
        if old["belief"] != belief:
            w.refuse("id_conflict")                          # another belief under one id (clause 3)
        return admitted(w)                                   # made again from its own log: nothing new
    w.entry(as_seat, ("witness", kind, digest), belief=belief, by=by)
    j["records"][key] = dict(kind=kind, over=digest, belief=belief, by=by, witness=principal, seat=as_seat,
                             rev=w.rev, override=False)
    _react(w, kind, digest, made=j["records"][key])
    return w


def override(w, principal, as_seat, kind, digest, passes, reason):
    """A record of a second kind, by a party with the power. A person's belief is 0 or 1."""
    w = w.clone()
    attends(w, principal, as_seat)                           # §8.1 step 3 before step 4, and before the reason
    j = _j(w)
    apply_due(w, {("principal", principal)} | _role_held(w, as_seat, j["kinds"][kind]["vacant"]))
    if not reason:
        w.refuse("reason_needed")
    if not _holds_role(w, principal, as_seat, j["kinds"][kind]["vacant"]):
        w.refuse("no_power")
    w.entry(as_seat, ("witness", kind + ":override", digest), belief=1.0 if passes else 0.0, reason=reason)
    j["records"][(as_seat, kind + ":override", digest, "person")] = dict(
        kind=kind, over=digest, belief=1.0 if passes else 0.0, by="person", witness=principal, seat=as_seat,
        rev=w.rev, override=True)
    j["overrides"] += 1
    _react(w, kind, digest, made=j["records"][(as_seat, kind + ":override", digest, "person")])
    return w


# ---- an act under a judged clause ----
def send(w, principal, as_seat, to, content, clause, **kw):
    """A send that a judged clause covers. Every other rule is judged first: the clause only adds a check."""
    w = w.clone()
    if not recorded_under(w, principal, as_seat, kw.get("id")):   # §8.1: a retry first, then the seat, then step 4
        attends(w, principal, as_seat)
    apply_due(w, {("principal", principal)} | {x for x in (kw.get("about"), kw.get("capacity")) if x})
    v = judge_send(w, principal, as_seat, to, content, **kw)
    if "known" in v:
        return admitted(w), commit_send(w, v)
    after = cover(w, v, clause, principal)
    ref = commit_send(w, v)
    after(ref)
    return w, ref


def cover(w, v, clauses, principal):
    """§6.4: the check that the judged clauses in force add to a send they cover, once every other rule was judged.
    Every clause covers it: one in `log` stops nothing; the act waits on each enforced clause that no record yet passes,
    one after the other, and the first that stops it stops it. Returns what follows once the act is committed."""
    j = _j(w)
    clauses = [clauses] if isinstance(clauses, str) else list(clauses)
    digest = v["digest"]
    logs = [n for n in clauses if j["clauses"][n]["rollout"] != "enforce" or j["clauses"][n]["effect"] != "gate"]
    gating = [n for n in clauses if n not in logs and not _passes(w, j["clauses"][n], digest, principal)]
    if gating:
        v["gate"], v["judged_rest"] = ("judged", gating[0]), gating[1:]

    def after(ref):
        for n in logs:                                       # `log`: nothing is stopped
            j["waits"][("log", ref, n)] = dict(clause=n, digest=digest, since=w.now, escalated=True, logged=False)
            _log_if_below(w, n, digest)
        if gating:
            _wait_on(w, ref, gating[0], digest)
    return after


def _wait_on(w, gid, clause, digest):
    """The act waits on one clause: its judges, or `vacant` where the judging role's seat is empty, are served."""
    j = _j(w)
    kind = j["kinds"][j["clauses"][clause]["kind"]]
    judges = _seats_of(w, kind["role"])
    j["waits"][gid] = dict(clause=clause, digest=digest, since=w.now, escalated=not judges)
    w.gated[gid]["gate"] = ("judged", clause)
    for seat in (judges or _seats_of(w, kind["vacant"])):    # an empty seat: its duties fall to `vacant`
        w.serve(seat, "judged-gate", gid)
    _react(w, j["clauses"][clause]["kind"], digest)


def _log_if_below(w, clause, digest):
    j = _j(w)
    c = j["clauses"][clause]
    r = _counting(w, c, digest)
    if r is not None and r["belief"] < _floor(c, r):
        for key, wt in j["waits"].items():
            if key[0] == "log" and wt["clause"] == clause and wt["digest"] == digest and not wt["logged"]:
                wt["logged"] = True
                j["breaches"].append(("log", clause, digest))
                w.entry(PLANE, ("log", clause, digest))


def _pass(w, gid, unjudged=False, due=None):
    g = w.gated[gid]
    j = _j(w)
    while g.get("judged_rest"):                              # §6.4: every clause in force covers the act, in turn
        n = g["judged_rest"].pop(0)
        if not _passes(w, j["clauses"][n], j["waits"][gid]["digest"], g["principal"]):
            _wait_on(w, gid, n, j["waits"][gid]["digest"])
            return
    if not read_again(w, g, gid):                            # §5: its capacity, then repeats, the act itself left out
        return
    g["state"] = "passed"
    w.entry(PLANE, ("pass", gid), unjudged=unjudged, due=due)
    g["took_effect"] = g.get("took_effect", 0) + 1
    _open(w, g)


def _end(w, gid, why, due=None):
    g = w.gated[gid]
    g["state"] = "ended"
    w.entry(PLANE, ("end", gid, why), due=due)
    w.serve(g["as_seat"], "ending", gid)                     # its author is told


def _react(w, kind, digest, made=None):
    """What the records over a digest do for each act waiting on it. `made`: the record just made; a record that does
    not count for the clause (its answerer is not accepted, or it is the act's author's) tells nobody (§6.4)."""
    j = _j(w)
    for key, wt in list(j["waits"].items()):
        if j["waits"].get(key) is not wt:
            continue                                         # the act now waits on another clause
        c = j["clauses"][wt["clause"]]
        if c["kind"] != kind or wt["digest"] != digest:
            continue
        if key[0] == "log":
            _log_if_below(w, wt["clause"], digest)
            continue
        if w.gated[key]["state"] != "waiting":
            continue
        author = w.gated[key]["principal"]
        r = _counting(w, c, digest, author)
        if r is None or (made is not None and r is not made):
            continue
        if _passes(w, c, digest, author):
            _pass(w, key)
        elif r["override"]:
            _end(w, key, "denied")                           # a person said no
        else:
            w.serve(w.gated[key]["as_seat"], "record-below-floor", key)   # §6.4: its author is told of the record
        # a judge's belief below the floor leaves the act gated: it is for an override, or the clock


def due(w):
    """The courier's part: what a witness's silence does, as the plane's own entries (§8.2, step 2)."""
    w = w.clone()
    apply_due(w)
    return w


def on_silence_due(w):
    """§8.2 step 2: a judged clause's `on_silence`, after the expiry of gated acts and before the start of gated tasks."""
    j = _j(w)
    for gid, wt in list(j["waits"].items()):
        if gid[0] == "log" or w.gated[gid]["state"] != "waiting":
            continue
        g = w.gated[gid]
        c = j["clauses"][wt["clause"]]
        if g["deadline"] is not None and w.now >= g["deadline"]:
            _end(w, gid, "expired", due=g["deadline"])
            continue
        if _counting(w, c, wt["digest"], g["principal"]) is not None or w.now < wt["since"] + c["wait"]:
            continue
        how, due = c["on_silence"], wt["since"] + c["wait"]   # §1.1: each reaction says when it fell due
        if how == "escalate" and not wt["escalated"]:
            wt["escalated"], wt["since"] = True, due         # it waits once more, for the same time, from then
            w.entry(PLANE, ("escalate", gid), due=due)
            for seat in _seats_of(w, j["kinds"][c["kind"]]["vacant"]):
                w.serve(seat, "judged-gate", gid)
        elif how == "proceed":
            j["breaches"].append(("unjudged", wt["clause"], wt["digest"]))
            _pass(w, gid, unjudged=True, due=due)
        else:
            _end(w, gid, "silence", due=due)

# SPDX-License-Identifier: Apache-2.0
"""Acting for a person under a grant (specification §2 and §6.3).

A grant passes a power from one party to a named one. An act under it names the grant as its capacity, and its
entry records both: the author, and the grantor it acts for. A grant only narrows and ends with its source.
Who may approve such an act is §6.3's: under a gate that asks a distinct witness the grantor is not distinct
from her delegate, and a gate that wants the grantor's own yes names her as the witness.
"""
from .holds import apply_due
from .tasks import _made, _open, commit_send, judge_send, read_again
from .world import PLANE


def _g(w):
    if not hasattr(w, "powers"):
        w.powers = {}
    return w.powers


NEVER = {"grant", "revoke", "assign", "rule", "amend"}   # §10: no grant made under a grant; §12's declarer's and owner's powers
GRANTABLE = ("answer", "apply", "ask", "attend", "cancel", "post", "refuse", "release", "report", "send", "take",
             "transfer", "witness")                   # §10: every act a grant may name, and no other


def source_of(w, grantor, as_seat):
    """§2: the hold by which the grantor attends the seat the grant is made as (`acts_as`: its own holds, the seat's
    own first, then a covering region); for the owner as no seat, the owner, which no end reaches."""
    if grantor == "owner" and as_seat is None:
        return "owner"
    from .holds import _covers_seat
    mine = [b for b in w.bindings.values() if b["live"] and b["holder"] == grantor and _covers_seat(w, b, as_seat)]
    mine.sort(key=lambda b: (b["region"] != as_seat[1],))
    return mine[0]["id"] if mine else None


def empowers(w, source, act):
    """What a source lets its holder pass on, now, as recorded: the owner, every act a grant may carry; a live hold,
    the acts of a party attending its seat, and `witness` only where its role carries it."""
    if act in NEVER:
        return False
    if source == "owner":
        return True
    b = w.bindings.get(source)
    if b is None or not b["live"]:
        return False
    return act != "witness" or "witness" in w.roles[b["role"]].get("carries", ())


def alive(w, g):
    """§2, §9 clause 9: one representation: a grant is live while it is not revoked and its source is live."""
    return not g["revoked"] and (g["source"] == "owner" or w.bindings[g["source"]]["live"])


def bring_due(w, g):
    """§8.1 step 4, §9 clause 9: the grant's source is brought up to date in the step that uses the grant."""
    if g["source"] != "owner":
        from .holds import _apply_due
        _apply_due(w, {g["source"]})


def confers(w, g, act):
    """What a grant confers at this instant (§10): called after `bring_due`."""
    return alive(w, g) and act in g["acts"] and empowers(w, g["source"], act)


def end_grant(w, gid, why, at=None):
    """§1.1: one form for a grant's end that no act states: the plane's `end <grant> <why>`."""
    w.entry(PLANE, ("end", gid, why), due=at)


def grant(w, grantor, grantee, acts, as_seat=None, capacity=None):
    w = w.clone()
    from .tasks import _in_capacity, _made_as_attended
    if as_seat is not None:                           # §8.1 steps 3, 4, 3 again: a lapse unrecorded is recorded first,
        _made_as_attended(w, grantor, as_seat, *([capacity] if capacity else []))   # the capacity named among them
    if capacity is not None and _g(w).get(capacity, {}).get("grantee") == grantor:
        w.refuse("no_power", power="grant")          # §10: in a grant made to its author; no grant carries `grant`
    if capacity is not None:                          # §2: a live hold of the seat it is made as, or refused; another's
        _in_capacity(w, capacity, as_seat)            # grant, as an id that names nothing (§8.1, "Whose before what")
    if not acts:
        w.refuse("no_change")                         # §8.1: a grant of no act would change nothing
    from .names import nearest
    for act in sorted(acts):
        if act not in GRANTABLE and act not in NEVER:
            w.refuse("undeclared", name=act, candidates=nearest(act, GRANTABLE))   # §10: no act a grant may name
    src = capacity if capacity is not None else source_of(w, grantor, as_seat)   # §10: the capacity it names; else the default
    for act in sorted(acts):
        if not empowers(w, src, act):
            w.refuse("no_power", power=act)          # §6.1, §10: never an act its source does not empower
    gid = _made(w, "gr")                              # §9 clause 3: from the count outside the revision, never twice
    _g(w)[gid] = dict(grantor=grantor, grantee=grantee, acts=set(acts), source=src, revoked=False)
    w.entry(grantor, ("grant", gid, grantee))
    return w, gid


def revoke(w, by, gid, as_seat=None):
    w = w.clone()
    from .holds import apply_due
    apply_due(w, {("principal", by)})                 # §8.1 step 4 for the revoker too, then its seat again
    if as_seat is not None:
        from .holds import attends
        attends(w, by, as_seat)
    if by != _g(w)[gid]["grantor"]:
        w.refuse("no_power")
    bring_due(w, _g(w)[gid])
    if not alive(w, _g(w)[gid]):
        w.refuse("closed")                            # §8.1: an act that would change nothing is refused
    _g(w)[gid]["revoked"] = True
    w.entry(by, ("revoke", gid))
    return w


def check(w, principal, as_seat, gid, act="send"):
    """§10: an act under a grant: its seat first, then the grant, live, given to this principal for this act."""
    from .holds import acts_as, apply_due
    if not acts_as(w, principal, as_seat):
        w.refuse("not_holder", seat=as_seat)
    g = _g(w).get(gid)
    if g is None or g["grantee"] != principal:        # whose before what: a grant not given to it, or none, alike
        w.refuse("not_granted")
    apply_due(w, {("principal", principal), g["source"]} - {"owner"})   # step 4: its source too, once it may see it
    if not acts_as(w, principal, as_seat):
        w.refuse("not_holder", seat=as_seat)
    if not alive(w, g) or not empowers(w, g["source"], act if act in g["acts"] else "send"):
        w.refuse("grant_ended")
    if act not in g["acts"]:
        w.refuse("not_granted")
    return g


def made_for(w, g, gid, entry, ref):
    """§10: an act made under a grant records both its author and for whom; a gated one keeps its grant, read again
    at its pass. The surface calls it after every send under a grant, of whatever form, once `check` admitted it."""
    entry["declared"].append(["for", g["grantor"]])
    if not isinstance(ref, list) and ref in w.gated:
        w.gated[ref].update(for_=g["grantor"], grant=gid)
    return [g["grantor"]]



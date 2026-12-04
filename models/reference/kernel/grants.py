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


def grant(w, grantor, grantee, acts):
    w = w.clone()
    gid = _made(w, "gr")                              # §9 clause 3: from the count outside the revision, never twice
    _g(w)[gid] = dict(grantor=grantor, grantee=grantee, acts=set(acts), live=True)
    w.entry(grantor, ("grant", gid, grantee))
    return w, gid


def revoke(w, by, gid):
    w = w.clone()
    if by != _g(w)[gid]["grantor"]:
        w.refuse("no_power")
    if not _g(w)[gid]["live"]:
        w.refuse("closed")                            # §8.1: an act that would change nothing is refused
    _g(w)[gid]["live"] = False
    w.entry(by, ("revoke", gid))
    return w


def check(w, principal, as_seat, gid, act="send"):
    """§10: an act under a grant: its seat first, then the grant, live, given to this principal for this act."""
    from .holds import acts_as
    if not acts_as(w, principal, as_seat):
        w.refuse("not_holder", seat=as_seat)
    g = _g(w).get(gid)
    if g is None or not g["live"]:
        w.refuse("grant_ended")
    if g["grantee"] != principal or act not in g["acts"]:
        w.refuse("not_granted")
    return g


def made_for(w, g, gid, entry, ref):
    """§10: an act made under a grant records both its author and for whom; a gated one keeps its grant, read again
    at its pass. The surface calls it after every send under a grant, of whatever form, once `check` admitted it."""
    entry["declared"].append(["for", g["grantor"]])
    if not isinstance(ref, list) and ref in w.gated:
        w.gated[ref].update(for_=g["grantor"], grant=gid)


def approve(w, principal, gid, witness="distinct"):
    """A witness's approval over a gated act. `distinct`: neither its author nor the grantor it acts for.
    `grantor`: the grantor's own yes, and nobody else's. At the pass the grant is read again."""
    w = w.clone()
    apply_due(w, {("principal", principal), gid})
    g = w.gated[gid]
    gate = g.get("gate")                              # §8.1: whose before what state (§5: who may see a gated act)
    witnesses = gate[1] if isinstance(gate, tuple) and gate[0] == "approval" else {"owner"}
    if witness == "distinct" and principal in (g["principal"], g.get("for_")):
        w.refuse("not_distinct")
    if witness == "distinct" and principal not in witnesses:
        w.refuse("no_power")                          # §5: the named witnesses, or the owner where none is named
    if witness == "grantor" and principal != g.get("for_"):
        w.refuse("not_the_grantor")
    if g["state"] != "waiting":
        w.refuse("closed", state=g["state"])          # §8.1: nothing to let pass, and P5: once
    w.entry(principal, ("witness", gid, "approved"))
    if g.get("grant") and not _g(w)[g["grant"]]["live"]:
        g["state"] = "ended"
        w.entry(PLANE, ("end", gid, "capacity_gone"))
        return w
    if not read_again(w, g, gid):                     # §5: the repeats guard, the act itself left out
        return w
    g["state"] = "passed"
    w.entry(PLANE, ("pass", gid))
    _open(w, g)
    return w

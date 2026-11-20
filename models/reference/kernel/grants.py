# SPDX-License-Identifier: Apache-2.0
"""Acting for a person under a grant (specification §2 and §6.3).

A grant passes a power from one party to a named one. An act under it names the grant as its capacity, and its
entry records both: the author, and the grantor it acts for. A grant only narrows and ends with its source.
Who may approve such an act is §6.3's: under a gate that asks a distinct witness the grantor is not distinct
from her delegate, and a gate that wants the grantor's own yes names her as the witness.
"""
from .holds import apply_due
from .tasks import _open, commit_send, judge_send
from .world import PLANE


def _g(w):
    if not hasattr(w, "powers"):
        w.powers = {}
    return w.powers


def grant(w, grantor, grantee, acts):
    w = w.clone()
    gid = "gr%d" % (len(_g(w)) + 1)
    _g(w)[gid] = dict(grantor=grantor, grantee=grantee, acts=set(acts), live=True)
    w.entry(grantor, ("grant", gid, grantee))
    return w, gid


def revoke(w, by, gid):
    w = w.clone()
    if by != _g(w)[gid]["grantor"]:
        w.refuse("no_power")
    _g(w)[gid]["live"] = False
    w.entry(by, ("revoke", gid))
    return w


def send_for(w, principal, as_seat, to, content, gid, gate=None, **kw):
    w = w.clone()
    apply_due(w)
    g = _g(w)[gid]
    if not g["live"]:
        w.refuse("grant_ended")
    if g["grantee"] != principal or "send" not in g["acts"]:
        w.refuse("not_granted")
    ref = commit_send(w, judge_send(w, principal, as_seat, to, content, gate=gate, **kw))
    w.entries[-1]["effects"]["for"] = g["grantor"]          # the entry records both: its author, and for whom
    if gate:
        w.gated[ref].update(for_=g["grantor"], grant=gid)
    return w, ref


def approve(w, principal, gid, witness="distinct"):
    """A witness's approval over a gated act. `distinct`: neither its author nor the grantor it acts for.
    `grantor`: the grantor's own yes, and nobody else's. At the pass the grant is read again."""
    w = w.clone()
    apply_due(w)
    g = w.gated[gid]
    if witness == "distinct" and principal in (g["principal"], g.get("for_")):
        w.refuse("not_distinct")
    if witness == "grantor" and principal != g.get("for_"):
        w.refuse("not_the_grantor")
    w.entry(principal, ("witness", gid, "approved"))
    if g.get("grant") and not _g(w)[g["grant"]]["live"]:
        g["state"] = "ended"
        w.entry(PLANE, ("end", gid, "capacity_gone"))
        return w
    g["state"] = "passed"
    w.entry(PLANE, ("pass", gid))
    _open(w, g)
    return w

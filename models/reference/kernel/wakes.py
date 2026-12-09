# SPDX-License-Identifier: Apache-2.0
"""Waking (specification §6.7, and §8.4, rule 7).

A wake is the door's own call: it starts whatever attends an address, so that it takes a turn. Quiet is the
default. A wake is owed only when a send asks for one, or the receiver's card declares that arrivals wake it,
and only if the card says that it may be woken. The plane owns the budget and the fold; the card prices.
"""
from .guards import exact, portion
from .tasks import counted_as, send as _send
from .world import OWNER


DAY, FOLD, PER_DAY, SHARE = 86400, 900, 12, 0.5      # the guard on wakes: 12 a day, a fold of 15 minutes, a half share


def _wk(w):
    if not hasattr(w, "wakes"):
        w.wakes = dict(owed=[], granted=[], estimates=[])
    if not hasattr(w, "receipts"):
        w.receipts = {}
    return w.wakes


def spend_line(w, per_send=None, per_day=None):
    """An owner's line on the estimated cost of waking, on the built-in meters. There is none until one is set."""
    _wk(w)["spend"] = dict(per_send=per_send or {}, per_day=per_day or {})


def _over_spend(w, estimate):
    line = _wk(w).get("spend")
    if not line or not estimate:
        return False
    spent = {}                                        # money is exact: summed and compared as written (§6.2)
    for e, t in _wk(w)["estimates"]:
        if w.now - t < DAY:
            for m, a in e.items():
                spent[m] = spent.get(m, 0) + exact(a)

    def past(m, a):                                   # reaching a line is not passing it
        return ((m in line["per_send"] and exact(a) > exact(line["per_send"][m]))
                or (m in line["per_day"] and spent.get(m, 0) + exact(a) > exact(line["per_day"][m])))
    return any(past(m, a) for m, a in estimate.items())


def decide(w, seat, units, estimate=None):
    """The plane's decision about a wake that is asked or declared: granted, folded or deferred, and why. A wake counts
    against the share of each unit it is counted as: its send's, and, under a grant, its grantor's (§6.7, §10)."""
    k = _wk(w)
    today = [(t, s) for to, t, s in k["granted"] if to == seat and w.now - t < DAY]
    fold, per_day, share = w.counts.get("fold", FOLD), w.counts.get("wakes", PER_DAY), w.counts.get("wake_share", SHARE)
    if any(w.now - t < fold for t, _ in today):
        return dict(decision="folded", why="fold")
    if _over_spend(w, estimate):                       # the estimate is the card's own word, and is shown as such
        return dict(decision="deferred", why="spend", estimate=dict(estimate), source="card")
    if len(today) + 1 > exact(per_day):                # §6.2: the wake counted with itself
        return dict(decision="deferred", why="guard")
    mine = [sum(1 for _, s in today if u in s) for u in units]   # each unit the wake counts as (§10)
    if any(n + 1 > portion(per_day, share) for n in mine):        # §6.2: with itself, exactly
        return dict(decision="deferred", why="share")
    return dict(decision="granted", why=None)


def card(w, principal, bid, wakeable=False, arrivals_wake=False, wake_cost=None, repeat_safe=False, wait=None):
    """What a registration's card says about waking. The card is its author's word."""
    w = w.clone()
    b = w.bindings[bid]
    assert b["principal"] == principal
    b["card"] = dict(wakeable=wakeable, arrivals_wake=arrivals_wake, wake_cost=wake_cost, repeat_safe=repeat_safe,
                     wait=wait)
    return w


def card_of(w, seat):
    for b in w.bindings.values():
        if b["live"] and (b["role"], b["region"]) == seat and "card" in b:
            return b["card"]
    return dict(wakeable=False, arrivals_wake=False, wake_cost=None)


def send(w, principal, as_seat, to, content, wake=False, **kw):
    """A send, with one field that asks for a wake. The message is admitted whatever is decided about the wake."""
    w, ref = _send(w, principal, as_seat, to, content, **kw)
    return decide_after(w, principal, to, ref, wake, kw.get("asserted"))


def decide_after(w, principal, to, ref, wake=False, asserted=None):
    """§8.4 rule 7: what a send that was admitted owes of a wake, decided in its own step; gated, at its pass."""
    kw = {"asserted": asserted}
    if ref is None or isinstance(ref, list) or not (isinstance(to, tuple) and len(to) == 2 and isinstance(to[1], str)):
        return w, ref
    c = card_of(w, to)
    k = _wk(w)
    unit = counted_as(w, principal, kw.get("asserted"))     # a wake counts as the send that asked for it was counted:
    units = [unit] + [f for f in w.__dict__.get("_for", []) if f != unit]   # under a grant, for its grantor too (§10)
    if (wake or c["arrivals_wake"]) and ref in getattr(w, "gated", {}):
        w.gated[ref].update(wake_asked=True, wake_units=units)
        w.receipts[ref] = dict(wake=dict(decision="at the pass", why=None))   # nothing is decided or called while it waits
        return w, ref
    if wake or c["arrivals_wake"]:
        d = decide(w, to, units, c["wake_cost"]) if c["wakeable"] else dict(decision="deferred", why="card")
        if d["decision"] == "granted":
            k["granted"].append((to, w.now, units))
            k["estimates"].append((dict(c["wake_cost"] or {}), w.now))
            k["owed"].append((to, ref))
            k.setdefault("inflight", {})[ref] = dict(seat=to, granted=w.now, n=0, next=w.now)   # §8.4 rule 7: the fold runs from the grant
        w.receipts[ref] = dict(wake=d)               # told with the receipt, at once; the wake itself follows
    return w, ref


def serve_notice(w, seat, fact, subscriber):
    """§8.4 rule 7: a notice that a subscription serves is an arrival. Under `notices_wake` (the text's form; off,
    a notice wakes nothing) the courier decides the wake when it serves the notice, as a reaction of its own (§8.2), records
    it before any call, charges it to the subscriber's own share, and reports it on no act's receipt."""
    w = w.clone()
    w.serve(seat, "notice", fact)
    c = card_of(w, seat)
    k = _wk(w)
    if not w.counts.get("notices_wake", OWNER["notices_wake"]) or not c["arrivals_wake"]:
        return w
    d = decide(w, seat, [subscriber], c["wake_cost"]) if c["wakeable"] else dict(decision="deferred", why="card")
    w.entry("plane", ("wake", seat, fact, d["decision"]))
    if d["decision"] == "granted":
        k["granted"].append((seat, w.now, [subscriber]))
        k["owed"].append((seat, fact))
        k.setdefault("inflight", {})[fact] = dict(seat=seat, granted=w.now, n=0, next=w.now)
    k.setdefault("notice_decisions", {})[fact] = d
    return w


def decide_at_pass(w, g, ref):
    """The wake that a gated send asked for, decided when its task opens, as at the admission of a send."""
    to = g["to"]
    c = card_of(w, to)
    k = _wk(w)
    units = g.get("wake_units", [g["principal"]])
    d = decide(w, to, units, c["wake_cost"]) if c["wakeable"] else dict(decision="deferred", why="card")
    if d["decision"] == "granted":
        k["granted"].append((to, w.now, units))
        k["estimates"].append((dict(c["wake_cost"] or {}), w.now))
        k["owed"].append((to, ref))
        k.setdefault("inflight", {})[ref] = dict(seat=to, granted=w.now, n=0, next=w.now)
    w.receipts[ref] = dict(wake=d)


def owed(w, seat):
    return [ref for to, ref in _wk(w)["owed"] if to == seat]

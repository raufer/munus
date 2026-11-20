# SPDX-License-Identifier: Apache-2.0
"""The machine: ``step(state, event) -> state``. Pure and deterministic.

Time is an input. An event is a tuple whose first item is its kind. A step
never changes the state it was given. ``Disabled`` means the event cannot
happen in that state (a door with nothing handed, a reaction that is not due).
"""
from __future__ import annotations

from . import holding as H
from .admit import admit
from .courier import due, react, run
from .ledger import Act, backup, restart_leases, restore
from .state import State


class Disabled(Exception):
    pass


EVENTS: dict = {}


def on(kind):
    def reg(f):
        EVENTS[kind] = f
        return f
    return reg


def step(s: State, ev: tuple) -> State:
    t = s.clone()
    EVENTS[ev[0]](t, ev)
    return t


def enabled(s: State, ev: tuple) -> bool:
    try:
        step(s, ev)
        return True
    except Disabled:
        return False


def _admitting(t: State, a: Act, prejudged: bool = False):
    """Admit, and keep what a failover would need: the ledger before this step."""
    before = t.ledger() if t.cfg.async_durable else None
    rev = t.rev
    out = admit(t, a, prejudged)
    if before is not None and t.rev != rev:
        t.tail += (before,)
    return out


@on("act")
def _act(t: State, ev):
    a = ev[1]
    out = _admitting(t, a)
    t.last = out
    from .doors import after_take
    after_take(t, a, out)
    if not t.cfg.async_durable or "ack_early" in t.cfg.mutate:
        t.replies[a.p] = out
        if out[0] == "ok":
            t.g_acked |= {(a.p, a.id)}


@on("judge")
def _judge(t: State, ev):
    """C1 off: an act is judged against the state as it is now, and committed later."""
    if t.cfg.C1:
        raise Disabled
    a = ev[1]
    out = admit(t.clone(), a)
    if out[0] == "refused":
        t.last = admit(t, a)
    else:
        t.pending[(a.p, a.id)] = a
        t.last = ("judged",)


@on("commit")
def _commit(t: State, ev):
    a = ev[1]
    if t.cfg.C1 or (a.p, a.id) not in t.pending:
        raise Disabled
    del t.pending[(a.p, a.id)]
    t.last = _admitting(t, a, prejudged=True)
    t.replies[a.p] = t.last


@on("tick")
def _tick(t: State, ev):
    t.time += ev[1] if "time_back" not in t.cfg.mutate else -ev[1]


@on("outage")
def _outage(t: State, ev):
    """The plane admits nothing for ``n`` ticks. Silence then does not count (§5)."""
    alive = [hid for hid, h in t.holds.items() if H.live(t, h)]
    t.time += ev[1]
    if t.cfg.outage_restarts:
        restart_leases(t, alive)


@on("beat")
def _beat(t: State, ev):
    """A heartbeat: a signal. It moves a time and takes no revision."""
    _, p, seat = ev
    for who in (p,) + tuple(h.holder for h in t.holds.values() if h.by == p):
        h = H.held_by(t, who, seat)
        if h is not None and t.decls[h.decl].keepalive:
            H.renew(t, h)
            return
    raise Disabled


@on("react")
def _react(t: State, ev):
    r = ev[1]
    if r not in due(t) and "react_twice" not in t.cfg.mutate:
        raise Disabled
    before = t.ledger() if t.cfg.async_durable else None
    if not react(t, r):
        raise Disabled
    if before is not None:
        t.tail += (before,)


@on("courier")
def _courier(t: State, ev):
    before = t.ledger() if t.cfg.async_durable else None
    if run(t) == 0:
        raise Disabled
    if before is not None:
        t.tail += (before,)


def _show_token(t: State, idx: tuple):
    """Outside the ledger: a resource that keeps the largest token it has seen."""
    hid, gen, decl, key, p, token = t.g_takes[idx[0]]
    if t.cfg.fix_chain_token:
        token = max([token] + [t.g_takes[j][5] for j in idx[1:]])
    m = t.decls[decl].matcher if decl in t.decls else "exact"
    if t.cfg.resource_keeps == "one":
        seen = [v for (dn, _), v in t.resource.items() if dn == decl]
    else:
        seen = [v for (dn, r), v in t.resource.items() if dn == decl and H.overlap(m, r, key)]
    ok = not seen or token >= max(seen)
    if ok:
        t.resource[(decl, key)] = max(token, t.resource.get((decl, key), token))
    t.last = ("resource", ok, idx)
    t.g_presented |= {idx}


@on("present")
def _present(t: State, ev):
    """The maker of take ``i`` shows its token. Further indexes are the takes of
    the seats it acts through (its chain of holds)."""
    idx = tuple(ev[1:])
    if any(i >= len(t.g_takes) for i in idx):
        raise Disabled
    _show_token(t, idx)


@on("token")
def _token(t: State, ev):
    """``("token", p, role, key)``: ``p`` shows the token of its last take of a place.
    ``("token", p, role, key, via_role, via_key)``: ``p`` acts through a seat it holds,
    and shows the token of the last take of the place by that seat."""
    p, role, key = ev[1:4]
    via = len(ev) > 4
    found = [i for i, g in enumerate(t.g_takes) if g[2] == role and g[3] == key
             and (via or g[4] == p)]
    if not found:
        raise Disabled
    idx = [found[-1]]
    if via:
        own = [i for i, g in enumerate(t.g_takes) if g[2] == ev[4] and g[3] == ev[5] and g[4] == p]
        if not own:
            raise Disabled
        idx.append(own[-1])
    _show_token(t, tuple(idx))


@on("backup")
def _backup(t: State, ev):
    backup(t)


@on("restore")
def _restore(t: State, ev):
    from .serving import after_restore

    if t.backup is None:
        raise Disabled
    restore(t, t.backup)
    after_restore(t)


@on("replicate")
def _replicate(t: State, ev):
    """Entries become durable; only now does their author hear ``ok``."""
    if not t.tail:
        raise Disabled
    t.tail = ()
    for (p, id), (_, result) in t.ids.items():
        if result[0] == "ok":
            t.g_acked |= {(p, id)}


@on("failover")
def _failover(t: State, ev):
    """Entries that were not yet durable are lost. C4: the generation advances."""
    from .serving import after_restore

    if not t.tail:
        raise Disabled
    saved = t.tail[0]
    issued = t.issued
    t.put_ledger(saved)
    t.tail = ()
    t.pending = {}
    if t.cfg.C4:
        t.G += 1      # §1.1 says the revision jumps after a restore; it does not say so here
    t.issued = max(issued, t.rev)
    restart_leases(t)
    after_restore(t)

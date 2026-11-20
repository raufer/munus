# SPDX-License-Identifier: Apache-2.0
"""§8.1 admission, in its six steps. Handlers judge without changing state and return either
`("refuse", code, rule, fix, nearest)`, `("gate", waits_for, expires)` or `("ok", apply)`,
where `apply(s, entry)` changes the facts and returns the entry's effects."""
from __future__ import annotations

from dataclasses import dataclass, replace

from . import holds as H
from .ledger import append, digest, lookup, norm, refuse
from .state import State

HANDLERS: dict = {}  # kind -> judge(s, act, args, chain)
NAMED: dict = {}  # kind -> the holds the act names beyond its own chain (step 4)
GATE: list = []  # stage 3 fills this: what to do with a gated act once its entry exists
DUE: list = []  # stage 2 fills this: what is due on the task an act names (step 4)
JUDGES: list = []  # stage 3 fills this: the norms that match (step 5, after the handler)


@dataclass(frozen=True)
class Act:
    principal: str
    seat: str  # the agent's seat it acts as (§2)
    kind: str
    declared: tuple = ()
    id: str = ""
    capacity: str | None = None
    gens: tuple | None = None  # ((hid, generation), ...) as read; None = the client read them now


def act(principal: str, as_seat: str, kind: str, id: str, capacity: str | None = None,
        gens: tuple | None = None, /, **args) -> Act:
    return Act(principal, as_seat, kind, norm(args), id, capacity, gens)


def handler(kind: str):
    def register(fn):
        HANDLERS[kind] = fn
        return fn
    return register


def admit(s: State, a: Act) -> None:
    args, dg = dict(a.declared), digest(a.kind, a.declared, a.capacity)
    # 1. authenticate: the identity seam returned `a.principal`
    # 2. look up the id, before anything else is asked, the author's own hold included
    seen = lookup(s, a.principal, a.seat, a.id)
    if seen is not None:
        if seen.digest == dg:
            s.reply = {"outcome": seen.outcome, "entry": seen, "retry": True}
        else:
            refuse(s, a.principal, "id_reused", "§9.3", "use a new id", entry=seen)
        return
    # 3. resolve: p must attend a, or the act is the take that makes it so
    first = a.kind == "take" and args.get("seat") == a.seat
    chain = H.chain(s, a.principal, a.seat, None)
    if chain is None and not first:
        return refuse(s, a.principal, "not_attending", "§8.1.3", "register first")
    # 4. apply what is due: the author's chain (A29), and what the act names
    named = list(chain or [])
    cap = H.binding(s, a.seat, a.capacity) if a.capacity else None
    named += [cap] if cap else []
    named += NAMED[a.kind](s, a, args) if a.kind in NAMED else []
    if not s.sw.bug("skip_due"):
        H.apply_due(s, named)
        for due in DUE:
            due(s, a, args)
    # 5. judge: the chain must be live, each generation the act names must be current
    chain = H.chain(s, a.principal, a.seat, a.capacity)
    if not s.sw.bug("dead_chain"):
        if chain is None and not (first and a.capacity is None):
            return refuse(s, a.principal, "hold_ended", "§3.3 rule 3", "take again",
                          nearest=tuple(h.hid for h in s.holds.values() if h.ended is None
                                        and h.holder in (a.principal, a.seat)))
        current = {h.hid: h.gen for h in s.holds.values() if h.ended is None}
        for hid, gen in a.gens or ():
            if current.get(hid) != gen:
                return refuse(s, a.principal, "generation_moved", "§3.3 rule 3",
                              "read again", nearest=tuple(sorted(current.items())))
    chain = chain or []
    if a.kind not in HANDLERS:
        return refuse(s, a.principal, "unknown_act", "§7", "the acts are a closed set",
                      nearest=tuple(sorted(HANDLERS)))
    verdict = HANDLERS[a.kind](s, a, args, chain)
    for judge in JUDGES:  # the norms that match, slowest layer first
        verdict = judge(s, a, args, chain, verdict)
    if verdict[0] == "refuse":
        return refuse(s, a.principal, *verdict[1:])
    # 6. commit: the entry, the facts, the measures and the heads, in one step
    stamp = tuple((h.hid, h.gen) for h in chain)
    author = (a.principal, a.seat, a.capacity, stamp)
    if verdict[0] == "gate":
        e = append(s, author, a.kind, a.declared, a.id, dg, "gated")
        for gate in GATE:
            gate(s, a, e, verdict)
        s.reply = {"outcome": "gated", "entry": e, "waits": verdict[1], "expires": verdict[2]}
        return
    e = append(s, author, a.kind, a.declared, a.id, dg, "admitted")
    index = len(s.entries) - 1
    effects = verdict[1](s, e)
    s.entries[index] = e = replace(e, effects=tuple(effects or ()))  # still inside the step
    for h in chain:  # A6: work under a hold is any admitted act made under it
        if s.roles[h.role].lease == "work" and h.ended is None:
            h.last_break = s.time
    s.reply = {"outcome": "admitted", "entry": e}

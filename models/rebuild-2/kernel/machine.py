# SPDX-License-Identifier: Apache-2.0
"""§8.3 projection, §8.4 rule 7 the wake, §10 revoking a principal."""
from __future__ import annotations

from . import holds as H
from . import tasks as K
from .acts_holds import power
from .admit import HANDLERS
from .ledger import react
from .rules import G
from .state import State
from .step import REACTORS

SCOPE = "scope/space"


def seats_of(s: State, principal: str) -> set:
    """The parties a principal reads as: the agent's seats it attends, and the seats those hold."""
    mine = {f"{h.role}/{H.rep(h.region)}" for h in s.holds.values()
            if h.ended is None and h.kind == "registration" and h.holder == principal}
    return mine | {f"{h.role}/{H.rep(h.region)}" for h in s.holds.values()
                   if h.ended is None and h.kind == "binding" and h.holder in mine}


def member(s: State, mine: set) -> bool:
    return any("member" in s.roles[seat.partition("/")[0]].carries for seat in mine)


def read(s: State, principal: str) -> dict:
    """§8.3: a projection as of one revision: the facts whose `parties` or `audience` include
    the reader, each at the reader's grade (existence, envelope, content)."""
    mine, view = seats_of(s, principal), {}
    if not mine:
        return view  # before it registers it reads the clauses that would bind it, and nothing else
    for h in s.holds.values():  # `listed`: the scope, as the directory
        if h.ended is None:
            view[("hold", h.hid)] = "envelope"
    for t in K.T(s).values():
        if {t.address, t.owed_to} & mine:
            view[("task", t.tid)] = "envelope"  # stakeholders always see its envelope
            for mid in [t.msg] + t.joined:
                view[("msg", mid)] = "content"  # a copy's stakeholders may read its message
    for sid, st in s.x.get("sets", {}).items():
        if st["expected"] is not None and (set(st["expected"]) | {st["owed_to"]}) & mine:
            view[("set", sid)] = "envelope"
            for seat, (p, _, mid) in st["answers"].items():  # sealed until the close, but for its author
                view[("msg", mid)] = "content" if p == principal or st["closed"] else "existence"
    for mid, m in K.M(s).items():
        loose = s.sw.bug("leak") or (s.sw.bug("claim_reads") and any(seat.startswith("file/") for seat in mine))
        if m["author"][0] == principal or loose or (m["kind"] == "post" and (m["to"] in mine or (m["to"] == SCOPE and member(s, mine)))):
            view[("msg", mid)] = "content"
    for key, g in G(s).items():  # only its author and those whose record would let it pass
        if g["act"].principal == principal or (g["waits"][0] in ("judged", "witness") and power_seat(s, mine)):
            view[("gated", key)] = "content"
    return view


def power_seat(s: State, mine: set) -> bool:
    return any("witness" in s.roles[seat.partition("/")[0]].carries for seat in mine)


def wake(s: State) -> None:
    """§8.4 rule 7: a wake is owed while anything waits at a door and the seat's budget allows.
    Arrivals close together fold into one wake (§6.7: 12 a day; a fold of 15 minutes)."""
    wakes = s.x.setdefault("wakes", {})
    for seat in owed(s):
        mine = wakes.setdefault(seat, [])
        day = [w for w in mine if s.time - w < s.x.get("day", 1440)]
        if len(day) < s.x.get("wake_limit", 12) and (not mine or s.time - mine[-1] >= s.x.get("fold", 15)):
            if not s.sw.bug("no_wake") and react(s, "wake", f"{seat}:{s.time}", (("seat", seat),), (), s.time):
                mine.append(s.time)


def owed(s: State) -> set:
    return {t.address for t in K.T(s).values() if t.ending is None and t.custodian is None and not t.aside
            and K.is_agent(s, t.address) and K.holders(s, t.address)}


REACTORS.append(wake)
revoke_hold = HANDLERS["revoke"]


def revoke(s: State, a, args: dict, chain: list):
    """§10: `revoke` may name a principal, and an entry: it ends that principal's holds, grants
    and gated acts, returns what it had in hand, drops it from open counts as missing, and voids
    its records since that entry."""
    who = args.get("principal")
    if who is None:
        return revoke_hold(s, a, args, chain)
    if not power(s, chain, "revoke"):
        return ("refuse", "no_power", "§2", "name a seat that carries revoke", ())

    def apply(s: State, e):
        for h in [h for h in s.holds.values() if h.ended is None and h.holder == who]:
            H.end_hold(s, h, "revoked")  # A34: its registrations; a binding is held by a seat and stays
        for t in K.T(s).values():  # returns what it had in hand
            if t.ending is None and t.custodian is not None and t.custodian[0] == who:
                t.custodian, t.source, t.gen = None, None, t.gen + 1
        for g in G(s).values():
            if g["act"].principal == who and g["status"] == "waiting":
                g["status"] = "revoked"
        for st in s.x.get("sets", {}).values():  # dropped from open counts as missing
            if st["closed"] is None:
                st["answers"] = {seat: v for seat, v in st["answers"].items() if v[0] != who}
        for r in s.x.get("records", []):
            if r["principal"] == who and r["rev"] >= (s.gen, args.get("since", 0)):
                r["void"] = True
        return []
    return ("ok", apply)


HANDLERS["revoke"] = revoke

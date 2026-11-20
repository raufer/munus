# SPDX-License-Identifier: Apache-2.0
"""`step(state, event) -> state`: pure. Time and every fault are events."""
from __future__ import annotations

from dataclasses import dataclass

from . import holds as H
from .admit import Act, admit
from .ledger import react
from .state import State

REACTORS: list = []  # later stages add the courier's other reactions
RESTORED: list = []  # later stages add what a restore does to their tables


@dataclass(frozen=True)
class Tick:
    time: int


@dataclass(frozen=True)
class Courier:  # one level-triggered pass; a late courier is the absence of this event
    pass


@dataclass(frozen=True)
class Heartbeat:
    principal: str
    seat: str


@dataclass(frozen=True)
class Outage:
    start: bool


@dataclass(frozen=True)
class Backup:
    pass


@dataclass(frozen=True)
class Restore:  # also a failover that lost entries: the ledger falls back to the last backup
    pass


@dataclass(frozen=True)
class Show:  # the k-th token a runtime was given is shown at the resource
    k: int


def courier(s: State) -> None:
    H.apply_due(s, [h for h in s.holds.values() if h.ended is None])
    s.lapsed = [x for x in s.lapsed if s.time < x[3]]  # a lapsed place is free after its delay
    for reactor in REACTORS:
        reactor(s)


def heartbeat(s: State, ev: Heartbeat) -> None:
    reg = H.registration(s, ev.principal, ev.seat)
    if reg is None:
        s.reply = {"outcome": "refused", "code": "hold_ended"}
        return
    mine = [reg] + [h for h in s.holds.values() if h.ended is None and h.kind == "binding"
                    and h.holder == ev.seat and s.roles[h.role].lease == "presence"]
    H.apply_due(s, mine)  # a signal on a lease that ran out renews nothing (§5)
    for h in mine:
        if h.ended is None:
            h.last_break = s.time
    s.signals[("heartbeat", ev.principal, ev.seat)] = s.time
    s.reply = {"outcome": "ok" if reg.ended is None else "refused"}


def restore(s: State) -> State:
    """§9 clause 4: the generation advances, every earlier hold has ended, time does not run back."""
    old, new = s, s.backup.clone()
    new.sw, new.backup, new.time = old.sw, old.backup, old.time
    new.gen = old.gen if old.sw.bug("restore_gen") else old.gen + 1
    new.resource, new.accepted, new.issued = old.resource, old.accepted, old.issued  # outside the ledger
    new.refusals, new.signals, new.outage = old.refusals, {}, None
    new.x["tokens"] = old.x.get("tokens", [])
    survived = (old.backup.gen, new.rev)
    for h in [h for h in new.holds.values() if h.ended is None]:
        react(new, "end", f"{h.hid}:{h.gen}:g{new.gen}", (("hold", h.hid), ("why", "restore")),
              ((("hold", h.hid), h.gen + 1),), new.time)
        H.end_hold(new, h, "restored")
        new.notices.append((h.holder, ("brief", "restored", survived)))
    for fn in RESTORED:
        fn(new, old)
    return new


def show(s: State, ev: Show) -> None:
    """§3.3 rule 3: a resource keeps the largest token for each region, and compares a token
    with those of the regions that overlap it."""
    held = s.x.get("tokens", [])
    if ev.k >= len(held):
        return
    role, region, token, truth = held[ev.k]
    seen = [t for (r, reg), t in s.resource.items() if r == role and H.overlap(reg, region)]
    ok = all(token >= t for t in seen)
    if ok:
        s.resource[(role, region)] = max(token, s.resource.get((role, region), token))
        s.accepted.append((role, region, token, truth))
    s.reply = {"outcome": "accepted" if ok else "refused", "token": token}


def step(state: State, event) -> State:
    s = state.clone()
    s.reply = {}
    if isinstance(event, Tick):
        s.time = event.time if s.sw.bug("time_back") else max(s.time, event.time)
    elif isinstance(event, Outage):
        if event.start and s.outage is None:
            s.outage = s.time
        elif not event.start and s.outage is not None:
            for h in s.holds.values():  # §5: a lease that had not run out before it starts again
                if h.ended is None and s.roles[h.role].lease and h.last_break + s.roles[h.role].silence > s.outage:
                    h.last_break = s.time
            s.outage = None
    elif isinstance(event, Backup):
        s.backup = None
        s.backup = s.clone()
    elif isinstance(event, Restore):
        return restore(s) if s.backup is not None else s
    elif isinstance(event, Show):
        show(s, event)
    elif s.outage is not None:
        s.reply = {"outcome": "unavailable"}  # nothing is admitted during the interruption
    elif isinstance(event, Act):
        admit(s, event)
    elif isinstance(event, Courier):
        courier(s)
    elif isinstance(event, Heartbeat):
        heartbeat(s, event)
    else:
        from .events2 import other  # stage 2 and later events
        other(s, event)
    return s

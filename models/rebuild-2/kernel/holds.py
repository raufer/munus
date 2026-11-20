# SPDX-License-Identifier: Apache-2.0
"""§3 holds: regions and units, the chain, the token, and the ends that the clock brings."""
from __future__ import annotations

from .ledger import react
from .state import Hold, State

END_HOOKS: list = []  # later stages add what follows the end of a hold (custody returns)


def covers(region: tuple, point) -> bool:
    kind = region[0]
    if kind == "all":
        return True
    if kind == "exact":
        return point == region[1]
    if kind == "prefix":  # by whole segments of a path
        return point == region[1] or str(point).startswith(str(region[1]) + "/")
    return isinstance(point, int) and region[1] <= point < region[2]  # interval


def rep(region: tuple):
    return "*" if region[0] == "all" else region[1]


def overlap(a: tuple, b: tuple) -> bool:
    return covers(a, rep(b)) or covers(b, rep(a))


def live(s: State, role: str) -> list[Hold]:
    return [h for h in s.holds.values() if h.role == role and h.ended is None]


def load(s: State, role: str, point) -> int:
    """Units taken at one seat: live holds that cover it, and lapsed places inside their delay."""
    units = sum(h.units for h in live(s, role) if covers(h.region, point))
    return units + sum(u for (r, reg, u, free_at) in s.lapsed
                       if r == role and covers(reg, point) and s.time < free_at)


def peak(s: State, role: str, region: tuple) -> int:
    """The largest load at any seat of the region: it is reached at a region's own point."""
    points = [rep(region)] + [rep(h.region) for h in live(s, role) if covers(region, rep(h.region))]
    points += [rep(reg) for (r, reg, _, _) in s.lapsed if r == role and covers(region, rep(reg))]
    return max(load(s, role, p) for p in points)


def split(s: State, seat: str) -> tuple:
    """`role/point`. A point is a number only where the role's seats are an interval."""
    role, _, point = seat.partition("/")
    r = s.roles.get(role)
    number = r is not None and r.scope == "interval" and point.lstrip("-").isdigit()
    return role, (int(point) if number else point)


def registration(s: State, principal: str, seat: str) -> Hold | None:
    role, _, point = seat.partition("/")
    for h in live(s, role):
        if h.kind == "registration" and h.holder == principal and covers(h.region, point):
            return h
    return None


def binding(s: State, holder_seat: str, capacity: str) -> Hold | None:
    role, point = split(s, capacity)
    for h in live(s, role):
        if h.kind == "binding" and h.holder == holder_seat and covers(h.region, point):
            return h
    return None


def chain(s: State, principal: str, seat: str, capacity: str | None) -> list[Hold] | None:
    """§2: a chain of holds. A3: principal, its registration, then at most one binding."""
    reg = registration(s, principal, seat)
    if reg is None:
        return None
    if capacity is None:
        return [reg]
    held = binding(s, seat, capacity)
    return None if held is None else [reg, held]


def token(s: State, holds: list[Hold]) -> tuple:
    """§3.3 rule 3: the space's generation and the revision of the latest take in the chain."""
    if s.sw.bug("token_binding_only"):
        return (s.gen, holds[-1].take[1])
    return (s.gen, max(h.take[1] for h in holds))


def due_end(s: State, h: Hold) -> tuple | None:
    """The first end by the clock that has passed: (reason, the time it fell due)."""
    role, ends = s.roles[h.role], []
    if role.lease is not None:
        at = h.last_break + role.silence - (2 if s.sw.bug("early_end") else 0)
        # §5: silence counts only while a renewal could have been admitted
        if s.outage is None or at <= s.outage:
            ends.append((at, "lease"))
    if role.term is not None:
        ends.append((h.first_time + role.term, "term"))
    ends = [(at, why) for (at, why) in ends if at <= s.time]
    return None if not ends else (min(ends)[1], min(ends)[0])


def end_hold(s: State, h: Hold, reason: str, due: int | None = None) -> None:
    """§3.3 rules 4 to 6: the hold ends, its place may stay unavailable, stakeholders are told."""
    h.ended, h.end_time, h.gen = reason, (s.time if due is None else due), h.gen + 1
    role = s.roles[h.role]
    if reason in ("lease", "term") and role.delay:  # A5: a lapse is an end by the clock
        s.lapsed.append((h.role, h.region, h.units, h.end_time + role.delay))
    s.notices.append((h.holder, ("ended", h.hid, reason)))
    for hook in END_HOOKS:
        hook(s, h, reason)


def apply_due(s: State, holds: list[Hold]) -> None:
    """§8.1 step 4: record first any end that has passed, as the plane's own entry."""
    for h in holds:
        due = due_end(s, h) if h.ended is None else None
        if due is not None:
            react(s, "end", f"{h.hid}:{h.gen}", (("hold", h.hid), ("why", due[0])),
                  ((("hold", h.hid), h.gen + 1),), due[1])
            end_hold(s, h, due[0], due[1])


def capture(s: State, principal: str, seat: str) -> None:
    """What a runtime at `seat` is given to show: one token for each binding its seat holds.
    `truth` is the latest take in the chain, kept for the checker of P10."""
    reg = registration(s, principal, seat)
    for b in s.holds.values():
        if reg is not None and b.ended is None and b.kind == "binding" and b.holder == seat:
            truth = (s.gen, max(reg.take[1], b.take[1]))
            s.x.setdefault("tokens", []).append((b.role, b.region, token(s, [reg, b]), truth))

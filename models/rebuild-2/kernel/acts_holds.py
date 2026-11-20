# SPDX-License-Identifier: Apache-2.0
"""§3 the acts on a hold: take, release, hand, revoke, extend, and an offer of a seat."""
from __future__ import annotations

from . import holds as H
from .admit import NAMED, handler
from .state import Hold, Role, State


def target(s: State, args: dict) -> tuple:
    """A seat `role/point`, or a region of one role's seats."""
    if "region" in args:
        return args["role"], tuple(args["region"])
    role, point = H.split(s, args["seat"])
    return role, ("exact", point)


def held(s: State, a, args: dict, chain: list) -> Hold | None:
    if args.get("seat") == a.seat:
        return chain[0] if chain else None
    role, region = target(s, args)
    return next((h for h in H.live(s, role) if h.holder == a.seat and h.region == region), None)


def power(s: State, chain: list, name: str) -> bool:
    """§2: an act that uses a power names the seat it uses; the plane never searches."""
    return len(chain) == 2 and name in s.roles[chain[-1].role].carries


NAMED["take"] = lambda s, a, args: [] if "task" in args else [
    h for h in H.live(s, target(s, args)[0]) if H.overlap(h.region, target(s, args)[1])]


@handler("take")
def take(s: State, a, args: dict, chain: list):
    name, region = target(s, args)
    role, fresh = s.roles.get(name), False
    if role is None:
        if args.get("seat") != a.seat or s.x.get("charter"):
            from .budgets import nearest
            return ("refuse", "undeclared", "§6.6", "declare the role", nearest(name, s.roles))
        # §3.2: with an empty charter the first `register` declares the agent, in one step
        role, fresh = Role(name, eligible=frozenset({a.principal}), lease="presence"), True
    is_reg = role.kind == "agent"
    holder, units, inc = (a.principal if is_reg else a.seat), args.get("units", 1), args.get("incarnation", 0)
    if is_reg and not H.covers(region, a.seat.partition("/")[2]):
        return ("refuse", "not_own_seat", "§2", "a registration is taken as its own seat", ())
    offered = (name, H.rep(region), holder) in s.offers
    if not s.sw.bug("ineligible") and role.eligible is not None and holder not in role.eligible and not offered:
        return ("refuse", "not_eligible", "§3.3 rule 1", "ask to be offered the seat", ())
    mine = [h for h in H.live(s, name) if h.holder == holder and h.region == region]
    if mine and (not is_reg or inc < mine[0].incarnation):  # §3.3: an older incarnation is refused
        return ("refuse", "older_incarnation" if is_reg else "already_held", "§3.3", "stop", ())
    pred = [h for h in H.live(s, name) if h.hand_to == holder and h.region == region]
    used = H.peak(s, name, region) - sum(h.units for h in pred + mine)
    if not s.sw.bug("overfill") and role.hi is not None and used + units > role.hi:
        if role.on_full == "gate":
            return ("gate", ("place", name, region), s.time + args.get("wait", 100))
        return ("refuse", "full", "§3.3 rule 2", "wait for a place", ())

    def change(s: State, e):
        if fresh:
            s.roles[name] = role
        s.issued.append((s.gen, e.rev))
        if mine:  # the same principal supersedes itself: a new generation, the old runtime fenced
            h = mine[0]
            h.gen, h.take, h.incarnation, h.last_break = h.gen + 1, (s.gen, e.rev), inc, s.time
            s.notices.append((holder, ("superseded", h.hid, h.gen)))
            return [(("hold", h.hid), h.gen)]
        h = Hold(s.next_hid, "registration" if is_reg else "binding", name, region, holder, units,
                 1, (s.gen, e.rev), s.time, s.time, inc)
        s.next_hid += 1
        for p in pred:  # a hand ends once the successor has taken, which has what is left of the term
            h.first_time = p.first_time
            H.end_hold(s, p, "handed")
        s.holds[h.hid] = h
        s.x.setdefault("eligible_at_take", {})[h.hid] = role.eligible is None or holder in role.eligible or offered
        s.notices.append((holder, ("holds", h.hid, name, region)))  # rule 6
        return [(("hold", h.hid), 1)] + [(("hold", p.hid), p.gen) for p in pred]
    def apply(s: State, e):
        effects = change(s, e)
        H.capture(s, a.principal, a.seat)  # the runtime is given a token for each claim of its seat
        return effects
    return ("ok", apply)


@handler("release")
def release(s: State, a, args: dict, chain: list):
    h = held(s, a, args, chain)
    if h is None:
        return ("refuse", "not_held", "§3.3 rule 4", "nothing to release", ())
    return ("ok", lambda s, e: (H.end_hold(s, s.holds[h.hid], "released"), [(("hold", h.hid), h.gen)])[1])


@handler("hand")
def hand(s: State, a, args: dict, chain: list):
    h = held(s, a, args, chain)
    if h is None:
        return ("refuse", "not_held", "§3.3 rule 1", "only a holder hands", ())

    def apply(s: State, e):
        s.holds[h.hid].hand_to = args["to"]  # an offer moves nothing until it is taken
        s.notices.append((args["to"], ("offered", h.hid)))
        return []
    return ("ok", apply)


@handler("extend")
def extend(s: State, a, args: dict, chain: list):
    h = held(s, a, args, chain)
    if h is None:
        return ("refuse", "not_held", "§3.2 lease", "nothing to extend", ())
    return ("ok", lambda s, e: (setattr(s.holds[h.hid], "last_break", s.time), [])[1])


@handler("revoke")
def revoke(s: State, a, args: dict, chain: list):
    h = s.holds.get(args.get("hold"))
    if not power(s, chain, "revoke"):
        return ("refuse", "no_power", "§2", "name a seat that carries revoke", ())
    if h is None or h.ended is not None:
        return ("refuse", "no_such_hold", "§3.3 rule 4", "name a live hold", tuple(k for k, v in s.holds.items() if v.ended is None))
    return ("ok", lambda s, e: (H.end_hold(s, s.holds[h.hid], "revoked"), [(("hold", h.hid), h.gen)])[1])


@handler("offer")
def offer(s: State, a, args: dict, chain: list):  # the text names no act for offering a seat
    if not power(s, chain, "offer"):
        return ("refuse", "no_power", "§2", "name a seat that carries offer", ())
    name, region = target(s, args)
    return ("ok", lambda s, e: (s.offers.add((name, H.rep(region), args["to"])), [])[1])

# SPDX-License-Identifier: Apache-2.0
"""Holding, once (§3). One path for every place that can be held.

The functions here receive a declaration (§3.2) and a key, and nothing else
about the thing held. They never learn, and never branch on, what a place is
for. ``tests/test_h1.py`` reads this file to check that.
"""
from __future__ import annotations

from dataclasses import replace

from .state import Decl, Hold, State


# -- how the regions of a resource type match (§3.2) ---------------------
def _interval(key: str) -> tuple:
    room, _, span = key.partition(":")
    lo, _, hi = span.partition("-")
    return room, int(lo), int(hi)


def covers(matcher: str, r: str, q: str) -> bool:
    """Does region ``r`` cover the first point of region ``q``?"""
    if matcher == "prefix":
        return q.startswith(r)
    if matcher == "interval":
        (ra, rlo, rhi), (qa, qlo, _) = _interval(r), _interval(q)
        return ra == qa and rlo <= qlo < rhi
    return r == q


def overlap(matcher: str, r: str, q: str) -> bool:
    return covers(matcher, r, q) or covers(matcher, q, r)


# -- is a hold in effect? -------------------------------------------------
def lease_end(s: State, h: Hold) -> int | None:
    d = s.decls[h.decl]
    if d.lease is None:
        return None
    return s.beats.get(h.hid, h.since) + d.lease


def live(s: State, h: Hold | None) -> bool:
    """In effect now, by the clock, whether or not its end is recorded (§9 cl. 9)."""
    if h is None or h.ended is not None:
        return False
    le = lease_end(s, h)
    if le is not None and s.time >= le:
        return False
    if h.term_end is not None and s.time >= h.term_end:
        return False
    return all(live(s, s.holds.get(x)) for x in h.sources)


def occupies(s: State, h: Hold) -> bool:
    """Does it still keep others out? A lapsed place stays shut for the delay."""
    if h.ended is not None:
        return h.free_at is not None and s.time < h.free_at
    if live(s, h):
        return True
    le = lease_end(s, h)
    if le is not None and s.time >= le:
        return s.time < le + s.decls[h.decl].delay
    return False


def room(s: State, d: Decl, key: str, units: int, skip: int | None = None) -> bool:
    """Do ``units`` more fit at every point that region ``key`` reaches?"""
    if d.places is None:
        return True
    hs = [h for h in s.holds.values()
          if h.decl == d.name and h.hid != skip and occupies(s, h)]
    points = {key} | {h.key for h in hs if covers(d.matcher, key, h.key)}
    return all(
        sum(h.units for h in hs if covers(d.matcher, h.key, q)) + units <= d.places
        for q in points
    )


def held_by(s: State, name: str, seat: str) -> Hold | None:
    """The live hold of ``name`` on the seat written ``<declaration>/<key>``."""
    decl, _, key = seat.partition("/")
    for h in s.holds.values():
        if h.decl == decl and h.key == key and h.holder == name and live(s, h):
            return h
    return None


def offer_for(s: State, place: tuple, taker: str) -> tuple | None:
    """A live offer of this place that names the taker, or a seat the taker holds."""
    o = s.offers.get(place)
    if o is None:
        return None
    to, frm, gen = o
    if frm is not None:
        h = s.holds.get(frm)
        if not live(s, h) or h.gen != gen:
            return None
    if to == taker or held_by(s, taker, to) is not None:
        return o
    return None


def eligible(s: State, d: Decl, taker: str, offer: tuple | None) -> bool:
    if not s.cfg.C7:
        return True
    if d.eligible is None and d.eligible_holders_of is None:
        return True
    if d.eligible is not None and taker in d.eligible:
        return True
    if d.eligible_holders_of is not None and held_by(s, taker, d.eligible_holders_of):
        return True
    return bool(d.offer_confers and offer is not None)


# -- the four things that happen to a hold --------------------------------
def take(s: State, d: Decl, key: str, taker: str, by: str, *, token: tuple,
         units: int = 1, door: str | None = None, sources: tuple = (),
         read_gen: int | None = None, use_offer: bool = False,
         repeat_safe: bool = False, prejudged: bool = False) -> tuple:
    """Rule 1 and rule 2. Returns ``("ok", hold)``, or ``(d.on_full | "refuse", rule)``."""
    place = (d.name, key)
    if d.keys is not None and key not in d.keys:
        return "refuse", "no-such-seat"
    offer = offer_for(s, place, taker) if use_offer else None
    if not eligible(s, d, taker, offer):
        return "refuse", "eligible"
    if not prejudged and read_gen is not None and read_gen != s.place_gen.get(place, 0):
        return "refuse", "stale"
    mine = next((h for h in s.holds.values()
                 if h.decl == d.name and h.key == key and h.holder == taker and live(s, h)), None)
    if mine is not None:
        # a take of a place the taker already holds renews it under a new generation
        h = replace(mine, gen=mine.gen + 1, token=token, door=door or mine.door,
                    by=by, repeat_safe=repeat_safe or mine.repeat_safe,
                    sources=sources or mine.sources)
        if offer is not None:
            s.offers.pop(place, None)
    else:
        if d.entry == "appoint" and offer is None:
            return "refuse", "entry"
        skip = offer[1] if offer is not None else None
        if not prejudged and "no_room" not in s.cfg.mutate:
            if d.cooloff and any(
                x.decl == d.name and x.holder == taker and x.ended is not None
                and overlap(d.matcher, x.key, key) and s.time < x.ended[2] + d.cooloff
                for x in s.holds.values()
            ):
                return "refuse", "cooloff"
            if not room(s, d, key, units, skip):
                return d.on_full, "full"
        if skip is not None:
            end(s, s.holds[skip], "handed", s.time)
        if offer is not None:
            s.offers.pop(place, None)
        h = Hold(hid=s.new_id(), decl=d.name, key=key, holder=taker, gen=1, token=token,
                 units=units, door=door, sources=sources, since=s.time,
                 term_end=None if d.term is None else s.time + d.term,
                 repeat_safe=repeat_safe, by=by)
    s.holds[h.hid] = h
    s.beats[h.hid] = s.time
    s.place_gen[place] = s.place_gen.get(place, 0) + 1
    s.g_takes += ((h.hid, h.gen, d.name, key, by, token),)
    return "ok", h


def renew(s: State, h: Hold) -> None:
    """A lease is moved by its holder, by acting in that capacity (§5)."""
    if live(s, h):
        s.beats[h.hid] = s.time


def end(s: State, h: Hold, way: str, due: int) -> Hold:
    """Rule 4. ``due`` is the time the end fell due; the delay runs from it."""
    d = s.decls[h.decl]
    forced = way == "lapse" or (s.cfg.delay_after == "forced" and way in ("revoked", "source"))
    done = replace(h, ended=(way, s.time, due),
                   free_at=due + d.delay if forced and d.delay else None)
    s.holds[h.hid] = done
    place = (h.decl, h.key)
    s.place_gen[place] = s.place_gen.get(place, 0) + 1
    o = s.offers.get(place)
    if o is not None and o[1] == h.hid:
        del s.offers[place]
    return done


def fence(s: State, h: Hold | None, named_gen: int | None) -> bool:
    """Rule 3: an act under a hold names its generation, and fails once it ended."""
    return live(s, h) and (named_gen is None or named_gen == h.gen)


def due_end(s: State, h: Hold) -> tuple | None:
    """The end that has fallen due and is not recorded: ``(way, time it fell due)``."""
    if h.ended is not None:
        return None
    found = []
    le = lease_end(s, h)
    if le is not None and s.time >= le:
        found.append((le, "lapse"))
    if h.term_end is not None and s.time >= h.term_end:
        found.append((h.term_end, "term"))
    for x in h.sources:
        src = s.holds.get(x)
        if src is None:
            found.append((s.time, "source"))
        elif src.ended is not None:
            found.append((src.ended[2], "source"))
        else:
            sd = due_end(s, src)
            if sd is not None:
                found.append((sd[1], "source"))
    if not found:
        return None
    when, way = min(found)
    return way, when


def token_for(s: State, h: Hold, chain: tuple = ()) -> tuple:
    """What a principal shows outside. ``chain`` is the holds it acts through."""
    if s.cfg.fix_chain_token:
        return max([h.token] + [c.token for c in chain])
    return h.token

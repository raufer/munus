# SPDX-License-Identifier: Apache-2.0
"""Admission (§8.1): one act, six steps, one entry or none."""
from __future__ import annotations

from dataclasses import dataclass, field

from . import holding as H
from .ledger import Act, commit, digest_of, lookup, plane_author, refuse
from .state import PLANE, Decl, Hold, State

OWNER = "owner/-"
DEFAULT_LEASE = 5          # the specification says "set" and gives no number
FIRST = ("take", "open")   # acts a principal may make before it holds any seat
VERBS: dict = {}           # verb -> handler(t, x) -> ("ok",) | ("refuse", rule) | ("gate", waits, expires)
GUARDS: list = []          # lines judged at admission: f(s, a) -> rule | None
NAMES: dict = {}           # verb -> f(s, a) -> the hold ids and task ids the act names
RULE_GATES: list = []      # rules that make an act wait: f(s, a) -> what it waits for | None


def verb(name):
    def reg(f):
        VERBS[name] = f
        return f
    return reg


@dataclass
class Ctx:
    a: Act
    b: Hold | None            # the hold the author acts under
    c: Hold | None            # the capacity it names
    rev: int                  # the revision its entry will take
    prejudged: bool = False   # C1 off: judged earlier, against an older state
    passing: int | None = None  # a gated act at its pass: the revision of its gated entry
    effects: list = field(default_factory=list)
    detail: object = None
    touched: list = field(default_factory=list)   # task ids to look at after the entry
    after: list = field(default_factory=list)     # reactions that are one step with the act

    @property
    def party(self) -> str | None:
        return self.a.cap or self.a.as_seat

    def chain(self) -> tuple:
        return tuple(h for h in (self.b, self.c) if h is not None)


def resolve(s: State, a: Act) -> tuple:
    """Step 1 and the first half of step 5: the chain of holds the act is made through."""
    b = c = None
    if a.as_seat is not None:
        b = H.held_by(s, a.p, a.as_seat)
        if not H.fence(s, b, a.seat_gen):
            return None, None, "resolve"
    elif a.verb not in FIRST:
        return None, None, "resolve"
    if a.cap is not None:
        c = H.held_by(s, a.as_seat, a.cap) if a.as_seat else None
        if c is None:
            return b, None, "capacity"
    return b, c, None


def admit(s: State, a: Act, prejudged: bool = False, passing: int | None = None) -> tuple:
    """Returns ``("ok", token, detail)``, ``("gated", token, waits)`` or ``("refused", rule, detail)``.

    ``s`` is changed in place only when the act is admitted or gated, or when an
    end that had fallen due is recorded first (step 4), or to count a refusal.
    """
    from .courier import apply_due, settle_after   # late: the courier admits through here too

    cfg = s.cfg
    digest = digest_of(a)
    if cfg.fix_id_first and passing is None:
        seen = lookup(s, a.p, a.id, digest)
        if seen is not None:
            return seen
    # 1. authenticate and resolve
    b, c, why = resolve(s, a)
    if passing is not None and not cfg.C2:
        why = None                      # C2 off: at the pass only the epoch is checked
    if why == "resolve":
        return refuse(s, a.p, "resolve")
    # 2. look up the id (C5 off: a guard runs first)
    if not cfg.C5 and passing is None:
        for g in GUARDS:
            rule = g(s, a)
            if rule:
                return refuse(s, a.p, rule)
    if not cfg.fix_id_first and passing is None:
        seen = lookup(s, a.p, a.id, digest)
        if seen is not None:
            return seen
    # 3. complete: the epoch in force is stamped by commit
    # 4. apply what is due, for the facts the act names
    named = set(h.hid for h in (b, c) if h) | set(NAMES.get(a.verb, lambda s, a: ())(s, a))
    apply_due(s, named)
    # 5. judge
    if why == "capacity":
        return refuse(s, a.p, "capacity")
    if not prejudged:
        for g in GUARDS:
            rule = g(s, a)
            if rule:
                return refuse(s, a.p, rule)
    t = s.clone()
    x = Ctx(a, b, c, t.rev + 1, prejudged, passing)
    wait = a.wait or next((w for w in (g(s, a) for g in RULE_GATES) if w), None)
    if wait is not None and passing is None:
        out = ("gate", wait, a.arg("expires", t.time + 10))
    else:
        out = VERBS[a.verb](t, x)
    if out[0] == "refuse":
        return refuse(s, a.p, out[1], out[2] if len(out) > 2 else None)
    from .waiting import void_stale
    void_stale(t, x)
    # 6. commit
    author = (a.p, a.as_seat, b.gen if b else 0, a.cap, c.gen if c else 0)
    if out[0] == "gate":
        e = commit(t, author, a.verb, a.args, a.id, digest, "gated", ())
        t.gated[e.rev] = (a, out[1], out[2], "waiting")
        result = ("gated", (t.G, e.rev), out[1])
    elif passing is not None:
        # the pass is the plane's entry: it names the gated entry and carries its effects
        rid = f"r:pass:{passing}"
        e = commit(t, plane_author(), "pass", (passing,), rid, rid, "applied", tuple(x.effects))
        t.ids[(PLANE, rid)] = (rid, ("ok", (t.G, e.rev), None))
        result = ("ok", (t.G, e.rev), x.detail)
    else:
        e = commit(t, author, a.verb, a.args, a.id, digest, "admitted", tuple(x.effects))
        result = ("ok", (t.G, e.rev), x.detail)
    if passing is None:
        t.ids[(a.p, a.id)] = (digest, result)
    for h in (b, c):
        if h is not None and h.hid in t.holds:
            H.renew(t, t.holds[h.hid])
    from .courier import react
    for r in x.after:
        react(t, r)
    settle_after(t, x.touched)
    s.become(t)
    return result


# -- the rules, and the space itself --------------------------------------
@verb("open")
def v_open(t: State, x: Ctx):
    """The first entry of a space: its owner's seat is declared and taken in one step."""
    if t.entries:
        return "refuse", "opened"
    t.decls["owner"] = Decl("owner", eligible=frozenset({x.a.p}), lease=None)
    out = H.take(t, t.decls["owner"], "-", x.a.p, x.a.p, token=(t.G, x.rev))
    x.effects += [("decl", "owner", 1), ("hold", out[1].hid, 1)]
    return ("ok",)


@verb("rule")
def v_rule(t: State, x: Ctx):
    if x.party != OWNER:
        return "refuse", "power"
    d = x.a.arg("declare")
    t.decls[d.name] = d
    t.charter = True
    t.epoch += 1
    x.effects.append(("decl", d.name, t.epoch))
    return ("ok",)


# -- holding: take, release, hand, revoke (§3.3) --------------------------
def place_of(a: Act) -> tuple:
    return a.arg("role"), a.arg("key", "-")


@verb("take")
def v_take(t: State, x: Ctx):
    from .serving import brief

    a = x.a
    name, key = place_of(a)
    d = t.decls.get(name)
    if d is None:
        if not a.arg("register") or t.charter:
            return "refuse", "undeclared"
        # an empty charter: the first register declares the seat with the defaults of §3.2
        d = Decl(name, eligible=frozenset({a.p}), lease=DEFAULT_LEASE,
                 removable=frozenset({OWNER}))
        t.decls[name] = d
        x.effects.append(("decl", name, 1))
    if d.under:
        taker, sources = a.p, tuple(h.hid for h in x.chain())
        if not sources:
            return "refuse", "resolve"
    else:
        taker, sources = x.party or a.p, ()
    out = H.take(t, d, key, taker, a.p, token=(t.G, x.rev), units=a.arg("units", 1),
                 door=a.arg("door"), sources=sources, read_gen=a.gen,
                 use_offer=bool(a.arg("offer")), repeat_safe=bool(a.arg("safe")),
                 prejudged=x.prejudged)
    if out[0] == "gate":
        return "gate", ("free", name, key), a.arg("expires", t.time + 10)
    if out[0] != "ok":
        return "refuse", out[1]
    h = out[1]
    if not t.cfg.C3:
        # C3 off: the token is the hold's own generation
        h = H.replace(h, token=(0, h.gen))
        t.holds[h.hid] = h
        t.g_takes = t.g_takes[:-1] + (t.g_takes[-1][:5] + (h.token,),)
    x.effects.append(("hold", h.hid, h.gen))
    seat = f"{name}/{key}"
    crossing = [o.hid for o in t.holds.values() if o.decl == name and o.hid != h.hid
                and H.live(t, o) and H.overlap(d.matcher, o.key, key)]
    for o in crossing:   # rule 6: those who relied on it are told
        other = t.holds[o]
        t.served[f"{name}/{other.key}"] = t.served.get(f"{name}/{other.key}", ()) + (
            ("crossing", h.hid),)
    # whatever the plane returns to a holder restates what it holds and until when
    x.detail = ("holds", seat, h.gen, h.token, H.lease_end(t, h), h.term_end,
                tuple(crossing), brief(t, seat, a.p))
    return ("ok",)


def own_hold(t: State, x: Ctx):
    name, key = place_of(x.a)
    seat = f"{name}/{key}"
    for who in (x.party, x.a.p):
        h = H.held_by(t, who, seat) if who else None
        if h is not None:
            return h
    return None


@verb("release")
def v_release(t: State, x: Ctx):
    h = own_hold(t, x)
    if not H.fence(t, h, x.a.gen):
        return "refuse", "fence"
    from .saying import gave_back

    H.end(t, h, "released", t.time)
    gave_back(t, h)
    x.effects.append(("hold", h.hid, "released"))
    return ("ok",)


@verb("hand")
def v_hand(t: State, x: Ctx):
    """An offer to a successor. It moves nothing until it is taken (rule 1)."""
    h = own_hold(t, x)
    if not H.fence(t, h, x.a.gen):
        return "refuse", "fence"
    t.offers[(h.decl, h.key)] = (x.a.arg("to"), h.hid, h.gen)
    x.effects.append(("offer", h.hid, x.a.arg("to")))
    return ("ok",)


@verb("assign")
def v_assign(t: State, x: Ctx):
    """An authority's offer of a seat whose entry is by appointment."""
    name, key = place_of(x.a)
    d = t.decls.get(name)
    if d is None or x.party not in d.removable:
        return "refuse", "power"
    t.offers[(name, key)] = (x.a.arg("to"), None, 0)
    x.effects.append(("offer", name, key, x.a.arg("to")))
    return ("ok",)


@verb("revoke")
def v_revoke(t: State, x: Ctx):
    """By a party with the power, with its ground. It takes effect at its entry."""
    if not x.a.arg("ground"):
        return "refuse", "ground"
    if x.a.arg("hid") is None:
        from .waiting import revoke_more
        return revoke_more(t, x)
    h = t.holds.get(x.a.arg("hid"))
    if h is None or h.ended is not None:
        return "refuse", "fence"
    if x.party not in t.decls[h.decl].removable:
        return "refuse", "power"
    if x.a.gen is not None and x.a.gen != h.gen:
        return "refuse", "stale"
    H.end(t, h, "revoked", t.time)
    x.effects.append(("hold", h.hid, "revoked"))
    return ("ok",)


NAMES["revoke"] = lambda s, a: (a.arg("hid"),) if a.arg("hid") is not None else ()

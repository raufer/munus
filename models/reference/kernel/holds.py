# SPDX-License-Identifier: Apache-2.0
"""Holding a seat: one mechanism, driven only by what a declaration says (specification §3).

No function here is told what a seat is *for*. An agent, a kind of claim and a role differ only
in the declaration that `declare` records. A take asks one thing of it: whether the role's seats are
its keys, which decides whether a principal or a seat holds it (§3.1).
"""
import copy

from .world import PLANE, Refused

DEFAULTS = dict(scope=None, match="exact", places=1, capacity=None, on_full="refuse", eligible="any", lease=None,
                keepalive=True, by_presence=False, term=None, vacant=None, delay=0, cooloff=0, carries_party=False)


def declare(w, name, by, **decl):
    d = dict(DEFAULTS, declared_by=by)
    d.update(decl)
    w.roles[name] = d
    w.entry(by, ("rule", name))
    return w


# ---- regions ----
def overlaps(match, a, b):
    if match == "exact":
        return a == b
    if match == "prefix":
        return a == b or a.startswith(b + "/") or b.startswith(a + "/")
    return a[0] == b[0] and a[1] < b[2] and b[1] < a[2]          # interval: (parent, lo, hi)


def covers(match, region, point):
    if match == "exact":
        return region == point
    if match == "prefix":
        return point == region or point.startswith(region + "/")
    return region[0] == point[0] and region[1] <= point[1] < region[2]


def points(match, region, others):
    if match == "interval":
        return [(region[0], region[1])] + [(o[0], o[1]) for o in others if region[1] <= o[1] < region[2] and o[0] == region[0]]
    return [region] + [o for o in others if overlaps(match, region, o)]


LAPSES = ("lapsed", "expired", "revoked", "generation")   # §3.2: every end that is not the holder's own act


def occupied(w, name):
    """Bindings that still take a place: live ones, and lapsed ones inside their delay."""
    d = w.roles[name]
    out = []
    for b in w.bindings.values():
        if b["role"] != name:
            continue
        if b["live"] or (b["how"] in LAPSES and w.now < b["ended_at"] + d["delay"]):
            out.append(b)
    return out


def depth(w, name, region, units, skip=None):
    """The most holders (or units) at any point of `region`, were this take to land."""
    d = w.roles[name]
    held = [b for b in occupied(w, name) if b["id"] != skip and overlaps(d["match"], b["region"], region)]
    worst = 0
    for p in points(d["match"], region, [b["region"] for b in held]):
        worst = max(worst, units + sum(b["units"] for b in held if covers(d["match"], b["region"], p)))
    return worst, held


def eligible(w, name, principal, holder, offered):
    rule = w.roles[name]["eligible"]
    if rule == "any":
        return True
    if rule == "registrant":
        return principal == w.roles[name]["declared_by"] or offered
    return holder in rule or principal in rule


def attended(w, holder):
    """Is this holder present: a principal always is; a seat is while some principal holds it."""
    if isinstance(holder, str):
        return True
    return any(b["live"] and (b["role"], b["region"]) == holder for b in w.bindings.values())


def party_of(w, scope):
    """Everyone who holds a seat in a scope, but only through a role that carries membership."""
    return {b["holder"] for b in w.bindings.values()
            if b["live"] and b["region"] == scope and w.roles[b["role"]]["carries_party"]}


def holds(w, principal, seat):
    """Does this principal hold this seat, directly?"""
    return any(b["live"] and b["holder"] == principal and (b["role"], b["region"]) == seat for b in w.bindings.values())


def acts_as(w, principal, seat):
    """May this principal act as this seat? Only as a seat that it attends itself: the seat, or a region of its role
    that covers it (specification §2, §3.1). A seat that one of its seats holds is named as a capacity, and is never
    acted as. Every act that names the seat it is made as asks this, and nothing else."""
    for b in w.bindings.values():
        if not (b["live"] and b["holder"] == principal and b["role"] == seat[0]):
            continue
        if b["region"] == seat[1]:
            return True
        if isinstance(b["region"], str) and isinstance(seat[1], str) and covers(w.roles[b["role"]]["match"], b["region"], seat[1]):
            return True
    return False


def chain_since(w, b, principal=None):
    """The revision of the latest take in the chain a principal acts under: the hold itself, and
    that principal's own hold of the seat that holds (specification §3.3, rule 3)."""
    since = b["since"]
    holder = b["holder"]
    if principal is not None and not isinstance(holder, str):
        mine = [x["since"] for x in w.bindings.values()
                if x["holder"] == principal and (x["role"], x["region"]) == holder]
        if mine:
            since = max(since, max(mine))
    return since


def acts_under(w, b, principal=None):
    """Is this principal still acting under this hold: the hold is live, and it attends the seat that holds."""
    if not (b["live"] and b["G"] == w.G):
        return False
    holder = b["holder"]
    if principal is None or isinstance(holder, str):
        return True
    return holds(w, principal, holder)


def _limit(d):
    """The upper end of `places`; a range is (lower, upper) (§3.1)."""
    p = d["capacity"] if d["capacity"] is not None else d["places"]
    return p[1] if isinstance(p, tuple) else p


def vacant(w, seat):
    """§3.1: below the lower end of `places` a seat reads as vacant. A number n is the range 1 to n; `any`, 0 upwards."""
    d = w.roles[seat[0]]
    p = d["places"]
    lower = p[0] if isinstance(p, tuple) else (0 if p is None else 1)
    units = sum(b["units"] for b in w.bindings.values() if b["live"] and b["role"] == seat[0]
                and isinstance(b["region"], str) and isinstance(seat[1], str) and covers(d["match"], b["region"], seat[1]))
    return units < lower


def _of_one_place(w, b):
    """Was this hold taken under one place? The places in force when it began (P1), so a later change to its role
    moves no token (§3.3 rule 3)."""
    return (b["limit"] if "limit" in b else _limit(w.roles[b["role"]])) == 1


def one_place(w, b, principal=None):
    """Does the chain's token order holders: is the hold it acts under of one place (§3.3 rule 3)?"""
    return token(w, b, principal)[1] is not None


def token(w, b, principal=None):
    """§3.3 rule 3: a token orders only what holds of one place order. It is fixed by the latest take among the chain's
    holds of one place; a chain whose hold has more places has no token, and shows none. So the runtimes of a pool
    whose seat holds a hold of one place show one token, and nothing fences among them."""
    if not w.sw["token_is_revision"]:
        return (0, b["gen"])
    if not _of_one_place(w, b):
        return (b["G"], None)                         # the space's generation, marked as ordering nothing
    if not w.sw["chain_token"]:
        return (b["G"], b["since"])
    since = b["since"]
    if principal is not None and not isinstance(b["holder"], str):
        mine = [x["since"] for x in w.bindings.values() if x["holder"] == principal
                and (x["role"], x["region"]) == b["holder"] and _of_one_place(w, x)]
        since = max([since] + mine)
    return (b["G"], since)


# ---- acts ----
def apply_due(w):
    """Record every end that has already passed (specification §8.1, step 4)."""
    for b in list(w.bindings.values()):
        d = w.roles[b["role"]]
        if not b["live"]:
            continue
        if d["by_presence"]:                          # the silence is broken by the holder's own presence
            if not attended(w, b["holder"]):
                end_binding(w, b, "lapsed", PLANE)
        elif d["lease"] is not None and w.now - b["renewed"] > d["lease"]:
            end_binding(w, b, "lapsed", PLANE, at=b["renewed"] + d["lease"])
        elif d["term"] is not None and w.now >= b["began"] + d["term"]:
            end_binding(w, b, "expired", PLANE, at=b["began"] + d["term"])
    from .tasks import tasks_due
    tasks_due(w)


def end_binding(w, b, how, author, at=None):
    b["live"], b["how"], b["ended_at"] = False, how, (w.now if at is None else at)
    w.entry(author, ("end", b["id"], how), due=b["ended_at"])
    from .tasks import return_custody
    return_custody(w, b["id"])                      # what was owed stays at the thing


def _holder_by_scope(w, name, as_seat):
    """§3.1: a principal holds the seats of a role whose seats are its keys (`scope="key"`), and nothing else; any
    other seat is held by the seat its taker acted as, and never by the principal."""
    if (w.roles[name]["scope"] == "key") != (as_seat is None):
        w.refuse("not_eligible", role=name)


def judge_take(w, principal, name, region, as_seat=None, units=1, offered=False, presenting=None):
    d = w.roles[name]
    holder = as_seat or principal
    current = [b for b in w.bindings.values() if b["live"] and b["holder"] == holder and b["role"] == name and b["region"] == region]
    if presenting is not None and current and presenting < current[0]["gen"]:
        w.refuse("superseded", by_generation=current[0]["gen"])   # the old runtime is fenced and told
    if as_seat and not acts_as(w, principal, as_seat):
        w.refuse("not_holder", seat=as_seat)
    _holder_by_scope(w, name, as_seat)
    ok = eligible(w, name, principal, holder, offered)
    if not ok and w.sw["registrant_only"]:
        w.refuse("not_eligible", role=name)
    mine = [b for b in w.bindings.values() if b["live"] and b["holder"] == holder and b["role"] == name and b["region"] == region]
    limit = _limit(d)
    worst, held = depth(w, name, region, units, skip=mine[0]["id"] if mine else None)
    if limit is not None and worst > limit and not mine:     # a take that renews a hold adds no unit (§3.3 rule 2)
        w.refuse("full", holders=sorted(b["holder"] if isinstance(b["holder"], str) else "/".join(map(str, b["holder"])) for b in held))
    return dict(principal=principal, name=name, region=region, holder=holder, units=units, eligible=ok, presenting=presenting, limit=limit,
                renew=mine[0]["id"] if mine else None, crossings=[b["id"] for b in held] if limit is None else [])


def commit_take(w, v):
    name, region = v["name"], v["region"]
    seat_gen = 1 + sum(1 for b in w.bindings.values() if (b["role"], b["region"]) == (name, region))
    e = w.entry(v["holder"], ("take", name, region))
    if v["renew"] and v.get("presenting") is not None and v["presenting"] == w.bindings[v["renew"]]["gen"]:
        w.bindings[v["renew"]]["renewed"] = w.now      # the same runtime, a replica among them: the lease, and nothing else
        return v["renew"]
    if v["renew"] and not isinstance(v["holder"], str):   # §3.3 rule 1: a seat's renewal changes no generation
        w.bindings[v["renew"]]["renewed"] = w.now
        return v["renew"]
    if v["renew"]:                                    # a principal's take that presents no incarnation: a new start (§3.3)
        b = w.bindings[v["renew"]]
        b.update(since=e["rev"], G=w.G, gen=b["gen"] + 1, renewed=w.now, principal=v["principal"])
    else:
        bid = "b%d" % (len(w.bindings) + 1)
        b = dict(id=bid, holder=v["holder"], principal=v["principal"], role=name, region=region, units=v["units"],
                 since=e["rev"], G=w.G, gen=seat_gen, live=True, how=None, ended_at=None, began=w.now,
                 renewed=w.now, eligible=v["eligible"], limit=v.get("limit"), first=e["rev"])
        w.bindings[bid] = b
    if token(w, b)[1] is not None:                    # P10: a take that fixes a token of one place
        w.outside["tokens_issued"].append((token(w, b), True))
    for other in v["crossings"]:                      # an advisory crossing is told to both holders
        w.serve(w.bindings[other]["holder"], "crossing", b["id"])
        w.serve(b["holder"], "crossing", other)
    return b["id"]


def take(w, principal, name, region, **kw):
    """One serialisable step: record what is due, judge, commit."""
    w = w.clone()
    apply_due(w)
    return w, commit_take(w, judge_take(w, principal, name, region, **kw))


def judge(w, key, principal, name, region, **kw):
    """Not serialisable (switch C1 off): the verdict is reached against this state and kept."""
    w = w.clone()
    w.pending[key] = judge_take(w, principal, name, region, **kw)
    return w


def commit(w, key):
    w = w.clone()
    return w, commit_take(w, w.pending.pop(key))


def amend_role(w, by, name, **changes):
    """A change to a role revokes nobody (§3.3). Where `places` shrinks, takes are refused until the count is
    within it. The model has no notice period: what a change does to takes it does at once."""
    w = w.clone()
    if by != w.roles[name]["declared_by"]:
        w.refuse("no_power")
    w.roles[name].update(changes)
    w.entry(by, ("rule", name, "amend"))
    return w


def release(w, principal, bid):
    w = w.clone()
    b = w.bindings[bid]
    if not b["live"] or b["principal"] != principal:
        w.refuse("not_holder")
    end_binding(w, b, "released", b["holder"])
    return w


def revoke(w, by, bid, ground):
    w = w.clone()
    b = w.bindings[bid]
    if by != w.roles[b["role"]]["declared_by"]:       # the model's one power: the declarer may remove
        w.refuse("no_power")
    if b["live"]:
        end_binding(w, b, "revoked", by)              # effective at its entry
    return w


def heartbeat(w, principal, bid):
    """A signal: it moves a time and takes no revision."""
    w = w.clone()
    b = w.bindings[bid]
    if b["live"] and b["principal"] == principal and w.roles[b["role"]]["keepalive"]:
        b["renewed"] = w.now
    return w


def work(w, bid):
    """Any admitted act made under a hold renews its lease."""
    w.bindings[bid]["renewed"] = w.now


def tick(w, n=1):
    w = w.clone()
    w.now += n
    return w


def courier(w):
    w = w.clone()
    apply_due(w)
    return w


def outage(w, n):
    """The plane itself is away for n ticks: silence does not count, and every lease starts again."""
    w = w.clone()
    if w.sw["restart_live_only"]:
        apply_due(w)                                  # what had run out before the interruption ended at its time
    before = w.now
    w.now += n
    for b in w.bindings.values():
        if b["live"]:
            b["renewed"] = w.now
    line = w.counts.get("turn_line", 3600)            # §5: a turn's time, as a lease's silence, starts again after it
    for t in w.__dict__.get("turns", {}).values():
        if t["open"] and before < t["opened"] + line:
            t["opened"] = w.now
    for d in getattr(w, "doors", {}).values():        # §5: a hand outstanding across an interruption is the door's
        for o in d["out"].values():
            o["interrupted"] = True
    if hasattr(w, "wakes"):                           # §8.4 rule 7: a wake's fold that had not ended starts again
        from .wakes import FOLD
        for f in w.wakes.get("inflight", {}).values():
            if before < f["granted"] + FOLD:
                f["granted"] = w.now
    return w


# ---- outside the ledger ----
def effect(w, principal, bid, resource):
    """A resource that keeps the largest token it has seen."""
    w = w.clone()
    b = w.bindings[bid]
    t = token(w, b, principal)
    seen = w.outside["resource_max"].setdefault(resource, dict(G=0, top=None))
    if t[0] < seen["G"]:
        return w, False                               # older than a restore, of either kind
    if t[0] > seen["G"]:
        seen.update(G=t[0], top=None)
    if t[1] is None:                                  # §3.3 rule 3: the mark is accepted where a token of one
        return w, seen["top"] is None or w.counts.get("unordered_mark", "accepted") == "accepted"   # place was seen
    accepted = seen["top"] is None or t >= seen["top"]
    if accepted:
        seen["top"] = t
        mine = (b["G"], chain_since(w, b, principal))        # when this chain of holds was last taken
        later = [e for e in w.outside["effects"] if e["resource"] == resource
                 and (e["bid"], e["principal"]) != (bid, principal) and e["taken_at"] > mine]
        w.outside["effects"].append(dict(bid=bid, principal=principal, resource=resource, token=t, taken_at=mine,
                                         one_place=one_place(w, b, principal),
                                         live=acts_under(w, b, principal), after_later_holder=bool(later)))
    return w, accepted


def backup(w):
    w = w.clone()
    snap = copy.deepcopy({k: v for k, v in w.__dict__.items() if k != "outside"})
    w.outside["backup"] = snap
    return w


def restore(w):
    w = w.clone()
    outside, old_G, now, refusals = w.outside, w.G, w.now, w.refusals
    w.__dict__.update(copy.deepcopy(outside["backup"]))
    w.outside = outside
    w.now = now                                       # the ledger's time never runs back
    w.refusals = refusals                             # §1.1: kept as a signal is, outside the revision
    if w.sw["restore_advances_G"]:
        w.G = old_G + 1
        w.rev = outside["max_rev"]                    # jump past every revision ever issued
        w.cursors = {}                                # every older cursor is refused; its holder gets a brief
        for b in w.bindings.values():                 # and every older token: the hold must be taken again
            if b["live"]:
                b["live"], b["how"], b["ended_at"] = False, "generation", w.now
    return w

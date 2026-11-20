# SPDX-License-Identifier: Apache-2.0
"""Saying and owing (specification §4).

A message is what was said. A task is one address's copy of it: what is owed, with one custodian.
A message about an open task, by one of its two parties, joins that task and opens none.
A send may ask for several copies at a seat, and may carry a line that closes them as one set.
"""
from . import guards as G
from .holds import acts_as, apply_due, work
from .world import PLANE

FINAL = ("attended", "answered", "reported")          # how a custodian's part ends well



def _void_records(w, t, principal):
    """A record stops counting in the step in which its witness's principal takes custody (specification §6)."""
    if not w.sw["distinct_later"]:
        return
    for f in w.evidence:
        if f["kind"] == "record" and f["task"] == t["id"] and f["witness"] == principal:
            f["void"] = True

def _digest(*parts):
    return repr(parts)


def _binding(w, principal, seat):
    """The live hold that covers a seat and under which this principal acts: the seat itself, or a region of its role
    that holds it (§3.1). A hold held by a seat is acted under by whichever principal attends that seat now, and no
    longer by the principal that took it (§3.1: "the next principal to attend that seat acts under it")."""
    from .holds import covers

    def mine(b):
        return b["holder"] == principal or (not isinstance(b["holder"], str) and acts_as(w, principal, b["holder"]))
    for b in w.bindings.values():
        if b["live"] and mine(b) and (b["role"], b["region"]) == seat:
            return b
    for b in w.bindings.values():
        if (b["live"] and mine(b) and b["role"] == seat[0] and isinstance(b["region"], str)
                and isinstance(seat[1], str) and covers(w.roles[b["role"]]["match"], b["region"], seat[1])):
            return b
    return None


def _custodian(t):
    live = [c for c in t["custody"] if c["outcome"] is None]
    return live[0] if live else None


def _party(w, t, principal):
    """Which of a task's two parties is this principal: the party it is owed to, or the one that has it?"""
    if principal == t["sender_principal"]:
        return "sender"
    c = _custodian(t)
    return "custodian" if c and c["principal"] == principal else None


def counted_as(w, principal, asserted=None):
    """What the guards on a rate or a share count an act's author as: its principal, or, where the charter names an
    attribute of identity, the principal together with the value asserted for the act. No value, an empty one
    included, is none. Two principals are never one, whatever is asserted for them."""
    attr = w.counts.get("count_by")
    value = asserted.get(attr) if attr and asserted else None
    return (principal, value) if value not in (None, "") else principal


# ---- send ----
def judge_send(w, principal, as_seat, to, content, id=None, copies=1, line=None, deadline=None, about=None,
               gate=None, capacity=None, default="stop", rest="cancel", reply_by=None, asserted=None, parent=None,
               turn=None, expires=None):
    if not acts_as(w, principal, as_seat):
        w.refuse("not_holder", seat=as_seat)
    sender_key = counted_as(w, principal, asserted)   # a task counts, until it ends, as the act that opened it was counted
    if to[0] not in w.roles:                              # an exact lookup that missed answers with candidates
        import difflib
        w.refuse("undeclared", name=to[0], candidates=difflib.get_close_matches(to[0], sorted(w.roles), n=3, cutoff=0.6))
    if capacity and not w.bindings[capacity]["live"]:
        w.refuse("capacity_ended")                    # an act under a hold that has ended is refused
    digest = _digest(to, content, copies, about)
    known = w.ids.get((as_seat, id)) if id else None
    joins = False                                     # a message joins a task only by one of its parties, to the other
    if about and w.sw["message_kind"] and about in w.tasks and w.tasks[about]["open"]:
        side = _party(w, w.tasks[about], principal)
        other = {"sender": w.tasks[about]["to"], "custodian": w.tasks[about]["sender"]}.get(side)
        joins = side is not None and to == other
    parent = None if joins else _parent(w, principal, as_seat, parent, turn)   # a joined message opens no task

    decided = {}

    def guards():
        if not joins:
            _repeats(w, as_seat, [to], (content, about), retry=bool(known))
        # the rate, the burst and the pair count a joined message as any message (§4.3); an answer counts against nothing
        decided["sent"] = G.message(w, sender_key, principal, as_seat, [to], reach=copies)
        if not joins:                                 # what is open: only a send that opens a task is counted or gated
            positions, why = G.place(w, sender_key, [to] * copies)
            if why:
                w.refuse(why, sender=sender_key, to=to)
            decided["positions"] = positions

    if not w.sw["id_first"]:
        guards()
    if known:
        if known[0] != digest:
            w.refuse("id_conflict", recorded=known[2])    # an author that retries may reword: it is told what landed
        return dict(known=known)
    if w.sw["id_first"]:
        guards()
    if not joins:
        role = w.roles.get(to[0])
        if copies > 1 and (role is None or (role["places"] is not None and role["places"] < copies)):
            w.refuse("more_copies_than_places")       # two copies at a seat with one place could never both be taken
        if line and copies == 1:
            w.refuse("line_over_one_copy")
        _line_within(w, line, copies)
    return dict(principal=principal, as_seat=as_seat, to=to, content=content, id=id, digest=digest, copies=copies,
                line=line, deadline=deadline, about=about, gate=gate, capacity=capacity, default=default, rest=rest,
                reply_by=reply_by, joins=joins, sender_key=sender_key, cause=parent, expires=expires, turn=turn,
                **decided)


def _registration(w, principal, seat):
    """The registration a principal acts under at a seat: its own, or, at a seat that parties hold, its registration of
    the agent's seat that holds it (§4.6: a turn belongs to the registration that pulls it)."""
    b = _binding(w, principal, seat)
    if b is not None and not isinstance(b["holder"], str):
        b = _binding(w, principal, b["holder"])
    return b


def _open_turns(w, reg, seat):
    line = w.counts.get("turn_line", 3600)
    return [k for k, tu in w.__dict__.get("turns", {}).items() if k[0] == (reg["id"], reg["gen"]) and tu["open"]
            and w.now < tu["opened"] + line and tu.get("seat") == seat]


def _parent(w, principal, as_seat, parent, turn, budget=False):
    """The task a send is made under, for its budget and the guard on hops (§1.5, §6.7, §10). The text's form
    (`turn`): a send made in a turn names it, which only the registration that pulled it may (§4.6); its parent is the
    task that turn fetched, whether or not its author still holds it; where it fetched several the send names which;
    a send in a turn that has ended is refused, as a pull is; a send that names no turn has no parent. A budget is
    drawn only on a parent its author still holds, acting as the seat that holds it. A form the text does not take
    (`named`): the send names its parent."""
    if w.counts.get("parent_by", "turn") == "turn":
        reg = _registration(w, principal, as_seat)
        form = w.counts.get("turn_while_open", "say")    # §10: `say` is the text's; `free` and `required` are not
        if turn == "none":                               # the act says that it is under no turn: no parent
            if parent is not None:
                w.refuse("parent_without_turn", task=parent)
            if form == "required" and reg is not None and _open_turns(w, reg, as_seat):
                w.refuse("turn_unnamed", open=_open_turns(w, reg, as_seat))
            return None
        if turn is None:
            if parent is not None:
                w.refuse("parent_without_turn", task=parent)   # a parent comes from a turn, and from nothing else
            if form in ("say", "required") and reg is not None and _open_turns(w, reg, as_seat):
                w.refuse("turn_unnamed", open=_open_turns(w, reg, as_seat),   # the fix names both ways
                         fix=["name one of the open turns"] + (["say turn: none"] if form == "say" else []))
            return None
        key = ((reg["id"], reg["gen"]), turn) if reg else None
        tu = w.__dict__.get("turns", {}).get(key)
        if tu is None:
            w.refuse("no_such_turn", turn=turn)           # a turn's name is the registration's that pulled it
        if not tu["open"] or w.now >= tu["opened"] + w.counts.get("turn_line", 3600):
            w.refuse("turn_ended", turn=turn)
        fetched = [x for x in tu.get("fetched", []) if x in w.tasks]
        if parent is not None and parent not in fetched:
            w.refuse("not_fetched", task=parent)
        if parent is None and len(fetched) > 1:
            w.refuse("parent_unnamed", fetched=fetched)   # the send says which
        parent = parent if parent is not None else (fetched[0] if fetched else None)
        if parent is None:
            return None
        if budget:
            _holds_parent(w, principal, as_seat, parent)
        hops = w.counts.get("hops")
        if hops is not None and _depth(w, parent) + 1 > hops:
            w.refuse("hops", limit=hops)
        return parent
    if parent is None:
        return None
    _holds_parent(w, principal, as_seat, parent)
    hops = w.counts.get("hops")
    if hops is not None and _depth(w, parent) + 1 > hops:
        w.refuse("hops", limit=hops)
    return parent


def _holds_parent(w, principal, as_seat, parent):
    t = w.tasks[parent]
    c = _custodian(t)
    held_by = w.bindings[c["binding"]]["holder"] if c else None
    seat = t["to"] if c is None or isinstance(held_by, str) else held_by
    if not t["open"] or c is None or c["principal"] != principal or as_seat != seat:
        w.refuse("not_custodian", task=parent)        # the runtime that took it, acting as the seat that holds it


def _depth(w, tid):
    n, t = 1, w.tasks.get(tid)
    while t is not None and t.get("cause"):
        n, t = n + 1, w.tasks.get(t["cause"])
    return n


def _line_within(w, line, n):
    """§4.7: a line whose number is above the copies, or above the expected set, could never be crossed."""
    k = line.get("n") if isinstance(line, dict) else None
    if isinstance(k, int) and k > n:
        w.refuse("line_past_copies", n=k, of=n)


def _repeats(w, as_seat, tos, digest, retry=False):
    """The same message, from the same seat to the same address, sent within 24 hours and still unattended: refused."""
    window = w.counts.get("repeats", G.DAY)
    for t in w.tasks.values():
        if (t["open"] and t["sender"] == as_seat and t["to"] in tos and t.get("repeat_key") == digest
                and not t["attended"] and t["opened"] > w.now - window):
            if retry:
                w.outside["retry_refused"] = True     # a retry refused though its first attempt landed
            w.refuse("repeat", task=t["id"])
    for gid, g in getattr(w, "gated", {}).items():    # §6.7: a send that waits at its gate counts from its admission
        tos_g = g["to"] if isinstance(g["to"], tuple) and g["to"] and isinstance(g["to"][0], tuple) else (g["to"],)
        if (g["state"] == "waiting" and g["as_seat"] == as_seat and set(tos_g) & set(tos)
                and (g["content"], g["about"]) == digest and g.get("admitted_at", 0) > w.now - window):
            w.refuse("repeat", gated=gid)


def commit_send(w, v):
    if "known" in v:
        return v["known"][2]
    G.count(w, v.get("sent"))                         # counted when admitted, gated or not
    if v["gate"]:                                     # gated: recorded, and not in effect
        gid = "g%d" % (len(w.gated) + 1)
        w.entry(v["as_seat"], ("send", v["to"]), outcome="gated", waits=v["gate"])
        # §5: at the time its author stated, or else at the deadline it carries, or else after 24 hours
        w.gated[gid] = dict(v, id_=gid, state="waiting", expires=v["expires"] if v.get("expires") is not None
                            else v["deadline"] if v["deadline"] is not None else w.now + 86400,
                            admitted_at=w.now, task_deadline=_deadline(w, v["deadline"]))   # §4.2: from admission
        if v["id"]:                                   # §9 clause 3: a gated act is remembered from its admission
            w.ids[(v["as_seat"], v["id"])] = (v["digest"], "gated", gid)
        return gid
    if v["joins"]:
        return _join(w, v)
    return _open(w, v)


def _say(w, author, to, about, content):
    """Record what was said, once."""
    if not w.sw["message_kind"]:
        return None
    mid = "m%d" % (len(w.messages) + 1)
    w.messages[mid] = dict(author=author, to=to, about=about, content=content)
    return mid


TASK_DEADLINE = 14 * 86400                             # §4.2: a task's deadline where its kind states none, fourteen days


def _deadline(w, deadline):
    return deadline if deadline is not None else w.now + w.counts.get("task_deadline", TASK_DEADLINE)


def _new_task(w, v, to, message, parent=None, gated=None):
    tid = "t%d" % (len(w.outside["task_ids"].get("_n", [])) + 1)
    w.outside["task_ids"].setdefault("_n", []).append(tid)
    task = dict(id=tid, to=to, sender=v["as_seat"], sender_principal=v["principal"], thread=v["about"] or tid,
                about=v["about"], parent=parent, places=1, deadline=v.get("task_deadline") or _deadline(w, v["deadline"]), open=True, ending=None, by=None,
                custody=[], hands={}, attended=False, closes=0, content_digest=v["digest"], capacity=v["capacity"],
                paused=None, joined=[], answers={}, counted_at_close=None,
                opened=w.now, first_deadline=v.get("task_deadline") or _deadline(w, v["deadline"]), paused_total=0, ended_at=None,
                repeat_key=(v["content"], v["about"]),
                sender_key=v.get("sender_key", v["principal"]), gated=gated, cause=v.get("cause"),
                turn_claim=v.get("turn"))                 # §10: what the act said of its turn, a field an owner's rule may read
    if message is not None:
        task["message"] = message
    else:
        task["content"] = v["content"]
    w.tasks[tid] = task
    w.counts[("open", to)] = w.counts.get(("open", to), 0) + 1
    if not gated:
        w.serve(to, "task", tid)                      # a gated task is served when it starts (guards.start_gated)
    else:
        w.entry(PLANE, ("gated", tid, gated))
    return tid


def _open(w, v, seats=None):
    """One entry: the message, a task at each address, and a set where a line closes them together."""
    seats = seats or [v["to"]] * v["copies"]
    positions = v.get("positions")
    if v.get("id_"):
        w.outside.setdefault("passes", []).append((w.G, v["id_"]))   # P5 holds within one generation of the space
    if v.get("id_") or positions is None:             # at a gated act's pass, every measure is read again (§5)
        positions, why = G.place(w, v["sender_key"], seats)
        if why:
            v["state"] = "ended"                      # a line that refuses fails at the pass: the act ends, and its
            w.entry(PLANE, ("end", v["id_"], why))    # author is told
            w.serve(v["as_seat"], "ending", v["id_"])
            return None
    w.entry(v["as_seat"], ("send", v["to"]), **({"selection": v["selection"]} if v.get("selection") else {}))
    mid = _say(w, v["as_seat"], v["to"], v["about"], v["content"])
    sid = None
    if v["line"]:
        sid = "s%d" % (len(w.sets) + 1)
        w.sets[sid] = dict(id=sid, sender=v["as_seat"], sender_principal=v["principal"], message=mid, copies=[],
                           line=v["line"], expected=None, default=v["default"], rest=v["rest"], deadline=v.get("task_deadline") or _deadline(w, v["deadline"]),
                           open=True, ending=None, by=None, answers={}, late=[], closes=0, counted_at_close=None,
                           opened_at=w.now)
    tids = [_new_task(w, v, to, mid, parent=sid, gated=why) for to, why in zip(seats, positions)]
    if v.get("id_") and v["id_"] in getattr(w, "meters", {}).get("budgets", {}):
        held = w.meters["budgets"].pop(v["id_"])      # §1.5: at the pass each task carries the budget drawn at admission
        for tid in tids:
            w.meters["budgets"][tid] = dict(parent=held["parent"], amounts=dict(held.get("each", held["amounts"])),
                                            source=dict(held.get("source", {})))
    if sid:
        w.sets[sid]["copies"] = tids
    ref = sid or tids[0]
    if v.get("id_") and v.get("wake_asked"):          # §8.4 rule 7: a wake asked on a gated send is decided at its pass
        from .wakes import decide_at_pass
        decide_at_pass(w, v, ref)
    if v["id"]:
        w.ids[(v["as_seat"], v["id"])] = (v["digest"], "task", ref)
        w.outside["task_ids"].setdefault((v["as_seat"], v["id"]), []).append(ref)
    if v["capacity"]:
        work(w, v["capacity"])
    w.outside["took_effect"].append(dict(act="send", task=ref, capacity_live=(not v["capacity"]) or w.bindings[v["capacity"]]["live"]))
    return ref if (sid or len(tids) == 1) else tids


def _join(w, v):
    """A message about an open task, by one of its two parties: it opens no task."""
    t = w.tasks[v["about"]]
    side = _party(w, t, v["principal"])
    w.entry(v["as_seat"], ("send", "about", t["id"]))
    if side == "custodian":
        _acted(w, t, v["principal"])
    mid = _say(w, v["as_seat"], None, t["id"], v["content"])
    t["joined"].append(mid)
    if side == "custodian":
        c = _custodian(t)
        c["taken_on"], t["attended"] = True, True     # the addressee's first message about a task lays the debt
        work(w, c["binding"])
        w.serve(t["sender"], "joined", mid)
        if v["reply_by"] is not None:                 # a question back: the task's own clock stops
            at = t["paused"]["at"] if t["paused"] else w.now   # a later question replaces the time to reply by
            room = None
            if w.sw["pause_bounded"] and t["first_deadline"] is not None:
                room = (t["first_deadline"] - t["opened"]) - t["paused_total"]
            if room is None:
                t["paused"] = dict(at=at, until=v["reply_by"])
            elif room > 0:
                t["paused"] = dict(at=at, until=min(v["reply_by"], at + room))
            # past its own length a question is a message, and stops no clock
    else:
        w.serve(t["to"], "joined", mid)
        _resume(w, t)                                 # the sender's reply ends the pause
    return mid


def _resume(w, t, at=None):
    if t["paused"]:
        at = w.now if at is None else at
        if t["deadline"] is not None:
            t["deadline"] += at - t["paused"]["at"]   # the time was the sender's
        t["paused_total"] += at - t["paused"]["at"]
        t["paused"] = None


def send(w, principal, as_seat, to, content, **kw):
    w = w.clone()
    apply_due(w)
    return w, commit_send(w, judge_send(w, principal, as_seat, to, content, **kw))


def count_by(w, by, attr):
    """The space names the attribute of identity that its guards count by. It never reaches `distinct_from`."""
    w.counts["count_by"] = attr
    w.entry(by, ("rule", "count_by", attr))


SELECTION_CAP = 10000                                  # the default line on a selection's size (§6.7); an owner's limit sets another


def selection_digest(seats):
    return "sel:%d" % hash(tuple(seats))


_UNREAD = object()


def send_each(w, principal, as_seat, seats, content, line=None, deadline=None, default="stop", rest="cancel", asserted=None,
              counted=False, turn=None, parent=None, fixed=_UNREAD, budget=None):
    """One message, and a task at each address of a selection: an explicit list, frozen by digest, applied as exactly that."""
    w = w.clone()
    apply_due(w)
    if not acts_as(w, principal, as_seat):
        w.refuse("not_holder", seat=as_seat)
    if len(set(seats)) != len(seats):
        w.refuse("selection_repeats")                    # a selection is a set of seats
    cap = w.counts.get("selection_cap", SELECTION_CAP)
    if len(seats) > cap:
        w.refuse("selection_cap", cap=cap, size=len(seats))   # refused whole: no part of a selection is sent
    if line:
        _line_within(w, line, len(seats))
    # §10: a send to a selection opens tasks, so its turn is read as any such act's; a plan's apply does not read it again
    cause, said = (_parent(w, principal, as_seat, parent, turn), turn) if fixed is _UNREAD else fixed
    unit = counted_as(w, principal, asserted)
    _repeats(w, as_seat, list(seats), (content, None))
    sent = G.message(w, unit, principal, as_seat, list(seats), again=counted)   # each address; a plan's apply reads again
    positions, why = G.place(w, unit, list(seats))           # each address's cap and share; refused whole past one
    if why:
        w.refuse(why, sender=unit)
    v = dict(selection=selection_digest(seats), principal=principal, as_seat=as_seat, to=tuple(seats), content=content, id=None, digest=_digest(seats, content),
             copies=len(seats), line=line, deadline=deadline, about=None, gate=None, capacity=None, default=default,
             rest=rest, reply_by=None, joins=False, sender_key=unit, positions=positions, cause=cause, turn=said)
    G.count(w, sent)
    drawn = None
    if budget:                                        # §1.5: each task carries it; the send draws their sum, or nothing
        from .meters import draw
        drawn = draw(w, cause, budget, len(seats))
    out = _open(w, v, seats=list(seats))
    if budget:
        from .meters import give
        give(w, out if isinstance(out, list) else (w.sets[out]["copies"] if out in w.sets else [out]), budget, drawn)
    return w, out


def _carries_no_budget(w, budget):
    """§1.5: an ask carries no budget. It opens only its set, its members answer under their seats and get no tasks,
    so nothing of it holds a custody under which a cost could be recorded."""
    if budget:
        w.refuse("not_custodian", budget=dict(budget))


def ask(w, principal, as_seat, to, content, expected, line, deadline=None, default="stop", asserted=None,
        escalation=None, turn=None, budget=None):
    """An ask: no copies. Each member is told, any member may answer, and a line closes it."""
    w = w.clone()
    apply_due(w)
    if not acts_as(w, principal, as_seat):
        w.refuse("not_holder", seat=as_seat)
    _carries_no_budget(w, budget)
    _line_within(w, line, len(expected))
    cause = _parent(w, principal, as_seat, None, turn)   # §10: any act that opens a task takes its parent so
    G.count(w, G.message(w, counted_as(w, principal, asserted), principal, as_seat, [to], reach=len(expected)))   # once for each member
    w.entry(as_seat, ("ask", to))
    mid = _say(w, as_seat, to, None, content)
    sid = "s%d" % (len(w.sets) + 1)
    w.sets[sid] = dict(id=sid, sender=as_seat, sender_principal=principal, message=mid, copies=[], line=line,
                       expected=list(expected), default=default, rest="cancel", deadline=_deadline(w, deadline), open=True,
                       escalation=list(escalation or []), opened_at=w.now, cause=cause,
                       ending=None, by=None, answers={}, late=[], closes=0, counted_at_close=None)
    w.serve(to, "ask", sid)
    return w, sid


def judge(w, key, principal, as_seat, to, content, **kw):
    w = w.clone()
    w.pending[key] = judge_send(w, principal, as_seat, to, content, **kw)
    return w


def commit(w, key):
    w = w.clone()
    return w, commit_send(w, w.pending.pop(key))


def post(w, principal, as_seat, audience, content, asserted=None):
    w = w.clone()
    if not acts_as(w, principal, as_seat):
        w.refuse("not_holder", seat=as_seat)
    G.count(w, G.message(w, counted_as(w, principal, asserted), principal, as_seat, []))   # the rate; a post has no pair
    e = w.entry(as_seat, ("post",))
    fact = dict(kind="post", author=as_seat, audience=set(audience), content=content, rev=e["rev"], id="p%d" % e["rev"])
    (w.messages.__setitem__(fact["id"], fact) if w.sw["message_kind"] else w.evidence.append(fact))
    return w, fact["id"]


# ---- custody ----
def hand(w, tid, principal):
    """The plane records `handed`, and then calls the door."""
    w = w.clone()
    t = w.tasks[tid]
    t["hands"][principal] = t["hands"].get(principal, 0) + 1
    w.entry(PLANE, ("hand", tid, principal))
    return w


def take_task(w, principal, tid, via="door"):
    """A take moves custody. At a door it lays no duty. An agent's own take is a taking on."""
    w = w.clone()
    apply_due(w)
    t = w.tasks[tid]
    b = _binding(w, principal, t["to"])
    t["noes"], t["round"] = {}, set()                 # §8.4 rule 2: a take ends the round of hands and its noes
    if not t["open"]:
        w.refuse("closed", ending=t["ending"])
    if t.get("gated"):
        w.refuse("gated", line=t["gated"])            # it has not started (§4.5)
    if b is None:
        w.refuse("not_holder", seat=t["to"])
    c = _custodian(t)
    if c and c["principal"] == principal:
        return w                                       # a repeated hand: taken once
    if c:
        w.refuse("taken", by=c["principal"])
    if w.sw["own_act_only"] and not isinstance(b["holder"], str) and via == "door":
        w.refuse("own_act_only")                       # only a registration has a door: at a seat that parties hold,
                                                       # a task is taken by a holder's own act
    _one_copy_each(w, t, principal)
    w.entry(t["to"], ("take", tid, principal))
    t["custody"].append(dict(principal=principal, binding=b["id"], shown=False, taken_on=(via == "agent"), outcome=None))
    _void_records(w, t, principal)
    if via == "agent":
        t["attended"] = True
    work(w, b["id"])
    return w


def _acted(w, t, principal):
    """The custodian's own act on the task (§4.5: `answer`, `refuse`, `release`, a report, a message about it), kept
    with the registration it was made under, so that only the turn's own runtime finishes a turn for the task."""
    b = _registration(w, principal, t["to"])
    if b is not None:
        t.setdefault("acts", []).append(dict(rev=w.rev, time=w.now, reg=(b["id"], b["gen"])))


def _one_copy_each(w, t, principal):
    """One principal takes one copy of what was said, however the take lands."""
    for other in w.tasks.values():
        if other["id"] != t["id"] and other.get("message") is not None and other.get("message") == t.get("message") \
                and other["to"] == t["to"] and principal in [x["principal"] for x in other["custody"] if x["outcome"] in (None, "closed") + FINAL]:
            w.refuse("one_copy_each")


def show(w, principal, tid):
    """A signal: a turn opened with the task in it."""
    w = w.clone()
    c = _custodian(w.tasks[tid])
    if c and c["principal"] == principal:
        c["shown"] = True
    return w


def end_turn(w, principal, tid):
    """A turn that showed the task ran to its end. Unless the agent did something, attention completes it."""
    w = w.clone()
    t = w.tasks[tid]
    c = _custodian(t)
    if c and c["principal"] == principal and c["shown"] and not c["taken_on"]:
        c["outcome"] = "attended"
        w.entry(t["to"], ("complete", tid, "attention"))
        t["attended"] = True
        _end(w, t, "completed", "attention", PLANE)
    return w


def take_on(w, principal, tid):
    """The seat's own act on the task: a report on it."""
    w = w.clone()
    t = w.tasks[tid]
    c = _custodian(t)
    if c and c["principal"] == principal:
        c["taken_on"], t["attended"] = True, True
        w.entry(t["to"], ("report", tid))
        _acted(w, t, principal)
        work(w, c["binding"])
    return w


def answer(w, principal, ref, kind="answer", as_seat=None):
    """The reply that discharges: it ends a task, or counts in an ask."""
    w = w.clone()
    apply_due(w)
    if ref in w.sets:
        return _answer_ask(w, principal, w.sets[ref], kind, as_seat)
    t = w.tasks[ref]
    if not t["open"]:                                  # late: recorded as evidence, and counts for nothing
        w.entry(t["to"], ("answer", ref, "late"))
        (w.sets[t["parent"]]["late"] if t["parent"] else t.setdefault("late", [])).append(principal)
        return w
    c = _custodian(t)
    if t.get("gated"):
        w.refuse("gated", line=t["gated"])
    if not c or c["principal"] != principal:           # an act by a holder on a task handed to it lands the take
        b = _binding(w, principal, t["to"])
        if b is None or c:
            w.refuse("not_custodian")
        _one_copy_each(w, t, principal)
        t["custody"].append(dict(principal=principal, binding=b["id"], shown=True, taken_on=False, outcome=None))
        _void_records(w, t, principal)
        c = t["custody"][-1]
    w.entry(t["to"], ("answer", ref, kind))
    _acted(w, t, principal)
    c["outcome"] = "answered"
    t["attended"] = True
    mid = _say(w, t["to"], t["sender"], ref, kind)
    if mid is None:
        w.evidence.append(dict(kind="answer", task=ref, author=principal, id="a%d" % w.rev, audience={t["sender"]}))
    else:
        w.messages[mid].update(id=mid, audience={t["sender"]}, kind="answer")
    _end(w, t, "completed", "answer", PLANE)
    return w


def _answer_ask(w, principal, s, kind, as_seat=None):
    if s["expected"] is None:
        w.refuse("answer_a_copy")                      # a set of copies is answered on a copy
    member = principal in s["expected"] or (as_seat in s["expected"] and acts_as(w, principal, as_seat))
    if not member:
        w.refuse("not_asked")
    if not s["open"]:
        w.entry(s["sender"], ("answer", s["id"], "late"))
        s["late"].append(principal)
        return w
    w.entry(principal, ("answer", s["id"], kind))
    s["answers"][principal] = kind                     # a later answer replaces the earlier one, until the close
    _set_progress(w, s)
    return w


def complete(w, principal, tid):
    """A completion report on work that was taken on."""
    w = w.clone()
    apply_due(w)
    t = w.tasks[tid]
    c = _custodian(t)
    if not t["open"]:                                  # the set closed first: recorded, and counts for nothing
        w.entry(t["to"], ("complete", tid, "late"))
        return w
    if c and c["principal"] == principal and c["taken_on"]:
        c["outcome"] = "reported"
        w.entry(t["to"], ("complete", tid, "report"))
        _acted(w, t, principal)
        _end(w, t, "completed", "report", PLANE)
    return w


def release_task(w, principal, tid):
    w = w.clone()
    t = w.tasks[tid]
    c = _custodian(t)
    if c and c["principal"] == principal:
        c["outcome"] = "released"                      # the task is back at its seat, with the plane
        w.entry(t["to"], ("release", tid))
        _acted(w, t, principal)
    return w


def refuse_task(w, principal, tid, reason="declined"):
    w = w.clone()
    t = w.tasks[tid]
    c = _custodian(t)
    b = _binding(w, principal, t["to"])
    at_its_own_seat = b is not None and isinstance(b["holder"], str)   # an agent's seat: the refusal lands the take
    if t["open"] and not t.get("gated") and ((c and c["principal"] == principal) or (not c and at_its_own_seat)):
        _end(w, t, "refused", reason, t["to"])
    return w


def cancel(w, principal, ref):
    """By the party it is owed to. Cancelling a set ends every copy."""
    w = w.clone()
    thing = w.sets.get(ref) or w.tasks[ref]
    if principal != thing["sender_principal"]:
        w.refuse("not_owed")
    if ref not in w.sets and thing.get("parent"):
        w.refuse("cancel_the_root", set=thing["parent"])   # a copy under a line is owed to the plane, which holds the set
    if ref in w.sets:
        if thing["open"]:
            _close_set(w, thing, "canceled", None, thing["sender"])
    elif thing["open"]:
        _end(w, thing, "canceled", None, thing["sender"])
    return w


def return_custody(w, bid):
    """Custody's source is the binding it was taken under: when that ends, the task returns to the seat."""
    for t in w.tasks.values():
        c = _custodian(t)
        if c and c["binding"] == bid:
            c["outcome"] = "returned"


def tasks_due(w):
    for gid, g in w.gated.items():                     # a gated act that never passed ends at its expiry
        if g["state"] == "waiting" and g.get("expires") is not None and w.now >= g["expires"]:
            g["state"] = "expired"
            w.entry(PLANE, ("end", gid, "expired"), due=g["expires"])
            w.serve(g["as_seat"], "ending", gid)       # its author is told (§5)
    for t in w.tasks.values():
        if t["open"] and t["paused"] and w.now >= t["paused"]["until"]:
            _resume(w, t, at=t["paused"]["until"])     # the question's own deadline passed: the clock runs again
        if t["open"] and not t["paused"] and t["deadline"] is not None and w.now >= t["deadline"] and not t["parent"]:
            _end(w, t, "expired", None, PLANE, due=t["deadline"])
    for s in list(w.sets.values()):
        if s["open"] and s["deadline"] is not None and w.now >= s["deadline"]:
            _close_set(w, s, "expired", s["default"], PLANE, due=s["deadline"])
    for t in w.tasks.values():                         # a detached copy never outlives the set's deadline
        s = w.sets.get(t["parent"]) if t["parent"] else None
        if (t["open"] and s is not None and not s["open"] and w.sw["detach_deadline"]
                and s["deadline"] is not None and w.now >= s["deadline"]):
            _end(w, t, "expired", None, PLANE, due=s["deadline"], tell=False)
    G.start_gated(w)


# ---- endings ----
def _end(w, t, ending, by, author, due=None, tell=True):
    t["open"], t["ending"], t["by"] = False, ending, by
    t["closes"] += 1
    t["ended_at"] = w.now
    c = _custodian(t)
    if c:
        c["outcome"] = "closed"
    w.counts[("open", t["to"])] = w.counts.get(("open", t["to"]), 1) - 1
    w.entry(author, ("end", t["id"], ending), due=due)
    w.outside.setdefault("endings", []).append((w.G, t["id"]))   # P4 holds within one generation of the space
    _serve_ending(w, t)
    s = w.sets.get(t["parent"]) if t["parent"] else None
    if s is not None and tell and s["open"]:
        _set_progress(w, s)                           # under a line the sender is told one ending: the set's
    if hasattr(w, "meters"):                          # §1.5: a child's ending moves its costs into its parent's used
        from .meters import settle
        settle(w)


def _serve_ending(w, t):
    """The ending is served to the party the task is owed to, in the step that records it: its sender; or, for a copy
    under a line, the set, which the plane holds (§4.7)."""
    w.serve(("set", t["parent"]) if t["parent"] else t["sender"], "ending", t["id"])


def _threshold(s):
    n = s["line"].get("n", "all")
    size = len(s["expected"]) if s["expected"] is not None else len(s["copies"])
    return {"all": size, "majority": size // 2 + 1, "none": float("inf")}.get(n, n)


def _results(w, s):
    """What counts towards a set's line, by distinct principal."""
    if s["expected"] is not None:
        return dict(s["answers"])
    out = {}
    apart = w.sw["line_distinct_at_a_seat"] and len({w.tasks[c]["to"] for c in s["copies"]}) > 1
    for tid in s["copies"]:
        t = w.tasks[tid]
        if t["ending"] == "completed" and t["by"] in ("answer", "report"):
            who = [c["principal"] for c in t["custody"] if c["outcome"] in ("closed",) + FINAL]
            # §4.7: at one seat a line counts distinct principals; across addresses, each address
            out[(t["to"], who[-1]) if apart else who[-1]] = t["by"]
    return out


def _set_progress(w, s):
    if s["open"] and len(_results(w, s)) >= _threshold(s):
        _close_set(w, s, "completed", "line", PLANE)
    elif s["open"] and s["copies"] and all(not w.tasks[t]["open"] for t in s["copies"]):
        if s["line"].get("n") == "none":
            return                                      # `none` closes on no number: the set runs to its deadline
        if w.sw["unmet_ends_refused"]:
            s["reason"] = "failed"                      # every copy ended and the line was never met
            _close_set(w, s, "refused", s["default"], PLANE)
        else:
            _close_set(w, s, "expired", s["default"], PLANE)


def _close_set(w, s, ending, by, author, due=None):
    s["open"], s["ending"], s["by"] = False, ending, by
    s["closes"] += 1
    s["ended_at"] = w.now
    s["counted_at_close"] = _results(w, s)
    w.entry(author, ("close", s["id"], ending), due=due)
    w.outside.setdefault("closings", []).append((w.G, s["id"]))   # P6 holds within one generation of the space
    if s["rest"] == "cancel" or ending == "canceled":
        for tid in s["copies"]:
            if w.tasks[tid]["open"]:
                _end(w, w.tasks[tid], "canceled", "set_closed", PLANE, tell=False)
    w.serve(s["sender"], "ending", s["id"])
    _defaults(w, s, ending)


def _defaults(w, s, ending):
    """§4.7: an act gated on a set passes when the set completes; when it ends `refused` or `expired`, its default
    says what follows: `proceed` passes the act, `stop` ends it, `escalate` puts the same ask to the next party of
    the ask's escalation, with the same length of deadline, and the act waits on that. For copies, `escalate` is `stop`."""
    for gid, g in list(w.gated.items()):
        if g["state"] != "waiting" or g.get("gate") != ("set", s["id"]):
            continue
        rule = "proceed" if ending == "completed" else s["default"]
        if rule == "escalate" and s.get("escalation"):
            nid = "s%d" % (len(w.sets) + 1)
            length = s["deadline"] - s.get("opened_at", w.now) if s["deadline"] is not None else None
            w.sets[nid] = dict(s, id=nid, expected=[s["escalation"][0]], escalation=s["escalation"][1:], open=True,
                               ending=None, by=None, answers={}, late=[], closes=0, counted_at_close=None,
                               deadline=w.now + length if length is not None else None, opened_at=w.now)
            w.entry(PLANE, ("ask", "escalate", nid))
            g["gate"] = ("set", nid)
        elif rule == "proceed":
            g["state"] = "passed"
            w.entry(PLANE, ("pass", gid))
            _open(w, g)
        else:
            g["state"] = "ended"
            w.entry(PLANE, ("end", gid, "stop"))
            w.serve(g["as_seat"], "ending", gid)


def amend(w, principal, tid, deadline):
    """§7: by the party a task is owed to. A later deadline asks less, and holds at once with a new generation; an
    earlier one asks more, and is an offer that the custodian takes or leaves."""
    w = w.clone()
    t = w.tasks[tid]
    if principal != t["sender_principal"] or not t["open"]:
        w.refuse("not_owed")
    w.entry(t["sender"], ("amend", tid, deadline))
    if deadline >= t["deadline"]:
        t["deadline"], t["gen"] = deadline, t.get("gen", 1) + 1
    else:
        t["offer"] = deadline
    return w


def take_amend(w, principal, tid):
    w = w.clone()
    t = w.tasks[tid]
    c = _custodian(t)
    if c is None or c["principal"] != principal or "offer" not in t:
        w.refuse("no_offer")
    t["deadline"], t["gen"] = t.pop("offer"), t.get("gen", 1) + 1
    w.entry(t["to"], ("take", tid, "amend"))
    return w


def retire(w, tid):
    """A closed task leaves storage. Its id and its ending stay, or (switch off) go with it."""
    w = w.clone()
    w.tasks.pop(tid)
    for key, val in list(w.ids.items()):
        if val[2] == tid and not w.sw["id_forever"]:
            del w.ids[key]
    return w


# ---- a plan and its apply (specification §5) ----
def add_to_ask(w, principal, sid, members, asserted=None):
    """§4.7: the asker adds to the expected set until the close; each member added counts against the rate then."""
    w = w.clone()
    s = w.sets[sid]
    if principal != s["sender_principal"] or not s["open"]:
        w.refuse("not_owed")
    G.count(w, G.message(w, counted_as(w, principal, asserted), principal, s["sender"], [s["sender"]], reach=len(members)))
    s["expected"] += list(members)
    w.entry(s["sender"], ("ask", "add", sid))
    return w


def plan_send(w, principal, as_seat, seats, content, turn=None, parent=None, budget=None, expires=None):
    """A send to a selection, recorded as a plan: an entry that is not in effect. Its answer holds the plan's digest,
    how many tasks it would open, the selection's digest and the epoch it was made against. Each address is
    decided when the plan passes, not when it is made."""
    w = w.clone()
    if not acts_as(w, principal, as_seat):
        w.refuse("not_holder", seat=as_seat)
    cause = _parent(w, principal, as_seat, parent, turn)   # §5, §10: read when the plan is made, and not at its pass
    epoch = getattr(w, "names", {}).get("epoch", 1)
    digest = "sha:%d" % hash((as_seat, tuple(seats), content, epoch))
    G.count(w, G.message(w, counted_as(w, principal, None), principal, as_seat, list(seats)))   # counted when made
    drawn = None
    if budget:                                        # §1.5: a plan draws when it is made, as it is counted then
        from .meters import draw
        drawn = draw(w, cause, budget, len(seats))
    w.entry(as_seat, ("send", "plan"), outcome="gated", waits="apply", plan=digest)
    gid = "g%d" % (len(w.gated) + 1)                  # a plan is a gated act: it waits, and may expire (§5)
    w.gated[gid] = dict(id_=gid, state="waiting", kind="plan", as_seat=as_seat, principal=principal, to=tuple(seats),
                        content=content, about=None, admitted_at=w.now, capacity=None,
                        expires=expires if expires is not None else w.now + 86400)
    if budget:
        from .meters import hold
        hold(w, gid, budget, drawn, len(seats))
    w.__dict__.setdefault("plans", {})[(as_seat, digest)] = dict(principal=principal, seats=list(seats), content=content,
                                                                cause=cause, turn=turn, task_deadline=_deadline(w, None),
                                                                gid=gid, budget=budget)
    return w, dict(plan=digest, count=len(seats), epoch=epoch, selection=selection_digest(seats))


def apply_plan(w, principal, as_seat, digest):
    """The author's own `apply` of exactly that digest."""
    p = getattr(w, "plans", {}).get((as_seat, digest))
    if p is None or p["principal"] != principal:
        w.refuse("plan_digest", digest=digest)
    w = w.clone()
    apply_due(w)
    g = w.gated.get(p.get("gid"))
    if g is not None and g["state"] != "waiting":
        w.refuse("plan_ended", state=g["state"])     # expired or ended: what it held was released
    if g is not None:
        g["state"] = "passing"                        # its own pass is no repeat of it
    w, tids = send_each(w, principal, as_seat, p["seats"], p["content"], counted=True, fixed=(p["cause"], p["turn"]),
                        deadline=p["task_deadline"])            # §4.2: counted from the plan's admission
    if g is not None:
        w.gated[p["gid"]]["state"] = "passed"
        held = getattr(w, "meters", {}).get("budgets", {}).pop(p["gid"], None)
        if held is not None:                           # §1.5: each task carries what the plan drew; nothing drawn again
            for tid in (tids if isinstance(tids, list) else [tids]):
                w.meters["budgets"][tid] = dict(parent=held["parent"], amounts=dict(held["each"]),
                                                source=dict(held["source"]))
    w.plans.pop((as_seat, digest))
    return w, tids

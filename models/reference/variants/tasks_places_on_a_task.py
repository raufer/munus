# SPDX-License-Identifier: Apache-2.0
"""Saying and owing: the message, the task, custody, attention, places and a closing line (specification §4)."""
from .holds import apply_due, holds, work
from .world import PLANE

FINAL = ("attended", "answered", "reported")          # outcomes of a custodian that count as its part ended


def _digest(*parts):
    return repr(parts)


def _holder_binding(w, principal, seat):
    for b in w.bindings.values():
        if b["live"] and b["principal"] == principal and (b["role"], b["region"]) == seat:
            return b
    return None


# ---- send ----
def judge_send(w, principal, as_seat, to, content, id=None, takers=1, line=None, deadline=None, about=None,
               gate=None, capacity=None, expected=None, default=None):
    if not holds(w, principal, as_seat):
        w.refuse("not_holder", seat=as_seat)
    if capacity and not w.bindings[capacity]["live"]:
        w.refuse("capacity_ended")                    # an act under a hold that has ended is refused
    digest = _digest(to, content, takers, about)
    known = w.ids.get((as_seat, id)) if id else None

    def guards():
        for t in w.tasks.values():                    # the repeats guard: the same message, still unattended
            if t["open"] and t["sender"] == as_seat and t["to"] == to and t["content_digest"] == digest and not t["attended"]:
                if known:
                    w.outside["retry_refused"] = True  # a retry refused though its first attempt landed
                w.refuse("repeat", task=t["id"])
        cap = w.counts.get("cap")
        if cap is not None and not about and w.counts.get(("open", to), 0) >= cap:
            w.refuse("cap", open=w.counts[("open", to)])

    if not w.sw["id_first"]:
        guards()
    if known:
        if known[0] != digest:
            w.refuse("id_conflict")
        return dict(known=known)
    if w.sw["id_first"]:
        guards()
    return dict(principal=principal, as_seat=as_seat, to=to, content=content, id=id, digest=digest, takers=takers,
                line=line or {"kind": "all"}, deadline=deadline, about=about, gate=gate, capacity=capacity,
                expected=expected, default=default)


def commit_send(w, v):
    if "known" in v:
        return v["known"][2]
    if v["gate"]:                                     # gated: recorded, and not in effect
        gid = "g%d" % (len(w.gated) + 1)
        w.entry(v["as_seat"], ("send", v["to"]), outcome="gated", waits=v["gate"])
        w.gated[gid] = dict(v, id_=gid, state="waiting")
        return gid
    return _open_task(w, v)


def _open_task(w, v, message=None):
    tid = "t%d" % (len(w.outside["task_ids"].get("_n", [])) + 1)
    w.outside["task_ids"].setdefault("_n", []).append(tid)
    e = w.entry(v["as_seat"], ("send", v["to"]))
    task = dict(id=tid, to=v["to"], sender=v["as_seat"], sender_principal=v["principal"], thread=v["about"] or tid,
                about=v["about"], places=v["takers"], line=v["line"], expected=v["expected"], default=v["default"],
                deadline=v["deadline"], open=True, ending=None, by=None, custody=[], answers={}, late=[], hands={},
                attended=False, closes=0, counted_at_close=None, content_digest=v["digest"], rev=e["rev"],
                capacity=v["capacity"])
    if w.sw["message_kind"]:
        mid = message
        if mid is None:
            mid = "m%d" % (len(w.messages) + 1)
            w.messages[mid] = dict(author=v["as_seat"], to=v["to"], about=v["about"], content=v["content"])
        task["message"] = mid
    else:
        task["content"] = v["content"]
    w.tasks[tid] = task
    w.counts[("open", v["to"])] = w.counts.get(("open", v["to"]), 0) + 1
    if v["id"]:
        w.ids[(v["as_seat"], v["id"])] = (v["digest"], "task", tid)
        w.outside["task_ids"].setdefault((v["as_seat"], v["id"]), []).append(tid)
    if v["capacity"]:
        work(w, v["capacity"])
    w.outside["took_effect"].append(dict(act="send", task=tid, capacity_live=(not v["capacity"]) or w.bindings[v["capacity"]]["live"]))
    w.serve(v["to"], "task", tid)
    return tid


def send(w, principal, as_seat, to, content, **kw):
    w = w.clone()
    apply_due(w)
    return w, commit_send(w, judge_send(w, principal, as_seat, to, content, **kw))


def send_each(w, principal, as_seat, seats, content):
    """One message, and a task for each seat of a selection."""
    w = w.clone()
    apply_due(w)
    mid, tids = None, []
    for to in seats:
        v = judge_send(w, principal, as_seat, to, content)
        tid = _open_task(w, v, message=mid)
        mid = w.tasks[tid].get("message")
        tids.append(tid)
    return w, tids


def judge(w, key, principal, as_seat, to, content, **kw):
    w = w.clone()
    w.pending[key] = judge_send(w, principal, as_seat, to, content, **kw)
    return w


def commit(w, key):
    w = w.clone()
    return w, commit_send(w, w.pending.pop(key))


def post(w, principal, as_seat, audience, content):
    w = w.clone()
    e = w.entry(as_seat, ("post",))
    fact = dict(kind="post", author=as_seat, audience=set(audience), content=content, rev=e["rev"], id="p%d" % e["rev"])
    (w.messages.__setitem__(fact["id"], fact) if w.sw["message_kind"] else w.evidence.append(fact))
    return w, fact["id"]


# ---- custody ----
def _active(task):
    return [c for c in task["custody"] if c["outcome"] is None]


def hand(w, tid, principal):
    """The plane records `handed`, and then calls the door."""
    w = w.clone()
    t = w.tasks[tid]
    t["hands"][principal] = t["hands"].get(principal, 0) + 1
    w.entry(PLANE, ("hand", tid, principal))
    return w


def take_task(w, principal, tid, via="door"):
    """A take moves custody. Through a door it lays no duty; an agent's own take is a taking on."""
    w = w.clone()
    apply_due(w)
    t = w.tasks[tid]
    b = _holder_binding(w, principal, t["to"])
    if not t["open"]:
        w.refuse("closed", ending=t["ending"])
    if b is None:
        w.refuse("not_holder", seat=t["to"])
    if any(c["principal"] == principal for c in _active(t)):
        return w                                       # a repeated hand: taken once
    if len(_active(t)) + sum(1 for c in t["custody"] if c["outcome"] in FINAL) >= t["places"]:
        w.refuse("taken", by=[c["principal"] for c in _active(t)])
    w.entry(t["to"], ("take", tid, principal))
    t["custody"].append(dict(principal=principal, binding=b["id"], shown=False, taken_on=(via == "agent"), outcome=None))
    work(w, b["id"])
    return w


def show(w, principal, tid):
    """A signal: a turn opened with the task in it."""
    w = w.clone()
    for c in _active(w.tasks[tid]):
        if c["principal"] == principal:
            c["shown"] = True
    return w


def end_turn(w, principal, tid):
    """A turn that showed the task ran to its end. Unless the agent did something, attention completes it."""
    w = w.clone()
    t = w.tasks[tid]
    for c in _active(t):
        if c["principal"] == principal and c["shown"] and not c["taken_on"]:
            c["outcome"] = "attended"
            w.entry(t["to"], ("complete", tid, "attention"))
            t["attended"] = True
            _maybe_close(w, t)
    return w


def take_on(w, principal, tid):
    """The seat's own act on the task: a report on it, or a message about it to its sender."""
    w = w.clone()
    t = w.tasks[tid]
    for c in _active(t):
        if c["principal"] == principal:
            c["taken_on"] = True
            t["attended"] = True
            w.entry(t["to"], ("report", tid))
            work(w, c["binding"])
    return w


def answer(w, principal, tid, kind="answer"):
    w = w.clone()
    apply_due(w)
    t = w.tasks[tid]
    if t["expected"] is not None and principal not in t["expected"]:
        w.refuse("not_asked")
    if not t["open"]:                                  # late: recorded as evidence, and counts for nothing
        w.entry(t["to"], ("answer", tid, "late"))
        t["late"].append(principal)
        return w
    mine = [c for c in _active(t) if c["principal"] == principal]
    if not mine:                                       # an answer takes a place and ends it in one step
        b = _holder_binding(w, principal, t["to"])
        if b is None:
            w.refuse("not_holder", seat=t["to"])
        prior = [c for c in t["custody"] if c["principal"] == principal and c["outcome"] == "answered"]
        if not prior and len(_active(t)) + sum(1 for c in t["custody"] if c["outcome"] in FINAL) >= t["places"]:
            w.refuse("taken")
        if not prior:
            t["custody"].append(dict(principal=principal, binding=b["id"], shown=True, taken_on=False, outcome=None))
            mine = [t["custody"][-1]]
    w.entry(t["to"], ("answer", tid, kind))
    for c in mine:
        c["outcome"] = "answered"
    t["answers"][principal] = kind                     # a later answer replaces the earlier one, until the close
    t["attended"] = True
    w.evidence.append(dict(kind="answer", task=tid, author=principal, id="a%d" % w.rev, audience={t["sender"]}))
    _maybe_close(w, t)
    return w


def complete(w, principal, tid):
    """A completion report on work that was taken on."""
    w = w.clone()
    t = w.tasks[tid]
    for c in _active(t):
        if c["principal"] == principal and c["taken_on"]:
            c["outcome"] = "reported"
            w.entry(t["to"], ("complete", tid, "report"))
            _maybe_close(w, t)
    return w


def release_task(w, principal, tid):
    w = w.clone()
    t = w.tasks[tid]
    for c in _active(t):
        if c["principal"] == principal:
            c["outcome"] = "released"                  # the place reopens; the task is back with the plane
            w.entry(t["to"], ("release", tid))
    return w


def refuse_task(w, principal, tid, reason="declined"):
    w = w.clone()
    t = w.tasks[tid]
    if t["open"] and (any(c["principal"] == principal for c in _active(t)) or _holder_binding(w, principal, t["to"])):
        _end(w, t, "refused", reason, t["to"])
    return w


def cancel(w, principal, tid):
    w = w.clone()
    t = w.tasks[tid]
    if principal != t["sender_principal"]:
        w.refuse("not_owed")
    if t["open"]:
        _end(w, t, "canceled", None, t["sender"])
    return w


def return_custody(w, bid):
    """Custody's source is the binding it was taken under: when that ends, the task returns to the seat."""
    for t in w.tasks.values():
        for c in _active(t):
            if c["binding"] == bid:
                c["outcome"] = "returned"


def tasks_due(w):
    for t in w.tasks.values():
        if t["open"] and t["deadline"] is not None and w.now >= t["deadline"]:
            _end(w, t, "expired", t["default"], PLANE, due=t["deadline"])


def _threshold(t):
    n = t["line"].get("n", "all")
    size = len(t["expected"]) if t["expected"] is not None else t["places"]
    return {"all": size, "majority": size // 2 + 1}.get(n, n)


def _maybe_close(w, t):
    if not t["open"]:
        return
    if t["line"]["kind"] == "answers":
        if len(t["answers"]) >= _threshold(t):
            _end(w, t, "completed", "answers", PLANE)
    else:
        done = [c["outcome"] for c in t["custody"] if c["outcome"] in FINAL]
        if len(done) >= t["places"]:
            by = {"attended": "attention", "answered": "answer", "reported": "report"}
            _end(w, t, "completed", "+".join(sorted({by[d] for d in done})), PLANE)


def _end(w, t, ending, by, author, due=None):
    t["open"], t["ending"], t["by"] = False, ending, by
    t["closes"] += 1
    t["counted_at_close"] = dict(t["answers"])
    for c in _active(t):
        c["outcome"] = "closed"
    w.counts[("open", t["to"])] = w.counts.get(("open", t["to"]), 1) - 1
    w.entry(author, ("end", t["id"], ending), due=due)
    w.serve(t["sender"], "ending", t["id"])           # the sender is told, in the step that records it


def retire(w, tid):
    """A closed task leaves storage. Its id and its ending stay, or (switch off) go with it."""
    w = w.clone()
    t = w.tasks.pop(tid)
    for key, val in list(w.ids.items()):
        if val[2] == tid and not w.sw["id_forever"]:
            del w.ids[key]
    return w

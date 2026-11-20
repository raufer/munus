# SPDX-License-Identifier: Apache-2.0
"""The properties of §11, as checks on one step: ``(before, event, after)``.

Each check returns ``None`` or a short sentence saying what is wrong. The
checks read the state through the simplest readers (``live``, ``covers``) and
never through the admission code they are checking.
"""
from __future__ import annotations

from . import holding as H
from .ledger import GENESIS, entry_hash
from .state import PLANE, State

REWIND = ("restore", "failover")   # events after which "before" is not the past
PROPS: dict = {}


def prop(name):
    def reg(f):
        PROPS[name] = f
        return f
    return reg


def check(before: State, ev: tuple, after: State, names=None) -> list:
    out = []
    for name, f in PROPS.items():
        if names is not None and name not in names:
            continue
        msg = f(before, ev, after)
        if msg:
            out.append((name, msg))
    return out


# -- P1 capacity -----------------------------------------------------------
@prop("P1")
def p1(b: State, ev, a: State):
    by_decl: dict = {}
    for h in a.holds.values():
        if H.live(a, h):
            by_decl.setdefault(h.decl, []).append(h)
    for name, hs in by_decl.items():
        d = a.decls[name]
        if d.places is None:
            continue
        for q in hs:
            n = sum(h.units for h in hs if H.covers(d.matcher, h.key, q.key))
            if n > d.places:
                return f"{n} live holds of {name} at {q.key}, places {d.places}"
    return None


# -- P7 identity -----------------------------------------------------------
@prop("P7")
def p7(b: State, ev, a: State):
    seen = set()
    for e in a.entries:
        k = (e.author[0], e.id)
        if k in seen:
            return f"two entries for author {k[0]} and id {k[1]}"
        seen.add(k)
    return None


# -- P8 order --------------------------------------------------------------
@prop("P8")
def p8(b: State, ev, a: State):
    if a.G < b.G:
        return "the space's generation decreased"
    if a.time < b.time:
        return "the time ran back"
    if (a.G, a.rev) < (b.G, b.rev):
        return f"the revision went back: ({b.G},{b.rev}) to ({a.G},{a.rev})"
    last = None
    for e in a.entries:
        if last is not None and ((e.G, e.rev) <= (last.G, last.rev) or e.time < last.time):
            return f"entry {e.rev} is out of order"
        if e.due is not None and e.time < e.due:
            return f"an end due at {e.due} was recorded at {e.time} ({e.act})"
        last = e
    for (seat, p), n in a.taken.items():
        if n > a.head(seat):
            return f"the cursor of {p} at {seat} ({n}) points past the head ({a.head(seat)})"
    for seat, n in a.shown.items():
        if n > a.head(seat):
            return f"the shown cursor at {seat} ({n}) points past the head ({a.head(seat)})"
    return None


# -- P10 fencing -----------------------------------------------------------
def _later_presented(a: State, x: int, mine: tuple) -> bool:
    """Was a later take of an overlapping place shown? Takes are told apart by their
    place in the real history, since a restore can issue a hold id twice."""
    hid, gen, decl, key, p, _ = a.g_takes[x]
    d = a.decls.get(decl)
    if d is None or d.places != 1:
        return False   # a largest token fences only a place for one
    for shown in a.g_presented:
        if shown == mine:
            continue
        for y in shown:
            _, _, yd, yk, _, _ = a.g_takes[y]
            if y > x and yd == decl and H.overlap(d.matcher, yk, key):
                return True
    return False


@prop("P10")
def p10(b: State, ev, a: State):
    if ev[0] not in ("present", "token") or not a.last[1]:
        return None
    mine = a.last[2]
    for x in mine:
        if _later_presented(b, x, mine):
            return (f"the resource accepted take {x} {a.g_takes[x][2:5]} after a later "
                    f"holder of an overlapping place had shown its token")
    return None


def p10_strict(b: State, ev, a: State):
    """P10 as written: the resource never accepts a former holder. Not in PROPS:
    the mechanism of §3.3 rule 3 cannot keep it (see RESULTS.md, E3)."""
    if ev[0] not in ("present", "token") or not a.last[1]:
        return None
    hid, gen, *_ = a.g_takes[a.last[2][0]]
    h = a.holds.get(hid)
    if h is None or h.gen != gen or not H.live(a, h):
        return f"the resource accepted take {a.last[2][0]}, whose hold is not live"
    return None


# -- P14 eligibility -------------------------------------------------------
@prop("P14")
def p14(b: State, ev, a: State):
    if ev[0] in REWIND:
        return None
    for hid, h in a.holds.items():
        old = b.holds.get(hid)
        if old is not None and old.gen == h.gen:
            continue
        d = a.decls[h.decl]
        if d.eligible is None and d.eligible_holders_of is None:
            continue
        if d.eligible is not None and h.holder in d.eligible:
            continue
        if d.eligible_holders_of is not None and (
                H.held_by(b, h.holder, d.eligible_holders_of)
                or H.held_by(a, h.holder, d.eligible_holders_of)):
            continue
        o = b.offers.get((h.decl, h.key))
        if d.offer_confers and o is not None and (o[0] == h.holder or H.held_by(b, h.holder, o[0])):
            continue
        return f"{h.holder} holds {h.decl}/{h.key} and was not eligible when it took it"
    return None


# -- the chain (§9 clause 1, §10) -------------------------------------------
@prop("CHAIN")
def chain(b: State, ev, a: State):
    previous = GENESIS
    for e in a.entries:
        if e.previous != previous or e.h != entry_hash(e):
            return f"the chain is broken at revision {e.rev}"
        previous = e.h
    return None


# -- clause 2: an entry acknowledged is never lost by a failover -------------
@prop("ACK")
def ack(b: State, ev, a: State):
    if ev[0] != "failover":
        return None
    for k in a.g_acked:
        if k not in a.ids and k[0] != PLANE:
            return f"the act {k} was answered ok and its entry was lost"
    return None


# ===== stage 2: saying and owing ==============================================
def _endings(a: State) -> dict:
    n: dict = {}
    for e in a.entries:
        for eff in e.effects:
            if eff[0] == "ending":
                n[eff[1]] = n.get(eff[1], 0) + 1
    return n


@prop("P2")
def p2(b: State, ev, a: State):
    """Every open task is with the plane or in a custodian's hands; every task that
    is not open has exactly one ending; and no task goes missing."""
    if ev[0] not in REWIND and ev[0] != "retire":
        for tid in b.tasks:
            if tid not in a.tasks:
                return f"task {tid} is gone: neither open nor ended"
    n = _endings(a)
    for tid, task in a.tasks.items():
        k = n.get(tid, 0)
        if task.ending is None and k:
            return f"task {tid} is open and has an ending recorded"
        if task.ending is not None and k != 1:
            return f"task {tid} is closed and has {k} endings"
        if task.ending is None:
            for h in a.holds.values():
                if h.decl == f"T{tid}" and h.ended is None and h.holder not in (
                        x.holder for x in a.holds.values()):
                    return f"task {tid} is in hands that hold nothing"
    return None


@prop("P4")
def p4(b: State, ev, a: State):
    """A task ends at most once, and a closed task never changes."""
    for tid, k in _endings(a).items():
        if k > 1:
            return f"task {tid} ended {k} times"
    if ev[0] in REWIND:
        return None
    for tid, task in b.tasks.items():
        if task.ending is not None and tid in a.tasks and a.tasks[tid] != task:
            return f"task {tid} changed after it closed"
    for h in a.holds.values():
        if h.decl[:1] == "T" and H.live(a, h):
            task = a.tasks.get(int(h.decl[1:])) if h.decl[1:].isdigit() else None
            if task is not None and task.ending is not None:
                return f"task {task.tid} is closed and still in custody"
    return None


@prop("P11")
def p11(b: State, ev, a: State):
    """No task is working unless a holder acted on it for the seat, or its speaker promised it."""
    for tid, task in a.tasks.items():
        if not task.taken_on or (a.cfg.fix_p11_assign and task.on_by == "assign"):
            continue
        for e in a.entries:
            args = dict(e.declared) if e.act in ("report", "send", "promise") else {}
            if (e.act == "report" and args.get("task") == tid) or (
                    e.act == "send" and args.get("about") == ("task", tid)) or (
                    e.act == "promise" and e.rev == task.opened and e.G <= a.G):
                break
        else:
            return f"task {tid} is working and no holder acted on it ({task.on_by})"
    return None


@prop("P12")
def p12(b: State, ev, a: State):
    """Whatever is owed is exactly one task, and no message is a debt."""
    opened: dict = {}
    for e in a.entries:
        n = sum(1 for eff in e.effects if eff[0] == "task" and eff[-1] == "opened")
        if e.act in ("send", "promise") and e.outcome == "admitted" and n != 1 \
                and not isinstance(dict(e.declared).get("to"), tuple):
            return f"the {e.act} at revision {e.rev} opened {n} tasks"
        if e.act in ("answer", "post", "report", "witness", "attend") and n:
            return f"an {e.act} opened a task"
        for eff in e.effects:
            if eff[0] == "task" and eff[-1] == "opened":
                opened[eff[1]] = opened.get(eff[1], 0) + 1
    for tid in a.tasks:
        if opened.get(tid, 0) != 1:
            return f"task {tid} was opened by {opened.get(tid, 0)} entries"
    for f in a.facts.values():
        if dict(f.extra).get("owed"):
            return f"the {f.kind} {f.fid} carries a debt"
    return None


@prop("CAP")
def cap(b: State, ev, a: State):
    if a.cfg.cap is None:
        return None
    n: dict = {}
    for task in a.tasks.values():
        about = task.about
        reply = bool(about and about[0] == "task" and about[1] in a.tasks
                     and a.tasks[about[1]].sender == task.seat)
        if task.ending is None and not reply:
            n[task.seat] = n.get(task.seat, 0) + 1
    for seat, k in n.items():
        if k > a.cfg.cap:
            return f"{k} open tasks at {seat} under a cap of {a.cfg.cap}"
    return None


@prop("RETRY")
def retry(b: State, ev, a: State):
    """§9 clause 3: a retry of an act that landed is given its recorded outcome."""
    if ev[0] != "act":
        return None
    from .ledger import digest_of
    seen = b.ids.get((ev[1].p, ev[1].id))
    if seen is not None and seen[0] == digest_of(ev[1]) and a.last != seen[1]:
        return f"the retry of {ev[1].id} got {a.last[:2]} though its first attempt landed"
    return None


# ===== stage 3: waiting, witnessing, reading ==================================
def _new(b: State, a: State) -> tuple:
    return a.entries[len(b.entries):]


@prop("P3")
def p3(b: State, ev, a: State):
    """Every act that took effect had a live chain of holds at that revision."""
    if ev[0] in REWIND:
        return None
    for e in _new(b, a):
        if e.act == "pass":
            made = next((x for x in b.entries if x.rev == e.declared[0] and x.outcome == "gated"), None)
            if made is None:
                continue
            p, seat, gen, capacity, _ = made.author
        elif e.outcome == "admitted":
            p, seat, gen, capacity, _ = e.author
        else:
            continue
        if seat is None:
            continue
        h = H.held_by(b, p, seat)
        if h is None or h.gen != gen:
            return f"the {e.act} at revision {e.rev} took effect; {p} no longer held {seat}"
        if capacity and H.held_by(b, seat, capacity) is None:
            return f"the {e.act} at revision {e.rev} took effect; {seat} no longer held {capacity}"
    return None


@prop("P5")
def p5(b: State, ev, a: State):
    """A gated act takes effect at most once, only while its condition holds, never after it expires."""
    n: dict = {}
    for e in a.entries:
        if e.act == "pass":
            n[e.declared[0]] = n.get(e.declared[0], 0) + 1
    for rev, k in n.items():
        if k > 1:
            return f"the gated act at revision {rev} took effect {k} times"
    if ev[0] in REWIND:
        return None
    for e in _new(b, a):
        if e.act != "pass" or e.declared[0] not in b.gated:
            continue
        rev = e.declared[0]
        act, waits, expires, _ = b.gated[rev]
        if e.time > expires:
            return f"the gated act at revision {rev} took effect after it expired"
        if waits[0] == "not_before" and e.time < waits[1]:
            return f"the gated act at revision {rev} took effect before its time"
        if waits[0] == "record" and not any(
                f.kind == "record" and f.about == ("gated", rev) and f.counts and f.live
                for f in b.facts.values()):
            return f"the gated act at revision {rev} took effect with no record"
        if waits[0] == "plan" and not any(
                x.act == "apply" and x.author[0] == act.p for x in a.entries if x.rev > rev):
            return f"the plan at revision {rev} took effect and was never applied"
    return None


@prop("P9")
def p9(b: State, ev, a: State):
    """A read returns only what its reader could see at that revision."""
    if ev[0] not in ("read", "search"):
        return None
    from .reading import visible
    seat, got = a.g_reads
    extra = got - visible(a, seat)
    if extra:
        return f"{seat} was served {sorted(extra)}, which it cannot see at this revision"
    return None


@prop("P13")
def p13(b: State, ev, a: State):
    """No record counts where its witness's principal held custody or supplied evidence."""
    for f in a.facts.values():
        if f.kind != "record" or not (f.counts and f.live) or f.about[0] != "task":
            continue
        tid = f.about[1]
        who = {h.by for h in a.holds.values() if h.decl == f"T{tid}"}
        who |= {x.by for x in a.facts.values()
                if x.about == ("task", tid) and x.kind in ("report", "answer", "message")}
        if f.by in who:
            return f"the record {f.fid} counts, and its witness {f.by} held custody of task {tid}"
    return None


# ===== stage 4: to more than one ==============================================
@prop("P6")
def p6(b: State, ev, a: State):
    """A task with a line closes at most once, counts each principal at most once,
    and counts nothing after the close."""
    closes: dict = {}
    for e in a.entries:
        if e.act == "close":
            closes[e.declared[0]] = closes.get(e.declared[0], 0) + 1
    for tid, k in closes.items():
        if k > 1:
            return f"task {tid} closed {k} times"
    for tid, task in a.tasks.items():
        who = [p for p, _, _ in task.answers]
        if len(who) != len(set(who)):
            return f"task {tid} counts a principal twice"
        if task.ending and task.ending[1] and task.ending[1][0] == "count":
            said = sum(1 for _, kind, _ in task.answers if kind == task.counts)
            if task.ending[1][1] > said:
                return f"task {tid} closed on a count of {task.ending[1][1]} with {said} answers"
        if ev[0] in REWIND or tid not in b.tasks:
            continue
        old = b.tasks[tid]
        if old.ending is not None and task.answers != old.answers:
            return f"task {tid} counted an answer after its close"
    return None

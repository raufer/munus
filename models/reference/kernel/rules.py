# SPDX-License-Identifier: Apache-2.0
"""Waiting, witnessing, serving and reading (specification §5, §6, §8)."""
from .holds import apply_due
from .tasks import _binding, _custodian, _open, _void_records
from .world import PLANE


# ---- a gated act and its pass ----
def approve(w, principal, gid):
    """An approval lets a gated act pass. At the pass, the capacity it was made in is read again."""
    w = w.clone()
    apply_due(w)
    g = w.gated[gid]
    if g["state"] != "waiting":
        return w
    w.entry(principal, ("witness", gid, "approved"))
    cap = g["capacity"]
    if w.sw["recheck_at_pass"] and cap and not w.bindings[cap]["live"]:
        g["state"] = "ended"
        w.entry(PLANE, ("end", gid, "capacity_gone"))
        w.serve(g["as_seat"], "ending", gid)            # its author is told
        return w
    g["state"] = "passed"
    w.entry(PLANE, ("pass", gid))
    _open(w, g)
    return w


def revoke_principal(w, by, principal, since=0):
    """§10: `revoke` naming a principal and an entry: it ends the principal's registrations and gated acts, and voids
    its records since that entry, for what is still open. A task that one of them closed stays closed (§6.3)."""
    from .holds import end_binding
    w = w.clone()
    if by != "owner":
        w.refuse("no_power")
    w.entry(by, ("revoke", principal, since))
    for b in list(w.bindings.values()):
        if b["live"] and b["holder"] == principal:
            end_binding(w, b, "revoked", by)
    for gid, g in w.gated.items():
        if g["state"] == "waiting" and g.get("principal") == principal:
            g["state"] = "ended"
            w.entry(PLANE, ("end", gid, "revoked"))
            w.serve(g["as_seat"], "ending", gid)        # §5: every ending that is not a pass tells its author
    for f in w.evidence:
        if (f["kind"] == "record" and f["witness"] == principal and int(f["id"][1:]) >= since
                and w.tasks[f["task"]]["open"]):
            f["void"] = True
    return w


# ---- custody that moves ----
def hand_task(w, principal, tid, to_seat, taker):
    """A custodian hands a task to a successor, which takes it."""
    w = w.clone()
    t = w.tasks[tid]
    b = _binding(w, taker, to_seat)
    mine = _custodian(t)
    if not mine or mine["principal"] != principal or b is None:
        w.refuse("cannot_hand")
    mine["outcome"] = "handed"
    t["to"] = to_seat
    w.entry(to_seat, ("take", tid, taker))
    t["custody"].append(dict(principal=taker, binding=b["id"], shown=True, taken_on=True, outcome=None))
    _void_records(w, t, taker)
    return w


# ---- a witness, and distinct_from ----
def witness(w, principal, as_seat, tid):
    w = w.clone()
    t = w.tasks[tid]
    if w.sw["distinct_by_principal"]:
        if principal in [c["principal"] for c in t["custody"]]:
            w.refuse("not_distinct")
    else:                                               # an earlier design: it compares parties, at the last step
        last = t["custody"][-1] if t["custody"] else None
        if last and as_seat == (w.bindings[last["binding"]]["role"], w.bindings[last["binding"]]["region"]):
            w.refuse("not_distinct")
    w.entry(as_seat, ("witness", tid))
    w.evidence.append(dict(kind="record", task=tid, witness=principal, id="r%d" % w.rev, audience=set()))
    return w


# ---- heads, cursors and the brief ----
def _cursor(w, principal, seat):
    return w.cursors.setdefault((principal, seat), {"taken": 0, "shown": 0})


def take_in(w, principal, seat):
    """The runtime takes in what waits at its door. Nothing is shown yet."""
    w = w.clone()
    c = _cursor(w, principal, seat)
    head = w.heads.get(seat, [])
    w.memory.setdefault(principal, []).extend(head[c["taken"]:])
    c["taken"] = len(head)
    if not w.sw["cursor_after_show"]:
        c["shown"] = c["taken"]                         # an earlier design: the cursor is saved when a notice is taken in
    return w


def show_all(w, principal, seat):
    """A turn opens with what was taken in. The cursor that counts moves now."""
    w = w.clone()
    c = _cursor(w, principal, seat)
    w.seen.setdefault(seat, set()).update(w.memory.get(principal, []))
    w.memory[principal] = []
    c["shown"] = c["taken"]
    return w


def crash(w, principal, seat):
    """The process dies and comes back. It resumes from the cursor the plane has."""
    w = w.clone()
    w.memory[principal] = []
    c = _cursor(w, principal, seat)
    c["taken"] = c["shown"]
    return w


def brief(w, principal, seat):
    """A newcomer is handed what is open, and what ended since anything was last shown there."""
    w = w.clone()
    head = w.heads.get(seat, [])
    through = max([c["shown"] for (p, s), c in w.cursors.items() if s == seat] or [0])
    items = [it for it in head if it[0] == "task" and it[1] in w.tasks and w.tasks[it[1]]["open"]]
    items += [it for it in head if it[0] == "joined" and w.tasks[w.messages[it[1]]["about"]]["open"]]   # what was said about open work
    if w.sw["brief_has_endings"]:
        items += [it for it in head[through:] if it[0] == "ending"]
    w.seen.setdefault(seat, set()).update(items)
    w.cursors[(principal, seat)] = {"taken": len(head), "shown": len(head)}
    return w


def untold(w, seat):
    """Endings served to a seat that no agent there has been shown (the bounded form of L1)."""
    return [it for it in w.heads.get(seat, []) if it[0] == "ending" and it not in w.seen.get(seat, set())]


# ---- reading ----
def _facts(w):
    return {f["id"]: f for f in list(w.evidence) + [m for m in w.messages.values() if isinstance(m, dict) and "id" in m]}


def visible(w, reader, fact):
    return reader in fact["audience"] or reader in w.grants.get(fact["id"], set())


def grant(w, fact_id, reader):
    w = w.clone()
    w.grants.setdefault(fact_id, set()).add(reader)
    w.entry(PLANE, ("grant", fact_id, reader))
    return w


def revoke_grant(w, fact_id, reader):
    w = w.clone()
    w.grants.get(fact_id, set()).discard(reader)
    w.entry(PLANE, ("revoke", fact_id, reader))
    return w


def reindex(w):
    """The indexer follows the ledger, and lags it."""
    w = w.clone()
    w.index = {fid: set(f["audience"]) | set(w.grants.get(fid, ())) for fid, f in _facts(w).items()}
    return w


def search(w, reader):
    w = w.clone()
    facts = _facts(w)
    hits = [fid for fid, audience in w.index.items() if reader in audience]
    if w.sw["reread_hits"]:
        hits = [fid for fid in hits if visible(w, reader, facts[fid])]
    for fid in hits:
        w.outside["reads"].append(dict(reader=reader, fact=fid, visible=visible(w, reader, facts[fid])))
    return w, hits

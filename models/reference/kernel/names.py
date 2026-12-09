# SPDX-License-Identifier: Apache-2.0
"""Declared names (specification §6.5, §6.6, §8.1).

A miss answers with candidates. A declaration's plan lists who reads each field. A kind may gain a
required field at a new epoch. A confidential clause may only refuse.
"""
import difflib
import heapq

from .tasks import send as _send


def _n(w):
    if not hasattr(w, "names"):
        w.names = dict(epoch=1, kinds={}, readers=[], clauses={})
    return w.names


def canonical(name):
    """§8.1: lower case, its separators removed, and one final `s`."""
    c = "".join(ch for ch in str(name).lower() if ch not in "-_./ ")
    return c[:-1] if c.endswith("s") else c


def nearest(name, among, n=3):
    """The nearest valid values, by similarity between canonical forms (at least 0.6, at most three, the most similar
    first), and with no model. The caller passes only what the reader may see."""
    forms = {}
    for x in sorted(among):
        forms.setdefault(canonical(x), x)
    missed = canonical(name)
    # §8.1: Ratcliff and Obershelp's method has no junk; the library's matcher, by default, treats as junk the
    # characters frequent in a name of 200 characters or more (`autojunk`).
    ratios = [(difflib.SequenceMatcher(None, form, missed, autojunk=False).ratio(), form) for form in forms]
    return [forms[form] for _, form in heapq.nlargest(n, [(r, form) for r, form in ratios if r >= 0.6])]


# ---- kinds, fields and their readers ----
SYNOPSIS = {"full": ["question", "summary", "guidance", "entities"], "first_line": ["question"]}


def declare_kind(w, by, kind, fields, required=(), synopsis=None):
    """`synopsis`: None, `first_line` or `full` (specification §1.2). It is content, with a fixed shape."""
    w = w.clone()
    n = _n(w)
    n["kinds"][kind] = dict(fields=set(fields), required=[(n["epoch"], set(required))], synopsis=synopsis)
    w.entry(by, ("rule", "kind", kind))
    return w


def reads(w, by, reader, kind, field, effect="log", binds=None):
    """A rule, a measure or a view that reads a field. A gate must say what binds the field to the content."""
    w = w.clone()
    n = _n(w)
    if kind not in n["kinds"]:
        w.refuse("undeclared", name=kind, candidates=nearest(kind, n["kinds"]))
    if field == "synopsis":
        w.refuse("synopsis_unread")                         # no rule, measure, order or view reads a synopsis
    if effect == "gate" and binds not in ("effector", "witness", "author's word"):
        w.refuse("binding_unstated", field=field)
    n["readers"].append(dict(reader=reader, kind=kind, field=field, effect=effect, binds=binds))
    w.entry(by, ("rule", "reader", reader))
    return w


def plan(w, kind):
    """What a declaration's plan lists: for each field its readers, or `unread`."""
    n = _n(w)
    out = {}
    for field in sorted(n["kinds"][kind]["fields"]):
        rs = [r for r in n["readers"] if r["kind"] == kind and r["field"] == field]
        out[field] = [(r["reader"], r["effect"], r["binds"]) for r in rs] or "unread"
    return out


def require_from_epoch(w, by, kind, field):
    """A kind gains a required field at a new epoch. Acts made earlier are judged by their own."""
    w = w.clone()
    n = _n(w)
    n["epoch"] += 1
    k = n["kinds"][kind]
    k["fields"].add(field)
    k["required"].append((n["epoch"], set(k["required"][-1][1]) | {field}))
    w.entry(by, ("rule", "kind", kind, "epoch", n["epoch"]))
    return w


def required_at(w, kind, epoch):
    return [req for e, req in _n(w)["kinds"][kind]["required"] if e <= epoch][-1]


def _check_synopsis(w, form, synopsis):
    """Admission checks that a required synopsis is present and well formed, and never what it says."""
    if form is None:
        return
    shape = SYNOPSIS[form]
    if synopsis is None:
        w.refuse("synopsis_required", form=SYNOPSIS["full"] if form == "full" else shape)
    for part in shape:
        ok = isinstance(synopsis.get(part), list) if part == "entities" else isinstance(synopsis.get(part), str)
        if not ok:
            w.refuse("synopsis_malformed", part=part, form=shape)


def send_kind(w, principal, as_seat, to, kind, fields, content, synopsis=None, clause=None, **kw):
    """A send of a declared kind (§6.6): its fields as its epoch requires, then the send, which a judged clause covers
    as it covers any send (§6.4, whatever its form). Its task is stamped when it opens, at once or, where it waits at a
    gate, at its pass (§5), and always with the epoch of its admission (§9, clause 5)."""
    w = w.clone()
    n = _n(w)
    if kind not in n["kinds"]:
        w.refuse("undeclared", name=kind, candidates=nearest(kind, n["kinds"]))
    _check_synopsis(w, n["kinds"][kind].get("synopsis"), synopsis)
    missing = required_at(w, kind, n["epoch"]) - set(fields)
    if missing:
        w.refuse("field_required", fields=sorted(missing), epoch=n["epoch"])
    if clause is not None:
        from .judged import send as judged_send
        w, ref = judged_send(w, principal, as_seat, to, content, clause, **kw)
    else:
        w, ref = _send(w, principal, as_seat, to, content, **kw)
    declared = dict(kind=kind, fields=dict(fields), synopsis=synopsis, epoch=n["epoch"])   # §9 clause 5: at admission
    if ref in w.gated:
        w.gated[ref]["declared_kind"] = declared      # §5: it waits; what it opens takes the kind at its pass
    else:
        stamp(w, ref, declared)
    return w, ref


def stamp(w, tid, declared):
    """A task of a declared kind, stamped when it opens with the epoch in force at its send's admission, the epoch it
    is decided under (§6.6: acts made earlier are decided under their own epoch; §9 clause 5), though a send that
    waited opens it at its pass; its message reads the kind's name, and keeps the synopsis with its content (§13)."""
    w.tasks[tid].update(kind=declared["kind"], fields=dict(declared["fields"]), epoch=declared["epoch"])
    if w.tasks[tid].get("message") in w.messages:
        w.messages[w.tasks[tid]["message"]]["kind"] = declared["kind"]
        if declared["synopsis"] is not None:
            w.messages[w.tasks[tid]["message"]]["synopsis"] = dict(declared["synopsis"])


def valid(w, tid):
    """A task is judged by the epoch under which it was made."""
    t = w.tasks[tid]
    return not (required_at(w, t["kind"], t["epoch"]) - set(t["fields"]))


def measure_by(w, kind, field, absent=None):
    """A count of open tasks of a kind, grouped by a field. It must say how it treats the field's absence."""
    groups = {}
    for t in w.tasks.values():
        if t.get("kind") != kind or not t["open"]:
            continue
        if field not in t["fields"]:
            if absent is None:
                w.refuse("absence_unstated", field=field)
            if absent == "skip":
                continue
            key = None                                       # absent == "own group"
        else:
            key = t["fields"][field]
        groups[key] = groups.get(key, 0) + 1
    return groups


# ---- clauses ----
def declare_clause(w, by, name, effect, confidential=False):
    """A confidential clause may only refuse: nothing is gated or sanctioned under a rule that cannot be read."""
    w = w.clone()
    if confidential and effect != "refuse":
        w.refuse("confidential_refuse_only", effect=effect)
    _n(w)["clauses"][name] = dict(effect=effect, confidential=confidential)
    w.entry(by, ("rule", name))
    return w


def rules_shown(w, name):
    """What a party that a clause binds is shown of it."""
    c = _n(w)["clauses"][name]
    return dict(name=name, grade="existence") if c["confidential"] else dict(name=name, grade="content", effect=c["effect"])


# ---- who applied an epoch (specification §6.1, law 3) ----
def apply_rules(w, by, digest, commit=None):
    """An applied change to the rules starts a new epoch, which records who applied it, the commit the author
    stated (or none), and the plan's digest."""
    w = w.clone()
    n = _n(w)
    n["epoch"] += 1
    n.setdefault("epochs", {})[n["epoch"]] = dict(applied_by=by, commit=commit, digest=digest)
    w.entry(by, ("rule", "apply", n["epoch"]), digest=digest, commit=commit)
    return w


def epoch_record(w, epoch):
    return _n(w).get("epochs", {}).get(epoch)

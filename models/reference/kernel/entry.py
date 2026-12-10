# SPDX-License-Identifier: Apache-2.0
"""The shape of an entry (§1.1): its author as the principal, the seat it acted as and the capacity it named, or the
plane; its act as one word of §7's closed set, or of §8.2's closed sum for a reaction; what its author stated, as
`declared`; its outcome; and its effects, the facts it made or changed, each as its kind and its id. A generation
can later be added to each effect without changing anything else.

The kernel's internals still say what happened in their own terms; `shape` turns each into this record, and every
form it can make is listed in the text by a generated table (`tables/entries.py`)."""
import re

ACTS = ("take", "transfer", "send", "ask", "promise", "assign", "amend", "release", "refuse", "answer", "report",
        "attend", "cancel", "revoke", "post", "witness", "apply", "watch", "rule", "grant", "open", "redact")
REACTIONS = ("hand", "wake", "pass", "end", "close", "take back", "set aside", "apply default", "record breach",
             "change status", "reveal", "gate", "overrun", "unanswered", "restore")
KINDS = {"t": "task", "s": "set", "g": "gated act", "b": "hold", "m": "message", "gr": "grant", "p": "post",
         "r": "record", "a": "answer"}
_ID = re.compile(r"^(gr|t|s|g|b|m|p|r|a)\d+$")


def _kind(w, v):
    """The kind of fact an id names, by where the plane keeps it; None where the value is no fact's id."""
    if not isinstance(v, str):
        return None
    for kind, where in (("task", w.tasks), ("set", w.sets), ("gated act", w.gated), ("hold", w.bindings),
                        ("message", w.messages), ("grant", getattr(w, "powers", {}))):
        if v in where:
            return kind
    for f in w.evidence:
        if f.get("id") == v:
            return f["kind"]
    return None


def _facts(w, values):
    return [dict(kind=_kind(w, v), id=v) for v in values if _kind(w, v) is not None]


def _word(plane, act):
    """The text's word for an act or a reaction, and what it states besides the facts it names."""
    head, rest = act[0], list(act[1:])
    if plane:
        word = {"hand": "hand", "wake": "wake", "pass": "pass", "end": "end", "close": "close", "taken back": "take back",
                "aside": "set aside", "escalate": "apply default", "log": "record breach", "status": "change status",
                "gated": "gate", "overrun": "overrun", "question": "unanswered", "restore": "restore",
                "grant": "reveal", "revoke": "reveal"}.get(head)
        if head == "ask" and rest and rest[0] == "escalate":
            word, rest = "apply default", rest[1:]
        return word, rest
    if head == "end":                                   # a holder's or a sender's own act that ends a fact
        how = rest[-1] if rest else None
        return {"released": "release", "canceled": "cancel", "refused": "refuse"}.get(how, "revoke"), rest
    if head == "close":
        return "cancel", rest
    if head == "complete":
        return ("attend" if rest and rest[-1] == "attention" else "report"), rest
    if head == "send" and rest and rest[0] in ("plan", "about"):
        return "send", rest
    if head == "ask" and rest and rest[0] == "add":
        return "ask", rest
    return head, rest


def _agent_seat_at(w, principal, seat):
    """§1.1, §2: at a seat that parties hold, the agent's seat its author acts as: the one the act named, or else the
    agent's seat through which the author holds that seat; none where that seat is no agent's, as one whose role was
    amended since to one whose seats parties hold is not, for the seat acted as is always an agent's."""
    def agents(s):
        return isinstance(s, tuple) and s[0] in w.roles and w.roles[s[0]].get("scope") == "key"
    named = w.__dict__.get("_agent_seat")
    if named is not None:
        return named if agents(named) else None
    mine = w.__dict__.get("_seat")
    if agents(mine):
        return mine
    from .holds import acts_as
    for b in w.bindings.values():
        if (b["live"] and (b["role"], b["region"]) == seat and agents(b["holder"]) and principal
                and acts_as(w, principal, b["holder"])):
            return b["holder"]
    return None


def shape(w, author, act, outcome, effects, plane):
    word, rest = _word(author == plane, act)
    assert word in (REACTIONS if author == plane else ACTS), (author, act)
    facts = _facts(w, rest)
    declared = [v for v in rest if _kind(w, v) is None]
    stated = {k: v for k, v in effects.items() if k not in ("due", "id")}
    e = {"generation": w.G, "revision": w.rev, "time": w.now}
    if author == plane:
        e["author"] = "plane"
    else:
        seat = author if isinstance(author, tuple) else w.__dict__.get("_seat")
        capacity = w.__dict__.get("_capacity")
        principal = author if isinstance(author, str) else w.__dict__.get("_author")
        if isinstance(seat, tuple) and seat[0] in w.roles and w.roles[seat[0]].get("scope") != "key":
            capacity, seat = seat, _agent_seat_at(w, principal, seat)   # §2: the seat acted as is an agent's
        if isinstance(author, tuple) and principal is not None:
            from .holds import acts_as
            if not (acts_as(w, principal, author) or any(b["live"] and b["principal"] == principal and (b["role"], b["region"]) == author
                                                       for b in w.bindings.values()) or (seat and acts_as(w, principal, seat))):
                principal = None                       # an act that named none: not the previous act's principal
        e["author"] = dict(principal=principal, seat=seat, capacity=capacity)
    e["act"] = word
    e["declared"] = declared + [[k, stated[k]] for k in sorted(stated)]   # what was stated, in order, then by name
    e["outcome"] = outcome
    if "due" in effects:
        e["due"] = effects["due"]
    if "id" in effects:
        e["id"] = effects["id"]
    e["effects"] = facts
    return e


def brief(e):
    """An entry in short, for comparing: its act's word, the ids of the facts it names, then what it stated in order."""
    return (e["act"], *[f["id"] for f in e["effects"]], *[v for v in e["declared"] if not (isinstance(v, list) and len(v) == 2)])


def stated(e):
    """What an entry's author stated by name."""
    return {v[0]: v[1] for v in e["declared"] if isinstance(v, list) and len(v) == 2}

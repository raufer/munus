# SPDX-License-Identifier: Apache-2.0
"""§1.1 the ledger: entries, ids, refusals. §8.1 step 2 and step 6 live here."""
from __future__ import annotations

import hashlib

from .state import PLANE, Entry, State


def norm(args: dict | None) -> tuple:
    return tuple(sorted((args or {}).items()))


def digest(kind: str, declared: tuple, capacity=None) -> str:
    return hashlib.sha256(repr((kind, declared, capacity)).encode()).hexdigest()[:12]


def envelope_hash(e: Entry | None) -> str:
    if e is None:
        return "genesis"
    envelope = (e.gen, e.rev, e.time, e.author, e.act, e.id, e.outcome, e.previous)
    return hashlib.sha256(repr((envelope, e.digest)).encode()).hexdigest()[:12]


def append(s: State, author: tuple, act: str, declared: tuple, id: str, dg: str,
           outcome: str, effects: tuple = (), due: int | None = None) -> Entry:
    """§8.1 step 6: the entry takes the next revision and is chained to the one before."""
    s.rev += 1
    last = s.entries[-1] if s.entries else None
    e = Entry(s.gen, s.rev, s.time, author, act, declared, id, dg, outcome, effects,
              envelope_hash(last), due)
    s.entries.append(e)
    s.ids[(author[0], author[1], id)] = len(s.entries) - 1
    return e


def lookup(s: State, principal: str, seat: str, id: str) -> Entry | None:
    """§8.1 step 2, §9 clause 3: the id is scoped to the principal and the seat it named."""
    if s.sw.bug("dup_id"):
        return None
    index = s.ids.get((principal, seat, id))
    return None if index is None else s.entries[index]


def refuse(s: State, principal: str, code: str, rule: str, fix: str = "",
           nearest: tuple = (), entry: Entry | None = None) -> None:
    """§1.1: a refused act makes no entry. It is counted by rule and by author, as a signal."""
    key = (rule, principal)
    s.refusals[key] = s.refusals.get(key, 0) + 1
    s.reply = {"outcome": "refused", "by": PLANE, "code": code, "rule": rule, "fix": fix,
               "nearest": nearest, "entry": entry}


def react(s: State, kind: str, key: str, declared: tuple = (), effects: tuple = (),
          due: int | None = None) -> Entry | None:
    """§8.2: a reaction is the plane's own entry, under a derived id, so that a second
    courier that reaches the same condition records nothing."""
    id = f"{kind}:{key}"
    if (PLANE, PLANE, id) in s.ids:
        return None
    return append(s, (PLANE, PLANE, None, ()), kind, declared, id, digest(kind, declared),
                  "applied", effects, due)


def bookmark(s: State) -> tuple:
    """§1.1: the pair of the space's generation and the revision. Opaque outside the plane."""
    return (s.gen, s.rev)

# SPDX-License-Identifier: Apache-2.0
"""The ledger (§1.1, §9 clauses 1 to 4): entries, the chain, the id table, restores."""
from __future__ import annotations

import hashlib
from dataclasses import dataclass, replace

from .state import PLANE, Entry, State

GENESIS = "0" * 16


@dataclass(frozen=True, slots=True)
class Act:
    """One act as its author sends it. ``None`` for a generation means "as just read"."""

    p: str                      # the principal the identity seam returns
    verb: str
    args: tuple = ()            # sorted (name, value) pairs: what the author declares
    id: str = ""
    as_seat: str | None = None
    cap: str | None = None      # the capacity it names: a seat held by ``as_seat``
    seat_gen: int | None = None  # the generation of the hold it acts under
    gen: int | None = None      # the generation of the fact it moves
    wait: tuple | None = None   # ("plan",) | ("not_before", t) | ("after", cond)

    def arg(self, name, default=None):
        for k, v in self.args:
            if k == name:
                return v
        return default


def act(p, verb, id, as_seat=None, cap=None, seat_gen=None, gen=None, wait=None, **args) -> Act:
    return Act(p, verb, tuple(sorted(args.items())), id, as_seat, cap, seat_gen, gen, wait)


def sha(*parts) -> str:
    return hashlib.sha256(repr(parts).encode()).hexdigest()[:16]


def digest_of(a: Act) -> str:
    """The digest binds the id to what was asked, not to the generations read."""
    return sha(a.verb, a.args, a.as_seat, a.cap, a.wait)


def entry_hash(e: Entry) -> str:
    return sha(e.G, e.rev, e.time, e.author, e.act, e.declared, e.id, e.digest,
               e.outcome, e.effects, e.previous, e.epoch, e.due)


def commit(s: State, author: tuple, verb: str, declared: tuple, id: str, digest: str,
           outcome: str, effects: tuple, due: int | None = None) -> Entry:
    """§8.1 step 6. The entry takes the next revision and links to the one before."""
    previous = s.entries[-1].h if s.entries else GENESIS
    if "break_chain" in s.cfg.mutate and len(s.entries) == 3:
        previous = GENESIS
    rev = s.rev + 1
    e = Entry(s.G, rev, s.time, author, verb, declared, id, digest, outcome, effects,
              previous, s.epoch, due)
    e = replace(e, h=entry_hash(e))
    s.entries += (e,)
    s.rev = rev
    s.issued = max(s.issued, rev)
    return e


def lookup(s: State, p: str, id: str, digest: str) -> tuple | None:
    """§8.1 step 2. The recorded outcome, a refusal for another digest, or nothing."""
    if "no_id_lookup" in s.cfg.mutate:
        return None
    seen = s.ids.get((p, id))
    if seen is None:
        return None
    if seen[0] != digest:
        return ("refused", "id-digest", None)
    return seen[1]


def refuse(s: State, p: str, rule: str, detail=None) -> tuple:
    """A refused act makes no entry. It is counted by rule and by author."""
    s.refused[(rule, p)] = s.refused.get((rule, p), 0) + 1
    return ("refused", rule, detail)


# -- backups, restores and failover ---------------------------------------
def backup(s: State) -> None:
    s.backup = s.ledger()


def restart_leases(s: State, alive=None) -> None:
    """§5: after an interruption every lease starts again. Literally: every hold whose
    end is not recorded. E7 fix: only those that were live when the interruption began."""
    from .holding import live
    if s.cfg.fix_restart_live and alive is None:
        alive = [hid for hid, h in s.holds.items() if live(s, h)]
    for hid, h in s.holds.items():
        if h.ended is None and (not s.cfg.fix_restart_live or hid in alive):
            s.beats[hid] = s.time


def restore(s: State, saved: tuple) -> None:
    """Bring an earlier ledger back. C4: the space's generation advances and the
    revision jumps past every revision ever issued."""
    s.put_ledger(saved)
    s.tail = ()
    s.pending = {}
    if s.cfg.C4:
        s.G += 1
        s.rev = s.issued
    restart_leases(s)


def plane_author() -> tuple:
    return (PLANE, PLANE, 0, None, 0)

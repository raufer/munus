# SPDX-License-Identifier: Apache-2.0
"""The state of the model: records, the ledger and what lies outside it.

Everything is plain data. Records are frozen; ``State.clone`` copies the
containers, so ``step`` never changes the state it was given.
"""
from __future__ import annotations

from dataclasses import dataclass, fields

PLANE = "plane"


@dataclass(frozen=True, slots=True)
class Cfg:
    """Switches. ``True`` on C1..C9 is the specification's rule."""

    C1: bool = True   # admission is one serialisable step
    C2: bool = True   # capacity read again at the pass
    C3: bool = True   # token = (G, revision of the take)
    C4: bool = True   # a restore advances G
    C5: bool = True   # id looked up before any rule, kept for ever
    C6: bool = True   # cursor after showing; brief includes what ended
    C7: bool = True   # only an eligible principal takes a seat
    C8: bool = True   # distinct_from compares principals over all custody
    C9: bool = True   # each search hit read again through the projection
    H2: bool = True   # the message is a kind of fact
    # Named fixes for errors found in the specification. False = literal.
    fix_id_first: bool = False      # E1: id lookup before resolving the binding
    fix_chain_token: bool = False   # E2: a token covers the whole chain of holds
    fix_p11_assign: bool = False    # E4: P11 also admits an assignment under `assigns: at-once`
    fix_distinct_later: bool = False  # E6: a record stops counting when its witness performs
    fix_restart_live: bool = False  # E7: only a lease that had not run out starts again
    # Literal readings with a recorded alternative.
    resource_keeps: str = "region"  # "one" = a single largest token for the resource
    delay_after: str = "lapse"      # "lapse" | "forced" (revoke, source too)
    line_all: str = "taken"         # "taken" = every place taken has ended | "places"
    setaside_after: int = 3         # hands with no finished turn before set aside
    cap: int | None = None          # open tasks owed by one seat (a line: refuse)
    witness_rule: bool = False      # a completion needs a witness's record
    async_durable: bool = False     # entries become durable only at "replicate"
    outage_restarts: bool = True    # §5: after an interruption every lease starts again
    gate_sends_by: str | None = None  # a rule: sends by this seat wait for a record
    # Mutations, for the teeth of the checker. Empty = none.
    mutate: frozenset = frozenset()


@dataclass(frozen=True, slots=True)
class Decl:
    """§3.2, the one form. The last five fields are not in the table there."""

    name: str
    matcher: str = "exact"            # of the resource type: exact | prefix | interval
    keys: frozenset | None = None     # the seats it allows; None = any key
    places: int | None = 1            # None = any
    on_full: str = "refuse"           # refuse | gate
    eligible: frozenset | None = None  # names of principals or seats; None = anyone
    entry: str = "take"               # take | appoint
    lease: int | None = None
    keepalive: bool = True
    term: int | None = None
    carries: tuple = ()
    removable: frozenset = frozenset()  # seats with the power to revoke
    vacant: str = "nobody"
    cooloff: int = 0
    # -- not listed in §3.2 --------------------------------------------
    delay: int = 0                    # §3.3 rule 4: "the delay its declaration states"
    under: bool = False               # a hold is taken under the taker's binding (its source)
    eligible_holders_of: str | None = None  # holders of this seat are eligible
    offer_confers: bool = False       # a live offer makes its successor eligible
    assigns: str = "offer"            # §4.3: "assigns: at-once"


@dataclass(frozen=True, slots=True)
class Hold:
    hid: int
    decl: str
    key: str
    holder: str               # a principal, or a seat address
    gen: int
    token: tuple              # what the holder shows outside the ledger
    units: int = 1
    door: str | None = None
    sources: tuple = ()       # hold ids this one was taken under
    since: int = 0
    term_end: int | None = None
    ended: tuple | None = None    # (way, time recorded, due)
    free_at: int | None = None    # a lapsed place is free from here
    repeat_safe: bool = False     # "the holder's card"
    by: str | None = None         # the principal that made the take


@dataclass(frozen=True, slots=True)
class Task:
    tid: int
    gen: int
    seat: str                 # the seat that is asked (it is owed by this seat)
    sender: str               # the seat it is owed to
    by: str                   # the principal that sent it
    deadline: int
    msg: int | None = None    # H2 on: the message it refers to
    words: str | None = None  # H2 off: its opening words
    about: tuple | None = None
    places: int | None = 1    # None = one for each member of the expected set
    line: tuple = ("taken",)  # ("taken",) | ("answers", n|"one"|"majority"|"all"|"none")
    expected: frozenset | None = None
    counts: str = "yes"
    stop: tuple | None = None        # (kind, number)
    default: str | None = None       # proceed | stop
    quorum: int = 0
    reveal: str = "open"
    answers: tuple = ()       # ((principal, kind, fact id), ...) one for each principal
    done: tuple = ()          # ((principal, way), ...) places that ended by a completion
    late: tuple = ()          # fact ids recorded after the close (not part of the task)
    taken_on: bool = False
    on_by: str | None = None  # how it was taken on: report | message | promise | assign
    ending: tuple | None = None   # (way, detail, time, due)
    questions: tuple = ()     # open questions to the sender (task ids)
    paused_at: int | None = None
    parent: int | None = None
    opened: int = 0           # the revision that opened it
    set_aside: bool = False
    unverified: bool = False


@dataclass(frozen=True, slots=True)
class Fact:
    """Evidence and the smaller standing facts: message, answer, post, report, record, grant."""

    fid: int
    kind: str
    by: str                   # principal
    seat: str | None          # the seat it acted as
    to: str | None = None
    about: tuple | None = None
    audience: frozenset = frozenset()
    rev: int = 0
    extra: tuple = ()
    live: bool = True
    counts: bool = True


@dataclass(frozen=True, slots=True)
class Entry:
    G: int
    rev: int
    time: int
    author: tuple             # (principal, seat, seat gen, capacity, capacity gen)
    act: str
    declared: tuple
    id: str
    digest: str
    outcome: str              # admitted | gated | applied
    effects: tuple
    previous: str
    epoch: int = 0
    due: int | None = None
    h: str = ""


@dataclass(frozen=True, slots=True)
class Rt:
    """A principal's runtime: outside the plane, and volatile."""

    alive: bool = True
    inbox: tuple = ()         # items taken in and not yet shown
    turn: tuple | None = None  # items shown in the open turn
    acted: frozenset = frozenset()


# The fields a restore brings back, and those it cannot.
LEDGER = (
    "rev", "entries", "ids", "decls", "holds", "place_gen", "tasks", "facts",
    "gated", "offers", "served", "handed", "epoch", "charter", "nid",
)
OUTSIDE = (
    "cfg", "G", "time", "issued", "beats", "taken", "shown", "curg", "refused",
    "rts", "resource", "index", "backup", "tail", "pending", "last",
    "g_takes", "g_presented", "g_shown", "g_acked", "g_reads", "replies",
)


class State:
    __slots__ = LEDGER + OUTSIDE

    def __init__(self, cfg: Cfg | None = None):
        # -- the ledger -------------------------------------------------
        self.rev = 0
        self.entries: tuple = ()
        self.ids: dict = {}        # (principal, id) -> (digest, result)
        self.decls: dict = {}      # name -> Decl
        self.holds: dict = {}      # hid -> Hold
        self.place_gen: dict = {}  # (decl, key) -> generation of the place
        self.tasks: dict = {}      # tid -> Task
        self.facts: dict = {}      # fid -> Fact
        self.gated: dict = {}      # rev -> (Act, waits, expires, state)
        self.offers: dict = {}     # (decl, key) -> (to, from hid, from gen)
        self.served: dict = {}     # seat -> tuple of items; the head is its length
        self.handed: dict = {}     # (tid, principal) -> (hands, outcome, turns finished)
        self.epoch = 0
        self.charter = False       # has the owner declared anything?
        self.nid = 1               # next id for holds, tasks and facts
        # -- outside the ledger ----------------------------------------
        self.cfg = cfg or Cfg()
        self.G = 1
        self.time = 0
        self.issued = 0            # the largest revision ever issued
        self.beats: dict = {}      # hid -> time of the last renewal (a signal)
        self.taken: dict = {}      # (seat, principal) -> taken through
        self.shown: dict = {}      # seat -> shown through
        self.curg: dict = {}       # (seat, principal) -> G its cursors belong to
        self.refused: dict = {}    # (rule, author) -> count (a measure)
        self.rts: dict = {}        # principal -> Rt
        self.resource: dict = {}   # region -> largest token seen
        self.index = (0, frozenset())  # the search index: (as of revision, {(ref, reader)})
        self.backup = None         # a saved ledger
        self.tail: tuple = ()      # ledgers before each entry not yet durable
        self.pending: dict = {}    # C1 off: acts judged and not yet committed
        self.last = None           # the result of the last event (not part of the key)
        self.replies: dict = {}    # principal -> last result it was given
        # ghost history, for the checker only
        self.g_takes: tuple = ()       # (hid, gen, decl, key, principal, token) in real order
        self.g_presented: frozenset = frozenset()  # indexes into g_takes
        self.g_shown: frozenset = frozenset()      # (seat, item) truly shown in a turn
        self.g_acked: frozenset = frozenset()      # task ids acknowledged to their sender
        self.g_reads: tuple = ()       # (reader, returned refs, allowed refs) of the last read

    # ------------------------------------------------------------------
    def clone(self) -> "State":
        s = State.__new__(State)
        for name in State.__slots__:
            v = getattr(self, name)
            setattr(s, name, dict(v) if isinstance(v, dict) else v)
        s.last = None
        return s

    def become(self, other: "State") -> None:
        for name in State.__slots__:
            setattr(self, name, getattr(other, name))

    def ledger(self) -> tuple:
        """A frozen copy of the ledger's fields."""
        return tuple(
            (dict(getattr(self, n)) if isinstance(getattr(self, n), dict) else getattr(self, n))
            for n in LEDGER
        )

    def put_ledger(self, saved: tuple) -> None:
        for n, v in zip(LEDGER, saved):
            setattr(self, n, dict(v) if isinstance(v, dict) else v)

    def key(self) -> tuple:
        out = []
        for name in State.__slots__:
            if name in ("last", "backup", "tail"):
                continue
            v = getattr(self, name)
            out.append(_freeze(v))
        out.append(_freeze_ledger(self.backup))
        out.append(tuple(_freeze_ledger(t) for t in self.tail))
        return tuple(out)

    # small readers ------------------------------------------------------
    def head(self, seat: str) -> int:
        return len(self.served.get(seat, ()))

    def new_id(self) -> int:
        n = self.nid
        self.nid = n + 1
        return n


def _freeze(v):
    if isinstance(v, dict):
        return tuple(sorted(v.items(), key=lambda kv: repr(kv[0])))
    return v


def _freeze_ledger(saved):
    if saved is None:
        return None
    return tuple(_freeze(v) for v in saved)


def field_names(cls) -> tuple:
    return tuple(f.name for f in fields(cls))

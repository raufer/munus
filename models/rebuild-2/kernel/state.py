# SPDX-License-Identifier: Apache-2.0
"""State of one space. `step` clones it; nothing here does I/O. Section marks point at SPEC.md."""
from __future__ import annotations

import copy
from dataclasses import dataclass, field

PLANE = "plane"


@dataclass(frozen=True)
class Switches:
    """Named fixes (off = the literal text) and planted mistakes (`bugs`, off = none)."""

    fixes: frozenset = frozenset()
    bugs: frozenset = frozenset()

    def fix(self, name: str) -> bool:
        return name in self.fixes

    def bug(self, name: str) -> bool:
        return name in self.bugs


@dataclass(frozen=True)
class Entry:  # §1.1: an entry never changes
    gen: int
    rev: int
    time: int
    author: tuple  # (principal, seat, capacity, ((hid, hold_gen), ...))
    act: str
    declared: tuple
    id: str
    digest: str
    outcome: str  # admitted | gated | applied
    effects: tuple
    previous: str
    due: int | None = None


@dataclass
class Role:  # §3.2: one declaration
    name: str
    kind: str = "agent"  # agent | footprint | role
    scope: str = "exact"  # exact | prefix | interval
    lo: int = 0  # A4: both ends of `places` count units
    hi: int | None = 1  # None = any
    on_full: str = "refuse"
    eligible: frozenset | None = None  # None = whoever asks; names of principals or seats
    lease: str | None = None  # presence | work | None
    silence: int = 10  # A6: the text gives no default length
    term: int | None = None
    delay: int = 0
    vacant: str | None = None
    carries: frozenset = frozenset()
    assigns: str = "acceptance"


@dataclass
class Hold:  # §3.1: a registration, a binding, or custody (custody lives on the task)
    hid: int
    kind: str
    role: str
    region: tuple
    holder: str  # a principal for a registration, a seat for a binding
    units: int
    gen: int
    take: tuple  # (space generation, revision) of its latest take: the token's second half
    first_time: int  # a term counts from the first take; a renewal does not move it
    last_break: int  # the last time the lease's silence was broken
    incarnation: int = 0
    ended: str | None = None
    end_time: int | None = None
    hand_to: str | None = None


@dataclass
class State:
    sw: Switches = field(default_factory=Switches)
    gen: int = 1  # kept apart from the backup
    rev: int = 0
    time: int = 0
    entries: list = field(default_factory=list)
    ids: dict = field(default_factory=dict)  # (principal, seat, id) -> index into entries
    roles: dict = field(default_factory=dict)
    holds: dict = field(default_factory=dict)
    next_hid: int = 1
    lapsed: list = field(default_factory=list)  # (role, region, units, free_at)
    offers: set = field(default_factory=set)  # (role, point, name)
    resource: dict = field(default_factory=dict)  # (role, region) -> largest token seen
    accepted: list = field(default_factory=list)  # audit of what a resource accepted, for P10
    issued: list = field(default_factory=list)  # every token in the order it was issued
    signals: dict = field(default_factory=dict)  # last value of each; no revision
    refusals: dict = field(default_factory=dict)  # (rule, principal) -> count; a signal
    outage: int | None = None  # start of the interruption, while one lasts
    backup: object | None = None
    reply: dict = field(default_factory=dict)  # what the last event returned to its author
    notices: list = field(default_factory=list)  # (to, what) told by the plane
    x: dict = field(default_factory=dict)  # later stages hang their tables here

    def clone(self) -> "State":
        new = copy.copy(self)
        for name, value in vars(self).items():
            if name == "entries":
                new.entries = list(value)  # entries are frozen: share them
            elif name in ("sw", "backup"):
                continue
            else:
                setattr(new, name, copy.deepcopy(value))
        return new

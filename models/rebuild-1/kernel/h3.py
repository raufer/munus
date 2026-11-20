# SPDX-License-Identifier: Apache-2.0
"""H3: places and a closing line. Five settings, five disturbances, one mechanism."""
from __future__ import annotations

from .admit import OWNER
from .explore import Scenario
from .ledger import act
from .state import Cfg, Decl, State
from .worlds import OWN, run, take, world

PANEL = "panel/-"
SETTINGS = {
    "(1, all taken ended)": (3, {"takers": 1}),
    "(2, all taken ended)": (3, {"takers": 2}),
    "(all, one answer)": (3, {"line": ("answers", "one")}),
    "(all, all answers)": (3, {"line": ("answers", "all")}),
    "(5 members, 2 answers)": (5, {"line": ("answers", 2)}),
}
DISTURBANCES = ("cancel", "late answer", "replaced answer", "release", "silence")


def members(n: int) -> tuple:
    return tuple(f"p{i}" for i in range(1, n + 1))


def panel(c: Cfg, n: int, setting: dict) -> tuple:
    """A seat held by ``n`` members, and one task sent to it by the owner."""
    who = members(n)
    s = world(c, declare={"panel": Decl("panel", places=None, eligible=frozenset(who), lease=None)})
    s = run(s, *[take(p, "panel") for p in who])
    if "line" in setting:
        ask = (("expected", frozenset(who)), ("line", setting["line"]), ("default", "stop"))
        ev = ("act", act(OWN, "send", "q", as_seat=OWNER, to=PANEL, by=10, ask=ask))
    else:
        ev = ("act", act(OWN, "send", "q", as_seat=OWNER, to=PANEL, by=10, takers=setting["takers"]))
    s = run(s, ev)
    assert s.last[0] == "ok", s.last
    return s, max(s.tasks), who


def answer(p, tid, kind="yes", n=0):
    return ("act", act(p, "answer", f"{p}-a{n}", as_seat=PANEL, task=tid, kind=kind))


def outcome(tid):
    def f(s: State):
        t = s.tasks[tid]
        return (t.ending[:2] if t.ending else ("open",), len(t.answers))
    return f


def scenario(name: str, disturbance: str, c: Cfg | None = None) -> Scenario:
    n, setting = SETTINGS[name]
    s, tid, who = panel(c or Cfg(), n, setting)
    role = f"T{tid}"
    scripts = {p: [answer(p, tid)] for p in who}
    free, budget = None, {}
    if disturbance == "cancel":
        scripts["owner"] = [("act", act(OWN, "cancel", "c", as_seat=OWNER, task=tid))]
    elif disturbance == "late answer":
        scripts[who[-1]] = [answer(who[-1], tid), answer(who[-1], tid, "no", 1)]
    elif disturbance == "replaced answer":
        scripts[who[0]] = [answer(who[0], tid, "no"), answer(who[0], tid, "yes", 1)]
    elif disturbance == "release":
        scripts[who[0]] = [("act", act(who[0], "take", "tk", as_seat=PANEL, role=role)),
                           ("act", act(who[0], "release", "rl", as_seat=PANEL, role=role))]
    elif disturbance == "silence":
        scripts = {p: [answer(p, tid)] for p in who[:1]}
        free, budget = (lambda s: [("tick", 11)]), {"tick": 1}
    return Scenario(f"H3 {name} / {disturbance}", s, scripts, free=free, budget=budget,
                    props=("P1", "P2", "P4", "P6", "P7", "P12", "CHAIN"), collect=outcome(tid))

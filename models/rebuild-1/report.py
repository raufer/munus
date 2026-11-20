# SPDX-License-Identifier: Apache-2.0
"""Print what the explorer found: every switch on and off, the H3 grid, the walks."""
from __future__ import annotations

import random
import sys
import time

from kernel import h2, h3, h3_alt
from kernel import scenarios as S
from kernel.alphabet import alphabet, start
from kernel.explore import explore, show
from kernel.machine import Disabled, step
from kernel.props import PROPS, check

SWITCHES = [
    ("C1", "claims", lambda on: S.c1_claims(on), "P1"),
    ("C1", "the cap", lambda on: S.c1_cap(on), "CAP"),
    ("C2", "", lambda on: S.c2(on), "P3"),
    ("C3", "", lambda on: S.c3(on), "P10"),
    ("C4", "a hold, P10", lambda on: S.c4_hold(on, "P10"), "P10"),
    ("C4", "a hold, P8", lambda on: S.c4_hold(on, "P8"), "P8"),
    ("C5", "lost reply", lambda on: S.c5_reply(on), "RETRY"),
    ("C5", "retired task", lambda on: S.c5_retired(on), "P7"),
    ("C6", "", lambda on: S.c6(on), "L"),
    ("C6", "crash anywhere", lambda on: S.c6(on, crash_anywhere=True), "L"),
    ("C7", "", lambda on: S.c7(on), "P14"),
    ("C8", "", lambda on: S.c8(on), "P13"),
    ("C9", "", lambda on: S.c9(on), "P9"),
]


def switches() -> None:
    print("## The nine switches\n")
    total = 0
    for name, part, make, prop in SWITCHES:
        on, off = explore(make(True)), explore(make(False))
        total += on.states + off.states
        held = "holds" if on.ok() and on.complete else "FAILS"
        print(f"### {name} {part}".rstrip())
        print(f"- on: {held}; {on.states} states, {on.edges} steps, depth {on.depth}, exhaustive")
        if prop in off.violations:
            msg, tr = off.violations[prop]
            print(f"- off: {prop} fails after {len(tr)} events ({off.states} states searched): {msg}")
            print("```\n" + show(tr) + "\n```")
        else:
            print(f"- off: {prop} NOT violated ({off.line()})")
    print(f"\nStates explored over the switch scenarios: {total}\n")
    print("## Faults on one tell (every property, and L1 from every state)\n")
    from kernel.alphabet import FIXED
    from kernel.state import Cfg
    for kw in ({}, {"safe": True}, {"ticks": 2}, {"safe": True, "ticks": 2}):
        for label, c in (("fixes on", Cfg(**FIXED)), ("literal", Cfg())):
            rep = explore(S.faults(c, **kw))
            print(f"- {label}, {kw or 'default'}: {rep.line()}")
    print()


def grid() -> None:
    print("## H3 grid: (places, line) x disturbance\n")
    print("| Setting | " + " | ".join(h3.DISTURBANCES) + " |")
    print("|---|" + "---|" * len(h3.DISTURBANCES))
    total = 0
    for setting in h3.SETTINGS:
        cells = []
        for d in h3.DISTURBANCES:
            rep = explore(h3.scenario(setting, d))
            total += rep.states
            ends = sorted({(o[0][0] if o[0] != ("open",) else "open") for o in rep.outcomes})
            cells.append(f"{'ok' if rep.ok() and rep.complete else 'FAIL'} {rep.states}st: " + "/".join(ends))
        print(f"| {setting} | " + " | ".join(cells) + " |")
    print(f"\nStates explored over the grid: {total}. P1, P2, P4, P6, P7, P12 and the chain after every event.\n")


def walks(n: int, steps: int) -> None:
    seen, total, t0 = set(), 0, time.time()
    for seed in range(n):
        rng = random.Random(seed)
        s = start(witness_rule=bool(seed % 2))
        for _ in range(steps):
            evs = alphabet(s, rng)
            rng.shuffle(evs)
            for ev in evs:
                try:
                    t = step(s, ev)
                except Disabled:
                    continue
                bad = check(s, ev, t)
                if bad:
                    print("VIOLATION", bad[0], "seed", seed)
                    return
                total += 1
                s = t
                seen.add(hash(t.key()))
                break
    print(f"## Random walks\n\n{n} seeded walks of {steps} events over the whole alphabet "
          f"(faults included): {total} events, {len(seen)} distinct states, "
          f"{len(PROPS)} properties after each, no violation ({time.time() - t0:.0f}s).\n")


def counts() -> None:
    print("## H2 counts (facts / entries)\n")
    print("| Conversation | message kind | no message kind |")
    print("|---|---|---|")
    for name, row in h2.table().items():
        def cell(c):
            if "to open" in c:
                c = c["all attended"]
            extra = f", {c['working']} left working" if c.get("working") else ""
            return f"{c['facts']} / {c['entries']}{extra}"
        print(f"| {name} | {cell(row['message kind'])} | {cell(row['no message kind'])} |")
    print()
    print("## H3: two realisations of (all, one answer), three members\n")
    print("- places and a line:", h3_alt.places_and_line())
    print("- one custodian for each task:", h3_alt.one_custodian_each())


if __name__ == "__main__":
    n = int(sys.argv[1]) if len(sys.argv) > 1 else 400
    switches()
    grid()
    counts()
    walks(n, 100)

# SPDX-License-Identifier: Apache-2.0
"""H2: the message as a kind of fact. The same five conversations under both forms."""
from __future__ import annotations

from collections import Counter

from .ledger import act, digest_of
from .machine import step
from .props import check
from .state import Cfg, Decl, State
from .worlds import run, take, world

WHO = ("pa", "pb", "pc", "pd", "pe", "pf")


def seat(p: str) -> str:
    return f"ag/{p[1]}"


def start(h2: bool) -> State:
    d = Decl("ag", eligible=frozenset(WHO), lease=None)
    s = world(Cfg(H2=h2), declare={"ag": d})
    return run(s, *[take(p, "ag", p[1], door=f"d{p}") for p in WHO])


def go(s: State, *evs) -> State:
    for ev in evs:
        t = step(s, ev)
        bad = check(s, ev, t)
        assert bad == [], (ev, bad)
        s = t
    return s


def count(a: State, b: State) -> dict:
    ev = Counter(f.kind for k, f in b.facts.items() if k not in a.facts)
    tasks = [t for k, t in b.tasks.items() if k not in a.tasks]
    entries = Counter(e.act for e in b.entries[len(a.entries):])
    return {
        "tasks": len(tasks), "evidence": dict(sorted(ev.items())),
        "facts": len(tasks) + sum(ev.values()),
        "custodies": sum(1 for k in b.holds if k not in a.holds),
        "entries": sum(entries.values()), "by act": dict(sorted(entries.items())),
        "left open": sum(1 for t in tasks if t.ending is None),
        "working": sum(1 for t in tasks if t.ending is None and t.taken_on),
    }


def send(p, to, id, **kw):
    return ("act", act(p, "send", id, as_seat=seat(p), to=seat(to), by=500, **kw))


def attended(s: State, p: str) -> State:
    return go(s, ("courier",), ("door", p, seat(p), "taken"), ("show", p), ("endturn", p))


def tell(h2: bool) -> dict:
    a = start(h2)
    return count(a, attended(go(a, send("pa", "pb", "s")), "pb"))


def question(h2: bool) -> dict:
    a = start(h2)
    s = go(a, send("pa", "pb", "s"), ("courier",), ("door", "pb", seat("pb"), "taken"),
           ("show", "pb"))
    return count(a, go(s, ("tact", "pb", max(s.tasks), "answer"), ("endturn", "pb")))


def thirty_by_answers(h2: bool) -> dict:
    """Fifteen sends, each answered: thirty things said."""
    a = s = start(h2)
    for i in range(15):
        x, y = ("pa", "pb") if i % 2 == 0 else ("pb", "pa")
        s = go(s, send(x, y, f"s{i}"), ("courier",), ("door", y, seat(y), "taken"), ("show", y))
        s = go(s, ("tact", y, max(s.tasks), "answer"), ("endturn", y))
    return count(a, s)


def thirty_by_sends(h2: bool) -> dict:
    """Thirty sends, each a reply to the one before. With a message kind the reply is
    about the message. Without one the only thing to be about is the task."""
    a = s = start(h2)
    about = None
    for i in range(30):
        x, y = ("pa", "pb") if i % 2 == 0 else ("pb", "pa")
        s = go(s, send(x, y, f"s{i}", about=about))
        task = s.tasks[max(s.tasks)]
        about = ("fact", task.msg) if h2 else ("task", task.tid)
        if i:
            s = go(s, ("endturn", x))        # the turn that was shown the one before ends
        s = go(s, ("courier",), ("door", y, seat(y), "taken"), ("show", y))
    return count(a, go(s, ("endturn", y)))


def to_five(h2: bool) -> dict:
    a = start(h2)
    plan = act("pa", "send", "wide", as_seat=seat("pa"), wait=("plan",), by=500,
               to=tuple(seat(p) for p in WHO[1:]))
    s = go(a, ("act", plan),
           ("act", act("pa", "apply", "go", as_seat=seat("pa"), digest=digest_of(plan))),
           ("courier",))
    opened = count(a, s)
    for p in WHO[1:]:
        s = go(s, ("door", p, seat(p), "taken"), ("show", p), ("endturn", p))
    done = count(a, s)
    return {"to open": opened, "all attended": done}


def post_read_by_five(h2: bool) -> dict:
    a = start(h2)
    s = go(a, ("act", act("pa", "post", "po", as_seat=seat("pa"),
                          audience=tuple(seat(p) for p in WHO[1:]))))
    for p in WHO[1:]:
        s = go(s, ("read", p, seat(p)))
        assert ("fact", max(s.facts)) in s.g_reads[1]
    return count(a, s)


CASES = {
    "a tell that is attended": tell,
    "a question and its answer": question,
    "thirty turns: 15 sends, 15 answers": thirty_by_answers,
    "thirty turns: 30 sends, each about the last": thirty_by_sends,
    "a send to five": to_five,
    "a post read by five": post_read_by_five,
}


def table() -> dict:
    return {name: {"message kind": f(True), "no message kind": f(False)} for name, f in CASES.items()}

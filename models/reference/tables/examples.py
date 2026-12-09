# SPDX-License-Identifier: Apache-2.0
"""The examples of §1.5, §4.7, §6.3 and §6.7, written by running the model. `tables/write.py` puts each table into the
text, and `tests/test_examples_in_text.py` fails when the text and what this script writes differ.

Every row runs a scenario on the model and prints what came out: an amount left, an ending, or the refusal's code.
Run from `models/reference`: `uv run python tables/examples.py`, which prints the tables."""
import os
import sys

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))

from kernel import door as D, guards as G, holds as H, meters as M, rules as R, tasks as T  # noqa: E402
from kernel.world import Refused, World  # noqa: E402

ANA, BO, CY, DEE = ("agent", "ana"), ("agent", "bo"), ("agent", "cy"), ("agent", "dee")
SEAT = ("review", "space")


def space(guards=False):
    w = World()
    H.declare(w, "agent", "owner", carries=("witness",), scope="key", eligible="any", match="prefix")
    H.declare(w, "review", "owner", places=4, eligible="any")
    for p in ("ana", "bo", "cy", "dee"):
        w, _ = H.take(w, p, "agent", p)
    for p in ("bo", "cy", "dee"):
        w, _ = H.take(w, p, "review", "space", as_seat=("agent", p))
    if guards:
        G.default_guards(w)
    return w


def outcome(fn, *a, **kw):
    """`refused (code)`, or the world the act left."""
    try:
        return fn(*a, **kw)
    except Refused as r:
        return "refused (`%s`)" % r.code


def held_by_bo(w, amount):
    """ana gives bo a task R carrying `amount`; bo takes it and pulls it in turn `u`."""
    w, r = M.send_under(w, "ana", ANA, BO, "R", {"money": amount})
    return D.pull(T.take_task(w, "bo", r, via="agent"), "bo", BO, "u", fetch=[r]), r


def left(w, r):
    return "%s left" % G.shown(M.left(w, r, "money"))


def overruns(w):
    return "overrun at R" if M._m(w)["overruns"] else "no overrun"


def table(head, rows):
    out = ["| " + " | ".join(head) + " |", "|" + "---|" * len(head)]
    out += ["| " + " | ".join(r) + " |" for r in rows]
    return "\n".join(out)


# ---------------------------------------------------------------- §1.5
def budgets():
    rows = []
    w, r = held_by_bo(space(), 10)
    w1, _ = M.send_under(w, "bo", BO, CY, "x", {"money": 10}, turn="u")
    rows.append(["R carries 10; nothing used", "bo, in R's turn, sends with a budget of 10", "given; R has " + left(w1, r)])
    rows.append(["the same", "a budget of 11", outcome(M.send_under, w, "bo", BO, CY, "x", {"money": 11}, turn="u")])
    rows.append(["the same", "3 copies at one seat, 4 each", outcome(M.send_under, w, "bo", BO, SEAT, "x", {"money": 4}, copies=3, turn="u")])
    w3, _ = M.send_under(w, "bo", BO, SEAT, "x", {"money": 3}, copies=3, turn="u")
    rows.append(["the same", "3 copies at one seat, 3 each", "each copy carries 3; R has " + left(w3, r)])
    w4, _ = T.send_each(w, "bo", BO, [CY, DEE], "x", turn="u", budget={"money": 5})
    rows.append(["the same", "a selection of 2, 5 each", "each task carries 5; R has " + left(w4, r)])
    rows.append(["the same", "an ask stating a budget of 1", outcome(T.ask, w, "bo", BO, CY, "q", expected=[CY, DEE], line={"n": 1}, turn="u", budget={"money": 1})])
    wp, plan = T.plan_send(w, "bo", BO, [CY], "planned", turn="u", budget={"money": 6})
    rows.append(["the same", "a plan of 1 address, 6", "held: R has " + left(wp, r)])
    wc = M.record_cost(wp, "bo", BO, r, "money", 5)
    rows.append(["the plan holds 6", "a cost of 5 against R", overruns(wc) + "; R has " + left(wc, r)])
    wa, _ = T.apply_plan(wc, "bo", BO, plan["plan"])
    rows.append(["R overrun; the plan holds 6", "the plan's apply", "its task carries 6; nothing drawn; R has " + left(wa, r)])
    rows.append(["R overrun", "a send of 0", outcome(M.send_under, wc, "bo", BO, CY, "x", {"money": 0}, turn="u")])
    wt, _ = M.send_under(wc, "bo", BO, CY, "x", {"tokens": 3}, turn="u")
    rows.append(["R overrun", "a send of 3 on `tokens`", "given: nothing above carries `tokens`"])
    # reaching, passing once, never cleared
    w, r = held_by_bo(space(), 10)
    w, c = M.send_under(w, "bo", BO, CY, "C", {"money": 6}, turn="u")
    w = M.record_cost(w, "bo", BO, r, "money", 4)
    rows.append(["R carries 10; C was given 6", "a cost of 4 against R", overruns(w) + ": 4 used and 6 allotted reach 10"])
    w = M.record_cost(w, "bo", BO, r, "money", 1)
    n1 = sum(1 for e in w.entries if e["act"] == "overrun")
    w = M.record_cost(w, "bo", BO, r, "money", 1)
    n2 = sum(1 for e in w.entries if e["act"] == "overrun")
    rows.append(["then", "a cost of 1, then another of 1", "overruns recorded: %d after the first, still %d after the second" % (n1, n2)])
    w = T.complete(T.take_on(T.take_task(w, "cy", c, via="agent"), "cy", c), "cy", c)
    rows.append(["then", "C ends, having used nothing", "R has " + left(w, r) + "; " + overruns(w) + ", never cleared"])
    rows.append(["any", "a cost of −1", outcome(M.record_cost, w, "bo", BO, r, "money", -1)])
    # a late cost on an ended child
    w, r = held_by_bo(space(), 5)
    w, c = M.send_under(w, "bo", BO, CY, "C", {"money": 5}, turn="u")
    w = T.complete(T.take_on(T.take_task(w, "cy", c, via="agent"), "cy", c), "cy", c)
    w, _ = M.send_under(w, "bo", BO, DEE, "D", {"money": 5}, turn="u")
    w = M.record_cost(w, "cy", CY, c, "money", 3)
    rows.append(["R carries 5; C (5) ended; D (5) open", "a late cost of 3 against C", overruns(w) + ", and none at C; R has " + left(w, r)])
    w, r = held_by_bo(space(), 10)
    w, c = M.send_under(w, "bo", BO, CY, "C", {"money": 5}, turn="u")
    w = T.complete(T.take_on(T.take_task(w, "cy", c, via="agent"), "cy", c), "cy", c)
    w = M.record_cost(w, "cy", CY, c, "money", 7)
    at = sorted(k for k, _ in M._m(w)["overruns"])
    rows.append(["R carries 10; C (5) ended", "a late cost of 7 against C",
                 "it counts at C's own budget: overrun at %s; R has %s" % (" and ".join("C" if k == c else "R" for k in at) or "none", left(w, r))])
    # an ended child's open child
    w, r = held_by_bo(space(), 10)
    w, c = M.send_under(w, "bo", BO, CY, "C", {"money": 6}, turn="u")
    w = D.pull(T.take_on(T.take_task(w, "cy", c, via="agent"), "cy", c), "cy", CY, "v", fetch=[c])
    w, _ = M.send_under(w, "cy", CY, DEE, "G", {"money": 4}, turn="v")
    w = T.complete(w, "cy", c)
    rows.append(["R carries 10; C (6) gave G 4", "C ends; G is open", "R has " + left(w, r) + ": G stays allotted"])
    w, r = held_by_bo(space(), 10)
    w, c = M.send_under(w, "bo", BO, CY, "C", {"money": 6}, turn="u")
    w = D.pull(T.take_on(T.take_task(w, "cy", c, via="agent"), "cy", c), "cy", CY, "v", fetch=[c])
    w, _ = M.send_under(w, "cy", CY, DEE, "gated under C", {"money": 6}, turn="v", gate="approval")
    w = T.complete(w, "cy", c)
    rows.append(["R carries 10; C (6) has a gated send holding 6", "C ends; the send waits", "R has " + left(w, r) + ": the hold stays allotted"])
    w, r = held_by_bo(space(), 10)
    w, c = M.send_under(w, "bo", BO, CY, "C", {"money": 6}, turn="u")
    w = D.pull(T.take_on(T.take_task(w, "cy", c, via="agent"), "cy", c), "cy", CY, "v", fetch=[c])
    w, g = M.send_under(w, "cy", CY, DEE, "G", {"money": 5}, turn="v")
    w = D.pull(T.take_on(T.take_task(w, "dee", g, via="agent"), "dee", g), "dee", DEE, "x", fetch=[g])
    w, _ = M.send_under(w, "dee", DEE, ANA, "H", {"money": 4}, turn="x")
    w = T.complete(T.complete(w, "dee", g), "cy", c)
    rows.append(["R carries 10; C (6) gave G 5; G gave H 4", "G ends, then C; H is open", "R has " + left(w, r) + ": H stays allotted, two levels down"])
    w, r = held_by_bo(space(), 10)
    w = T.release_task(w, "bo", r)
    rows.append(["R carries 10; bo released R", "bo, naming R's turn, sends with a budget of 1", outcome(M.send_under, w, "bo", BO, CY, "x", {"money": 1}, turn="u")])
    return table(["Before", "The act", "What follows"], rows)


# ---------------------------------------------------------------- §4.7
def sets():
    rows = []
    w = World()
    H.declare(w, "agent", "owner", carries=("witness",), scope="key", eligible="any", places=2)
    for p, k in (("asker", "asker"), ("r1", "pool"), ("r2", "pool")):
        w, _ = H.take(w, p, "agent", k)
    w, s = T.send(w, "asker", ("agent", "asker"), ("agent", "pool"), "x", copies=2, line={"n": 1}, deadline=100)
    c1 = w.sets[s]["copies"][0]
    w = D.pull(T.take_task(w, "r1", c1, via="door"), "r1", ("agent", "pool"), "u", fetch=[c1])
    w = D.turn_ended(T.show(w, "r1", c1), "r1", ("agent", "pool"), "u")      # its turn is attended (§4.6)
    rows.append(["2 copies at a pool, line `one`", "a copy completed by attention", "the set ends `%s`" % w.sets[s]["ending"]])
    w = World()
    H.declare(w, "agent", "owner", carries=("witness",), scope="key", eligible="any")
    H.declare(w, "review", "owner", places=3, eligible="any")
    for p, k in (("p1", "k1"), ("p1", "k2"), ("p2", "k3"), ("asker", "asker")):
        w, _ = H.take(w, p, "agent", k)
    for p, k in (("p1", "k1"), ("p1", "k2"), ("p2", "k3")):
        w, _ = H.take(w, p, "review", "space", as_seat=("agent", k))
    base = w
    w, s = T.send(w, "asker", ("agent", "asker"), SEAT, "x", copies=2, line={"n": "all"}, deadline=100)
    a, b = w.sets[s]["copies"]
    w = T.complete(T.take_on(T.take_task(w, "p1", a, via="agent"), "p1", a), "p1", a)
    rows.append(["2 copies, line `all`; p1 attends two seats holding the seat", "p1 takes the second copy", outcome(T.take_task, w, "p1", b, via="agent")])
    w = T.complete(T.take_on(T.take_task(w, "p2", b, via="agent"), "p2", b), "p2", b)
    rows.append(["p1 completed one", "p2 completes the other", "the set ends `%s`" % w.sets[s]["ending"]])
    m = [("agent", "k1"), ("agent", "k2"), ("agent", "k3")]
    w, s = T.ask(base, "asker", ("agent", "asker"), m[0], "q", expected=m, line={"n": "all"}, deadline=100)
    w = T.answer(T.answer(T.answer(w, "p1", s, as_seat=m[0]), "p1", s, as_seat=m[1]), "p2", s, as_seat=m[2])
    n = len(w.sets[s]["answers"])
    w = H.courier(H.tick(w, 100))
    rows.append(["an ask to k1, k2 (p1) and k3 (p2), line `all`", "p1 answers as k1 and as k2; p2 as k3", "%d counted, not met; at the deadline `%s`" % (n, w.sets[s]["ending"])])
    w = space()
    w, s = T.send(w, "ana", ANA, SEAT, "x", copies=3, line={"n": "majority"}, deadline=100)
    for p, t in zip(("bo", "cy"), w.sets[s]["copies"]):
        w = T.complete(T.take_on(T.take_task(w, p, t, via="agent"), p, t), p, t)
    rows.append(["3 copies, line `majority`", "two completed", "the set ends `%s`" % w.sets[s]["ending"]])
    w = space()
    rows.append(["2 copies at one seat", "line `k_of_n(3)`", outcome(T.send, w, "ana", ANA, SEAT, "x", copies=2, line={"n": 3})])
    rows.append(["a selection of 2", "line `k_of_n(0)`", outcome(T.send_each, w, "ana", ANA, [BO, CY], "x", line={"n": 0})])
    rows.append(["a selection of 1", "line `one`", outcome(T.send_each, w, "ana", ANA, [BO], "x", line={"n": 1})])
    w, s = T.send(w, "ana", ANA, SEAT, "x", copies=2, line={"n": 2}, deadline=100)
    w, d = T.send(w, "ana", ANA, SEAT, "y", copies=2, line={"n": 2}, deadline=100, rest="detach")
    w = H.courier(H.tick(w, 100))
    rows.append(["two sets of 2 copies, nothing done, one `rest: detach`", "their deadline",
                 "each set `%s`; its copies `%s`, the detached ones `%s`" % (w.sets[s]["ending"], w.tasks[w.sets[s]["copies"][0]]["ending"], w.tasks[w.sets[d]["copies"][0]]["ending"])])
    return table(["Before", "The act", "What follows"], rows)


# ---------------------------------------------------------------- §6.3
def distinct():
    rows = []
    w = space()
    w, r = T.send(w, "ana", ANA, BO, "R")
    w = D.pull(T.take_task(w, "bo", r, via="agent"), "bo", BO, "u", fetch=[r])
    rows.append(["bo holds R", "bo witnesses R", outcome(R.witness, w, "bo", BO, r)])
    w, c = T.send(w, "bo", BO, CY, "C, opened under R", turn="u")
    w1 = R.witness(w, "cy", CY, r)
    w1 = T.take_task(w1, "cy", c, via="agent")
    void = [f.get("void", False) for f in w1.evidence if f["kind"] == "record"]
    rows.append(["cy witnessed R; C was opened under R", "cy takes C", "cy's record on R stops counting" if void == [True] else "it counts"])
    rows.append(["cy holds C, opened under R", "cy witnesses R", outcome(R.witness, w1, "cy", CY, r)])
    w = space()
    w, s = T.ask(w, "ana", ANA, BO, "q", expected=[BO, CY], line={"n": 2}, deadline=100)
    w = R.revoke_principal(T.answer(w, "bo", s, as_seat=BO), "owner", "bo")
    w = T.answer(w, "cy", s, as_seat=CY)
    rows.append(["an ask to bo and cy, line 2; bo answered", "bo is revoked; cy answers", "the ask ends `%s`: bo's answer stands" % w.sets[s]["ending"]])
    return table(["Before", "The act", "What follows"], rows)


# ---------------------------------------------------------------- §6.7
def guards():
    rows = []
    w = space(guards=True)
    seats = [("agent", "f/%d" % i) for i in range(11)]
    rows.append(["with the defaults", "a selection of 11", outcome(T.send_each, w, "ana", ANA, seats, "x")])
    w10, _ = T.send_each(w, "ana", ANA, seats[:10], "x")
    rows.append(["with the defaults", "a selection of 10", "admitted"])
    w = space(guards=True)
    w.counts["burst"] = None
    for i in range(30):
        w, _ = T.send(w, "ana", ANA, ("agent", "r/%d" % i), "m%d" % i)
    rows.append(["30 messages in the last hour (the burst set aside)", "a 31st", outcome(T.send, w, "ana", ANA, ("agent", "r/x"), "x")])
    w = H.tick(w, 3600)
    w, _ = T.send(w, "ana", ANA, ("agent", "r/y"), "y")
    rows.append(["the same 30, sent exactly an hour ago", "another", "admitted: the window holds what is less than an hour old"])
    w = space(guards=True)
    w.counts.update(rate=None, burst=None)
    for i in range(20):
        w, _ = T.send(w, "ana", ANA, BO, "e%d" % i)
    rows.append(["20 exchanges between ana and bo today", "a 21st", outcome(T.send, w, "ana", ANA, BO, "e")])
    w = space(guards=True)
    w.counts.update(rate=None, burst=None, pair=(1, 86400))
    w, _ = T.send(w, "ana", ANA, SEAT, "three", copies=3)
    rows.append(["a limit for a pair of 1", "3 copies to one seat, then another send", "the copies count once; the next send " + outcome(T.send, w, "ana", ANA, SEAT, "n")])
    w = space(guards=True)
    w.counts.update(rate=None, burst=None, pair=None, share=1)
    for i in range(20):
        w, t = T.send(w, "ana", ANA, BO, "t%d" % i)
    w, t = T.send(w, "ana", ANA, BO, "t20")
    rows.append(["20 unattended tasks at bo", "a 21st", "it is `gated` (%s)" % w.tasks[t]["gated"]])
    w = space(guards=True)
    w.counts.update(rate=None, burst=None, pair=None, unattended_cap=21)
    for i in range(10):
        w, t = T.send(w, "ana", ANA, BO, "t%d" % i)
    w, t = T.send(w, "ana", ANA, BO, "t10")
    rows.append(["a cap of 21; ana has 10 unattended at bo", "ana's 11th (past a half share, 10.5)", "it is `gated` (%s)" % w.tasks[t]["gated"]])
    w = space(guards=True)
    w.counts.update(rate=None, burst=None, pair=None)
    w, t = T.send(w, "ana", ANA, BO, "depth 1")
    depth = 1
    owner, seat, tid = "bo", BO, t
    nxt = {"bo": ("cy", CY), "cy": ("dee", DEE), "dee": ("ana", ANA), "ana": ("bo", BO)}
    while depth < 4:
        w = D.pull(T.take_task(w, owner, tid, via="agent"), owner, seat, "u%d" % depth, fetch=[tid])
        to_p, to_s = nxt[owner]
        w, tid = T.send(w, owner, seat, to_s, "depth %d" % (depth + 1), turn="u%d" % depth)
        owner, seat, depth = to_p, to_s, depth + 1
    w = D.pull(T.take_task(w, owner, tid, via="agent"), owner, seat, "u4", fetch=[tid])
    rows.append(["a chain of 4 tasks, the first sent under no turn (depth 1)", "a send under the fourth", outcome(T.send, w, owner, seat, nxt[owner][1], "depth 5", turn="u4")])
    w = space(guards=True)
    w, _ = T.send(w, "ana", ANA, BO, "the same")
    rows.append(["ana's message to bo, unattended", "the same message to bo", outcome(T.send, w, "ana", ANA, BO, "the same")])
    w = H.tick(w, 86400)
    w, _ = T.send(w, "ana", ANA, BO, "the same")
    rows.append(["the same, sent exactly 24 hours ago", "the same message to bo", "admitted"])
    return table(["Before", "The act", "What follows"], rows)


def generate():
    return {"budgets": budgets(), "sets": sets(), "distinct": distinct(), "guards": guards()}


if __name__ == "__main__":
    for name, t in generate().items():
        print("==", name)
        print(t)

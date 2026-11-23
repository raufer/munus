# SPDX-License-Identifier: Apache-2.0
"""Walks this model from a seed, one step at a time, for a replayer that may withdraw a step.

    uv run python record/walk.py      # from `models/reference`: JSON lines on standard input and output

The replayer writes `{"walk": {"seed": s, "steps": n}}`. This answers with a vector's head, in the conformance kit's
format (`docs/kit.md`), and then one step at a time: a line drawn from the model's state, taken through the driver
(`record/driver.py`), its ids named as the recorder names them (`record/record.py`, `record/places.py`), with every
read that is new or has changed since the step before, as a recorded vector states its reads. To each step the
replayer answers one line:

    {"kept": true}                      the step stands; the next is drawn from the state it leaves
    {"kept": true, "unread": [q, ...]}  it stands, and the reads named by these queries are never stated again
    {"withdrawn": true}                 the step is dropped, as if never drawn, and the walk draws again

In place of a step, it may give `{"known": clause}`: a step drawn on which an implementation that keeps to the text
answers otherwise than this model, by a ruling on the text, which is never walked; the replayer counts it and answers
`{"withdrawn": true}`. After `steps` steps, or once the draws run out, it answers `{"end": true}`, and waits for the
next walk. A model is a
pure state machine, so a step withdrawn leaves the state as it was; the seed alone fixes every draw, so the same seed
against the same replayer walks the same way.

The draws reach every input that the driver takes, and the settings start at the specification's defaults or with
no guard but repeats, one seed in two. What a replayer has not built it withdraws, so the walk keeps to what it has
built, and goes further as it builds more.
"""
import copy
import json
import os
import random
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
MODEL = os.path.dirname(HERE)
sys.path[:] = [MODEL] + [p for p in sys.path if os.path.abspath(p or os.curdir) not in (HERE, MODEL)]

from record import driver as DM  # noqa: E402
from record import places as P  # noqa: E402
from record import record as RC  # noqa: E402
from kernel import holds as H  # noqa: E402

PRINCIPALS = ("p1", "p2", "p3", "p4")
CONTENTS = ("a", "b", "c")
ROLES = ("review", "desk", "lock")
NO_LINES = {"rate": None, "burst": None, "limit for a pair": None, "hops": None, "unattended": None, "gated": None,
            "share": None}
DRAWS = 8                                               # draws a walk may make for each step it keeps


def agent(p):
    return "agent/k" + p[1:]


def live_holds(w):
    return [k for k, b in w.bindings.items() if b.get("live")]


def open_tasks(w):
    return [k for k, t in w.tasks.items() if t.get("ending") is None]


def declaration(rng):
    out = {"eligible": rng.choice(["any", "any", list(PRINCIPALS[:3])]),
           "places": rng.choice([1, 2, [0, 3], "any"])}
    for field, value in (("lease", 100), ("term", 300), ("delay", 50)):
        if rng.random() < 0.1:
            out[field] = value
    return out


def acts(rng, w, p):
    """Each act a principal may be drawn to make now, as a step's input, by its weight."""
    seat = agent(p)
    out = [(3, {"do": "act", "act": "take", "by": p, "seat": seat, "as": None}),
           (1, {"do": "act", "act": "take", "by": p, "seat": agent(rng.choice(PRINCIPALS)), "as": None}),
           (3, {"do": "act", "act": "take", "by": p, "as": seat,
                "seat": "%s/%s" % (rng.choice(ROLES), rng.choice(["space", "x"]))}),
           (4 if len(w.roles) < 3 else 1, {"do": "act", "act": "rule", "by": rng.choice(["owner", p]),
                                            "declares": "role",
                "name": rng.choice(ROLES), "declaration": declaration(rng), "as": None})]
    send = {"do": "act", "act": "send", "by": p, "as": seat, "content": rng.choice(CONTENTS),
            "to": rng.choice([agent(rng.choice(PRINCIPALS)), "%s/space" % rng.choice(ROLES)])}
    if rng.random() < 0.4:
        send["budget"] = {"money": rng.randrange(0, 12)}
    if rng.random() < 0.2:
        send["deadline"] = w.now + rng.randrange(10, 1000)
    holds = [k for k in live_holds(w) if w.bindings[k].get("holder") == ("agent", "k" + p[1:])]
    if holds and rng.random() < 0.25:
        send["capacity"] = rng.choice(holds)
    if rng.random() < 0.1:
        send["copies"], send["line"] = 2, rng.choice(["all", {"k_of_n": 1}])
    out.append((6, send))
    out.append((1, {"do": "act", "act": "ask", "by": p, "as": seat, "to": "review/space", "content": "?",
                    "expected": [agent(q) for q in PRINCIPALS[:3]], "line": "majority", "deadline": w.now + 100}))
    out.append((1, {"do": "act", "act": "post", "by": p, "as": seat, "audience": [agent(rng.choice(PRINCIPALS))],
                    "content": rng.choice(CONTENTS)}))
    tasks = open_tasks(w)
    if tasks:
        t = rng.choice(tasks)
        for weight, act, fields in ((2, "take", {"task": t}), (1, "answer", {"to": t}),
                                    (1, "report", {"task": t, "kind": "completion"}), (1, "release", {"task": t}),
                                    (1, "refuse", {"task": t}), (1, "cancel", {"task": t}),
                                    (1, "amend", {"task": t, "deadline": w.now + rng.randrange(10, 500)})):
            out.append((weight, dict({"do": "act", "act": act, "by": p, "as": seat}, **fields)))
        out.append((1, {"do": "signal", "signal": "pull", "by": p, "as": seat, "turn": "u%d" % rng.randrange(1, 3),
                        "fetch": [t]}))
        out.append((1, {"do": "signal", "signal": "cursor", "by": p, "shown": t}))
    for s in w.sets:
        out.append((1, {"do": "act", "act": "answer", "by": p, "as": seat, "to": s}))
    holds = live_holds(w)
    if holds:
        h = rng.choice(holds)
        out.append((1, {"do": "act", "act": "release", "by": p, "as": seat, "hold": h}))
        out.append((1, {"do": "act", "act": "revoke", "by": "owner", "as": None, "hold": h}))
        out.append((1, {"do": "signal", "signal": "heartbeat", "by": p, "hold": h}))
    return out


def draw(rng, w, n):
    """One step drawn from the model's state."""
    if n == 0:
        return {"do": "act", "act": "rule", "by": "owner", "declares": "role", "name": "agent",
                "declaration": {"scope": "key", "eligible": "any"}, "as": None}
    choices = [(2, {"do": "time", "advance": rng.choice([1, 10, 60, 600])}), (1, {"do": "courier"})]
    if rng.random() < 0.05:
        choices.append((1, {"do": rng.choice(["backup", "restore"])}))
    choices += acts(rng, w, rng.choice(PRINCIPALS))
    weights, steps = zip(*choices)
    return copy.deepcopy(rng.choices(steps, weights)[0])


# Where an implementation that keeps to the text gives another answer than this model, by a ruling on the text: each
# such step is given to the replayer as known, with its clause, and never walked.
HEARTBEAT = ("§3.1: a heartbeat on a binding from a principal that attends the seat that holds it, which the model "
             "takes from the binding's taker alone")
RELEASE = ("§8.1, step 4: a release, a refuse, a cancel, an amend, a report on work and a cost apply first what is "
           "due on the fact they name and on their author's own chain, which the model does not")
OTHER_SEAT = ("§2: an act on a task at another agent's seat its principal attends, made as the seat it names, which "
              "the text refuses and the model makes as the task's seat")
# The acts on a task the walk draws, by the field that names the task.
ON_A_TASK = {"take": "task", "answer": "to", "report": "task", "release": "task", "refuse": "task"}
TERM = ("§5: a hold whose lease and term have both run out ends at the first of its ends, its term, where the model "
        "ends it by its lease")
PRESENCE = "§3.2: a hold of a role whose lease presence breaks ends at its term, which the model never looks at"
CHAIN = ("§8.1, step 4, with §2: an act brings up to date its own chain and the holds that cover a place it would "
         "take, where the model ends a hold of its author's principal outside them")
REFUSED = ("§1.1: a refused act changes nothing, where the model answers it from the world an earlier act left "
           "standing")
SEAT = ("§8.1, steps 3 and 4: an act made as a seat its principal does not attend is refused before anything is "
        "brought up to date, where the model first ends a hold the act names")
MESSAGE = ("§1.1: an answer's entry names its task or set alone, where its message is a fact it made, so a read of "
           "that message binds nothing")
ANSWER_SET = ("§8.1, step 3: an answer naming a set, made as a seat its author does not attend, is refused before "
              "anything is brought up to date: of copies, or of an ask as no member of its expected set, `not_holder`, "
              "where the model refuses it `answer_a_copy` or `not_asked`; and of an ask as a member at the ask's "
              "deadline, `not_asked` with the ask's close not recorded, where the model records it first")
WORK = ("§3.2: an answer, a completion report, a refuse, a release and a take of an amendment are work under the hold "
        "of the task's seat they are made under, which starts the silence of a lease that work breaks again, where "
        "the model renews no lease for them")


def unapplied(w, raw):
    """The facts that an act names, its author's own chain among them, on which the model applies nothing that is due,
    where the text applies it first (§8.1, step 4, with §2): the hold or the task of a release; the task of a refuse, a
    cancel, an amend or a report on work; the task a cost is recorded on; and with each, the registration by which its
    author attends the seat it acts as and the bindings of the task's seat that its act on the task is made under. Empty
    for any other act, which the model brings up to date as the text does."""
    if raw.get("do") != "act":
        return set()
    act = raw.get("act")
    if act == "release":
        named = raw.get("hold", raw.get("task"))
    elif act in ("refuse", "cancel", "amend") or (act == "report" and raw.get("kind") != "completion"):
        named = raw.get("task")
    elif act == "witness" and isinstance(raw.get("cost"), dict):
        named = raw["cost"].get("task")
    else:
        return set()
    return {named} | attending(w, raw) | bound(w, raw)


def attending(w, raw):
    """The live registrations by which an act's author attends the seat it acts as, the first link of its chain (§2).
    Empty for an act that names no seat it acts as, which no act the walk draws on a task or a hold is: a guard, as
    `in_reach` keeps one."""
    acting = seat_of(raw.get("as"))
    if acting is None:
        return set()
    role, point = acting
    return {k for k, b in w.bindings.items() if b["live"] and b["holder"] == raw.get("by") and b["role"] == role
            and H.covers(w.roles[role]["match"], b["region"], point)}


def bound(w, raw):
    """The bindings of a task's seat that the seat an act of the task's holder is made as holds, where its author
    attends that seat: the link of its chain the act is made under, at a seat that parties hold (§2, §3.1, §4.4; §3.3,
    rule 5). Empty for any other act, a sender's among them, and where its author attends no such seat. It takes every
    binding of the seat that covers the task's seat, where the kernel acts under the one of exactly that seat if there
    is one: the two differ only for a role that declares a `match`, and the walk draws none."""
    t = w.tasks.get(raw.get(ON_A_TASK.get(raw.get("act"), ""))) if raw.get("do") == "act" else None
    if t is None or not attending(w, raw):
        return set()
    acting, (role, point) = seat_of(raw["as"]), t["to"]
    return {k for k, b in w.bindings.items() if b["holder"] == acting and b["role"] == role
            and H.covers(w.roles[role]["match"], b["region"], point)}


def unworked(w, raw):
    """Whether `raw` is an act on an open task that the text counts as work under the live hold of the task's seat its
    author acts under, a registration or a binding, of a role whose lease does not say presence breaks it, and that
    the model renews no lease for (§3.2): an answer, a completion report, a refuse, a release or a take of an
    amendment. The model renews a lease for a take and a report on work alone."""
    if raw.get("do") != "act":
        return False
    act = raw.get("act")
    field = {"answer": "to", "refuse": "task", "release": "task"}.get(act)
    if act == "report" and raw.get("kind") == "completion":
        field = "task"
    if act == "take" and "amend" in raw:
        field = "amend"
    t = w.tasks.get(raw.get(field)) if field is not None else None
    if t is None or not t.get("open"):
        return False
    b = DM.T._binding(w, raw.get("by"), t["to"])
    d = w.roles.get(b["role"], {}) if b is not None else {}
    return d.get("lease") is not None and not d.get("by_presence")


def seat_of(text):
    """The model's seat of a step's `<role>/<point>`, or none."""
    if not isinstance(text, str) or "/" not in text:
        return None
    role, point = text.split("/", 1)
    return role, point


def unattended(w, raw):
    """Whether `raw`, an answer naming a set, is made as a seat its author does not attend where the text and this
    model still part: a set of copies, or an ask as a seat that is no member of its expected set, which the text refuses
    `not_holder` at §8.1's step 3; or an ask as a member, refused `not_asked` by both, at the ask's deadline, whose
    close the text leaves unrecorded, being refused before step 4, and the model records first. An answer of an ask as
    a member before its deadline is refused `not_asked` by both, and walked."""
    answering = seat_of(raw.get("as"))
    if answering is not None and H.acts_as(w, raw.get("by"), answering):
        return False
    s = w.sets[raw["to"]]
    if s["expected"] is None or answering not in s["expected"]:
        return True
    try:
        _, observed = DM.step(w, raw)
    except Exception:                                   # nothing the step could do here
        return False
    return any(effect.get("id") == raw["to"] for entry in observed["entries"] for effect in entry.get("effects", []))


def in_reach(w, raw, b):
    """Whether the hold `b` is among what `raw` brings up to date by the text (§8.1, step 4, with §2): the fact it
    names, by its id or as its capacity; its author's chain at the seat it acts as, the registration by which it attends
    it, the binding that seat holds of the capacity it names, and the binding of the task's seat that an act of a task's
    holder is made under; or a hold that covers the place a take would take."""
    if b["id"] in (raw.get("hold"), raw.get("capacity")) or b["id"] in bound(w, raw):
        return True
    acting = seat_of(raw.get("as"))
    if acting is not None and acting[0] in w.roles:
        role, point = acting

        def registers(x):
            return (x["holder"] == raw.get("by") and x["role"] == role
                    and H.covers(w.roles[role]["match"], x["region"], point))
        if registers(b):
            return True
        lent = seat_of(raw.get("capacity"))
        if (lent is not None and b["holder"] == acting and b["role"] == lent[0] and lent[0] in w.roles
                and H.covers(w.roles[lent[0]]["match"], b["region"], lent[1])
                and any(x["live"] and registers(x) for x in w.bindings.values())):
            return True
    place = seat_of(raw.get("seat")) if raw.get("act") == "take" else None
    if place is not None and b["role"] == place[0] and place[0] in w.roles:
        return H.overlaps(w.roles[place[0]]["match"], b["region"], place[1])
    return False


def known(w, raw):
    """The clause by which an implementation that keeps to the text answers `raw` otherwise than this model, or none."""
    if raw.get("signal") == "heartbeat":
        b = w.bindings.get(raw.get("hold"))
        if b is not None and not isinstance(b["holder"], str) and b.get("principal") != raw["by"] and any(
                r.get("live") and r["holder"] == raw["by"] and (r["role"], r["region"]) == b["holder"]
                for r in w.bindings.values()):
            return HEARTBEAT
    t = w.tasks.get(raw.get(ON_A_TASK.get(raw.get("act"), ""))) if raw.get("do") == "act" else None
    if t is not None and isinstance(raw.get("as"), str):
        to = t["to"]
        if (DM.seat_t(raw["as"]) != to and isinstance(to, tuple) and w.roles.get(to[0], {}).get("scope") == "key"
                and DM.H.acts_as(w, raw["by"], to)):
            return OTHER_SEAT
    if raw.get("act") == "answer" and raw.get("to") in w.sets and unattended(w, raw):
        return ANSWER_SET
    named = unapplied(w, raw)
    if named:
        try:
            _, swept = DM.step(w, {"do": "courier"})
        except Exception:                               # nothing the courier could do here
            return None
        if any(effect.get("id") in named for entry in swept["entries"] for effect in entry.get("effects", [])):
            return RELEASE
    if raw.get("do") == "time":
        return None
    for b in w.bindings.values():
        d = w.roles[b["role"]]
        if b["live"] and d.get("by_presence") and d.get("term") is not None and w.now >= b["began"] + d["term"]:
            return PRESENCE
    try:
        after, observed = DM.step(w, raw)
    except Exception:                                   # nothing the step could do here
        return None
    if observed.get("outcome") == "refused" and len(after.entries) < len(w.entries):
        return REFUSED
    if observed.get("outcome") == "admitted" and unworked(w, raw):
        return WORK
    named = {effect.get("id") for entry in observed.get("entries", []) for effect in entry.get("effects", [])}
    if raw.get("act") == "answer" and any(m not in w.messages and m not in named for m in after.messages):
        return MESSAGE
    acting = seat_of(raw.get("as"))
    named = [raw.get("hold"), raw.get("capacity")]
    place = seat_of(raw.get("seat")) if raw.get("act") == "take" else None
    if place is not None and place[0] in w.roles:                 # a take names the holds that cover its place
        named += [bid for bid, b in w.bindings.items()
                  if b["role"] == place[0] and H.overlaps(w.roles[place[0]]["match"], b["region"], place[1])]
    if acting is not None and not H.acts_as(w, raw["by"], acting) and (any(
            w.bindings.get(bid, {}).get("live") and not after.bindings[bid]["live"] for bid in named)
            or (observed.get("refusal") or {}).get("code") == "superseded"):   # step 5's, after step 3's
        return SEAT
    for bid, b in w.bindings.items():
        d, ended = w.roles[b["role"]], after.bindings.get(bid)
        if (b["live"] and ended is not None and not ended["live"] and ended["how"] == "lapsed"
                and d.get("term") is not None and b["began"] + d["term"] < ended["ended_at"]):
            return TERM
    for bid, b in w.bindings.items():
        ended = after.bindings.get(bid)
        if b["live"] and ended is not None and not ended["live"] and not in_reach(w, raw, b):
            return CHAIN
    return None


class Walk:
    """One walk: the model's state, the names given so far, and the reads stated."""

    def __init__(self, seed, steps):
        self.rng = random.Random(seed)
        self.steps, self.made, self.draws = steps, 0, 0
        self.settings = {} if self.rng.random() < 0.5 else dict(NO_LINES)
        self.w = DM.new(self.settings)
        self.namer = RC.Namer()
        self.principals = set(PRINCIPALS) | {"owner"}
        self.last, self.stated, self.unread, self.raw = {}, {}, set(), {}
        self.head = {"vector": "walk-%d" % seed, "scenario": "a seeded walk of the reference model, seed %d" % seed,
                     "settings": self.settings}
        self.pending = None

    def candidate(self):
        """The next step, taken on a copy of the state and held until the replayer answers; none at the end. A step
        on which the model and the text are known to differ is given as `{"known": clause}` in its place."""
        while self.made < self.steps and self.draws < self.steps * DRAWS:
            raw = draw(self.rng, self.w, self.made)
            self.draws += 1
            clause = known(self.w, raw)
            if clause is not None:
                self.pending = None
                return {"known": clause}
            kept = (copy.deepcopy(self.namer.names), dict(self.namer.count), copy.deepcopy(self.last),
                    dict(self.stated), dict(self.raw))
            try:
                line, w2 = self.take(raw)
            except Exception:                           # an input the driver does not take, or one naming no id seen
                self.namer.names, self.namer.count, self.last, self.stated, self.raw = kept
                continue
            self.pending = (w2, kept)
            return line
        return None

    def take(self, raw):
        known_before = RC._known(self.w, self.principals)
        step = RC._sub_step(raw, known_before, self.namer)
        w2, obs = DM.step(self.w, raw)
        for en in obs["entries"]:                       # a reaction's id is derived by the plane, as the recorder has it
            if "id" in en:
                RC.REACTION_IDS[en["id"]] = "reaction"
        known = RC._known(w2, self.principals)
        known.update({k: v for k, v in known_before.items() if k not in known})
        expect = {"outcome": obs["outcome"]}
        for part in ("refusal", "receipt"):
            if part in obs:
                expect[part] = RC._sub(obs[part], known, self.namer, False, (part,))
        expect["entries"] = [RC._sub(en, known, self.namer, False, ("entry",)) for en in obs["entries"]]
        expect["reads"] = self.reads(w2, known)
        return dict(step=self.made + 1, **step, expect=expect), w2

    def reads(self, w2, known):
        """Every read the state allows or a step stated, whose answer is new or has changed, named."""
        queries = {json.dumps(q, sort_keys=True): q for q in DM.things(w2)}
        for key, q in self.stated.items():
            queries.setdefault(key, q)
        changed = []
        for key, q in queries.items():
            if key in self.unread:
                continue
            answer = DM.read(w2, q)
            if self.last.get(key, "\0absent") != answer:
                self.last[key] = copy.deepcopy(answer)
                changed.append((key, q, answer))
        named, pending = [], changed
        for _ in range(4):                              # a read may name a thing that another read binds first
            left = []
            for key, q, answer in pending:
                try:
                    query = RC._sub_query(q, known, self.namer)
                except RC.Unrecordable:
                    left.append((key, q, answer))
                    continue
                named.append({"read": query, "answer": RC._sub(answer, known, self.namer, False,
                                                               ("answer", P.kind_of(q)))})
                self.stated[key] = q
                self.raw[json.dumps(query, sort_keys=True)] = key
            if not left or len(left) == len(pending):
                pending = left
                break
            pending = left
        for key, _, _ in pending:
            self.last.pop(key, None)                    # never stated: it stays unread until something binds it
        return named

    def answered(self, reply):
        """Applies the replayer's answer to the step held."""
        w2, kept = self.pending
        self.pending = None
        if reply.get("withdrawn"):
            self.namer.names, self.namer.count, self.last, self.stated, self.raw = kept
            return
        self.w, self.made = w2, self.made + 1
        for query in reply.get("unread", []):
            key = self.raw.get(json.dumps(query, sort_keys=True))
            if key is not None:
                self.unread.add(key)
                self.stated.pop(key, None)
                self.last.pop(key, None)


def say(line):
    sys.stdout.write(json.dumps(line) + "\n")
    sys.stdout.flush()


def main():
    walk = None
    for text in sys.stdin:
        asked = json.loads(text)
        if "walk" in asked:
            walk = Walk(asked["walk"]["seed"], asked["walk"]["steps"])
            say(walk.head)
        elif walk is not None:
            if walk.pending is not None:                # after a known step, nothing is held
                walk.answered(asked)
        else:
            say({"end": True})
            continue
        line = walk.candidate() if walk is not None else None
        say(line if line is not None else {"end": True})


if __name__ == "__main__":
    main()

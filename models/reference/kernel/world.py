# SPDX-License-Identifier: Apache-2.0
"""The state of one space, and the switches that turn a rule of the contract off.

A reference model of the kernel specification, by the specification's author. It is a pure state
machine: every event returns a new World, and time is an input.
"""
import copy

PLANE = "plane"

# Each switch is one rule of the specification. True is the rule. False is what an earlier design left open.
SWITCHES = {
    "serialisable": True,          # C1: an act is judged and committed in one step
    "recheck_at_pass": True,       # C2: a gated act's capacity is read again when it passes
    "token_is_revision": True,     # C3: a token is (space generation, revision of the take)
    "chain_token": True,           # E2: the revision is that of the latest take in the chain of holds
    "distinct_later": True,        # E6: a record stops counting when its witness later takes custody
    "restart_live_only": True,     # E7: after an interruption only a lease that had not run out starts again
    "restore_advances_G": True,    # C4: a restore advances the space's generation
    "id_first": True,              # C5: the id is looked up before any rule
    "id_forever": True,            # C5: an id outlives its task
    "cursor_after_show": True,     # C6: the cursor that counts is reported after showing
    "brief_has_endings": True,     # C6: a brief includes what ended since the last cursor
    "registrant_only": True,       # C7: only an eligible principal takes an agent's seat
    "distinct_by_principal": True, # C8: distinct_from compares principals over the whole custody
    "reread_hits": True,           # C9: a search hit is read again through the projection
    "message_kind": True,          # H2: a send records a message and a task that refers to it
    "own_act_only": True,          # at a seat with several places, only a holder's own act takes a task
    # what the second model, rebuilt from version 2, found (specification version 3)
    "detach_deadline": True,       # a detached copy keeps the set's deadline, so it ends
    "unmet_ends_refused": True,    # every copy ended, the line unmet: the set ends `refused`, never `expired` early
    "pause_bounded": True,         # the pauses of a task never exceed its own length
    "overrun_recorded": True,      # a cost past the budget is recorded as an overrun, in the same step
    "judged_never_confers": True,  # a judged clause never gates a take, an assign or a grant
    # what version 4 of the specification adds
    "door_owns_unanswered": True,  # a hand that carried no content and got no answer counts towards no line of the task
    # what version 5 of the specification adds
    "line_distinct_at_a_seat": True,  # §4.7: a line counts distinct principals at one seat, and each address of a
                                      # selection on its own; False is version 4's rule, a distinct principal always
}


class Refused(Exception):
    def __init__(self, code, **details):
        super().__init__(code)
        self.code = code
        self.details = details


class World:
    def __init__(self, **switches):
        self.sw = dict(SWITCHES)
        self.sw.update(switches)
        self.G = 1                 # the space's generation
        self.rev = 0               # the revision
        self.now = 0               # ledger time
        self.entries = []          # the ledger
        self.ids = {}              # (author seat, id) -> (digest, kind, ref)
        self.roles = {}            # declared names: agents, kinds of claim, roles
        self.bindings = {}         # holds on seats
        self.tasks = {}            # what is owed
        self.sets = {}             # copies that a line closes together, and asks
        self.messages = {}         # what was said (when message_kind)
        self.evidence = []         # answers, posts, reports, records
        self.gated = {}            # acts that wait
        self.heads = {}            # seat -> list of things served
        self.cursors = {}          # (principal, seat) -> {"taken": n, "shown": n}  (signals)
        self.memory = {}           # principal -> what its process took in and has not shown (lost on a crash)
        self.seen = {}             # seat -> set of things an agent at that seat was shown
        self.grants = {}           # fact -> set of extra readers
        self.index = {}            # the search index: fact -> the audience as last indexed
        self.pending = {}          # acts judged and not yet committed (only when not serialisable)
        self.counts = {}           # measures, kept in the admitting step
        self.refusals = {}         # refusals, counted by code (signals)
        self.log = []              # a trace of events, for a failure report
        # what lies outside the ledger and survives a restore
        self.outside = {"resource_max": {}, "effects": [], "tokens_issued": [], "max_rev": 0,
                        "task_ids": {}, "reads": [], "took_effect": []}

    def clone(self):
        w = World.__new__(World)
        refusals = self.__dict__.pop("refusals")
        try:
            w.__dict__ = copy.deepcopy(self.__dict__)
        finally:
            self.refusals = refusals
        w.refusals = refusals                         # §1.1: counted outside the revision, so a refused act's count stays
        return w

    # ---- the ledger ----
    def entry(self, author, act, outcome="admitted", **effects):
        self.rev += 1
        self.outside["max_rev"] = max(self.outside["max_rev"], self.rev)
        e = {"G": self.G, "rev": self.rev, "time": self.now, "author": author, "act": act,
             "outcome": outcome, "effects": effects}
        self.entries.append(e)
        return e

    def refuse(self, code, **details):
        self.refusals[code] = self.refusals.get(code, 0) + 1   # counted; no entry, no revision
        raise Refused(code, **details)

    def serve(self, seat, kind, ref):
        """Advance a seat's head in the step that records the thing."""
        self.heads.setdefault(seat, []).append((kind, ref))

    def key(self):
        """A hashable summary of the state, for the explorer's visited set."""
        d = dict(self.__dict__)
        d.pop("log", None)
        return repr(sorted((k, repr(v)) for k, v in d.items()))

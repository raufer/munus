# SPDX-License-Identifier: Apache-2.0
"""For tests' set-ups only: the agent's seat a principal acts as, so that a test written before the surface named seats
can make the same act through it (§2). With a task, the seat through which the principal holds or held its custody;
otherwise the principal's own registration."""


def seat_of(w, principal, tid=None):
    t = w.tasks.get(tid) if tid is not None else None
    for c in reversed(t["custody"] if t is not None else []):
        if c["principal"] == principal:
            b = w.bindings[c["binding"]]
            return b["holder"] if not isinstance(b["holder"], str) else (b["role"], b["region"])
    for b in w.bindings.values():
        if b["live"] and b["holder"] == principal:
            return (b["role"], b["region"])
    return None


def attended(w, principal, tid):
    """A runtime's turn on one task, through the surface: it fetches the task in a turn of its own, shows it, and
    attends the turn as the agent's seat it holds the task through (§2, §4.6, §7)."""
    from kernel import surface as S
    seat, turn = w.tasks[tid]["to"], "turn-" + tid
    agents = seat if w.roles[seat[0]].get("scope") == "key" else seat_of(w, principal, tid)
    w = S.cursor(S.pull(w, principal, seat, turn, fetch=[tid], as_seat=agents), principal, tid)
    return S.attend(w, principal, agents, turn)


def set_lines(w, settings):
    """A test's settings: each line of §6.7 by the owner's `rule`, by its §6.7 name; anything else is a switch of the
    model's own (a form the text does not take), set directly, so that no scenario reads it."""
    from kernel import surface as S
    names = {v: k for k, v in S.LINES.items()}
    lines = {names.get(k, k): v for k, v in settings.items() if k in names or k in S.LINES}
    switches = {k: v for k, v in settings.items() if k not in names and k not in S.LINES}
    if lines:
        w = S.rule(w, "owner", "limit", **lines)
    if switches:
        w = w.clone()
        w.counts.update(switches)
    return w


def hold_seat(w, bid):
    """The seat a hold is released as: the seat that holds it, or the seat a registration is of."""
    b = w.bindings[bid]
    return b["holder"] if not isinstance(b["holder"], str) else (b["role"], b["region"])

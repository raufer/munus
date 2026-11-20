# SPDX-License-Identifier: Apache-2.0
"""H1: one declared hold. One code path, driven only by the declaration."""
import inspect
import re
from dataclasses import fields
from pathlib import Path

import pytest

from kernel import h1
from kernel import holding as H
from kernel.state import Decl

SCENARIOS = h1.scenarios()
SOURCE = Path(H.__file__).read_text()
SPEC = ("scope", "places", "on_full", "eligible", "entry", "lease", "keepalive", "term",
        "carries", "removable", "vacant", "cooloff")


@pytest.mark.parametrize("name", list(SCENARIOS))
def test_scenario(name):
    kind, d, facts = SCENARIOS[name]
    for got, want in facts:
        assert got == want, name


def test_the_path_never_learns_what_a_seat_is_for():
    """No function that takes, renews, ends or fences a hold receives the kind of
    seat, and the file has no word for one."""
    code = re.sub(r'"""[\s\S]*?"""|#.*', "", SOURCE)
    for word in ("agent", "claim", "custody", "task", "register", "binding", "role", "kind"):
        assert word not in code.lower(), word
    for f in (H.take, H.renew, H.end, H.fence, H.live, H.room, H.eligible):
        names = set(inspect.signature(f).parameters)
        assert not names & {"kind", "role", "what", "purpose"}, f.__name__


def census():
    """The fields of the declaration that the model reads, and where."""
    root = Path(H.__file__).parent
    used = {}
    for f in fields(Decl):
        where = [p.name for p in sorted(root.glob("*.py"))
                 if p.name not in ("state.py", "worlds.py", "h1.py", "h3.py", "scenarios.py")
                 and re.search(rf"\b(d|decl|role|decls\[[^\]]+\])\.{f.name}\b", p.read_text())]
        used[f.name] = where
    return used


def test_the_parameter_census():
    used = census()
    path = {n for n, where in used.items() if "holding.py" in where} - {"name"}
    assert path == {"matcher", "keys", "places", "on_full", "eligible", "entry", "lease", "term",
                    "cooloff", "delay", "eligible_holders_of", "offer_confers"}
    # needed and not in the table of §3.2 (scope there is "keys" and "matcher" here)
    extra = {n for n, where in used.items() if where} - set(SPEC) - {"keys", "name"}
    assert extra == {"matcher", "delay", "under", "eligible_holders_of", "offer_confers", "assigns"}
    # in the table and read by nothing in the model
    assert {n for n in SPEC if n != "scope" and not used[n]} == {"carries", "vacant"}


def test_what_v5s_fixed_settings_cannot_say():
    cannot = {name: h1.v5_can(kind, d) for name, (kind, d, _) in SCENARIOS.items()}
    assert {n: v for n, v in cannot.items() if v} == {
        "a stranger at an unattended key": ["eligible"],
        "a second principal asking for a key an engine attends by prefix": ["matcher"],
        "5 of 20 units": ["places"],
    }

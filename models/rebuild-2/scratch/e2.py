# SPDX-License-Identifier: Apache-2.0
"""Scratch: the shortest trace of E2, and a recount of E1 under the fixed reading of P19."""
import sys

sys.path.insert(0, ".")
import kernel.props2  # noqa: E402,F401
import kernel.props3  # noqa: E402,F401
from kernel import Client, Role, run, world  # noqa: E402
from kernel.explore import checked  # noqa: E402

for fixes in ((), ("p19_budget_less_used",), ("p19_budget_less_used", "cost_capped")):
    a, b = Client("a"), Client("b")
    s = run(world(fixes=fixes, agent=Role("agent", lease=None)), a.register(), b.register())
    s, bad = checked(s, [a("send", to="agent/b", budget=(("tokens", 4),), body="p"), a("cost", about=1, meter="tokens", amount=5)])
    print(fixes, "->", bad[2] if bad else None, s.reply.get("code"))

# SPDX-License-Identifier: Apache-2.0
"""Scratch: run stage 2 walks and tally which properties break. Usage: walk2.py [fix,fix]"""
import collections
import sys

sys.path.insert(0, ".")
import kernel.props2  # noqa: E402,F401
from kernel import Client, Role, run, world  # noqa: E402
from kernel.alphabets import stage2  # noqa: E402
from kernel.explore import walk  # noqa: E402
from kernel.props2 import liveness  # noqa: E402


def start(fixes=(), bugs=()):
    a, b, c = Client("a"), Client("b"), Client("c")
    return run(world(fixes=fixes, bugs=bugs, agent=Role("agent", lease=None), desk=Role("desk", kind="role", lo=1, hi=2)),
               a.register(), b.register(), c.register(), b("take", seat="desk/1"), c("take", seat="desk/1"))


if __name__ == "__main__":
    fixes = set(sys.argv[1].split(",")) if len(sys.argv) > 1 and sys.argv[1] else set()
    found, live = collections.Counter(), collections.Counter()
    for seed in range(200):
        s, bad = walk(start(fixes), stage2(), seed, 80)
        if bad:
            found[bad[1][0][:90]] += 1
        else:
            for m in liveness(s):
                live[m[:25]] += 1
    print(found.most_common(8))
    print(live.most_common(5))

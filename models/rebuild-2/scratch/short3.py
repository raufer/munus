# SPDX-License-Identifier: Apache-2.0
"""Scratch: the shortest literal stage 3 violation found by walks."""
import sys

sys.path.insert(0, ".")
sys.path.insert(0, "tests")
import time  # noqa: E402

from test_stage3_props import start  # noqa: E402

from kernel.alphabets import stage3  # noqa: E402
from kernel.explore import shortest  # noqa: E402

t0 = time.time()
out = shortest(start(fixes={"detach_deadline", "none_runs_to_deadline"})[0], stage3(), range(100), 70)
print(time.time() - t0)
if out:
    for ev in out[0]:
        print("  ", getattr(ev, "kind", type(ev).__name__), getattr(ev, "declared", ""))
    print(out[1])

# SPDX-License-Identifier: Apache-2.0
"""Stage 1: the checker holds on walks of the literal model, and each planted mistake is caught."""
import pytest

from kernel import Backup, Client, Courier, Restore, Role, Show, Tick, world
from kernel.alphabets import stage1
from kernel.explore import checked, walk

EXTRA = dict(rack=Role("rack", kind="footprint", scope="interval", hi=2, lease="work", delay=3),
             vault=Role("vault", kind="role", eligible=frozenset({"agent/a"}), term=25))


def scenario(bug):
    a, b = Client("a"), Client("b")
    start = [a.register(), b.register()]
    return {
        "overfill": start + [a("take", role="file", region=("prefix", "src")), b("take", seat="file/src/x")],
        "dead_chain": start + [Tick(11), a("take", seat="file/x")],
        "skip_due": start + [Tick(11), a("take", seat="file/x")],
        "dup_id": start + [start[0]],
        "time_back": start + [Tick(5), Tick(3)],
        "early_end": start + [Tick(8), Courier()],
        "restore_gen": [Backup()] + start + [Restore()],
        "token_binding_only": start + [a("take", seat="file/x"), a.register(incarnation=1), Show(1), Show(0)],
        "ineligible": start + [b("take", seat="vault/1")],
    }[bug]


CAUGHT_BY = {"overfill": "P1", "dead_chain": "P3", "skip_due": "P3", "dup_id": "P7", "time_back": "P8",
             "early_end": "P8", "restore_gen": "P8", "token_binding_only": "P10", "ineligible": "P14"}


@pytest.mark.parametrize("bug", sorted(CAUGHT_BY))
def test_a_planted_mistake_is_caught_and_the_literal_model_is_not(bug):
    _, bad = checked(world(bugs={bug}, **EXTRA), scenario(bug))
    assert bad is not None and any(b.startswith(CAUGHT_BY[bug] + ":") for b in bad[2]), bad
    _, bad = checked(world(**EXTRA), scenario(bug))
    assert bad is None, bad


def test_restore_gen_also_breaks_the_order_of_tokens():
    from kernel import step
    from kernel.props import check
    a, names = Client("a"), set()
    events = [a.register(), Backup(), a("take", seat="file/x"), a("take", seat="file/y"), a("take", seat="file/z"),
              Restore(), a.register(incarnation=1)]
    s = world(bugs={"restore_gen"})
    for ev in events:
        after = step(s, ev)
        names |= {b.split(":")[0] for b in check(s, ev, after)}
        s = after
    assert names == {"P8", "P10"}


@pytest.mark.parametrize("shared", [False, True])
def test_walks_of_the_literal_model_break_no_property_of_stage_1(shared):
    for seed in range(150):
        _, bad = walk(world(**EXTRA), stage1(shared_seat=shared), seed, 60)
        assert bad is None, (seed, bad[1], bad[0][-3:])


@pytest.mark.parametrize("bug", ["overfill", "skip_due", "dup_id", "early_end", "ineligible", "token_binding_only"])
def test_walks_find_each_planted_mistake(bug):
    found = [seed for seed in range(400)
             if walk(world(bugs={bug}, **EXTRA), stage1(), seed, 60)[1] is not None]
    assert found, bug

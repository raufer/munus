# SPDX-License-Identifier: Apache-2.0
"""Stage 1, §3.3 rule 3 and §9 clause 4: tokens, and a resource that keeps the largest."""
from kernel import Backup, Client, Courier, Heartbeat, Restore, Role, Show, Tick, run, world
from kernel.explore import checked


def claimed():
    a, b = Client("a"), Client("b")
    s = run(world(), a.register(), b.register(), a("take", seat="file/x"))
    return s, a, b


def test_a_new_runtime_at_a_seat_that_holds_a_claim_shows_a_larger_token():
    s, a, _ = claimed()
    s = run(s, a.register(incarnation=1))
    old, new = s.x["tokens"][0][2], s.x["tokens"][1][2]
    assert old == (1, 3) and new == (1, 4) and new > old
    s = run(s, Show(0))
    assert s.reply["outcome"] == "accepted"  # until the new runtime shows, the old one is accepted
    s = run(s, Show(1), Show(0))
    assert s.reply["outcome"] == "refused"


def test_a_resource_accepts_the_former_holder_until_a_later_one_has_shown():
    s, a, b = claimed()
    s = run(s, Tick(9), Heartbeat("b", "agent/b"), Tick(15), b("take", seat="file/x"))
    assert s.reply["outcome"] == "admitted" and s.holds[3].ended == "lease"
    s = run(s, Show(0))
    assert s.reply["outcome"] == "accepted"  # fencing is approximate outside the ledger
    s, bad = checked(s, [Show(1), Show(0)])
    assert bad is None and s.reply["outcome"] == "refused"


def test_after_a_restore_an_old_token_is_refused_once_the_resource_saw_the_new_generation():
    s, a, b = claimed()
    s = run(s, Backup(), Restore())
    assert all(h.ended == "restored" for h in s.holds.values())
    s = run(s, Show(0))
    assert s.reply["outcome"] == "accepted"  # the resource has not seen the new generation yet
    s = run(s, b.register(), b("take", seat="file/x"), Show(1), Show(0))
    assert s.x["tokens"][1][2][0] == 2 and s.reply["outcome"] == "refused"
    s = run(s, a("take", seat="file/y", gens=((1, 1),)))
    assert s.reply["code"] == "not_attending"  # the plane refuses the old hold at once


def test_A8_where_a_role_has_more_places_the_largest_token_refuses_a_live_co_holder():
    """`places` is `any` on a footprint by default. "A token says nothing between them", but
    the resource of the same paragraph keeps the largest it has seen."""
    a, b = Client("a"), Client("b")
    s = run(world(shared=Role("shared", kind="footprint", hi=None)), a.register(), b.register(),
            a("take", seat="shared/x"), b("take", seat="shared/x"), Show(1), Show(0))
    assert s.holds[3].ended is None and s.reply["outcome"] == "refused"


def test_A8_two_runtimes_of_a_pool_are_given_the_same_token():
    a, b = Client("a", "pool/p"), Client("b", "pool/p")
    s = run(world(), a.register(), b.register(), a("take", seat="file/x"), b.register(incarnation=1))
    assert s.x["tokens"][0][2] == (1, 3) and s.x["tokens"][1][2] == (1, 4)
    s = run(s, Show(1), Show(0))
    assert s.reply["outcome"] == "refused" and s.holds[1].ended is None  # a live runtime of the pool


def test_a_binding_stays_at_its_seat_when_the_runtime_is_replaced_by_another_principal():
    a = Client("a", "pool/p")
    s = run(world(), a.register(), a("take", seat="file/x"), Tick(11), Courier())
    assert s.holds[1].ended == "lease" and s.holds[2].ended == "lease"  # work lease, same silence
    s = run(world(shift=Role("shift", kind="role")), a.register(), a("take", seat="shift/1"), Tick(11), Courier())
    assert s.holds[1].ended == "lease" and s.holds[2].ended is None
    b = Client("b", "pool/p")
    s = run(s, b.register(), b("release", seat="shift/1"))
    assert s.reply["outcome"] == "admitted"  # b acts under a hold that a's take made

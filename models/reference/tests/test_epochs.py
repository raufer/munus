# SPDX-License-Identifier: Apache-2.0
"""What an epoch records (§6.1, law 3): who applied it, the digest of the plan it applied, and the commit its
author states, or that it states none."""
from kernel import holds as H, names as N, surface as S
from kernel.entry import stated
from kernel.world import World


def two():
    w = World()
    w = S.rule(w, "owner", "role", "agent", scope="key", eligible="any")
    w, _ = H.take(w, "p1", "agent", "k1")
    w, _ = H.take(w, "p2", "agent", "k2")
    return w


# ---- an epoch records who applied it, from which commit, and under which digest (§6.1, law 3) ----
def test_an_epoch_records_who_applied_it_from_which_commit_and_under_which_digest():
    w = N.declare_kind(two(), "owner", "note", fields={"topic"})
    w = N.apply_rules(w, "pipeline", digest="sha:9c41", commit="4f2e1a7")
    assert N.epoch_record(w, 2) == dict(applied_by="pipeline", commit="4f2e1a7", digest="sha:9c41")
    w = N.apply_rules(w, "owner", digest="sha:77aa")                  # from a terminal: no commit, and it says so
    assert N.epoch_record(w, 3) == dict(applied_by="owner", commit=None, digest="sha:77aa")
    assert stated(w.entries[-1])["digest"] == "sha:77aa"

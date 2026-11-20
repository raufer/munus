# SPDX-License-Identifier: Apache-2.0
"""H3: the two realisations of "(all, one answer)" for three members, side by side."""
from kernel import h3_alt


def test_places_and_a_line_against_one_custodian_for_each_task():
    a, b = h3_alt.places_and_line(), h3_alt.one_custodian_each()
    assert (a["tasks"], a["entries"], a["closed by"], a["late answer"]) == (1, 4, "close", "late")
    assert (b["tasks"], b["entries"], b["closed by hand"]) == (3, 10, 2)
    # what the second form cannot say without new rules
    assert b["late answer"] == ("refused", "closed")
    assert b["replaced answer"] == ("refused", "closed")
    assert h3_alt.replaced_under_places() == "replaced"

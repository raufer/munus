# SPDX-License-Identifier: Apache-2.0
"""§8.1's table of refusal codes, and the order of the checks within acts, are generated from this model
(`tables/refusals.py`). This fails when the model can refuse with a code that the table gives no section, or when
the text holds a table that the model, read now, does not give."""
import os

import pytest

import kernel  # noqa: F401  (this model's kernel)
import spec

GEN = spec.generator("refusals")
GEN["KERNEL"] = __import__("pathlib").Path(os.path.dirname(kernel.__file__))
GEN["scan"].__globals__["KERNEL"] = GEN["KERNEL"]


def test_every_code_the_model_can_refuse_with_has_a_section():
    made, _ = GEN["scan"]()
    assert sorted(set(made) - set(GEN["SECTION"])) == []


@pytest.mark.parametrize("name", ["codes", "orders"])
def test_the_texts_table_of_refusals_is_what_the_model_gives(name):
    spec_text = spec.text()
    assert GEN["generate"]()[name] in spec_text

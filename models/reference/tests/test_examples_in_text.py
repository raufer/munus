# SPDX-License-Identifier: Apache-2.0
"""The tables of examples in §1.5, §4.7, §6.3 and §6.7 are part of the rule, and each row was produced by running this
model (`tables/examples.py`). This fails when the text holds a table that the model, run now, does not write.

The kernel is imported first, so that the script runs against this copy of the model, a deliberate mistake's included;
`spec` finds the script and the text."""
import pytest

import kernel  # noqa: F401  (this model's kernel, before the script adds its own path)
import spec

EXAMPLES = spec.generated("examples")


@pytest.mark.parametrize("name", sorted(EXAMPLES))
def test_the_texts_table_of_examples_is_what_the_model_writes(name):
    spec_text = spec.text()
    assert EXAMPLES[name] in spec_text

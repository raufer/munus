# SPDX-License-Identifier: Apache-2.0
"""§1.1's table of entry forms is generated from this model (`tables/entries.py`), and every form's word is one of
§7's acts or of §8.2's reactions; §13's table of rules awaiting the model is generated from the marks
(`tables/awaiting.py`), and the text holds exactly those marks, each before its anchor."""
import kernel  # noqa: F401  (this model's kernel)
from kernel.entry import ACTS, REACTIONS

import spec

EN = spec.generator("entries")
AW = spec.generator("awaiting")


def spec_text():
    return spec.text()


def test_every_form_of_entry_names_a_word_of_the_text_and_the_text_holds_the_table():
    forms = EN["_forms"]()
    assert all(word in ACTS + REACTIONS for word, *_ in forms)
    assert EN["generate"]()["forms"] in spec_text()


def test_the_text_holds_exactly_the_marks_that_the_table_of_awaiting_rules_lists():
    text = spec_text()
    assert text.count(AW["MARK"].strip()) == len(AW["anchors"]())
    assert all(text.count((AW["MARK"].rstrip() + "\n\n" if a.startswith("#") else AW["MARK"]) + a) == 1   # before a heading: its own line
               for a in AW["anchors"]())
    assert AW["generate"]()["awaiting"] in text

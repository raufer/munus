# SPDX-License-Identifier: Apache-2.0
"""H2: the message as a kind of fact. Counts under both forms; P12 is checked on every step."""
from kernel import h2

T = h2.table()
ON, OFF = "message kind", "no message kind"


def test_p12_holds_under_both_forms_and_the_counts_are_as_reported():
    facts = {name: (row[ON].get("facts"), row[OFF].get("facts")) for name, row in T.items()
             if "facts" in row[ON]}
    entries = {name: (row[ON].get("entries"), row[OFF].get("entries")) for name, row in T.items()
               if "entries" in row[ON]}
    assert facts == {
        "a tell that is attended": (2, 1),
        "a question and its answer": (3, 2),
        "thirty turns: 15 sends, 15 answers": (45, 30),
        "thirty turns: 30 sends, each about the last": (60, 30),
        "a post read by five": (1, 1),
    }
    assert entries == {
        "a tell that is attended": (5, 5),
        "a question and its answer": (5, 5),
        "thirty turns: 15 sends, 15 answers": (75, 75),
        "thirty turns: 30 sends, each about the last": (150, 92),
        "a post read by five": (1, 1),
    }
    five = T["a send to five"]
    assert (five[ON]["to open"]["facts"], five[OFF]["to open"]["facts"]) == (7, 6)
    assert five[ON]["all attended"]["entries"] == five[OFF]["all attended"]["entries"] == 28


def test_what_only_the_message_kind_can_say():
    """A reply in the thread that takes on nothing. Without a message kind the only
    fact to be about is the task, and a message about a task to its sender takes it on."""
    row = T["thirty turns: 30 sends, each about the last"]
    assert (row[ON]["left open"], row[ON]["working"]) == (0, 0)
    assert (row[OFF]["left open"], row[OFF]["working"]) == (29, 29)

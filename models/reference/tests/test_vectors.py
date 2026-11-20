# SPDX-License-Identifier: Apache-2.0
"""The conformance kit's vectors, as `record/record.py` recorded them into `spec/vectors/`, held against this model, its
suite and the text: each replays through the surface and an edited one does not, the report accounts for every test, and
every section of the text is carried by a vector or marked as awaiting the model (§13). The recorder leaves these
tests out by name."""
import ast
import json
import re

from record import check

import spec

ROOT = spec.MODEL.parent.parent
VECTORS = ROOT / "spec" / "vectors"
REPORT = ROOT / "spec" / "recorded.json"
TESTS = spec.MODEL / "tests"
CITE = re.compile(r"§(\d+(?:\.\d+)?)")
HEADING = re.compile(r"^#{2,3} (\d+(?:\.\d+)?)\.? ", re.M)
CODE_ROW = re.compile(r"^\| `([a-z_]+)` \| (§[^|]*)\|", re.M)
STATUSES = ("recorded", "excluded", "unrecordable")


def vectors():
    """Returns each committed vector, by its file's name, as its list of lines."""
    return {path.name: [json.loads(line) for line in path.read_text().splitlines() if line.strip()]
            for path in sorted(VECTORS.glob("*.jsonl"))}


def suite():
    """Returns each test function of the suite, as `tests/<file>::<name>`, with its source and its module's docstring."""
    out = {}
    for path in sorted(TESTS.glob("test_*.py")):
        source = path.read_text()
        tree = ast.parse(source)
        module = ast.get_docstring(tree) or ""
        for node in tree.body:
            if isinstance(node, (ast.FunctionDef, ast.AsyncFunctionDef)) and node.name.startswith("test"):
                out["tests/%s::%s" % (path.name, node.name)] = (ast.get_source_segment(source, node) or "") + module
    return out


def unparametrised(test):
    """Returns a test's id without its parameters."""
    return re.sub(r"\[.*\]$", "", test)


def refusals(value, out):
    """Adds to `out` the code of every refusal that `value` expects."""
    if isinstance(value, dict):
        if isinstance(value.get("refusal"), dict) and "code" in value["refusal"]:
            out.add(value["refusal"]["code"])
        for inner in value.values():
            refusals(inner, out)
    elif isinstance(value, list):
        for inner in value:
            refusals(inner, out)
    return out


def leaves(text):
    """Returns each section of the text that holds no section below it, with the marks its own body holds."""
    spans = list(HEADING.finditer(text))
    found = {}
    for k, heading in enumerate(spans):
        end = spans[k + 1].start() if k + 1 < len(spans) else len(text)
        found[heading.group(1)] = text[heading.end():end].count("[awaits the model]")
    return {section: marks for section, marks in found.items()
            if not any(other.startswith(section + ".") for other in found)}


def awaiting(text):
    """Returns each section that §13's table of rules awaiting the model names."""
    table = text.split("**Rules awaiting the model**", 1)[1]
    rows = [line for line in table.splitlines()[1:] if line.startswith("|")]
    return {section for row in rows[2:] for section in CITE.findall(row.split("|")[2])}


def carried(text, recorded, tests):
    """Returns each section that a vector carries: one its test cites, in its own text or its module's docstring, or
    one that §8.1's table of codes puts a refusal it expects under."""
    codes = {code: set(CITE.findall(sections)) for code, sections in CODE_ROW.findall(text)}
    out = set()
    for lines in recorded.values():
        out |= set(CITE.findall(tests.get(unparametrised(lines[0]["scenario"]), "")))
        for code in refusals(lines[1:], set()):
            out |= codes.get(code, set())
    return out


def test_every_committed_vector_replays_through_the_surface():
    """Every committed vector is what this model observes, step for step and read for read.

    Scenario: every vector under `spec/vectors/`, each replayed into a fresh space through the model's surface, by the
    recorder's driver, each name bound at first sight and every read stated so far asked again after every step (§13).

    Expected behavior:
    - there is at least one vector;
    - no vector differs from the model: none has a first difference.
    """
    recorded = vectors()
    differ = []
    for name, lines in recorded.items():
        try:
            check.vector(lines)
        except check.Mismatch as mismatch:
            differ.append("%s: %s" % (name, mismatch))

    assert recorded
    assert differ == []


def test_a_vector_edited_by_one_value_differs_from_the_model_at_that_value():
    """A vector edited by one value differs from the model at that value, and at no earlier one.

    Scenario: the committed vector of a budget refused on a joined message, whose first step's one entry is at
    revision 1, and a copy of it whose entry is at revision 2, each replayed through the model's surface.

    Expected behavior:
    - the vector as committed replays with no difference;
    - the copy differs at `step 1 entries[0].revision`: expected 2, got 1.
    """
    lines = vectors()["test_budgets__test_a_budget_on_a_joined_message_is_refused.jsonl"]
    edited = json.loads(json.dumps(lines))
    edited[1]["expect"]["entries"][0]["revision"] = 2

    check.vector(lines)
    try:
        check.vector(edited)
        said = None
    except check.Mismatch as mismatch:
        said = str(mismatch)

    assert said == "step 1 entries[0].revision: expected 2, got 1"


def test_the_report_accounts_for_every_test_of_the_suite():
    """The report accounts for every test of the suite, and names every committed vector.

    Scenario: `spec/recorded.json`, which the recorder writes with one row for each test it ran, beside the test
    functions of this suite, read from its source, and the files under `spec/vectors/`.

    Expected behavior:
    - every row is recorded, excluded or unrecordable; a recorded row names its vectors, and every other row its
      reason;
    - every test function of the suite has a row, and every row names a test function of the suite;
    - each test of this file is excluded as a holder of the vectors, which no recording made;
    - the vectors that the recorded rows name are the files under `spec/vectors/`, each once.
    """
    rows = json.loads(REPORT.read_text())
    tests = suite()
    named = [vector for row in rows for vector in row.get("vectors", [])]
    holders = [test for test in tests if test.startswith("tests/test_vectors.py::")]

    assert [row["test"] for row in rows if row["status"] not in STATUSES
            or (row["status"] == "recorded") != bool(row.get("vectors"))
            or (row["status"] != "recorded") != bool(row.get("reason"))] == []
    assert sorted(set(tests) - {unparametrised(row["test"]) for row in rows}) == []
    assert sorted({unparametrised(row["test"]) for row in rows} - set(tests)) == []
    assert [(row["test"], row["status"], row.get("reason")) for row in rows if row["test"] in holders] == [
        (test, "excluded", "holds the recorded vectors against the model: it is no scenario") for test in sorted(holders)]
    assert sorted(name + ".jsonl" for name in named) == sorted(vectors())


def test_every_section_of_the_text_carries_a_vector_or_a_mark():
    """Every section of the text is carried by a vector, or marked as a rule awaiting the model.

    Scenario: each section of `docs/spec/kernel.md` that holds no section below it; the committed vectors, each
    carrying the sections that the test it was recorded from cites, in its own text or its module's docstring, and
    those that §8.1's table of codes puts each refusal it expects under; and the marks `[awaits the model]` in each
    section, with the sections that §13's table of rules awaiting the model names.

    Expected behavior:
    - the text holds sections, and the table of rules awaiting the model names some;
    - no section is carried by no vector and marked by nothing.
    """
    text = spec.text()
    sections = leaves(text)
    named = awaiting(text)
    held = carried(text, vectors(), suite())

    assert sections and named
    assert [section for section, marks in sections.items()
            if section not in held and not marks and section not in named] == []

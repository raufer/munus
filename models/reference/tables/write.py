# SPDX-License-Identifier: Apache-2.0
"""Writes the specification's generated tables again, each from its generator in this folder, run against this
model, into `docs/spec/kernel.md`.

A table is found in the text by its header row, and the rows that follow it up to the first line that is not a row
are replaced. Tables that share a header are written in the order the generator gives them, which is the text's.
A table whose header is not in the text, as many times as the generator gives it, is not written, and the script
says so and exits 1: place it by hand once, and it is found from then on.

Run from `models/reference`: `uv run python tables/write.py`; `uv run python tables/write.py --check`, which
writes nothing and exits 1 when a table in the text is not what its generator writes now; or
`uv run python tables/write.py cases`, which runs the writer's own cases.
"""
import pathlib
import runpy
import sys

HERE = pathlib.Path(__file__).resolve().parent
TEXT = HERE.parent.parent.parent / "docs" / "spec" / "kernel.md"
GENERATORS = ("awaiting", "entries", "examples", "heads", "judged_gate", "reads", "refusals", "sequences",
              "two_ways")


def tables():
    """Returns every generated table, as (generator, name, table), in the generators' order."""
    out = []
    for name in GENERATORS:
        for key, table in runpy.run_path(str(HERE / (name + ".py")), run_name=name)["generate"]().items():
            out.append((name, key, table))
    return out


def blocks(lines, header):
    """Returns (first, last) for each table of the text whose header row is `header`, in the text's order."""
    out = []
    for i, line in enumerate(lines):
        if line == header:
            j = i
            while j < len(lines) and lines[j].startswith("|"):
                j += 1
            out.append((i, j))
    return out


def write(text, generated):
    """Returns the text with each generated table in place, and what could not be placed."""
    lines = text.split("\n")
    by_header, missing = {}, []
    for name, key, table in generated:
        by_header.setdefault(table.split("\n")[0], []).append((name, key, table))
    edits = []
    for header, made in by_header.items():
        found = blocks(lines, header)
        if len(found) != len(made):
            missing += ["%s: %s (its header is in the text %d times, for %d tables)" % (name, key, len(found), len(made))
                        for name, key, _ in made]
            continue
        edits += [(first, last, table.split("\n")) for (first, last), (_, _, table) in zip(found, made)]
    for first, last, rows in sorted(edits, reverse=True):
        # prose that follows the last row on its own line, after its last `|`, stays where it was
        after = lines[last - 1][lines[last - 1].rindex("|") + 1:]
        lines[first:last] = rows[:-1] + [rows[-1] + after]
    return "\n".join(lines), missing


CASES = [
    # (what holds, the text, the generated tables as (generator, name, table), the text written, what is not placed)
    ("a table is written in place of the one under its header, all its rows, and the prose and a table of another "
     "header stay",
     "a\n\n| H | J |\n|---|---|\n| x | 0 |\n\n| H | I |\n|---|---|\n| old | 1 |\n| old | 2 |\n| old | 3 |\n| old | 4 |\n\nb",
     [("g", "t", "| H | I |\n|---|---|\n| new | 2 |\n| more | 3 |")],
     "a\n\n| H | J |\n|---|---|\n| x | 0 |\n\n| H | I |\n|---|---|\n| new | 2 |\n| more | 3 |\n\nb", []),
    ("tables that share a header are written in the generator's order, which is the text's",
     "| H |\n|---|\n| 1 |\n\nx\n\n| H |\n|---|\n| 2 |", [("g", "a", "| H |\n|---|\n| one |"), ("g", "b", "| H |\n|---|\n| two |")],
     "| H |\n|---|\n| one |\n\nx\n\n| H |\n|---|\n| two |", []),
    ("prose on the last row's line, after its last `|`, stays on that line",
     "| H |\n|---|\n| 1 | A sentence.\nc", [("g", "t", "| H |\n|---|\n| 2 |")],
     "| H |\n|---|\n| 2 | A sentence.\nc", []),
    ("a table that grows leaves the tables after it where they were",
     "| A |\n|---|\n| 1 |\n\n| B |\n|---|\n| 2 |",
     [("g", "a", "| A |\n|---|\n| 1 |\n| 1b |\n| 1c |"), ("h", "b", "| B |\n|---|\n| two |")],
     "| A |\n|---|\n| 1 |\n| 1b |\n| 1c |\n\n| B |\n|---|\n| two |", []),
    ("a header that the text holds more often than the generator gives it is not written, and is named",
     "| H |\n|---|\n| 1 |\n\n| H |\n|---|\n| 2 |", [("g", "t", "| H |\n|---|\n| 3 |")],
     "| H |\n|---|\n| 1 |\n\n| H |\n|---|\n| 2 |", ["g: t (its header is in the text 2 times, for 1 tables)"]),
    ("a table whose header is not in the text is not written, and is named",
     "| H |\n|---|\n| 1 |", [("g", "t", "| K |\n|---|\n| 2 |")],
     "| H |\n|---|\n| 1 |", ["g: t (its header is in the text 0 times, for 1 tables)"]),
]


def cases():
    """Runs the writer's own cases, and prints each that fails."""
    failed = 0
    for what, text, generated, expected, missing in CASES:
        if write(text, generated) != (expected, missing):
            print("fails: " + what)
            failed += 1
    print("%d cases, %d failed" % (len(CASES), failed))
    return 1 if failed else 0


def main(argv):
    if "cases" in argv:
        return cases()
    text = TEXT.read_text()
    written, missing = write(text, tables())
    for m in missing:
        print("not placed: " + m)
    if "--check" in argv:
        if written != text:
            print("%s holds a table that its generator does not write now." % TEXT.name)
            return 1
        return 1 if missing else 0
    TEXT.write_text(written)
    print("written: %s" % ("nothing changed" if written == text else "the tables of " + TEXT.name))
    return 1 if missing else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

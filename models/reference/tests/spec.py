# SPDX-License-Identifier: Apache-2.0
"""Where the suite finds the specification and the generators of its tables, for every test that reads either.

The text is `docs/spec/kernel.md` from the repository's root, three folders above this one. A generator is a script
of this model's `tables/`, run against this model's kernel, which the suite has imported before it."""
import pathlib
import runpy

MODEL = pathlib.Path(__file__).resolve().parent.parent
TEXT = MODEL.parent.parent / "docs" / "spec" / "kernel.md"


def text():
    """Returns the specification's text."""
    return TEXT.read_text()


def generator(name):
    """Returns the names that the generator `tables/<name>.py` defines, run now."""
    return runpy.run_path(str(MODEL / "tables" / (name + ".py")), run_name=name)


def generated(name):
    """Returns the tables that the generator `tables/<name>.py` writes, by name, run now."""
    return generator(name)["generate"]()

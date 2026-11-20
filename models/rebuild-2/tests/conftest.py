# SPDX-License-Identifier: Apache-2.0
"""Counts what the suite explored, and prints it at the end of the run (`pytest -q -s` shows it)."""
import kernel.explore as X

COUNT = {"steps": 0, "walks": 0, "orders": 0}
_step, _walk = X.step, X.walk


def step(state, event):
    COUNT["steps"] += 1
    return _step(state, event)


def walk(*args, **kwargs):
    COUNT["walks"] += 1
    return _walk(*args, **kwargs)


X.step, X.walk = step, walk


def pytest_terminal_summary(terminalreporter):
    terminalreporter.write_line(f"explored: {COUNT['walks']} walks, {COUNT['steps']} checked steps")

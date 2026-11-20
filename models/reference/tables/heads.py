# SPDX-License-Identifier: Apache-2.0
"""The table of what a seat's head holds (§4.6), generated from the model's code: each place the model serves something
to a seat, by its word, to whom and in which step. `WHEN` gives the text's words for each place; the generator fails
when the model serves from a place `WHEN` does not name, so the table stays whole.
`tables/write.py` puts the table into the text. Run from `models/reference`: `uv run python tables/heads.py`"""
import ast
import os
import pathlib
import sys

KERNEL = pathlib.Path(os.path.dirname(os.path.abspath(__file__))).parent / "kernel"

# (module, function, word) -> (served to, in the step of)
WHEN = {
    ("tasks", "_new_task", "task"): ("the address", "a task's opening, unless it waits at a cap"),
    ("guards", "start_gated", "task"): ("the address", "the start of a task that waited at a cap"),
    ("tasks", "_join", "joined"): ("the task's other party", "a joined message"),
    ("tasks", "answer", "joined"): ("the task's sender", "an answer"),
    ("tasks", "ask", "ask"): ("the seat the ask is to", "the ask"),
    ("tasks", "_defaults", "ask"): ("the next seat of the escalation", "an escalation"),
    ("tasks", "_serve_ending", "ending"): ("the task's sender, or its set for a copy", "a task's end"),
    ("tasks", "_close_set", "ending"): ("the set's sender", "a set's close"),
    ("tasks", "_open_now", "ending"): ("the act's author", "a gated act's end at its pass"),
    ("tasks", "tasks_due", "ending"): ("the act's author", "a gated act's expiry"),
    ("tasks", "_defaults", "ending"): ("the act's author", "a default of `stop`"),
    ("tasks", "apply_plan", "ending"): ("the plan's author", "a plan's end at its apply"),
    ("tasks", "read_again", "ending"): ("the act's author", "a gated act's end at its pass"),
    ("rules", "revoke_principal", "ending"): ("the act's author", "a revoke of its author"),
    ("judged", "_end", "ending"): ("the act's author", "a judged gate's end"),
    ("tasks", "tasks_due", "unanswered"): ("the task's address", "a question's time to reply running out"),
    ("door", "_set_aside", "aside"): ("the task's sender, and the scope's `owner` seat, whose head is read as `owner`", "a task set aside"),
    ("door", "_unknown", "unreached"): ("the registration's seat", "the start of `unreached`"),
    ("holds", "commit_take", "crossing"): ("each holder of the two holds", "a take that crosses another hold"),
    ("judged", "_wait_on", "judged-gate"): ("each seat of the judging role, or of `vacant` where none is held",
                                         "a send that a judged clause gates, one clause after another"),
    ("judged", "on_silence_due", "judged-gate"): ("each seat of `vacant`", "an escalation on silence"),
    ("judged", "_react", "record-below-floor"): ("the act's author", "a judged record below its floor"),
    ("wakes", "serve_notice", "notice"): ("the subscriber's seat", "a notice that a subscription serves"),
}


def sites():
    out = set()
    for p in sorted(KERNEL.glob("*.py")):
        tree = ast.parse(p.read_text())
        for fn in ast.walk(tree):
            if not isinstance(fn, ast.FunctionDef):
                continue
            for node in ast.walk(fn):
                if (isinstance(node, ast.Call) and getattr(node.func, "attr", None) == "serve" and len(node.args) >= 2
                        and isinstance(node.args[1], ast.Constant)):
                    inner = [f for f in ast.walk(fn) if isinstance(f, ast.FunctionDef) and f is not fn
                             and node in list(ast.walk(f))]
                    out.add((p.stem, (inner[0] if inner else fn).name, node.args[1].value))
    return out


def generate():
    found = sites()
    missing = sorted(found - set(WHEN))
    if missing:
        sys.exit("heads: places the table does not name: %r" % missing)
    rows = {}
    for key in sorted(found):
        to, when = WHEN[key]
        rows.setdefault((key[2], to), []).append(when)
    lines = ["| Word | Served to | In the step of |", "|---|---|---|"]
    for (word, to), whens in sorted(rows.items()):
        lines.append("| `%s` | %s | %s |" % (word, to, "; ".join(dict.fromkeys(whens))))
    return {"heads": "\n".join(lines)}


if __name__ == "__main__":
    print(generate()["heads"])

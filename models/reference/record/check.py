# SPDX-License-Identifier: Apache-2.0
"""Holds one recorded vector against this model: its inputs replayed through the driver, every observation compared.

It compares as `docs/kit.md` says a replay compares: a name binds at first sight to the value at its place, and must
stand for that one value after; an object in an expectation lists the keys compared; a list is compared item by item;
numbers are the same when equal. Every read stated so far is asked again after every step. The first difference is a
`Mismatch`, with the step and the observation where it was found. After every step, the model's state holds §1.1's
law on for whom an entry is made, or that too is a `Mismatch`.
"""
import json

from kernel import props
from record import driver


class Mismatch(Exception):
    """The first observation of a vector that the model does not give."""


class Names:
    """The names a vector gives to the ids the model makes: bound at first sight, one value each."""

    def __init__(self):
        self.value, self.name = {}, {}

    def put(self, x, where):
        """Returns `x` with each name replaced by the value it is bound to."""
        if isinstance(x, str) and x.startswith("@"):
            if x not in self.value:
                raise Mismatch("%s: the name %s is used before anything bound it" % (where, x))
            return self.value[x]
        if isinstance(x, list):
            return [self.put(y, where) for y in x]
        if isinstance(x, dict):
            return {k: self.put(v, where) for k, v in x.items()}
        return x

    def match(self, want, got, where):
        """Raises `Mismatch` unless `got` is the same as `want`; a name in `want` binds to what stands in its place."""
        if isinstance(want, str) and want.startswith("@"):
            key = json.dumps(got, sort_keys=True)
            if want in self.value:
                if self.value[want] != got:
                    raise Mismatch("%s: %s is %r, and here %r" % (where, want, self.value[want], got))
            elif key in self.name:
                raise Mismatch("%s: %r is already %s, not %s" % (where, got, self.name[key], want))
            else:
                self.value[want], self.name[key] = got, want
        elif isinstance(want, dict):
            if not isinstance(got, dict):
                raise Mismatch("%s: expected an object, got %r" % (where, got))
            for k, v in want.items():
                if k not in got:
                    raise Mismatch("%s: `%s` is missing" % (where, k))
                self.match(v, got[k], "%s.%s" % (where, k))
        elif isinstance(want, list):
            if not isinstance(got, list) or len(got) != len(want):
                raise Mismatch("%s: expected %d items, got %r" % (where, len(want), got))
            for i, (a, b) in enumerate(zip(want, got)):
                self.match(a, b, "%s[%d]" % (where, i))
        elif _number(want) and _number(got):
            if want != got:
                raise Mismatch("%s: expected %r, got %r" % (where, want, got))
        elif want != got or type(want) is not type(got):
            raise Mismatch("%s: expected %r, got %r" % (where, want, got))


def _number(x):
    return isinstance(x, (int, float)) and not isinstance(x, bool)


def vector(lines):
    """Replays the vector in `lines`, its head first, through the model; raises `Mismatch` at its first difference."""
    names = Names()
    state = driver.new(lines[0].get("settings", {}))
    standing = {}
    for line in lines[1:]:
        where = "step %d" % line["step"]
        given = {k: v for k, v in line.items() if k not in ("step", "expect")}
        state, seen = driver.step(state, names.put(given, where))
        broken = props.for_whom(state)
        if broken:
            raise Mismatch("%s: %s" % (where, broken[0]))
        wanted = line["expect"]
        names.match(wanted["outcome"], seen.get("outcome"), where + " outcome")
        for part in ("refusal", "receipt"):
            if part in wanted:
                names.match(wanted[part], seen.get(part), "%s %s" % (where, part))
        names.match(wanted["entries"], seen.get("entries", []), where + " entries")
        for read in wanted.get("reads", []):
            standing[json.dumps(read["read"], sort_keys=True)] = (read["read"], read["answer"])
        for key, (query, answer) in standing.items():
            names.match(answer, driver.read(state, names.put(query, where)), "%s read %s" % (where, key))

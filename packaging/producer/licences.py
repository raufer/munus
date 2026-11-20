# SPDX-License-Identifier: Apache-2.0
"""The locks of what builds the wheel and of `uv`, and the licences of the build's tools against the policy."""

import re
import sys

from producer.release import BUILD_LOCK, POLICY, Release, read_toml


# Each requirement of a lock: one package at one version, maybe with a marker.
LOCKED = re.compile(r"([A-Za-z0-9][A-Za-z0-9._-]*)==([0-9][A-Za-z0-9.!+]*)(?: ;.*)?")


def normal(name: str) -> str:
    return re.sub(r"[-_.]+", "-", name).lower()


def lock_problems(text: str) -> list[str]:
    """What is wrong with a lock: a requirement that is not one package at
    one version (`name==version`), or one with no `--hash=sha256:` under it."""
    problems: list[str] = []
    hashes: dict[str, int] = {}
    current = None
    for raw in text.splitlines():
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        if line.startswith("--hash=sha256:"):
            if current is not None:
                hashes[current] += 1
            continue
        requirement = line.removesuffix("\\").strip()
        found = LOCKED.fullmatch(requirement)
        if found is None:
            problems.append(f"`{requirement}` is not one package at one version")
            current = None
            continue
        current = normal(found[1])
        hashes[current] = 0
    return problems + [f"`{name}` has no hash" for name, count in hashes.items() if count == 0]


def locked(text: str) -> dict[str, str]:
    """Each package a lock names, with its version."""
    found = (LOCKED.fullmatch(line.strip().removesuffix("\\").strip()) for line in text.splitlines())
    return {normal(match[1]): match[2] for match in found if match}


# The SPDX id of each licence classifier that a build tool states in place of
# an expression; a classifier that names no one licence is not read.
CLASSIFIERS = {
    "License :: OSI Approved :: MIT License": "MIT",
    "License :: OSI Approved :: Apache Software License": "Apache-2.0",
    "License :: OSI Approved :: Mozilla Public License 2.0 (MPL 2.0)": "MPL-2.0",
}


def licences_of(metadata) -> str | None:
    """The licence a distribution states, as an SPDX expression: its
    `License-Expression`, else a `License` that is one id, else its licence
    classifiers, any one of which it may be used under; None when it states
    none that can be read."""
    expression = (metadata.get("License-Expression") or "").strip()
    if expression:
        return expression
    stated = (metadata.get("License") or "").strip()
    if re.fullmatch(r"[A-Za-z0-9.+-]+", stated):
        return stated
    classified = [CLASSIFIERS[c] for c in metadata.get_all("Classifier") or [] if c in CLASSIFIERS]
    return " OR ".join(classified) or None


# A token of an SPDX licence expression: a parenthesis, or a word (an id, a
# `LicenseRef-`, or one of the operators `AND`, `OR`, `WITH`).
SPDX_TOKEN = re.compile(r"\s*(\(|\)|[A-Za-z0-9.+:-]+)")
SPDX_OPERATORS = {"AND", "OR", "WITH"}


def spdx_admits(expression: str, admitted) -> bool | None:
    """Whether the SPDX licence expression `expression` admits its use when
    `admitted(id)` says which licences are admitted: `OR` needs one side,
    `AND` both, `X WITH Y` is admitted only as that whole; parentheses group.
    None when it cannot be read as an expression."""
    tokens, at = [], 0
    while expression[at:].strip():
        found = SPDX_TOKEN.match(expression, at)
        if found is None:
            return None
        tokens.append(found.group(1))
        at = found.end()
    position = 0

    def peek() -> str | None:
        return tokens[position] if position < len(tokens) else None

    def take() -> str | None:
        nonlocal position
        token = peek()
        position += 1
        return token

    def atom() -> bool:
        token = take()
        if token == "(":
            value = either()
            if take() != ")":
                raise ValueError
            return value
        if token is None or token in SPDX_OPERATORS or token == ")":
            raise ValueError
        if peek() == "WITH":
            take()
            addition = take()
            if addition is None or addition in SPDX_OPERATORS or addition in "()":
                raise ValueError
            return admitted(f"{token} WITH {addition}")
        return admitted(token)

    def both() -> bool:
        value = atom()
        while peek() == "AND":
            take()
            other = atom()
            value = value and other
        return value

    def either() -> bool:
        value = both()
        while peek() == "OR":
            take()
            other = both()
            value = value or other
        return value

    try:
        value = either()
    except ValueError:
        return None
    return value if position == len(tokens) else None


def build_licence_problems(found: dict[str, str | None], allow: set[str], exceptions: list[dict], lock: set[str]) -> list[str]:
    """What breaks the licence policy among the build's tools: `found` gives
    each installed package's SPDX expression. A package is admitted when its
    expression holds under the licences of `allow` and, for the package it
    names alone, the licence of the one exception. One exception at most,
    naming one locked package and one licence outside `allow`, and nothing
    more; a package installed and not locked, or whose expression cannot be
    read, is refused."""
    problems = []
    if len(exceptions) > 1:
        problems.append(f"`release.toml` states {len(exceptions)} licence exceptions, and the release admits one at most")
    for exception in exceptions:
        named = exception.get("package", "")
        if set(exception) != {"package", "licence"} or not re.fullmatch(r"[a-z0-9][a-z0-9._-]*", named) or exception["licence"] in allow:
            problems.append(f"the exception {exception} is not one package and one licence outside the allow list")
        elif normal(named) not in lock:
            problems.append(f"the exception names `{named}`, which the build's lock does not hold")
    excepted = {(normal(e.get("package", "")), e.get("licence")) for e in exceptions}
    for package, expression in sorted(found.items()):
        if package not in lock:
            problems.append(f"`{package}` is installed for the build and not locked")
        if not expression:
            problems.append(f"`{package}` states no licence that can be read")
            continue
        verdict = spdx_admits(expression, lambda licence: licence in allow or (package, licence) in excepted)
        if verdict is None:
            problems.append(f"`{package}` states `{expression}`, which cannot be read as an SPDX expression")
        elif not verdict:
            problems.append(f"`{package}` is {expression}, which the policy does not admit for it")
    return problems


def build_licences(release: Release, installed=None, canonical=None) -> None:
    """Checks the licence of every package installed beside this interpreter,
    which is the build's environment, against the policy: `allow` of
    `deny.toml`, and `release.toml`'s exceptions. Exits non-zero on any
    problem. `installed` and `canonical` are the environment's distributions
    and `packaging`'s parser of licence expressions, unless a case gives
    stand-ins."""
    if installed is None:
        from importlib.metadata import distributions

        installed = list(distributions())
    if canonical is None:
        # The build's environment holds `packaging`, whose parser of licence
        # expressions reads each first: one it refuses is not read at all.
        from packaging.licenses import canonicalize_license_expression as canonical
    found = {normal(d.metadata["Name"]): licences_of(d.metadata) for d in installed}
    for package, expression in found.items():
        try:
            found[package] = canonical(expression) if expression else None
        except ValueError:
            found[package] = f"{expression} (refused by packaging)"
    allow = set(read_toml(POLICY)["licenses"]["allow"])
    problems = build_licence_problems(found, allow, release.exceptions, set(locked(BUILD_LOCK.read_text())))
    for package, licences in sorted(found.items()):
        print(f"{package}: {licences or 'no licence read'}")
    if problems:
        sys.exit("package.py: " + "; ".join(problems) + ".")
    print("every build tool's licence is one the policy admits")

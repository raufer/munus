# SPDX-License-Identifier: Apache-2.0
# /// script
# requires-python = ">=3.11"
# ///
"""Writes, as Markdown, what a maintainer reads before approving a release.

Run from a full clone, with its tags: `uv run --no-project packaging/review.py`.
The last release is the newest tag `v*` that is an ancestor of `HEAD`. The
page names the commits since it, every path they change, with a path that
`.github/CODEOWNERS` holds marked, and each crate of `Cargo.lock` added,
removed or moved to another version. With no earlier release, it says so,
and lists every crate the lockfile holds. Standard library only.
"""

import sys

if sys.version_info < (3, 11):
    sys.exit("review.py needs Python 3.11 or later, which reads TOML.")

import subprocess
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OWNERS = ROOT / ".github" / "CODEOWNERS"


def git(*args: str) -> str:
    return subprocess.run(["git", *args], cwd=ROOT, check=True, capture_output=True, text=True).stdout


def last_release() -> str | None:
    tags = git("tag", "--merged", "HEAD", "--list", "v*", "--sort=-v:refname").split()
    return tags[0] if tags else None


def locked(text: str) -> dict[str, set[str]]:
    """Each crate of a lockfile's text, with its versions."""
    crates: dict[str, set[str]] = {}
    for package in tomllib.loads(text).get("package", []):
        crates.setdefault(package["name"], set()).add(package["version"])
    return crates


def held() -> list[str]:
    """The paths that `.github/CODEOWNERS` names, read as prefixes of a path;
    none without the file."""
    if not OWNERS.exists():
        return []
    lines = OWNERS.read_text(encoding="utf-8").splitlines()
    patterns = [line.split()[0] for line in lines if line.strip() and not line.startswith("#")]
    # A pattern for every file holds no path apart from the rest.
    return [pattern.lstrip("/") for pattern in patterns if pattern not in ("*", "/*", "/")]


def main() -> None:
    since = last_release()
    print("## Before you approve\n")
    now = locked((ROOT / "Cargo.lock").read_text(encoding="utf-8"))
    if since is None:
        print("No earlier release is tagged `v*`: every commit, every path and every crate is new.\n")
        print(f"### Crates in `Cargo.lock` ({len(now)})\n")
        for name in sorted(now):
            print(f"- `{name}` {', '.join(sorted(now[name]))}")
        return
    commits = git("log", "--format=- %h %s", f"{since}..HEAD")
    print(f"### Commits since `{since}`\n\n{commits or '(none)'}\n")
    prefixes = held()
    print("### Paths changed" + ("" if prefixes else " (no `.github/CODEOWNERS`, so no path is marked as held)") + "\n")
    for line in git("diff", "--name-status", "--no-renames", f"{since}..HEAD").splitlines():
        status, _, path = line.partition("\t")
        mark = " **held**" if any(path.startswith(prefix.rstrip("*")) for prefix in prefixes) else ""
        print(f"- {status} `{path}`{mark}")
    before = locked(git("show", f"{since}:Cargo.lock"))
    print("\n### Crates added, removed or moved in `Cargo.lock`\n")
    for name in sorted(set(before) | set(now)):
        old, new = before.get(name, set()), now.get(name, set())
        if old != new:
            was = ", ".join(sorted(old)) or "absent"
            becomes = ", ".join(sorted(new)) or "removed"
            print(f"- `{name}`: {was} to {becomes}")


if __name__ == "__main__":
    main()

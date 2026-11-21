# SPDX-License-Identifier: Apache-2.0
# /// script
# requires-python = ">=3.11"
# ///
"""Writes, as Markdown, what a maintainer reads before approving a release.

Run from a full clone, with its tags and `GH_TOKEN` and `GITHUB_REPOSITORY`
set: `uv run --no-project packaging/review.py`. The last release is the one
GitHub published last, by its `published_at`, a draft never: a tag pushed
without a release moves nothing here. When that release's tag is not an
ancestor of `HEAD`, the page says so and treats every commit as new. The
page names the commits since it, every path they change, with a path that
`.github/CODEOWNERS` holds marked, and each crate of `Cargo.lock` added,
removed or moved to another version. With no earlier release, it says so,
and lists every crate the lockfile holds. `review.py check` runs its own
cases, for the stage `release`. Standard library only.
"""

import sys

if sys.version_info < (3, 11):
    sys.exit("review.py needs Python 3.11 or later, which reads TOML.")

import contextlib
import io
import json
import os
import subprocess
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
OWNERS = ROOT / ".github" / "CODEOWNERS"


def git(*args: str) -> str:
    return subprocess.run(["git", *args], cwd=ROOT, check=True, capture_output=True, text=True).stdout


def last_published(answer: str) -> str | None:
    """The tag of the release GitHub published last, from its answer to
    `GET /repos/{repository}/releases` (pages joined): drafts left out, the
    newest `published_at` taken, a pre-release among them."""
    releases, at, decoder = [], 0, json.JSONDecoder()
    while answer[at:].strip():
        at += len(answer[at:]) - len(answer[at:].lstrip())
        page, at = decoder.raw_decode(answer, at)
        releases += page
    published = [r for r in releases if not r.get("draft") and r.get("published_at")]
    return max(published, key=lambda r: r["published_at"])["tag_name"] if published else None


def last_release() -> tuple[str | None, str]:
    """The last published release's tag, when `HEAD` descends from it, and
    what the page says of it."""
    repository = os.environ.get("GITHUB_REPOSITORY", "")
    if not repository or "GH_TOKEN" not in os.environ:
        sys.exit("review.py: `GITHUB_REPOSITORY` and `GH_TOKEN` name where to read the last published release.")
    answer = subprocess.run(
        ["gh", "api", "--paginate", f"repos/{repository}/releases?per_page=100"], check=True, capture_output=True, text=True
    ).stdout
    tag = last_published(answer)
    if tag is None:
        return None, "No release has been published: every commit, every path and every crate is new."
    ancestor = subprocess.run(["git", "merge-base", "--is-ancestor", f"refs/tags/{tag}", "HEAD"], cwd=ROOT, capture_output=True).returncode == 0
    if not ancestor:
        return None, f"The last published release, `{tag}`, is not an ancestor of this commit: every commit, every path and every crate is listed as new."
    return tag, ""


def listed(diff: str, prefixes: list[str]) -> list[str]:
    """Each path of `git diff --name-status`, as the approver reads it: every
    one, with the paths `.github/CODEOWNERS` holds marked."""
    lines = []
    for line in diff.splitlines():
        status, _, path = line.partition("\t")
        mark = " **held**" if any(holds(prefix, path) for prefix in prefixes) else ""
        lines.append(f"- {status} `{path}`{mark}")
    return lines


def holds(pattern: str, path: str) -> bool:
    """Whether a pattern of `.github/CODEOWNERS`, its leading `/` taken off,
    holds a path: `**/<name>` the file of that name in any folder, any other
    pattern the paths that begin with it."""
    if pattern.startswith("**/"):
        name = pattern.removeprefix("**/")
        return path == name or path.endswith(f"/{name}")
    return path.startswith(pattern.rstrip("*"))


def every_path_printed() -> bool:
    """Whether `main`, as it runs, prints each path that git says changed
    since the last release: git and GitHub answered by stand-ins."""
    def answered(*args: str) -> str:
        if args[0] == "diff":
            return "M\t.github/workflows/release.yml\nA\tpackaging/producer/extra.py\nM\tREADME.md\n"
        if args[0] == "show":
            return (ROOT / "Cargo.lock").read_text(encoding="utf-8")
        return "- abc a commit"

    printed = io.StringIO()
    with contextlib.redirect_stdout(printed):
        main([], answered, lambda: ("v0.0.1", ""))
    lines = printed.getvalue().splitlines()
    return all(line in lines for line in ["- M `.github/workflows/release.yml` **held**", "- A `packaging/producer/extra.py` **held**", "- M `README.md`"])


def check() -> None:
    """The cases of `last_published`, on recorded answers of GitHub."""
    def release(tag: str, published: str | None, draft: bool = False, pre: bool = False) -> dict:
        return {"tag_name": tag, "draft": draft, "prerelease": pre, "published_at": published}

    two = json.dumps([release("v9.2.0", "2026-12-01T10:00:00Z"), release("v9.1.0", "2026-11-01T10:00:00Z")])
    cases = [
        ("the release published last is the last release", last_published(two) == "v9.2.0"),
        ("a draft, even a newer one, is not a release", last_published(json.dumps([release("v9.9.0", None, draft=True)]) + json.dumps([release("v9.1.0", "2026-11-01T10:00:00Z")])) == "v9.1.0"),
        ("a pre-release published last is the last release", last_published(json.dumps([release("v9.3.0-rc.1", "2026-12-02T10:00:00Z", pre=True)]) + two) == "v9.3.0-rc.1"),
        ("the order of the answer does not matter, the time does", last_published(json.dumps([release("v9.1.0", "2026-11-01T10:00:00Z"), release("v9.2.0", "2026-12-01T10:00:00Z")])) == "v9.2.0"),
        ("with no release published there is no last release", last_published("[]") is None and last_published("") is None),
        ("the approver reads every changed path, the workflow and `packaging/` among them, the held ones marked", listed("M\t.github/workflows/release.yml\nA\tpackaging/approval.py\nM\tREADME.md\n", [".github/", "packaging/"]) == ["- M `.github/workflows/release.yml` **held**", "- A `packaging/approval.py` **held**", "- M `README.md`"]),
        ("the tree's held paths mark the release's files, a lint's configuration in any folder, and nothing else", listed("M\tpackaging/package.py\nM\tcrates/kernel/clippy.toml\nA\tsite/conftest.py\nM\tdocs/spec/language.md\nM\tcrates/kernel/src/lib.rs\n", held()) == ["- M `packaging/package.py` **held**", "- M `crates/kernel/clippy.toml` **held**", "- A `site/conftest.py` **held**", "- M `docs/spec/language.md` **held**", "- M `crates/kernel/src/lib.rs`"]),
        ("the review that runs prints every changed path, the workflow and `packaging/` among them, the held ones marked", every_path_printed()),
        ("pages joined by a line are read as one answer", last_published(json.dumps([release("v9.1.0", "2026-11-01T10:00:00Z")]) + "\n" + json.dumps([release("v9.2.0", "2026-12-01T10:00:00Z")]) + "\n") == "v9.2.0"),
    ]
    for what, passed in cases:
        print(("pass: " if passed else "FAIL: ") + what)
    if not all(passed for _, passed in cases):
        sys.exit(1)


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


def main(argv: list[str] | None = None, git=git, release=last_release) -> None:
    """Prints the review; `git` and `release` answer what it asks of git and
    of GitHub, so that a case runs this path with answers of its own."""
    if (sys.argv[1:] if argv is None else argv) == ["check"]:
        return check()
    since, said = release()
    print("## Before you approve\n")
    now = locked((ROOT / "Cargo.lock").read_text(encoding="utf-8"))
    if since is None:
        print(f"{said}\n")
        print(f"### Crates in `Cargo.lock` ({len(now)})\n")
        for name in sorted(now):
            print(f"- `{name}` {', '.join(sorted(now[name]))}")
        return
    commits = git("log", "--format=- %h %s", f"{since}..HEAD")
    print(f"### Commits since `{since}`\n\n{commits or '(none)'}\n")
    prefixes = held()
    print("### Paths changed" + ("" if prefixes else " (no `.github/CODEOWNERS`, so no path is marked as held)") + "\n")
    for line in listed(git("diff", "--name-status", "--no-renames", f"{since}..HEAD"), prefixes):
        print(line)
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

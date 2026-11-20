# SPDX-License-Identifier: Apache-2.0
# /// script
# requires-python = ">=3.11"
# ///
"""Says which artefacts a registry already holds, byte for byte, so that a
publishing job uploads the rest and a run can be started again: a version
that a registry holds with the same digest is left out, one it holds with
other bytes stops the job, since a version is never published twice, and a
failure in transit is mended by running again, never by a new version.

Run in a publishing job, with the registry reachable:

- `published.py crates DIR` prints `-p NAME` for each `.crate` in DIR that
  crates.io does not hold, for `cargo publish`.
- `published.py pypi DIR` prints each wheel in DIR that PyPI does not hold.
- `published.py npm FILE...` prints each package FILE, in the order given,
  that npm does not hold.
- `published.py github TAG FILE...` prints each FILE that the release TAG
  on GitHub does not hold.
- `published.py check CASES` reads registry answers from the JSON file
  CASES instead, each `{"registry", "answer", "name", "digest"}`, and prints
  `publish`, `skip` or `stop` for each, one a line: the stage `release` of
  `cargo xtask verify` holds the three outcomes for each registry so.

Each crate's version is its own, or the workspace's that it inherits. Standard
library only; npm and GitHub are asked through their own command lines.
"""

import base64
import hashlib
import json
import subprocess
import sys
import tarfile
import tomllib
import urllib.error
import urllib.request
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent


class Stop(Exception):
    """A registry holds the version with other bytes."""


def decide(held: str | None, ours: str, what: str) -> str:
    """`publish` when the registry holds nothing, `skip` when it holds the
    same digest; `Stop` when it holds another."""
    if held is None:
        return "publish"
    if held == ours:
        return "skip"
    raise Stop(f"published.py: the registry holds {what} with another content; a version is never published twice (docs/release.md says what to do).")


# What each registry answers, read: the digest it holds of `name`, or None.


def crates_held(answer: str, name: str, version: str) -> str | None:
    """crates.io's sparse index file of the crate: one JSON line a version."""
    for line in answer.splitlines():
        entry = json.loads(line) if line.strip() else {}
        if entry.get("vers") == version:
            return entry.get("cksum")
    return None


def pypi_held(answer: str, name: str) -> str | None:
    """PyPI's JSON of a release: each file with its SHA-256."""
    for file in json.loads(answer).get("urls", []) if answer.strip() else []:
        if file.get("filename") == name:
            return file.get("digests", {}).get("sha256")
    return None


def npm_held(answer: str) -> str | None:
    """`npm view <name>@<version> dist.integrity`: the integrity, or nothing."""
    return answer.strip() or None


def github_held(answer: str, name: str) -> str | None:
    """`gh release view --json assets`: each asset with its digest."""
    for asset in json.loads(answer).get("assets", []) if answer.strip() else []:
        if asset.get("name") == name:
            return (asset.get("digest") or "").removeprefix("sha256:") or "unknown"
    return None


def sha256(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def fetch(url: str) -> str:
    """The body at `url`, or nothing when it does not exist."""
    try:
        with urllib.request.urlopen(url, timeout=30) as answer:
            return answer.read().decode()
    except urllib.error.HTTPError as error:
        if error.code == 404:
            return ""
        raise


def crate_versions() -> dict[str, str]:
    """Each member's name and version: its own, or the workspace's that it
    inherits."""
    with (ROOT / "Cargo.toml").open("rb") as file:
        workspace = tomllib.load(file)["workspace"]
    found = {}
    for member in workspace["members"]:
        with (ROOT / member / "Cargo.toml").open("rb") as file:
            package = tomllib.load(file)["package"]
        own = package.get("version")
        found[package["name"]] = own if isinstance(own, str) else workspace["package"]["version"]
    return found


def crates_index(name: str) -> str:
    """The address of a crate's file in crates.io's sparse index."""
    lower = name.lower()
    if len(lower) <= 2:
        return f"https://index.crates.io/{len(lower)}/{lower}"
    if len(lower) == 3:
        return f"https://index.crates.io/3/{lower[0]}/{lower}"
    return f"https://index.crates.io/{lower[:2]}/{lower[2:4]}/{lower}"


def crates(folder: Path) -> None:
    for name, release in sorted(crate_versions().items()):
        crate = folder / f"{name}-{release}.crate"
        if not crate.is_file():
            continue
        held = crates_held(fetch(crates_index(name)), name, release)
        if decide(held, sha256(crate), f"`{name}` {release}") == "publish":
            print(f"-p {name}")


def pypi(folder: Path) -> None:
    wheels = sorted(folder.glob("*.whl"))
    for wheel in wheels:
        project, python_version = wheel.name.split("-")[:2]
        answer = fetch(f"https://pypi.org/pypi/{project}/{python_version}/json")
        if decide(pypi_held(answer, wheel.name), sha256(wheel), f"`{wheel.name}`") == "publish":
            print(wheel)


def npm(packages: list[Path]) -> None:
    for package in packages:
        with tarfile.open(package) as tar:
            member = tar.extractfile("package/package.json")
            if member is None:
                sys.exit(f"published.py: `{package}` holds no `package/package.json`.")
            manifest = json.load(member)
        # A package npm does not hold at all is created only by a person's
        # sign-in (docs/release.md, "The first release"), never by this job.
        exists = subprocess.run(["npm", "view", manifest["name"], "name"], capture_output=True, text=True)
        if exists.returncode != 0:
            if "E404" in exists.stderr:
                sys.exit(f"published.py: npm holds no package `{manifest['name']}`: its first version is staged by hand from this run's `{package.name}`, as docs/release.md says.")
            sys.exit(f"published.py: `npm view {manifest['name']}` failed: {exists.stderr.strip()}")
        spec = f"{manifest['name']}@{manifest['version']}"
        asked = subprocess.run(["npm", "view", spec, "dist.integrity"], capture_output=True, text=True)
        if asked.returncode != 0 and "E404" not in asked.stderr:
            sys.exit(f"published.py: `npm view {spec}` failed: {asked.stderr.strip()}")
        integrity = "sha512-" + base64.b64encode(hashlib.sha512(package.read_bytes()).digest()).decode()
        if decide(npm_held(asked.stdout), integrity, f"`{spec}`") == "publish":
            print(package)


def github(tag: str, files: list[Path]) -> None:
    asked = subprocess.run(["gh", "release", "view", tag, "--json", "assets"], capture_output=True, text=True)
    if asked.returncode != 0 and "release not found" not in asked.stderr:
        sys.exit(f"published.py: `gh release view {tag}` failed: {asked.stderr.strip()}")
    answer = asked.stdout if asked.returncode == 0 else ""
    for file in files:
        if decide(github_held(answer, file.name), sha256(file), f"`{file.name}` in `{tag}`") == "publish":
            print(file)


def check(cases: Path) -> None:
    """Each case's outcome, from a registry's answer given as text."""
    for case in json.loads(cases.read_text(encoding="utf-8")):
        registry, answer, name, digest = case["registry"], case["answer"], case["name"], case["digest"]
        held = {
            "crates": lambda: crates_held(answer, name, case.get("version", "")),
            "pypi": lambda: pypi_held(answer, name),
            "npm": lambda: npm_held(answer),
            "github": lambda: github_held(answer, name),
        }[registry]()
        try:
            print(decide(held, digest, name))
        except Stop:
            print("stop")


def main() -> None:
    args = sys.argv[1:]
    try:
        if len(args) == 2 and args[0] == "crates":
            crates(Path(args[1]))
        elif len(args) == 2 and args[0] == "pypi":
            pypi(Path(args[1]))
        elif len(args) > 1 and args[0] == "npm":
            npm([Path(arg) for arg in args[1:]])
        elif len(args) > 2 and args[0] == "github":
            github(args[1], [Path(arg) for arg in args[2:]])
        elif len(args) == 2 and args[0] == "check":
            check(Path(args[1]))
        else:
            sys.exit("Usage: published.py crates DIR | pypi DIR | npm FILE... | github TAG FILE... | check CASES")
    except Stop as stop:
        sys.exit(str(stop))


if __name__ == "__main__":
    main()

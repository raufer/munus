# SPDX-License-Identifier: Apache-2.0
# /// script
# requires-python = ">=3.11"
# ///
"""Says which artefacts a registry already holds, byte for byte, so that a
publishing job publishes the rest and a run can be started again.

Run in a publishing job, with the registry reachable:

- `published.py crates DIR` prints `-p NAME` for each `.crate` in DIR that
  crates.io does not hold at its version, for `cargo publish`.
- `published.py npm FILE...` prints each package FILE, in the order given,
  that npm does not hold at its version.

A version that the registry holds with other content is an error, and the
job stops: a published version is never published again. Standard library
only; npm is asked through its own command line.
"""

import base64
import hashlib
import json
import subprocess
import sys
import tarfile
import urllib.error
import urllib.request
from pathlib import Path


def crates_index(name: str) -> str:
    """The address of a crate's file in crates.io's sparse index."""
    lower = name.lower()
    if len(lower) <= 2:
        return f"https://index.crates.io/{len(lower)}/{lower}"
    if len(lower) == 3:
        return f"https://index.crates.io/3/{lower[0]}/{lower}"
    return f"https://index.crates.io/{lower[:2]}/{lower[2:4]}/{lower}"


def crates(folder: Path) -> None:
    for crate in sorted(folder.glob("*.crate")):
        # The version is three plain numbers (package.py refuses any other),
        # so the name is all before the last `-`.
        name, _, version = crate.stem.rpartition("-")
        digest = hashlib.sha256(crate.read_bytes()).hexdigest()
        try:
            with urllib.request.urlopen(crates_index(name), timeout=30) as answer:
                entries = [json.loads(line) for line in answer.read().decode().splitlines() if line]
        except urllib.error.HTTPError as error:
            if error.code != 404:
                raise
            entries = []
        held = [entry for entry in entries if entry["vers"] == version]
        if not held:
            print(f"-p {name}")
        elif held[0]["cksum"] != digest:
            sys.exit(f"published.py: crates.io holds `{name}` {version} with another content; a version is never published twice.")
        else:
            print(f"published.py: crates.io holds `{name}` {version} as built here; it is left out.", file=sys.stderr)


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
        integrity = "sha512-" + base64.b64encode(hashlib.sha512(package.read_bytes()).digest()).decode()
        asked = subprocess.run(["npm", "view", spec, "dist.integrity"], capture_output=True, text=True)
        held = asked.stdout.strip()
        if asked.returncode != 0 and "E404" not in asked.stderr:
            sys.exit(f"published.py: `npm view {spec}` failed: {asked.stderr.strip()}")
        if not held:
            print(package)
        elif held != integrity:
            sys.exit(f"published.py: npm holds `{spec}` with another content; a version is never published twice.")
        else:
            print(f"published.py: npm holds `{spec}` as built here; it is left out.", file=sys.stderr)


def main() -> None:
    if len(sys.argv) == 3 and sys.argv[1] == "crates":
        crates(Path(sys.argv[2]))
    elif len(sys.argv) > 2 and sys.argv[1] == "npm":
        npm([Path(arg) for arg in sys.argv[2:]])
    else:
        sys.exit("Usage: published.py crates DIR | published.py npm FILE...")


if __name__ == "__main__":
    main()

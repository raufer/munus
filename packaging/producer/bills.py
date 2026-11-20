# SPDX-License-Identifier: Apache-2.0
"""The bills of materials, made the same bytes on every run of one commit, and the notices held to them."""

import datetime
import json
import os
import subprocess
import sys
import uuid
from pathlib import Path

from producer.release import PROGRAM, PROGRAM_CRATE, ROOT, Release


def boms(release: Release, out: Path) -> list[Path]:
    """A CycloneDX bill of materials, from `cargo cyclonedx`, for the program
    on each platform and for each published crate on every target. The tool
    writes one file into the folder of every member of the workspace; each
    wanted one is moved to `out`, and the rest are removed."""
    out.mkdir(parents=True, exist_ok=True)
    written = []
    names = {bundle["name"]: bundle["bom"] for bundle in release.bundles()}
    runs = [(platform["target"], [(PROGRAM, platform["target"])]) for platform in release.platforms]
    runs.append(("all", [(crate, crate) for crate in release.crates]))
    for target, wanted in runs:
        command = ["cargo", "cyclonedx", "--manifest-path", str(PROGRAM_CRATE / "Cargo.toml"), "--format", "json"]
        command += ["--spec-version", "1.6", "--target", target, "--override-filename", f"bom-{target}"]
        subprocess.run(command, cwd=ROOT, check=True)
        files = {name: folder / f"bom-{target}.json" for name, folder in release.members.items()}
        for crate, bundle in wanted:
            written.append(files.pop(crate).rename(out / names[bundle]))
        for left in files.values():
            left.unlink(missing_ok=True)
    steady_boms(written)
    return written


def steady_bom(text: str, epoch: str) -> str:
    """A CycloneDX bill made the same bytes on every run of one commit: its
    time is the commit's (`epoch`, seconds since 1970, as
    `SOURCE_DATE_EPOCH` gives it), and its serial number a UUID derived from
    its own content, in place of the random one and the moment it was
    written."""
    if not epoch.isdigit():
        sys.exit("package.py: `SOURCE_DATE_EPOCH` must give the commit's time, in seconds, so that a bill is the same on every run.")
    bom = json.loads(text)
    bom.pop("serialNumber", None)
    bom.setdefault("metadata", {})["timestamp"] = datetime.datetime.fromtimestamp(int(epoch), datetime.UTC).strftime("%Y-%m-%dT%H:%M:%SZ")
    body = json.dumps(bom, sort_keys=True, ensure_ascii=False)
    bom = {"serialNumber": f"urn:uuid:{uuid.uuid5(uuid.NAMESPACE_URL, body)}", **bom}
    return json.dumps(bom, indent=2, ensure_ascii=False) + "\n"


def steady_boms(paths: list[Path]) -> None:
    epoch = os.environ.get("SOURCE_DATE_EPOCH", "")
    for path in paths:
        path.write_text(steady_bom(path.read_text(encoding="utf-8"), epoch), encoding="utf-8")



def linked_crates(tree: str) -> set[str]:
    """The crates `cargo tree --prefix none -e normal -f '{p}'` prints, as
    `<name> <version>`."""
    found = set()
    for line in tree.splitlines():
        parts = line.split()
        if len(parts) >= 2 and parts[1].startswith("v"):
            found.add(f"{parts[0]} {parts[1][1:]}")
    return found


def notices_missing(notices: str, bom: dict, linked: set[str]) -> tuple[list[str], list[str]]:
    """Each crate of a CycloneDX bill of materials that the program links and
    the notices do not name, as `- <name> <version>` under its licence; and
    each the bill names that is not linked, which needs no notice."""
    named = {line.strip()[2:] for line in notices.splitlines() if line.startswith("- ")}
    crates = {f"{c['name']} {c['version']}" for c in bom.get("components", []) if c.get("type", "library") == "library"}
    return sorted((crates & linked) - named), sorted(crates - linked)


def notices_cover(notices: Path, boms: Path, tree: Path) -> None:
    """Refuses notices that do not name every crate that a bill of materials
    in the folder `boms` lists and the program links (`tree`, from cargo
    tree), and prints the bills' crates that it does not link."""
    text = notices.read_text(encoding="utf-8")
    linked = linked_crates(tree.read_text(encoding="utf-8"))
    failed = False
    for bom in sorted(boms.glob("*.cdx.json")):
        missing, unlinked = notices_missing(text, json.loads(bom.read_text(encoding="utf-8")), linked)
        failed = failed or bool(missing)
        said = f"the notices do not name {', '.join(missing)}" if missing else "every crate it links is named in the notices"
        print(f"{bom.name}: {said}" + (f"; it lists {', '.join(unlinked)}, which the program does not link" if unlinked else ""))
    if failed:
        sys.exit(1)

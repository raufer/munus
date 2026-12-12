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
    wanted one is moved to `out`, and the rest are removed.

    The tool reads one resolution of the whole workspace (`cargo metadata`),
    whose features are those of every member at once, so a bill of the
    program would name crates that only another member's features bring in,
    and its build dependencies. The release builds the program alone
    (`cargo build -p munus --target <target>`), so each program's bill is
    written without build dependencies (`--no-build-deps`) and then cut to
    what that build links (`linked`, the same resolution as the build's):
    the bill names what the binary links on its target, and nothing else."""
    out.mkdir(parents=True, exist_ok=True)
    written = []
    names = {bundle["name"]: bundle["bom"] for bundle in release.bundles()}
    runs = [(platform["target"], [(PROGRAM, platform["target"])]) for platform in release.platforms]
    runs.append(("all", [(crate, crate) for crate in release.crates]))
    for target, wanted in runs:
        command = ["cargo", "cyclonedx", "--manifest-path", str(PROGRAM_CRATE / "Cargo.toml"), "--format", "json"]
        command += ["--spec-version", "1.6", "--target", target, "--override-filename", f"bom-{target}"]
        if target != "all":
            command.append("--no-build-deps")
        subprocess.run(command, cwd=ROOT, check=True)
        files = {name: folder / f"bom-{target}.json" for name, folder in release.members.items()}
        for crate, bundle in wanted:
            path = files.pop(crate).rename(out / names[bundle])
            if crate == PROGRAM:
                bom = cut(json.loads(path.read_text(encoding="utf-8")), linked(target))
                path.write_text(json.dumps(bom, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
            written.append(path)
        for left in files.values():
            left.unlink(missing_ok=True)
    steady_boms(written)
    return written


def linked(target: str) -> set[str]:
    """The crates the program links on `target`, as `<name> <version>`: its
    normal dependencies as `cargo build -p munus --target <target>` resolves
    them, which `cargo tree` prints with the same features and platform."""
    command = ["cargo", "tree", "--locked", "-p", PROGRAM, "-e", "normal", "--target", target, "--prefix", "none", "-f", "{p}"]
    tree = subprocess.run(command, cwd=ROOT, check=True, capture_output=True, text=True)
    return linked_crates(tree.stdout)


def cut(bom: dict, links: set[str]) -> dict:
    """A bill of the program cut to the crates it links: each component that
    `links` does not hold taken out, with its own entry of the dependencies
    and every mention of it in the others."""
    components = bom.get("components", [])
    kept = [component for component in components if crate(component) in links]
    gone = {component.get("bom-ref") for component in components} - {component.get("bom-ref") for component in kept}
    bom["components"] = kept
    if "dependencies" in bom:
        dependencies = []
        for entry in bom["dependencies"]:
            if entry.get("ref") in gone:
                continue
            if "dependsOn" in entry:
                entry = {**entry, "dependsOn": [ref for ref in entry["dependsOn"] if ref not in gone]}
            dependencies.append(entry)
        bom["dependencies"] = dependencies
    return bom


def crate(component: dict) -> str:
    """A component of a bill as `<name> <version>`."""
    return f"{component['name']} {component['version']}"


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


def named_crates(notices: str) -> set[str]:
    """The crates the notices name, each on a line `- <name> <version>`."""
    return {line.strip()[2:] for line in notices.splitlines() if line.startswith("- ")}


def bill_crates(bom: dict) -> set[str]:
    """The crates a CycloneDX bill of materials lists."""
    return {crate(c) for c in bom.get("components", []) if c.get("type", "library") == "library"}


def differ(listed: set[str], linked: set[str]) -> tuple[list[str], list[str]]:
    """What a list leaves out of the crates linked, and what it names that is
    not linked."""
    return sorted(linked - listed), sorted(listed - linked)


def notices_cover(release: Release, notices: Path, boms: Path) -> None:
    """Refuses notices and bills of the program that do not name exactly the
    crates the program links on the released targets (`linked`): the notices
    every crate any of them links, and each platform's bill every crate the
    binary of that platform links, but the program itself, which is the bill's
    subject. A crate's bill describes the crate on every target, a published
    crate builds for any; every crate it lists that the program links is in
    the notices, as they name each, and it prints the rest."""
    named = named_crates(notices.read_text(encoding="utf-8"))
    by_target = {platform["target"]: linked(platform["target"]) for platform in release.platforms}
    everywhere = set().union(*by_target.values())
    names = {bundle["name"]: bundle["bom"] for bundle in release.bundles()}

    def said(what: str, missing: list[str], extra: list[str], linked_by: str) -> bool:
        if not missing and not extra:
            print(f"{what}: names exactly the crates {linked_by}")
            return False
        parts = [f"leaves out {', '.join(missing)}"] if missing else []
        parts += [f"names {', '.join(extra)}, which the program does not link"] if extra else []
        print(f"{what}: {'; '.join(parts)}, where it names exactly the crates {linked_by}")
        return True

    failed = said(notices.name, *differ(named, everywhere), "the program links on the released targets")
    program = {f"{PROGRAM} {release.version}"}
    for target, crates in by_target.items():
        bom = json.loads((boms / names[target]).read_text(encoding="utf-8"))
        failed = said(names[target], *differ(bill_crates(bom), crates - program), f"the program links on {target}") or failed
    bills = {names[target] for target in by_target}
    for path in sorted(boms.glob("*.cdx.json")):
        if path.name in bills:
            continue
        listed = bill_crates(json.loads(path.read_text(encoding="utf-8")))
        unlinked = sorted(listed - everywhere)
        print(f"{path.name}: a crate's bill; it lists {len(listed & everywhere)} crates the program links, each in the notices" + (f", and {', '.join(unlinked)}, which it does not link" if unlinked else ""))
    if failed:
        sys.exit(1)

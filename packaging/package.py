# SPDX-License-Identifier: Apache-2.0
# /// script
# requires-python = ">=3.11"
# ///
"""Packs the program, built once for a platform, into each artefact of a release.

Run with `uv run --no-project packaging/package.py <command>`:

- `matrix [--musl]` prints the platforms of `release.toml`, with their
  artefacts' names, as the workflow's matrix.
- `bundles --within D [--list]` prints each bill of materials with the
  artefacts it describes, all in D, as the workflow's matrix; with `--list`,
  every file a release holds, one a line.
- `crates` prints the crates that are published, one a line, in the order of
  `members` of the root `Cargo.toml`.
- `boms --out D` writes into D, with `cargo cyclonedx`, the bill of
  materials of the program on each platform and of each published crate.
- `answer FILE` checks that FILE holds what `munus describe` answers: one
  line of JSON, `ok` true.
- `pin TOOL` prints the version that `[package.metadata.pins]` of
  `tools/xtask/Cargo.toml` pins for TOOL, so that the workflow installs it
  at its one pin.
- `platform --target T --binary B --out D` writes, from the binary B built
  for T, the archive, the wheel and the folder of T's npm package into D.
- `chooser --out D` writes the folder of the npm package that chooses a
  platform's package into D.

Every artefact takes the version of the workspace, `version` of
`[workspace.package]` in the root `Cargo.toml`, and its names from
`release.toml`; nothing here states either. Standard library only, and every
file it writes is the same for the same input, byte for byte.
"""

import sys

if sys.version_info < (3, 11):
    sys.exit("package.py needs Python 3.11 or later, which reads TOML.")

import argparse
import base64
import gzip
import hashlib
import io
import json
import shutil
import struct
import subprocess
import tarfile
import tomllib
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RELEASE = ROOT / "packaging" / "release.toml"
LAUNCHER = ROOT / "packaging" / "npm" / "munus.js"
PROGRAM = "munus"
PROGRAM_CRATE = ROOT / "crates" / "hosts" / PROGRAM
LICENCE_FILES = ("LICENSE", "NOTICE")
# A fixed time for every entry of a zip or a tar, so that a rebuild is the
# same file: the earliest a zip can hold.
EPOCH = (1980, 1, 1, 0, 0, 0)
EPOCH_SECONDS = 315532800


def read_toml(path: Path) -> dict:
    with path.open("rb") as file:
        return tomllib.load(file)


class Release:
    """What `release.toml` and the workspace state, read once."""

    def __init__(self) -> None:
        release = read_toml(RELEASE)
        workspace = read_toml(ROOT / "Cargo.toml")
        crate = read_toml(PROGRAM_CRATE / "Cargo.toml")
        self.project: str = release["pypi-project"]
        self.scope: str = release["npm-scope"]
        self.platforms: list[dict] = release["platform"]
        self.version: str = workspace["workspace"]["package"]["version"]
        self.licence: str = workspace["workspace"]["package"]["license"]
        self.repository: str = workspace["workspace"]["package"]["repository"]
        self.description: str = crate["package"]["description"]
        self.readme: str = (PROGRAM_CRATE / "README.md").read_text(encoding="utf-8")
        self.members: dict[str, Path] = {}
        self.crates: list[str] = []
        for member in workspace["workspace"]["members"]:
            package = read_toml(ROOT / member / "Cargo.toml")["package"]
            self.members[package["name"]] = ROOT / member
            if package.get("publish", True) is not False:
                self.crates.append(package["name"])

    def archive_name(self, target: str) -> str:
        return f"{PROGRAM}-{self.version}-{target}.tar.gz"

    def wheel_name(self, platform: dict) -> str:
        name = self.project.replace("-", "_")
        return f"{name}-{self.version}-py3-none-{'.'.join(platform['wheel'])}.whl"

    def npm_file(self, word: str) -> str:
        """The file that `npm pack` writes for `<scope>/<word>`."""
        return f"{self.scope.removeprefix('@')}-{word}-{self.version}.tgz"

    def bundles(self) -> list[dict]:
        """Each bill of materials and the artefacts it describes: a platform's
        archive, wheel and npm package hold one program; each crate and the
        package that chooses are their own."""
        bundles = [
            {
                "name": platform["target"],
                "subjects": [self.archive_name(platform["target"]), self.wheel_name(platform), self.npm_file(platform["npm"])],
                "bom": f"{PROGRAM}-{self.version}-{platform['target']}.cdx.json",
            }
            for platform in self.platforms
        ]
        for crate in self.crates:
            subject = f"{crate}-{self.version}.crate"
            bundles.append({"name": crate, "subjects": [subject], "bom": f"{subject}.cdx.json"})
        chooser = self.npm_file(PROGRAM)
        bundles.append({"name": "npm", "subjects": [chooser], "bom": f"{chooser}.cdx.json"})
        return bundles

    def platform(self, target: str) -> dict:
        for platform in self.platforms:
            if platform["target"] == target:
                return platform
        sys.exit(f"package.py: `{target}` is no target of `{RELEASE.relative_to(ROOT)}`.")

    def npm_name(self, word: str) -> str:
        return f"{self.scope}/{word}"

    def npm_manifest(self, word: str, extra: dict) -> dict:
        manifest = {
            "name": self.npm_name(word),
            "version": self.version,
            "description": self.description,
            "license": self.licence,
            "repository": {"type": "git", "url": f"git+{self.repository}.git"},
            "publishConfig": {"access": "public"},
        }
        manifest.update(extra)
        return manifest


def macos_minimum(binary: bytes) -> tuple[int, int]:
    """The oldest macOS a 64-bit Mach-O binary runs on, as major and minor:
    `minos` of its `LC_BUILD_VERSION`, or `version` of the older
    `LC_VERSION_MIN_MACOSX`, which the linker writes for a target below 10.14."""
    magic, _, _, _, commands = struct.unpack_from("<IiiII", binary)
    if magic != 0xFEEDFACF:
        sys.exit("package.py: the binary is not a 64-bit Mach-O file.")
    offset = 32
    for _ in range(commands):
        command, size = struct.unpack_from("<II", binary, offset)
        # LC_BUILD_VERSION holds the platform first, LC_VERSION_MIN_MACOSX not.
        at = {0x32: 12, 0x24: 8}.get(command)
        if at is not None:
            version = struct.unpack_from("<I", binary, offset + at)[0]
            return version >> 16, (version >> 8) & 0xFF
        offset += size
    sys.exit("package.py: the binary states the oldest macOS it runs on in no load command read here.")


def linked_statically(binary: bytes) -> bool:
    """Whether a 64-bit little-endian ELF binary asks for no program
    interpreter, so that it loads no C library of the machine."""
    if binary[:6] != b"\x7fELF\x02\x01":
        sys.exit("package.py: the binary is not a 64-bit little-endian ELF file.")
    table, = struct.unpack_from("<Q", binary, 0x20)
    size, count = struct.unpack_from("<HH", binary, 0x36)
    kinds = [struct.unpack_from("<I", binary, table + index * size)[0] for index in range(count)]
    return 3 not in kinds  # PT_INTERP


def meets_tags(platform: dict, binary: bytes) -> None:
    """Refuses a binary that its wheel's tags would promise to a machine it
    does not run on."""
    for tag in platform["wheel"]:
        if tag.startswith("macosx_"):
            major, minor = (int(part) for part in tag.split("_")[1:3])
            found = macos_minimum(binary)
            if found > (major, minor):
                sys.exit(f"package.py: the binary needs macOS {found[0]}.{found[1]}, and the tag `{tag}` promises {major}.{minor}.")
        elif tag.startswith(("manylinux", "musllinux")) and not linked_statically(binary):
            sys.exit(f"package.py: the binary loads a C library, and the tag `{tag}` promises it runs with any.")


def write_bytes(path: Path, data: bytes, mode: int = 0o644) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    path.chmod(mode)


def licence_files() -> list[tuple[str, bytes]]:
    return [(name, (ROOT / name).read_bytes()) for name in LICENCE_FILES]


def archive(release: Release, target: str, binary: bytes, out: Path) -> Path:
    """`munus-<version>-<target>.tar.gz`: the program, its readme and licence."""
    path = out / release.archive_name(target)
    folder = path.name.removesuffix(".tar.gz")
    files = [(PROGRAM, binary, 0o755), ("README.md", release.readme.encode(), 0o644)]
    files += [(name, data, 0o644) for name, data in licence_files()]
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode="w", format=tarfile.PAX_FORMAT) as tar:
        for name, data, mode in files:
            info = tarfile.TarInfo(f"{folder}/{name}")
            info.size, info.mode, info.mtime = len(data), mode, EPOCH_SECONDS
            info.uname = info.gname = ""
            tar.addfile(info, io.BytesIO(data))
    write_bytes(path, gzip.compress(buffer.getvalue(), mtime=0))
    return path


def record_line(name: str, data: bytes) -> str:
    digest = base64.urlsafe_b64encode(hashlib.sha256(data).digest()).rstrip(b"=").decode()
    return f"{name},sha256={digest},{len(data)}"


def wheel(release: Release, platform: dict, binary: bytes, out: Path) -> Path:
    """A wheel whose only content is the program, as the binary distribution
    format and the core metadata specify:
    https://packaging.python.org/en/latest/specifications/binary-distribution-format/
    """
    name = release.project.replace("-", "_")
    stem = f"{name}-{release.version}"
    info = f"{stem}.dist-info"
    tags = platform["wheel"]
    metadata = "\n".join(
        [
            "Metadata-Version: 2.4",
            f"Name: {release.project}",
            f"Version: {release.version}",
            f"Summary: {release.description}",
            f"License-Expression: {release.licence}",
            *[f"License-File: {licence}" for licence in LICENCE_FILES],
            f"Project-URL: Repository, {release.repository}",
            "Description-Content-Type: text/markdown",
            "",
            release.readme,
        ]
    )
    wheel_file = "\n".join(
        ["Wheel-Version: 1.0", "Root-Is-Purelib: false", *[f"Tag: py3-none-{tag}" for tag in tags], ""]
    )
    files = [(f"{stem}.data/scripts/{PROGRAM}", binary, 0o755)]
    files += [(f"{info}/licenses/{licence}", data, 0o644) for licence, data in licence_files()]
    files += [(f"{info}/METADATA", metadata.encode(), 0o644), (f"{info}/WHEEL", wheel_file.encode(), 0o644)]
    record = [record_line(path, data) for path, data, _ in files] + [f"{info}/RECORD,,", ""]
    files.append((f"{info}/RECORD", "\n".join(record).encode(), 0o644))
    path = out / release.wheel_name(platform)
    path.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_DEFLATED) as zip_file:
        for entry, data, mode in files:
            item = zipfile.ZipInfo(entry, date_time=EPOCH)
            item.external_attr = (0o100000 | mode) << 16
            item.compress_type = zipfile.ZIP_DEFLATED
            zip_file.writestr(item, data)
    return path


def npm_platform(release: Release, platform: dict, binary: bytes, out: Path) -> Path:
    """The folder of a platform's npm package: the program, chosen by `os` and `cpu`."""
    system, cpu = platform["npm"].split("-")
    folder = out / "npm" / platform["npm"]
    manifest = release.npm_manifest(
        platform["npm"],
        {"os": [system], "cpu": [cpu], "files": [f"bin/{PROGRAM}"], "preferUnplugged": True},
    )
    write_package(folder, manifest, release)
    write_bytes(folder / "bin" / PROGRAM, binary, 0o755)
    return folder


def npm_chooser(release: Release, out: Path) -> Path:
    """The folder of the package that depends on each platform's package,
    optionally, and runs the one that npm installed, as esbuild ships."""
    folder = out / "npm" / PROGRAM
    optional = {release.npm_name(platform["npm"]): release.version for platform in release.platforms}
    manifest = release.npm_manifest(
        PROGRAM,
        {
            "bin": {PROGRAM: f"bin/{PROGRAM}.js"},
            "files": [f"bin/{PROGRAM}.js"],
            "optionalDependencies": optional,
        },
    )
    write_package(folder, manifest, release)
    write_bytes(folder / "bin" / f"{PROGRAM}.js", LAUNCHER.read_bytes(), 0o755)
    return folder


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
    return written


def write_package(folder: Path, manifest: dict, release: Release) -> None:
    if folder.exists():
        shutil.rmtree(folder)
    write_bytes(folder / "package.json", (json.dumps(manifest, indent=2) + "\n").encode())
    write_bytes(folder / "README.md", release.readme.encode())
    for name, data in licence_files():
        write_bytes(folder / name, data)


def main() -> None:
    parser = argparse.ArgumentParser(prog="package.py", description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)
    matrix = commands.add_parser("matrix")
    matrix.add_argument("--musl", action="store_true", help="only the platforms whose wheel installs with musl")
    bundles = commands.add_parser("bundles")
    bundles.add_argument("--within", required=True, help="the folder that holds every artefact")
    bundles.add_argument("--list", action="store_true", help="every file, one a line, sorted")
    commands.add_parser("crates")
    answer = commands.add_parser("answer")
    answer.add_argument("file", type=Path)
    bom = commands.add_parser("boms")
    bom.add_argument("--out", required=True, type=Path)
    pin = commands.add_parser("pin")
    pin.add_argument("tool")
    platform = commands.add_parser("platform")
    platform.add_argument("--target", required=True)
    platform.add_argument("--binary", required=True, type=Path)
    platform.add_argument("--out", required=True, type=Path)
    chooser = commands.add_parser("chooser")
    chooser.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()

    if args.command == "answer":
        lines = args.file.read_text(encoding="utf-8").splitlines()
        answer = json.loads(lines[0]) if len(lines) == 1 else None
        if not isinstance(answer, dict) or answer.get("ok") is not True or answer.get("command") != "describe":
            sys.exit(f"package.py: `{args.file}` is not the one JSON line of `munus describe`: {lines!r}")
        print(f"{args.file}: one line, `ok` true, `command` `describe`")
        return
    if args.command == "pin":
        pins = read_toml(ROOT / "tools" / "xtask" / "Cargo.toml")["package"]["metadata"]["pins"]
        if args.tool not in pins:
            sys.exit(f"package.py: `tools/xtask/Cargo.toml` pins no `{args.tool}`.")
        print(pins[args.tool])
        return
    release = Release()
    if args.command == "matrix":
        include = [
            {
                "target": platform["target"],
                "runner": platform["runner"],
                "wheel": release.wheel_name(platform),
                "npm": release.npm_file(platform["npm"]),
                "chooser": release.npm_file(PROGRAM),
            }
            for platform in release.platforms
            if not args.musl or any(tag.startswith("musllinux") for tag in platform["wheel"])
        ]
        print(json.dumps({"include": include}))
    elif args.command == "crates":
        print("\n".join(release.crates))
    elif args.command == "boms":
        for written in boms(release, args.out):
            print(written)
    elif args.command == "bundles":
        within = args.within.rstrip("/")
        found = release.bundles()
        if args.list:
            files = [name for bundle in found for name in [*bundle["subjects"], bundle["bom"]]]
            print("\n".join(sorted(files)))
            return
        include = [
            {
                "name": bundle["name"],
                "subjects": "\n".join(f"{within}/{subject}" for subject in bundle["subjects"]),
                "bom": f"{within}/{bundle['bom']}",
            }
            for bundle in found
        ]
        print(json.dumps({"include": include}))
    elif args.command == "platform":
        found = release.platform(args.target)
        binary = args.binary.read_bytes()
        meets_tags(found, binary)
        for written in (
            archive(release, args.target, binary, args.out),
            wheel(release, found, binary, args.out),
            npm_platform(release, found, binary, args.out),
        ):
            print(written)
    else:
        print(npm_chooser(release, args.out))


if __name__ == "__main__":
    main()

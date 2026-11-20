# SPDX-License-Identifier: Apache-2.0
# /// script
# requires-python = ">=3.11"
# ///
"""Packs the program, built once for a platform, into each artefact of a release.

Run with `uv run --no-project packaging/package.py <command>`:

- `matrix [--musl]` prints the platforms of `release.toml`, with their
  artefacts' names, as the workflow's matrix.
- `bundles --within D` prints each bill of materials with the artefacts it
  describes, all in D, as the workflow's matrix.
- `files` prints every file a release holds, one a line, sorted.
- `manifests` prints, as JSON, the `package.json` of each npm package and the
  wheels' `METADATA`, which need no binary, for the stage `release` to judge.
- `crates` prints the crates that are published, one a line, in the order of
  `members` of the root `Cargo.toml`.
- `boms --out D` writes into D, with `cargo cyclonedx`, the bill of
  materials of the program on each platform and of each published crate.
- `answer FILE` checks that FILE holds what `munus describe` answers: one
  line of JSON, `ok` true.
- `version` prints, as JSON, the workspace's version, PyPI's spelling of it,
  the release's tag `v<version>`, the npm package that chooses, the project
  on PyPI and the repository.
- `pin TOOL` prints the version that `[package.metadata.pins]` of
  `tools/xtask/Cargo.toml` pins for TOOL, so that the workflow installs it
  at its one pin.
- `platform --target T --binary B --notices N --out D` writes, from the binary B built
  for T, the archive, the wheel and T's npm package into D. hatchling writes
  the wheel, so this command runs with the interpreter of an environment
  installed from `wheel/build.txt`.
- `chooser --notices N --out D` writes the npm package that chooses a platform's
  package into D, and its folder unpacked.
- `bom-folder --platforms P --out D` writes into D a `package.json` of the
  package that chooses whose optional dependencies are the platforms'
  packages in P, as local files, so that `npm sbom` lists all four from a
  lockfile, whatever the runner's platform. It is never packed.
- `check-wheel FILE...` checks each wheel against the one list of what a
  wheel of the release may hold, and its tags against PyPI's own rule;
  every wheel is checked so when it is written, again where it is run, and
  before it is uploaded.
- `npm-order --within D` prints the npm packages in D in the order npm
  receives them: every platform's, then the package that chooses.
- `build-licences` checks the licence of every package of the build's
  environment against `allow` of `deny.toml` and `release.toml`'s one
  exception, run by that environment's interpreter.
- `runtime node|python` prints the exact Node or Python that `release.toml`
  pins for the release's jobs.
- `npm-can-stage VERSION` refuses an npm too old to stage a version.
- `notices-cover --notices F --boms D --tree T` refuses notices that do not
  name every crate that a bill of materials in D lists and the program links
  (T, from `cargo tree`); it prints a bill's crate that is not linked.
- `steady-bom FILE...` makes each bill the same bytes on every run of one
  commit: its time from `SOURCE_DATE_EPOCH`, its serial from its content.
- `image-digest` pulls `IMAGE` (the PyPI action's image, by its tag) and
  refuses unless its digest is `IMAGE_DIGEST`, the recorded one.
- `notices-name` prints the name of the notices as a file of the release.
- `check` runs the producer's own cases, for the stage `release`.

Every artefact takes the version of the workspace, `version` of
`[workspace.package]` in the root `Cargo.toml`, in one of the forms of
`VERSION`, and its names from `release.toml`; nothing here states either. The
standard library only, but for the wheel, which hatchling writes from the
lock's environment through `wheel/hatch_build.py`; every file it writes is
the same for the same input, byte for byte, whatever machine or Node writes
it: the npm packages are packed here, not by `npm pack`, and the wheel is
built twice and refused unless both builds are the same bytes.
"""

import sys

if sys.version_info < (3, 11):
    sys.exit("package.py needs Python 3.11 or later, which reads TOML.")

import argparse
import base64
import contextlib
import datetime
import email
import gzip
import hashlib
import io
import json
import os
import re
import shutil
import struct
import subprocess
import tarfile
import tempfile
import tomllib
import uuid
import warnings
import zipfile
import zlib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
RELEASE = ROOT / "packaging" / "release.toml"
LAUNCHER = ROOT / "packaging" / "npm" / "munus.js"
WHEEL_HOOK = ROOT / "packaging" / "wheel" / "hatch_build.py"
# What builds the wheel, and the `uv` that `prove-musl` installs on Alpine:
# each a lock of one version and its hashes per package.
BUILD_LOCK = ROOT / "packaging" / "wheel" / "build.txt"
UV_LOCK = ROOT / "packaging" / "musl" / "uv.txt"
# The licence policy for what the project depends on: `allow` of `[licenses]`.
POLICY = ROOT / "deny.toml"
PROGRAM = "munus"
PROGRAM_CRATE = ROOT / "crates" / "hosts" / PROGRAM
# The licence files each archive, wheel and npm package holds: the project's
# own, and the notices of every crate the program links, which the job
# `notices` writes with cargo-about (`packaging/notices/`) and `platform` and
# `chooser` take as `--notices`.
NOTICES = "THIRD-PARTY-NOTICES"
LICENCE_FILES = ("LICENSE", "NOTICE", NOTICES)
# A fixed time for every entry of a zip or a tar, so that a rebuild is the
# same file: the earliest a zip can hold.
EPOCH = (1980, 1, 1, 0, 0, 0)
EPOCH_SECONDS = 315532800
# The processor each Rust target names first, as a Mach-O's `cputype` and an
# ELF's `e_machine` give it.
MACH_O_CPUS = {0x01000007: "x86_64", 0x0100000C: "aarch64"}
ELF_MACHINES = {0x3E: "x86_64", 0xB7: "aarch64"}


# The forms a release's version takes, which all three registries read alike:
# `X.Y.Z`, or a pre-release `X.Y.Z-alpha.N`, `X.Y.Z-beta.N` or `X.Y.Z-rc.N`;
# never build metadata (`+…`). PyPI spells a pre-release `X.Y.ZaN`, `X.Y.ZbN`,
# `X.Y.ZrcN`, which orders as SemVer does.
VERSION = re.compile(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)(?:-(alpha|beta|rc)\.(0|[1-9][0-9]*))?")
PYTHON_PRE = {"alpha": "a", "beta": "b", "rc": "rc"}


def python_spelling(version: str) -> str:
    """The version as PyPI spells it: `1.2.3` stays, `1.2.3-rc.1` is `1.2.3rc1`.
    Refuses any other form."""
    found = VERSION.fullmatch(version)
    if found is None:
        sys.exit(f"package.py: the workspace's version `{version}` is not `X.Y.Z` or `X.Y.Z-alpha.N`, `-beta.N`, `-rc.N`, the forms a release takes.")
    major, minor, patch, pre, number = found.groups()
    return f"{major}.{minor}.{patch}" + (f"{PYTHON_PRE[pre]}{number}" if pre else "")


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
        self.exceptions: list[dict] = release.get("build-licence-exception", [])
        self.node: str = release["node"]
        # The notices, when a command that packs is given them.
        self.notices: bytes | None = None
        self.python: str = release["python"]
        self.version: str = workspace["workspace"]["package"]["version"]
        self.python_version: str = python_spelling(self.version)
        self.licence: str = workspace["workspace"]["package"]["license"]
        self.repository: str = workspace["workspace"]["package"]["repository"]
        self.description: str = crate["package"]["description"]
        self.readme: str = (PROGRAM_CRATE / "README.md").read_text(encoding="utf-8")
        self.members: dict[str, Path] = {}
        self.crates: list[str] = []
        # Each published crate's version: the program's, which a stable crate
        # inherits, or an internal crate's own `0.0.N`.
        self.crate_versions: dict[str, str] = {}
        for member in workspace["workspace"]["members"]:
            package = read_toml(ROOT / member / "Cargo.toml")["package"]
            self.members[package["name"]] = ROOT / member
            if package.get("publish", True) is not False:
                self.crates.append(package["name"])
                own = package.get("version")
                self.crate_versions[package["name"]] = own if isinstance(own, str) else self.version

    def archive_name(self, target: str) -> str:
        return f"{PROGRAM}-{self.version}-{target}.tar.gz"

    def wheel_name(self, platform: dict) -> str:
        name = self.project.replace("-", "_")
        return f"{name}-{self.python_version}-py3-none-{'.'.join(platform['wheel'])}.whl"

    def notices_file(self) -> str:
        """The notices as a file of the release, beside the archives."""
        return f"{PROGRAM}-{self.version}-third-party-notices.txt"

    def npm_file(self, word: str) -> str:
        """The file of `<scope>/<word>`, named as `npm pack` names it."""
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
            subject = f"{crate}-{self.crate_versions[crate]}.crate"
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

    def platform_manifest(self, platform: dict) -> dict:
        """A platform's npm package: the program, chosen by `os` and `cpu`."""
        system, cpu = platform["npm"].split("-")
        extra = {"os": [system], "cpu": [cpu], "files": [f"bin/{PROGRAM}", "NOTICE", NOTICES], "preferUnplugged": True}
        return self.npm_manifest(platform["npm"], extra)

    def chooser_manifest(self) -> dict:
        """The package that depends on each platform's package, optionally,
        and runs the one that npm installed, as esbuild ships."""
        optional = {self.npm_name(platform["npm"]): self.version for platform in self.platforms}
        extra = {"bin": {PROGRAM: f"bin/{PROGRAM}.js"}, "files": [f"bin/{PROGRAM}.js", "NOTICE", NOTICES], "optionalDependencies": optional}
        return self.npm_manifest(PROGRAM, extra)

    def metadata(self) -> str:
        """The name and version that every wheel's `METADATA` carries, as
        hatchling reads them from the project `wheel_project` writes."""
        project = tomllib.loads(wheel_project(self, self.platforms[0]))["project"]
        return f"Name: {project['name']}\nVersion: {project['version']}\n"


def macos_binary(binary: bytes) -> tuple[str, tuple[int, int]]:
    """A 64-bit Mach-O binary's processor, and the oldest macOS it runs on, as
    major and minor: `minos` of its `LC_BUILD_VERSION`, or `version` of the
    older `LC_VERSION_MIN_MACOSX`, which the linker writes below 10.14."""
    magic, cputype, _, _, commands = struct.unpack_from("<IIiII", binary)
    if magic != 0xFEEDFACF:
        sys.exit("package.py: the binary is not a 64-bit Mach-O file.")
    offset = 32
    for _ in range(commands):
        command, size = struct.unpack_from("<II", binary, offset)
        # LC_BUILD_VERSION holds the platform first, LC_VERSION_MIN_MACOSX not.
        at = {0x32: 12, 0x24: 8}.get(command)
        if at is not None:
            version = struct.unpack_from("<I", binary, offset + at)[0]
            return MACH_O_CPUS.get(cputype, hex(cputype)), (version >> 16, (version >> 8) & 0xFF)
        offset += size
    sys.exit("package.py: the binary states the oldest macOS it runs on in no load command read here.")


def linux_binary(binary: bytes) -> tuple[str, bool]:
    """A 64-bit little-endian ELF binary's processor, and whether it asks for
    no program interpreter, so that it loads no C library of the machine."""
    if binary[:6] != b"\x7fELF\x02\x01":
        sys.exit("package.py: the binary is not a 64-bit little-endian ELF file.")
    machine = struct.unpack_from("<H", binary, 0x12)[0]
    table = struct.unpack_from("<Q", binary, 0x20)[0]
    size, count = struct.unpack_from("<HH", binary, 0x36)
    kinds = [struct.unpack_from("<I", binary, table + index * size)[0] for index in range(count)]
    return ELF_MACHINES.get(machine, hex(machine)), 3 not in kinds  # 3 is PT_INTERP


# The processor a wheel tag's architecture names, as the binary's header
# gives it.
TAG_ARCHES = {"x86_64": "x86_64", "aarch64": "aarch64", "arm64": "aarch64"}

# The oldest macOS a Rust target's binary states by default, for the
# stand-in headers of the producer's cases; the build checks the real one.
RUST_MACOS = {"x86_64-apple-darwin": (10, 12), "aarch64-apple-darwin": (11, 0)}
MACH_O_CPU = {"x86_64": 0x01000007, "aarch64": 0x0100000C}
ELF_MACHINE = {"x86_64": 0x3E, "aarch64": 0xB7}


def stand_in_binary(target: str, macos: tuple[int, int] | None = None, interpreter: bool = False) -> bytes:
    """A binary's header as the build of `target` writes it, and nothing
    else: a Mach-O with `LC_BUILD_VERSION` stating `macos` (Rust's default
    for the target when None), or a static ELF (with `PT_INTERP` when
    `interpreter`)."""
    cpu = target.split("-")[0]
    if target.endswith("-apple-darwin"):
        major, minor = macos or RUST_MACOS[target]
        command = struct.pack("<IIIIII", 0x32, 24, 1, (major << 16) | (minor << 8), 0, 0)
        return struct.pack("<IIiIIIII", 0xFEEDFACF, MACH_O_CPU[cpu], 0, 2, 1, len(command), 0, 0) + command
    kinds = [1, 3] if interpreter else [1]
    header = b"\x7fELF\x02\x01" + bytes(10) + struct.pack("<HHIQQQIHHHHHH", 2, ELF_MACHINE[cpu], 1, 0, 64, 0, 0, 64, 56, len(kinds), 0, 0, 0)
    return header + b"".join(struct.pack("<II", kind, 0) + bytes(48) for kind in kinds)


def meets_tags(platform: dict, binary: bytes) -> None:
    """Refuses a binary that its target and its wheel's tags would promise to
    a machine it does not run on: another processor, a newer macOS, a C
    library."""
    wanted = platform["target"].split("-")[0]
    if platform["target"].endswith("-apple-darwin"):
        cpu, oldest = macos_binary(binary)
        for tag in platform["wheel"]:
            major, minor = (int(part) for part in tag.split("_")[1:3])
            if oldest > (major, minor):
                sys.exit(f"package.py: the binary needs macOS {oldest[0]}.{oldest[1]}, and the tag `{tag}` promises {major}.{minor}.")
    else:
        cpu, static = linux_binary(binary)
        if not static:
            sys.exit("package.py: the binary loads a C library, and its tags promise it runs with any.")
    if cpu != wanted:
        sys.exit(f"package.py: the binary is for `{cpu}`, and `{platform['target']}` is for `{wanted}`.")
    for tag in platform["wheel"]:
        arch = next((name for name in TAG_ARCHES if tag.endswith(f"_{name}")), None)
        if TAG_ARCHES.get(arch) != cpu:
            sys.exit(f"package.py: the tag `{tag}` is for `{arch}`, and the binary is for `{cpu}`.")


def write_bytes(path: Path, data: bytes, mode: int = 0o644) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    path.chmod(mode)


def licence_files(release: "Release") -> list[tuple[str, bytes]]:
    """The licence files' names and bytes; the notices are the ones given."""
    if release.notices is None:
        sys.exit(f"package.py: give the notices with `--notices`, the `{NOTICES}` that the job `notices` writes.")
    return [(name, release.notices if name == NOTICES else (ROOT / name).read_bytes()) for name in LICENCE_FILES]


def tar_gz(path: Path, folder: str, files: list[tuple[str, bytes, int]]) -> Path:
    """A gzipped tar of `files` under `folder/`, with fixed times and owners."""
    buffer = io.BytesIO()
    with tarfile.open(fileobj=buffer, mode="w", format=tarfile.PAX_FORMAT) as tar:
        for name, data, mode in files:
            info = tarfile.TarInfo(f"{folder}/{name}")
            info.size, info.mode, info.mtime = len(data), mode, EPOCH_SECONDS
            info.uname = info.gname = ""
            tar.addfile(info, io.BytesIO(data))
    write_bytes(path, gzip_bytes(buffer.getvalue()))
    return path


def gzip_bytes(data: bytes) -> bytes:
    """`data` gzipped the same way by any Python on zlib: a fixed header (no
    name, no time, `XFL` 0, `OS` 255), raw deflate at level 6, then the CRC-32
    and the length. `gzip.compress` leaves the header and the stream to the
    Python that runs it, and two runners wrote two files from one tar."""
    deflate = zlib.compressobj(6, zlib.DEFLATED, -15)
    body = deflate.compress(data) + deflate.flush()
    return b"\x1f\x8b\x08\x00\x00\x00\x00\x00\x00\xff" + body + struct.pack("<II", zlib.crc32(data), len(data) & 0xFFFFFFFF)


def archive(release: Release, target: str, binary: bytes, out: Path) -> Path:
    """`munus-<version>-<target>.tar.gz`: the program, its readme and licence."""
    path = out / release.archive_name(target)
    files = [(PROGRAM, binary, 0o755), ("README.md", release.readme.encode(), 0o644)]
    files += [(name, data, 0o644) for name, data in licence_files(release)]
    return tar_gz(path, path.name.removesuffix(".tar.gz"), files)


def record_line(name: str, data: bytes) -> str:
    digest = base64.urlsafe_b64encode(hashlib.sha256(data).digest()).rstrip(b"=").decode()
    return f"{name},sha256={digest},{len(data)}"


def wheel_project(release: Release, platform: dict) -> str:
    """The `pyproject.toml` from which hatchling writes a platform's wheel:
    the release's names and version, core metadata 2.4, and the hook with the
    program and the tag. Strings are written as JSON writes them, which TOML
    reads alike."""
    q = json.dumps
    tag = f"py3-none-{'.'.join(platform['wheel'])}"
    return "\n".join(
        [
            "[build-system]",
            f"requires = [{q('hatchling')}]",
            f"build-backend = {q('hatchling.build')}",
            "",
            "[project]",
            f"name = {q(release.project)}",
            f"version = {q(release.python_version)}",
            f"description = {q(release.description)}",
            f"readme = {{ file = {q('README.md')}, content-type = {q('text/markdown')} }}",
            f"license = {q(release.licence)}",
            f"license-files = [{', '.join(q(name) for name in LICENCE_FILES)}]",
            "",
            "[project.urls]",
            f"Repository = {q(release.repository)}",
            "",
            "[tool.hatch.build.targets.wheel]",
            "bypass-selection = true",
            f"core-metadata-version = {q('2.4')}",
            "",
            "[tool.hatch.build.targets.wheel.hooks.custom]",
            f"path = {q(WHEEL_HOOK.name)}",
            f"program = {q(PROGRAM)}",
            f"tag = {q(tag)}",
            "",
        ]
    )


def hatchling_build(release: Release, platform: dict, binary: bytes, out: Path) -> Path:
    """One build of the platform's wheel by hatchling, through the hook
    `wheel/hatch_build.py`, from a folder that holds the project, the hook,
    the readme, the licence files and the program, and nothing else, with
    `SOURCE_DATE_EPOCH` fixed. hatchling is the one installed beside the
    interpreter that runs this, from `wheel/build.txt`; nothing is fetched."""
    with tempfile.TemporaryDirectory() as folder:
        project = Path(folder)
        write_bytes(project / "pyproject.toml", wheel_project(release, platform).encode())
        write_bytes(project / WHEEL_HOOK.name, WHEEL_HOOK.read_bytes())
        write_bytes(project / "README.md", release.readme.encode())
        for name, data in licence_files(release):
            write_bytes(project / name, data)
        write_bytes(project / PROGRAM, binary, 0o755)
        out.mkdir(parents=True, exist_ok=True)
        build = "import sys\nfrom hatchling.build import build_wheel\nprint(build_wheel(sys.argv[1]))"
        environment = {"PATH": "/usr/bin:/bin", "SOURCE_DATE_EPOCH": str(EPOCH_SECONDS)}
        done = subprocess.run([sys.executable, "-I", "-c", build, str(out.resolve())], cwd=project, env=environment, capture_output=True, text=True)
    if done.returncode != 0:
        sys.exit(f"package.py: hatchling did not write the wheel: {done.stderr.strip()}")
    return out / done.stdout.strip().splitlines()[-1]


def wheel(release: Release, platform: dict, binary: bytes, out: Path, build=None) -> Path:
    """The platform's wheel, written by hatchling: the program, kept byte for
    byte, under `.data/scripts/`, and hatchling's `METADATA`, `WHEEL`, licence
    files and `RECORD`. Refused before the build when a tag is one PyPI
    refuses; built twice, and refused unless both builds are the same bytes
    and the wheel holds the one list (`wheel_problems`) with this binary.
    `build` is hatchling's build, `hatchling_build`, but in the producer's
    own cases, which hand it a stand-in."""
    build = build or hatchling_build
    refused = [tag for tag in platform["wheel"] if not pypi_accepts(tag)]
    if refused:
        sys.exit(f"package.py: PyPI refuses the platform tag `{refused[0]}`, so no wheel is written.")
    with tempfile.TemporaryDirectory() as folder:
        again = build(release, platform, binary, Path(folder))
        path = build(release, platform, binary, out)
        if again.read_bytes() != path.read_bytes():
            sys.exit(f"package.py: two builds of `{path.name}` differ, and a wheel is the same bytes from the same binary.")
    problems = wheel_problems(path, release, platform, binary)
    if problems:
        sys.exit(f"package.py: the wheel `{path.name}` is wrong: " + "; ".join(problems) + ".")
    return path


def write_zip(path: Path, files: list[tuple[str, bytes, int]]) -> Path:
    """A zip of `files`, each a regular file with its mode and a fixed time."""
    path.parent.mkdir(parents=True, exist_ok=True)
    with zipfile.ZipFile(path, "w", compression=zipfile.ZIP_DEFLATED) as zip_file:
        for entry, data, mode in files:
            item = zipfile.ZipInfo(entry, date_time=EPOCH)
            item.external_attr = (0o100000 | mode) << 16
            item.compress_type = zipfile.ZIP_DEFLATED
            zip_file.writestr(item, data)
    return path


# PyPI's rule for a wheel's platform tag, for the systems this release
# builds, as PyPI's own code holds it: `is_valid_platform_tag` of
# `warehouse/utils/wheel.py` of PyPI's code, read at its commit 27a1542 on
# 2026-11-20. A tag of the static list; `macosx_10_<minor>_<arch>`,
# or `macosx_<major>_0_<arch>` for a major of `PYPI_MACOS_MAJORS`, each with an
# arch of `PYPI_MACOS_ARCHES`; `manylinux_<x>_<y>_<arch>` and
# `musllinux_<x>_<y>_<arch>` with an arch of `PYPI_LINUX_ARCHES`, and
# manylinux also `ppc64`. PyPI's other families (Windows, iOS, Android,
# Emscripten) are refused here: no platform of the release names one.
PYPI_STATIC = {
    "manylinux1_x86_64", "manylinux1_i686", "manylinux2010_x86_64", "manylinux2010_i686",
    "manylinux2014_x86_64", "manylinux2014_i686", "manylinux2014_aarch64", "manylinux2014_armv7l",
    "manylinux2014_ppc64", "manylinux2014_ppc64le", "manylinux2014_s390x", "linux_armv6l", "linux_armv7l",
}
PYPI_MACOS_ARCHES = {"ppc", "ppc64", "i386", "x86_64", "arm64", "intel", "fat", "fat3", "fat64", "universal", "universal2"}
PYPI_MACOS_MAJORS = {"11", "12", "13", "14", "15", "26", "27"}
PYPI_LINUX_ARCHES = {"x86_64", "i686", "aarch64", "armv7l", "ppc64le", "s390x", "riscv64"}
PYPI_MACOS = re.compile(r"macosx_(?P<major>\d+)_(?P<minor>\d+)_(?P<arch>.*)")
PYPI_LINUX = re.compile(r"(?P<libc>many|musl)linux_\d+_\d+_(?P<arch>.*)")


def pypi_accepts(tag: str) -> bool:
    """Whether PyPI accepts `tag` as a wheel's platform tag (above)."""
    if tag in PYPI_STATIC:
        return True
    mac = PYPI_MACOS.fullmatch(tag)
    if mac and mac["arch"] in PYPI_MACOS_ARCHES:
        return mac["major"] == "10" or (mac["major"] in PYPI_MACOS_MAJORS and mac["minor"] == "0")
    linux = PYPI_LINUX.fullmatch(tag)
    if linux:
        return linux["arch"] in PYPI_LINUX_ARCHES or (linux["libc"] == "many" and linux["arch"] == "ppc64")
    return False


def wheel_problems(path: Path, release: Release, platform: dict, binary: bytes | None = None) -> list[str]:
    """What is wrong with the wheel at `path` for `platform`, against the one
    list of what a wheel of the release may hold: the program, executable,
    under `.data/scripts/`, and in `.dist-info/` the two licence files,
    `METADATA`, `WHEEL` and `RECORD`; nothing else, each once. `RECORD` names
    each entry with its hash and size, `WHEEL` the platform's tags, which
    PyPI accepts, and `METADATA` the project at its version. With `binary`,
    the program is those bytes."""
    stem = f"{release.project.replace('-', '_')}-{release.python_version}"
    info = f"{stem}.dist-info"
    script = f"{stem}.data/scripts/{PROGRAM}"
    allowed = {script: 0o755, f"{info}/METADATA": 0o644, f"{info}/WHEEL": 0o644, f"{info}/RECORD": 0o644}
    allowed |= {f"{info}/licenses/{name}": 0o644 for name in LICENCE_FILES}
    problems = [f"PyPI refuses the platform tag `{tag}`" for tag in platform["wheel"] if not pypi_accepts(tag)]
    if path.name != release.wheel_name(platform):
        problems.append(f"it is named `{path.name}`, and the release names it `{release.wheel_name(platform)}`")
    with zipfile.ZipFile(path) as zip_file:
        entries = zip_file.infolist()
        names = [entry.filename for entry in entries]
        data = {name: zip_file.read(name) for name in set(names)}
    problems += [f"it holds `{name}` twice" for name in sorted({n for n in names if names.count(n) > 1})]
    problems += [f"it holds `{name}`, which no wheel of the release may hold" for name in sorted(set(names) - set(allowed))]
    problems += [f"it lacks `{name}`" for name in sorted(set(allowed) - set(names))]
    for entry in entries:
        mode = (entry.external_attr >> 16) & 0o777
        if entry.filename in allowed and mode != allowed[entry.filename]:
            problems.append(f"`{entry.filename}` has mode {oct(mode)}, and the list gives it {oct(allowed[entry.filename])}")
    record = data.get(f"{info}/RECORD", b"").decode().splitlines()
    wanted = sorted([record_line(name, data[name]) for name in data if name != f"{info}/RECORD"] + [f"{info}/RECORD,,"])
    if sorted(line for line in record if line) != wanted:
        problems.append("its `RECORD` does not give every entry, once, with its hash and size")
    fields = [line.split(": ", 1) for line in data.get(f"{info}/WHEEL", b"").decode().splitlines() if ": " in line]
    tags = sorted(value for key, value in fields if key == "Tag")
    if ["Wheel-Version", "1.0"] not in fields or ["Root-Is-Purelib", "false"] not in fields:
        problems.append("its `WHEEL` is not version 1.0 with `Root-Is-Purelib: false`")
    if tags != sorted(f"py3-none-{tag}" for tag in platform["wheel"]):
        problems.append(f"its `WHEEL` gives the tags {tags}, and its name the platform's")
    metadata = data.get(f"{info}/METADATA", b"").decode().splitlines()
    if any(line.startswith("Requires-Dist:") for line in metadata):
        problems.append("its `METADATA` names a dependency, which an installer would fetch beside the program")
    if f"Name: {release.project}" not in metadata or f"Version: {release.python_version}" not in metadata:
        problems.append(f"its `METADATA` does not name `{release.project}` at `{release.python_version}`")
    if binary is not None and script in data and data[script] != binary:
        problems.append("its program is not the binary it was made from, byte for byte")
    return problems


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


def npm_package(release: Release, word: str, manifest: dict, program: tuple[str, bytes], out: Path) -> Path:
    """An npm package as npm reads one: a gzipped tar of `package/`, holding
    the manifest, the readme, the licence files and the one program; and its
    folder unpacked beside it, under `npm/<word>`."""
    files = [("package.json", (json.dumps(manifest, indent=2) + "\n").encode(), 0o644)]
    files += [("README.md", release.readme.encode(), 0o644)]
    files += [(name, data, 0o644) for name, data in licence_files(release)]
    files += [(program[0], program[1], 0o755)]
    folder = out / "npm" / word
    if folder.exists():
        shutil.rmtree(folder)
    for name, data, mode in files:
        write_bytes(folder / name, data, mode)
    return tar_gz(out / release.npm_file(word), "package", files)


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


def answer(file: Path) -> None:
    lines = file.read_text(encoding="utf-8").splitlines()
    said = json.loads(lines[0]) if len(lines) == 1 else None
    if not isinstance(said, dict) or said.get("ok") is not True or said.get("command") != "describe":
        sys.exit(f"package.py: `{file}` is not the one JSON line of `munus describe`: {lines!r}")
    print(f"{file}: one line, `ok` true, `command` `describe`")



# The oldest npm that stages a version (`npm stage publish`).
NPM_STAGES = (11, 15, 0)


def npm_can_stage(version: str) -> bool:
    """Whether npm at `version` (`X.Y.Z`) can stage a version."""
    found = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)", version.strip())
    return found is not None and tuple(int(part) for part in found.groups()) >= NPM_STAGES


def in_range(version: str, admitted: str) -> bool:
    """Whether `version` (`X.Y.Z`) is inside `admitted`, a range of the form
    `>=A.B.C <D` that `engines` states."""
    found = re.fullmatch(r">=(\d+)\.(\d+)\.(\d+) <(\d+)", admitted.strip())
    numbers = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)", version.strip())
    if not found or not numbers:
        return False
    low, below = tuple(int(part) for part in found.groups()[:3]), int(found.group(4))
    exact = tuple(int(part) for part in numbers.groups())
    return low <= exact and exact[0] < below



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



def image_problem(image: str, wanted: str, run=subprocess.run) -> str | None:
    """Why the image `image` (a tag), pulled for the runner the PyPI action
    runs on, is not `wanted` by its digest; None when it is. A check made
    seconds before the action pulls the same tag: it narrows the window in
    which the tag could move to those seconds, and does not close it."""
    pulled = run(["docker", "pull", "--quiet", "--platform", "linux/amd64", image], capture_output=True, text=True)
    if pulled.returncode != 0:
        return f"`docker pull {image}` failed: {pulled.stderr.strip()}"
    inspected = run(["docker", "image", "inspect", "--format", "{{json .RepoDigests}}", image], capture_output=True, text=True)
    repository = image.rsplit(":", 1)[0]
    try:
        digests = [d.split("@", 1)[1] for d in json.loads(inspected.stdout or "null") or [] if d.startswith(f"{repository}@")]
    except (ValueError, IndexError):
        digests = []
    if wanted not in digests:
        return f"`{image}` is {', '.join(digests) or 'of no digest that can be read'}, and the record holds {wanted}"
    return None


def check_wheels(release: Release, files: list[Path]) -> None:
    """Checks each wheel against the one list (`wheel_problems`), by the
    platform its name gives; exits non-zero on any problem."""
    by_name = {release.wheel_name(platform): platform for platform in release.platforms}
    failed = False
    for file in files:
        platform = by_name.get(file.name)
        problems = wheel_problems(file, release, platform) if platform else [f"no platform of `{RELEASE.name}` names it"]
        failed = failed or bool(problems)
        print(f"{file}: " + ("; ".join(problems) if problems else "holds the release's files and no other, at tags PyPI accepts"))
    if failed:
        sys.exit(1)


def npm_order(release: Release) -> list[str]:
    """The order npm receives the packages in: every platform's first, in
    `release.toml`'s order, and the package that chooses last, so that it
    never names a package npm does not hold yet."""
    return [release.npm_file(platform["npm"]) for platform in release.platforms] + [release.npm_file(PROGRAM)]


def self_check(release: Release) -> None:
    """The producer's own cases, which the stage `release` runs: the list of
    what a wheel may hold refuses each fault planted in a good wheel, PyPI's
    tag rule passes and refuses its cases, and npm receives the platforms
    before the package that chooses. Prints one line a case; exits non-zero
    when one fails."""
    platform = release.platforms[0]
    program = b"\x7fprogram"
    release.notices = b"THIRD-PARTY NOTICES\n\n- serde 1.0.0\n"
    results: list[tuple[str, bool]] = []
    stem = f"{release.project.replace('-', '_')}-{release.python_version}"
    info = f"{stem}.dist-info"
    script = f"{stem}.data/scripts/{PROGRAM}"
    tags = "".join(f"Tag: py3-none-{tag}\n" for tag in platform["wheel"])
    # A wheel laid out by hand as hatchling lays it out, for the cases: the
    # stage runs them with no hatchling installed.
    files = [(script, program, 0o755), (f"{info}/METADATA", f"Metadata-Version: 2.4\n{release.metadata()}".encode(), 0o644)]
    files += [(f"{info}/WHEEL", f"Wheel-Version: 1.0\nRoot-Is-Purelib: false\n{tags}".encode(), 0o644)]
    files += [(f"{info}/licenses/{name}", data, 0o644) for name, data in licence_files(release)]
    files.append((f"{info}/RECORD", "".join(f"{record_line(n, d)}\n" for n, d, _ in files).encode() + f"{info}/RECORD,,\n".encode(), 0o644))
    with tempfile.TemporaryDirectory() as folder:
        good = write_zip(Path(folder) / "good" / release.wheel_name(platform), files)

        def stand_in(differ: bool):
            """A builder that writes the laid-out wheel, its second build one
            byte off the first when `differ`."""
            builds = []

            def build(release, platform, binary, out):
                builds.append(out)
                changed = [(n, d + b"\n" if differ and len(builds) == 2 and n.endswith("/METADATA") else d, m) for n, d, m in files]
                return write_zip(out / release.wheel_name(platform), changed)

            return build

        twice = wheel(release, platform, program, Path(folder) / "twice", stand_in(differ=False))
        results.append(("a wheel whose two builds are the same bytes is written", twice.read_bytes() == good.read_bytes()))
        try:
            wheel(release, platform, program, Path(folder) / "apart", stand_in(differ=True))
            apart = False
        except SystemExit as stop:
            apart = "two builds of" in str(stop.code)
        results.append(("a wheel whose second build differs by one byte is refused", apart))

        def planted(name: str, change, words: str, binary: bytes | None = None) -> None:
            with warnings.catch_warnings():
                # zipfile warns of the planted duplicate, which is the point.
                warnings.simplefilter("ignore", UserWarning)
                path = write_zip(Path(folder) / name / good.name, change([*files]))
            found = wheel_problems(path, release, platform, binary)
            results.append((f"a wheel that {name.replace('-', ' ')} is refused", any(words in p for p in found)))

        results.append(("the release's wheel holds what the list gives", wheel_problems(good, release, platform, program) == []))
        planted("holds-one-more-file", lambda f: [*f[:-1], ("munus/__init__.py", b"", 0o644), f[-1]], "which no wheel of the release may hold")
        planted("holds-a-file-of-pathspec", lambda f: [*f[:-1], ("pathspec/__init__.py", b"", 0o644), f[-1]], "`pathspec/__init__.py`, which no wheel")
        planted("holds-a-file-of-hatchling", lambda f: [*f[:-1], ("hatchling/build.py", b"", 0o644), f[-1]], "`hatchling/build.py`, which no wheel")
        planted(
            "names-a-dependency",
            lambda f: [(n, d + b"Requires-Dist: pathspec\n", m) if n.endswith("/METADATA") else (n, d, m) for n, d, m in f],
            "names a dependency",
        )
        planted("lacks-the-program", lambda f: f[1:], f"lacks `{script}`")
        planted("holds-the-program-unexecutable", lambda f: [(f[0][0], f[0][1], 0o644), *f[1:]], "has mode 0o644")
        planted("holds-another-program-than-its-record", lambda f: [(f[0][0], b"other", 0o755), *f[1:]], "`RECORD`")
        planted("holds-the-program-twice", lambda f: [f[0], *f], "twice")
        planted("is-made-from-another-binary", lambda f: f, "not the binary", b"another")
        planted(
            "gives-other-tags-in-wheel",
            lambda f: [(n, d.replace(b"Tag: py3-none-", b"Tag: py3-none-x"), m) if n.endswith("/WHEEL") else (n, d, m) for n, d, m in f],
            "its `WHEEL` gives the tags",
        )
    try:
        with tempfile.TemporaryDirectory() as folder:
            wheel(release, {**platform, "wheel": ["linux_x86_64"]}, program, Path(folder))
        refused = False
    except SystemExit as stop:
        refused = "PyPI refuses the platform tag `linux_x86_64`" in str(stop.code)
    results.append(("the producer refuses to write a wheel that the list refuses", refused))
    for tag in ("macosx_10_12_x86_64", "macosx_11_0_arm64", "manylinux_2_17_aarch64", "manylinux2014_x86_64", "musllinux_1_1_x86_64"):
        results.append((f"PyPI's rule accepts `{tag}`", pypi_accepts(tag)))
    for tag in ("linux_x86_64", "macosx_11_5_arm64", "macosx_16_0_arm64", "musllinux_1_1_ppc64", "manylinux_2_17_riscv32"):
        results.append((f"PyPI's rule refuses `{tag}`", not pypi_accepts(tag)))
    results.append(("every platform of `release.toml` carries tags PyPI accepts", all(pypi_accepts(t) for p in release.platforms for t in p["wheel"])))
    build_lock, uv_lock = BUILD_LOCK.read_text(), UV_LOCK.read_text()
    results.append(("the build's lock and uv's lock each pin one version a package, with hashes", lock_problems(build_lock) == [] and lock_problems(uv_lock) == []))
    results.append(("a lock line with a range is refused", any("one package at one version" in p for p in lock_problems(build_lock.replace("hatchling==", "hatchling>=", 1)))))
    unhashed = "\n".join(line for line in build_lock.splitlines() if not line.strip().startswith("--hash=")) + "\n"
    results.append(("a lock line with no hash is refused", "`hatchling` has no hash" in lock_problems(unhashed)))
    uv_pin = read_toml(ROOT / "tools" / "xtask" / "Cargo.toml")["package"]["metadata"]["pins"]["uv"]
    results.append(("uv's lock holds uv at its pin, and nothing else", locked(uv_lock) == {"uv": uv_pin}))
    lock = set(locked(build_lock))
    allow = set(read_toml(POLICY)["licenses"]["allow"])
    stated = {"hatchling": "MIT", "packaging": "Apache-2.0 OR BSD-2-Clause", "pathspec": "MPL-2.0", "pluggy": "MIT", "tomlkit": "MIT", "trove-classifiers": "Apache-2.0"}
    results.append(("the build's tools, as they state their licences, are admitted", set(stated) == lock and build_licence_problems(stated, allow, release.exceptions, lock) == []))
    results.append(("a second MPL-2.0 package is refused", any("`tomlkit` is MPL-2.0" in p for p in build_licence_problems({**stated, "tomlkit": "MPL-2.0"}, allow, release.exceptions, lock))))
    results.append(("pathspec under another licence is refused", any("`pathspec` is GPL-3.0-only" in p for p in build_licence_problems({**stated, "pathspec": "GPL-3.0-only"}, allow, release.exceptions, lock))))
    wide = [{"package": "*", "licence": "MPL-2.0"}]
    results.append(("an exception for every package is refused", any("is not one package" in p for p in build_licence_problems(stated, allow, wide, lock))))
    results.append(("an exception for a package the build does not lock is refused", any("does not hold" in p for p in build_licence_problems(stated, allow, [{"package": "other", "licence": "MPL-2.0"}], lock))))
    results.append(("a tool installed and not locked is refused", any("not locked" in p for p in build_licence_problems({**stated, "extra": "MIT"}, allow, release.exceptions, lock))))
    results.append(("a tool whose licence cannot be read is refused", any("no licence" in p for p in build_licence_problems({**stated, "pluggy": None}, allow, release.exceptions, lock))))
    read = email.message_from_string("License-Expression: Apache-2.0 OR BSD-2-Clause\n\n")
    classified = email.message_from_string("Classifier: License :: OSI Approved :: Mozilla Public License 2.0 (MPL 2.0)\n\n")
    results.append(("a licence is read from an expression, a `License` id or a classifier", licences_of(read) == "Apache-2.0 OR BSD-2-Clause" and licences_of(email.message_from_string("License: MIT\n\n")) == "MIT" and licences_of(classified) == "MPL-2.0"))
    gpl = "(MIT OR Apache-2.0) AND GPL-3.0-only"
    results.append(("`(MIT OR Apache-2.0) AND GPL-3.0-only` is refused", any("which the policy does not admit" in p for p in build_licence_problems({**stated, "tomlkit": gpl}, allow, release.exceptions, lock))))
    results.append(("`MIT AND (Apache-2.0 OR GPL-3.0-only)` is admitted", build_licence_problems({**stated, "tomlkit": "MIT AND (Apache-2.0 OR GPL-3.0-only)"}, allow, release.exceptions, lock) == []))
    unread = ["MIT OR", "MIT XOR Apache-2.0", "(MIT", "MIT)", "MIT WITH", "MIT, Apache-2.0"]
    results.append(("an expression that cannot be read is refused", all(any("cannot be read as an SPDX expression" in p for p in build_licence_problems({**stated, "tomlkit": e}, allow, release.exceptions, lock)) for e in unread)))
    results.append(("an exception taken with another licence is not admitted: `MPL-2.0 WITH x`", any("which the policy does not admit" in p for p in build_licence_problems({**stated, "pathspec": "MPL-2.0 WITH Classpath-exception-2.0"}, allow, release.exceptions, lock))))
    second = [*release.exceptions, {"package": "tomlkit", "licence": "GPL-3.0-only"}]
    results.append(("a second exception is refused", any("admits one at most" in p for p in build_licence_problems({**stated, "tomlkit": "GPL-3.0-only"}, allow, second, lock))))
    def meets(platform: dict, binary: bytes) -> str:
        try:
            meets_tags(platform, binary)
        except SystemExit as stop:
            return str(stop.code)
        return ""

    results.append(("every platform of `release.toml` meets a stand-in binary of its target", all(meets(p, stand_in_binary(p["target"])) == "" for p in release.platforms)))
    by_target = {p["target"]: p for p in release.platforms}
    linux = by_target.get("x86_64-unknown-linux-musl", release.platforms[-1])
    lying = {**linux, "wheel": [tag.replace("x86_64", "aarch64") for tag in linux["wheel"]]}
    results.append(("an x86_64 binary's wheel tagged aarch64 is refused", "is for `aarch64`" in meets(lying, stand_in_binary(linux["target"]))))
    mac = by_target.get("aarch64-apple-darwin", release.platforms[0])
    results.append(("an arm64 macOS wheel tagged macosx_10_9 is refused", "promises 10.9" in meets({**mac, "wheel": ["macosx_10_9_arm64"]}, stand_in_binary(mac["target"]))))
    results.append(("a binary for another processor is refused", "is for `x86_64`" in meets(mac, stand_in_binary("x86_64-apple-darwin"))))
    results.append(("a Linux binary that loads a C library is refused", "loads a C library" in meets(linux, stand_in_binary(linux["target"], interpreter=True))))
    engines = json.loads((ROOT / "site" / "package.json").read_text())["engines"]["node"]
    results.append(("the release's Node is inside the range the portal admits", in_range(release.node, engines)))
    results.append(("npm 11.15.0 and later stage; 11.14.9 and a version that cannot be read do not", npm_can_stage("11.15.0") and npm_can_stage("12.0.0") and not npm_can_stage("11.14.9") and not npm_can_stage("eleven")))
    def docker(digest: str, pulls: bool = True):
        def answer(args, **_):
            if args[1] == "pull":
                return subprocess.CompletedProcess(args, 0 if pulls else 1, "", "" if pulls else "manifest unknown")
            return subprocess.CompletedProcess(args, 0, json.dumps([f"ghcr.io/x/action@{digest}"]), "")
        return answer

    image = "ghcr.io/x/action:abc"
    results.append(("the action's image at the recorded digest passes", image_problem(image, "sha256:aa", docker("sha256:aa")) is None))
    results.append(("the action's image at another digest is refused", "the record holds sha256:aa" in (image_problem(image, "sha256:aa", docker("sha256:bb")) or "")))
    results.append(("an image that cannot be pulled is refused", "failed" in (image_problem(image, "sha256:aa", docker("sha256:aa", pulls=False)) or "")))
    one = json.dumps({"bomFormat": "CycloneDX", "serialNumber": "urn:uuid:aaaa", "metadata": {"timestamp": "2026-11-20T12:00:00.1Z"}, "components": [{"name": "serde"}]})
    two = json.dumps({"bomFormat": "CycloneDX", "serialNumber": "urn:uuid:bbbb", "metadata": {"timestamp": "2026-11-20T13:00:00.9Z"}, "components": [{"name": "serde"}]})
    other = one.replace('"serde"', '"memchr"')
    results.append(("two bills of one content, written at two moments, are the same bytes", steady_bom(one, "1700000000") == steady_bom(two, "1700000000")))
    results.append(("a bill's time is the commit's and its serial comes from its content", json.loads(steady_bom(one, "1700000000"))["metadata"]["timestamp"] == "2023-11-14T22:13:20Z" and steady_bom(one, "1700000000") != steady_bom(other, "1700000000")))
    try:
        steady_bom(one, "")
        results.append(("a bill is not written without the commit's time", False))
    except SystemExit:
        results.append(("a bill is not written without the commit's time", True))
    order = npm_order(release)
    platforms = [release.npm_file(p["npm"]) for p in release.platforms]
    results.append(("npm receives every platform's package once, then the package that chooses, last", order[:-1] == platforms and order[-1] == release.npm_file(PROGRAM)))
    manifests = [release.platform_manifest(p) for p in release.platforms] + [release.chooser_manifest()]
    template = (ROOT / "packaging" / "notices" / "notices.hbs").read_text(encoding="utf-8")
    results.append(("the notices' template keeps the standard library's and musl's own notices", "The Rust standard library (MIT OR Apache-2.0)" in template and "musl (MIT)" in template and "Copyright © 2005-2020 Rich Felker" in template))
    results.append(("the notices' template prints each licence's text as it is, unescaped", "{{{text}}}" in template and re.search(r"(?<!\{)\{\{text\}\}(?!\})", template) is None))
    with tempfile.TemporaryDirectory() as folder:
        packed = npm_package(release, platform["npm"], release.platform_manifest(platform), (f"bin/{PROGRAM}", program), Path(folder))
        archived = archive(release, platform["target"], program, Path(folder))
        with tarfile.open(packed) as tar:
            in_npm = f"package/{NOTICES}" in tar.getnames()
        with tarfile.open(archived) as tar:
            in_archive = any(name.endswith(f"/{NOTICES}") for name in tar.getnames())
    results.append(("an npm package and an archive each hold the notices", in_npm and in_archive))

    class Installed:
        def __init__(self, text: str) -> None:
            self.metadata = email.message_from_string(text)

    stand_ins = [Installed(f"Name: {name}\nLicense-Expression: {licence}\n\n") for name, licence in [("hatchling", "MIT"), ("packaging", "Apache-2.0 OR BSD-2-Clause"), ("pathspec", "MPL-2.0"), ("pluggy", "MIT"), ("tomlkit", "MIT"), ("trove-classifiers", "Apache-2.0")]]
    try:
        with contextlib.redirect_stdout(io.StringIO()):
            build_licences(release, stand_ins, lambda e: e)
        clean = True
    except SystemExit:
        clean = False
    try:
        with contextlib.redirect_stdout(io.StringIO()):
            build_licences(release, [*stand_ins[:4], Installed("Name: tomlkit\nLicense-Expression: GPL-3.0-only\n\n"), stand_ins[5]], lambda e: e)
        refused_gpl = False
    except SystemExit as stop:
        refused_gpl = "GPL-3.0-only" in str(stop.code)
    results.append(("the licence check's own path passes the build's tools and refuses one under the GPL", clean and refused_gpl))
    results.append(("no npm package runs a script when it is installed", not any("scripts" in m for m in manifests)))
    bom = {"components": [{"type": "library", "name": "serde", "version": "1.0.0"}, {"type": "library", "name": "memchr", "version": "2.7.0"}]}
    linked = linked_crates("munus v1.0.0 (/w)\nserde v1.0.0\nmemchr v2.7.0\n")
    results.append(("cargo tree's lines are read as the crates linked", linked == {"munus 1.0.0", "serde 1.0.0", "memchr 2.7.0"}))
    results.append(("notices that name every linked crate of the bill of materials pass", notices_missing("- serde 1.0.0\n- memchr 2.7.0\n", bom, linked) == ([], [])))
    results.append(("notices that leave a linked crate of the bill out are refused", notices_missing("- serde 1.0.0\n", bom, linked)[0] == ["memchr 2.7.0"]))
    results.append(("a crate the bill lists and the program does not link needs no notice, and is said", notices_missing("- serde 1.0.0\n", bom, {"serde 1.0.0"}) == ([], ["memchr 2.7.0"])))
    about = read_toml(ROOT / "packaging" / "notices" / "about.toml")
    results.append(("cargo-about accepts exactly the licences the policy admits", sorted(about["accepted"]) == sorted(allow)))
    results.append(("every npm package lists the notices among its files", all(NOTICES in m["files"] for m in manifests)))
    unnoticed = Release()
    try:
        archive(unnoticed, platform["target"], program, Path(tempfile.gettempdir()) / "unnoticed")
        refused_pack = False
    except SystemExit as stop:
        refused_pack = "--notices" in str(stop.code)
    results.append(("nothing is packed without the notices", refused_pack))
    with tempfile.TemporaryDirectory() as folder:
        packed = tar_gz(Path(folder) / "a.tar.gz", "a", [("munus", b"munus", 0o755)]).read_bytes()
    tar = gzip.decompress(packed)
    level6 = zlib.compressobj(6, zlib.DEFLATED, -15)
    results.append(
        (
            "an archive's gzip is the one fixed header and level-6 deflate of its tar, whatever Python writes it",
            packed[:10] == bytes.fromhex("1f8b08000000000000ff") and packed[10:-8] == level6.compress(tar) + level6.flush(),
        )
    )
    for what, passed in results:
        print(("pass: " if passed else "FAIL: ") + what)
    if not all(passed for _, passed in results):
        sys.exit(1)


def pin(tool: str) -> None:
    pins = read_toml(ROOT / "tools" / "xtask" / "Cargo.toml")["package"]["metadata"]["pins"]
    if tool not in pins:
        sys.exit(f"package.py: `tools/xtask/Cargo.toml` pins no `{tool}`.")
    print(pins[tool])


def main() -> None:
    parser = argparse.ArgumentParser(prog="package.py", description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)
    matrix = commands.add_parser("matrix")
    matrix.add_argument("--musl", action="store_true", help="only the platforms whose wheel installs with musl")
    bundles = commands.add_parser("bundles")
    bundles.add_argument("--within", required=True, help="the folder that holds every artefact")
    for name in ("files", "manifests", "crates", "version"):
        commands.add_parser(name)
    commands.add_parser("answer").add_argument("file", type=Path)
    commands.add_parser("boms").add_argument("--out", required=True, type=Path)
    commands.add_parser("pin").add_argument("tool")
    platform = commands.add_parser("platform")
    platform.add_argument("--target", required=True)
    platform.add_argument("--binary", required=True, type=Path)
    platform.add_argument("--out", required=True, type=Path)
    platform.add_argument("--notices", required=True, type=Path)
    chooser = commands.add_parser("chooser")
    chooser.add_argument("--out", required=True, type=Path)
    chooser.add_argument("--notices", required=True, type=Path)
    cover = commands.add_parser("notices-cover")
    cover.add_argument("--notices", required=True, type=Path)
    cover.add_argument("--boms", required=True, type=Path)
    cover.add_argument("--tree", required=True, type=Path)
    commands.add_parser("check-wheel").add_argument("files", nargs="+", type=Path)
    commands.add_parser("npm-order").add_argument("--within", required=True)
    commands.add_parser("check")
    commands.add_parser("notices-name")
    commands.add_parser("image-digest")
    commands.add_parser("steady-bom").add_argument("files", nargs="+", type=Path)
    commands.add_parser("build-licences")
    commands.add_parser("runtime").add_argument("name", choices=["node", "python"])
    commands.add_parser("npm-can-stage").add_argument("version")
    bom_folder = commands.add_parser("bom-folder")
    bom_folder.add_argument("--platforms", required=True, type=Path)
    bom_folder.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()

    if args.command == "answer":
        return answer(args.file)
    if args.command == "pin":
        return pin(args.tool)
    release = Release()
    if getattr(args, "notices", None) is not None and args.command in ("platform", "chooser"):
        release.notices = args.notices.read_bytes()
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
    elif args.command == "check-wheel":
        check_wheels(release, args.files)
    elif args.command == "npm-order":
        print("\n".join(f"{args.within.rstrip('/')}/{name}" for name in npm_order(release)))
    elif args.command == "check":
        self_check(release)
    elif args.command == "notices-name":
        print(release.notices_file())
    elif args.command == "steady-bom":
        steady_boms(args.files)
    elif args.command == "image-digest":
        image, wanted = os.environ["IMAGE"], os.environ["IMAGE_DIGEST"]
        problem = image_problem(image, wanted)
        if problem:
            sys.exit(f"package.py: {problem}.")
        print(f"{image} is {wanted}, as the record holds")
    elif args.command == "notices-cover":
        notices_cover(args.notices, args.boms, args.tree)
    elif args.command == "build-licences":
        build_licences(release)
    elif args.command == "runtime":
        print(release.node if args.name == "node" else release.python)
    elif args.command == "npm-can-stage":
        if not npm_can_stage(args.version):
            sys.exit(f"package.py: npm {args.version} cannot stage a version; staging needs npm {'.'.join(map(str, NPM_STAGES))} or later.")
        print(f"npm {args.version} stages")
    elif args.command == "version":
        print(json.dumps({
            "version": release.version,
            "python": release.python_version,
            "tag": f"v{release.version}",
            "chooser": release.npm_name(PROGRAM),
            "project": release.project,
            "repository": release.repository,
        }))
    elif args.command == "boms":
        for written in boms(release, args.out):
            print(written)
    elif args.command == "files":
        files = [name for bundle in release.bundles() for name in [*bundle["subjects"], bundle["bom"]]]
        files.append(release.notices_file())
        print("\n".join(sorted(files)))
    elif args.command == "manifests":
        packages = [release.platform_manifest(platform) for platform in release.platforms]
        packages.append(release.chooser_manifest())
        print(json.dumps({"packages": packages, "metadata": release.metadata()}))
    elif args.command == "bundles":
        within = args.within.rstrip("/")
        include = [
            {
                "name": bundle["name"],
                "subjects": "\n".join(f"{within}/{subject}" for subject in bundle["subjects"]),
                "bom": f"{within}/{bundle['bom']}",
            }
            for bundle in release.bundles()
        ]
        print(json.dumps({"include": include}))
    elif args.command == "platform":
        found = release.platform(args.target)
        binary = args.binary.read_bytes()
        meets_tags(found, binary)
        print(archive(release, args.target, binary, args.out))
        print(wheel(release, found, binary, args.out))
        manifest = release.platform_manifest(found)
        print(npm_package(release, found["npm"], manifest, (f"bin/{PROGRAM}", binary), args.out))
    elif args.command == "bom-folder":
        manifest = release.chooser_manifest()
        for platform in release.platforms:
            local = args.platforms.resolve() / release.npm_file(platform["npm"])
            if not local.is_file():
                sys.exit(f"package.py: `{local}` is missing, and the bill of materials lists every platform's package.")
            manifest["optionalDependencies"][release.npm_name(platform["npm"])] = f"file:{local}"
        write_bytes(args.out / "package.json", (json.dumps(manifest, indent=2) + "\n").encode())
        print(args.out)
    else:
        launcher = (f"bin/{PROGRAM}.js", LAUNCHER.read_bytes())
        print(npm_package(release, PROGRAM, release.chooser_manifest(), launcher, args.out))


if __name__ == "__main__":
    main()

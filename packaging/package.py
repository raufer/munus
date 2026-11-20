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
- `platform --target T --binary B --out D` writes, from the binary B built
  for T, the archive, the wheel and T's npm package into D.
- `chooser --out D` writes the npm package that chooses a platform's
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
- `check` runs the producer's own cases, for the stage `release`.

Every artefact takes the version of the workspace, `version` of
`[workspace.package]` in the root `Cargo.toml`, in one of the forms of
`VERSION`, and its names from `release.toml`; nothing here states either. Standard
library only, and every file it writes is the same for the same input, byte
for byte, whatever machine or Node writes it: the npm packages are packed
here, not by `npm pack`.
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
import re
import shutil
import struct
import subprocess
import tarfile
import tempfile
import tomllib
import warnings
import zipfile
import zlib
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
        extra = {"os": [system], "cpu": [cpu], "files": [f"bin/{PROGRAM}", "NOTICE"], "preferUnplugged": True}
        return self.npm_manifest(platform["npm"], extra)

    def chooser_manifest(self) -> dict:
        """The package that depends on each platform's package, optionally,
        and runs the one that npm installed, as esbuild ships."""
        optional = {self.npm_name(platform["npm"]): self.version for platform in self.platforms}
        extra = {"bin": {PROGRAM: f"bin/{PROGRAM}.js"}, "files": [f"bin/{PROGRAM}.js", "NOTICE"], "optionalDependencies": optional}
        return self.npm_manifest(PROGRAM, extra)

    def metadata(self) -> str:
        """Every wheel's `METADATA`, in the core metadata's version 2.4."""
        return "\n".join(
            [
                "Metadata-Version: 2.4",
                f"Name: {self.project}",
                f"Version: {self.python_version}",
                f"Summary: {self.description}",
                f"License-Expression: {self.licence}",
                *[f"License-File: {licence}" for licence in LICENCE_FILES],
                f"Project-URL: Repository, {self.repository}",
                "Description-Content-Type: text/markdown",
                "",
                self.readme,
            ]
        )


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


def write_bytes(path: Path, data: bytes, mode: int = 0o644) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    path.chmod(mode)


def licence_files() -> list[tuple[str, bytes]]:
    return [(name, (ROOT / name).read_bytes()) for name in LICENCE_FILES]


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
    files += [(name, data, 0o644) for name, data in licence_files()]
    return tar_gz(path, path.name.removesuffix(".tar.gz"), files)


def record_line(name: str, data: bytes) -> str:
    digest = base64.urlsafe_b64encode(hashlib.sha256(data).digest()).rstrip(b"=").decode()
    return f"{name},sha256={digest},{len(data)}"


def wheel(release: Release, platform: dict, binary: bytes, out: Path) -> Path:
    """A wheel whose only content is the program, in the binary distribution
    format of Python's packaging specifications: the program under `.data/scripts/`,
    `METADATA`, `WHEEL`, the licence files and `RECORD`."""
    name = release.project.replace("-", "_")
    stem = f"{name}-{release.python_version}"
    info = f"{stem}.dist-info"
    wheel_file = "\n".join(
        ["Wheel-Version: 1.0", "Root-Is-Purelib: false", *[f"Tag: py3-none-{tag}" for tag in platform["wheel"]], ""]
    )
    files = [(f"{stem}.data/scripts/{PROGRAM}", binary, 0o755)]
    files += [(f"{info}/licenses/{licence}", data, 0o644) for licence, data in licence_files()]
    files += [(f"{info}/METADATA", release.metadata().encode(), 0o644), (f"{info}/WHEEL", wheel_file.encode(), 0o644)]
    record = [record_line(path, data) for path, data, _ in files] + [f"{info}/RECORD,,", ""]
    files.append((f"{info}/RECORD", "\n".join(record).encode(), 0o644))
    path = write_zip(out / release.wheel_name(platform), files)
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
# `warehouse/utils/wheel.py` in github.com/pypi/warehouse, read at commit
# 27a1542 on 2026-11-20. A tag of the static list; `macosx_10_<minor>_<arch>`,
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
    if f"Name: {release.project}" not in metadata or f"Version: {release.python_version}" not in metadata:
        problems.append(f"its `METADATA` does not name `{release.project}` at `{release.python_version}`")
    if binary is not None and script in data and data[script] != binary:
        problems.append("its program is not the binary it was made from, byte for byte")
    return problems


def npm_package(release: Release, word: str, manifest: dict, program: tuple[str, bytes], out: Path) -> Path:
    """An npm package as npm reads one: a gzipped tar of `package/`, holding
    the manifest, the readme, the licence files and the one program; and its
    folder unpacked beside it, under `npm/<word>`."""
    files = [("package.json", (json.dumps(manifest, indent=2) + "\n").encode(), 0o644)]
    files += [("README.md", release.readme.encode(), 0o644)]
    files += [(name, data, 0o644) for name, data in licence_files()]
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
    return written


def answer(file: Path) -> None:
    lines = file.read_text(encoding="utf-8").splitlines()
    said = json.loads(lines[0]) if len(lines) == 1 else None
    if not isinstance(said, dict) or said.get("ok") is not True or said.get("command") != "describe":
        sys.exit(f"package.py: `{file}` is not the one JSON line of `munus describe`: {lines!r}")
    print(f"{file}: one line, `ok` true, `command` `describe`")


def check_wheels(release: Release, files: list[Path]) -> None:
    """Checks each wheel against the one list (`wheel_problems`), by the
    platform its name gives; exits non-zero on any problem."""
    by_name = {release.wheel_name(platform): platform for platform in release.platforms}
    failed = False
    for file in files:
        platform = by_name.get(file.name)
        problems = wheel_problems(file, release, platform) if platform else [f"no platform of `{RELEASE.name}` names it"]
        failed = failed or bool(problems)
        print(f"{file}: " + ("; ".join(problems) if problems else "holds the release's six files and no other, at tags PyPI accepts"))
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
    results: list[tuple[str, bool]] = []
    with tempfile.TemporaryDirectory() as folder:
        good = wheel(release, platform, program, Path(folder) / "good")
        with zipfile.ZipFile(good) as zip_file:
            files = [(i.filename, zip_file.read(i.filename), (i.external_attr >> 16) & 0o777) for i in zip_file.infolist()]
        script = files[0][0]

        def planted(name: str, change, words: str, binary: bytes | None = None) -> None:
            with warnings.catch_warnings():
                # zipfile warns of the planted duplicate, which is the point.
                warnings.simplefilter("ignore", UserWarning)
                path = write_zip(Path(folder) / name / good.name, change([*files]))
            found = wheel_problems(path, release, platform, binary)
            results.append((f"a wheel that {name.replace('-', ' ')} is refused", any(words in p for p in found)))

        results.append(("the release's wheel holds what the list gives", wheel_problems(good, release, platform, program) == []))
        planted("holds-one-more-file", lambda f: [*f[:-1], ("munus/__init__.py", b"", 0o644), f[-1]], "which no wheel of the release may hold")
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
    order = npm_order(release)
    platforms = [release.npm_file(p["npm"]) for p in release.platforms]
    results.append(("npm receives every platform's package once, then the package that chooses, last", order[:-1] == platforms and order[-1] == release.npm_file(PROGRAM)))
    manifests = [release.platform_manifest(p) for p in release.platforms] + [release.chooser_manifest()]
    results.append(("no npm package runs a script when it is installed", not any("scripts" in m for m in manifests)))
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
    commands.add_parser("chooser").add_argument("--out", required=True, type=Path)
    commands.add_parser("check-wheel").add_argument("files", nargs="+", type=Path)
    commands.add_parser("npm-order").add_argument("--within", required=True)
    commands.add_parser("check")
    bom_folder = commands.add_parser("bom-folder")
    bom_folder.add_argument("--platforms", required=True, type=Path)
    bom_folder.add_argument("--out", required=True, type=Path)
    args = parser.parse_args()

    if args.command == "answer":
        return answer(args.file)
    if args.command == "pin":
        return pin(args.tool)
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
    elif args.command == "check-wheel":
        check_wheels(release, args.files)
    elif args.command == "npm-order":
        print("\n".join(f"{args.within.rstrip('/')}/{name}" for name in npm_order(release)))
    elif args.command == "check":
        self_check(release)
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

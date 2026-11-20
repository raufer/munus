# SPDX-License-Identifier: Apache-2.0
"""What a platform's binary is: its processor, the oldest macOS it states, whether it loads a C library, held to its wheel's tags."""

import struct
import sys


# The processor each Rust target names first, as a Mach-O's `cputype` and an
# ELF's `e_machine` give it.
MACH_O_CPUS = {0x01000007: "x86_64", 0x0100000C: "aarch64"}
ELF_MACHINES = {0x3E: "x86_64", 0xB7: "aarch64"}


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

# SPDX-License-Identifier: Apache-2.0
# /// script
# requires-python = ">=3.11"
# ///
"""The signed approval that a release needs, which only a person can make.

A release publishes only with an OpenSSH signature (`ssh-keygen -Y sign`,
the sshsig format), under the namespace `munus-release-approval`, over this
text, each line ending in a line feed, the repository in lower case:

    munus release approval v1
    repository <owner>/<name>
    commit <the full sha the run is on>
    version <X.Y.Z>
    sha256sums <the sha256 of the run's SHA256SUMS>
    expires <UTC, to the second, ending in Z>

by a key that `.github/allowed_signers` (ssh-keygen's ALLOWED SIGNERS format,
one GitHub login a line, its key in hardware, an `sk-` type, the line
restricted to the approval's namespace and to `munus-signers-change`) holds
at the commit the run is on, with the flag that says a person touched the key. The gate rebuilds the text from the run's
own facts and takes only the expiry from the run's inputs, so a signature
made over a dry run's checksums publishes only bytes equal to that dry run's.
A missing or empty signers file holds no signer, and every publish is
refused.

- `approval.py gate --sums FILE [--report]` checks the approval of this run:
  `APPROVAL` (the armoured signature, as base64 on one line) and `EXPIRES`
  from the environment, the repository and commit from `GITHUB_REPOSITORY`
  and `GITHUB_SHA`, the version from the root `Cargo.toml`. The expiry must
  be in the future and at most seven days ahead. With `--report` it prints
  the verdict and exits 0, for a run that publishes nothing.
- `approval.py sign (--run ID | --sums FILE --commit SHA) --key HANDLE
  [--provider PATH] [--repository OWNER/NAME] [--days N]` is the person's
  command: it shows what is about to be signed, asks, signs (one touch, when
  the key lives in a security key or the Secure Enclave), verifies its own
  signature against `main`'s signers file and a person's touch, and prints
  the commands that start the signed dry run and then the publishing run. It refuses to run without a person at a terminal: no
  terminal on its input, or the environment of a coding agent (`AGENTS`).
  The key's handle comes from `--key` or `MUNUS_SIGNING_KEY`, its provider
  from `--provider` or `SSH_SK_PROVIDER`; nothing is assumed of where it is.
- `approval.py signers --base FILE --new FILE --signature FILE` holds a change
  to `.github/allowed_signers`: the signature beside it,
  `.github/allowed_signers.sig`, by a key of the base's file under the
  namespace `munus-signers-change`, over `munus allowed signers v1` and the new
  file's SHA-256. A base whose file holds no key cannot sign: it prints a
  note, and the change is held by the rule for merging.
- `approval.py check` runs the cases, with keys made in a temporary folder.

The runner's own `ssh-keygen` does the cryptography; one that is missing
fails the run. Standard library only.
"""

import sys

if sys.version_info < (3, 11):
    sys.exit("approval.py needs Python 3.11 or later, which reads TOML.")

import argparse
import importlib.util
import base64
import datetime
import hashlib
import os
import re
import subprocess
import tempfile
import tomllib
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SIGNERS = ROOT / ".github" / "allowed_signers"
NAMESPACE = "munus-release-approval"
SIGNERS_NAMESPACE = "munus-signers-change"
WINDOW = datetime.timedelta(days=7)
EXPIRY = "%Y-%m-%dT%H:%M:%SZ"
# The keys a signer may hold: keys in hardware alone, whose signature says
# whether a person touched the key.
HARDWARE = ("sk-ssh-ed25519@openssh.com", "sk-ecdsa-sha2-nistp256@openssh.com")
# The one form of a line of the signers file: a GitHub login, both
# namespaces and no other option, a key in hardware.
LINE = re.compile(r'(?P<principal>\S+) namespaces="(?P<namespaces>[^"]*)" (?P<type>\S+) (?P<key>[A-Za-z0-9+/]+={0,2})')
LOGIN = re.compile(r"[A-Za-z0-9](?:[A-Za-z0-9-]{0,37}[A-Za-z0-9])?")
# What the gate reads from its environment, and nothing else.
READ = ("APPROVAL", "EXPIRES", "GITHUB_REPOSITORY", "GITHUB_SHA", "MUNUS_SIGNING_KEY", "SSH_SK_PROVIDER")

# The environment variables by which a coding agent's process is known: the
# person's command refuses to run under any of them, since a prompt that an
# agent raised is one a person might touch without reading.
AGENTS = (
    "CLAUDECODE",
    "CLAUDE_CODE_ENTRYPOINT",
    "CODEX_SANDBOX",
    "CODEX_SANDBOX_NETWORK_DISABLED",
    "GEMINI_CLI",
    "CURSOR_AGENT",
)


class Refused(Exception):
    """The approval does not hold; the message says why."""


def text(repository: str, commit: str, version: str, sums: str, expires: str) -> str:
    """The text a release approval signs."""
    lines = [
        "munus release approval v1",
        f"repository {repository.lower()}",
        f"commit {commit}",
        f"version {version}",
        f"sha256sums {sums}",
        f"expires {expires}",
    ]
    return "".join(f"{line}\n" for line in lines)


def signers_text(signers: bytes) -> str:
    """The text a change to the signers file signs."""
    return f"munus allowed signers v1\nsha256 {hashlib.sha256(signers).hexdigest()}\n"


def expiry(expires: str, now: datetime.datetime) -> None:
    """Refuses an expiry that is not in the future, or more than the window ahead."""
    try:
        moment = datetime.datetime.strptime(expires, EXPIRY).replace(tzinfo=datetime.UTC)
    except ValueError:
        raise Refused(f"the expiry `{expires}` is not UTC to the second, as `2026-01-31T12:00:00Z`") from None
    if moment <= now:
        raise Refused(f"the approval expired at {expires}")
    if moment > now + WINDOW:
        raise Refused(f"the approval expires at {expires}, more than seven days ahead")


def keygen(args: list[str], stdin: str | None = None) -> subprocess.CompletedProcess:
    try:
        return subprocess.run(["ssh-keygen", *args], input=stdin, capture_output=True, text=True)
    except FileNotFoundError:
        raise Refused("`ssh-keygen` is not on this machine, and it checks every approval") from None


def verify(message: str, signature: str, signers: bytes, namespace: str) -> str:
    """The principal whose key in `signers` signed `message` under
    `namespace`; refuses otherwise."""
    if not any(line.strip() and not line.startswith(b"#") for line in signers.splitlines()):
        raise Refused("the signers file holds no key, so no approval can be made")
    with tempfile.TemporaryDirectory() as folder:
        signed, held = Path(folder) / "signature", Path(folder) / "allowed_signers"
        signed.write_text(signature)
        held.write_bytes(signers)
        found = keygen(["-Y", "find-principals", "-s", str(signed), "-f", str(held)])
        principals = found.stdout.split() if found.returncode == 0 else []
        if not principals:
            raise Refused("the signature is by no key of the signers file")
        for principal in principals:
            checked = keygen(["-Y", "verify", "-f", str(held), "-I", principal, "-n", namespace, "-s", str(signed)], stdin=message)
            if checked.returncode == 0:
                return principal
        raise Refused(f"the signature by {', '.join(principals)} does not verify over this run's text under `{namespace}`")


def strings(blob: bytes, count: int) -> tuple[list[bytes], bytes]:
    """The first `count` strings of an SSH wire blob (each a 32-bit length,
    then its bytes), and what follows them."""
    found = []
    for _ in range(count):
        if len(blob) < 4:
            raise ValueError("short")
        size = int.from_bytes(blob[:4], "big")
        if len(blob) < 4 + size:
            raise ValueError("short")
        found.append(blob[4 : 4 + size])
        blob = blob[4 + size :]
    return found, blob


def signer_problems(signers: bytes) -> list[str]:
    """Why lines of the signers file are not admitted: each must be
    `<login> namespaces="munus-release-approval,munus-signers-change" <sk- key>`,
    a key in hardware, for one GitHub login, with no other option (no
    `cert-authority`), no pattern or list of principals, and nothing after the
    key: four fields."""
    problems = []
    for number, raw in enumerate(signers.decode("utf-8", "replace").splitlines(), 1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        found = LINE.fullmatch(line)
        if found is None and LINE.match(line) and line[LINE.match(line).end():].startswith(" "):
            problems.append(f'line {number} holds a field after the key, and a signer\'s line is four fields: `<login> namespaces="…" <type> <key>`')
            found = LINE.match(line)
        if found is None:
            problems.append(f'line {number} is not `<login> namespaces="{NAMESPACE},{SIGNERS_NAMESPACE}" <sk- key type> <key>`, the one form admitted')
            continue
        if not LOGIN.fullmatch(found["principal"]):
            problems.append(f"line {number} names `{found['principal']}`, which is not one GitHub login")
        if sorted(found["namespaces"].split(",")) != sorted([NAMESPACE, SIGNERS_NAMESPACE]):
            problems.append(f"line {number} is restricted to `{found['namespaces']}`, and a signer's line names both `{NAMESPACE}` and `{SIGNERS_NAMESPACE}`")
        if found["type"] not in HARDWARE:
            problems.append(f"line {number} holds a `{found['type']}` key, and only a key in hardware (`{'`, `'.join(HARDWARE)}`) is admitted")
            continue
        try:
            (named,), _ = strings(base64.b64decode(found["key"], validate=True), 1)
        except ValueError:
            named = b""
        if named.decode("ascii", "replace") != found["type"]:
            problems.append(f"line {number}'s key is not the `{found['type']}` key that the line names")
    return problems


def user_present(armoured: str) -> bool | None:
    """Whether an sshsig signature by a key in hardware says that a person
    touched the key (the flag 0x01 of the signature); None when it is no
    such signature or cannot be read."""
    body = "".join(line.strip() for line in armoured.splitlines() if line.strip() and not line.startswith("-----"))
    try:
        blob = base64.b64decode(body, validate=True)
        if blob[:6] != b"SSHSIG" or len(blob) < 10:
            return None
        (_, _, _, _, signature), _ = strings(blob[10:], 5)
        (kind,), rest = strings(signature, 1)
        if kind.decode("ascii", "replace") not in HARDWARE:
            return None
        _, rest = strings(rest, 1)
    except ValueError:
        return None
    return bool(rest[0] & 0x01) if len(rest) >= 5 else None


def upload_problems(sums: str, files: list[Path]) -> list[str]:
    """Why files about to be uploaded are not those the signed sums list,
    each by its name and SHA-256."""
    listed = {}
    for line in sums.splitlines():
        digest, _, name = line.partition("  ")
        listed[name.strip().lstrip("*")] = digest.strip()
    problems = []
    for file in files:
        held = listed.get(file.name)
        if held is None:
            problems.append(f"`{file.name}` is not in the signed sums")
        elif held != hashlib.sha256(file.read_bytes()).hexdigest():
            problems.append(f"`{file.name}` is not the file the signed sums name")
    return problems


def facts(sums: Path, environment) -> str:
    """The text this run's approval signs, rebuilt from the run's own facts:
    the repository and commit GitHub gives, the version of the root
    `Cargo.toml`, the digest of the run's `SHA256SUMS`, and the expiry."""
    with (ROOT / "Cargo.toml").open("rb") as file:
        version = tomllib.load(file)["workspace"]["package"]["version"]
    return text(environment["GITHUB_REPOSITORY"], environment["GITHUB_SHA"], version, hashlib.sha256(sums.read_bytes()).hexdigest(), environment.get("EXPIRES", ""))


def holds_a_key(signers: bytes) -> bool:
    return any(line.strip() and not line.startswith(b"#") for line in signers.splitlines())


def gate(sums: Path, report: bool, environment=os.environ, now=None, signers: bytes | None = None, uploads: tuple[Path, ...] = ()) -> str:
    """Checks the approval of this run; returns the principal who signed.
    The signers file is read first: with no key, nothing else matters; then
    each of its lines is held to the one form admitted, the expiry to its
    window, the signature to the text rebuilt from the run's facts and to a
    person's touch, and each file about to be uploaded to the signed sums."""
    now = now or datetime.datetime.now(datetime.UTC)
    if signers is None:
        signers = SIGNERS.read_bytes() if SIGNERS.exists() else b""
    if not holds_a_key(signers):
        raise Refused("the signers file `.github/allowed_signers` holds no key, so no approval can be made")
    problems = signer_problems(signers)
    if problems:
        raise Refused("the signers file admits no such line: " + "; ".join(problems))
    expiry(environment.get("EXPIRES", ""), now)
    try:
        signature = base64.b64decode(environment.get("APPROVAL", ""), validate=True).decode()
    except ValueError:
        raise Refused("`APPROVAL` is not the signature as base64 on one line") from None
    if not signature.strip():
        raise Refused("the run carries no approval")
    principal = verify(facts(sums, environment), signature, signers, NAMESPACE)
    if user_present(signature) is not True:
        raise Refused("the signature does not say that a person touched the key")
    problems = upload_problems(sums.read_text(encoding="utf-8"), list(uploads))
    if problems:
        raise Refused("what this job uploads is not what was signed: " + "; ".join(problems))
    return principal


def signers_change(base: bytes, new: bytes, signature: str) -> str:
    """Holds a change to the signers file: a note when the base holds no key,
    the signer's principal when a key of the base signed the new file."""
    problems = signer_problems(new)
    if problems:
        raise Refused("the new signers file admits no such line: " + "; ".join(problems))
    return signers_signed(base, new, signature)


def signers_signed(base: bytes, new: bytes, signature: str) -> str:
    """The signature over a change to the signers file, by a key of the
    base's file; a note when the base holds no key."""
    if not any(line.strip() and not line.startswith(b"#") for line in base.splitlines()):
        return "note: the base's signers file holds no key, so nothing can sign this change: the change that adds the first key is held by the rule for merging"
    if not signature.strip():
        raise Refused("the signers file changed with no signature beside it, `.github/allowed_signers.sig`")
    return verify(signers_text(new), signature, base, SIGNERS_NAMESPACE)


def is_person(stdin_is_terminal: bool, environment) -> str | None:
    """Why the person's command must not run here; None when it may."""
    if not stdin_is_terminal:
        return "no terminal is on its input"
    agents = [name for name in AGENTS if environment.get(name)]
    if agents:
        return f"it runs under a coding agent (`{'`, `'.join(agents)}`)"
    return None


def run(args: list[str]) -> str:
    return subprocess.run(args, check=True, capture_output=True, text=True).stdout


def sign(options) -> None:
    why = is_person(sys.stdin.isatty(), os.environ)
    if why:
        sys.exit(f"approval.py: refused: {why}. A release is approved by a person at a terminal, reading what they sign.")
    key = options.key or os.environ.get("MUNUS_SIGNING_KEY")
    if not key:
        sys.exit("approval.py: name the key with `--key` or `MUNUS_SIGNING_KEY`.")
    environment = dict(os.environ)
    if options.provider:
        environment["SSH_SK_PROVIDER"] = options.provider
    repository = (options.repository or run(["gh", "repo", "view", "--json", "nameWithOwner", "--jq", ".nameWithOwner"]).strip()).lower()
    with tempfile.TemporaryDirectory() as folder:
        if options.run:
            run(["gh", "run", "download", options.run, "--repo", repository, "--name", "digests", "--dir", folder])
            sums = Path(folder) / "SHA256SUMS"
            commit = run(["gh", "run", "view", options.run, "--repo", repository, "--json", "headSha", "--jq", ".headSha"]).strip()
        else:
            sums, commit = Path(options.sums), options.commit
        if not commit:
            sys.exit("approval.py: with `--sums`, name the commit with `--commit`.")
        version = tomllib.loads(run(["git", "show", f"{commit}:Cargo.toml"]))["workspace"]["package"]["version"]
        expires = (datetime.datetime.now(datetime.UTC) + datetime.timedelta(days=options.days)).strftime(EXPIRY)
        message = text(repository, commit, version, hashlib.sha256(sums.read_bytes()).hexdigest(), expires)
        print(f"You are approving the release of {repository} at version {version}, from commit {commit}.")
        print(f"It publishes exactly these files, and expires at {expires}:\n")
        print(sums.read_text())
        print("The text to sign:\n" + message)
        if input("Sign this approval? Type yes: ").strip() != "yes":
            sys.exit("approval.py: not signed.")
        signed = subprocess.run(["ssh-keygen", "-Y", "sign", "-f", key, "-n", NAMESPACE], input=message, capture_output=True, text=True, env=environment)
        if signed.returncode != 0:
            sys.exit(f"approval.py: ssh-keygen did not sign: {signed.stderr.strip()}")
        signers = subprocess.run(["git", "show", "origin/main:.github/allowed_signers"], capture_output=True).stdout
        try:
            principal = verify(message, signed.stdout, signers, NAMESPACE)
        except Refused as refused:
            sys.exit(f"approval.py: the signature does not verify against `main`'s signers file: {refused}.")
        if user_present(signed.stdout) is not True:
            sys.exit("approval.py: the signature does not say that a person touched the key, and the gate refuses it.")
    encoded = base64.b64encode(signed.stdout.encode()).decode()
    start = f"gh workflow run release.yml --repo {repository} --ref main -f expires={expires} -f approval={encoded}"
    print(f"\nSigned by {principal}, and it verifies against `main`'s signers file. First, a dry run on the same commit, whose job `approval` must say that the run would publish:\n")
    print(f"{start} -f publish=false")
    print("\nThen, with `main` unmoved, the publishing run:\n")
    print(f"{start} -f publish=true")


def own(name: str):
    """Loads `name`, a module beside this script or a folder of modules, from
    this script's own folder alone, by a path made from this file's: never
    from the working directory, the environment or a site's packages, which
    `python3 -I` leaves out and which this path does not search. It writes
    no cache beside the module, so that a run leaves the tree as it was."""
    sys.dont_write_bytecode = True
    folder = Path(__file__).resolve().parent
    package = (folder / name).is_dir()
    path = folder / name / "__init__.py" if package else folder / f"{name}.py"
    spec = importlib.util.spec_from_file_location(
        name, path, submodule_search_locations=[str(folder / name)] if package else None
    )
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    spec.loader.exec_module(module)
    return module


def main() -> None:
    parser = argparse.ArgumentParser(prog="approval.py", description=__doc__.splitlines()[0])
    commands = parser.add_subparsers(dest="command", required=True)
    gated = commands.add_parser("gate")
    gated.add_argument("--sums", required=True, type=Path)
    gated.add_argument("--report", action="store_true")
    gated.add_argument("--upload", nargs="*", type=Path, default=[])
    signing = commands.add_parser("sign")
    signing.add_argument("--run")
    signing.add_argument("--sums")
    signing.add_argument("--commit")
    signing.add_argument("--key")
    signing.add_argument("--provider")
    signing.add_argument("--repository")
    signing.add_argument("--days", type=int, default=3)
    held = commands.add_parser("signers")
    held.add_argument("--base", required=True, type=Path)
    held.add_argument("--new", required=True, type=Path)
    held.add_argument("--signature", required=True, type=Path)
    commands.add_parser("check")
    options = parser.parse_args()
    if options.command == "check":
        sys.modules.setdefault("approval", sys.modules[__name__])
        return own("approval_cases").check()
    if options.command == "sign":
        if not 1 <= options.days <= 7:
            sys.exit("approval.py: an approval lasts one to seven days.")
        return sign(options)
    if options.command == "signers":
        read = lambda path: path.read_bytes() if path.exists() else b""  # noqa: E731
        try:
            print(signers_change(read(options.base), read(options.new), read(options.signature).decode()))
        except Refused as refusal:
            sys.exit(f"approval.py: the change to the signers file is refused: {refusal}.")
        return None
    try:
        principal = gate(options.sums, options.report, uploads=tuple(options.upload))
        said = "would publish: it is approved" if options.report else "is approved"
        print(f"approval.py: this run {said} by {principal}, under `{NAMESPACE}`.")
    except Refused as refusal:
        print(f"approval.py: refused: {refusal}.")
        if not options.report:
            sys.exit(1)
    return None


if __name__ == "__main__":
    main()

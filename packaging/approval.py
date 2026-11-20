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
LINE = re.compile(r'(?P<principal>\S+) namespaces="(?P<namespaces>[^"]*)" (?P<type>\S+) (?P<key>[A-Za-z0-9+/]+={0,2})(?: .*)?')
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
    `cert-authority`) and no pattern or list of principals."""
    problems = []
    for number, raw in enumerate(signers.decode("utf-8", "replace").splitlines(), 1):
        line = raw.strip()
        if not line or line.startswith("#"):
            continue
        found = LINE.fullmatch(line)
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


def sk_line(principal: str, namespaces: str, kind: str = "sk-ssh-ed25519@openssh.com") -> bytes:
    """A line of the signers file for a stand-in key in hardware, as a case's
    fixture: its key blob names its type, then stand-in bytes."""
    blob = b"".join(len(part).to_bytes(4, "big") + part for part in (kind.encode(), b"\x01" * 32, b"ssh:"))
    return f'{principal} namespaces="{namespaces}" {kind} {base64.b64encode(blob).decode()}\n'.encode()


def sk_signature(flags: int, kind: str = "sk-ssh-ed25519@openssh.com") -> str:
    """A stand-in sshsig signature by a key in hardware, as a case's fixture:
    its signature carries `flags` and a counter after the signature's bytes."""
    def string(part: bytes) -> bytes:
        return len(part).to_bytes(4, "big") + part

    signature = string(kind.encode()) + string(b"\x02" * 64) + (bytes([flags]) + (7).to_bytes(4, "big") if kind.startswith("sk-") else b"")
    blob = b"SSHSIG" + (1).to_bytes(4, "big") + string(b"key") + string(NAMESPACE.encode()) + string(b"") + string(b"sha512") + string(signature)
    return "-----BEGIN SSH SIGNATURE-----\n" + base64.b64encode(blob).decode() + "\n-----END SSH SIGNATURE-----\n"


def check() -> None:
    """The cases, with software ed25519 keys made in a temporary folder."""
    results = []
    now = datetime.datetime(2030, 1, 1, 12, 0, 0, tzinfo=datetime.UTC)
    soon = (now + datetime.timedelta(days=1)).strftime(EXPIRY)
    fixed = ("example/munus", "a" * 40, "1.2.3", "b" * 64, soon)

    def refused(call, words: str) -> bool:
        try:
            call()
        except Refused as refusal:
            return words in str(refusal)
        return False

    with tempfile.TemporaryDirectory() as folder:
        root = Path(folder)

        def key(name: str) -> Path:
            path = root / name
            subprocess.run(["ssh-keygen", "-q", "-t", "ed25519", "-N", "", "-C", name, "-f", str(path)], check=True)
            return path

        def sign_with(path: Path, message: str, namespace: str = NAMESPACE) -> str:
            return subprocess.run(["ssh-keygen", "-Y", "sign", "-f", str(path), "-n", namespace], input=message, capture_output=True, text=True, check=True).stdout

        def line(principal: str, path: Path, namespaces: str = NAMESPACE) -> bytes:
            return f'{principal} namespaces="{namespaces}" {(path.with_suffix(".pub")).read_text().strip()}\n'.encode()

        owner, stranger = key("owner"), key("stranger")
        signers = line("owner", owner)
        good = sign_with(owner, text(*fixed))
        results.append(("a good signature passes, and names its signer", verify(text(*fixed), good, signers, NAMESPACE) == "owner"))
        for what, index, other in [("digest", 3, "c" * 64), ("version", 2, "1.2.4"), ("commit", 1, "d" * 40), ("repository", 0, "example/other")]:
            changed = list(fixed)
            changed[index] = other
            results.append((f"a signature over another {what} is refused", refused(lambda changed=changed: verify(text(*changed), good, signers, NAMESPACE), "does not verify")))
        results.append(("the repository is read in lower case", verify(text("Example/MUNUS", *fixed[1:]), good, signers, NAMESPACE) == "owner"))
        results.append(("an expired approval is refused", refused(lambda: expiry((now - datetime.timedelta(seconds=1)).strftime(EXPIRY), now), "expired")))
        results.append(("an approval more than seven days ahead is refused", refused(lambda: expiry((now + WINDOW + datetime.timedelta(seconds=1)).strftime(EXPIRY), now), "more than seven days")))
        results.append(("an approval seven days ahead, to the second, passes", expiry((now + WINDOW).strftime(EXPIRY), now) is None))
        results.append(("an expiry not in UTC to the second is refused", refused(lambda: expiry("2030-01-02 12:00", now), "not UTC")))
        results.append(("a key not in the signers file is refused", refused(lambda: verify(text(*fixed), sign_with(stranger, text(*fixed)), signers, NAMESPACE), "by no key")))
        elsewhere = line("owner", owner, "git")
        results.append(("a key in the file under another namespace is refused", refused(lambda: verify(text(*fixed), good, elsewhere, NAMESPACE), "does not verify")))
        results.append(("a signature made under another namespace is refused", refused(lambda: verify(text(*fixed), sign_with(owner, text(*fixed), "file"), signers, NAMESPACE), "does not verify")))
        results.append(("an empty signers file holds no signer", refused(lambda: verify(text(*fixed), good, b"", NAMESPACE), "holds no key")))
        results.append(("a signers file of comments holds no signer", refused(lambda: verify(text(*fixed), good, b"# no key yet\n", NAMESPACE), "holds no key")))

        both = line("owner", owner, f"{NAMESPACE},{SIGNERS_NAMESPACE}")
        added = both + line("stranger", stranger)
        results.append(("a signers change with no signature is refused", refused(lambda: signers_signed(both, added, ""), "no signature")))
        results.append(("a signers change signed by a key not in the base is refused", refused(lambda: signers_signed(both, added, sign_with(stranger, signers_text(added), SIGNERS_NAMESPACE)), "by no key")))
        results.append(("a signers change signed over another file is refused", refused(lambda: signers_signed(both, added, sign_with(owner, signers_text(both), SIGNERS_NAMESPACE)), "does not verify")))
        results.append(("a signers change signed by a key of the base passes", signers_signed(both, added, sign_with(owner, signers_text(added), SIGNERS_NAMESPACE)) == "owner"))
        results.append(("a signers change from a base with no key is a note", signers_signed(b"", added, "").startswith("note:")))
        results.append(("an approval cannot sign a signers change", refused(lambda: signers_signed(both, added, sign_with(owner, signers_text(added))), "does not verify")))

        sums = root / "SHA256SUMS"
        sums.write_text(f"{'e' * 64}  munus-1.2.3.tar.gz\n")
        digest = hashlib.sha256(sums.read_bytes()).hexdigest()
        environment = {"GITHUB_REPOSITORY": "Example/Munus", "GITHUB_SHA": "f" * 40, "EXPIRES": soon}
        with (ROOT / "Cargo.toml").open("rb") as file:
            version = tomllib.load(file)["workspace"]["package"]["version"]
        made = sign_with(owner, text("example/munus", "f" * 40, version, digest, soon))
        signed = {**environment, "APPROVAL": base64.b64encode(made.encode()).decode()}
        results.append(("the run's own facts, rebuilt, verify under a key of the file", verify(facts(sums, signed), made, signers, NAMESPACE) == "owner"))
        results.append(("another run's checksums do not verify", refused(lambda: verify(facts(Path(__file__), signed), made, signers, NAMESPACE), "does not verify")))
        results.append(("the version is the tree's, never the environment's", facts(sums, {**signed, "VERSION": "9.9.9"}) == facts(sums, signed)))
        results.append(("the gate refuses a key that the tree's signers file does not hold", refused(lambda: gate(sums, False, signed, now), "holds no key") or refused(lambda: gate(sums, False, signed, now), "by no key")))
        results.append(("the gate refuses a software key, however good its signature", refused(lambda: gate(sums, False, signed, now, both), "only a key in hardware")))
        results.append(("the gate reads the signers file first: with no key, it says so", refused(lambda: gate(sums, False, environment, now, b"# none\n"), "holds no key")))
        hardware = sk_line("owner", f"{NAMESPACE},{SIGNERS_NAMESPACE}")
        results.append(("the gate refuses a run with no approval", refused(lambda: gate(sums, False, environment, now, hardware), "no approval")))
        results.append(("the gate refuses an approval that is not base64", refused(lambda: gate(sums, False, {**environment, "APPROVAL": "not base64!"}, now, hardware), "not the signature")))
        artefact = root / "munus-1.2.3.tar.gz"
        artefact.write_bytes(b"archive")
        listed = f"{hashlib.sha256(b'archive').hexdigest()}  munus-1.2.3.tar.gz\n"
        results.append(("an upload the signed sums name, at its digest, passes", upload_problems(listed, [artefact]) == []))
        results.append(("an upload with other bytes than the signed sums name is refused", upload_problems(listed.replace(hashlib.sha256(b"archive").hexdigest(), "0" * 64), [artefact]) != []))
        results.append(("an upload the signed sums do not name is refused", upload_problems("", [artefact]) != []))
        # The gate's own path after the cryptography, which only a security
        # key can sign for: `verify` is stood in for here, inside the cases
        # alone; the touch and the uploads are checked as the gate runs.
        sums.write_text(listed)
        touched = {**environment, "APPROVAL": base64.b64encode(sk_signature(0x01).encode()).decode()}
        untouched = {**environment, "APPROVAL": base64.b64encode(sk_signature(0x00).encode()).decode()}
        real = globals()["verify"]
        globals()["verify"] = lambda message, signature, held, namespace: "owner"
        try:
            results.append(("past the cryptography, the gate passes a touched signature over what its job uploads", gate(sums, False, touched, now, hardware, (artefact,)) == "owner"))
            results.append(("past the cryptography, the gate refuses a signature that no person touched", refused(lambda: gate(sums, False, untouched, now, hardware, (artefact,)), "touched")))
            results.append(("past the cryptography, the gate refuses an upload the signed sums do not name", refused(lambda: gate(sums, False, touched, now, hardware, (root / "other.tgz",)), "not what was signed")))
        finally:
            globals()["verify"] = real

    good_line = sk_line("owner", f"{NAMESPACE},{SIGNERS_NAMESPACE}")
    results.append(("a line for one login, both namespaces, a key in hardware, is admitted", signer_problems(good_line) == [] and signer_problems(sk_line("owner", f"{SIGNERS_NAMESPACE},{NAMESPACE}", "sk-ecdsa-sha2-nistp256@openssh.com")) == []))
    for what, line, words in [
        ("a software ed25519 key", good_line.replace(b"sk-ssh-ed25519@openssh.com AAAA", b"ssh-ed25519 AAAA", 1), "only a key in hardware"),
        ("a line with no namespaces", good_line.replace(f' namespaces="{NAMESPACE},{SIGNERS_NAMESPACE}"'.encode(), b""), "the one form admitted"),
        ("a line with one namespace", sk_line("owner", NAMESPACE), "names both"),
        ("a wildcard principal", sk_line("*", f"{NAMESPACE},{SIGNERS_NAMESPACE}"), "not one GitHub login"),
        ("a list of principals", sk_line("owner,other", f"{NAMESPACE},{SIGNERS_NAMESPACE}"), "not one GitHub login"),
        ("a `cert-authority` line", good_line.replace(b" namespaces=", b" cert-authority,namespaces=", 1), "the one form admitted"),
        ("a key that is not the type its line names", good_line.replace(b"sk-ssh-ed25519@openssh.com AAAA", b"sk-ecdsa-sha2-nistp256@openssh.com AAAA", 1), "not the"),
    ]:
        results.append((f"{what} is refused", any(words in problem for problem in signer_problems(line))))
    results.append(("a signers change that adds a software key is refused, even from a base with no key", refused(lambda: signers_change(b"", b"agent ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIA agent\n", ""), "admits no such line")))
    results.append(("a signature by a key in hardware that a person touched says so", user_present(sk_signature(0x01)) is True))
    results.append(("one that no person touched says not", user_present(sk_signature(0x00)) is False))
    results.append(("a signature by a software key, or one that cannot be read, says nothing", user_present(sk_signature(0x01, "ssh-ed25519")) is None and user_present("garbage") is None))
    results.append(("the gate reads its signers from `.github/allowed_signers` and nowhere else", SIGNERS.relative_to(ROOT).as_posix() == ".github/allowed_signers"))
    tree = SIGNERS.read_bytes() if SIGNERS.exists() else b""
    results.append(("the tree's signers file holds one key, in hardware, in the one form admitted", holds_a_key(tree) and signer_problems(tree) == [] and sum(1 for line in tree.splitlines() if line.strip() and not line.startswith(b"#")) == 1))
    then = datetime.datetime(2030, 1, 1, 12, 0, 0, tzinfo=datetime.UTC)
    results.append(("an approval lasts seven days at most, to the second", expiry((then + datetime.timedelta(days=7)).strftime(EXPIRY), then) is None and refused(lambda: expiry((then + datetime.timedelta(days=7, seconds=1)).strftime(EXPIRY), then), "more than seven days")))
    source = Path(__file__).read_text(encoding="utf-8")
    named = set(re.findall(r'environ(?:ment)?(?:\.get\(|\[)"([A-Z_]+)"', source))
    results.append(("the gate reads no variable of its environment but those it names", named <= set(READ) and {"APPROVAL", "EXPIRES"} <= named))
    results.append(("the person's command refuses with no terminal on its input", is_person(False, {}) == "no terminal is on its input"))
    results.append(("the person's command runs at a terminal with no agent", is_person(True, {"TERM": "xterm"}) is None))
    for name in AGENTS:
        results.append((f"the person's command refuses under `{name}`", "coding agent" in (is_person(True, {name: "1"}) or "")))
    for what, passed in results:
        print(("pass: " if passed else "FAIL: ") + what)
    if not all(passed for _, passed in results):
        sys.exit(1)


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
        return check()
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

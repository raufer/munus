# SPDX-License-Identifier: Apache-2.0
"""The cases of `approval.py`, which `approval.py check` runs: keys made in a
temporary folder, and stand-in signatures by a key in hardware. They reach
`approval.py` as the module `approval`, which it registers before it loads
this file from its own folder."""

import base64
import datetime
import hashlib
import re
import subprocess
import sys
import tempfile
import tomllib
from pathlib import Path

from approval import AGENTS, EXPIRY, NAMESPACE, READ, ROOT, Refused, SIGNERS, SIGNERS_NAMESPACE, WINDOW, expiry, facts, gate, holds_a_key, is_person, signer_problems, signers_change, signers_signed, signers_text, text, upload_problems, user_present, verify

approval = sys.modules["approval"]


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
        results.append(("another run's checksums do not verify", refused(lambda: verify(facts(Path(approval.__file__), signed), made, signers, NAMESPACE), "does not verify")))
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
        real = approval.verify
        approval.verify = lambda message, signature, held, namespace: "owner"
        try:
            results.append(("past the cryptography, the gate passes a touched signature over what its job uploads", gate(sums, False, touched, now, hardware, (artefact,)) == "owner"))
            results.append(("past the cryptography, the gate refuses a signature that no person touched", refused(lambda: gate(sums, False, untouched, now, hardware, (artefact,)), "touched")))
            results.append(("past the cryptography, the gate refuses an upload the signed sums do not name", refused(lambda: gate(sums, False, touched, now, hardware, (root / "other.tgz",)), "not what was signed")))
        finally:
            approval.verify = real

    good_line = sk_line("owner", f"{NAMESPACE},{SIGNERS_NAMESPACE}")
    results.append(("a line for one login, both namespaces, a key in hardware, is admitted", signer_problems(good_line) == [] and signer_problems(sk_line("owner", f"{SIGNERS_NAMESPACE},{NAMESPACE}", "sk-ecdsa-sha2-nistp256@openssh.com")) == []))
    for what, line, words in [
        ("a software ed25519 key", good_line.replace(b"sk-ssh-ed25519@openssh.com AAAA", b"ssh-ed25519 AAAA", 1), "only a key in hardware"),
        ("a line with no namespaces", good_line.replace(f' namespaces="{NAMESPACE},{SIGNERS_NAMESPACE}"'.encode(), b""), "the one form admitted"),
        ("a line with one namespace", sk_line("owner", NAMESPACE), "names both"),
        ("a wildcard principal", sk_line("*", f"{NAMESPACE},{SIGNERS_NAMESPACE}"), "not one GitHub login"),
        ("a list of principals", sk_line("owner,other", f"{NAMESPACE},{SIGNERS_NAMESPACE}"), "not one GitHub login"),
        ("a `cert-authority` line", good_line.replace(b" namespaces=", b" cert-authority,namespaces=", 1), "the one form admitted"),
        ("a line with a comment after the key", good_line.replace(b"\n", b" owner@laptop\n", 1), "holds a field after the key, and a signer's line is four fields"),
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
    source = Path(approval.__file__).read_text(encoding="utf-8")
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

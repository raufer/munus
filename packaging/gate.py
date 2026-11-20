# SPDX-License-Identifier: Apache-2.0
# /// script
# requires-python = ">=3.11"
# ///
"""Reads the environment `release` as GitHub holds it, and refuses unless it
is a gate: required reviewers, deployments from the branch `main` alone, and
no bypass for administrators. A gate that cannot be read is refused too.

- `gate.py` asks GitHub, through `gh api`, for the environment of the
  repository `$GITHUB_REPOSITORY` and its branch policies; it needs the
  job's `actions: read`.
- `gate.py --from ENVIRONMENT POLICIES` reads the two answers from files
  instead, as the stage `release` of `cargo xtask verify` does to hold it.
- `--report` prints the verdict and exits 0, for a dry run.

Without `--report`, it exits 1 with one line for each refusal. Standard
library only.
"""

import json
import os
import subprocess
import sys
from pathlib import Path

ENVIRONMENT = "release"
BRANCH = "main"


def refusals(environment: dict | None, policies: dict | None) -> list[str]:
    """Each way the environment's answer, and its branch policies', fall
    short of a gate; `None` is an answer that could not be read."""
    if environment is None:
        return [f"the environment `{ENVIRONMENT}` cannot be read, or does not exist"]
    found = []
    rules = environment.get("protection_rules") or []
    reviewers = [rule for rule in rules if rule.get("type") == "required_reviewers" and rule.get("reviewers")]
    if not reviewers:
        found.append("it names no required reviewer")
    branches = environment.get("deployment_branch_policy")
    if not isinstance(branches, dict) or branches.get("custom_branch_policies") is not True or branches.get("protected_branches") is not False:
        found.append(f"its deployments are not limited to chosen branches (it must allow `{BRANCH}` alone)")
    elif policies is None:
        found.append("its branch policies cannot be read")
    else:
        named = sorted((policy.get("type"), policy.get("name")) for policy in policies.get("branch_policies") or [])
        if named != [("branch", BRANCH)]:
            found.append(f"its branch policies are {named}, and `{BRANCH}` alone is allowed")
    if environment.get("can_admins_bypass") is not False:
        found.append("administrators may bypass it, or it does not say they may not")
    return found


def ask(path: str) -> dict | None:
    answer = subprocess.run(["gh", "api", path], capture_output=True, text=True)
    if answer.returncode != 0:
        print(f"gate.py: `gh api {path}` failed: {answer.stderr.strip()}", file=sys.stderr)
        return None
    return json.loads(answer.stdout)


def read(path: str) -> dict | None:
    text = Path(path).read_text(encoding="utf-8").strip()
    return json.loads(text) if text else None


def main() -> None:
    args = sys.argv[1:]
    report = "--report" in args
    args = [arg for arg in args if arg != "--report"]
    if args[:1] == ["--from"] and len(args) == 3:
        environment, policies = read(args[1]), read(args[2])
    elif not args:
        base = f"repos/{os.environ['GITHUB_REPOSITORY']}/environments/{ENVIRONMENT}"
        environment = ask(base)
        policies = ask(f"{base}/deployment-branch-policies") if environment else None
    else:
        sys.exit("Usage: gate.py [--report] [--from ENVIRONMENT POLICIES]")
    found = refusals(environment, policies)
    for refusal in found:
        print(f"gate.py: the environment `{ENVIRONMENT}` is no gate: {refusal}.")
    if not found:
        print(f"gate.py: the environment `{ENVIRONMENT}` has required reviewers, allows `{BRANCH}` alone, and lets no administrator bypass it.")
    if found and not report:
        sys.exit(1)


if __name__ == "__main__":
    main()

# SPDX-License-Identifier: Apache-2.0
# /// script
# requires-python = ">=3.11"
# ///
"""Reads the environment `release` as GitHub holds it, and this run's
approvals, and refuses unless the environment is a gate (required reviewers,
deployments from the branch `main` alone, no bypass for administrators) and
a reviewer approved this run for it. A gate that cannot be read is refused.

- `gate.py` asks GitHub, through `gh api`, for the environment of the
  repository `$GITHUB_REPOSITORY`, its branch policies, and the approvals of
  the run `$GITHUB_RUN_ID`; it needs the job's `actions: read`.
- `gate.py --report` asks for the environment and its policies alone, and
  prints the verdict and exits 0, for every run before any approval.
- `gate.py --from ENVIRONMENT POLICIES APPROVALS` reads the three answers
  from files instead, as the stage `release` of `cargo xtask verify` does to
  hold it; an empty file is an answer that could not be read.

Otherwise it exits 1 with one line for each refusal. Standard library only.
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


def unapproved(approvals: list | None) -> list[str]:
    """Why this run's approvals hold none for the environment; `None` is an
    answer that could not be read."""
    if approvals is None:
        return ["this run's approvals cannot be read"]
    approved = [
        approval
        for approval in approvals
        if approval.get("state") == "approved"
        and any(environment.get("name") == ENVIRONMENT for environment in approval.get("environments") or [])
    ]
    return [] if approved else [f"no reviewer approved this run for the environment `{ENVIRONMENT}`"]


def ask(path: str) -> dict | list | None:
    answer = subprocess.run(["gh", "api", path], capture_output=True, text=True)
    if answer.returncode != 0:
        print(f"gate.py: `gh api {path}` failed: {answer.stderr.strip()}", file=sys.stderr)
        return None
    return json.loads(answer.stdout)


def read(path: str) -> dict | list | None:
    text = Path(path).read_text(encoding="utf-8").strip()
    return json.loads(text) if text else None


def main() -> None:
    args = sys.argv[1:]
    report = args == ["--report"]
    if args[:1] == ["--from"] and len(args) == 4:
        environment, policies, approvals = read(args[1]), read(args[2]), read(args[3])
    elif not args or report:
        repository = os.environ["GITHUB_REPOSITORY"]
        base = f"repos/{repository}/environments/{ENVIRONMENT}"
        environment = ask(base)
        policies = ask(f"{base}/deployment-branch-policies") if environment else None
        approvals = None if report else ask(f"repos/{repository}/actions/runs/{os.environ['GITHUB_RUN_ID']}/approvals")
    else:
        sys.exit("Usage: gate.py [--report | --from ENVIRONMENT POLICIES APPROVALS]")
    found = refusals(environment, policies)
    if not report:
        found += unapproved(approvals)
    for refusal in found:
        print(f"gate.py: the environment `{ENVIRONMENT}` is no gate: {refusal}.")
    if not found:
        print(f"gate.py: the environment `{ENVIRONMENT}` has required reviewers, allows `{BRANCH}` alone and lets no administrator bypass it" + ("." if report else ", and a reviewer approved this run."))
    if found and not report:
        sys.exit(1)


if __name__ == "__main__":
    main()

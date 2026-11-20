# Governance

## Who holds the project

The project is owned and published by the organisation that holds its repository on GitHub. It has one maintainer today.

## Who decides what

- **The maintainer** approves the project's intent, its trust root and each release. The trust root is what judges a change and makes a release: the paths that have a code owner, and the rule that guards `main`.
- **The project's agents** write and merge every other change. Their commits are authored under the maintainer's account, and each message ends with a `Co-Authored-By` line that names the model that wrote it. When the project's bot, a GitHub App owned by the organisation, exists, they commit as it, and this file changes then.
- **The organisation's owners** alone can change the rule that guards `main`, since it is held as a ruleset of the organisation. They alone can bypass it, and only through a pull request.

## The rule that guards `main`

- A change arrives by pull request, and is squashed when it merges. Deletion and force pushes are refused.
- One check is required: `ci-ok`.
- A path with a code owner needs that owner's approval of the commit that merges, and a new push dismisses that approval.
- Review threads are resolved before a change merges.

## What merges without a person

A pull request that touches no path with a code owner merges without a person once `ci-ok` passes and its review threads are resolved. A change to a path with a code owner, and every release, waits for the maintainer.

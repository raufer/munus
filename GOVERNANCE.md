# Governance

## Who holds the project

The project is owned and published by the organisation that holds its repository on GitHub. It has one maintainer today.

## Who decides what

- **The maintainer** approves the project's intent, each release and each change to who may approve one.
- **The project's agents** write changes and merge them, as below. [`CONTRIBUTING.md`](CONTRIBUTING.md) says how a reader tells what an agent wrote.
- **The organisation's owners** alone can change the rule that guards `main`, since it is held as a ruleset of the organisation. They alone can bypass it, and only through a pull request.

## The rule that guards `main`

- A change arrives by pull request, and is squashed when it merges. Deletion and force pushes are refused.
- One check is required: `ci-ok`.
- A path with a code owner needs that owner's approval of the commit that merges, and a new push dismisses that approval.
- Review threads are resolved before a change merges.

## Who merges

The maintainer has authorised the project's agents to merge a change once `ci-ok` passes and the change has been accepted, a change to a path with a code owner included: an agent merges under the maintainer's account, through the owners' bypass where the rule asks for a code owner's approval. A change to the release's signers, `.github/allowed_signers`, and every release wait for the maintainer in person.

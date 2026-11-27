# Governance

## Who holds the project

The project is owned and published by the organisation that holds its repository on GitHub. It has one maintainer today.

## Who decides what

- **The maintainer** approves the project's intent, each release and each change to who may approve one.
- **The project's agents** write changes and merge them, as below. [`CONTRIBUTING.md`](CONTRIBUTING.md) says how a reader tells what an agent wrote.
- **The organisation's owners** alone can change the rule that guards `main`, since it is held as a ruleset of the organisation. They alone can bypass it, and only through a pull request.

## The rule that guards `main`

- A change arrives by pull request, and is squashed when it merges. Deletion and force pushes are refused.
- One check is required, `ci-ok`, on a branch that is up to date with `main`.
- A path with a code owner needs that owner's approval when someone else opens the change, and a new push dismisses that approval; a change that the owner's own account opens is asked for none.
- Review threads are resolved before a change merges.

## Who merges

The maintainer has authorised the project's agents to merge a change once `ci-ok` passes and the change has been accepted, a change to a path with a code owner included; [`CONTRIBUTING.md`](CONTRIBUTING.md) says what accepted means. The project's agents open their changes from the maintainer's account, so the rule asks no approval of them: what stands in its place is that acceptance. Where the rule does ask for a code owner's approval, of a change that Dependabot opens, an agent merges through the owners' bypass. A change from a person outside waits for the maintainer. A change to the release's signers, `.github/allowed_signers`, and every release wait for the maintainer in person.

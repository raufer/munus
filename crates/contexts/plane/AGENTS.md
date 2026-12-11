<!-- begin generated line -->
The core context.
<!-- end generated line -->
The context `plane`: the machine the specification states, in its five layers.

## Rules

- **The plane's words are the specification's, and a word enters `docs/spec/kernel.md` first,** so that one word means one thing in the text, the models and the code. Held by the kernel's test of its words.

## Map

<!-- begin generated map -->
- [`api/`](api/AGENTS.md): driving adapters. Each adapts a transport, and never decides.
- [`application/`](application/AGENTS.md): what applies the domain's decisions and talks to ports.
- [`infrastructure/`](infrastructure/AGENTS.md): the driven side: one adapter for each supplier.
- [`ports/`](ports/AGENTS.md): traits that application calls and infrastructure implements.
- [`domain/`](domain/AGENTS.md): the pure core.
<!-- end generated map -->

## Language

Owns: every word of the specification, those of its table of words (§12) and those a section defines where it first uses them. Each has one type, in the kernel.

## Pointers

- [The kernel specification](../../../docs/spec/kernel.md)

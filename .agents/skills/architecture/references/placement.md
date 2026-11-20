# Placement

How to decide where a crate or a module goes, and what to do when the map
lint refuses a dependency. The rows, contexts and layers, each with its
`says` line and what it may import, are `crates/map.toml`; the rules on them
are `crates/AGENTS.md`. Read both first.

## A module or a crate

Start from a module. Put the code in the crate whose words it speaks, in the
module that holds its one thing (`coding-style`, `modules.md`). The kernel is
the example: every noun of the specification is a module of
`crates/contexts/plane/domain/kernel/src/shape/`, and none is a crate.

A crate is earned only as `crates/AGENTS.md` says. Before you add one, write
down which of those it meets, in a sentence. If you cannot, it is a module.

## Which row

Ask in this order, and stop at the first yes. Each question is a row's
`says` line in `crates/map.toml`, or a word of `crates/AGENTS.md`:

1. Is it a program somebody runs? A **host**, under `crates/hosts/`.
2. Does it join the wire to exactly one foreign system or protocol, outside
   the server? A **connector**.
3. Does it speak only the wire, as a client does? A crate of **cli**.
4. Does it decide, or carry out, what the plane or search does? A crate of a
   **context**, in one of its layers (below).
5. Is it a closed formal language and its interpreter, which knows no word of
   the plane? A crate of **mechanisms**.
6. Is it a shape that both the server's side and the clients' side read? It
   belongs to **wire**.
7. Is it machinery with no policy that two crates use today? A crate of
   **utils**, named for its one job.

A tool of the repository itself goes under `tools/`, outside the rows, and
`tools/AGENTS.md` speaks for it.

## Which context, and which layer

The context is the one whose words the code speaks: `plane` for the machine
the specification states, `search` for what advises and never decides. Then
the layer, top to bottom:

| Ask | Layer |
|---|---|
| does it adapt a transport, and decide nothing? | `api` |
| does it apply the domain's decisions and talk to ports? | `application` |
| does it speak to one supplier, behind a port? | `infrastructure` |
| is it a trait that `application` calls and `infrastructure` implements, or its fake or suite? | `ports` |
| is it the pure core, with no input or output? | `domain` |

A port's fake is the crate `<port>-memory`, and its suite `<port>-suite`,
both in `ports` (`test_suffixes` of `[layer.ports]` in `crates/map.toml`).
Only tests depend on either (`MAP-012`).

## When a crate needs what it may not import: a port

The usual case: code in `application` needs something that only an adapter
can do (the disk, the network, the clock). It may not import
`infrastructure`. Turn the dependency around:

1. In `ports`, declare a trait for exactly what `application` needs, in the
   context's words.
2. In `application`, take one value of that trait as a parameter.
3. In `infrastructure`, implement the trait for one supplier.
4. In the host, build the real value and pass it in.

The same shape is on `main`, at a smaller scale, inside two crates. `System`
in `tools/xtask/src/system.rs` is the port of every stage, `OsSystem` its real
value, built in `tools/xtask/src/main.rs`, and `Fake` in
`tools/xtask/tests/verify/fake.rs` the value its tests pass. `Clock` in
`crates/cli/cli/src/answer.rs` is a port of `cli`, and the host
`crates/hosts/munus/src/main.rs` passes `cli::SystemClock`.

## Reading a `MAP-` finding

Run `cargo xtask verify --fast`. A finding names the manifest and the line of
the dependency, the rule it breaks, and the fix. One dependency is reported
under its most particular rule; `tools/xtask/src/map/judge.rs` gives the
order. The fixes, and what each means:

| The fix says | Do |
|---|---|
| remove the dependency, and write what the crate needs inside it | the crate reached up or across for a little code: write it where it is needed, or move the shared part down to a crate both may import |
| move what both need into a crate that the importer may import | the shared part belongs lower: a module of a crate below both, or a crate of `utils` if it meets that row's test |
| move the dependency to `[dev-dependencies]` | a fake or a suite reached a program: only tests may use it |
| depend on the port that the adapter implements, and let a host pass it in | the code reached `infrastructure`: turn the dependency around, as above |
| remove the dependency: the row may import only what it lists | the code is in the wrong row, or the shared part belongs lower |

Never answer a `MAP-` finding by changing `crates/map.toml`, and never by
moving a crate's folder to a row whose rules it does not meet.

## Third-party crates

A third-party crate is a **library** or a **supplier**, as `crates/AGENTS.md`
defines them. A library is general machinery, and the kernel takes none at
all (`MAP-004`). A supplier enters through exactly one adapter or connector:
`adding-a-crate.md` says how its line in `deny.toml` is written.

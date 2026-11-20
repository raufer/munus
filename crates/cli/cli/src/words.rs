// SPDX-License-Identifier: Apache-2.0
//! The words of the specification's table of words, each with its one meaning: written from
//! `docs/spec/kernel.md` by `cargo run -p munus-cli --example words`, and never by hand.

/// The section of the specification that holds the table, and so defines each word.
pub(crate) const SECTION: &str = "§12";

/// Each word of the table, in its order, with its meaning as the table writes it.
#[rustfmt::skip]
pub(crate) const WORDS: &[(&str, &str)] = &[
    ("plane", "the machine this text specifies: the ledger, admission, the courier, the projection, doors and seams. It is also a party (§2)"),
    ("installation", "one deployment of the plane. It contains spaces, and has a rulebook and an `owner` seat of its own"),
    ("compartment", "a named scope inside a space, such as one repository or one book of work. It may hold a charter of its own, and it is where a type of resource is declared"),
    ("enactment", "one run of a protocol under one key, with its seats and the norms it puts in force"),
    ("protocol", "a named bundle of norms with roles as its parameters, declared as data"),
    ("rulebook", "everything declared for one scope, at every layer"),
    ("owner", "the holder of a scope's `owner` seat. The owner of the installation is its **operator**"),
    ("attends", "of a principal and a seat, §2's sense alone. The act `attend` is a runtime's end of a turn (§7), and a task is **unattended** (§6.7) until a turn has seen it through (§4.4) or the seat has taken it on"),
    ("seam", "where the plane calls the adopter's own systems. The *identity seam* authenticates a principal and asserts its attributes. The *authorization seam* says whether a principal may enter a space, and up to which grade it may read. The *audit seam* receives entries and refusals with their content left out. The *Signer* holds the root signing key, signs checkpoints and certifies short-lived signing keys (§10). The plane asks a seam a question only for what its own decisions need: who is acting, whether it may, and, where a liveness callout is configured, whether an address is live. What one party wants to know from another, it asks that party with a message"),
    ("credential", "what the adopter's identity system issues to a principal. A token is something else: what a holder shows at a resource (§3.3)"),
    ("card", "an agent's signed description of itself. It says, among other things, whether a repeated hand is safe, and whether its runtimes share state"),
    ("door", "how the plane reaches a runtime. Only a registration has one (§3.4)"),
    ("runtime", "whatever runs at an agent's seat: a durable engine, a session of a harness, or a person's channel"),
    ("turn", "one run of an agent's model, from what it is shown to the end of what it does"),
    ("footprint", "a region of one type of resource, such as the files under a path. A claim is a binding on one"),
    ("stakeholders", "the parties that a fact's envelope names. They always see its envelope"),
    ("audience", "the parties that may see a fact beyond its stakeholders, with a grade and a timing: as of now, or frozen at the revision that recorded it"),
    ("sealed", "of an answer: at the grade of existence for everyone but its author, until its set closes"),
    ("effector", "an address whose door performs an effect outside the ledger, once, under the id of the task it was sent"),
    ("witness", "a party whose record of an outcome is authoritative, under a power to witness that kind"),
    ("judge", "a witness whose record states a belief (§6.4). The plane is never a judge: what admission does is to decide (§8.1, step 5)"),
    ("objective", "a rule about an outcome over a window, with a measure and a consequence declared in advance"),
    ("power", "a norm whose modal is `can`: what makes an act that needs authority count. A party has one by holding a seat whose role carries it, or by a grant"),
    ("grant", "a power or a read grade that one party passes on to a named party. It only narrows, and it ends with its source"),
    ("subscription", "a standing request to be told of facts that match a filter, within the subscriber's own projection"),
    ("grade", "how much of a fact a reader sees: its existence, its envelope or its content (§8.3)"),
    ("tally", "the view over a set: its expected members, what was counted, and what was not"),
    ("wake", "to start whatever runs at an address, so that it takes a turn"),
    ("brief", "what a new holder is handed (§3.3, rule 5)"),
    ("bookmark", "what a reader holds in place of a revision (§1.1)"),
    ("rollout state", "whether a clause is `off`, or in `log`, `warn`, `freeze` or `enforce`, for each scope (§6.5)"),
    ("budget", "an allotment that acts draw down, and that is never passed on larger than it was: on a meter (§1.5), or on a count, as the line of the wake guard and of the pair guard (§6.7)"),
    ("offer", "what one party makes to another, and which moves nothing until it is taken: the plane's hand at a door, a holder's `hand` to a successor, a party's `assign` (§3.3, rule 1)"),
    ("consequence", "what a rule declared in advance to follow a missed duty or objective. It falls on a scope, and narrows what is admitted there (§6.2)"),
    ("collision", "a take that meets a live hold whose region overlaps its own, on a role with counted places"),
    ("legal hold", "an owner's instruction that named evidence be kept past the life its kind declares (§9, clause 10)"),
];

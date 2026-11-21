# What a store must give

A store keeps the ledgers of the spaces. This page lists what a store must give to be admitted. The crate `munus-store` states it in code, and the storage suite holds every store to it.

## The list

A store must give all of these:

- one serialisable step within a space, or a single fenced writer;
- one atomic commit of a step: its entries, their facts, their measures and the heads;
- revisions in commit order, with nothing visible behind one already served (the specification, §9, clause 2);
- a commit acknowledged only once it survives a failover, with a stated recovery point;
- a feed of a space's entries from a cursor, or one answer that the cursor is too old;
- every read at one revision;
- four indexes: by id, by party, by overlap of regions, and by due time;
- one time that never runs back (§1.1);
- signals and refusals kept beside the ledger, taking no revision (§9, clause 7);
- no expiry of its own: a fact ends only by an entry (§9, clause 10);
- a backup at one revision, and a restore that begins a new era, after which each space's generation advances (§9, clause 4);
- an export and an import that keep revisions, generations, heads and ids.

## The calls, in their groups

Each group is a trait of its own, so a part of the plane is given one group and no other.

| Group | Trait | Calls |
|---|---|---|
| a step | `Ledger` | `read`, by one of the four indexes, which also says the era and the space's head it was read at; `sum`, one group of a measure over a window, read at a time; `time`, the store's time; `commit`, the one conditional commit |
| what takes no revision | `Beside` | `keep` and `signal`, a signal's last value kept and read; `count`, a refusal counted by its code, its rule and its author; `keep_last_able` and `last_able`, the last time the plane could admit anything for a space, kept and read |
| the courier | `Courier` | `due`, what is due by a time, in every space, the earliest first |
| followers | `Followers` | `feed`, a space's entries after a cursor; `save` and `cursor`, a follower's cursor saved and read |
| the operator | `Operator` | `backup`, `restore`, `export`, `import` |

No call holds a transaction open after it returns. A store also says, through `Store`, which of these it lacks: durability, failover, a backup, several writers at once. That is each store's own word: a store that keeps nothing past its process lacks durability, failover and a backup, and whether it serves several writers at once is for each store to say.

`sum` reads one group of a measure over a window as the kernel's own function sums it: each amount a step appended, at the time of the step's last entry, in the order of the steps and, within a step, in the order the step names them. A window holds nothing recorded after the time it is read at; a rolling one what was recorded less than its length before, a fixed one what was recorded from its start and before its end.

A read by overlap of regions answers each fact one of whose regions overlaps the region asked, one seat, the seats under a prefix by whole segments, the numbered points of a type in an interval, or every seat of a role, as the kernel's `seats::region::overlaps` says; an interval that holds no seat overlaps nothing.

A signal's last value, and the last time the plane could admit anything, are each kept in place of the one before, whatever its time: a store keeps what it is given. A refusal is counted by its code, its rule and its author, and not by its nearest names.

A store that takes its clock as a parameter is run under the storage suite with a clock that runs back on every read, so that the store's own guard against a time that runs back is what the suite holds. A call of the store that never returns hangs the clause that makes it, so a store's tests run the suite under a limit of time; work beside a writer that does not move breaks its clause after the factory's `patience`, which a store whose calls are right and slow raises.

## What is due, the feed and the operator's calls

A fact has one due time at most, so it is one item of the due list. A step makes, moves or removes it: the due time the step states for each fact it moves, or none. A signal's value may state a due time, and `keep` is told the place in the order its decider read at. Where the fact it names has a due time, and no step has moved that fact since that place, the fact's due time becomes the value's, earlier or later. Otherwise the value is kept and no due time moves. So a signal never makes or removes a due time: a late signal cannot bring back what a step ended.

What falls due by a time falls due at or before it, in `due` and in a read by due time alike. `due` reads every space, against the time asked and never the store's clock; it is asked for at least one item, and gives the earliest first, in any order among those due at one time. A read by due time gives the facts of its space whose due time has come. A time not below 2^63 is refused as too large.

A feed is asked for at least one entry. It gives none where the cursor is at the head, and at least one where it is not. A cursor is too old when it is not the empty cursor and names no entry the space's ledger holds. The empty cursor stands before every entry and is never too old. After a restore, a cursor past the restored head names no entry; refusing a cursor of an earlier generation that still names one is the plane's (§9, clause 4). A follower's saved cursor is kept in place of the one before, whatever it names, for that follower in that space, and takes no revision; where none was saved, there is none.

A backup and an export give the head of each space that holds an entry, and a store holds a ledger, which an import refuses, when any space of it holds an entry. When a restore or an import answers any error, nothing is put back and the era does not begin: the store holds what it held. A supply may cut the bytes at other places than the sink was given them.

## Ending a process in the middle of a commit

A store that keeps what it commits past its process is held to it by a harness that ends a process in the middle of a commit, again and again. A child process commits steps and says, before each, that it begins it, and, after it, that it was acknowledged; the harness ends it with a signal it cannot catch, and then checks the store: every acknowledged step is there, nothing half-written is, and the store's own check of its data passes. A store that lacks durability is not run on it.

Two cases must fail on every such store, so that what the harness reads after a kill is known to find a fault where a kill falls inside it:

- a child that says a step was acknowledged before it commits it;
- the store opened with its journal switched off, or its nearest setting.

In each, the child holds itself inside its fault until it is ended, and the harness ends it there, so each breaks at its first kill on any machine. They say nothing of where in a step the kills of a run that must hold land.

A kill of a process loses nothing the operating system already holds. What it shows is whether what had reached the operating system is a whole prefix of the commits that holds every acknowledged step; whether a commit was flushed it never shows, and the embedded store holds that by the settings it reads back at every opening. On a hosted runner most drawn kills fall after a step's rows are written and before its acknowledgment, when the whole step is already with the operating system. So the embedded store's tests also stand a pair at the instant a journal is for: a child held after a step's rows and before the space's head moves, with a page cache of one page that spills so that part of the step has already reached the store's files, and ended there. The store as it ships, opened by its own opener, holds there: every acknowledged step, nothing of the held step, its check passing, and the step then taken again and landed. The same store with no journal breaks there. No case stands between the writes of one commit, since holding a child there would need a shim on the file layer, which is unsafe code; the rule of recovery the pair shows covers it: the write-ahead log is read up to its last commit and nothing after it.

The embedded store on a file answers a commit once it is flushed: on Linux the flush is whole, and on macOS it reaches the drive, whose own cache a power cut can lose.

## The one commit

A step carries:

- the era its writer holds;
- the space's head as the read saw it;
- each signal it rests on, with the time of the value that was read;
- the entries of what fell due and then the act's entry, in the order of their revisions, each with its content kept apart;
- each fact it made or moved, with the keys it is found by;
- what it adds to each measure, in the order a read sums it;
- the seats whose head it advances.

A generation, a revision, a time, an era, and the first and last point of an interval of seats are below 2^63. A call that names a greater one is refused whole under `too_large` and does nothing; it is not unavailable, and a retry is refused again. A commit checks this before anything else, so a step that is too large and of a stale era, or on a moved head, is refused as `too_large`.

The commit lands the step only when all three of these hold:

1. the step's era is the store's;
2. the space's head is the one the step expects;
3. each signal it rests on still has, as its last value, the one that was read.

When the era differs, the commit is refused. When the head moved, the commit says so and gives the head as it is now. When the head is in place and a signal changed, it names each signal that changed, in the order the step names them; a signal of which no value was ever kept has changed. In each case nothing is written.

A step is also refused when:

- it holds no entry;
- an entry does not follow the one before it: in the same generation at the next revision, or at a later generation and any later revision;
- an entry takes a time before that of the entry it follows;
- an entry's author already has an entry under its id.

These are checked in that order, each over the whole step before the next. An entry's author, for an id and for a count, is the principal and the seat it named, the scope's owner, or the plane, and never the capacity or the chain of holds it named; the owner is an author apart from the same principal at a seat.

## The anchor

Beside the store stands an anchor: one record outside what a backup restores. It holds:

- the store's era;
- each space's generation;
- the last signed checkpoint;
- the counts from which the plane makes its ids.

It has three calls: `read`; `advance`, which moves forward the values it names; and `record`, which records a checkpoint in place of the last. A value that is not after the one held is refused, and nothing is written. An advance is taken in the order it names its values, and each must be after what stands when it is reached: a space or a count named twice at one value is refused, and named twice ascending, the last stands. Nothing in the anchor goes back. `MemoryAnchor` keeps an anchor in memory.

## What a store never does

- It never ends a fact by itself.
- It never decides: it keeps what it is given.
- It never reads what the plane wrote of an entry or a fact; it keeps the bytes and the keys.
- It never reserves an item for a time.

## Not in the port yet

- a search group: an entry's vector written, the index asked;
- the retirement of what lies behind a stated horizon;
- the removal of an entry's content for a redaction;
- the start of an era at the promotion of a replica;
- a read of a seat's head, which a step writes and nothing reads back yet;
- the format of an export, which is one for every store and is stated with the first store that writes it.

Each store carries its own migrations and its schema's version.

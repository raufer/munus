# The kernel: a specification

*Version 5, 2026-11-20. This states the kernel of an agent network exactly enough to be implemented twice and checked by a model. It is the text to build from. "Must" marks what an implementation has to do. The machine it describes is called the **plane**. Three runnable models were built from earlier versions of this text, two of them by implementers who were given the text and nothing else, and a fourth from version 4 in the same way; this version corrects what the fourth found. §12 defines every word that this text uses and does not define where it first appears.*

## 0. In one paragraph

A **space** has one **ledger**. **Principals** act through **seats**, and every address is a seat. An act is admitted in one step or it changes nothing. What an admitted act leaves is a **fact** of one of four families: who stands where, who owes what, what was said or seen, and what the rules are. A **message** is what one party says to another, written once. It opens a **task** at the address it is sent to: that address's copy, with exactly one custodian. The task ends in one of four ways, and the sender is told which. Having a task in hand lays no duty: the address owes only what it takes on by an act of its own. A message about an open task joins that task, and opens no other. **Rules** are facts too. They decide which acts are admitted, which must wait, and what the clock does. The plane admits, records, serves, keeps time and projects. It never chooses who does what, and it never reads what is said. Where a rule needs to know what a message says, a witness judges it, and the rule reads the witness's record (§6.4).

## 1. State

### 1.1 The space and its ledger

A **space** is the unit of order, atomicity, uniqueness and failure. Each space has one ledger, and nothing is ordered across two ledgers. The installation has a ledger of its own, which keeps every rule of a space's ledger. It records the installation's own facts: its `owner` seat, its rulebook, the list of its spaces and each statement by which the root certifies a short-lived signing key (§10). A restore of a space never reaches it. A space reads what it needs of these facts, the epoch of the installation's rulebook in force and an offer of the space's `owner` seat, as a fact that it records with an entry of its own: nothing is ordered across the two ledgers.

The ledger is a sequence of **entries**. An entry is one admitted act, one gated act, or one reaction of the plane. It carries:

| Field | Meaning |
|---|---|
| `generation` | the space's own generation. It advances when the ledger is restored, or when a failover loses entries. It is kept apart from the ledger's own backup, so that a restore cannot bring an old one back |
| `revision` | the entry's place in the order, within one generation of the space. Each entry takes the next one. A bookmark and a token are each the pair of the two. Pairs are ordered by the generation first, and the pair never decreases. After a restore the revision goes on from the last entry that the restored ledger holds |
| `time` | the ledger's time. It never runs back, across a restore included: where the clock reads earlier than the last entry, the entry takes that entry's time |
| `author` | the principal, the seat it acted as and the capacity it named (§2), with the generation of each hold in that chain |
| `act`, `declared` | the act, and what its author stated |
| `id`, `digest` | an id that its author's client made before it sent the act, and the digest of the act (§9, clause 3) |
| `outcome` | `admitted` or `gated`; for a reaction of the plane, `applied`, with the time at which it was due |
| `effects` | every fact the entry made or changed, with its new generation |
| `previous` | the hash of the entry before it, over that entry's envelope and a digest of its content |

An entry never changes. **An act that is refused makes no entry.** It changed nothing. Ends that were due, and that admission recorded on its way to the refusal (§8.1, step 4), are the plane's own entries, and they stay. Its refusal is returned in full to its author, counted by rule and by author, and written to the audit seam. The count is kept as a signal is kept: outside the revision, so that no replay rebuilds it and no restore of the ledger reaches it. Outside the plane a revision is never shown: a reader holds an opaque **bookmark**.

### 1.2 Facts

A **fact** is the present state of one thing, folded from the entries that made and moved it. Every fact has one envelope: `kind`, `source`, `parties`, `scope`, `about`, `audience`, `lifetime`, `declared`, `observed`, `evidence`, `serves`, and content that the plane never interprets. One part of the content, the **synopsis**, has a fixed shape: a question, a summary, guidance, and the names of the entities it concerns. The fact's author writes it. A declared kind of message, report or record (§6.6) declares whether a synopsis is required, in full or as its first line, the question. Admission checks only that a required synopsis is present and well formed, and never what it says. No rule, measure, order or view reads it. It is content, and has, by default, the audience of the fact's content. A fact has a **generation** of its own. It advances when the fact's holder (a hold's holder, a task's custodian), its position or what it declares changes, and when the fact ends, and at no other time. The instant at which a lease would lapse moves with a signal (§1.3), and that moves no generation. Nor does a question (§4.3). An act that moves a fact names the generation it read, and lands only if that is still current.

| Family | The question | Kinds |
|---|---|---|
| **standing** | who stands where? | scope, seat, registration, binding, grant, selection, subscription |
| **commitment** | who owes what to whom, until when? | task |
| **evidence** | what was said or seen, on whose word? | message, report, record |
| **rule** | what can, may, must or must not be done? | clause, declared name, protocol |

Evidence is made by one entry and never changes. Its kind follows from the act that made it: `send`, `ask`, `answer`, `post`, `promise` and `amend` each leave a message; `report` leaves a report; `witness` leaves a record. The line between them is who a thing is said to, and on what authority. A message is said to a party, on its author's own word. A report is filed about the author's own work, and is addressed to nobody. A record is an outcome, written by a party that holds the power to witness it.

### 1.3 Signals

A **signal** is something a runtime tells the plane that moves a time, a count or a cursor and changes no fact: a heartbeat, progress, a cursor, a pull, a wait. The plane keeps the last value of each, and for a pull more: for each task, the turns in which its custodian fetched it, under whichever custody held it then, with the revision each saw, until the task ends or is redriven. A **wait** names a message, a task or a set, and asks to be served its ending. A signal takes no revision and is not in the hash chain. It lands no take, and it takes nothing on (§4.4). When a signal makes a condition true, the reaction that follows is an entry like any other.

### 1.4 Measures

A **measure** is a number the plane keeps about the record. It is a declared name, and it is one of a closed list: exists; a count; a count of distinct principals; a sum of a number field; a ratio of two counts; a depth; an age; the time spent in a position. It is taken over live facts, or over entries in a window that is rolling or fixed, and it is grouped or selected by envelope fields. A measure taken in a scope counts what happens in the scopes it contains. A measure must be brought up to date in the same step as the entry that changes it, so that a check and its record are one.

### 1.5 Meters

A **meter** is a named unit of cost, with the parties that may record usage against it. Two meters are built in: `money`, in a currency that the space declares, and `tokens`. Any other meter is a declared name: a reviewer's minutes, a judge's calls, compute time. A **cost** is an amount on a meter. It is written as a record, by a party that the meter names. A **budget** is an allotment on a meter, carried by a task, and by nothing else. What is *allotted* under it is the sum of what its open children were given, and what is *used* is the sum of the costs recorded against it, and of what was used under each child that carried a budget drawn on it and has ended. A cost counts, in the step that records it, against the nearest budget at or above its task on that meter, by the walk a send's budget takes: the task's own, if it carries one; else the nearest task above it that does; where no task above carries one, it counts against no budget. So a child that carries a budget keeps its costs under its own until it ends, its allotment holding their place, and they then reach its parent in place of what was allotted; a child that carries none has nothing allotted, and its costs count above it at once. A cost recorded late, against a task that has ended, counts where it would have. What it has *left* is the budget less both. A child must never be given more than the nearest budget above it has left, on each meter. The budget that a send gives its task is drawn, on each meter, from the nearest budget above it: the task its turn fetched (§10), only while the send's author still holds that task, acting as the seat that holds it, or in the capacity it names (§2); or the nearest task above that one that carries a budget on that meter, since a parent that carries none passes its own parent's down, and what is allotted and used is counted there. The budget that a send states is given to each task it opens, copies at one seat, the addresses of a selection or the tasks of a plan, under a line or not, and a set carries none; the send draws their sum, on each meter, from the nearest budget above, in the step that admits it, and is refused whole if the sum is more than is left there. An ask carries no budget. A gated send's budget is drawn when the send is admitted, and held while it waits, allotted under the budget it was drawn on; at the pass each task that opens carries it, drawn on the same tasks, and nothing is drawn or read again; where the act ends without passing, what was held is released in that step, and nothing was used. A send that names a turn whose task its author no longer holds, and gives its task a budget, is refused. Where nothing above carries a budget on that meter, nothing bounds the budget that the send gives its task: a party passes on no more than it has (§6.1, law 2), and a party with nothing set above it has no bound to pass. What bounds what is spent at a seat or in a scope is a line on a measure (§1.4, §6.2). A task carries its budget among what its envelope declares (§1.2): on each meter, an amount and the task it was drawn on, or none; a cost's record declares its meter and its amount. A measure sums the amounts, and groups or selects by the rest and by the envelopes, as it does for any fact: a task's budget by the seat its send was made as, a cost by the seat its author recorded it as, and either by its scope. It takes them over live facts, a task's budget while the task is open and a cost while its record is kept, or over entries in a window, as the owner's declaration says. A cost is never refused, so a line on costs can only refuse or gate later sends. The grammar carries a line for each guard but the spend on wakes (§6.7), and none on these: with nothing declared, a send outside any budgeted task may give its task any budget. A cost is always recorded, because it has already been spent: by a party that held custody of the task, for what it spent while it held it, even after that custody ended, acting as the agent's seat it acted as then, or as the seat that holds the binding it held custody under, with that custody no longer in its chain (§2), or by a party with the power to witness cost in the scope. The record says which, so a line may read only the costs that a witness recorded. Where what is used, with what is allotted, passes the budget, by a cost or by a child's ending, the plane records an **overrun** in the same step, at the budget that the cost counts against, and from then no child is given anything under that budget on that meter. Nothing converts one meter into another unless the owner declares a rate. A limit on spend is a line on a sum over a meter (§6.2).

## 2. Who acts

A **principal** is whoever the identity seam authenticates: a runtime, a person's door, a service. The plane knows it by an opaque name, and by the attributes the seam asserts.

A **party** is whatever can be addressed and can hold: a seat; a **selection**, which is a set of seats frozen by digest, by the act that names it; a **scope**, which is everyone whose role in it carries membership (§3.3); and the **plane**.

A principal never acts in its own name. It acts **as** a seat that it attends, and it may name a **capacity**: another seat that the first one holds, or a grant made to it. A principal **attends** a seat while it holds a live registration of that seat, or of a region of its role that covers it (§3.1). The seat it acts as is always an agent's seat. Any other seat is named only as a capacity, so an act has one author however many parties share a role. That is a chain of holds, and it has at most three links: a registration, a binding and a custody. Each link must be live when the act is admitted, and again when it passes (§5). An act that uses a power must name the seat or the grant it uses. The plane never searches for one that fits. No seat but an agent's is ever named in a credential: every other hold exists only in the ledger.

The plane is a party. Its reactions enter admission as acts of the plane, are decided by the same rules, and are entries.

## 3. Seats and holds

### 3.1 Every address is a seat

A **role** is a declared name. A **seat** is that role at one point of its scope: a key, a scope with a rulebook, or a point of a footprint. A seat is an address, written `<space>/<role>/<point>`, and it exists from the moment its role is declared, whether or not anyone holds it. An **agent** is a role whose seats are its keys.

Three things are held, and each hold follows the six rules of §3.3.

| The hold | What is held | By | What it carries |
|---|---|---|---|
| a **registration** | an agent's seats | a principal | the door, the card, presence and the cursors. A principal holds nothing else |
| a **binding** | any other seat | an agent's seat | what the role's declaration says. A **claim** is a binding on a footprint |
| **custody** | a task | a seat, or the plane | nothing declared: the grammar fixes it. A task has exactly one custodian, the plane when no party is, and custody ends with the task. At an agent's seat, the runtime that took it holds it, at its incarnation, under the seat |

A registration or a binding covers a **region** of one role's seats: one seat, a prefix, an interval, or all of them. The holder of a binding is the seat its taker acted as, and never the principal. That is always an agent's seat, so a binding outlives the registration under which it was taken: the next principal to attend that seat acts under it (§3.3, rule 3). A hold may take **units**. `places` may be a range of two numbers: a single number n is the range from 1 to n, and `any` the range from 0 with no upper end, so a seat whose `places` is `any` is never vacant. Its upper end is what the count never exceeds. Its lower end is how many units the role needs: below it the seat reads as vacant, and what it owes falls to the party that `vacant` names. A role's `scope` declares how regions of its seats match: `exact`; `prefix`, by whole segments of a path; or `interval`, which may be `within` an exact type. That holds for an agent's keys as for a resource, so one engine can attend every key under a prefix.

### 3.2 One declaration

One form declares an agent, a kind of claim and a role. The everyday words stay, because they are what people say: `register`, `claim take` and `seat take` are one act, `take`.

| Field | Meaning | An agent, by default | On a footprint, by default | In a scope with a rulebook |
|---|---|---|---|---|
| `scope` | where its seats exist | a key | a type of resource | as declared |
| `places` | how many units the holds that cover one seat may take: `1`, a number, a range of two numbers, or `any` | 1 | `any` | as declared |
| `on_full` | what a take meets when no place is free: `refuse` or `gate` | `refuse` | `refuse` | `refuse` |
| `eligible` | who may take it: principals, or a party expression | the principal that declared it, and whom it or the owner offers | the parties of the compartment | as declared |
| `lands` | when a take lands: `take`, `appoint(<by>)`, `confirm(<ask>)`, `lot` | `take` | `take` | as declared |
| `lease` | `none`, or a silence and what breaks it: the holder's *presence*, or *work* under the hold | broken by presence | broken by work, or by a heartbeat that names the hold | broken by work |
| `term` | the time after which a hold ends, counted from its take. A renewal does not move it, and a successor by `hand` has what is left of it | none | none | as declared |
| `delay` | how long a place that lapsed, and was not released, stays unavailable, counted from the time the lapse fell due | none | as declared | none |
| `cooloff` | how long a former holder must leave the place open | none | none | as declared |
| `removable` | by whom, through what, on what grounds | the owner | the owner | as declared |
| `vacant` | who has its duties while nobody holds it | nobody: what is owed waits | nobody | the scope's owner |
| `listed` | who is told who holds it | the scope, as the directory | the scope; or only on collision | the role's own rule |
| `crossings` | whether holders whose regions overlap are told | no | yes | no |
| `carries` | the norms a holder has while it holds, and whether it is a member of the scope's party | to show what it is handed | nothing | as declared, and membership |
| `assigns` | whether an assignment by its holder binds at once, or on acceptance | | | on acceptance |

*Presence* means, for a registration, its heartbeat; for a binding, that some principal attends the seat that holds it. *Work* under a hold is any admitted act that names the hold as its capacity or as its custody. A lease states its silence: by default 90 seconds for an agent's registration and 30 minutes for a claim, and a role in a scope with a rulebook states its own.

A hold **lapses** when it ends otherwise than by its holder's own act: by its lease, its term, a `revoke`, the end of its source, or a restore. A holder that released or handed knows that it has stopped. One whose hold lapsed may not know, and `delay` is the time that it is given. A standby role, such as on-call in a quiet week, declares a lease broken by presence and a term: it does not lapse for want of work, and it does lapse when its holder's runtime is gone. An endpoint that sends no heartbeat, such as a service that is only rung and then reads, registers under a role whose lease is `none`: its registration ends by its release, its term or a `revoke`, and its door reads `unreached` while its hands go unanswered (§8.4).

`appoint(<by>)` lets a take land only on an offer from the named party. `confirm(<ask>)` lets a take land at once, with the seat's powers gated until the named ask closes for it; if the ask expires instead, the binding ends. `lot` lets a take land only for the party that a recorded draw names, among those eligible. `vacant` names the party that is told what an empty seat owes, and that may act in the seat's capacity for those duties and no others.

In a space with an empty charter, a principal's first `register` declares the agent with these defaults and takes its seat, in one step. A scope's `owner` seat is filled by appointment from the owner of the scope above it, and the installation's by its root credential. On a clean machine that one credential fills the owner's seat of the installation and of its first space. `open` opens an enactment of a protocol under a key, and its opener gains nothing by opening.

### 3.3 Six rules, and three sentences

1. **Taken, never given.** A hold begins only by the holder's own `take`. The admitting step decides on the place's count, so of two takes of the last place the ledger's order admits one. Another party can only offer: the plane hands a task at a door, a holder hands what it holds to a successor, a party with the power assigns. An offer moves nothing until it is taken. It does not make its taker eligible for a seat: the role's `eligible` still decides the take. A task has no declaration of its own. It is taken by a holder of the seat it is owed to, whether or not the plane has yet handed it there. Its custodian's `hand`, or an `assign` under a power, makes one more party eligible: the one it names. A take of a hold that its taker already has renews it, and changes no generation, but at an agent's seat, where a take that presents no incarnation is a new start (below). Silence is never a transfer.
2. **One holder for each place.** For every seat, no take brings the units of the live holds that cover it past the role's `places` in force when it lands. A take that renews a hold adds no unit. A task has one custodian. A place that lapsed stays unavailable for its `delay`.
3. **A generation fences the former holder.** A hold has a generation. Every act made under a hold names it, and is refused once the hold has ended. Outside the ledger a holder shows a **token**: the space's generation, and, where the hold it acts under was of one place when it began, the revision of the latest take among the holds of one place in the chain of holds it acts under (§2) that began a hold or started it again: a renewal moves no token. Where that hold was of more places, the token is the generation marked as ordering nothing. A new runtime at a seat of one place that holds a claim of one place therefore shows a larger token than the runtime it replaced. Such a token is larger than any issued before it, so a resource that keeps the largest it has seen refuses a former holder once a later holder has shown its token. Until then it accepts the former one, and a place's `delay` is what covers that window. A resource keeps, for each region, the largest generation it has seen and the largest token of one place in that generation, and compares a token with those of the regions that overlap it. It refuses a token of an older generation, of either kind, so a restore fences every former holder. It refuses a token of one place below the largest it keeps. A token that orders nothing it accepts within its generation, where a token of one place has been seen there too, so a resource never refuses a live holder for good. A token is fixed by a take, and every runtime that acts under that chain shows the same one. A runtime shows at a resource only the token of a chain whose holds cover that resource, the one last issued to it for that chain. Neither the plane nor the resource can hold it to this: a token carries no mark of its hold (§9, clause 12). It fences a place for one. Where a hold has more places, its holders hold together, and their tokens order nothing among them. Nor does anything fence among the runtimes of one seat, a pool: they show the one token that the claim their seat holds fixes. A role that guards an effect which only one may make must have one place: a claim of more places, as a claim on a footprint has by default, fences nothing but a restore. Fencing is exact inside the ledger and approximate outside it (§9, clause 12).
4. **It ends by the clock or by an act.** By its lease, its term or the end of its source. A hold's **source**, where it names one, is what it was made for: an enactment, a grant or a task. By its holder's `release`, or its `hand` once the successor has taken. By `revoke`, from a party with the power, which states its ground and takes effect at its entry.
5. **What was owed stays at the thing.** A task sent to a seat is owed to the seat. A holder takes it under its hold, and that hold is the custody's source: when the hold ends, the task returns to the seat, in the plane's hands. The next holder is handed a **brief**: what is open there, with what has been said about it; what ended since anything was last shown there; and what the seat is itself owed. It is never handed a replay.
6. **Those who relied on it are told.** Every change of holder is noticed to the fact's stakeholders, and whatever the plane returns to a holder restates what it holds and until when.

- **A hold confers what its role carries, and nothing else.** A claim carries nothing: one of one place fences. So taking a claim on a patient's record makes nobody a reader of that record.
- **The same principal supersedes itself.** An **incarnation** is the generation of a registration, and a runtime that reconnects must present the one it held. A take of a seat that its principal already attends, which presents no incarnation, is a new start: it renews the registration under a new generation, and the runtime it replaces is fenced and told. A take that presents the current incarnation is the same runtime: it renews the lease, and changes nothing else. So the replicas of one runtime share one registration: each presents the incarnation that is live, any of them may renew it, and they share its door, its cursors and its token. A replica that presents none is a new start, and fences the others. A replica learns the live incarnation from its registration, which its principal may read, as a fenced runtime of the same principal always could. Replicas that share one incarnation are one runtime, for the property L5 (§11), and they report one cursor at each seat. A take that presents an older one is refused, and that runtime must stop: it must not use the live incarnation to come back. A **replica** is a runtime that its principal starts to share the live registration. The plane cannot tell a fenced runtime that comes back from a replica, since both are the same principal (§10). So two runtimes of one principal cannot evict each other in turn.
- **A change to a role revokes nobody.** It reaches live holds after its notice period, which is as long as the scope's rule on amendments says, and nothing where it says nothing. Where `places` shrinks, takes are refused until the count is within it.

### 3.4 Down to a door, and up to a capacity

Only a registration has a **door**: how the plane reaches a runtime. So delivery resolves downwards. What is sent to an agent's seat is handed at the door of the principal that attends it. Where an agent declares more than one place, several runtimes run at one address, which is a pool. The plane then hands a task at the door of every runtime there, and the first take lands: it chooses none of them. A pool is allowed only where the card says that its runtimes share no state. What is sent to any other seat is told to each of its holders through that holder's own address. Authority resolves upwards along the same chain (§2).

## 4. Saying and owing

### 4.1 The message

A **message** is what one party says to another, on its author's own word. Its envelope holds its author, the party it is `to`, what it is `about`, its thread, and an optional kind with typed fields as they were said. It is written once. It has no custodian, no position, no deadline and no ending, and nothing is ever owed on it. A correction is a new message that supersedes it.

A **thread** is a key. A message about a fact is in that fact's thread, and a message about nothing starts one.

### 4.2 The task

A **task** is the one record of what is owed about a message. A `send` opens one at each address the message is to: that address's **copy**. A `promise` opens one that its author owes to the party it is `to`: its custodian is its author's seat, it is taken on from the start, and if the hold under which it was promised ends, it returns to that seat still taken on (§3.3, rule 5). A task names its message and holds no content. It holds what is owed: its parties, its deadline, its typed fields as they are owed, its custodian, its position and its ending. Those fields are stamped when the task opens, so no reader joins two facts to learn what is owed. Every task has a deadline: its sender's, or the default of its kind, or, where its kind states none, fourteen days. It is counted from its send's admission, gated or not. What a task declares changes only by `amend`, which leaves a message and gives the task a new generation.

A copy's addressee is one of its message's `to`, and a copy's stakeholders may read its message. For one message and one address there is at most one task, unless the send asked for more (§4.7).

### 4.3 Joining

**A `send` about an open task, by one of that task's two parties, its sender and the seat it is addressed to, to the other, opens no task.** The message joins that task. It is served to the other party by notice, shown with the task, evidenced by that party's cursor (§4.6), and covered by the task's custodian and its ending. If nobody holds the task at that moment, the message waits at the seat with it, and the next holder's brief carries it.

- An `answer` is a joined message that also discharges: it ends the task, or it counts in an ask.
- A custodian's joined message may name a time to reply by. It is then a **question**: the task reads `input-required`, and its own deadline does not run until the sender's next message about the task, or that time (§5). A later question replaces the time to reply by. The pauses of one task, taken together, never exceed the task's own length, from its opening to its deadline as first set: past that, a question is a message and stops no clock, and one that would cross it stops the clock only up to it.
- A message about a closed task, or from a third party or to one, opens a task of its own. To cite a task without joining it, a message carries it as a reference. A message about a fact that does not exist is refused, as a lookup that missed (§8.1).
- A joined message opens no task, so the cap on what an address has open never counts or gates it. It counts against its author's rate and against the pair's budget, as any message does, so a conversation inside one task cannot run without bound. An answer counts against nothing.

### 4.4 Custody is not debt

From admission the plane has the task.

- **At an agent's seat** the plane **hands** it at the door, and records the hand before the call. The runtime **takes** it, by a reply at the door or by any act on it. **That take moves custody, and lays no duty on the agent.** The runtime owes one thing: to show the task, or to give it back. A task taken at a door and not fetched by a pull within a line on the time it spends `taken` is taken back by the plane and handed again, as a new attempt: the reply `taken` ended the last one (§8.4, rule 4), so this is no repeat. Where the hand was a bell, no content left with it, so this is the door's, and it counts towards neither of the task's lines (§4.5). Where it was a push answered `taken`, the content left with it, and this counts as a showing whose turn ended unfinished (§4.5).
- **At any other seat** there is no door. The task is told to each holder, and it is taken only by a holder's own act. That act is a taking on.
- **A turn that showed the task and ran to its end has seen it through:** the turn fetched the task, and its cursor shows that the task was shown (§7). Unless the agent did something about the task in that turn, the runtime completes it, and the ending says `by: attention`.
- **The seat owes only by its own act.** A task is **taken on** by the first act of an agent on it, other than one that ends its part (an `answer`, a `refuse`, a `release` or a completion report): a message about it, a report on it, or its own take at a seat that parties hold. These three, and no others: a signal takes nothing on, and nor does a take at an agent's own seat. From then the task is open in the seat's name until it ends, and attention no longer completes it.

A `promise` is taken on from the start. So is an assignment under a role that says `assigns: at-once`: the duty exists at once, because the holder agreed to that term when it took the seat. Custody still moves only by its take.

### 4.5 Endings, positions and milestones

A task ends exactly once, and the party it is owed to is told which way.

| Ending | Ended by | Detail |
|---|---|---|
| `completed` | its custodian | `by: attention`, `answer` or `report` |
| `refused` | the seat addressed | with a reason of one class: `declined`, `failed`, `gone` |
| `canceled` | the party it is owed to, or a party with the power | work done is not undone |
| `expired` | the clock | its deadline passed |

A task is completed by one of three acts of its custodian: an `answer`; a `report` of kind `completion`; or `attend`, which a runtime makes when a turn that showed the task has run to its end. At a seat that parties hold, only a holder that has taken a task may refuse it. At an agent's seat the runtime refuses by its door's reply or by an act, which lands the take first (§8.4, rule 3).

Where a rule requires a witness, a completion is gated, and the task reads `unverified` until the record exists. A completion after the ending is recorded as evidence and counts for nothing. A kind may declare a grace: the task then stays open for that long after its deadline, for a completion that a witness confirms was made in time.

A task's **position** is a view: `gated` (read of a task that waits at a cap of its address, §6.7; a send that waits at its gate, §5, has no task yet, and its author reads the same word of the act); `waiting` (the plane has it, whether or not the seat had taken it on before); `taken` (a holder has it in hand, and nothing is owed yet); `working` (a holder has it, and the seat has taken it on); `closed`. Two more are read off other facts: `input-required`, while a question is open; and `set aside`, after the plane has taken the task back at one of two lines. The first counts **showings** in a row: those since the last showing whose turn finished for the task, each counted once its turn has ended unfinished, and never while it is open. It is read at each pull and at each push showing. A showing is a turn that fetched the task by a pull (§4.6), or, where the content left with a push, a push answered `taken` that was never fetched (§4.4) or a push that got no answer (§8.4, rule 2). A push showing has no turn: it counts as one whose turn ended unfinished, when it is charged, and a later showing whose turn finished clears it as it clears any. A turn finished for the task when the registration that pulled it, at that incarnation, ended it by `attend` (§4.6), or made an act on the task while the turn was open: `answer`, `refuse`, `release`, a report, or a message about it. An act of anyone else, or of a later incarnation, finishes no turn; one act finishes every turn of that registration then open that fetched the task. So a turn that works a task the seat has taken on, and is ended by `attend`, has finished, though it wrote nothing about the task. Its line is 3, by default, and the task is not shown a fourth time. The second counts the task's `release`s, by which a runtime gives a task back as no fault of the task. Its line is 12, by default. A release costs nothing against the first line. A turn that finished counts towards neither, so a task that is worked in many turns is never set aside for that. The deadline stands over both. A task that is set aside stays with the plane and is not handed again by itself: its sender and the scope's owner are told, a party with the power may offer it again by `assign`, which is a **redrive**, and otherwise it expires at its deadline. A redrive starts both of the task's counts again, and the ledger keeps how often the task was redriven, so a rule may set a line on that.

Each custody keeps the first time the task was **handed**, **taken** and **shown**: its milestones. What a runtime cannot evidence reads `unknown`.

### 4.6 Heads and cursors

Each seat has a **head**: a counter that advances in the step that records anything served to it. A registration reports two **cursors** against the heads of the seats it covers: taken through, and shown through. A cursor is the space's generation and a position on a seat's head. They are signals. An ending, a joined message and an offer are evidenced as shown when the second cursor passes them. A post is evidenced when it passes the post's revision. A sender is told only whether what it sent was taken and shown. What a seat has been shown is the furthest that any registration at it has reported.

A runtime **pulls** what it will show as a turn opens: it names the turn, and the tasks it fetches among those it holds in custody at the seat. A pull that names a task that its registration does not hold there is refused whole, so no turn fetches nothing. A pull that names no task, an empty list included, is refused. A pull is a signal: it lands no take and takes nothing on, and its place in the order is the revision it saw. For each task it names, the plane keeps one showing for each turn, and only where the runtime holds the task in custody, for the line of showings (§4.5). A task that is held and not fetched is not shown. A turn's name belongs to the registration that pulls it, at its incarnation (§3.3), as an id belongs to its author (§9, clause 3): at a seat that parties hold, the puller's registration of the agent's seat that holds it. A turn whose registration ends or starts again has ended unfinished: only that registration may end the turn by `attend`, or name it on a send (§10), and a pull that names a turn that has ended is refused. A turn that its runtime has not ended by `attend` within a stated time, one hour by default, ends unfinished, and its name is then refused. A runtime must end each turn by `attend`, naming the turn (§7). A turn that its runtime did not end by `attend`, and in which it made no act on a task, did not finish: for that task it counts as a crash does. Fetched and shown differ. A showing, which the line counts, is a fetch by a pull; the milestone `shown`, and what a sender is told, stay with the cursor, which is reported after the showing.

### 4.7 To more than one

A send opens one task at each address it names. A send to a selection names an explicit list of seats, each once, and the entry records its digest. It is applied as exactly that list: the plane resolves no description of whom to reach, and keeps no list of a runtime's instances. Against the rate and the burst it counts once for each address, so with the defaults a send to more than ten addresses is refused by the burst (§6.7). A list that a runtime gave in answer to a message is cited by reference (§4.3). A member whose agent has retired since at its key answers `gone` at its door (§8.4, rule 2). A seat is one address, so a send to a seat is a plain send: one task, owed to the seat, taken by one of its holders. Two parameters, set apart, cover the rest.

- **`copies`** is how many tasks an address is given: 1 by default. A number above 1, at a seat, opens that many copies there. One principal holds, or has held to its end, at most one copy of what was said at one seat, however its take lands: a principal that released its copy may take another, and one whose copy ended while it held it, refused or otherwise, may not. A send for more copies than the seat has places is refused.
- **A line** is how a set of copies closes. In this version it is one of five named closing rules: `one`, `k_of_n(k)`, `majority`, `all`, and `none`, which closes on no number, so that the set always runs to its deadline. What a line counts is the copies that ended `completed`, each for a distinct principal among the copies at one seat, and the copies at different addresses each on its own, or for an ask the answers of the kind that counts. `majority` is more than half of the copies, or, for an ask, of the expected set. A line whose number is above the copies, or above the expected set, is refused, as a line over a single copy is. Without a line, each copy ends by itself, and the sender is told each ending, folded into one notice. With one, the plane holds one more task for the set, as it does for an ask, and the set's deadline is the deadline of every copy. Each copy is then owed to the plane, which holds the set: its ending is served to the set's tally, and counts only before the close. Only the root is canceled, by its sender (below). The plane closes the set once, and the sender is then told one ending, the set's, with its tally, and never the copies' endings apart. `rest` says what the close does to copies that are still open: `cancel`, which is the default, ends them, and `detach` leaves each to an ending of its own, by its custodian or at that same deadline. So a copy may outlive the close, and never the set's deadline. `reveal` says what is shown before the close: `open`, `sealed`, or the tally alone. A line over a single copy is refused.

| A set ends | When | Its default applies |
|---|---|---|
| `completed` | its line is crossed; or its stop kind reaches its number, and its tally then says `stopped` | no |
| `refused`, with the reason `failed` | every copy has ended and the line was not crossed. Under `none` this never happens: the set runs to its deadline | yes |
| `expired` | its deadline passes | yes |
| `canceled` | its sender cancels the root | no |

The default says what follows for an act gated `--after` the set's close (§5). The act passes when the set completes. When the set ends `refused` or `expired`, `proceed` lets it pass, `stop` ends it, and `escalate` puts the same ask to the next party of the ask's escalation, as its whole expected set, with the same length of deadline, and the act waits on that ask. A set of copies has no escalation, and its `escalate` reads as `stop`. Where `proceed` does not apply, the default is `stop`. A set on which no act waits has nothing for its default to do: its sender is told its ending, as for any set.

| | No line | A line |
|---|---|---|
| **no copies** | `post`: one message, read by revision | `ask`: every member is told, any member may answer, and a rule closes it |
| **several copies at a seat** | two reviewers of a team of five, each answerable for its own | the first witnessed fix of three attempts; two of five quotes |
| **one copy at each address** | `send` to a selection, frozen by digest, planned and then applied | a round whose parts are work, closed when enough are done |

An `ask` adds three things, and may add a fourth: the **expected set**, frozen at admission, to which the asker may add until the close; the kind of answer that counts; a kind that stops it, with a number; and an **escalation**, an ordered list of parties. An answer is made under the member's seat in the expected set, and not under a custody. It counts once for each principal. A later answer by the same principal replaces its earlier one until the close, under whichever member of the expected set it was made. So an ask's answers count once for each principal, whichever members it answers as, unlike a line over a selection. A completion, unlike an answer, is never replaced. After the close an answer is recorded as late and counts for nothing. An answer from outside the expected set is refused. `proceed` on silence applies only if enough of the expected set were shown the question, by their cursors: all of them, unless the ask states a smaller number.

A message with several copies is their **root**: `wait`, `cancel` and a redaction name the message, and act on every copy.

## 5. Waiting, and time

**Every act and every fact is in effect from a start until an end, and each is a time or a condition over the record.**

An act that must wait is **gated**: recorded as an entry, and not in effect. It waits because a rule says so, or because its author said so: `--not-before <time>`, `--after <condition>`, or `--plan`, which waits for the author's own `--apply` of the same digest. A plan changes nothing, and its answer holds its digest and the epoch it was made against. For a send it also holds how many tasks it would open, and the selection's digest; for a change to a rule, what would be added, changed and removed, which changes tighten, what they touch, and the notice each needs. Each address and each check is decided when the plan passes, not when it is made. A selection is frozen by its digest, so a plan's pass opens exactly the tasks it counted, some of them perhaps gated (§6.7), or the act ends. The entry says what it waits for and when it expires: at the time its author stated, or else at the deadline its author stated, or else after 24 hours. Where a gate is a queue, what waits passes in the order of its revisions, unless the owner has declared another order. Until it passes, only its author and those whose record would let it pass can see it. Acts that wait on one another pass in one step.

When the condition holds, the act **passes**. At the pass the plane must read again: the state the act names; the capacity it was made in, at the generation it named; any clause suspended since; and every measure, but not a send's turn, which its admission read: the parent and the budget's draw that it fixed stand (§10). If one fails, the act ends and its author is told, save that a task past the cap of unattended tasks at its address, or its principal's share of it, is gated there, as at admission (§6.7). `revoke` may name a gated act. Every ending of a gated act that is not a pass, a refusal at its pass, its expiry or a revoke, its author's own included, tells its author.

A fact ends at the first of its ends: a **deadline**; a **lease**; a **term**; the end of its **source**; or a condition. One parameter says who may move each: a term, whoever conferred it and nobody else; a lease, the holder, by what its declaration says breaks the silence; a deadline, the party owed, by `amend`. Silence counts only while the plane could have admitted a renewal. An **interruption** is a time in which the plane could admit nothing for the space. Deadlines and terms are times, and run through it. After it, every lease that had not run out before it starts its whole silence again, and so does a turn's time (§4.6). A hand outstanding at a door when an interruption began is the door's, whatever followed it, and counts towards neither of the task's lines (§8.4, rule 2). One that had run out has ended at its time, whether or not the end was yet recorded.

One pause exists, and no general one: the question of §4.3. If the time to reply passes with no reply, the custodian is told, the clock runs again from that time, and the custodian may refuse the task, with the reason `failed` and the detail that its question went unanswered.

## 6. Rules

### 6.1 Norms, layers and epochs

A **norm** has these parts: who is bound, to whom it is owed, a modal (`must`, `must_not`, `may`, `can`), an aim, when it applies, by when, a witness, an effect, and parameters. A rule is a norm declared at a layer. A commitment is a norm that a party makes for itself.

Rules sit in four **layers**, and a layer is defined by who writes it. The **grammar** is this specification, and ships with the plane. A **charter** is what the owner of a scope writes for it. **Conventions** are what a group adopts for its own members. And each party has its own commitments. Four laws hold between the layers.

1. **Validity.** A fact is valid only if the act that made it was empowered by a rule in a slower layer. The chain ends at the root credential of the installation, which is installed and not derived.
2. **Narrowing.** A faster layer may narrow what a slower one leaves open, and never widen it. The same law runs sideways: whatever one party passes to another, a power, a read grade, a budget, a footprint, a deadline, can only be narrower than what it has. A declared `may` is a floor: a faster layer cannot narrow it away.
3. **Pace.** Every change to a rule is prospective, and starts a new **epoch** of its scope's rulebook. An epoch records who applied it, the digest of the plan it applied, and the commit its author states the change came from, or that it states none. Every act is stamped with the epochs in force, and decided under them (§9, clause 11). A registration records the epoch that its principal accepted, and no consequence falls under an epoch that the party's registration had not loaded.
4. **Reach.** A rule states ends and bounds. It never names a single agent, and it never names a method.

A **scope** with a rulebook is an installation, a space, a compartment or an enactment, and scopes nest. Each has one built-in role, `owner`, whose seat carries whatever no rule and no other seat has given to somebody else.

### 6.2 Conditions and lines

A **condition** may read three things and no others: the fields of the act; the fields of the facts the act names; and measures. It reads the clock as the time of the entry, and as a time of day in a declared zone. A condition is an expression in CEL. It must be type-checked when its clause is declared, and evaluated in process: it always terminates, and it makes no outside call.

A **line** is a threshold on a measure. At admission a line has one of three effects: `refuse`; `gate`, which is a queue; or `log`. By the clock it has one of the plane's reactions (§8.2). A limit, a guard, a cap, a seat's places, a closing rule, an objective's target and the two thresholds that set a task aside are each a line. A line may also be a threshold on a count that a signal moves, as the count of showings is (§1.3): the reaction that follows is an entry like any other.

A duty carries a deadline and a **consequence**, declared in advance. A consequence falls on a scope, and never on one agent: where an objective binds a group, what follows a miss narrows what is admissible in that scope, or asks its owner.

### 6.3 Distinct parties

`distinct_from` is a constraint between two labels or roles. It compares principals, over everyone who held custody of the thing or filed a report on it, and over whatever was opened under it. The message that opened a task is no evidence about it, so the party a task is owed to may witness it. It is applied both ways: a record is refused if its witness's principal has held the thing or reported on it; and while the thing is open, a record already made stops counting in the step in which its witness's principal does either. Once the thing has ended, what counted has counted, because a closed task never changes. A witness's own records about a thing are no evidence against it. "The witness is never the performer" is the built-in case. An act made under a grant to act in the grantor's name is made for her, and its entry records both: so, where a rule asks for a witness distinct from an act's author, the grantor is not distinct from the party that acts in her name. A grant of another power, such as the power to witness, makes nobody's act its grantor's. A rule that wants the grantor's own yes says so, and names the grantor as the witness.

### 6.4 Judged records

A record may state a **belief**: a number from 0 to 1 that a declared statement holds of one exact state. A record by a person or a program states 0 or 1. A kind of record whose belief may lie between is declared `judged`: its description is the statement, and it carries at least one planted case for each side. A judged record carries `over`, the state's digest; `belief`; and `by`, what answered and its version. The plane never asks for one, and never reads the state. A party that holds the judging role makes it, through admission, like any record.

A clause whose condition reads a judged kind, directly or through a measure, keeps four rules. Each must be checked when the clause is declared.

1. **It only narrows.** Its effect is `gate`, `log`, or an objective's consequence, and its aim is an act that says something: one that leaves a message or a report. It never gates a `take`, a `hand`, an `assign`, a `grant`, a `rule` or an `open`: those confer, and nothing is conferred on a belief. No power, eligibility, `lands`, audience, order, closing rule or `refuse` reads a judged kind, and no kind or field is assigned from one.
2. **It starts in `log`.** It names the **answerers** it `accepts`: an answerer is what produced a belief, a model at a version or a program, as the record's `by` names it. Each has its own **floor**, the belief at or above which its record counts, because a floor does not travel from one answerer to another. A **planted case** is a state whose right answer was fixed when the kind was declared. An amendment raises the clause to `enforce` only when, for each of them and for each planted case, a record lies on the expected side of that floor.
3. **Silence is declared.** The judging role owes a record within `wait`. When that ends with none, the plane applies `on_silence`, as its own entry. `stop` ends the act. `escalate` tells the party that the judging role's `vacant` names, and waits once more, for the same time: if that ends with no record, the act ends. `proceed` lets the act pass, and records a breach, `unjudged`. The gate's condition is the record, or under `proceed` the end of the wait.
4. **Its readers are named.** The judging role reads what it judges (§10). Those the clause binds are shown that it does. A judged clause never gates a sealed answer.

A record counts for an act only if its witness's principal is not the act's author (§6.3). One record at or above its floor, from any answerer that the clause accepts, opens the gate. A record below its floor opens nothing: the act stays gated until a record at or above the floor exists, a person settles it, or the act expires, and its author is told of the record. A person with the power may record over the same state with a reason, and that record **settles** it: it counts in place of every judge's. For one witness, one state and one version of an answerer there is one record: a second is refused unless it states the same belief, under whatever id (§9, clause 3). A new version of the answerer may record anew, and the later record counts.

| Parameter | Default |
|---|---|
| `accepts`, with a `floor` for each answerer | none: the clause states them |
| `wait` | 60 s |
| `on_silence` | `stop` |
| `vacant`, on the judging role | the scope's owner |
| rollout when declared | `log` |

Where every belief is 0 or 1, a judged gate is a gate that waits on a witness's record, and the system is the system of this specification without this section.

### 6.5 What a clause may be, and who may read it

- **A clause is shown before it binds.** The plane must return, to any party, the clauses that bind it now, in its role's terms. A principal that the authorization seam admits to a space may read, before it registers, the clauses that would bind the role it is about to take, and the duties and powers of a seat before it takes that seat. It may read nothing else of the space.
- **A confidential clause may only refuse.** A clause may be declared confidential. Those it binds are shown that it exists, at the grade of existence, and that it refused them, and never what it says: its refusal carries a code and the clause's name, and no fix but to ask the scope's owner. It must not gate, and no consequence, measure or line may rest on it, the count of its refusals included, which is kept as every refusal's is (§1.1). It may be in `log`.
- **A clause in `log` stops nothing.** Every clause has a rollout state for each scope: `off`, in which it is declared and does nothing; `log`, in which a breach is recorded for the rule's author and nothing is stopped; `warn`, which is `log` with the actor also told, in the output of its act; `freeze`, in which the breaches that exist when it begins are recorded as a baseline, and only a new one is refused; and `enforce`.

### 6.6 Declared names

A **declared name** is an adopter's word that specialises one closed kind: a role, a kind of message, of report or of record, a measure, a meter, a type of resource, a list of values. A name must be declared before it is used: an act that names an undeclared one is refused (§8.1).

When a kind or a field is declared, the plan of that declaration must list what reads each field: the rules, measures, orders and views that read it. The plane computes that list, from what the ledger holds and from what the same plan declares, so a field and the first rule that reads it may be declared together. A field that nothing reads is reported `unread`. A field that a gate reads must state what binds it to the content: an effector that acts on the field; a witness's record over the field and the content together (§6.4); or nothing, and the plan then says that the gate rests on its author's word alone.

A kind may gain a required field at a new epoch. Acts made earlier are decided under their own epoch, and a measure that groups by the field must say how it treats its absence.

### 6.7 The default guards

The grammar carries a line for each guard but the spend on wakes, so that those guards hold with nothing declared. An owner's limit sets another value, for all sends or for one kind, under a ceiling that the grammar publishes beside the default. Guards count principals, but for the budget for a pair, which counts the seat acted as and the party sent to, and the repeats guard, which counts seats. Where the charter names an attribute of identity (§10), the guards that count what one principal sends, which are the rate and the burst, and the shares, count in that principal's place the principal together with the value that the identity seam asserts for the act: each value asserted for one principal is counted on its own, and two principals for which the seam asserts the same value are still counted apart. A principal for which the seam asserts no value, an empty one included, counts as itself. A task counts, until it ends, as the act that opened it was counted, and a wake as the send that asked for it, or whose arrival owed it. A message counts against the rate, the burst and the budget for a pair when its act is admitted, gated or not, and an answer counts against none of them. The budget for a pair counts the seat acted as and the party sent to, and no principal or value: both are known at every send. A loop that one side spreads over many seats has a budget for each pair of seats; what bounds it is that side's rate and burst, which count each address of a selection, and, for its sends made in turns, the guard on hops (§10).

| Guard | What it bounds | Default |
|---|---|---|
| hops | how deep a chain of sends may go, by the parent of each send, the task its turn fetched (§10) | 4 |
| rate and burst | the messages one principal says: each act that leaves a message but an `answer`, a joined message included, once for each party it reaches: each address of a selection, each copy, and each member of an ask's expected set, a member added later when it is added; a post once. A plan is counted when it is made, as any gated act is when it is admitted, and read again at its pass, not counted again. Past either line the act is refused. With the defaults, a send to more than ten addresses is therefore refused by the burst, and to more than thirty in an hour by the rate: a wide send, such as a notice to a fleet, needs an owner's limit for its kind in the charter | 30 an hour; 10 a minute |
| repeats | a message that says the same about the same thing as one sent within the window, from the same seat to the same address, while that one is still unattended. A message counts for the repeats guard while it waits at its gate, or while its task is unattended. Past it the send is refused. It stops a mechanical resend, and nothing else | a window of 24 hours |
| a budget for a pair | exchanges between two parties, the seat an act is made as, never a capacity it names, and the party it is sent to, in either direction, joined messages included: a send to a selection counts once for each address, and an ask once, with the party it is to. An answer never counts. Past it a send is refused | 20 in 24 hours |
| open tasks | what one address may have gated or unattended, counting each task that a send opens there: each copy, and each address of a selection. A task is **unattended** while it is open and has started, no turn has yet shown it and run to its end, and the seat has not taken it on. Past the cap of unattended tasks, or a principal's share of it, a new task is `gated` (§4.5), and past the cap of gated tasks, or a principal's share of it, the send is refused whole. A gated task starts, in the order of its opening, when its address is below the cap and its principal below its share: one held at a full share holds back no other principal's. Each principal has a share of each cap | 100 gated; 20 unattended |
| selections | how many seats one selection may name. Past it the send is refused whole | 10,000 |
| showings | how many turns may be shown a task and end with nothing about it, before it is set aside (§4.5) | 3 |
| releases | how often a task may be given back by `release`, before it is set aside (§4.5) | 12 |
| turns | how long a turn may stay open without `attend` before it ends unfinished (§4.6) | 1 hour |
| taken, not fetched | how long a task taken at a door may go unfetched before the plane takes it back (§4.4) | 24 hours |
| wakes | how often a sleeping agent is started. Arrivals close together fold into one wake. Each principal has a share | 12 a day; a fold of 15 minutes |
| spend on wakes | the estimated cost of a wake, on the meters `money` and `tokens`: for each send, and for each space in a day. The estimate is the price that the receiver's card states, and every output shows it as the card's word. Past the line a send keeps its message and loses its wake, which is `deferred` | no line until an owner sets one; the measure is kept from the first act |

A principal's **share** of a cap is the part of it that its sends may fill: one half, unless the owner sets another. Where the charter names an attribute, each value asserted for one principal, and the principal itself where none is, has a share of its own, and only the cap itself bounds them together.

## 7. The acts

The acts are a closed set. Most perform one cell of this grid, on a hold or on a task.

| | By its holder | By the party it is owed to | By an authority |
|---|---|---|---|
| **begin** | `take`; `hand` to a successor | `send`; `ask`; `promise` | `assign` |
| **change what was declared** | propose an `amend` | `amend`: at once when it asks less of the custodian (a later deadline, or a typed field moved the way its kind declares asks less), as an offer when it asks more | |
| **end** | `release`; `refuse`; and the completions, `answer`, a completion `report`, and `attend` | `cancel` | `revoke`, with its ground |

Beside the grid: `answer` and `post` leave a message, `report` a report, `witness` a record. `attend` is the act a runtime makes when a turn has run to its end. It names the turn: it completes `by: attention` each task that the turn fetched, that the cursor shows was shown (§4.6), and that the seat has not taken on, and it ends the turn for the count of showings (§4.5, §4.6). `apply` confirms a plan of its author's own. `assign` also offers again a task that was set aside, which is a redrive (§4.5). `watch` leaves a subscription. `rule`, `grant` and `open` change the rules and who is empowered. `redact` removes content and leaves the entry: it is made by the content's author, or by a party with the power. Five signals complete the set: a heartbeat, progress, a cursor, a pull and a wait.

Every write carries an id (§9, clause 3). Every act that moves a fact carries the generation it read. Every wait has a deadline.

## 8. The machine

### 8.1 Admit

For an act by principal `p`, as seat `a`, in capacity `c`:

1. **Authenticate.** The identity seam returns `p`.
2. **Look up the id.** If `p`, as `a`, has an entry under this id with the same digest, return its recorded outcome, and what has become of it since: a gated act may have passed. If the digest differs, refuse, and return the entry that was recorded under that id. Nothing else is asked first, the author's own hold included: a `release` whose reply was lost has ended the hold it was made under, and its retry must still be answered.
3. **Resolve and complete.** `p` must attend `a`, or the act is the `take` that makes it so. Stamp provenance, defaults, the epochs in force and the default audience. The authorization seam is asked here, and the entry records how old its answer is.
4. **Apply what is due.** For every fact the act names, the author's own chain of holds included, and for every hold that covers a place the act would take, record first any end that has passed and any start whose time has come.
5. **Decide.** The capacity must be a live hold or grant of `a`. Each generation the act names must be current. A power must exist for an act that needs one. A synopsis that the kind requires must be present and well formed (§1.2). Then the norms that match, slowest layer first, and each line gives `refuse`, `gate` or `log`. If any refuses, the act is refused. Otherwise, if any gates, the act is gated, and waits for all of them. A breach in `log` is recorded only where the act is admitted or gated. A take is decided the same way however it lands: by a reply at a door, by an explicit `take`, or by an act on a task that was handed.
6. **Commit.** In one serialisable step: the entry, the facts, the measures and the heads. Answer `ok` only when the entry will survive a failover.

Serving and audit are not steps of admission. They follow the ledger by cursor and never fail an act.

**A refusal** carries a code, the rule and the fix. The word `refused` names both an act that admission did not admit and a task that its addressee declined, so every output must say who refused: the plane, with the rule, or the addressee, with its reason. Where a lookup missed, an address that does not exist (a seat of a role that is not declared: every key of a declared role exists, §3.1, so a mistyped key is no miss, and its task waits there until its deadline), a name that is not declared, a capacity that is not held, a generation that has moved, the refusal must also carry the nearest valid values. They are found by **canonical form**, which is the name in lower case with its separators and plural endings removed, and by edit distance, with no model, and only among what the reader may see. The plane proposes, and never picks. A refusal under a confidential clause carries less (§6.5).

### 8.2 React

The courier is the plane's one actor in time. It is level-triggered: for each condition that holds and whose reaction is not yet recorded, it performs the reaction through admission, with an id derived from the kind of reaction, the fact it acts on and that fact's generation, and from its count where a reaction repeats without moving the generation, as a second hand does. So two couriers at once do no harm. Its reactions are a closed sum: hand a task at a door, or wake what runs at it; let a gated act pass; end a fact at its deadline, its lease, its term or the end of its source; close a set whose line is met; take a task back, and set it aside where its lines say so; apply a default that was declared in advance; record a breach; change a status; reveal. Each is the plane's own entry, and records when it was due. A reaction on a fact that an act names is committed in that act's step. Reactions are limited in rate for each space, and when over the limit they are late and never dropped.

### 8.3 Project

Every read is a projection as of one revision: the facts whose `parties` or `audience` include the reader, each at the reader's grade. A **reader** is a principal, reading as a seat it attends and in any capacity it names. A fact is seen at one of three **grades**: *existence*, that it exists; its *envelope*; or its *content*. A fact's stakeholders, the parties that its envelope names, always see its envelope. A derived index, which holds a fact's envelope and its synopsis, is never served directly: each hit is read again through the projection. A take changes what a reader sees only through what the role carries, through `listed`, and through the facts that name the seat itself as a party.

### 8.4 The door

The plane makes two calls at a door, `hand` and `wake`, and a runtime makes none back: it reads, acts and signals through the plane's public interface, as any party does.

1. The plane records `handed` and then calls the door. A **bell**, a hand that carries no content, names the hand, the task, its address with its key, the attempt, and the time by which a reply counts. It carries nothing that was said: the runtime reads that with its own credential.
2. The door replies `taken`, `refused` or `gone`. `taken` says that the runtime has the task in hand, and moves custody to it (§4.4). A reply that is none of the three is no reply. `refused` ends the task as refused with the reason `declined`, and `gone` with the reason `gone`. `gone` says that the agent is retired at that door, at the key the hand named, and the plane hands nothing more at that key at that door, for as long as that registration lasts, across its new starts: that door no longer serves that key. It does not say that a runtime is down. A registration that only lapses leaves the task waiting at its seat. At a door that covers many keys, `gone` ends that task and says nothing of the registration or of any other key. Where another door serves the address, a door that said no to a task is not handed it again until the task is taken, and its no is kept until then. Neither reply ends the task until every live door that serves the address has said no. When a door that had not answered leaves, and every live door that remains has said no, a lone door included, the courier ends the task as a reply would. A door busy with another task has not been asked: the task waits for its hand there. It then ends with the reason `gone` if every door said `gone`, and `declined` otherwise. A `taken` from any door moves custody at once, so a later `taken` is a take refused (§3.3, rule 1), and a take clears the noes. When no live door serves the address, the task waits at its seat, as it does when a registration only lapses, until a door serves it again or its deadline passes. A reply after the time by which it counts is no reply. With no reply within the wait that the door's card states, 30 seconds by default and never more than a ceiling of five minutes that the grammar publishes beside it, the outcome is `unknown`, and a wake's call waits as long. A hand that carried no content says nothing about the task, whatever kept the reply away: it is the door's, and it counts towards neither of the task's lines (§4.5). A **push**, a hand that carries the task's content, is different. A push that could not be sent delivered nothing, and is the door's. A push that was sent and got no answer counts as a showing whose turn ended unfinished (§4.5), but only where the door replied to the hand that ended last before it at that door and to the hand that ended next after it. A hand ends with its reply, or when its wait runs out. A push with no hand ended before it at its door is not counted; one is counted only when the door replies to the hand that ended next after it, and never if that hand ran out. While a door fails for every task, its failures are the door's, and no task is counted. At a pool a push counts at most once for each task and **round of hands**: the hands of that task that one pass of the courier makes at the doors that serve its address. One cost follows, and is accepted: a task that breaks its receiver and stands alone at its door is never counted, and only its deadline ends it, while its door reads `unreached`. The next hand at that door may go, and a hand is repeated as rule 9 says.
3. Any act by the runtime on a task handed to it lands the take in the same step.
4. A hand is **outstanding** from its call until it ends (rule 2). One hand is outstanding for each key a door covers, in the order of the head (§4.6), and no more at once than the door's card states: one, by default, so that one hand is outstanding for each door. A door keeps the state of an **attempt**: for a bell, for each key it covers, since the endpoint is what failed; for a push, for each task, since a push fails for each task. An attempt counts the hands since the last reply, and keeps when the last went. One whose last hand ran out with no reply is not handed again until its next attempt falls due (rule 9), and meanwhile the door's hand goes to what else is due, so that one key or one task that fails never holds the door. A reply ends the attempt.
5. An ending is noticed at every door at which the task was handed.
6. A cursor is reported after the thing was shown, and never before.
7. A wake is owed only where a send asked for one, by its field `wake`, or where the receiver's card declares that arrivals wake it; and then only where the card says that the receiver may be woken, and the guard on wakes allows (§6.7). Quiet is the default: what asked for no wake waits for the agent's next turn. A wake never interrupts a turn. A notice that a subscription serves is an arrival, so a subscriber whose card declares that arrivals wake it is woken by one. That wake is decided when the courier, which serves notices as it follows the ledger (§8.1), serves the notice, as a reaction of its own (§8.2): it is recorded before its call, as every wake is, charged to the subscriber's own share, and reported on no act's receipt. The plane decides about a wake that a send owes when it admits the send, and the send's receipt reports the decision: `granted`; `folded`, into a wake already granted inside the fold; or `deferred`, to the agent's next turn, with the reason: the guard, the principal's share, the card, or the spend line. The wake itself follows, at the courier. The plane records a wake before it calls the door, as it records a hand. The call names the wake, the address, the attempt and the time by which a reply counts, and carries nothing that was said. The door answers `ok`, which says that a turn will run; any other answer is none. A wake that is granted is called at least once, however late the courier is (§8.2). A wake with no answer is called again on the door's schedule of retries (rule 9), until the fold in which it was granted ends, counted from the grant. A fold that had not ended when an interruption began starts again after it, as a lease's silence does (§5). It is one wake of the guard however often it is called.
8. A door whose last hand went unanswered reads **unreached** until it next replies. `unreached` is read off the door's hands, as `input-required` is read off a question. Its registrant is told when it begins. It ends nothing: what waits stays at the seat, and the registration's presence is still its own (§3.2).
9. An attempt whose last hand ran out with no reply is handed again on the door's schedule of retries: one minute after the wait ran out, doubling at each attempt, to at most an hour apart, unless the door's card states another schedule. A bell may always be repeated, since it carries nothing. A push is repeated only where the door's card says that a repeated hand is safe; otherwise the task waits at its seat, not handed again at that door, until its deadline. A hand may go earlier than its schedule, at a random time below it, and later only as §8.2 lets any reaction be late. A reply starts the schedule again.

## 9. The contract

Twelve clauses. An implementation must keep each.

1. **The unit.** A ledger is one space's, or the installation's own (§1.1).
2. **The admitting step** is serialisable within a space, stamps one clock, records what is due before it decides, commits in revision order with no gap a reader can see, and answers `ok` only when the entry is durable through failover (§8.1).
3. **The id** is scoped to its author, which is the principal and the seat it named, and bound to the act's digest. It is looked up before anything else is asked, the author's own hold included. Another digest under it is refused, and the refusal returns the entry that was recorded. Only an admitted or a gated act is remembered. An author that retries may not repeat its own words, so the default id must never be derived from the content alone: a client makes the id before it sends, and when a write gets no answer it must hand its author the id and the literal retry. An id is for ever: a task retired from storage leaves its id and its ending.
4. **Generations and tokens.** A fact's generation moves only as §1.2 says. A token is the space's generation and, where the hold it is shown under was of one place when it began, the revision of the latest take among the chain's holds of one place; otherwise it is the generation marked as ordering nothing (§3.3, rule 3). A lapsed place is free after its stated delay. A restore, or a failover that lost entries, advances the space's generation. Every hold made under an earlier generation has then ended, and must be taken again by a party that is still eligible. Every older token and cursor is refused, with a brief to its holder: by the plane at once, and by a resource once it has seen a token of the new generation. What was in hand returns to its seat. A restore can lose acts that were answered `ok`, so the brief names the last bookmark that survived, and an author makes again, under their ids, the acts it made after it. An ending served after that bookmark, or a gated act's pass, is lost with the rest: its task is open again, or the act waits again, and either may end otherwise. A hold that a restore ended has lapsed, so its place keeps its `delay`. An act that is made again and names a fact the restore lost is refused with the brief: its author first makes again the act that made that fact.
5. **A gated act at its pass** is decided under its own epoch and read again as §5 says.
6. **Time, outages and the courier.** Silence counts only while a renewal could have been admitted. A holder's own renewal, release and refusal never wait on the authorization seam. Reactions are as §8.2 says. The endings of one wide send fold into one notice.
7. **Signals** take no revision, and neither does a refusal (§1.1, §1.3).
8. **The door** behaves as §8.4 says. A brief includes what ended since the last shown cursor, what was said about what is open, and what the seat is owed. Nothing on a reply path is gated by the cap on what an address has open: an answer, a joined message, the notice of an ending.
9. **Steps and cascades.** An act and the reactions on the facts it names are one step. A wide send, a close that cancels copies and a cascade of endings are separate steps, each idempotent, which the courier resumes. A fact whose source has ended confers nothing, whether or not the cascade has reached it.
10. **Storage life.** Entries are kept from a stated horizon, and a read below it gets one refusal and a brief. A kind declares how long its evidence is kept. `redact` is an act, and a legal hold waives retirement. The store never ends a fact by itself. An entry records everything the plane decided, so a replay applies outcomes and never decides again.
11. **Change.** The grammar has an epoch in the ledger. An amendment's notice period is the old epoch's sunset: until it ends, the old epoch decides acts on commitments made under it. A kind may gain a required field at a new epoch (§6.6).
12. **Boundaries.** A fact lives in one home space. A party of another space, or of another organisation's plane, takes part as a guest address. Only the home record ends a task. No task, hold or gate spans two ledgers. For an effect outside the ledger, a send to an address whose door performs the effect is the strong form, and a check before the effect is the weak one. An act is made when it is admitted.

## 10. Security

**The principal is the unit.** Eligibility for an agent's seat is by principal (§3.2). `distinct_from` compares principals (§6.3). Limits count principals, or, for the rate, the burst and the shares, a principal together with the value of an attribute the adopter names (§6.7), and each principal has a share of an addressee's caps and wakes. The budget for a pair alone counts the seat acted as and the party sent to. The attribute is named once, in the space's charter, as a declared name. Its value is what the identity seam asserts for the act, and a principal for which the seam asserts none counts as itself. The principal stays in the count because a value alone says too little: were values counted alone, two principals for which the seam asserts the same value would be one, and either could spend the other's share. It is for the guards alone: eligibility, `distinct_from` and `revoke` still compare principals, because one principal that can assert any value is one actor. So the runs of one principal never witness one another's work. `revoke` may name a principal, and an entry: it ends that principal's registrations, grants and gated acts, and with them its attendance at every seat; returns what it had in hand; counts it as **missing** in any open tally, which is a member that can no longer answer; and voids its records since that entry, for what is still open: a task that one of them closed stays closed (§6.3). A binding is its seat's, and stays unless the revoke names it. The principal may take nothing in that scope again until a party with the power restores it. An act that opens a task (a send, a send to a selection, a plan of one, an ask, a promise), made as a seat at which its registration has a turn open, says its turn, or says that it is under none (`turn: none`); with no turn open at that seat, it may say nothing. The task that a named turn fetched is its parent, and only the registration that pulled the turn, at its incarnation, may name it (§4.6). An act under no turn has no parent, as a person's send has none: it escapes the guard on hops and every budget above it. A send's turn is read when the send is admitted, and a plan's when the plan is made: that fixes its parent and draws its task's budget, the draw held as an allotment of the budget above while the send waits, and a pass reads neither again. What it said of its turn is a field of the act, so an owner's rule may read it (§6.2), and a charter may gate or refuse a send that claims no turn. What binds its principal, whatever it says, is the rate, the pair's budget, the repeats guard, and an owner's lines on a measure of what is spent at its seat or in its scope (§1.5). An act that opens a task meets this:

| The send | What follows |
|---|---|
| says nothing, its registration having no turn open at the seat it acts as | no parent, as a person's send |
| says nothing, its registration having a turn open at that seat | refused: the fix is to name the turn, or to say `turn: none` |
| says `turn: none` | no parent; what it said is a field of the act, which an owner's rule may read |
| says `turn: none` and names a parent | refused |
| names a parent and no turn | refused |
| names a turn that another registration, or an earlier incarnation, pulled | refused |
| names a turn that has ended, by `attend`, by its hour or by a new start | refused, as a pull is |
| names a turn that fetched one task | that task is its parent, whether or not its author still holds it |
| names a turn that fetched several, and none of them | refused |
| names a turn and one of the tasks it fetched | that task |
| names a turn and a task it did not fetch | refused |
| gives its task a budget | drawn on the nearest budget above it (§1.5): its parent, while its author holds it, and refused after; else the nearest task above with one; with none, bounded only by an owner's line on a measure |
| is gated, and its turn ends before it passes | it passes with the parent that its admission fixed, and its task carries the budget drawn then; if it ends without passing, the draw is released (§1.5, §5) |
| would pass the guard on hops | refused |

A joined message opens no task, and needs no turn (§4.3). A default that the plane applies is admitted as its author's act.

**The record proves itself.** Entries are chained by hash. The Signer holds the root signing key. It signs checkpoints into the audit export, and it **certifies**, for a stated time, each short-lived signing key. The plane signs with a short-lived key the receipt that is the output of every write, the requests it originates and its own card, and a client verifies the receipt, the root's certification of the key and the times. A party whose record lets a gated act pass reads that act's content, and the digest covers every part. Until the close, a sealed answer stands at the grade of existence for everyone but its author. Every string has a stated voice, the plane's, a rule-maker's or a party's, and the last two never appear in the plane's own.

## 11. Properties

A model of the kernel must hold these in every reachable state.

| | Property |
|---|---|
| P1 | **Capacity.** For every seat, the units of the live holds that cover it never exceed the places in force when the latest of them began. A take that renews a hold, or starts it again, begins nothing. A task has one custodian. One principal holds, or has held to its end, at most one copy of one message at one seat |
| P2 | **Nothing is lost.** Within one generation of the space, every open task is with the plane or with one custodian, and every task that is not open has exactly one ending |
| P3 | **Authority.** Every act that took effect had a live chain of holds, at the revision at which it took effect |
| P4 | **Endings.** Within one generation of the space, a task ends at most once, and a closed task never changes |
| P5 | **Waiting.** Within one generation of the space, a gated act takes effect at most once, only while its condition holds, and never after it expires |
| P6 | **Closing.** Within one generation of the space, a set closes at most once, counts each principal at most once at one seat, and counts nothing after the close. Under a line its sender is told one ending |
| P7 | **Identity.** The ledger holds at most one entry for each author and id, and a retry of an act whose entry it holds returns what was recorded. An act that a restore lost is made again under its id, as a new entry |
| P8 | **Order.** The pair of the space's generation and the revision never decreases, and nor does the time. No end is recorded before its time |
| P9 | **Projection.** A read returns only what its reader could see at that revision |
| P10 | **Fencing.** A resource that keeps the largest token it has seen never accepts a token of an earlier generation of the space than one it has seen, and never accepts a holder after it has accepted a later one, where each acted under a hold of one place when it began, through whatever chain of holds each acted. No take fixes a token of one place that is not larger than every one fixed before it |
| P11 | **No debt without an act.** No task is `working` unless an agent acted on it for the seat, or its author promised it, or it was assigned under a role that says `assigns: at-once` |
| P12 | **One record.** Whatever is owed is exactly one task. No message has a custodian, a position, a deadline or an ending |
| P13 | **Distinct.** While a thing is open, no record counts where its witness's principal held custody of the thing or filed a report on it, before the record or after. A witness's own records are no evidence against it |
| P14 | **Eligibility.** No hold exists whose holder was not eligible when it was taken |
| P15 | **Conferral.** A take changes a reader's projection only through what the role carries, through `listed`, and through the facts that name the seat itself |
| P16 | **Joining.** A joined message is shown to the task's other party, or is in its successor's brief, or the task ends first |
| P17 | **Narrowing.** In any one state, an act that the rulebook admits or gates without its judged clauses is never refused with them. No hold begins, and no audience widens, by a judged record |
| P18 | **Verdicts are inputs.** No outcome depends on a belief that is not in an earlier entry, so a replay asks no judge |
| P19 | **Budgets.** On each meter, no child is given more than the nearest budget above it had left when it was given. What a task's open children were given, with what was used under it, exceeds its budget only where an overrun is recorded |

And, under a courier that is fair:

| | Property |
|---|---|
| L1 | Within one generation of the space, every task ends, and the ending is served to the party it is owed to: for a copy under a line, the plane, to the set's tally (§4.7) |
| L2 | A gated act whose condition holds passes, or expires |
| L3 | A set whose line is met closes |
| L4 | A wake that is owed, and that the guard on wakes allows, is made |
| L5 | Two runtimes of one principal reach a state in which one holds the live incarnation and the other has stopped |

## 12. Words

Each word has one meaning in this text. Words that a section defines where it first uses them are not repeated here.

| Word | Meaning |
|---|---|
| **plane** | the machine this text specifies: the ledger, admission, the courier, the projection, doors and seams. It is also a party (§2) |
| **installation** | one deployment of the plane. It contains spaces, and has a rulebook and an `owner` seat of its own |
| **compartment** | a named scope inside a space, such as one repository or one book of work. It may hold a charter of its own, and it is where a type of resource is declared |
| **enactment** | one run of a protocol under one key, with its seats and the norms it puts in force |
| **protocol** | a named bundle of norms with roles as its parameters, declared as data |
| **rulebook** | everything declared for one scope, at every layer |
| **owner** | the holder of a scope's `owner` seat. The owner of the installation is its **operator** |
| **attends** | of a principal and a seat, §2's sense alone. The act `attend` is a runtime's end of a turn (§7), and a task is **unattended** (§6.7) until a turn has seen it through (§4.4) or the seat has taken it on |
| **seam** | where the plane calls the adopter's own systems. The *identity seam* authenticates a principal and asserts its attributes. The *authorization seam* says whether a principal may enter a space, and up to which grade it may read. The *audit seam* receives entries and refusals with their content left out. The *Signer* holds the root signing key, signs checkpoints and certifies short-lived signing keys (§10). The plane asks a seam a question only for what its own decisions need: who is acting, whether it may, and, where a liveness callout is configured, whether an address is live. What one party wants to know from another, it asks that party with a message |
| **credential** | what the adopter's identity system issues to a principal. A token is something else: what a holder shows at a resource (§3.3) |
| **card** | an agent's signed description of itself. It says, among other things, whether a repeated hand is safe, and whether its runtimes share state |
| **door** | how the plane reaches a runtime. Only a registration has one (§3.4) |
| **runtime** | whatever runs at an agent's seat: a durable engine, a session of a harness, or a person's channel |
| **turn** | one run of an agent's model, from what it is shown to the end of what it does |
| **footprint** | a region of one type of resource, such as the files under a path. A claim is a binding on one |
| **stakeholders** | the parties that a fact's envelope names. They always see its envelope |
| **audience** | the parties that may see a fact beyond its stakeholders, with a grade and a timing: as of now, or frozen at the revision that recorded it |
| **sealed** | of an answer: at the grade of existence for everyone but its author, until its set closes |
| **effector** | an address whose door performs an effect outside the ledger, once, under the id of the task it was sent |
| **witness** | a party whose record of an outcome is authoritative, under a power to witness that kind |
| **judge** | a witness whose record states a belief (§6.4). The plane is never a judge: what admission does is to decide (§8.1, step 5) |
| **objective** | a rule about an outcome over a window, with a measure and a consequence declared in advance |
| **power** | a norm whose modal is `can`: what makes an act that needs authority count. A party has one by holding a seat whose role carries it, or by a grant |
| **grant** | a power or a read grade that one party passes on to a named party. It only narrows, and it ends with its source |
| **subscription** | a standing request to be told of facts that match a filter, within the subscriber's own projection |
| **grade** | how much of a fact a reader sees: its existence, its envelope or its content (§8.3) |
| **tally** | the view over a set: its expected members, what was counted, and what was not |
| **wake** | to start whatever runs at an address, so that it takes a turn |
| **brief** | what a new holder is handed (§3.3, rule 5) |
| **bookmark** | what a reader holds in place of a revision (§1.1) |
| **rollout state** | whether a clause is `off`, or in `log`, `warn`, `freeze` or `enforce`, for each scope (§6.5) |
| **budget** | an allotment that acts draw down, and that is never passed on larger than it was: on a meter (§1.5), or on a count, as the line of the wake guard and of the pair guard (§6.7) |
| **offer** | what one party makes to another, and which moves nothing until it is taken: the plane's hand at a door, a holder's `hand` to a successor, a party's `assign` (§3.3, rule 1) |
| **consequence** | what a rule declared in advance to follow a missed duty or objective. It falls on a scope, and narrows what is admitted there (§6.2) |
| **collision** | a take that meets a live hold whose region overlaps its own, on a role with counted places |
| **legal hold** | an owner's instruction that named evidence be kept past the life its kind declares (§9, clause 10) |

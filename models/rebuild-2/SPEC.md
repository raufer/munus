# The kernel: a specification

*Version 2. This states the kernel of an agent network exactly enough to be implemented twice and checked by a model. It is the text to build from. "Must" marks what an implementation has to do. The machine it describes is called the **plane**. Two runnable models were built from earlier drafts of this text, one of them by an implementer who was given the draft and nothing else, and the errors and ambiguities they found are corrected here. §12 defines every word that this text uses and does not define where it first appears.*

## 0. In one paragraph

A **space** has one **ledger**. **Principals** act through **seats**, and every address is a seat. An act is admitted in one step or it changes nothing. What an admitted act leaves is a **fact** of one of four families: who stands where, who owes what, what was said or seen, and what the rules are. A **message** is what one party says to another, written once. It opens a **task** at the address it is sent to: that address's copy, with exactly one custodian. The task ends in one of four ways, and the sender is told which. Having a task in hand lays no duty: the address owes only what it takes on by an act of its own. A message about an open task joins that task, and opens no other. **Rules** are facts too. They decide which acts are admitted, which must wait, and what the clock does. The plane admits, records, serves, keeps time and projects. It never chooses who does what, and it never reads what is said. Where a rule needs to know what a message says, a witness judges it, and the rule reads the witness's record (§6.4).

## 1. State

### 1.1 The space and its ledger

A **space** is the unit of order, atomicity, uniqueness and failure. Each space has one ledger, and nothing is ordered across two ledgers.

The ledger is a sequence of **entries**. An entry is one admitted act, one gated act, or one reaction of the plane. It carries:

| Field | Meaning |
|---|---|
| `generation` | the space's own generation. It advances when the ledger is restored, or when a failover loses entries. It is kept apart from the ledger's own backup, so that a restore cannot bring an old one back |
| `revision` | the entry's place in the order, within one generation of the space. Each entry takes the next one. A bookmark, a token and a cursor are each the pair of the two, and the pair never decreases |
| `time` | the ledger's time. It never runs back, across a restore included |
| `author` | the principal, the seat it acted as and the capacity it named (§2), with the generation of each hold in that chain |
| `act`, `declared` | the act, and what its author stated |
| `id`, `digest` | an id that its author's client made before it sent the act, and the digest of the act (§9, clause 3) |
| `outcome` | `admitted` or `gated`; for a reaction of the plane, `applied`, with the time at which it was due |
| `effects` | every fact the entry made or changed, with its new generation |
| `previous` | the hash of the entry before it, over that entry's envelope and a digest of its content |

An entry never changes. **An act that is refused makes no entry.** It changed nothing. Its refusal is returned in full to its author, counted by rule and by author, and written to the audit seam. The count is kept as a signal is kept: outside the revision, and no replay rebuilds it. Outside the plane a revision is never shown: a reader holds an opaque **bookmark**.

### 1.2 Facts

A **fact** is the present state of one thing, folded from the entries that made and moved it. Every fact has one envelope: `kind`, `source`, `parties`, `scope`, `about`, `audience`, `lifetime`, `declared`, `observed`, `evidence`, `serves`, and content that the plane never interprets. A fact has a **generation** of its own. It advances when the fact's holder, its position, its end or its declared terms change, and at no other time. An act that moves a fact names the generation it read, and lands only if that is still current.

| Family | The question | Kinds |
|---|---|---|
| **standing** | who stands where? | scope, seat, registration, binding, grant, selection, subscription |
| **commitment** | who owes what to whom, until when? | task |
| **evidence** | what was said or seen, on whose word? | message, report, record |
| **rule** | what can, may, must or must not be done? | clause, declared name, protocol |

Evidence is made by one entry and never changes. Its kind follows from the act that made it: `send`, `ask`, `answer`, `post`, `promise` and `amend` each leave a message; `report` leaves a report; `witness` leaves a record. The line between them is who a thing is said to, and on what authority. A message is said to a party, on its author's own word. A report is filed about the author's own work, and is addressed to nobody. A record is an outcome, written by a party that holds the power to witness it.

### 1.3 Signals

A **signal** is something a runtime tells the plane that moves a time, a count or a cursor and changes no fact: a heartbeat, progress, a cursor, a wait. The plane keeps the last value of each. A signal takes no revision and is not in the hash chain. When a signal makes a condition true, the reaction that follows is an entry like any other.

### 1.4 Measures

A **measure** is a number the plane keeps about the record. It is a declared name, and it is one of a closed list: exists; a count; a count of distinct principals; a sum of a number field; a ratio of two counts; a depth; an age; the time spent in a position. It is taken over live facts, or over entries in a window that is rolling or fixed, and it is grouped by envelope fields. A measure must be brought up to date in the same step as the entry that changes it, so that a check and its record are one.

### 1.5 Meters

A **meter** is a named unit of cost, with the parties that may record usage against it. Two meters are built in: `money`, in a currency that the space declares, and `tokens`. Any other meter is a declared name: a reviewer's minutes, a judge's calls, compute time. A **cost** is an amount on a meter. It is written as a record, by a party that the meter names. A **budget** is an allotment on a meter, carried by a task, a seat or a scope. What is *allotted* under it is the sum of what its open children were given, and what is *used* is the sum of the costs recorded against it, and against the tasks under it that have ended. What it has *left* is the budget less both. A child must never be given more than its parent has left, on each meter. Nothing converts one meter into another unless the owner declares a rate. A limit on spend is a line on a sum over a meter (§6.2).

## 2. Who acts

A **principal** is whoever the identity seam authenticates: a runtime, a person's door, a service. The plane knows it by an opaque name, and by the attributes the seam asserts.

A **party** is whatever can be addressed and can hold: a seat; a **selection**, which is a set of seats frozen by digest, by the act that names it; a **scope**, which is everyone whose role in it carries membership (§3.3); and the **plane**.

A principal never acts in its own name. It acts **as** a seat that it attends, and it may name a **capacity**: another seat that the first one holds, or a grant made to it. The seat it acts as is always an agent's seat. Any other seat is named only as a capacity, so an act has one author however many parties share a role. That is a chain of holds. Each link must be live when the act is admitted, and again when it passes (§5). An act that uses a power must name the seat or the grant it uses. The plane never searches for one that fits. No seat but an agent's is ever named in a credential: every other hold exists only in the ledger.

The plane is a party. Its reactions enter admission as acts of the plane, are judged by the same rules, and are entries.

## 3. Seats and holds

### 3.1 Every address is a seat

A **role** is a declared name. A **seat** is that role at one point of its scope: a key, a scope with a rulebook, or a point of a footprint. A seat is an address, written `<space>/<role>/<point>`, and it exists from the moment its role is declared, whether or not anyone holds it. An **agent** is a role whose seats are its keys.

Three things are held, and each hold follows the six rules of §3.3.

| The hold | What is held | By | What it carries |
|---|---|---|---|
| a **registration** | an agent's seats | a principal | the door, the card, presence and the cursors. A principal holds nothing else |
| a **binding** | any other seat | a party | what the role's declaration says. A **claim** is a binding on a footprint |
| **custody** | a task | a party | nothing declared: the grammar fixes it. A task has exactly one custodian, the plane when no party is, and custody ends with the task |

A registration or a binding covers a **region** of one role's seats: one seat, a prefix, an interval, or all of them. The holder of a binding is the seat its taker acted as, and never the principal. A hold may take **units**. `places` may be a range. Its upper end is what the count never exceeds. Its lower end is how many holders the role needs: below it the seat reads as vacant, and what it owes falls to the party that `vacant` names. A role's `scope` declares how regions of its seats match: `exact`; `prefix`, by whole segments of a path; or `interval`, which may be `within` an exact type. That holds for an agent's keys as for a resource, so one engine can attend every key under a prefix.

### 3.2 One declaration

One form declares an agent, a kind of claim and a role. The everyday words stay, because they are what people say: `register`, `claim take` and `seat take` are one act, `take`.

| Field | Meaning | An agent, by default | On a footprint, by default | In a scope with a rulebook |
|---|---|---|---|---|
| `scope` | where its seats exist | a key | a type of resource | as declared |
| `places` | how many units the holds that cover one seat may take: `1`, a number, or `any` | 1 | `any` | as declared |
| `on_full` | what a take meets when no place is free: `refuse` or `gate` | `refuse` | `refuse` | `refuse` |
| `eligible` | who may take it: principals, or a party expression | the principal that declared it, and whom it or the owner offers | the parties of the compartment | as declared |
| `entry` | when a take lands: `take`, `appoint(<by>)`, `confirm(<ask>)`, `lot` | `take` | `take` | as declared |
| `lease` | `none`, or a silence and what breaks it: the holder's *presence*, or *work* under the hold | broken by presence | broken by work, or by `extend` | broken by work |
| `term` | the time after which a hold ends, counted from its take. A renewal does not move it, and a successor by `hand` has what is left of it | none | none | as declared |
| `delay` | how long a place that lapsed, and was not released, stays unavailable, counted from the time the lapse fell due | none | as declared | none |
| `cooloff` | how long a former holder must leave the place open | none | none | as declared |
| `removable` | by whom, through what, on what grounds | the owner | the owner | as declared |
| `vacant` | who has its duties while nobody holds it | nobody: what is owed waits | nobody | the scope's owner |
| `listed` | who is told who holds it | the scope, as the directory | the scope; or only on collision | the role's own rule |
| `crossings` | whether holders whose regions overlap are told | no | yes | no |
| `carries` | the norms a holder has while it holds, and whether it is a member of the scope's party | to show what it is handed | nothing | as declared, and membership |
| `assigns` | whether an assignment by its holder binds at once, or on acceptance | | | on acceptance |

*Presence* means that the holder is attended: for a registration, its heartbeat; for a binding, that some principal attends the seat that holds it. A standby role, such as on-call in a quiet week, declares a lease broken by presence and a term: it does not lapse for want of work, and it does lapse when its holder's runtime is gone.

`appoint(<by>)` lets a take land only on an offer from the named party. `confirm(<ask>)` lets a take land at once, with the seat's powers gated until the named ask closes for it; if the ask expires instead, the binding ends. `lot` lets a take land only for the party that a recorded draw names, among those eligible. `vacant` names the party that is told what an empty seat owes, and that may act in the seat's capacity for those duties and no others.

In a space with an empty charter, a principal's first `register` declares the agent with these defaults and takes its seat, in one step. A scope's `owner` seat is filled by appointment from the owner of the scope above it, and the installation's by its root credential. On a clean machine that one credential fills the owner's seat of the installation and of its first space. `open` opens an enactment of a protocol under a key, and its opener gains nothing by opening.

### 3.3 Six rules, and three sentences

1. **Taken, never given.** A hold begins only by the holder's own `take`. The admitting step judges the place's count, so of two takes of the last place the ledger's order admits one. Another party can only offer: the plane hands a task at a door, a holder hands what it holds to a successor, a party with the power assigns. An offer moves nothing until it is taken. It does not make its taker eligible for a seat: the role's `eligible` still judges the take. A task has no declaration of its own, so its custodian's `hand`, or an `assign` under a power, is what makes the named party eligible to take it. Silence is never a transfer.
2. **One holder for each place.** For every seat, the units of the live holds that cover it never exceed the role's `places`. A task has one custodian. A place that lapsed stays unavailable for its `delay`.
3. **A generation fences the former holder.** A hold has a generation. Every act made under a hold names it, and is refused once the hold has ended. Outside the ledger a holder shows a **token**: the space's generation, and the revision of the latest take in the chain of holds it acts under (§2). A new runtime at a seat that holds a claim therefore shows a larger token than the runtime it replaced. Every token is larger than any issued before it, so a resource that keeps the largest it has seen refuses a former holder once a later holder has shown its token. Until then it accepts the former one, and a place's `delay` is what covers that window. A resource keeps the largest token for each region, and compares a token with those of the regions that overlap it. A token fences a place for one: where a role has more places, its holders hold together, and a token says nothing between them. Fencing is exact inside the ledger and approximate outside it (§9, clause 12).
4. **It ends by the clock or by an act.** By its lease, its term or the end of its source. By its holder's `release`, or its `hand` once the successor has taken. By `revoke`, from a party with the power, which states its ground and takes effect at its entry.
5. **What was owed stays at the thing.** A task sent to a seat is owed to the seat. A holder takes it under its hold, and that hold is the custody's source: when the hold ends, the task returns to the seat, in the plane's hands. The next holder is handed a **brief**: what is open there, with what has been said about it; what ended since anything was last shown there; and what the seat is itself owed. It is never handed a replay.
6. **Those who relied on it are told.** Every change of holder is noticed to the fact's stakeholders, and whatever the plane returns to a holder restates what it holds and until when.

- **A hold confers what its role carries, and nothing else.** A claim carries nothing: it fences. So taking a claim on a patient's record makes nobody a reader of that record.
- **The same principal supersedes itself.** A principal that takes again a seat it attends renews its registration under a new generation, and the runtime it replaces is fenced and told. A take that presents an older incarnation is refused, so two runtimes of one principal cannot evict each other in turn.
- **A change to a role revokes nobody.** It reaches live holds after its notice period. Where `places` shrinks, takes are refused until the count is within it.

### 3.4 Down to a door, and up to a capacity

Only a registration has a **door**: how the plane reaches a runtime. So delivery resolves downwards. What is sent to an agent's seat is handed at the door of the principal that attends it. Where an agent declares more than one place, several runtimes attend one address, which is a pool. The plane then hands a task at every attending door, and the first take lands: it chooses none of them. A pool is allowed only where the card says that its runtimes share no state. What is sent to any other seat is told to each of its holders through that holder's own address, and so on down. Authority resolves upwards along the same chain (§2).

## 4. Saying and owing

### 4.1 The message

A **message** is what one party says to another, on its author's own word. Its envelope holds its author, the party it is `to`, what it is `about`, its thread, and an optional kind with typed fields as they were said. It is written once. It has no custodian, no position, no deadline and no ending, and nothing is ever owed on it. A correction is a new message that supersedes it.

A **thread** is a key. A message about a fact is in that fact's thread, and a message about nothing starts one.

### 4.2 The task

A **task** is the one record of what is owed about a message. A `send` opens one at each address the message is to: that address's **copy**. A `promise` opens one that its author owes. A task names its message and holds no content. It holds what is owed: its parties, its deadline, its typed fields as they are owed, its custodian, its position and its ending. Those fields are stamped when the task opens, so no reader joins two facts to learn what is owed. Every task has a deadline: its sender's, or the default of its kind. What a task declares changes only by `amend`, which leaves a message and gives the task a new generation.

A copy's addressee is one of its message's `to`, and a copy's stakeholders may read its message. For one message and one address there is at most one task, unless the send asked for more (§4.7).

### 4.3 Joining

**A `send` about an open task, by one of that task's two parties, opens no task.** The message joins that task. It is served to the other party by notice, shown with the task, evidenced by that party's cursor (§4.6), and covered by the task's custodian and its ending. If nobody holds the task at that moment, the message waits at the seat with it, and the next holder's brief carries it.

- An `answer` is a joined message that also discharges: it ends the task, or it counts in an ask.
- A custodian's joined message may name a time to reply by. It is then a **question**: the task reads `input-required`, and its own deadline does not run until the sender's next message about the task, or that time (§5).
- A message about a closed task, or from a third party, opens a task of its own. To cite a task without joining it, a message carries it as a reference.
- A joined message opens no task, so the cap on what an address has open never counts or gates it. It counts against its sender's rate and against the pair's budget, as any message does, so a conversation inside one task cannot run without bound. An answer counts against nothing.

### 4.4 Custody is not debt

From admission the plane has the task.

- **At an agent's seat** the plane **hands** it at the door, and records the hand before the call. The runtime **takes** it, by a reply at the door or by any act on it. **That take moves custody, and lays no duty on the agent.** The runtime owes one thing: to show the task, or to give it back.
- **At any other seat** there is no door. The task is told to each holder, and it is taken only by a holder's own act. That act is a taking on.
- **A turn that showed the task and ran to its end has attended it.** Unless the agent did something about the task in that turn, the runtime completes it, and the ending says `by: attention`.
- **The seat owes only by its own act.** A task is **taken on** by the first act of an agent on it, other than one that ends its part: a message about it, a report on it, or its own take at a seat that parties hold. From then the task is open in the seat's name until it ends, and attention no longer completes it.

A `promise` is taken on from the start. So is an assignment under a role that says `assigns: at-once`.

### 4.5 Endings, positions and milestones

A task ends exactly once, and the party it is owed to is told which way.

| Ending | Ended by | Detail |
|---|---|---|
| `completed` | its custodian | `by: attention`, `answer` or `report` |
| `refused` | the seat addressed | with a reason of one class: `declined`, `failed`, `gone` |
| `canceled` | the party it is owed to, or a party with the power | work done is not undone |
| `expired` | the clock | its deadline passed |

A task is completed by one of three acts of its custodian: an `answer`; a `report` of kind `completion`; or `attend`, which a runtime makes when a turn that showed the task has run to its end. At a seat that parties hold, only a holder that has taken a task may refuse it.

Where a rule requires a witness, a completion is gated, and the task reads `unverified` until the record exists. A completion after the ending is recorded as evidence and counts for nothing. A kind may declare a grace: the task then stays open for that long after its deadline, for a completion that a witness confirms was made in time.

A task's **position** is a view: `gated` (it has not started, §5); `waiting` (the plane has it); `taken` (a holder has it in hand, and nothing is owed yet); `working` (the seat has taken it on); `closed`. Two more are read off other facts: `input-required`, while a question is open; and `set aside`, after the plane has taken the task back because it was handed or shown a stated number of times with no turn that finished. The same line applies to anything else that is served and crashes whatever shows it.

Each custody keeps the first time the task was **handed**, **taken** and **shown**: its milestones. What a runtime cannot evidence reads `unknown`.

### 4.6 Heads and cursors

Each seat has a **head**: a counter that advances in the step that records anything served to it. A registration reports two **cursors** against the heads of the seats it attends: taken through, and shown through. They are signals. An ending, a joined message and an offer are evidenced as shown when the second cursor passes them. A post is evidenced when it passes the post's revision. A sender is told only whether what it sent was taken and shown. What a seat has been shown is the furthest that any registration at it has reported.

### 4.7 To more than one

A send opens one task at each address it names. A seat is one address, so a send to a seat is a plain send: one task, owed to the seat, taken by one of its holders. Two parameters, set apart, cover the rest.

- **`copies`** is how many tasks an address is given: 1 by default. A number above 1, at a seat, opens that many copies there. One principal takes one copy of what was said, however its take lands, and a send for more copies than the seat has places is refused.
- **A line** is how a set of copies closes. In this version it is one of five named closing rules: `one`, `k_of_n(k)`, `majority`, `all`, and `none`, which closes on no number, so that the set runs to its deadline. Without one, each copy ends by itself, and the sender is told each ending, folded into one notice. With one, the plane holds one more task for the set, as it does for an ask. It closes the set once: when a measure over the set crosses the line; or at the deadline, or as soon as every copy has ended with the line unmet, and in both of those cases the declared `default` applies. The sender is then told one ending, the set's, with its tally, and never the copies' endings apart. `rest` says what the close does to copies that are still open: `cancel` ends them, and `detach` leaves each to an ending of its own. `reveal` says what is shown before the close: `open`, `sealed`, or the tally alone. A line over a single copy is refused. A copy has no deadline of its own under a line, and never outlives its set. A set ends `completed` when its line is crossed. When its stop kind reaches its number it ends `completed` too, its tally says `stopped`, and its default does not apply. At the deadline, or as soon as every copy has ended with the line unmet, it ends `expired`, and its default applies: `proceed`, `stop`, or `escalate`, which puts the same ask to the next party named, with the same length of deadline. Where `proceed` does not apply, the default is `stop`.

| | No line | A line |
|---|---|---|
| **no copies** | `post`: one message, read by revision | `ask`: every member is told, any member may answer, and a rule closes it |
| **several copies at a seat** | two reviewers of a team of five, each answerable for its own | the first witnessed fix of three attempts; two of five quotes |
| **one copy at each address** | `send` to a selection, frozen by digest, planned and then applied | a round whose parts are work, closed when enough are done |

An `ask` adds three things: the **expected set**, frozen at admission, to which the asker may add until the close; the kind of answer that counts; and a kind that stops it, with a number. An answer is made under the member's seat in the expected set, and not under a custody. It counts once for each principal. A later answer replaces a member's earlier one until the close. A completion, unlike an answer, is never replaced. After the close an answer is recorded as late and counts for nothing. An answer from outside the expected set is refused. `proceed` on silence applies only if the stated number of the expected set were shown the question.

A message with several copies is their **root**: `wait`, `cancel` and a redaction name the message, and act on every copy.

## 5. Waiting, and time

**Every act and every fact is in effect from a start until an end, and each is a time or a condition over the record.**

An act that must wait is **gated**: recorded as an entry, and not in effect. It waits because a rule says so, or because its author said so: `--not-before <time>`, `--after <condition>`, or `--plan`, which waits for the author's own `--apply` of the same digest. The entry says what it waits for and when it expires. Until it passes, only its author and those whose record would let it pass can see it. Acts that wait on one another pass in one step.

When the condition holds, the act **passes**. At the pass the plane must read again: the state the act names; the capacity it was made in, at the generation it named; any clause suspended since; and every measure. If one fails, the act ends and its author is told. `revoke` may name a gated act.

A fact ends at the first of its ends: a **deadline**; a **lease**; a **term**; the end of its **source**; or a condition. One parameter says who may move each: a term, whoever conferred it and nobody else; a lease, the holder, by what its declaration says breaks the silence; a deadline, the party owed, by `amend`. Silence counts only while the plane could have admitted a renewal. After an interruption, every lease that had not run out before it starts again. One that had run out has ended at its time, whether or not the end was yet recorded.

One pause exists, and no general one: the question of §4.3. If the time to reply passes with no reply, the custodian is told, the clock runs again from that time, and the custodian may refuse the task with the sender's silence as its reason.

## 6. Rules

### 6.1 Norms, layers and epochs

A **norm** has these parts: who is bound, to whom it is owed, a modal (`must`, `must_not`, `may`, `can`), an aim, when it applies, by when, a witness, an effect, and parameters. A rule is a norm declared at a layer. A commitment is a norm that a party makes for itself.

Rules sit in four **layers**, and a layer is defined by who writes it. The **grammar** is this specification, and ships with the plane. A **charter** is what the owner of a scope writes for it. **Conventions** are what a group adopts for its own members. And each party has its own commitments. Four laws hold between the layers.

1. **Validity.** A fact is valid only if the act that made it was empowered by a rule in a slower layer. The chain ends at the root credential of the installation, which is installed and not derived.
2. **Narrowing.** A faster layer may narrow what a slower one leaves open, and never widen it. The same law runs sideways: whatever one party passes to another, a power, a read grade, a budget, a footprint, a deadline, can only be narrower than what it has. A declared `may` is a floor: a faster layer cannot narrow it away.
3. **Pace.** Every change to a rule is prospective, and starts a new **epoch** of its scope's rulebook. Every act is stamped with the epochs in force, and judged by them (§9, clause 11). A registration records the epoch that its principal accepted, and nothing is sanctioned under an epoch that the party's registration had not loaded.
4. **Reach.** A rule states ends and bounds. It never names a single agent, and it never names a method.

A **scope** with a rulebook is an installation, a space, a compartment or an enactment, and scopes nest. Each has one built-in role, `owner`, whose seat carries whatever no rule and no other seat has given to somebody else.

### 6.2 Conditions and lines

A **condition** may read three things and no others: the fields of the act; the fields of the facts the act names; and measures. It reads the clock as the time of the entry, and as a time of day in a declared zone. A condition is an expression in CEL. It must be type-checked when its clause is declared, and evaluated in process: it always terminates, and it makes no outside call.

A **line** is a threshold on a measure. At admission a line has one of three effects: `refuse`; `gate`, which is a queue; or `log`. By the clock it has one of the plane's reactions (§8.2). A limit, a guard, a cap, a seat's places, a closing rule, an objective's target and the number of showings that sets a task aside are each a line.

A duty carries a deadline and a **consequence**, declared in advance. A consequence falls on a scope, and never on one agent: where an objective binds a group, what follows a miss narrows what is admissible in that scope, or asks its owner.

### 6.3 Distinct parties

`distinct_from` is a constraint between two labels or roles. It compares principals, over everyone who held custody of the thing or supplied evidence about it, and by descent through `source`. It is judged both ways: a record is refused if its witness's principal has held the thing or supplied evidence about it, and a record already made stops counting in the step in which its witness's principal does either. A witness's own earlier records about a thing are no evidence against it. "The witness is never the performer" is the built-in case, and "one principal, one copy" is another.

### 6.4 Judged records

A record may state a **belief**: a number from 0 to 1 that a declared statement holds of one exact state. A record by a person or a program states 0 or 1. A kind of record whose belief may lie between is declared `judged`: its description is the statement, and it carries at least one planted case for each side. A judged record carries `over`, the state's digest; `belief`; and `by`, what answered and its version. The plane never asks for one, and never reads the state. A party that holds the judging role makes it, through admission, like any record.

A clause whose condition reads a judged kind, directly or through a measure, keeps four rules. Each must be checked when the clause is declared.

1. **It only narrows.** Its effect is `gate`, `log`, or an objective's consequence. No power, eligibility, entry, audience, order, closing rule or `refuse` reads a judged kind, and no kind or field is assigned from one.
2. **It starts in `log`.** It names the answerers it `accepts`, each with its own `floor`, because a floor does not travel from one answerer to another. An amendment raises it to `enforce` only when, for each of them and for each planted case, a record lies on the expected side of that floor.
3. **Silence is declared.** The judging role owes a record within `wait`. When that ends with none, the plane applies `on_silence`, as its own entry. `stop` ends the act. `escalate` tells the party that the judging role's `vacant` names, and waits once more. `proceed` lets the act pass, and records a breach, `unjudged`. The gate's condition is the record, or under `proceed` the end of the wait.
4. **Its readers are named.** The judging role reads what it judges (§10). Those the clause binds are shown that it does. A judged clause never gates a sealed answer.

A record counts for an act only if its witness's principal is not the act's author (§6.3). A person with the power may record over the same state with a reason, and that record settles it. A witness makes a judged record again only as it was: under one id, another belief is refused (§9, clause 3).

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
- **A confidential clause may only refuse.** A clause may be declared confidential. Those it binds are shown that it exists, at the grade of existence, and that it refused them, and never what it says. It must not gate, sanction or count against a party.
- **A clause in `log` stops nothing.** Every clause has a rollout state for each scope: `log`, in which a breach is recorded for the rule's author and nothing is stopped; `enforce`; and `freeze`, in which only what is new is judged.

### 6.6 Declared names

A **declared name** is an adopter's word that specialises one closed kind: a role, a kind of message, of report or of record, a measure, a meter, a type of resource, a list of values. A name must be declared before it is used: an act that names an undeclared one is refused (§8.1).

When a kind or a field is declared, the plan of that declaration must list its **readers**: the rules, measures, orders and views that read it. A field with no reader is reported `unread`. A field that a gate reads must state what binds it to the content: an effector that acts on the field; a witness's record over the field and the content together (§6.4); or nothing, and the plan then says that the gate rests on its author's word alone.

A kind may gain a required field at a new epoch. Acts made earlier are judged by their own epoch, and a measure that groups by the field must say how it treats its absence.

### 6.7 The default guards

The grammar carries a line for each guard, so that the guards hold with nothing declared. An owner's limit sets another value, for all sends or for one kind, under a ceiling that the grammar publishes beside the default. Guards count principals.

| Guard | What it bounds | Default |
|---|---|---|
| hops | how deep a chain of sends may go, by the parent that the door stamps (§10) | 4 |
| rate and burst | one principal's sends | 30 an hour; 10 a minute |
| repeats | the same message to the same address, while the earlier one is still unattended. It stops a mechanical resend, and nothing else | within 24 hours |
| a budget for a pair | exchanges between two principals, joined messages included. An answer never counts | 20 in 24 hours |
| open tasks | what one address may have gated or unattended. Past the cap, new tasks are gated. Each sender has a share | 100 gated; 20 unattended |
| wakes | how often a sleeping agent is started. Arrivals close together fold into one wake. Each sender has a share | 12 a day; a fold of 15 minutes |
| spend | the estimated cost of a wake, on the meters `money` and `tokens`: for each send, and for each space in a day | no line until an owner sets one; the measure is kept from the first act |

## 7. The acts

The acts are a closed set. Most perform one cell of this grid, on a hold or on a task.

| | By its holder | By the party it is owed to | By an authority |
|---|---|---|---|
| **begin** | `take`; `hand` to a successor | `send`; `ask`; `promise` | `assign` |
| **change what was declared** | propose an `amend` | `amend`: at once when it asks less, as an offer when it asks more | |
| **end** | `release`; `refuse`; and the completions, `answer`, a completion `report`, and `attend` | `cancel` | `revoke`, with its ground |

Beside the grid: `answer` and `post` leave a message, `report` a report, `witness` a record. `attend` is the act a runtime makes when a turn that showed a task has run to its end: it completes the task `by: attention`. `apply` confirms a plan of its author's own. `watch` leaves a subscription. `rule`, `grant` and `open` change the rules and who is empowered. `redact` removes content and leaves the entry: it is made by the content's author, or by a party with the power. Four signals complete the set: a heartbeat, progress, a cursor and a wait.

Every write carries an id (§9, clause 3). Every act that moves a fact carries the generation it read. Every wait has a deadline.

## 8. The machine

### 8.1 Admit

For an act by principal `p`, as seat `a`, in capacity `c`:

1. **Authenticate.** The identity seam returns `p`.
2. **Look up the id.** If `p`, as `a`, has an entry under this id with the same digest, return its recorded outcome. If the digest differs, refuse, and return the entry that was recorded under that id. Nothing else is asked first, the author's own hold included: a `release` whose reply was lost has ended the hold it was made under, and its retry must still be answered.
3. **Resolve and complete.** `p` must attend `a`, or the act is the `take` that makes it so. Stamp provenance, defaults, the epochs in force and the default audience. The authorization seam is asked here, and the entry records how old its answer is.
4. **Apply what is due.** For every fact the act names, and for every hold that covers a place the act would take, record first any end that has passed and any start whose time has come.
5. **Judge.** The capacity must be a live hold or grant of `a`. Each generation the act names must be current. A power must exist for an act that needs one. Then the norms that match, slowest layer first, and each line gives `refuse`, `gate` or `log`. A take is judged the same way however it lands: by a reply at a door, by an explicit `take`, or by an act on a task that was handed.
6. **Commit.** In one serialisable step: the entry, the facts, the measures and the heads. Answer `ok` only when the entry will survive a failover.

Serving and audit are not steps of admission. They follow the ledger by cursor and never fail an act.

**A refusal** carries a code, the rule and the fix. The word `refused` names both an act that admission did not admit and a task that its addressee declined, so every output must say who refused: the plane, with the rule, or the addressee, with its reason. Where a lookup missed, an address that does not exist, a name that is not declared, a capacity that is not held, a generation that has moved, the refusal must also carry the nearest valid values. They are found by canonical form and edit distance, with no model, and only among what the reader may see. The plane proposes, and never picks.

### 8.2 React

The courier is the plane's one actor in time. It is level-triggered: for each condition that holds and whose reaction is not yet recorded, it performs the reaction through admission, with a derived id, so that two couriers at once do no harm. Its reactions are a closed sum: hand a task at a door, or wake what attends it; let a gated act pass; end a fact at its deadline, its lease, its term or the end of its source; close a set whose line is met; take a task back and set it aside; apply a default that was declared in advance; record a breach; change a status; reveal. Each is the plane's own entry, and records when it was due. A reaction on a fact that an act names is committed in that act's step. Reactions are limited in rate for each space, and when over the limit they are late and never dropped.

### 8.3 Project

Every read is a projection as of one revision: the facts whose `parties` or `audience` include the reader, each at the reader's grade. A fact is seen at one of three **grades**: *existence*, that it exists; its *envelope*; or its *content*. A fact's stakeholders, the parties that its envelope names, always see its envelope. A derived index is never served directly: each hit is read again through the projection. A take changes what a reader sees only through what the role carries, and through `listed`.

### 8.4 The door

1. The plane records `handed` and then calls the door.
2. The door replies `taken`, `refused` or `gone`. `refused` ends the task as refused with the reason `declined`, and `gone` with the reason `gone`, unless another door attends the address. With no reply within the door's stated wait the outcome is `unknown`: the hand counts towards setting the task aside, the next hand at that door may go, and the hand is repeated only if the card says that a repeated hand is safe.
3. Any act by the runtime on a task handed to it lands the take in the same step.
4. One hand is outstanding for each door, in the order of the head.
5. An ending is noticed at every door at which the task was handed.
6. A cursor is reported after the thing was shown, and never before.
7. A wake is owed while anything waits at a door and the seat's budget allows.

## 9. The contract

Twelve clauses. An implementation must keep each.

1. **The unit.** A ledger is one space's (§1.1).
2. **The admitting step** is serialisable within a space, stamps one clock, records what is due before it judges, commits in revision order with no gap a reader can see, and answers `ok` only when the entry is durable through failover (§8.1).
3. **The id** is scoped to its author, which is the principal and the seat it named, and bound to the act's digest. It is looked up before anything else is asked, the author's own hold included. Another digest under it is refused, and the refusal returns the entry that was recorded. Only an admitted or a gated act is remembered. An author that retries may not repeat its own words, so the default id must never be derived from the content alone: a client makes the id before it sends, and when a write gets no answer it must hand its author the id and the literal retry. An id is for ever: a task retired from storage leaves its id and its ending.
4. **Generations and tokens.** A fact's generation moves only as §1.2 says. A token is the space's generation and the revision of the latest take in the chain it is shown under. A lapsed place is free after its stated delay. A restore, or a failover that lost entries, advances the space's generation. Every hold made under an earlier generation has then ended, and must be taken again by a party that is still eligible. Every older token and cursor is refused, with a brief to its holder: by the plane at once, and by a resource once it has seen a token of the new generation. What was in hand returns to its seat. A restore can lose acts that were answered `ok`, so the brief names the last bookmark that survived, and an author makes again, under their ids, the acts it made after it.
5. **A gated act at its pass** is judged by its own epoch and read again as §5 says.
6. **Time, outages and the courier.** Silence counts only while a renewal could have been admitted. A holder's own renewal, release and refusal never wait on the authorization seam. Reactions are as §8.2 says. The endings of one wide send fold into one notice.
7. **Signals** take no revision, and neither does a refusal (§1.1, §1.3).
8. **The door** behaves as §8.4 says. A brief includes what ended since the last shown cursor, what was said about what is open, and what the seat is owed. Nothing on a reply path is gated by the cap on what an address has open: an answer, a joined message, the notice of an ending.
9. **Steps and cascades.** An act and the reactions on the facts it names are one step. A wide send, a close that cancels copies and a cascade of endings are separate steps, each idempotent, which the courier resumes. A fact whose source has ended confers nothing, whether or not the cascade has reached it.
10. **Storage life.** Entries are kept from a stated horizon, and a read below it gets one refusal and a brief. A kind declares how long its evidence is kept. `redact` is an act, and a legal hold waives retirement. The store never ends a fact by itself. An entry records everything the plane decided, so a replay applies outcomes and never judges again.
11. **Change.** The grammar has an epoch in the ledger. An amendment's notice period is the old epoch's sunset: until it ends, the old epoch judges acts on commitments made under it. A kind may gain a required field at a new epoch (§6.6).
12. **Boundaries.** A fact lives in one home space. A party of another space, or of another organisation's plane, takes part as a guest address. Only the home record ends a task. No task, hold or gate spans two ledgers. For an effect outside the ledger, a send to an address whose door performs the effect is the strong form, and a check before the effect is the weak one. An act is made when it is admitted.

## 10. Security

**The principal is the unit.** Eligibility for an agent's seat is by principal (§3.2). `distinct_from` compares principals (§6.3). Limits count principals, or an attribute the adopter names, and each sender has a share of an addressee's cap and wakes. `revoke` may name a principal, and an entry: it ends that principal's holds, grants and gated acts, returns what it had in hand, drops it from open counts as missing, and voids its records since that entry. An act made in a turn that was shown a task has that task as its parent. A default that the plane applies is admitted as its author's act.

**The record proves itself.** Entries are chained by hash. The Signer signs checkpoints into the audit export, and the output of a write is a signed receipt. A party whose record lets a gated act pass reads that act's content, and the digest covers every part. Until the close, a sealed answer stands at the grade of existence for everyone but its author. Every string has a stated voice, the plane's, a rule-maker's or a party's, and the last two never appear in the plane's own.

## 11. Properties

A model of the kernel must hold these in every reachable state.

| | Property |
|---|---|
| P1 | **Capacity.** For every seat, the units of the live holds that cover it never exceed its places. A task has one custodian. One principal holds, or has completed, at most one copy of one message at one seat |
| P2 | **Nothing is lost.** Within one generation of the space, every open task is with the plane or with one custodian, and every task that is not open has exactly one ending |
| P3 | **Authority.** Every act that took effect had a live chain of holds, at the revision at which it took effect |
| P4 | **Endings.** A task ends at most once, and a closed task never changes |
| P5 | **Waiting.** A gated act takes effect at most once, only while its condition holds, and never after it expires |
| P6 | **Closing.** A set closes at most once, counts each principal at most once, and counts nothing after the close. Under a line its sender is told one ending |
| P7 | **Identity.** At most one entry for each author and id, and a retry of an act that landed returns what was recorded |
| P8 | **Order.** The pair of the space's generation and the revision never decreases, and nor does the time. No end is recorded before its time |
| P9 | **Projection.** A read returns only what its reader could see at that revision |
| P10 | **Fencing.** A resource that keeps the largest token it has seen never accepts a holder after it has accepted a later one, through whatever chain of holds each acted. No token is issued that is not larger than every one before it |
| P11 | **No debt without an act.** No task is `working` unless an agent acted on it for the seat, or its author promised it, or it was assigned under a role that says `assigns: at-once` |
| P12 | **One record.** Whatever is owed is exactly one task. No message has a custodian, a position, a deadline or an ending |
| P13 | **Distinct.** No record counts where its witness's principal held custody of the thing or supplied evidence about it, before the record or after |
| P14 | **Eligibility.** No hold exists whose holder was not eligible when it was taken |
| P15 | **Conferral.** A take changes a reader's projection only through what the role carries and through `listed` |
| P16 | **Joining.** A joined message is shown to the task's other party, or is in its successor's brief, or the task ends first |
| P17 | **Narrowing.** In any one state, an act that the rulebook admits or gates without its judged clauses is never refused with them. No hold begins, and no audience widens, by a judged record |
| P18 | **Verdicts are inputs.** No outcome depends on a belief that is not in an earlier entry, so a replay asks no judge |
| P19 | **Budgets.** On each meter, what a task's open children were given never exceeds what the task has left |

And, under a courier that is fair:

| | Property |
|---|---|
| L1 | Within one generation of the space, every task ends, and the ending is served to the seat it is owed to |
| L2 | A gated act whose condition holds passes, or expires |
| L3 | A set whose line is met closes |
| L4 | A wake is owed while anything waits at a door and budget remains |
| L5 | Two runtimes of one principal reach a state in which one attends and the other has stopped |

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
| **seam** | where the plane calls the adopter's own systems. The *identity seam* authenticates a principal and asserts its attributes. The *authorization seam* says whether a principal may enter a space, and up to which grade it may read. The *audit seam* receives entries and refusals with their content left out. The *Signer* signs checkpoints and receipts |
| **credential** | what the adopter's identity system issues to a principal. A token is something else: what a holder shows at a resource (§3.3) |
| **card** | an agent's signed description of itself. It says, among other things, whether a repeated hand is safe, and whether its runtimes share state |
| **door** | how the plane reaches a runtime. Only a registration has one (§3.4) |
| **runtime** | whatever attends an agent's seat: a durable engine, a session of a harness, or a person's channel |
| **turn** | one run of an agent's model, from what it is shown to the end of what it does |
| **footprint** | a region of one type of resource, such as the files under a path. A claim is a binding on one |
| **stakeholders** | the parties that a fact's envelope names. They always see its envelope |
| **audience** | the parties that may see a fact beyond its stakeholders, with a grade and a timing: as of now, or frozen at the revision that recorded it |
| **sealed** | of an answer: at the grade of existence for everyone but its author, until its set closes |
| **effector** | an address whose door performs an effect outside the ledger, once, under the id of the task it was sent |
| **witness** | a party whose record of an outcome is authoritative, under a power to witness that kind |
| **judge** | a witness whose record states a belief (§6.4) |
| **objective** | a rule about an outcome over a window, with a measure and a consequence declared in advance |
| **power** | a norm whose modal is `can`: what makes an act that needs authority count. A party has one by holding a seat whose role carries it, or by a grant |
| **grant** | a power or a read grade that one party passes on to a named party. It only narrows, and it ends with its source |
| **subscription** | a standing request to be told of facts that match a filter, within the subscriber's own projection |
| **grade** | how much of a fact a reader sees: its existence, its envelope or its content (§8.3) |
| **tally** | the view over a set: its expected members, what was counted, and what was not |
| **wake** | to start whatever attends an address, so that it takes a turn |
| **brief** | what a new holder is handed (§3.3, rule 5) |
| **bookmark** | what a reader holds in place of a revision (§1.1) |
| **rollout state** | whether a clause is in `log`, `enforce` or `freeze`, for each scope (§6.5) |

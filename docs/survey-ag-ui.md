# The survey of the agent-UI protocol: what an open event protocol does that this tree's doors do not

**The upstream** is **AG-UI**, an open protocol for agents and user-facing
applications: one request in, an ordered stream of typed events out. It is a
**protocol**, not an application, and it has a frozen 1.0 specification, a
JSON Schema, a conformance corpus and three generated SDKs. Its checkout is
at `/mnt/data/mmacedoeu/work/tools/ag-ui`, and its specification is public —
which is what the clean-room rule asks for: behaviour designed from a public
specification, with nothing of the upstream's code copied
(`docs/clean-room.md:13`).

**What this survey is.** A read of that protocol against **this tree's
doors**, looking for the patterns that would make this tree's architecture
better, and an honest verdict on each: **port**, **later**, or **skip**.

**What it is not.** A plan. Nothing here is built, and no section number is
reserved for any of it. A pattern worth taking becomes a plan, in
`docs/plans/`, the way everything else in this tree does.

**This document has been reviewed, three times.** Seven reviewers attacked
it — its citations, its verdicts, the house rules, what it failed to read,
what a builder would do with its proposals, and whether the review of it
was itself true — and what they found was corrected in place. The review is
[`survey-ag-ui-review.md`](survey-ag-ui-review.md), and §9 says what
changed.

---

## 0. The rule

**A pattern is worth taking when it closes a gap in a rule this tree already
believes; it is not worth taking when the tree already holds the rule, and
it is not worth taking when the rule it offers is one this tree has
deliberately refused.**

Three cases, then, and not two: the tree already has the rule — **skip**;
the tree has *half* the rule, and the half it lacks is named — **port** or
**later**, with the gap stated; and the upstream's rule contradicts something
this tree has decided on purpose — **skip**, with the decision quoted.

The tree's own words for the middle case are in `AGENTS.md`: a name that is
not known is an error, a value that can be derived is not stored, and a
front end reads the kit's state and acts through the registry. A pattern
that makes one of those **enforceable at a door** is worth taking; a pattern
that repeats one of them is not.

---

## 1. The method

- **The upstream** was read, not run: the specification's schema, its prose
  pages, its conformance harness's own source and documentation, the
  middleware and integration code, and the fixture manifest. No build, no
  package manager, no test run.
- **This tree** was **asked first** and read second. The tree's own index
  answers: §41 "The MCP door", §50 "The resumable command", §55 "The other
  door: a session you can drive from another program", §21 "the two doors
  that were missing". Then the source was read for what the index does not
  answer: the doors this survey covers, and the SDK's seams.
- **The `§` convention.** A `§N` in this document is a **README section** —
  the tree's build log — unless the sentence says otherwise. This
  document's own sections are numbered 0 to 9 and are named by their
  headings.
- **The rule of the citations.** Every claim about the upstream carries a
  `path:line` from the upstream, and every claim about this tree carries a
  `path:line` from this tree. A claim without one is a guess, and a guess
  is not in this document.
- **The clean room.** No product on this tree's clean-room list is named
  here, and the upstream's own reference frontend is not named. Where an
  upstream **integration** is cited — one of its own examples of a rule in
  working code — the path is given, because a citation that hides its
  source is not a citation. Nothing of the upstream's code was copied: the
  survey is of **behaviour** and of **shapes**, and every shape below is
  re-derived in this tree's own words.

**What the survey did not read**: the upstream's other language SDKs beyond
the TypeScript client, its draft specification tree (the gap hunter checked
it: the draft is 1.0 plus two fields, and changes nothing here), and its
application examples.

**What this survey did not read of this tree**: the terminal, the browser
and the window; and the studio, the hello server and the parity harness —
**six of the nine applications** (`docs/architecture.md:51`). They are named
here so that a reader knows what is missing from the reading, and the
parity harness in particular is where "the doors agree" would be enforced.

---

## 2. What this survey is, and what it is not

**It is not about speaking the protocol.** Nothing here proposes that this
tree should accept the upstream's wire format, and nothing here proposes a
door that speaks it. The survey is of **patterns** — the shapes a protocol
makes when it is done well — and every shape is re-derived in this tree's
own words. If a future arc ever wants wire compatibility, that is a
different survey with a different question, and this one would be its
precedent rather than its plan.

**It is not about the a2ui work.** This tree is already implementing an
agent-facing protocol of its own: the a2ui-compatible surface, planned in
[`a2ui-compat-layer.md`](a2ui-compat-layer.md) and surveyed in
[`survey-a2ui.md`](survey-a2ui.md). The two are **not** competitors and the
survey does not treat them as such. The a2ui work is a **surface**: a wire
format, a renderer, a catalogue of components. The upstream's patterns are
about **doors** — versions, deltas, interruptions, refusals — and most of
them are things the a2ui door would also need if it grew. Where the two
meet in this survey it is in exactly one place, and it is named: the
a2ui door's **capability refusal** (5.5 below), which the upstream's
conventions would answer differently.

**What is read here is the upstream, not its ecosystem.** The upstream is a
protocol with a specification, a schema, a conformance corpus and a set of
SDKs; the applications around it are not part of it, and the survey reads
them only where they show a rule in working code.

---

## 3. The upstream's surface, in one table

| the part of the protocol | what it is | upstream path:line |
|---|---|---|
| the event union | one root, discriminated by `type`, 31 event definitions | `spec/1.0/schema.json:8` |
| the event types | a closed vocabulary of 31 names | `spec/1.0/schema.json:45` |
| the event envelope | `type`, `timestamp`, `rawEvent`, `metadata` | `spec/1.0/schema.json:83` |
| attribution | `subagentRunId`, absent meaning the parent produced it | `spec/1.0/schema.json:109` |
| the state value | any JSON, carried without interpreting it | `spec/1.0/schema.json:131` |
| the text stream | start / content / end, plus a compact chunk spelling | `spec/1.0/schema.json:155` |
| the tool-call stream | start / args / end, plus a result event | `spec/1.0/schema.json:252` |
| the tool call in history | `function.arguments` is a **JSON string**, not parsed JSON | `spec/1.0/schema.json:1324` |
| the state snapshot | replaces the agent state wholesale | `spec/1.0/schema.json:381` |
| the state delta | an RFC 6902 patch | `spec/1.0/schema.json:399` |
| the messages snapshot | the producer restating the conversation it owns | `spec/1.0/schema.json:417` |
| the activity snapshot and delta | structured progress as its own widget | `spec/1.0/schema.json:433` |
| raw and custom events | the escape hatches, with stated limits | `spec/1.0/schema.json:491` |
| the run lifecycle | started / finished / error, with success, interrupt and cancelled outcomes | `spec/1.0/schema.json:531` |
| the steps | named phases over a run, matched by name | `spec/1.0/schema.json:612` |
| the reasoning span | a bracketed stretch of thinking, and an encrypted artefact | `spec/1.0/schema.json:648` |
| the subagent events | started / finished / error, and an info record | `spec/1.0/schema.json:800` |
| the interrupt | what a run needs from outside: an id, a reason, a response schema | `spec/1.0/schema.json:967` |
| the resume entry | the answer to one interrupt, and its status | `spec/1.0/schema.json:1006` |
| the token usage | cost accounting, per provider and model | `spec/1.0/schema.json:1032` |
| the message union | seven roles: developer, system, assistant, user, tool, activity, reasoning | `spec/1.0/schema.json:1084` |
| the run input | `threadId`, `runId`, `messages`, `state`, `tools`, `resume`, `forwardedProps` | `spec/1.0/schema.json:1555` |
| the advertised tool | a tool the **application** offers, with an opaque parameter schema | `spec/1.0/schema.json:1530` |
| the capabilities | what the agent declares about itself, all optional | `spec/1.0/schema.json:1918` |
| the JSON patch | the delta encoding: `add`, `remove`, `replace`, `move`, `copy`, `test` | `spec/1.0/schema.json:1971` |
| the version | the producer's **own** version on the run it opens, never an echo | `spec/1.0/schema.json:545` |
| the cancelled outcome | a run stopped on purpose, which is neither success nor interrupt | `spec/1.0/schema.json:924` |
| the transport | HTTP with Server-Sent Events; one event object per frame | `docs/spec/1.0/basic/transports/http-sse.mdx:22` |
| the pipeline order | producer → compatibility → middleware → enforcement → chunk expansion → verification → application | `docs/spec/1.0/basic/processing.mdx:121` |
| the receiver's rule | unrecognised material is not an error; a malformed known value is | `docs/spec/1.0/basic/processing.mdx:12` |
| the stripping rule | an undeclared property must not abort the run | `docs/spec/1.0/basic/processing.mdx:16` |
| the version negotiation | both sides declare the version they speak; neither echoes the other | `docs/spec/1.0/basic/versioning.mdx:79` |
| the version's scope | each run declares its own, not the connection | `docs/spec/1.0/basic/versioning.mdx:104` |
| the downgrade rule | a lossy downgrade warns and names what was lost; a lossless one may be silent | `docs/spec/1.0/basic/versioning.mdx:38`, `:46` |
| the capabilities' rule | omitted means **undeclared**, not unsupported | `docs/spec/1.0/basic/capabilities.mdx:26` |
| the declarations' rule | declarations are informative and never bind a run | `docs/spec/1.0/basic/capabilities.mdx:38` |
| the capabilities' absence | **no transport binding carries a capabilities exchange** | `docs/spec/1.0/basic/capabilities.mdx:114` |
| the snapshot rule | a patch that does not apply is warned about and skipped; the next snapshot repairs it | `docs/spec/1.0/basic/patterns/snapshots.mdx:64` |
| the interrupt rule | there is no mid-run channel: a run that needs a person **ends** with an interrupt | `docs/spec/1.0/basic/patterns/interrupt-resume.mdx:6` |
| the coverage rule | the resume list must cover every interrupt; omission is not abandonment | `docs/spec/1.0/basic/patterns/interrupt-resume.mdx:54` |
| the attribution rule | a continuation must agree about its owner; a disagreement is refused | `docs/spec/1.0/events/subagents.mdx:66` |
| the escape-hatch rule | an unrecognised custom name is ignored, and that is legal traffic | `docs/spec/1.0/events/passthrough.mdx:54` |
| the trust rules | consent, model output is untrusted input, and data flows both ways | `docs/spec/1.0/index.mdx:98` |
| the conformance rule | every fixture names the one-line change that would make it fail | `spec/1.0/conformance/README.md:177` |
| the harness' extra rules | a stream must not be empty; every fixture names the spec page it pins; an expected failure must name the failure | `spec/harness/conformance.test.ts:69` |
| the manifest rule | the fixture listing is pinned in both directions, so a disappearing fixture is a diff | `spec/1.0/fixtures/MANIFEST.txt:1` |
| the number ledger | the binary transport's field numbers are append-only and generator-owned | `spec/1.0/proto-freeze.txt:1` |
| the retirement registry | a retired shape names its replacement, where the shim lives and when it expires | `DEPRECATIONS.md:30` |
| the enforcement, in the upstream's own client | unknown properties are stripped, never judged; a malformed known value is fatal | `sdks/typescript/packages/client/src/enforce/strip.ts:283` |
| the budget, in the upstream's own client | the limit is judged where the value enters, so a NaN cannot switch it off | `sdks/typescript/packages/client/src/enforce/limits.ts:27` |
| the working interruption | the implementation tells *declined* from *superseded*, and does not report a supersession as a decline | `integrations/antigravity/python/src/ag_ui_antigravity/ui_bridge.py:146` |

---

## 4. What this tree already has

**The tree has nine applications** (`docs/architecture.md:51`), and the gate
counts **six of them** as front ends — the a2ui server, the bridge, the MCP
server, the terminal, the browser and the window
(`crates/craftkit-gates/src/lib.rs:313`). The control channel is a
**transport** and not a front end (`docs/architecture.md:302`).

**What this survey read**: the MCP door, the a2ui door and the bridge — and
the control channel, which is the transport they all sit on. **What it did
not read**: the terminal, the browser and the window; and the studio, the
hello server and the parity harness. The parity harness is named here
because it is where "the doors agree" would be enforced, and no proposal
here has been checked against it.

| the door or the seam | what it is | this tree's path:line |
|---|---|---|
| the MCP door | one tool per command; the tool list **is** the command list | `crates/craftkit-mcp/src/lib.rs:12` |
| the MCP door's resources | the catalogue and the design the session holds | `crates/craftkit-mcp/src/resources.rs:61` |
| the MCP door's prompts | the workflows a client offers a person | `crates/craftkit-mcp/src/prompts.rs:119` |
| the control channel | newline-delimited JSON, a request and a reply, a launch token on the first request | `crates/craftkit-control/src/lib.rs:13` |
| the a2ui door | the a2ui methods, with a capability handshake in both directions | `apps/craftkit-a2ui-server/src/lib.rs:458` |
| the bridge | JSON-RPC over stdio: a second front end over the same registry | `apps/craftkit-bridge/src/lib.rs:1` |
| the registry | the commands, their typed parameters, their predicates | `crates/craftkit-sdk/src/command.rs:1` |
| the guard | a panic in code the kit does not own becomes an error | `crates/craftkit-sdk/src/guard.rs:1` |
| the journal | every command that ran, with the values it was given; bounded | `crates/craftkit-sdk/src/journal.rs:1` |
| the history | a **tree** of states, not a line; undo and redo across branches | `crates/craftkit-sdk/src/history.rs:1` |
| the job pool | work that takes seconds, cancellable, results collected when ready | `crates/craftkit-sdk/src/jobs.rs:1` |
| the task registry | work with a **durable handle**, finished by an event from outside | `crates/craftkit-sdk/src/tasks.rs:1` |
| the resumable command | a command that asks while it runs, and carries on | `crates/craftkit-sdk/src/resume.rs:1` |
| the question | a name, a kind and a line of help, answered by a host | `crates/craftkit-sdk/src/prompt.rs:42` |
| the bundle | a document and the files it needs, in one file, with a checksum | `crates/craftkit-sdk/src/bundle.rs:1` |

Four facts about the tree's shape matter for every verdict below.

1. **The tree's doors are request and reply.** The control channel has
   **nine** methods — `ping`, `engine.describe`, `engine.execute`,
   `session.state`, `diagnostics.list`, `shutdown` and the three `ui.*`
   methods (`crates/craftkit-control/src/lib.rs:144`) — and there is no
   `subscribe`, no `watch` and no notification anywhere in it. **The crate's
   own module header says otherwise**: it reads "The family's channel also
   has `diagnostics.crash_reports` and the `ui.*` methods, and **this one
   does not**" (`crates/craftkit-control/src/lib.rs:26`), and the clause it
   leaves dangling is the one that is wrong — the code parses and dispatches
   all three (`crates/craftkit-control/src/lib.rs:150`).
2. **The tree already asks and answers.** A command that needs something it
   alone knows asks the host; the answer comes back in the parameters of the
   next call for the same command id (`crates/craftkit-control/src/lib.rs:705`),
   with thirty-two questions and thirty-two answers as the bound
   (`crates/craftkit-sdk/src/resume.rs:64`). The upstream's
   human-in-the-loop is **the same seam**: its implementation parks a future
   in the session and resolves it from the next run's input
   (`integrations/antigravity/python/src/ag_ui_antigravity/ui_bridge.py:5`).
3. **The tree's state is typed and the agent does not own it.** The document
   is a tree of typed nodes, and what an agent may do is a **command**. The
   upstream's state is a value the protocol carries without interpreting
   (`spec/1.0/schema.json:131`), and this tree's answer to that is the
   registry.
4. **The tree refuses an unknown name.** A parameter the command did not
   declare is refused by name (`crates/craftkit-sdk/src/session.rs:993`,
   `crates/craftkit-sdk/src/params.rs:234`), because "a name that is not
   known is an error" (`AGENTS.md:245`). The *envelope* is lenient — an
   unknown field of a request is ignored — but the *command's parameters*
   are not.

---

## 5. The patterns, one by one

Twenty-one patterns. Each is judged against §0's rule, and the grounds are
given so that a reader can disagree with the verdict without re-reading the
upstream.

| the pattern | upstream path:line | this tree's state | verdict | the rule, in this tree's words |
|---|---|---|---|---|
| a run answers with a **stream** of events | `spec/1.0/schema.json:8` | absent: every door answers once | **later** | a run that takes a minute says what it is doing while it does it |
| the state is a **snapshot plus a delta**, with a resync rule | `spec/1.0/schema.json:399`, `docs/spec/1.0/basic/patterns/snapshots.mdx:64` | partial: `session.state` gives counts, a selection and a history summary (`crates/craftkit-control/src/lib.rs:731`), not the document | **port** | a change is a patch; a patch that does not apply is an **error**, and the next snapshot repairs it |
| a run that needs a person **ends** with an interrupt, and the answer comes in the next run | `spec/1.0/schema.json:967`, `:1006` | present, and the **same shape**: the command stops with `needs_input` (`crates/craftkit-sdk/src/error.rs:144`) and is run again with the answer, having changed nothing | **skip** (the tree's model) | a command that asks is restarted with the answer, and it changed nothing |
| every interrupt must be **covered**, and a dropped one must say why | `docs/spec/1.0/basic/patterns/interrupt-resume.mdx:54` | the **coverage** half has no referent today — the tree holds one pending question, not a list — and the **says why** half is absent: a pending command dropped by another command is dropped **silently** (`crates/craftkit-sdk/src/session.rs:971`) | **port** | a question that is dropped is a **cancelled** question, and it says whether it was declined or superseded |
| the **capabilities** are optional, and absent means undeclared | `spec/1.0/schema.json:1918`, `docs/spec/1.0/basic/capabilities.mdx:26` | the opposite in one place: the a2ui door **refuses** a client that declares neither catalogue route (`apps/craftkit-a2ui-server/src/lib.rs:482`) — and that refusal is landed and tested (`docs/a2ui-compat-layer.md:1464`) | **later** (a decision, not an arc) | an absent capability is undeclared, not unsupported; a door that needs one names it and carries on without it |
| the **version** is declared by both sides and never echoed | `spec/1.0/schema.json:545`, `docs/spec/1.0/basic/versioning.mdx:80` | absent on the control door: there is no version anywhere in it; the MCP door **echoes** the client's version when it is one it supports (`crates/craftkit-mcp/src/lib.rs:230`) | **port** | the first request carries the client's version and the answer carries the door's own, so a downgrade is visible the moment it happens |
| the request passes through a **fixed order**: compatibility, then enforcement, then the command | `docs/spec/1.0/basic/processing.mdx:121` | implicit: the session's guard, the typed parameter and the gate's layering | **port** | a request is decoded, then checked, then refused or run; a command never sees what the checks would have removed, because the checks **refuse** |
| a receiver is **forgiving** and a known value is **exact** | `docs/spec/1.0/basic/processing.mdx:12`, `:16` | **half**: the envelope ignores an unknown field, but the tree **refuses** an undeclared parameter by name (`crates/craftkit-sdk/src/params.rs:234`), and a malformed known value is fatal at the typed read | **skip** (keep the refusal) | a newer peer is not an error; a **name** that is not known is an error |
| the application offers **tools to the agent** | `spec/1.0/schema.json:1530` | partial: the control channel has `ui.render`, `ui.click` and `ui.drag`; the MCP door serves **resources** and **prompts** but no client-executed tool | **later** | a front end can offer the agent a tool, and the answer comes in the next call |
| the agent's own **tools** are a separate list from the client's | `spec/1.0/schema.json:1687` | one list: the registry | **skip** | one registry, one vocabulary |
| the **subagent** attribution must not disagree with its opener | `spec/1.0/schema.json:800`, `docs/spec/1.0/events/subagents.mdx:66` | absent: no run-inside-a-run attribution, though the tree has plugins and a registry | **later** | a continuation names the run it continues, and a disagreement is refused |
| the **custom and raw** events are escape hatches with stated limits | `spec/1.0/schema.json:512`, `docs/spec/1.0/events/passthrough.mdx:54` | stricter than the upstream: the tree refuses an unknown method by name, where the upstream ignores an unknown custom name | **skip** | a name that is not known is an error |
| the **state is opaque** to the protocol | `spec/1.0/schema.json:131` | the opposite: the document is typed nodes and the agent gets commands | **skip** | derived values are derived, and the document is not a bag |
| the **token usage** is reported | `spec/1.0/schema.json:1032` | absent, and it belongs to the host: the kit makes no model call (§1178) | **skip** | the model call belongs to the host |
| the **reasoning** and the **activity** are their own events | `spec/1.0/schema.json:648`, `:433` | absent; they are a rendering surface | **skip** | the tree draws its own |
| the **messages** have seven roles | `spec/1.0/schema.json:1084` | the journal is a machine-readable record of commands (`crates/craftkit-sdk/src/journal.rs:69`), not a conversation | **skip** | a record of what was done is not a dialogue |
| the **conformance corpus** names the change that would make each fixture fail | `spec/1.0/conformance/README.md:177` | partial: the tree's gate is the corpus, and the doors' protocol tests live in the crates | **port** | a fixture that cannot fail is worse than no fixture |
| the fixture **listing is pinned** | `spec/1.0/fixtures/MANIFEST.txt:1` | the tree's port manifest is forward-only (`xtask/src/ports.rs:27`); there is no manifest for the doors' protocol fixtures | **port** | a fixture that disappears is a diff, not a smaller corpus |
| the **wire numbers** are append-only, and a retired shape names its replacement | `spec/1.0/proto-freeze.txt:1`, `DEPRECATIONS.md:30` | the tree retires nothing and keeps no list of retired ids | **later** | a retired id is never reused, and the list names what replaces it and when the shim expires |
| the protocol's **trust rules** are written down | `docs/spec/1.0/index.mdx:98` | the tree writes that control-channel input is hostile (`AGENTS.md:174`) and names its two trust boundaries; it has no statement **about a door** | **port** | what comes in over a door is untrusted input: bounded before it is read, typed before it is run |
| the upstream's own client implements enforcement, not only prose | `sdks/typescript/packages/client/src/enforce/strip.ts:283`, `limits.ts:19` | the tree has the bounds (`crates/craftkit-sdk/src/params.rs:492` — a million values, the upstream's own default) but no stripping stage | **later** | a peer that sends more than the kit will hold is refused at the door, and the refusal names the bound |

---

## 6. The patterns worth taking

**Ten proposals**, in the order they would land. Each is written as a
**rule**, because that is what this tree ports; each is **not** an arc yet —
an arc is a port-manifest row, a claim row and a reserved section, and that
is what a plan in `docs/plans/` is for.

**The order is a dependency order**, not a preference: the three small ones
come first because they touch nothing else; the two documents come next
because they cost nothing but words; the two medium ones need the snapshot
and the reply shape to exist; the two day's work are the conformance
discipline and its listing; and the design comes last, because it is the
one that decides the shape the others would use.

**The sizes are honest.** Three are small, one is a document, two are
medium, two are a day's work, one is a design, and one is a **decision for
the owner** — it reverses a rule this tree has already landed and tested.

**What round three changed.** A builder-adversary read these eight and found
that three of them were not buildable as written, four were mispriced, and
two contradicted the tree. They are rebuilt here: 5.1 no longer touches the
MCP door (whose negotiation is MCP's), 5.2 and 5.3 are split because the
patch had no base, 5.4 says **who is told**, 5.5 is a decision and not an
arc, 5.7 states the upstream's actual rule, 5.8 is a Rust constant and not a
text file, and 5.9 is new — a door crate that refuses an over-long line
itself. The review's account is in
[`survey-ag-ui-review.md`](survey-ag-ui-review.md).

### 6.1 The control channel says what version it is

The control channel has no version anywhere in it, and its `Request` has
exactly four fields — `id`, `token`, `method`, `params`
(`crates/craftkit-control/src/lib.rs:180`). The rule:

> **The first request on a connection carries the client's protocol version
> beside the launch token, and the first answer carries the channel's own.
> A request that names no version is refused, by name.**

**The MCP door is not in this rule.** Its negotiation is MCP's, and MCP
requires the server to answer with the version it was asked for when it
supports it — which is what the tree already does
(`crates/craftkit-mcp/src/lib.rs:230`). Changing that would break every MCP
client, and this rule is about the tree's own channel.

**The a2ui door is not in this rule either.** It refuses a message that
names any other version, **per message**
(`apps/craftkit-a2ui-server/src/lib.rs:417`), and that refusal is a feature,
not a gap: weakening it to once-per-connection would be a downgrade.

**Cost**: small — one field in the request, one in the answer, and the
launch token's neighbourhood to put them in.

### 6.2 The state a consumer diffs against is a snapshot

A patch needs a base, and the tree has no named one: `session.state` answers
the number of nodes, the selection, the history's position and the pending
question (`crates/craftkit-control/src/lib.rs:731`), and the MCP door serves
the design as a **resource** (`crates/craftkit-mcp/src/resources.rs:61`). The
rule:

> **The state a consumer diffs against is a snapshot with a version on it,
> and that snapshot is the only thing a patch applies to.**

**Cost**: medium — a snapshot a door can serve, and a version that says
which one.

### 6.3 A change is a patch, and the patch is a report

The rule:

> **A change is reported as a patch against the snapshot the consumer holds.
> The kit refuses to emit a patch that does not apply to the snapshot it last
> gave that consumer. The patch is a report and nothing applies it: the
> document is changed by a command and by nothing else.**

**The last clause is the one that matters**, and round three added it: a
patch handed to an agent is the agent holding a shadow of the document,
which is the same second path into the document that §7 refuses. Saying
plainly that **nothing applies the patch** keeps the tree's rule — the
document is changed by a command — and leaves the consumer free to show the
change to a person.

**The patch is computed in the SDK**, never in a door and never in a front
end: the UI is thin, and a door that held the diff would hold a derived
value the kit owns.

**Cost**: a design, and the largest of the ten. The representation — a
patch over typed nodes rather than over JSON — is the open question in §8.

### 6.4 A dropped question is a cancelled question, and the next reply says so

A command that asks waits (`crates/craftkit-sdk/src/resume.rs:1`), and
another command may run while it waits — and then the waiting one is
dropped. The upstream names the same case, and names it as an **outcome**:
a run stopped on purpose and did not fail is `cancelled`, and it must not
read as success (`spec/1.0/schema.json:924`). The rule:

> **A question that is dropped is a cancelled question, and the next reply
> that mentions that command's id says so — and says whether it was
> **declined** (the host gave it up) or **superseded** (another command
> ran).**

**Both paths already exist**, and a builder must not invent a third: the
host's own give-up is `Session::cancel`
(`crates/craftkit-sdk/src/session.rs:966`), and the drop that happens
because another command ran is in `Session::execute`
(`crates/craftkit-sdk/src/session.rs:971`). The upstream's own
implementation tells the two apart as well, because telling a model it was
cancelled when it was superseded makes it report a fiction
(`integrations/antigravity/python/src/ag_ui_antigravity/ui_bridge.py:146`).

**The shape is a reply, not a field.** `Outcome` is a **struct** of four
fields — `message`, `data`, `changed`, `needs_input`
(`crates/craftkit-sdk/src/error.rs:144`) — and the doors have no
notification channel at all, so the cancellation travels in the next reply
that mentions that command's id. A fifth field on `Outcome` would change
every door's payload; a **new reply kind** would not.

**One rule of the tree changes with it.** `resume.rs` says "a pending
command has changed nothing, so dropping it costs nothing"
(`crates/craftkit-sdk/src/resume.rs:37`). That stays true of the
**document** and stops being true of the **conversation**: the host now
learns that its question will not be answered.

**The coverage half has no referent today.** The upstream's rule is that
the resume list must answer or abandon **every** interrupt
(`docs/spec/1.0/basic/patterns/interrupt-resume.mdx:54`); the tree holds
**one** pending question, not a list, so there is nothing to cover yet.

**Cost**: medium — a reply kind, a door's payload, and a rule in the SDK's
own prose.

### 6.5 An absent capability is undeclared — **a decision, not an arc**

The a2ui door refuses a client that declares neither catalogue route
(`apps/craftkit-a2ui-server/src/lib.rs:482`), which is right for a client
that says "I take no catalogue" and wrong for a client that says nothing at
all. The upstream's rule is the careful one: omitted means **undeclared**,
not unsupported, and a declaration never binds a run
(`docs/spec/1.0/basic/capabilities.mdx:26`, `:38`). The rule:

> **A capability that is not declared is not a capability that is refused; a
> door that needs one names in its answer the capability it wants, and
> carries on without it.**

**This one is the owner's decision, and round three moved it out of the
"small" column.** It reverses a rule this tree has landed **and tested**:
the compatibility plan says an agent that accepts neither is refused,
"with the reason: the door has no third route"
(`docs/a2ui-compat-layer.md:1464`), and the door's test asserts it
(`apps/craftkit-a2ui-server/tests/door.rs:68`). Reversing it means the door
would publish no catalogue at all to such a client, because the catalogue
is published only when the agent accepts that route — so the door would
answer with nothing and say why.

**There is also no upstream pattern to port**: the upstream has **no**
capabilities exchange in any transport
(`docs/spec/1.0/basic/capabilities.mdx:114`). This is a house rule to
decide, not a shape to copy.

**Cost**: a decision, and then a change with a test and a compatibility
note.

### 6.6 The request's order is written down

The upstream's pipeline is load-bearing and stated as such
(`docs/spec/1.0/basic/processing.mdx:121`): compatibility runs before
enforcement, and application code never sees what enforcement would have
removed. This tree believes the second half and **refuses** rather than
removes (`AGENTS.md:245`), and its compatibility stage is empty, because
the tree retires nothing (§5's wire-numbers row). The rule:

> **A request is decoded, then checked, then refused or run. A command never
> sees what the checks would have removed, because the checks refuse
> instead of removing.**

**The scope matters, and round three fixed it.** The checks are the ones
the door already runs, and they apply to the **command's parameters**; the
**envelope** stays lenient, because an unknown field of a request is not an
error (`crates/craftkit-control/src/lib.rs:215`).

**Cost**: small — a document and a test, in the door it describes.

### 6.7 Every protocol test names the change that would break it

The upstream's conformance corpus carries, per fixture, the one-line change
that must make it fail, and says why: "a fixture that cannot fail is worse
than no fixture" (`spec/1.0/conformance/README.md:176`). The tree's own gate
has the same spirit — the count rules were "proven to bite by breaking the
numbers on purpose" (§1180). The upstream's harness holds two more rules the
survey's first draft missed: a stream-shaped fixture must not be empty
(`spec/harness/conformance.test.ts:69`), and every fixture names the spec
page it pins (`spec/harness/conformance.test.ts:114`). The rule:

> **Every protocol test names the one change that would break it, and the
> person who writes it makes that change and watches it go red.**

**This is the upstream's actual rule, and round three corrected it.** The
upstream requires a **name** and a human check — "Before you commit one,
make that change locally and watch it go red"
(`spec/1.0/conformance/README.md:179`) — and its harness only asserts that
the name is not empty (`spec/harness/conformance.test.ts:60`). An earlier
draft of this survey demanded that the *test* assert the change, which is
mutation testing: a project, not a day.

**Where the name lives**: the tree is **Rust only** (`AGENTS.md:266`), so
there are no JSON fixtures and no upstream-shaped manifest; the name is a
constant or a doc line beside the test, and the gate reads it.

**What it costs the gate**: the gate had **nine rules** when this survey was
written and has **ten** today — the tenth, a picture is read within a bound,
landed after it (§10) — so a new rule would be the **eleventh** and moves
that count; the count is in the README, which the tree's own count rule
checks.

**Cost**: a day's work, and a new gate rule.

### 6.8 The doors' protocol tests are listed, and the list is checked both ways

The upstream keeps a sorted listing of every fixture file so that a
disappearing fixture is a diff rather than a silently smaller corpus
(`spec/1.0/fixtures/MANIFEST.txt:1`), and its harness asserts the listing
in both directions (`spec/harness/conformance.test.ts:562`). The tree has
the same idea in two places — the port manifest is forward-only
(`xtask/src/ports.rs:27`) and the counted block is gate-checked — and the
doors' protocol tests are in neither. The rule:

> **The doors' protocol tests are listed, and the list is checked in both
> directions: a test that is not listed is a problem, and a listed test
> that is not there is a problem.**

**The listing is a Rust constant**, not a text file: the tree is Rust only
(`AGENTS.md:266`) and a `.txt` in the tree would fail the assets gate with
no exception to point at. The set is named in the rule — the doors'
protocol test files — and it is the same registry 6.7 writes into, so the
two are one artifact and not two.

**Cost**: a day's work, in the same place as 6.7.

### 6.9 A door crate refuses an over-long line itself, and names its bound

The tree's doors refuse an over-long line and say so — the control channel
names its limit in the error (`crates/craftkit-control/src/lib.rs:320`) —
but the **limit lives in the application**, not in the crate: the MCP crate
takes a `&str` and the bound is in the app
(`crates/craftkit-mcp/src/lib.rs:211`). The rule:

> **A door crate refuses an over-long line itself, and the refusal names
> the bound.**

**Cost**: small — and it makes 6.10's sentence true of every door.

### 6.10 The trust statement, and where it is true

The upstream's security section is three principles
(`docs/spec/1.0/index.mdx:98`): the application decides what runs and
obtains consent for side effects; model output is untrusted input and must
be validated before it is acted on; and data flows both ways, so no secrets
go into the conversation. Its tool-call page is sharper still: arguments
are model-generated and must be treated as untrusted input, never
interpolated into shell commands, queries or markup unescaped
(`docs/spec/1.0/events/tool-calls.mdx:263`).

**The tree already has the sentence.** The README's own arc record states
it (§1184) — in that record only: it is not a rule in `AGENTS.md`, which
writes that control-channel input arrives from outside and is hostile
(`AGENTS.md:174`) and names its two trust boundaries (`AGENTS.md:179`) and
nothing about what a door's input is bounded by (§10). What round three
found is that the sentence is **not yet true of every door** and is still
not: "bounded before it is read" holds for the apps, whose bounds are
theirs, and does not hold for the MCP crate, which has no bound of its own
(`crates/craftkit-mcp/src/lib.rs:211`). The rule:

> **What comes in over a door is untrusted input: it is bounded before it is
> read, typed before it is run, and never trusted because it came from an
> agent — and a door that cannot make the first clause true says so.**

The nearest existing statement in the tree is about the plugin payload
(`README.md:5931`).

**Cost**: a document, and 6.9 makes it true.

## 7. What not to take, and why

- **The opaque state.** The upstream lets the agent own a value the
  protocol carries without interpreting it (`spec/1.0/schema.json:131`).
  This tree's document is typed, and the agent's power is the registry. A
  bag would be a second way to change the document, which is the one thing
  this tree does not have.
- **The escape hatches.** `RAW` and `CUSTOM` exist so a producer does not
  smuggle private signalling through the standard stream
  (`docs/spec/1.0/events/passthrough.mdx:33`), and the upstream's own rule
  forbids a producer from doing that
  (`docs/spec/1.0/basic/processing.mdx:186`). The upstream *ignores* an
  unrecognised custom name; this tree **refuses** it, which is stricter and
  deliberate: a name that is not known is an error.
- **The conversation.** Seven roles, a message union, an encrypted
  reasoning artefact and a token count (`spec/1.0/schema.json:1084`, `:768`,
  `:1032`). These belong to the host that talks to a model. The kit's own
  record of what happened is the **journal**, and it is a list of commands,
  not a dialogue.
- **Two tool lists.** The upstream keeps the agent's tools and the
  application's tools apart (`spec/1.0/schema.json:1687`). This tree has one
  registry and one vocabulary, and the MCP door's whole argument is that the
  tool list *is* the command list (`crates/craftkit-mcp/src/lib.rs:12`).
- **The upstream's interruption *shape*.** The upstream ends a run and
  carries the answer in the next one
  (`docs/spec/1.0/basic/patterns/interrupt-resume.mdx:6`); this tree's
  command stops and is run again with the answer
  (`crates/craftkit-sdk/src/error.rs:144`). The seam is kept and the
  *shape* is not borrowed — what is taken from the upstream here is the
  **cancelled** half, and that is 6.4.
- **The forgiving receiver.** The upstream strips what it does not know
  (`docs/spec/1.0/basic/processing.mdx:16`); this tree refuses a name it
  does not know (`AGENTS.md:245`), and refuses it by name. The strip belongs
  to a peer that may send more than this tree understands; the tree's peers
  are told what they may send.
- **The token count and the reasoning artefact.**
  (`spec/1.0/schema.json:1032`, `:768`). Both belong to the host that talks
  to a model: the kit makes no model call, and holds no model's output.
- **The activity and the reasoning as streams.** They are a rendering
  surface (`spec/1.0/schema.json:648`, `:433`); the tree draws its own.

---

## 8. What this survey does not settle

- **Whether a run should answer with a stream.** The upstream's shape is
  one request and many events, and the stream is not a feature there but
  the **substrate**: the interruptions, the pending calls, the per-run
  version and the state deltas are all defined *on* it. This tree's doors
  answer once, and its **tasks** already carry a durable handle and a state
  that moves one way (`crates/craftkit-sdk/src/tasks.rs:1`). The question —
  does an agent need progress, or a handle it can ask about? — is a decision
  about the doors, not about the protocol. And if the tree ever takes a
  stream, two of the proposals are **shadows** of stream constructs and
  must be re-derived — **6.1**, because the upstream declares its version
  per run and the tree's rule declares it per connection, and **6.3**,
  because the upstream's delta *is* a stream event
  (`spec/1.0/schema.json:399`). The other eight survive a stream
  unchanged: their content is about the SDK's model, not about a wire.
- **Whether the control channel's `ui.*` methods are the tree's "the
  application offers the agent a tool".** They exist
  (`crates/craftkit-control/src/lib.rs:150`), and the upstream's shape for
  the same idea is an advertised tool with a parameter schema
  (`spec/1.0/schema.json:1530`), answered in the next call's parameters.
  The tree's `ask`/`resume` seam already has that shape; the `ui.*` methods
  are a private way into a program, which is a different thing.
- **Whether a patch is the right delta.** The upstream's is RFC 6902 over
  JSON. This tree's document is a tree of typed nodes with a bundle beside
  it (`crates/craftkit-sdk/src/bundle.rs:1`), and a patch over *nodes* is a
  different shape from a patch over JSON. The upstream's own client has one
  trap this survey did not know about: a `remove` that carries a leftover
  value must be kept whole
  (`sdks/typescript/packages/client/src/enforce/strip.ts:135`), or a
  conformant document loses data.
- **Multi-modal content and provider file handles.** The upstream's message
  parts carry images, audio, video and documents, and a `file` source is
  opaque — a peer must not fetch it or read a scheme out of it
  (`docs/spec/1.0/basic/run-input.mdx:69`). **This tree cannot do that at
  all**: the bundle carries the files a document *needs*
  (`crates/craftkit-sdk/src/bundle.rs:1`), and there is no way to hand a
  picture or an opaque handle into an agent's context. The survey's first
  draft skipped the message model and never noticed the gap.
- **The subagent model.** The upstream nests runs and requires a
  continuation's attribution to agree with its opener's
  (`docs/spec/1.0/events/subagents.mdx:66`). This tree has plugins and a
  registry, and no notion of a run inside a run.
- **Whether the upstream's conformance harness would pass against this
  tree's doors.** It was not run, and its fixtures are about a protocol this
  tree does not speak.
- **Who decides, and what would move a verdict.** The tree's convention is
  that the open questions go to the **owner**, and this survey follows it:
  the six above are the owner's, and so is 6.5, which is a decision rather
  than a change. Each verdict in §5 has a **falsifier** — the thing that,
  if it were read or measured, would move it: for the patch, the shape of
  the document; for the trust statement, the bounds each door actually
  enforces; for the conformance discipline, what the parity harness would
  say about the doors. A verdict with no falsifier is a taste, and this
  document tries not to have one.

---

## 9. What the review changed

**Three rounds**, and the third found the most. The record is
[`survey-ag-ui-review.md`](survey-ag-ui-review.md), and it says which
findings were applied, which were thrown out, and which numbers were wrong
in the review's own account.

**Round one** attacked the citations, the verdicts, the house rules and what
the survey had failed to read. It changed the survey's account of the tree:
the doors it read, the control channel's nine methods, the tree's refusal of
an undeclared parameter, the shape of the tree's human-in-the-loop, and the
MCP door's resources and prompts.

**Round two** re-audited the corrected text and checked the six claims the
revision had changed. It found three more wrong citations and two false
statements the revision had introduced — a count left stale and a tally that
added to seven over eight.

**Round three** came at the document from three new directions: a
**builder** who had to implement the ten proposals, an auditor of **the
review's own truthfulness**, and a **cold reader** with no context. It found
the worst defects in the document, and they were in the proposals:

- **6.1 would have broken MCP.** The rule said no door may echo the
  client's version; MCP requires exactly that echo
  (`crates/craftkit-mcp/src/lib.rs:230`). The rule now covers the control
  channel only, and names the MCP door and the a2ui door as exclusions.
- **6.3 had no base.** A patch needs a snapshot to apply to, and no
  proposal created one; the patch is now two proposals, and the second says
  that **nothing applies the patch**, so it is a report and not a second way
  into the document.
- **6.4 had no addressee and the wrong shape.** The doors have no
  notification channel, and `Outcome` is a **struct** of four fields, not
  four kinds; the rule now says who is told, in whose reply, and names the
  two paths that already exist — `Session::cancel` is *declined* and the
  drop in `Session::execute` is *superseded*.
- **6.5 reverses a landed, tested decision.** The a2ui door's refusal of an
  agent that accepts neither catalogue route is in the compatibility plan
  and in its test (`docs/a2ui-compat-layer.md:1464`). The proposal is now
  a **decision for the owner**, not a small change.
- **6.7 stated the upstream's rule wrongly.** The upstream requires a name
  and a human check, not that the test assert the change; demanding the
  latter is mutation testing, and the proposal is now a day's work.
- **6.8 as upstream would break the tree's Rust-only rule.** The listing is
  a Rust constant, and the set it lists is named.
- **6.10's sentence was not yet true of every door** — the MCP crate has no
  bound of its own — so a new proposal (6.9) makes it true.
- **The counts were wrong again**: eight proposals became ten, and the
  pattern table is now 21 rows — **7 port, 6 later, 8 skip** — with one
  verdict moved from *port* to *later* because it is a decision and not a
  change.

**And the review document was corrected by the review of the review**: it
had said nine findings were thrown out when six were applied and three were
rejected; it had claimed a citation correction that was never applied; it
had miscounted the history of the pattern table; and it had left the
round-two re-audit unattributed, which is where its independence claim
mattered most. All of that is fixed in the review, and the fix is recorded
there too.

---

## 10. The ground check

**Run after §1442, against the tree at `314487ea`.** This section changes
no verdict; it asks of the **seven port** rows and the **six later** rows
of §5, and of 6.9, one thing: has the tree got it today, or is it still
future work? The answer is that **none of the thirteen has arrived in
full**: one — the trust statement — is **partly** there in a sentence and
not as a rule, proposal 6.9 has not arrived for the MCP crate, and one
of §5's statements about the gate's rule count has moved.

- **The stream of events (later).** Still absent: the control channel's
  nine methods answer one line per request, and the MCP, bridge and repl
  doors answer once; `craftkit-sdk`'s tasks are a durable handle and a
  state that moves one way (`crates/craftkit-sdk/src/tasks.rs:1`), not a
  stream. The open question of §8 stands. **Not arrived.**
- **The state a consumer diffs against is a snapshot (port).**
  `session.state` still answers the node count, the selection, the history
  position and the pending question (`crates/craftkit-control/src/lib.rs:727`);
  there is no versioned snapshot a door can serve and no patch or delta in
  the SDK, the control crate, the MCP crate or the bridge. The session's
  own pre-command snapshot is rollback (`crates/craftkit-sdk/src/session.rs:1027`),
  not a base a consumer holds. **Not arrived.**
- **A dropped question is a cancelled question, and the next reply says
  so (port).** `Session::cancel` still returns a `bool`
  (`crates/craftkit-sdk/src/session.rs:962`), `Session::execute` still
  drops another command's pending question silently
  (`crates/craftkit-sdk/src/session.rs:970`), and `Outcome` is still the
  four fields (`crates/craftkit-sdk/src/error.rs:144`); no door has a
  cancelled, declined or superseded reply. **Not arrived.**
- **An absent capability is undeclared (later, a decision).** Still the
  opposite: the a2ui door refuses an agent that accepts neither catalogue
  route (`apps/craftkit-a2ui-server/src/lib.rs:550`), and its test is
  `an_agent_that_accepts_neither_is_refused`
  (`apps/craftkit-a2ui-server/src/lib.rs:1140`). Still the owner's
  decision. **Not arrived.**
- **The version is declared by both sides and never echoed (port).** The
  control channel still has no version anywhere: `Request` is `id`,
  `token`, `method`, `params` (`crates/craftkit-control/src/lib.rs:181`)
  and a version is refused as an unknown method or ignored as an envelope
  field. The MCP door still echoes a supported client version
  (`crates/craftkit-mcp/src/lib.rs:230`), which MCP requires and 6.1
  excludes; the a2ui door still refuses another version per message
  (`apps/craftkit-a2ui-server/src/lib.rs:426`). **Not arrived.**
- **The request's order is written down (port).** The order is still
  implicit: the door decodes a line, `Session::execute` looks the command
  up, checks its layer, reads its typed parameters and snapshots before
  it runs (`crates/craftkit-sdk/src/session.rs:967`). No document and no
  test states the order for a door; the behaviour already refuses rather
  than strips. **Not arrived.**
- **The application offers tools to the agent (later).** The control
  channel has `ui.render`, `ui.click` and `ui.drag`
  (`crates/craftkit-control/src/lib.rs:135`) and the MCP door serves
  tools, resources and prompts with no client-executed tool. The open
  question of §8 stands. **Not arrived.**
- **The subagent attribution (later).** Still absent: no run inside a run
  and no attribution field in the SDK or a door; the `run_id` names in
  `crates/craftkit-sdk/src/plugin.rs` and the window's tests are local
  variables. **Not arrived.**
- **The conformance corpus names the change that would break each
  fixture (port).** Still absent: the gate has **ten** rules
  (`crates/craftkit-gates/src/lib.rs:12`), none about a test naming its
  breaking change, and no protocol test carries such a name.
  `cargo xtask mutate` (§1438) breaks the code on purpose in four rows
  and watches a test go red; that is an adjacent instrument and not the
  rule. **Not arrived.**
- **The fixture listing is pinned (port).** Still absent: the port
  manifest is forward-only (`xtask/src/ports.rs:27`); `docs/door-parity.md`
  is a matrix of capability proofs checked by `lists`
  (`xtask/src/lists.rs:937`), and neither is a both-ways listing of the
  doors' protocol test files. **Not arrived.**
- **The wire numbers are append-only, and a retired shape names its
  replacement (later).** Still absent: the control channel's methods are
  a closed set that refuses an unknown name (`crates/craftkit-control/src/lib.rs:142`),
  and there is no wire-number table and no retirement list — the retired
  rules in `xtask/src/lists.rs` are gate rules, not wire ids. **Not
  arrived.**
- **The protocol's trust rules are written down (port).** **Partly.** The
  sentence is in README §1184's own arc record (`README.md:75194`) and
  nowhere else; `AGENTS.md` still writes that input-derived numbers are
  hostile (`AGENTS.md:174`) and names two trust boundaries
  (`AGENTS.md:179`) and says nothing about a door's bound. The second
  clause is still not true of every door: the MCP crate's `handle_line`
  takes an unbounded `&str` (`crates/craftkit-mcp/src/lib.rs:211`) while
  `apps/craftkit-mcp-server` holds four MiB
  (`apps/craftkit-mcp-server/src/main.rs:34`); the control crate holds its
  own (`MAX_CONTROL_LINE`, `crates/craftkit-control/src/lib.rs:69`) and
  the bridge, repl and a2ui hold theirs in their app crates
  (`apps/craftkit-bridge/src/lib.rs:321`,
  `apps/craftkit-repl/src/lib.rs:57`,
  `apps/craftkit-a2ui-server/src/lib.rs:1008`). **The sentence arrived in
  a record; the rule and the substance did not.**
- **The enforcement/strip stage (later).** Still absent, by the tree's
  rule: `Params::deny_unknown` refuses an undeclared parameter by name
  (`crates/craftkit-sdk/src/params.rs:234`), and the bounds exist
  (`MAX_JSON_NODES`, `MAX_JSON_DEPTH`, `MAX_TEXT_CHARACTERS` —
  `crates/craftkit-sdk/src/params.rs:492`, `:495`, `:405`). **Not
  arrived; the refusal stays.**
- **6.9 — a door crate refuses an over-long line itself, and names its
  bound.** **Not arrived for the MCP crate**; the other doors' crates
  hold their own bound or are app crates whose bounds are in the app
  (above).

**What moved since §5 was written.**

- **The gate has ten rules, not nine.** The tenth, a picture is read
  within a bound, landed after this survey
  (`crates/craftkit-gates/src/lib.rs:12`); §6.7 is corrected in place,
  and a conformance rule would now be the eleventh that moves the count.
- **§1184 listed a trust statement under "What was built".** The sentence
  is there and is not a house rule or true of every door (above); the
  correction is recorded in `KNOWN-GAPS.md` §7.
- **Nothing else in §5 moved.** Every port and later row is where the
  survey left it; the line numbers have drifted a little and the items
  resolve.

**What the ground check decides.** The survey stays a survey: no plan,
no reserved section, no code in the arc that records this check. The
seven port rows and the six later rows are **real future work**, not
defects, apart from the one overclaimed sentence; the three that change
behaviour — a version on the control channel, a versioned snapshot with a
patch, and a cancelled reply for a dropped question — wait on the open
questions of §8 (stream, patch over typed nodes), which are the owner's;
and the two that are a document and a test — a door's trust rule in
`AGENTS.md`, and the request's order written down — are the smallest and
are named here so that a future arc can take them without re-reading the
tree.

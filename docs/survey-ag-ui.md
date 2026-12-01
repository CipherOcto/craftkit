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

**This document has been reviewed.** Four reviewers attacked it — its
citations, its verdicts, the house rules, and what it failed to read — and
what they found was corrected in place. The review is
[`survey-ag-ui-review.md`](survey-ag-ui-review.md), and §8 says what changed.

---

## 0. The rule

**A pattern is worth taking when it makes a rule this tree already believes
enforceable, and not when it makes a rule this tree already has.** The tree
already has a registry, a guard, a journal, a history tree, a job pool, a
task registry and a resumable command; an upstream that repeats them is
telling us nothing new, and an upstream that contradicts them is telling us
something we have already decided against.

The rule cuts both ways, and this survey was corrected for cutting it one
way only: a pattern the tree **partly** has is neither "already has" nor
"does not have". Where the tree has half of a rule, the half it lacks is
named as a gap — and where the tree has all of it, the upstream's pattern is
a **skip**, not a **later**.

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
  answer: the four doors this survey covers, and the SDK's seams.
- **The rule of the citations.** Every claim about the upstream carries a
  `path:line` from the upstream, and every claim about this tree carries a
  `path:line` from this tree. A claim without one is a guess, and a guess
  is not in this document.
- **The clean room.** The upstream's own reference frontend and its
  ecosystem are not named here, and nothing of the upstream's code was
  copied: the survey is of **behaviour** and of **shapes**, and every shape
  below is re-derived in this tree's own words.

**What the survey did not read**: the upstream's other language SDKs beyond
the TypeScript client, its draft specification tree (the gap hunter checked
it: the draft is 1.0 plus two fields, and changes nothing here), and its
application examples.

---

## 2. The upstream's surface, in one table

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
| the version's scope | declared **per run**, not per connection | `docs/spec/1.0/basic/versioning.mdx:100` |
| the downgrade rule | a lossy downgrade warns and names what was lost; a lossless one may be silent | `docs/spec/1.0/basic/versioning.mdx:46` |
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
| the working enforcement | unknown properties are stripped, never judged; a malformed known value is fatal | `sdks/typescript/packages/client/src/enforce/strip.ts:283` |
| the working budget | the limit is judged where the value enters, so a NaN cannot switch it off | `sdks/typescript/packages/client/src/enforce/limits.ts:27` |
| the working interruption | the implementation tells *declined* from *superseded*, and does not report a supersession as a decline | `integrations/antigravity/python/src/ag_ui_antigravity/ui_bridge.py:146` |

---

## 3. What this tree already has

**The tree has six front ends** — the a2ui server, the bridge, the MCP
server, the terminal, the browser and the window
(`crates/craftkit-gates/src/lib.rs:313`) — and a **transport** that is not a
front end: the control channel (`docs/architecture.md:302`). This survey
read **four** of them — the MCP door, the control channel, the a2ui door and
the bridge — and did **not** read the terminal, the browser or the window.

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
   own module header says otherwise** (`crates/craftkit-control/src/lib.rs:26`
   claims that "the `ui.*` methods, and **this one does not**"), which is a
   stale comment in the tree and not a fact about the tree: the code parses
   and dispatches all three (`crates/craftkit-control/src/lib.rs:150`).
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

## 4. The patterns, one by one

Twenty-one patterns. Each is judged against §0's rule, and the grounds are
given so that a reader can disagree with the verdict without re-reading the
upstream.

| the pattern | upstream path:line | this tree's state | verdict | the rule, in this tree's words |
|---|---|---|---|---|
| a run answers with a **stream** of events | `spec/1.0/schema.json:8` | absent: every door answers once | **later** | a run that takes a minute says what it is doing while it does it |
| the state is a **snapshot plus a delta**, with a resync rule | `spec/1.0/schema.json:399`, `docs/spec/1.0/basic/patterns/snapshots.mdx:64` | partial: `session.state` gives counts, a selection and a history summary (`crates/craftkit-control/src/lib.rs:731`), not the document | **port** | a change is a patch; a patch that does not apply is an **error**, and the next snapshot repairs it |
| a run that needs a person **ends** with an interrupt, and the answer comes in the next run | `spec/1.0/schema.json:967`, `:1006` | present, and the **same shape**: the command stops with `needs_input` (`crates/craftkit-sdk/src/error.rs:144`) and is run again with the answer, having changed nothing | **skip** (the tree's model) | a command that asks is restarted with the answer, and it changed nothing |
| every interrupt must be **covered**, and a dropped one must say why | `docs/spec/1.0/basic/patterns/interrupt-resume.mdx:54` | absent: a pending command dropped by another command is dropped **silently** (`crates/craftkit-sdk/src/session.rs:971`) | **port** | a question that is dropped is a **cancelled** question, and it says whether it was declined or superseded |
| the **capabilities** are optional, and absent means undeclared | `spec/1.0/schema.json:1918`, `docs/spec/1.0/basic/capabilities.mdx:26` | the opposite in one place: the a2ui door **refuses** a client that declares neither catalogue route (`apps/craftkit-a2ui-server/src/lib.rs:482`) | **port** | an absent capability is undeclared, not unsupported; a door that needs one asks for it in the handshake's answer |
| the **version** is declared by both sides and never echoed | `spec/1.0/schema.json:545`, `docs/spec/1.0/basic/versioning.mdx:79` | absent on the control door: there is no version anywhere in it; the MCP door **echoes** the client's version when it is one it supports (`crates/craftkit-mcp/src/lib.rs:230`) | **port** | the first request carries the client's version and the answer carries the door's own, so a downgrade is visible the moment it happens |
| the request passes through a **fixed order**: compatibility, then enforcement, then the command | `docs/spec/1.0/basic/processing.mdx:121` | implicit: the session's guard, the typed parameter and the gate's layering | **port** | a request is decoded, then checked, then refused or run; a command never sees what the checks would have removed, because the checks **refuse** |
| a receiver is **forgiving** and a known value is **exact** | `docs/spec/1.0/basic/processing.mdx:12`, `:16` | **half**: the envelope ignores an unknown field, but the tree **refuses** an undeclared parameter by name (`crates/craftkit-sdk/src/params.rs:234`), and a malformed known value is fatal at the typed read | **skip** (keep the refusal) | a newer peer is not an error; a **name** that is not known is |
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
| the upstream ships **working** enforcement, not only prose | `sdks/typescript/packages/client/src/enforce/strip.ts:283`, `limits.ts:19` | the tree has the bounds (`crates/craftkit-sdk/src/params.rs:492` — a million values, the upstream's own default) but no stripping stage | **later** | a peer that sends more than the kit will hold is refused at the door, and the refusal names the bound |

---

## 5. The patterns worth taking

**Eight proposals**, in the order they would land. Each is written as a
**rule**, because that is what this tree ports; each is **not** an arc yet —
an arc is a port-manifest row, a claim row and a reserved section, and that
is what a plan in `docs/plans/` is for.

**The sizes are honest.** Three of these are small, three are a day's work,
one is a design, and one is a document.

### 5.1 The doors say what version they are

The control channel has no version anywhere in it
(`crates/craftkit-control/src/lib.rs:1`), and the MCP door answers with the
**client's** version when it is one it supports
(`crates/craftkit-mcp/src/lib.rs:230`) — an echo, which is the one thing
the upstream's rule forbids. The rule:

> **The first request carries the client's protocol version, and the first
> answer carries the door's own. Neither is an echo of the other.**

The upstream declares per **run** (`docs/spec/1.0/basic/versioning.mdx:100`);
a request and reply door has no run, so the tree is choosing the
**connection**, and says so. The tree also has two **relays** — the bridge
and the MCP server — and the upstream is careful about what a relay
declares (`docs/concepts/middleware.mdx:177`): a relay that forwards
passes the version through, and a relay that answers for itself declares
the version it was built against.

**Cost**: small for the control door, small for the MCP door, and the two
relays need to be told which they are.

### 5.2 A change is a patch

`session.state` today answers with the number of nodes, the selection, the
history's current position and size, and the pending question's id with its
asked-and-answered counts (`crates/craftkit-control/src/lib.rs:731`). An agent that wants to know
*what changed* has to ask the whole document again, or read the picture
through `ui.render`. The rule:

> **A change is a patch against the document as it was. A patch that does
> not apply is an error, and the next snapshot repairs it.**

Two corrections to what this survey first said, both from the review:

- **The tree does not have "the two things a patch needs".** The journal
  records what was **asked** (`crates/craftkit-sdk/src/journal.rs:69`: an id
  and the values), never what **changed**; and the history holds whole
  states, so diffing two of them is a diff over typed nodes, which is a
  **new representation** and not a small addition.
- **The upstream's rule is not the tree's rule.** Upstream, a patch that
  does not apply is warned about and skipped, and the prior value stands
  (`docs/spec/1.0/basic/patterns/snapshots.mdx:64`). That is a clamp, and
  this tree does not clamp: the kit refuses to **emit** a patch it cannot
  apply, and a consumer that cannot apply one says so and resyncs.

The patch is computed **in the SDK**, never in a door and never in a front
end: the UI is thin, and a door that held the diff would hold a derived
value the kit owns.

**Cost**: a design, not a day. It is the largest of the eight.

### 5.3 A dropped question is a cancelled question

A command that asks waits (`crates/craftkit-sdk/src/resume.rs:1`), and
another command may run while it waits — and then the waiting one is
dropped, **silently** (`crates/craftkit-sdk/src/session.rs:971`). The
upstream names the same case, and names it as an **outcome**, not a field:
a run stopped on purpose and did not fail is `cancelled`, and it must not
read as success (`spec/1.0/schema.json:924`). The rule:

> **A question that is dropped is a cancelled question, and it says whether
> it was declined or superseded.**

**The size is not one field.** `Outcome` has four members and no such field
(`crates/craftkit-sdk/src/error.rs:144`); the drop happens inside
`Session::execute`, where there is no caller to notify; and the upstream's
own implementation carries a third status the wire enum does not — a
question the user **declined** is cancelled, and a question the user
**superseded** by sending something else is not a decline, because telling
the model it was cancelled would have it report a fiction
(`integrations/antigravity/python/src/ag_ui_antigravity/ui_bridge.py:146`).
The upstream also requires **coverage**: the resume list must answer or
explicitly abandon every interrupt, and omission is not abandonment
(`docs/spec/1.0/basic/patterns/interrupt-resume.mdx:54`). The tree's
`Pending` has no such check.

**Cost**: a third outcome kind in the SDK and a payload change in every
door — a day's work, and a decision about who cancels whom.

### 5.4 An absent capability is undeclared

The a2ui door refuses a client that declares neither catalogue route
(`apps/craftkit-a2ui-server/src/lib.rs:482`), which is right for a client
that says "I take no catalogue" and wrong for a client that says nothing at
all. The upstream's rule is the careful one: omitted means **undeclared**,
not unsupported, and a declaration never binds a run
(`docs/spec/1.0/basic/capabilities.mdx:26`, `:38`). The rule:

> **A capability that is not declared is not a capability that is refused; a
> door that needs one asks for it in the handshake's answer — and a
> declaration never stops a run.**

**This one is the tree's own design.** The upstream has **no** capabilities
exchange in any transport (`docs/spec/1.0/basic/capabilities.mdx:114`), so
there is no upstream pattern to port here; there is a house rule to write
down, and the upstream's wording to borrow.

**Cost**: small.

### 5.5 The request's order is written down

The upstream's pipeline is load-bearing and stated as such
(`docs/spec/1.0/basic/processing.mdx:121`): compatibility runs before
enforcement, and application code never sees what enforcement would have
removed. This tree believes the second half and **refuses** rather than
removes (`AGENTS.md:245`), and its own compatibility stage is empty, because
the tree retires nothing (§4's wire-numbers row). The rule:

> **A request is decoded, then checked, then refused or run. A command never
> sees what the checks would have removed, because the checks refuse
> instead of removing.**

**Cost**: small — a document and a test, in the door it describes.

### 5.6 Every protocol fixture names its kill

The upstream's conformance corpus carries, per fixture, the one-line change
that must make it fail, and says why: "a fixture that cannot fail is worse
than no fixture" (`spec/1.0/conformance/README.md:177`). The tree's own
gate has the same spirit — the count rules were "proven to bite by breaking
the numbers on purpose" (§1180) — and the doors' protocol tests do not have
the discipline written down. The upstream's harness holds three more rules
the survey's first draft missed: a stream-shaped fixture must not be empty
(`spec/harness/conformance.test.ts:69`), every fixture names the spec page
it pins (`spec/harness/conformance.test.ts:114`), and an expected failure
must name the failure rather than any rejection
(`spec/harness/conformance.test.ts:349`). The rule:

> **Every protocol fixture names the one change that would make it fail, and
> the test asserts that the change does.**

**Cost**: a day's work, and it lands in `crates/craftkit-gates` and
`xtask` — where a new rule costs a **named exception**, the house's own
rule for the gates that need one.

### 5.7 The fixture listing is pinned

The upstream keeps a sorted listing of every fixture file so that a
disappearing fixture is a diff rather than a silently smaller corpus
(`spec/1.0/fixtures/MANIFEST.txt:1`), and the harness asserts the listing
**in both directions** (`spec/harness/conformance.test.ts:562`). The tree
has the same idea in two places — the port manifest is forward-only
(`xtask/src/ports.rs:27`) and the counted block is gate-checked — and the
doors' protocol fixtures are in neither. The rule:

> **The doors' protocol fixtures are listed in a manifest, and the list is
> checked in both directions.**

**Cost**: a day's work, in the same place as 5.6.

### 5.8 What the door says about trust

The upstream's security section is three principles
(`docs/spec/1.0/index.mdx:98`): the application decides what runs and
obtains consent for side effects; model output is untrusted input and must
be validated before it is acted on; and data flows both ways, so no secrets
go into the conversation. Its tool-call page is sharper still: arguments
are model-generated and must be treated as untrusted input, never
interpolated into shell commands, queries or markup unescaped
(`docs/spec/1.0/events/tool-calls.mdx:263`).

**The tree's premise was wrong, and the review found it.** The tree *does*
write that control-channel input arrives from outside and is hostile
(`AGENTS.md:174`), and it names its two trust boundaries
(`AGENTS.md:179`). What is missing is a statement **about a door**: what
crosses one is untrusted input, bounded before it is read, typed before it
is run, and never trusted because it came from an agent. The tree's nearest
existing statement is about the plugin payload
(`README.md:5915`), not about a door.

**Cost**: a document.

---

## 6. What not to take, and why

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

---

## 7. What this survey does not settle

- **Whether a run should answer with a stream.** The upstream's shape is
  one request and many events, and the stream is not a feature there but
  the **substrate**: the interruptions, the pending calls, the per-run
  version and the state deltas are all defined *on* it. This tree's doors
  answer once, and its **tasks** already carry a durable handle and a state
  that moves one way (`crates/craftkit-sdk/src/tasks.rs:1`). The question —
  does an agent need progress, or a handle it can ask about? — is a decision
  about the doors, not about the protocol. And if the tree ever takes a
  stream, the three proposals above that ride on a reply (5.2, 5.3, 5.4)
  are **shadows** of stream constructs and must be re-derived.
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

---

## 8. What the review changed

Four reviewers attacked this document — its citations, its verdicts, the
house rules, and what it failed to read. **Twenty-one corrections were
applied**, and the findings that were wrong were thrown out, with their
reasons; the
review is [`survey-ag-ui-review.md`](survey-ag-ui-review.md), and it says
which is which. The findings that changed a verdict, rather than a word:

- **The tree has six front ends, not four**, and the control channel is a
  transport rather than a door. Three of the six were not read, and the
  document now says so.
- **The control channel has nine methods**, not six, and its own module
  header says otherwise — a stale comment in the tree, now named as one.
- **The tree refuses an undeclared parameter by name**, so the upstream's
  "forgiving receiver" is a deliberate difference and not a rule the tree
  already holds.
- **The tree's human-in-the-loop is the upstream's shape, not a stronger
  one**: the command stops and is run again with the answer, exactly as the
  upstream's implementation does.
- **The MCP door already serves resources and prompts**, which this survey
  had left out of its own table of the tree.
- **"Seven arcs" was eight, and the pattern count was wrong twice.** The
  first draft said twenty-one and the table held twenty; the revision added
  a row and said twenty. It is twenty-one now, and the count is counted.
- **The upstream has no capabilities exchange at all**, so 5.4 is the
  tree's own design and says so.
- **The patch proposal is a design, not a small change**, and the tree does
  not have "the two things a patch needs": the journal records what was
  asked, never what changed.

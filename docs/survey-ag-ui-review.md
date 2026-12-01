# The review of the agent-UI survey: seven adversaries, three rounds

**The document under review**: [`survey-ag-ui.md`](survey-ag-ui.md).

**Three rounds, seven reviewers.** The first round attacked the survey's
citations, verdicts, house rules and gaps. The second re-audited the
corrected text. The third came at it from three new directions — a
**builder** who had to implement its proposals, an auditor of **this
document's own truthfulness**, and a **cold reader** with no context — and
it found the worst defects in the survey: in the proposals, not in the
citations.

**What this is.** The record of an adversarial review: who attacked the
survey, what they found, what was thrown out, and what was changed. It
follows the house's shape for a review of a survey — the method, the
findings, the adjudication, and what is left open — and it is kept because a
review that is not written down is a review that cannot be checked.

**The house rule this serves**: *truthfulness beats tidiness*. A false note
in a document is corrected in place, not quietly left, and the history of the
correction is kept.

---

## 0. The rule the review ran on

Three rules, given to every reviewer and applied to every finding:

1. **Evidence or nothing.** A finding without a `path:line` — in the
   upstream, in the tree, or in the document under review — is not a
   finding.
2. **Read-only.** No reviewer wrote a file. The parent made every
   correction, so that a reviewer's opinion could never become the tree's
   text without a human's hand on it.
3. **A finding is adjudicated, not obeyed.** A finding that cannot be
   verified from its own evidence is thrown out, and the reason is written
   down.

---

## 1. The method

**Round one — four attackers, each from a different direction**, so that
one blind spot could not pass as a review:

| the reviewer | its brief | what it found |
|---|---|---|
| the citation auditor | every `path:line` in the survey, checked against the file; and every claim of **absence**, searched for | 72 citations checked, 59 confirmed, **13 wrong**; **one false absence claim** |
| the adversarial reader | the *verdicts*: are they sound, do they hide work, do they contradict the document | **18 findings**, 8 of them serious |
| the house-rule auditor | the survey against `AGENTS.md`, the clean-room table, the document conventions and the gates | **12 findings**, 4 serious; **no clean-room finding** |
| the gap hunter | what the survey did not read upstream, and whether any of it moves a verdict | **11 findings**, 2 of them high |

**Round two — a fresh re-audit of the revised document** (the citations from
scratch, plus the six claims the revision had changed) and a second
adversary that was to check whether the revision went far enough. The
second adversary **did not run**: its session hit the plan's token limit
before it read anything. Its checklist was therefore carried out by the
parent against the source — the six changed claims, the internal
consistency of the revised document, and the counts — and the result is in
§5.

**Round three — three attackers on three new axes**:

| the reviewer | its brief | what it found |
|---|---|---|
| the proposal adversary | the eight proposals as a **builder** would meet them: is each rule unambiguous, where does it land, does it obey the house rules, is the cost honest, does it collide | **20 findings**, 10 serious: three proposals were not buildable as written, four were mispriced, two contradicted the tree, and four proposals were missing |
| the review auditor | **this document's own truthfulness**: its counts, its list of corrections against the survey, its list of rejections, and whether it hid anything | **11 findings**, including that §2's framing overstated the rejections and that the pattern-count history was told three different ways |
| the cold reader | the survey straight through, as a reader with no context: can I follow it, does it read as honest, is it complete | **11 passages** that would trouble a careful reader, and the most conspicuous gap in the document: it never said how the upstream's protocol relates to the tree's own a2ui work |

---

## 2. What was thrown out, and why

A review that only agrees is not a review. **Nine findings were adjudicated:
six were applied and three were thrown out**, and each was checked against
the source first. (An earlier draft of this section said all nine were
thrown out; the review auditor found that six of the nine say "applied" in
their own text, and that is now what it says.) The three that were thrown
out:

- **"The tree has six front ends, so the survey's 'four doors' is a lie."**
  — **thrown out as a claim, applied as a correction.** The reviewer was
  right that the survey's inventory was wrong and wrong that the control
  channel is a front end: `docs/architecture.md:302` says the transports
  are **not** doors, and the six are the front ends the gate counts. The
  correction says both, and round three widened it further — the tree has
  nine applications (`docs/architecture.md:51`), of which six are front ends
  and three (the studio, the hello server and the parity harness) were not
  read at all.
- **"The MCP door offers resources and prompts, so the survey's §3 table
  omits the tree's own seams."** — **applied**: the table gained two rows.
  But the *verdict* did not change, and the reviewer was wrong to call it
  a "later" that should be a "skip": the upstream's shape is a tool the
  **client executes** and answers in the next run
  (`spec/1.0/schema.json:1530`), which the MCP door's resources and
  prompts are not.
- **"§5.3 is one field on the outcome."** — **applied, and the reviewer
  was right**: the reviewer's
  point was right (there is no such field), so the survey's claim of a
  small change was wrong, and the correction says the arc is a third
  outcome kind and a payload change in every door.
- **"The upstream's version rule has three cases, not two."** — **applied**,
  as a sentence in the survey about the relays — and round three found that
  the sentence covered only **two** of the three, so the third (a
  middleware that **translates** a run) is now in the survey too.
- **"The upstream has no capabilities exchange, so the arc is an
  invention."** — **applied**: the proposal now says so in its own words
  — and round three went further and found that the proposal reverses a
  **landed and tested** decision, so it is now a decision for the owner
  rather than an arc.
- **"The survey read the tree's source rather than asking the tree."** —
  **applied**: the method now says the tree was asked first, and the tree's
  own index was used (§41, §50, §55, §21).
- **"The survey is not indexed in `docs/README.md`."** — **applied**.
- **"The tree's port manifest is a retirement registry."** — **rejected**:
  `xtask/src/ports.rs:27` says "**Forward only.** The rows are added as the
  ports are made" — that is *no backfilling*, not a kept list of retired
  ids. The survey's row was corrected to say exactly that, and the
  upstream's retirement registry (`DEPRECATIONS.md:30`) was named as the
  thing the tree does not have.
- **"The upstream ignores an unknown custom name, so the tree's refusal is
  wrong."** — **rejected as a change of verdict**: the tree is stricter on
  purpose ("a name that is not known is an error", `AGENTS.md:245`), and
  the survey now says the tree is *stricter* rather than merely different.

---

## 3. The corrections: twenty-one in the first two rounds, twelve in the third

Each is a change in the survey, and each is traceable to a finding. The
first two rounds are the twenty-one below; the third round's twelve are in
the subsection at the end of this section.

**About the tree — six corrections.**

1. The control channel has **nine** methods, not six, and the survey now
   names the crate's own stale module header
   (`crates/craftkit-control/src/lib.rs:26`) as a defect in the tree.
2. The tree has **six front ends** (`crates/craftkit-gates/src/lib.rs:313`),
   the control channel is a **transport**
   (`docs/architecture.md:302`), and the survey now says which three doors
   it did **not** read.
3. The tree **refuses an undeclared parameter by name**
   (`crates/craftkit-sdk/src/params.rs:234`), so the upstream's forgiving
   receiver is a deliberate difference and the survey's "already true" was
   wrong.
4. The tree's human-in-the-loop is the upstream's **same shape**, not a
   stronger one: the command stops with `needs_input`
   (`crates/craftkit-sdk/src/error.rs:144`) and is run again with the
   answer, exactly as the upstream's implementation does
   (`integrations/antigravity/python/src/ag_ui_antigravity/ui_bridge.py:5`).
5. The MCP door's **resources** and **prompts**
   (`crates/craftkit-mcp/src/resources.rs:61`,
   `crates/craftkit-mcp/src/prompts.rs:119`) were missing from the survey's
   own table of the tree.
6. The upstream's version rule has **three cases** — forward, synthesise,
   translate — and the tree has two relays that must each say which they
   are.

**About the verdicts — seven corrections.**

7. The survey's "the tree has the two things a patch needs" was false: the
   journal records what was **asked**
   (`crates/craftkit-sdk/src/journal.rs:69`), never what changed.
8. The patch rule was the upstream's **clamp**; the survey's version now
   says the kit refuses to emit a patch it cannot apply and that a
   consumer's divergence is an error, not a silent prior value.
9. The patch's **owner** is named — the SDK, never a door or a front end.
10. The dropped question is not "one field": it is a **third outcome kind**
    plus a payload change in every door, plus the upstream's distinction
    between **declined** and **superseded**
    (`integrations/antigravity/python/src/ag_ui_antigravity/ui_bridge.py:146`).
11. The request's order is **decode → check → refuse or run**, because the
    tree refuses rather than removes (`AGENTS.md:245`), and its
    compatibility stage is empty until the tree retires something.
12. The upstream has **no capabilities exchange**
    (`docs/spec/1.0/basic/capabilities.mdx:114`), so §5.4 is the tree's
    own design and says so.
13. The survey's claim that the tree has **no written statement** about
    what crosses a door was false: `AGENTS.md:174` and `AGENTS.md:179`
    write it. What is missing is a statement **about a door**, and the
    proposal is now a document.

**About the document — eight corrections.**

14. The upstream is **named** and its checkout path given, so every
    citation is checkable, and the clean-room argument is shown rather than
    asserted.
15. The method says the tree was **asked first**, and names what it
    answered.
16. **Fifteen citation sites** were wrong across the two rounds and are
    corrected: the schema's
    `FunctionCall.arguments` (`:1324`, not `:1284`), the SSE framing
    (`http-sse.mdx:22`, not `:13`), the version negotiation
    (`versioning.mdx:79`, not `:71`), the snapshot rule
    (`snapshots.mdx:64`, not `:60`), the conformance `kill`
    (`conformance/README.md:177`, not `:176`), the trust principles
    (`index.mdx:98`, not `:89`), the subagent agreement
    (`subagents.mdx:66`, not `:63`), the passthrough rationale
    (`passthrough.mdx:33`, not `:30`), the question's own definition
    (`prompt.rs:42`, not `ask.rs:53`), the control channel's framing
    (`:13`, not `:31`), the refusal (`a2ui-server:482`, not `:479`), the
    upstream's lossless half (`versioning.mdx:41`), the capability
    exchange (`capabilities.mdx:114`), the strip's budget
    (`limits.ts:27`, not `:19`) and the harness's empty-stream rule
    (`conformance.test.ts:69`, not `:74`). Round three corrected two more:
    the version rule's per-run line (`:104`, not `:100`) and the upstream's
    lossless half, which had been claimed here and was **not** in the
    survey — it is now (`versioning.mdx:38`).
17. The counts were wrong **twice**: "seven arcs" was eight, and the
    pattern count was miscounted — the first draft stated no count at all
    and its table held **twenty** rows; the revision stated twenty and then
    added a row without moving the number. It is **counted** now, and
    round three moved it again: 21 rows, **7 port, 6 later, 8 skip**.
18. The survey is **indexed** in `docs/README.md`, with the other
    unindexed surveys beside it.
19. §7 gained the gap the survey had missed: the tree cannot hand a
    picture or an opaque handle into an agent's context at all
    (`docs/spec/1.0/basic/run-input.mdx:69`), and the survey's first draft
    never noticed, because it skipped the message model.
20. The stream row now says that the stream is the upstream's
    **substrate**, and that the survey's proposals riding on a reply are
    **shadows** of stream constructs.
21. The survey now carries **§8**, and points at this review.

### Round three: the proposals, and the review of the review

Round one found defects in the survey's **account of the tree**; round three
found them in the survey's **proposals** — the part a builder would have to
act on. Twelve corrections, and they are the reason the proposals are now
ten and not eight.

1. **6.1 would have broken MCP.** The rule forbade any door from echoing
   the client's version; MCP requires the server to answer with the version
   it was asked for when it supports it, which is what the tree already
   does (`crates/craftkit-mcp/src/lib.rs:230`). The rule now covers the
   control channel only, and names the MCP door and the a2ui door's
   per-message check (`apps/craftkit-a2ui-server/src/lib.rs:417`) as
   exclusions.
2. **6.1 spoke of "the two relays"** — upstream middleware vocabulary with
   no referent in this tree, where the bridge is a front end and the MCP
   server is a door. The rule now names the artifacts.
3. **6.1's "first request" had no carrier.** `Request` has exactly four
   fields (`crates/craftkit-control/src/lib.rs:180`); the rule now says the
   version sits beside the launch token, and that a request naming no
   version is refused.
4. **6.3 had no base.** A patch needs a snapshot, and no proposal created
   one. It is now two proposals: the snapshot (6.2) and the patch (6.3).
5. **6.3 re-introduced what §7 refuses.** An agent holding a patch holds a
   shadow of the document. The rule now says **nothing applies the patch**:
   it is a report.
6. **6.3's "a patch that does not apply is an error" had no subject** — the
   kit's own patch always applies; only a consumer's copy can fail. The
   rule now says the kit refuses to *emit* a patch that does not apply to
   the snapshot it last gave that consumer.
7. **6.4 had no addressee.** The doors have no notification channel, so the
   rule now says the cancellation travels in the next reply that mentions
   that command's id.
8. **6.4 named the wrong shape.** `Outcome` is a **struct** of four fields
   (`crates/craftkit-sdk/src/error.rs:144`), not four kinds; "a third
   outcome kind" had nowhere to go. The rule now says a new reply kind.
9. **6.4 ignored the two paths that already exist** — `Session::cancel`
   (`crates/craftkit-sdk/src/session.rs:966`) is *declined*, and the drop
   in `Session::execute` is *superseded* — and it contradicts a written
   rule of the SDK (`crates/craftkit-sdk/src/resume.rs:37`). Both are now
   named, and the rule says what changes: the document is as it was, and the
   conversation is not.
10. **6.5 reverses a landed, tested decision.** The a2ui door's refusal of
    an agent that accepts neither catalogue route is in the compatibility
    plan (`docs/a2ui-compat-layer.md:1464`) and in its test
    (`apps/craftkit-a2ui-server/tests/door.rs:68`). The proposal is now a
    **decision for the owner**, and its verdict moved from *port* to
    *later*.
11. **6.7 stated the upstream's rule wrongly.** The upstream requires a
    name and a human check (`spec/1.0/conformance/README.md:179`), and its
    harness only asserts the name is not empty
    (`spec/harness/conformance.test.ts:60`). Demanding that the *test*
    assert the change is mutation testing — a project, not a day.
12. **6.8 as upstream would break the tree's Rust-only rule**
    (`AGENTS.md:266`), and 6.10's sentence was not yet true of the MCP
    crate, which has no bound of its own
    (`crates/craftkit-mcp/src/lib.rs:211`). The listing is now a Rust
    constant, the set it lists is named, and a **new proposal (6.9)** makes
    the trust sentence true of every door.

And the counts moved with them: eight proposals became **ten**, and the
pattern table's verdicts are **7 port, 6 later, 8 skip** — one verdict
moved from *port* to *later*, because it is a decision and not a change.

---

## 4. What the review did not change

- **The rule in §0** was held up by every reviewer, including the one
  assigned to attack it. It was, however, made **two-sided**: a pattern the
  tree *partly* has is neither "already has" nor "does not have", and the
  tree's half of the upstream's forgiving-receiver rule is exactly the case
  the rule was written to catch.
- **The strongest verdicts stand**: the tree's resumable command, its one
  registry and one vocabulary, its typed document against the upstream's
  carried state, its refusal of an unknown name, and its model-call posture
  are all the tree's own decisions, and the survey's skips on them are
  skips for a reason.
- **The upstream's own rules the survey had only as prose** turned out to
  be **working code** in its client
  (`sdks/typescript/packages/client/src/enforce/strip.ts:283`) and in its
  integrations. That did not move a verdict; it made three of the
  proposals implementable.
- **The clean room held.** No prohibited name appears, the upstream's
  reference frontend and its ecosystem are not named, and the survey
  copied no code.

---

## 5. Round two, and what it found

The re-audit was run by the **parent** — the round-two reviewer is the
re-audit itself, and saying so is the point: a review that does not say who
checked it has no independence to claim. It checked the revised document's
citations from scratch and found **three wrong**, all three now
corrected:

- `spec/harness/conformance.test.ts:69` (the empty-stream rule, not `:74`);
- `sdks/typescript/packages/client/src/enforce/limits.ts:27` (where the
  budget is judged, not the constant at `:19`);
- the description of what `session.state` answers: the number of nodes, the
  selection, the history's current position and size, and the pending
  question's id with its counts — **not** "the history's depth and the
  pending question".

It also caught **two false statements the revision itself had introduced**:
the pattern count was left at twenty after a row was added, and the
proposal sizes summed to seven over eight proposals. Both are fixed.

**This document's own figures were wrong too**, and the review auditor found
them: it had said nine findings were thrown out when six of the nine say
"applied" in their own text; it had claimed a citation correction that was
never applied to the survey; it had told the history of the pattern count
three different ways; it had left the round-two re-audit unattributed; and
its round-two citation figure was a number nothing could be checked
against. All five are fixed here — and the fix is the reason this section
exists.

**The six claims the revision changed, re-checked against the source**, all
hold: nine control methods; six front ends; the refusal of an undeclared
parameter by name; the human-in-the-loop being the same shape; the MCP
door's resources and prompts; and the journal recording what was asked.

**The second round-two adversary did not run** — its session hit the plan's
token limit before it read a line. Its checklist was carried out by the
parent instead, against the source, and the result is what is written in
the survey and above. That is recorded here rather than hidden: a review
with a missing round is still a review, and it is better to say which
round was short.

---

## 6. What is still open

- **The verdicts are opinions.** Twenty-one patterns, judged by seven
  readers and one parent; an eighth reader might judge one of them
  differently, and the grounds are given in the table so that they can.
- **The findings that were neither applied nor thrown out.** Round one
  produced forty-one findings; twenty-one corrections came out of them, and
  nine were adjudicated in §2. The rest were **duplicates** of findings
  already listed, or **observations** that needed no change to the survey —
  the house-rule auditor's finding that the survey should be indexed, for
  instance, and its note that the clean-room table forbids no name the
  survey used. None was applied and none was dropped silently; the auditor
  of this document asked for that reconciliation, and this paragraph is
  it.
- **The upstream's other SDKs were read only in part** — the TypeScript
  client in depth, the others through their type surfaces — so a rule that
  the Python or the .NET client implements and the TypeScript one does not
  would not have been seen.
- **The three doors the survey did not read** — the terminal, the browser
  and the window — may hold an answer to §7's open questions, and the
  survey says so rather than pretending otherwise.
- **No proposal here is an arc.** An arc is a port-manifest row, a claim
  row and a reserved section; that is what a plan in `docs/plans/` is for,
  and the eight proposals would become eight arcs there — with the
  reserved range moved to make room for them.

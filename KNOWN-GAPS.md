# Known gaps

What this tree does **not** do, and what its gates cannot see. This file is the
honest list: a gap written down is a gap somebody can close, and a gap nobody
wrote down is a gap somebody will rediscover as a surprise.

Nothing here is a code gap unless it says so. Some of these are things this
tree has not been asked for, and they are here so that nobody reads them as
defects.

---

## 1. The outer gate and the inner gate check different halves

The tree has **two** gates, and they do not overlap.

- The **inner** gate is `crates/craftkit-gates`. It knows about the crates: the
  house deny attribute, the layering, what a plugin may depend on, the bounds
  the README names, that a battery declares its commands as rows of a table,
  that every test file is a test the tree runs, and that a test does not
  litter. It runs as `cargo test -p craftkit-gates`.
- The **outer** gate is `xtask/`. It knows about the **repository**: the layer
  table in `docs/architecture.md` and the inner gate's own table agree, every
  gate the tree names is actually run, every document link in the prose points
  at a file that is in the tree, the `mod` groups are sorted, every crate is a
  member of the workspace, the xtask holds itself to the same deny list as the
  crates, and every rule the v1 tree had and this one does not is **named**
  with the reason. It runs as `cargo xtask ci`.

Two gates means two places to look, and that is a cost. It is paid on purpose:
the inner gate is the tree's own, and it can be run by anybody who has the
tree, without the repository's tooling; the outer gate is the repository's,
and it knows the things the tree cannot know about itself — its own
documentation, its own workflow, and its own history.

**What the outer gate cannot see.** It reads the tree as text, because a
checker that cannot be built when the tree does not compile is a checker that
is silent exactly when it is needed. So it does not run cargo to ask what a
crate depends on; the inner gate does that, by reading the manifests, and the
outer gate checks that the inner gate's *table* and the *document* agree.

## 2. What the tree's own gate cannot see

The gate in `crates/craftkit-gates` is a **reading** of the tree, not the tree
itself, and it has three honest limits:

- **It reads text, not cargo.** It parses the manifests and the crate roots.
  That is what makes it fast and hermetic, and what makes a manifest written
  in a form the reader does not know read as *no dependencies at all*.
- **The table of layers is written by hand.** A new crate is a change to the
  crate **and** to the table, and the outer gate keeps a second table that has
  to agree with the first: the tree's own (`crates/craftkit-gates`), the outer
  one (`xtask/src/layers.rs`) and the architecture document. A table generated
  from the manifests cannot catch a manifest that is wrong.
- **It does not hold the list of crates that may hold `unsafe`.** That list is
  in `crates/craftkit-alloc/tests/gate.rs`, which reads the whole workspace and
  says so.

The rule that **the numbers of the bounds agree with the prose** is not here
any more (§850, §1427): the gate used to re-parse the code's text, and a bound
written in a form it could not evaluate was skipped — a skip that looked like
a pass. The code hands the value over now: the SDK publishes each bound and
the number is the constant itself, and the studio's bounds test compares the
README against it, where a number that cannot be worked out is a **failure**
and not a skip.

---

## 3. What the other gates cannot see

- **The clean-room gate checks names, not copying.** Copied code does not
  carry the product's name, so a gate that checked that would be a gate that
  could never pass. The rest is the review, and the table in
  `docs/clean-room.md` is what the reviewer reads.
- **The assets gate checks the tree's files and their attribution.** It cannot
  check that a drawing in code is a drawing and not a copy.
- **The dependency policy checks the licences a manifest claims.** It cannot
  check that anybody read them.
- **The deny attribute is a lint, not a proof.** `forbid(unsafe_code)` holds
  the code; a `no_mangle` that the platform looks up by name is the one
  exception, and it is named, in one list, with one marked place each.
- **The digest checks every newer section's headings, not only the last.**
  The house's four headings came with §62, and every section from §115 on
  has all four of them; the fifteen sections before that are the old
  tree's, and the digest does not go back for them. Every section from
  §115 on is checked now (§1424): a section written in the middle of the
  README with a heading missing is a finding as surely as the last one
  is, and the digest names the section's number and the headings it has
  not.

---

## 4. The doors are classified; the matrix is kept by the gate, and the doors are compared by a program

The tree has **six doors**, and the rule "a front end is thin" now reaches
all six (README §1116): the terminal door, the window, the browser door,
the agent door, the bridge and the a2ui door. The **transports** — the MCP
library and the control channel — are not doors, and the **studio** is a
**host**: its entry point is a front end, and its library is a command
book.

**The parity matrix is kept, not kept by hand.** The table is written — the
six doors side by side, cell by cell — and **every cell that says
something names the test that proves it**
([`docs/door-parity.md`](docs/door-parity.md)). The outer gate reads the
matrix and checks two things: that a cell which says something names a
test, and that the test it names is **there** — a file under a `tests`
directory, with a function of that name in it. A named test does not drift
when the code moves, and a line does.

What is still **not** checked by the gate is the *cells* themselves — that
is, the gate does not read a door and compare what it does with what the
table says, and it does not check that a named test is *about* the cell it
is in. The **harness** checks the marks (§1132); the gate does not.

**The doors are compared with each other, though.** The parity harness
(`apps/craftkit-parity`, §1128) drives five of the six doors with the same
five questions and says where they differ: the same commands listed, the
same message for the same command, the same plan published, the same word
for the undo, and every door naming the command it refused. It is the harness the survey asked for — a crate of its own and
**four** tables to change, not three: the tree's own layer table, the
outer gate's table, the architecture document and the README. The
**a2ui door** is not in it, because it speaks a2ui's own vocabulary and
there is nothing to compare.

**And the doors are compared with the session** (§1131): the harness asks
a session of its own the same questions, because the doors are compared
with each other and the **first** door is the anchor — so two doors that
are wrong in the same way agree with each other, and the session is what
says otherwise.

**And the matrix's marks are live** (§1132): the harness reads
`docs/door-parity.md` and compares each cell's **mark** with what the
door did, so a cell that says a door publishes a plan and the door
published none is a difference that names its line. And a door that does
not prune its list must list **everything** the session has: the
**bridge** — which runs only what it lists — is the one door that prunes.

What is left is the **words** in a cell read by a person, and that is
**not** a defect: the harness knows the tick and the dash and not whether
"✓ as a command" and "✓ the size only" are the right words, and the three
columns it does not ask about — the schema, the journal and the document's
tree — are still a reader's job. Nothing in the tree is broken by a table
that drifts, and the cells that matter most are each proved by a test the
tree runs.

**And the bridge's protocol changed** when the bridge became thin:
`resources/list` carries the **manifest** now and not the evaluator's ids,
because the manifest is the door that names every evaluator and the
registry is not a door at all. The bridge is a **proof** and not a
product, and a proof that changes shape is cheap to change now and would
not be later.

---

## 5. What the design honestly does not do

These are the README's own honest notes, and they are still true of the tree:

- **The gate holds a name to account, and not a behaviour** (§1442). The
  rules for commands, kinds, layers, formats, evaluators, panels, tools,
  migrations, limits and promise bounds are about the **name**: the gate
  reads the tree as text, does not run cargo, and cannot tell a test that
  runs a command from a test that writes its name in a string, or a test
  that exceeds a bound from one that names it. The decision is that the
  rule stays a name rule — the gate is a reading that runs without
  compiling the tree, and the proof of behaviour is each crate's own test,
  which a name rule points a reader at. What would reopen it is a claim
  that no test proves, where a stronger rule would be written for that
  claim alone.
- **A protocol test's breaking change is a name, and making the change is
  the writer's** (§1447). The eleventh rule holds `PROTOCOL_TESTS` to the
  doors' and transports' test files in both directions — a listed file
  not in the tree and a door's test not listed are both findings — and
  holds every row to a non-empty change that would break the test, a
  sorted listing and no file twice. It does not make the change and watch
  the test go red: that is the human check the upstream's conformance rule
  asks for and the gate's own spirit asks for elsewhere, and a text rule
  cannot run a test. The set is every test file under the `tests/` of the
  six doors and the two transports, and a test that lives in a library
  crate (a battery, the studio) is not a protocol test of a door.
- **The linker is part of the design.** The anchor macro is what keeps a
  plugin in the binary. Without it, the plugin's contributions are missing and
  nothing says so.
- **A run-time command is declared, and there is no macro for it.** The
  SDK writes the fields and the reader (§1120), and what is left is the
  leak: a run-time command's names are `&'static str` and a name that
  arrives at run time cannot be static, so each one is leaked once. The
  leak stays, and that is a decision (§1442): the name is a `&'static str`
  in the SDK's declaration, a run-time name is bounded by the number of
  commands a program declares, and an owned string in the declaration
  would change a surface every compiled command uses; what would reopen
  it is a program with many run-time commands or a plugin that unloads.
- **A run-time command's declaration is checked against the call, and not
  against its body.** The **kind** is checked: the session refuses a value
  that is not of the kind the command declared, so a command that declares
  a text and reads a number is refused at the door (§1124). A compiled
  command is not refused this way — the compiler writes the reader and the
  declaration from the same struct — **unless** a kind says it takes a
  string and its own reader does not, which is a convention on the kind
  and not a promise of the compiler (§1129). The **required** flag is checked
  against the **call** (§1126): a parameter the declaration says is
  required and the caller did not give is refused. What is **not** checked
  is the flag against the **body**: a body that ignores a parameter it
  declared is not visible to the engine. The **other spelling** of a parameter with two
  carries its own kind now, and the schema publishes each spelling with
  its own shape (§1125) — and it carries it on **every** path: the
  hand-written declaration, the a2ui derive and the subprocess plugin all
  say what each spelling takes (§1129).
- **`mutates` and `undoable` are two flags, and the derive refuses only
  one combination.** A command that is undoable and does **not** change
  the document is refused by the macro — there is nothing to undo. A
  command that changes the document and says nothing about undoing is
  **allowed**: it changes the document and leaves no history, and the
  session judges it by the document and not by the flags. The two flags
  are consistent, and a run-time command declares both the same way.
- **A test file that is a copy of another is caught; a copy that differs
  by a byte is not.** The rule compares the bytes (§1130). An empty test
  file — one that holds only whitespace — is a finding of its own now
  (§1432): it carries no test, and a test file with no test is a lie
  about coverage. A file that holds no test and some other text is caught
  too now (§1441): the rule reads the text and looks for a test attribute
  (`#[test]` or an attribute whose path ends in `::test`), so a file that
  holds a comment, prose or a helper and no test is a finding. What stays
  is that the rule reads text and not a program: a test generated by a
  macro the file never names is not seen, an attribute in the
  `cfg_attr` form is not read as a test, and the rule reads the crates
  and the **xtask**, and not anything else.
- **A command that no test names is caught** (§1133): the outer gate reads
  every command the tree declares — the batteries' rows through the index,
  which knows the macros they are written with, and the kit's own from the
  crates that are not batteries — and says the ones that no test names.
  The rule is about the **name**: a test behind a feature flag still names
  the command, and a test that runs every command in a loop names none.
- **A kind that no test names is caught** (§1134): the same rule, read over
  the tree's **kinds** — a node kind or an evaluator — and a kind is named
  rather than run, so the rule is even weaker than the command's: a kind
  written about in a string is a kind the gate counts, and a kind that is
  created and read in a test is a kind the gate cannot tell from one that
  is only written about.
- **One name, one number — the private caps too** (§1160): the rule
  read the **published** caps and not the private ones, and the private
  ones were where the clashes were: the tree's published caps were
  already one name and one number each, and twenty-three private groups
  were not — the film battery's three `MAX_SIZE`, the grid battery's
  five `MAX_CELLS` and two `MAX_POINTS`, the pdf battery's five
  `MAX_DEPTH`, and more. The rule now reads every cap of a crate. The
  private caps stay private: the rule holds them to one name and one
  number and to nothing else, and nothing asks a test to prove them.
- **The rule asks for the name in the code** (§1159): a cap named in a
  comment is a name, and a cap named in the **code** of a test is a cap
  the test uses. Sixty-nine of the tree's caps were named in prose and
  in no code, because the batteries' caps lived in private modules and
  a test could not use one: the test said "a title over `MAX_PART` is
  refused" and typed 1 025 where the bound was 1 024, so a change of
  the bound would have left the test proving nothing. The batteries
  publish their caps now, the tests use them, and the rule reads the
  code view of the tests.
- **Five names that were two caps each are one cap each** (§1159): the
  prose battery had a `MAX_LABEL` for its captions and one for its
  figures, an `MAX_ENTRY` for its authorities and one for its index, and
  a `MAX_LEVEL` for its contents and one for its outline; the film
  battery had a `MAX_TEXT` and a `MAX_CUES` twice each. They are named
  apart now, and the tree keeps **one hundred and eleven** caps under
  one hundred and eleven names — the count of §1156 was the count of
  *names*, and five of them were two caps each.
- **One name, one number — the whole tree** (§1169): the rule of §1144
  and §1160 was **inside** a crate, and the tree published ten names
  that two crates published each: `MAX_DEPTH` in three, and nine more in
  two each. The §62 promise that two crates may not publish one bound's
  name was broken by §1159 — the batteries published their caps, and the
  cap registry never saw them, because a cap is not a registered bound.
  The rule now holds the **whole tree**: a published cap's name belongs
  to one crate, the gate says the ones that do not, and ten names are
  named apart. What stays: a **private** cap may still share a name with
  another crate's — it is not a promise, and nobody may rely on it.
- **The rule holds every crate to its own caps** (§1158): the rule of
  §1141 held the **kit's** limits to a test anywhere in the tree, and
  §1145–§1156 brought every other crate's caps under a test by hand.
  The rule now asks **each crate** for the proof of **its own** caps —
  its test files and the test parts of its own source — and the promise
  bounds follow the same rule. The tree was already ready: every
  crate's caps were named by that crate's own tests, so the rule was
  made strict without changing a behaviour. The other rules still ask
  the whole tree: a battery's command may be run by the studio's test,
  and that is the proof the tree wants.
- **The blind spot is closed** (§1157): the rule that reads the tree's
  caps — and its commands, kinds, migrations, panels, tools, evaluators,
  layers, formats and promise bounds — read the test **files** of the
  tree and not the `#[cfg(test)]` modules of its source, because it read
  the production code and could not tell a unit test from the code
  around it. The reader already knew the difference — it has to, to cut
  the tests out — and the rule now asks it for the other half: a cap
  named only by a unit test is no longer invisible to the tree's own
  gate. What stays is the weakness the tree already knows: a name in a
  comment is a name, and a name in a string is a name, and the unit
  tests widen the surface the rule looks at.
- **Every published cap in the tree is named by a test** (§1154–§1156,
  §1158, §1159): every published cap in the tree is named by a test, and
  **how many** there are is written once, in the README's counted block,
  which the gate checks (§1180). The last four were the two of the fixtures
  and the two of the kit: the fixtures' caps were named by their own
  unit tests and by nothing else, and the kit's two were proved by the
  **studio's** tests and by the **window's** — a proof in another
  crate's house. The kit has a test of its own for both now.
- **The rule that reads the tree's caps had a blind spot** (§1156): it
  looked in the `tests` of a crate and not in the `#[cfg(test)]` modules
  of its source, because it read the production code and could not tell a
  unit test from the code around it. A cap that only a unit test names
  was invisible to it — the two fixtures' caps were. The blind spot is
  closed (§1157): the reader hands back the tests as well as the
  production code. What stays is the weakness the tree already knows: a
  name in a comment is a name, and the unit tests widen the surface the
  rule looks at.
- **The camera's zoom is a third deliberate clamp** (§1156): a zoom
  above `MAX_ZOOM` is clamped, and the camera says so in its own
  words. The tree now has a test of its own for it. The art battery's
  rate and the sound battery's repeat count are the other two. **§1177
  settled the half of it that was open**: the camera says when it held
  a zoom (`Camera::set_zoom` returns it and `view.restore` answers
  `clamped`), and the camera's note about a zoom that is not a number
  was wrong — the code moved the camera to one, and the test passed
  because the camera was already at one. It does not move for it now.
- **The midi crate's caps are named** (§1152): the tracks of a file, the
  events of a file and the velocity of a note are each named by a test
  beside the crate. The **budget of the events** is one budget for the
  whole file and not one per track, so a file of many tracks is refused
  for its events and not for its tracks. The operation that changes how
  hard a note is struck said in one breath that a velocity outside the
  range is refused and that the tree clamps it; the tree refuses, and
  the doc says so now.
- **The zip crate's caps are named; the entry cap is gone** (§1153,
  §1428): the size of a part is proved by a package that claims a
  part of more than the bound, and the tree reads none of it. The
  **number of the entries** was a cap of two hundred thousand, above
  the count the format's sixteen-bit record can hold, so it could
  never be reached — a package whose count fills that number keeps its
  numbers in the **ZIP64** record, and this reader refuses that one.
  The dead cap and its check are removed: the format is the bound on
  the count, and a package at the marker is refused as ZIP64. The
  **total** a package may inflate to is a gigabyte of real bytes, and
  the tree counts the bytes it has read: the bound is reached only by
  reading a gigabyte, and that is not a test the tree runs. The owner
  has decided the part and total caps stay, so this one is recorded as
  a bound the tests do not reach rather than lowered.
- **The audio crate's detectors say when they stop** (§1151): the
  onsets, the transients and the notes of a sound are a reading — the
  items that were found and whether the detector stopped at its bound —
  and the sound battery's answers carry the flag. A pitch **above** the
  detector's bound was given as a **wrong** pitch, an octave below the
  tone, because the search started at the bound and could not see the
  period of such a tone; the search sees it now and refuses it, which
  is what the crate's own words say ("a frame that cannot carry a
  pitch has no pitch rather than a wrong one").
- **A bound that could not be reached is settled** (§1423): the
  loudness meter held state for sixty-four channels while the tree's own
  reader of a sound refuses more than **eight**, so the meter's bound
  could not be reached through the tree, and nothing said which of the
  two bounds was the right one. The meter now holds state for eight
  channels — the reader's own bound — and its own test proves the bound
  with a meter of eight and one of nine. The sound battery still refuses
  a material with too many channels rather than measuring it with fewer;
  a caller of the sound reader with a limit of its own still meets the
  meter's bound of eight.
- **A cap that no test can reach** (§1151): the pitch detector reads
  two million frames of two thousand samples each, and the sound it
  would take to reach that is larger than the machine that runs the
  test. The test names the cap and says what the tree reads; it cannot
  say what the tree would read. The kit had a second such cap,
  `MAX_RESUMES`, and §1425 removed it rather than keep a bound that
  could not bite.
- **The xlsx reader's bounds now say what they do** (§1150): the bags
  of a file, the outline of a row and the columns of a sheet are read
  against a bound, and the file is told when the bound bites — the
  rule of §1146 and §1147, held to the xlsx reader. Three of the six
  bounds already said so; the other three were silent. The **bags were
  never read at all**: the reader asked for a relation of the kind
  `FeaturePropertyBag` and the kind of a relation is the last word of
  its type, which is written `featurePropertyBag`; the name is
  compared without regard to the case of its letters now, and the
  checkboxes of a file are read for the first time.
- **A cut is still a cut** (§1150): the outline of a row deeper than
  `MAX_OUTLINE` is cut to the limit and the file is told, and the
  columns of a sheet past its width are not read and the file is told.
  The file is read, not refused: the answer holds the truth of what
  was read, and the truth of what was not is in the warnings beside it.
- **The batteries' caps are published and named** (§1149, §1148,
  §1158, §1159): **every** published cap in the tree is named by a test
  beside the crate that keeps it. What §1148 and §1149 recorded — that
  fifty and thirty-two published caps in seventeen crates were named by
  no test — was closed by §1158 and §1159, which published the
  batteries' caps and asked each crate for the proof of its own. The
  caps a battery keeps **inside itself** are not the tree's rules: the
  rule holds a private cap to one name and one number and to nothing
  else (§1160). **How many** each battery publishes and keeps is written
  once, in the README's counted block, and the gate checks it (§1180).
  What stays is the rule's own weakness: the rule is about the **name**,
  so a cap named in a comment is a cap it counts, and a cap that
  **cuts** rather than refuses is named by the same test as one that
  refuses.
- **An address past the sheet was a cell** (§1149): a sheet is sixteen
  thousand columns wide and a million rows tall, and the reader of an
  address did not check either, so `XFE1` and `A1048577` were cells of
  a sheet that has neither. The address is refused now. The caps of the
  sheet's size are read in the **formula** path, and the two paths did
  not agree.
- **Two docs of the grid battery said the tree clamps** (§1149): the two
  caps of a fraction's denominator said "the tree clamps to it", and the
  tree refuses — a denominator with too many digits is not a fraction,
  and a code that is not a fraction is not a format. The docs say what
  the tree does now. A cap that is read only on one path is a cap with
  two doors: the digits of a **free** denominator are bounded by one cap
  and the value of a **fixed** one by the other.
- **The prose battery's caps are named, and so are the other
  batteries'** (§1148, §1158, §1159): every published cap of every
  battery is named by a test beside the battery. The outer gate's rule
  reaches only the **kit** (§1141), so nothing held a battery to it when
  §1148 was written; §1158 and §1159 gave every crate the rule and its
  own proof, and no published cap in the tree is now named by no test.
  **How many** each battery has is written once, in the README's
  counted block, and the gate checks it (§1180). The rule is about the
  **name**, and some of those caps cut rather than refuse — the chain
  of the styles is cut at `MAX_STYLE_CHAIN`, and a label is truncated at
  `MAX_LABEL` — so naming them is not the same as refusing them.
- **A source's title had no bound** (§1148): the parts of a source were
  bounded — the author 256 characters, the year 32, the tag 64, the
  other parts 1 024 — and the title was whatever a reader sent. The
  title is bounded now, at `MAX_PART`, and the test that claimed it was
  bounded found the hole because it did not pass.
- **The readers of the pdf battery now say when they stop** (§1146,
  §1147): the JavaScript name tree, the structure tree, the marked
  content, the figures, the comments and the attachments each read their
  tree to a depth, and each now **says** that it stopped — the
  JavaScript in the list of what it skipped, the other five in a
  `truncated` field of their answer. The flag is a flag and not a note:
  it says that the reader stopped and not *what* was not read. The
  outline's items said what they did not read (§1166), and the pdf
  battery's image pixels say the bound was hit (§1422): the cap is
  published as `MAX_PDF_IMAGE_PIXELS` and the three commands that read
  the samples of an image name the bound when it stops them.
- **One name, one number** (§1144): the `lists` phase reads the caps
  of every crate and says a name that is declared with two different
  numbers — the same rule the kit's own bound registry holds between
  crates, held inside one. It compares the numbers as they are written:
  two caps that hold the same number and spell it differently are the
  same number, but nothing checks that the two are the same kind. When
  §1144 wrote the rule it read the **public** caps only, so a private cap
  that shared a name with a public one was invisible to it: the editing
  battery's `MAX_INDENT` was 1 584 points and the paragraph's was 10 000,
  and the private one is `MAX_EDIT_INDENT` now (§1148). The same happened
  in the grid battery, whose private caps for the text of a cell and of a
  word were both `MAX_TEXT` beside a published `MAX_TEXT` of ten
  thousand: they are `MAX_CELL_TEXT` and `MAX_WORDS_TEXT` now, and the
  prose battery's private `MAX_LINE_SPACING` is `MAX_EDIT_LINE_SPACING`
  (§1149). The rule of §1160 reads every cap of a crate, published or
  private, now (§1430). The rule compares the **name and the number**, and
  not the kind of the constant: decided §1442 — a cap is a literal a
  reader compares, two caps of one name hold one number, and the type a
  crate stores it in (a `usize` for an index, a `u32` for a field of a
  format) is the crate's own representation; what would change it is a
  clash in which the kind makes a name ambiguous.
- **The same name means two different numbers — named apart** (§1143,
  §1149, §1160): the prose battery once kept `MAX_SPACE` for ten thousand
  points above a paragraph and three hundred between columns, and
  `MAX_LINE_SPACING` for a hundred in the paragraph and fifteen hundred
  and eighty-four in the editing. The caps are named apart now —
  `MAX_PARAGRAPH_SPACE` and `MAX_COLUMN_SPACE`, `MAX_LINE_SPACING` and
  `MAX_EDIT_LINE_SPACING` — and the rule of §1160 holds every cap of a
  crate, published or private, to one name and one number.
- **The tree clamps in three places, and all three are deliberate** (§1142,
  §1145, §1156, §1177, §1430): the art battery **clamps** a rate outside
  the domain's bounds, the sound battery **clamps** a repeat count into
  its bounds, and the camera **clamps** a zoom to its own caps. The house
  rule says an out-of-range parameter is an error and not a silently
  clamped value, and these are the three places the tree does not do it.
  Each is documented in the code itself — the rate is "the application's
  rule", the count is "a knob and not a fact about the material", and the
  zoom has the camera's own `MAX_ZOOM` — and each is recorded here rather
  than changed: a clamp the tree's own documentation promises is a
  decision, and changing it is the owner's. A test says what each knob
  does. **§1177 settled the half of it that was open**: the clamps stay,
  and each of them now answers `clamped` when it held its value, so a
  clamp is no longer silent. What stayed open was whether a knob should
  be a refusal at all, and the owner has decided that it is not.
- **A cap in a private module was textually public and practically
  private** (§1142): the batteries' caps were `pub const` inside private
  modules, so the outer gate read the text and saw a promise while no
  caller could name the number. The rule of §1141 therefore reached the
  **kit** and not the batteries. The batteries publish their caps at
  their roots now (§1159), and a **private** cap is a private cap: the
  rule holds it to one name and one number and to nothing else
  (§1160), and nothing asks a test to prove it.
- **A limit that no test names is caught** (§1141, §1149, §1158, §1427):
  the rule reads every public limit — the constants whose names say they
  are one, `MAX_…` and `…_LIMIT` — over the kit and over every crate, and
  the rule is about the **name**, so a limit named in a comment is a limit
  the gate counts. The rule began with the kit (§1141); it reaches the
  batteries and the libraries now, and every published cap is named by a
  test of the crate that keeps it. What it still does not say is that the
  test **exceeded** the cap; it says the cap is named.
- **The answer bound cannot bite** (§1141, §1425): the kit kept a bound
  on the number of questions a command may ask and a bound on the number
  of times it may be answered, and the two were the **same number**.
  Every question is one answer, so one of the two could never refuse
  anything. The duplicate is gone: `MAX_QUESTIONS` is the one bound, and
  a command that asks `MAX_QUESTIONS` questions and finishes is answered
  that many times and is not refused. A limit that cannot bite is not a
  limit the tree keeps.
- **A bound that no test names is caught** (§1139): the same rule, read over
  the tree's **promise bounds** — the ones whose name says what they
  bound, `MAX_…_BYTES`, `MAX_…_MEMORY`, `MAX_…_STEPS` — and the rule is
  about the **name**. A cap on a count of entries is the program's own
  business and is not a promise, and the tree's own gate makes the same
  distinction. The rule says the number is named by a test; it does not
  say that the code refuses what is over it.
- **An evaluator that no test names is caught** (§1138): the same rule, read
  over the tree's **evaluators** — the gestures about the whole document —
  and the rule is about the **name**, so an evaluator named in a comment
  is an evaluator the gate counts. An evaluator is also a **kind**, so the
  kinds' rule held it to account twice; the evaluator's own rule is what
  holds the kit's own node count, which is written as a static and is not
  a kind at all.
- **A layer that no test names is caught** (§1138): the same rule, read
  over the tree's **layers** — the groups of contributions that depend on
  each other — and the rule is about the **name**. The core layer is
  written as a static and is read as one.
- **A format that no test names is caught** (§1138): the same rule, read
  over the tree's **formats** — the versions of the document format — and
  a format's name is its **tag**, not a word of its own.
- **The reader of the layers, formats and evaluators is a reader too**
  (§1138): it reads a static that writes its specification as
  `id: "…"` or `tag: "…"`, and it reads the **production code** only. A
  static that writes its name another way is a specification the gate
  cannot see, and nothing says so. A **mention** of a specification is
  not one either: the reader reads the block that opens after the name,
  and a type annotation that names a specification — the kit's own
  session holds a registry of evaluators and says so in a type — is not
  a specification. The reader said otherwise once, and the gate reported
  an evaluator and a layer that are not there (§1140). The reader is the
  tree's own spelling and that spelling is the contract (§1442): a layer,
  a format and an evaluator are written as a static whose literal carries
  `id:` or `tag:`, the reader's own tests hold it to the tree as the tree
  is written today, and a static written another way would be a new
  spelling that the test teaches the reader about when it is written, not
  a silently counted one. What would reopen it is a specification written
  in another form that the gate misses.
- **Every evaluator is proved beside the battery that owns it** (§1138):
  all eighteen of the tree's evaluators are proved by a test beside the
  battery that owns them. What the proof says is the **answer** — the
  area, the count, the end of a track — and not that the evaluator
  answers every document it could be given.
- **A tool that no test names is caught** (§1137): the same rule, read over
  the tree's **tools** — a gesture that runs a command — and the rule is
  about the **name**, so a tool named in a comment is a tool the gate
  counts. The rule does not say that the gesture works: a tool that names
  a command that is there can still be a gesture that does nothing
  useful, and nothing checks the pointer or the keyboard.
- **The reader that finds the tools is a reader too** (§1137): it reads the
  tools a battery declares, where the attribute is at the start of its
  line, and it reads the **production code** only — so a tool written in a
  test is not a tool the tree has. The derive crate's own test holds a
  tool declaration in a string, and a reader that counted it would hold
  the tree to account for a tool that does not ship.
- **A panel that no test names is caught** (§1136): the same rule, read
  over the tree's **panels** — a battery's own window of commands — and
  the rule is about the **name**, so a panel named in a comment is a panel
  the gate counts.
- **A panel shows only its own layer's commands** (§1136): the rule that a
  plugin may not depend on another plugin is now a rule about **data** as
  well as about Cargo. The rule is about the **layer**, not the crate: a
  panel may show a command of a layer it requires, and two batteries that
  shared a layer would be two batteries the rule could not tell apart.
- **A migration that no test names is caught** (§1135): the same rule, read
  over the tree's **migrations** — the steps from one version of a file
  format to the next — and the rule is about the **name**, so a step
  named in a comment is a step the gate counts. The rule does not say that
  a document of every version survives being written and read back with
  everything that version can carry.
- **The reader that finds the kinds is a reader too** (§1134): it reads the
  kinds a battery writes **through a macro** — the macro's pattern says
  which argument the kind's id is, and the call says what it is — and it
  reads the production code only, so that a kind written in a test is not
  a kind the tree has. A kind declared in a way the reader does not see is
  a kind the gate cannot hold to account, and the gate's own tests are the
  only thing that says the reader sees what it says it sees.
- **A session built by hand is filtered by layer now** (§1421): a session
  made from a registry knows every layer that is linked in — the same way
  it knows the commands and the kinds — and refuses to run a command whose
  layer it does not know, with the same refusal `Session::register` gives
  when a command arrives in a missing layer. What was wrong: `Session::register`
  refused a command whose layer was not linked in, and every door builds
  its session with the ecosystem's layers, but a session made from a
  registry held what it was given and nothing checked the layer of a
  command that was already there when the session was built.
- **The `Either` is a compromise.** One parameter with two spellings of
  different kinds cannot be a single typed value, so the command is handed
  whichever half arrived and decides what to do with it.
- **A subprocess plugin's metadata is leaked, once.** A command's labels are
  `&'static str` and a subprocess plugin's labels arrive at run time, so they
  are leaked when the plugin is loaded (`crates/craftkit-sdk/src/plugin.rs`).
  The leak is bounded by the number of commands the plugin has, and once each.
  The decision of §1442 covers it too: the names stay leaked once each;
  what would reopen it is a plugin that unloads or a host with many loaded
  plugins.
- **A subprocess plugin is not checked by the compiler.** Its catalogue is
  data, and a mistake in it is refused when the plugin is loaded. What
  the catalogue now carries is each parameter's kind, its leniency and a
  pair's second kind (§1129), so the host checks the plugin's **call**
  against the plugin's own **declaration** — and the plugin's body is
  still the plugin's business.
- **A kind's `ACCEPTS_TEXT` is a convention, not a guarantee.** The
  compiler writes a compiled command's declaration and reader from the same
  struct, but the constant that says "this kind takes a string as well"
  is the kind author's own word, and a kind that says it and whose reader
  does not take one is refused at the door (§1129).
- **JSON Schema's "integer" admits `3.0`.** The reader takes a whole
  number, and the schema's word for that is `integer`; a caller that sends
  `3.0` passes the schema and is refused by the reader (§1129).
- **A test's scratch comes back when its thread ends, and not before.** A
  test that panics still ends its thread, and the thread's own storage is
  dropped as it dies, so a panicking test's scratch comes back too (§1426,
  proved by a test beside the crate). What is left is a process that is
  killed outright — an abort, a signal, a power cut — where the storage is
  never dropped and the scratch of that run stays behind. Before §873 the
  tree's tests left **everything** behind, so this is a smaller hole and
  not a closed one. The thread-end cleanup is the contract, and that is a
  decision (§1442): a killed process cannot run code, so the tree does
  not add a cleaner for a dead process's storage; what would reopen it is
  a test runner that runs a hook on abort and a home for that hook.
- **The outer gate's own scratch is left behind on purpose.** The `xtask`
  writes what a test wrote into `/tmp/craftkit-xtask-tests` and leaves it
  there, so that a person can look at it; the folder is emptied when the
  next run owns the name, and the name carries the process id, so a folder
  of an older run is still there. The tree's seventh rule ("a test does not
  litter") reads the crates of the tree and not the `xtask`, which depends
  on nothing of the tree's own.
- **The wire protocol is a decision, not a derivation.** Newline-delimited
  JSON was chosen because it is trivial to write in any language.
- **The bridge is a proof, not a product.** It speaks JSON-RPC over stdio
  because that is the cheapest way to show a second front end over the same
  registry.
- **The plan is a value, and the window draws it.** The window shows the
  plan's items — the node, the kind and the value — and the plan itself
  is the **command's** work (`doc.plan`) and not the door's. There is no
  separate rule that checks a plan, and that is a decision (§1442): the
  plan is what the command said it intends, the model's rules are applied
  to the document when `Session::execute` runs the command, and a rule
  over the plan would be a second vocabulary for the same document. What
  would reopen it is a consumer that must accept a plan without running
  it — a pre-flight check — and then the rule belongs to that consumer or
  to the SDK.
- **The third door does not exist on the web.** A subprocess plugin needs a
  process, and `wasm32-unknown-unknown` has none.
- **The document model is still small.** The *seam* is the thing being
  demonstrated: a version is a contribution, a step is a contribution, and the
  chain is checked. A document worth versioning is a different piece of work.
- **The survey of the tree's bounds (§1170) named the stops that did not
  say so, and the arcs after it have taken them.** Fifteen batteries
  keep two hundred and twenty-three bounds and the kit and the
  libraries seventy-seven more; every one of them was read with a
  written contract, and these are the ones that did not say that they
  stopped — with the arc that took each of them:
  - **pdf** — §1172 fixed the two walks: `pdf.page.attributes` stops
    the walk up `/Parent` at `MAX_ANCESTORS` (sixty-four) and
    `pdf.form.flatten` and `pdf.comment.flatten` stop the walk over the
    pages at `MAX_DEPTH` (sixty-four), and all three answer
    `truncated`.
  - **prose** — §1172 fixed the chain: `prose.style.character.read` and
    `prose.block.character` stop the chain of base styles at
    `MAX_STYLE_CHAIN` (thirty-two), and both answer `chain_truncated`.
  - **grid** — the `SUMIF` family cuts a criterion at
    `MAX_CRITERION_UNITS` (two hundred and fifty-five) before it
    matches, where the single-criterion case refuses it: the code says
    so in its own words and the tests prove it, so it is a rule and not
    an accident. The **solver** answered **"optimal"** when its branch
    and bound stopped at the bound of the tree before it had proved the
    answer was the best one — that was a lie, and §1171 fixed it: a
    solution that was not proved is "feasible" and the answer carries
    `converged`. The **goal** now says when its search stopped
    (`truncated`), though the search halves its range and so comes
    within the bound long before it is reached. Two of the survey's
    claims were **wrong**: a group's level cannot be deeper than the
    tree's own (the commands refuse it and the xlsx reader cuts it
    with a word), and a cell's spill cannot reach `MAX_SPILL` (the text
    runs over the columns of the page it is drawn on, and a page holds
    about eight columns).
  - **fx** — §1172 fixed it: `fx.time.step` holds the frame at
    `MAX_FRAME` and answers `clamped`, the same shape as the film
    battery's playhead, which §1170 fixed.
  - **text** — §1175 fixed it: a metric run longer than `MAX_RUN`
    (eight characters) is kept and never used, and the measurement of a
    paragraph now answers `runs_ignored` — the number of the metric's
    runs that are too long to be used. The run is still kept rather than
    refused, and that is the tree's rule and not an accident: the bound
    is on the work and not on the table.
  - **vector** — §1174 fixed it: `vector.path.erase` samples a contour
    at no more than `MAX_VECTOR_SAMPLES` (four thousand and ninety-six)
    however fine the eraser is asked to be, and the geometry is coarser
    than the caller asked for. Both of the battery's erasers answer
    `clamped` now, and the clamp is reported only when there is
    something beyond the bound. What is still true: the samples are
    **held** rather than the erase refused, so a caller who needs a
    finer walk than the bound allows cannot have one — and the answer
    says so.
  - **image** — §1173 fixed it: the head of a picture is read up to
    `MAX_IMAGE_HEAD_BYTES` (a mebibyte), the reader says whether the file
    is longer than the bound, `image.add` and `image.measure` answer
    `head_truncated`, and a refusal of a head that was cut names the
    bound. The **grid** battery reads a head the same way and says so
    too (`MAX_GRID_HEAD_BYTES`), and the **a2ui** plugin reads a picture
    up to `MAX_A2UI_PICTURE_BYTES` and does not read one beyond it.
  - **The deliberate departures stay deliberate, and they say so**:
    §1177 fixed the three of them — the art battery's rate, the sound
    battery's repeat count and the camera's zoom are held rather than
    refused, and each of them now says that it held its value. What
    stays is the shape: a knob's domain is the knob's, and "as fast as
    the tree allows" is a request that means something.
- **A reader that stops at a bound must say that it stopped, and the
  batteries say it.** The pdf and xlsx readers and the audio crate's
  detectors say it now (§1146, §1147, §1150, §1151); the grid battery
  says it too (§1161, §1163, §1164), the prose battery's accessibility
  check says it (§1162), the sound battery says it when it cuts a name
  (§1165), the pdf battery's outline and its hidden report say it
  (§1166, §1168), the prose battery's table of figures says it (§1167),
  and the film battery says it when it holds a playhead or cuts a
  caption file's pairs (§1170). The **kit's own head reader** says it
  now, and so do the three callers of it: the image battery, the grid
  battery and the a2ui plugin (§1173). The **vector** battery's erasers
  say it too, though theirs is not a read but a walk (§1174). The **rest**
  of the batteries were surveyed in §1170 with a written contract, and
  the stops they do not say are named in the list above; **none** of them
  is open now — the text battery's metric says how many of its runs it
  ignored (§1175). The tree does not add a generic check for a silent cut,
  and that is a decision (§1442): a cut is a semantic event — a clamp, a
  truncation, a skip, a bound that stops a walk — written in as many ways
  as there are readers, and a text rule over the code would either miss
  cuts or flag correct code. Each reader's answer and its test are where
  its stops are named; a silent cut found is a defect fixed with a test
  beside the battery. What would reopen it is a cut found that the
  battery's tests did not see.
- **A picture is memory, and the tree's bound for it is the kit's.**
  The **pixels** of a picture are four bytes each, and they are read
  before anybody knows how big the picture is: a file that says it is a
  hundred thousand by a hundred thousand pixels is a bomb. So the kit
  says how big a picture may be — `MAX_PICTURE_PIXELS` (sixteen million
  and some), `MAX_PICTURE_SIDE` (eight thousand and ninety-two),
  `MAX_PICTURE_BYTES` and `MAX_PICTURE_DECODE_BYTES` — and every reader
  in the tree is given that bound: the image battery, the grid battery's
  PDF export, the a2ui plugin and the studio's snapshot read a picture
  under it, and a picture past it is refused. The tree's **tenth rule**
  says so, and a file that decodes a picture without a limit of its own
  is a finding.
  What is still true: the **decoders' own defaults** are generous — the
  PNG reader will inflate to half a gigabyte and the JPEG decoder will
  take eight — because a library's default is the caller's choice, and
  the tree's rule is that a program in this tree states its own. That
  stays, and that is a decision (§1442): every reader in the tree passes
  the kit's own bound explicitly, and a library's default is not a limit
  the tree promises; what would reopen it is a decoder with no limit
  parameter. And the
  tree's two largest remaining promises are not pictures: a **zip** part
  is read up to `MAX_ZIP_PART` (512 MiB) and a package up to
  `MAX_TOTAL` (1 GiB), and a **sound** is read up to 256 MiB of samples,
  which is about half a gigabyte of memory once the samples are split
  into their channels. **The owner has decided that the caps stay**: they
  are the tree's stated bounds for a package and a recording, a reader
  past one refuses the file by name rather than reading part of it, and
  they are not lowered to the picture's bound. The decision is recorded
  rather than reversed, and a change to either number is a new decision.

---

## 6. Things this tree has not been asked for

Not gaps in the design — things nobody asked for. Each one is a **decision**,
recorded with what is built today, what is not, and what would change it.
**The list is empty now.** The toolbar was on it until §1433 built it, the
code-mutation entry until §1438 built the tree's own instrument, the AU
battery until §1439 gave AU a portable class-info property and the tree a
battery over it, and the plugin-format entry until §1440 made the three
format doors refuse a library that does not carry the tree's own dialect
marker. The last decision is recorded in README §1440: the formats stay the
tree's own dialect, written from the published specifications; a
third-party host is not built and is not promised.

---

## 7. Things the README has claimed and the tree has since changed

The README is a build log, written in order, and some of its early sentences
have been overtaken by later sections. The ones that matter to a reader who
comes to the tree cold:

- **"A trust statement for the doors" was listed as built.** README §1184's
  "What was built" named a trust statement for the doors; until §1444 the
  sentence lived in that record only and was not a house rule, and it was
  not true of every door: the bound lived in the application for the MCP
  door (`apps/craftkit-mcp-server/src/main.rs`, four MiB) while
  `crates/craftkit-mcp/src/lib.rs`'s `handle_line` took an unbounded
  `&str`, and the other doors held theirs in their own crates or apps. The
  ground check in §1443 records that none of the survey's rows had arrived
  (§10 of `docs/survey-ag-ui.md`); the rule became a house rule in §1444 —
  what comes in over a door is untrusted input, bounded before it is read
  and typed before it is run — and `craftkit-mcp` publishes
  `MAX_MCP_LINE` and refuses an over-long line itself, so the sentence is
  true of every door now.

- **"A commit points at the section that describes it."** `CONTRIBUTING.md`
  says the message ends with the README section's number — `feat(cad): the
  table of a drawing — §1600`. When §1429 counted the history, the tree
  had **2 846** commits: **2 520** carried one in their subject, and
  **326** did not (§1429, §1431). Those are the
  tree's early history, before the sections were numbered (**215** of
  them, in three runs between the twentieth and the twenty-ninth of
  October), the arc that moved the v2 tree to the repository root and
  read a2ui against it (**65** of them, between the eleventh and the
  twenty-fourth of November), and a December run (**46** of them, on the
  first, fourteenth, fifteenth and sixteenth of December): six of those
  name their section in another spelling, as `(s1265)` or a range, and
  the rest name what they touch instead. A later arc moves those numbers;
  the note is a snapshot of §1429 and not a count of today. The October and November
  commits named what they touched —
  `feat(v2): <what it does>`. `CONTRIBUTING.md` §4 now records them as a
  **dated exception**: the commits that are already in the tree are
  accepted, the history is not rewritten, and a commit made from now on
  names its section. The rule is still the house's; what is relaxed is
  the reading of the past, not the rule itself.

- **"There is no numeric core."** There is now `craftkit-numeric`, a typed
  value (a length in millimetres, an angle in radians), at L3, because a
  length can be a command's parameter and that means speaking the SDK's own
  types.
- **"The old tree's format is not here."** It is still not here: v2's format
  is a **contribution**, with migrations that are contributions, and a version
  chain the ecosystem checks. The old tree's one-file-per-change discipline
  belongs to a tree that is not this one.
- **"The AU's own battery is CoreFoundation's."** That was true through
  §1434, and it is no longer: §1439 gives the tree a **portable class-info
  property** of its own — a four-character code in the tree's namespace
  (`ckci`) whose value is a bounded little-endian serialization of the
  unit's identity, its two stream formats and its parameter values keyed by
  UTF-8 name — and a battery over it (`au.attach`, `au.detach`,
  `au.parameter.set`, `au.state`, `au.process`) whose node carries that
  class info as its state. The format's own `kAudioUnitProperty_ClassInfo`
  is still a CoreFoundation property list and is still not read; what the
  tree carries is its own serialization, refused rather than clamped when
  a name, a count, a format or a value is outside the shapes. What is
  still true is the earlier decision's limit: this is the tree's door, not
  the platform's component manager.
- **"The plugin formats are a shim over a door that is built."** That was
  true through §1434, and it is no longer the open entry it was: §1440
  makes each format's door look first for the tree's own dialect marker —
  `craftkit_clap_dialect`, `craftkit_vst3_dialect` and
  `craftkit_au_dialect`, sixteen bytes each — and refuse a library that
  does not carry it before it reads or calls anything else in it. The
  formats stay the tree's own dialect, written from the published
  specifications, and a third-party host is not built; what changed is that
  the boundary is enforced rather than described.
- **"The code mutation is CI-only", and the tree has no instrument of its
  own.** That was true through §1434, and it is no longer: §1438 adds
  `cargo xtask mutate`, a small explicit table of mutations whose rows are
  held to the source by a test, and the workflow's `mutation` job runs it on
  the runner by name. What is still true is the machine's rule — every
  mutant runs a test suite, so the table is a CI job and not a phase of
  `ci`, and no claim in the README has yet been measured by a mutation
  score. The older sections' sentences (§48, §54, §83) are the build log and
  stand as history; this note is the correction.
- **"The front ends are not built."** The terminal door, the agent door
  (`apps/craftkit-mcp-server`), the bridge, the browser door and the window
  are all built, and all of them reach the same registry; the window also
  draws a **toolbar** now (§1433), made of the tools the ecosystem
  contributes, and the claim row that said there is no toolbar was
  corrected in place.
- **"The plan is a value, not a drawing."** The **window draws it** now:
  the plan's items — the node, the kind and the value — are on the
  window's own panel, and the plan is still the command's work
  (`doc.plan`) and not the door's. What nothing does is **check** a plan
  against a rule (§5).
- **"The two spellings of a parameter are two kinds."** That was true
  for the **compiled** command and not for the rest: the declaration
  carried the second spelling's kind in one builder, and the hand-written
  declaration, the a2ui derive and the subprocess plugin did not use it
  (§1125). It is true on **every** path now: a pair says what each
  spelling takes, the plugin's catalogue carries it, and the schema
  publishes the pair as required (§1129).
- **"Eleven crates keep a published cap."** That was true when §1155
  wrote it, and it stopped being true when §1159 published the
  batteries' caps and the arcs after it gave more crates their caps:
  the tree keeps a published cap in **forty-four** crates, and the
  count of its caps is in the README's counted block, which the gate
  checks (§1180): **276** published caps and **307** private caps
  (§1429, §1439, §1444, §1473–§1481). The claim rows were corrected in place; the history
  of the claim is not in the README.

- **"The README's sections stop at §1180."** They did when §1181 wrote
  it, and the **plans** reserved the ones after it: `docs/plans/` holds
  one plan per project in the family tree, and between them they reserved
  **§1185 to §1420** for **236 arcs**. **Every one of those arcs has
  landed** (§1372 and §1420 were the last two): each section has been
  written, each arc has its row in the port manifest and its row in the
  claim table, and the reservation is filled. **One plan was withdrawn**
  — the vector project's proof of concept — and its two sections went
  with it: §1272 and §1273 are the sound plan's first two arcs, and a
  section that no plan holds is a section nobody will fill. The
  **pdfcraft delta plan** (`docs/plans/pdfcraft-delta.md`) reserves
  §1450–§1461 for the twelve arcs of the 2026-12-27 sync, and **all twelve
  have landed** (§1450–§1461). The **cadcraft delta plan**
  (`docs/plans/cadcraft-delta.md`) reserves §1462–§1467 for the six arcs of
  the same sync, and **all six have landed** (§1462–§1467). The **vectorcraft
  delta plan** (`docs/plans/vectorcraft-delta.md`) reserves §1468–§1472 for
  the five arcs of the same sync, and **all five have landed**
  (§1468–§1472). The **soundcraft delta plan**
  (`docs/plans/soundcraft-delta.md`) reserves §1473–§1480 for the eight arcs
  of the same sync, and **all eight have landed** (§1473–§1480). The
  **designcraft delta plan** (`docs/plans/designcraft-delta.md`) reserves
  §1481–§1488 for the eight arcs of the same sync, and its first arc has
  landed (§1481). What remains open in the tree is the list in this file and
  the families the 2026-12-27 sync still owes, and the README's next section
  is §1482.

When the README and the code disagree, the **code** is right, and this file
records the difference rather than the README's history.

---

## 8. What the surveys left open

The **a2ui survey** read this tree against a2ui and found opportunities
as well as defects. The defects are repaired and the opportunities that
need no product decision are taken (`docs/survey-a2ui.md` §6). What was
left **waited for a question nobody had answered**. The owner has
answered them, and the last one — O10 — is decided in §1442; the answers
are here with their reasons, so that a reader who disagrees knows what
to argue with:

- **O6 — the registry reconciles against itself: closed, and the version
  counter is not wanted.** The **sharpest case** was closed first: a
  session can gain a command while it runs, and every door reads its
  list from the session it runs the commands in, so a door never offers
  a command the session does not have (§1121). The **panel's side** is
  closed too (§1127): a panel is a battery's **contribution** — a fixed
  set of the commands that battery brought — and the commands that are
  not a panel's are the kit's own, read from the session every time the
  window draws. A command that arrives while the program runs is a
  button with the rest. The survey's remedy was a **version counter**
  and a reconciliation step, and the reason it is not wanted is that it
  would be a way of *noticing* what the window already notices — while
  adding a public concept to the SDK's contribution model. The registry
  is **grow-only**, so "disappeared" cannot happen, and a stale id is an
  **error** under the house's own rule rather than something to drop
  quietly. What would reopen this is a registry that can **shrink**: a
  plugin that unloads. The tree has no such thing.
- **O7 — a path resolves to a plain value, inside the SDK: closed as not
  wanted.** The a2ui layer resolves its own paths and the door gets
  plain values, and the gate refuses a front end that names the plan — so
  the *constraint* the survey cared about holds. A **general** API would
  have to say what a path may resolve to, and that is a decision about
  the data model: the tree's own rule is that the document carries the
  payload and the tree is containment and relations, and an API that
  resolves any path to any value is a **second way** to read the
  document — the thing the tree refuses everywhere else ("one source,
  five views"). The cost was **large** and the benefit is unproven: the
  one surface that wanted it has its own resolution, and a second
  surface that needed one would find the SDK's API *and* that layer's,
  and there would be two ways to do one thing. What would reopen this is
  a **second** surface that must resolve paths; then the SDK would have
  one way to do it rather than two.
- **O9 — evals: closed with a posture, and the engine is the scorer.** The
  tree's posture is **no outbound network** and **no credentials in the
  kit**, and that is a property of a scaffold meant to be copied: a tree
  whose every copy can reach a host is a tree that every copy must be
  trusted with, and a tree that holds a credential is a tree whose
  copies must all be given one. The survey's own best idea survives the
  decision — *the scorer must be the engine* — and the engine is already
  here: a host program asks a model for commands, runs them through
  `Session::execute`, and scores what the engine refused. The **model
  call belongs to the host**, not to the kit, and the kit's part is the
  engine. A program that wants an eval adds its own command or its own
  plugin; the tree's rule that everything user-visible is a command is
  what makes that possible without a special door. What would reopen
  this is a tree that is a **product** rather than a scaffold, and that
  is a decision about what this tree is.
- **O10 — contracts: closed as a decision, and no release workflow is
  built.** The bounds live in the README and in the code, and a contract
  document would be a second place they live. The extraction must
  **replace** the prose and not sit beside it, and the gate reads the
  bounds out of the README, so it is not a pure move; the honest moment
  to write the contracts is when the surface stops moving, and a
  scaffold with no release has no such moment. The owner has said there
  are no releases yet, and the decision taken in §1442 is that the tree
  adds no release workflow and no separate contract document now: the
  README's counted bounds block, the code's constants and the studio's
  bounds test are the contract, one copy with one check. What would
  reopen it is an owner decision to publish a release, or a second
  consumer that needs machine-readable contracts: then the release
  workflow is the first step and the extraction replaces the README prose
  and the gate's reading of it together.

The **agent-UI survey** (`docs/survey-ag-ui.md`) read this tree's doors
against the AG-UI protocol and found **seven port** rows and **six later**
rows (§5). The port rows arrived in §1444–§1447: the control channel's
version, the request's order and the trust rule with `MAX_MCP_LINE`; the
cancelled question reported once and the undeclared capability answered
with a notice; the versioned snapshot and the typed patch; and the doors'
protocol test listing with the breaking change named per row. The six
**later** rows waited on the open questions of the survey's §8, and the
owner has decided them here in §1448; the reasons are the record, and
what would reopen each is named:

- **The stream of events: closed, and the doors answer once.** AG-UI's
  stream is the substrate its interruptions, pending calls, per-run
  version and deltas are defined on; this tree's doors answer one
  request with one reply, its interruption is `needs_input` and its
  delta is asked for (`session.snapshot` and `session.patch`). A long
  command's durable handle is a **task** (`crates/craftkit-sdk/src/tasks.rs`),
  asked about rather than pushed to a consumer. What would reopen this
  is a door whose protocol requires progress events before its answer,
  or a command that takes long enough that an agent needs progress
  mid-run; then the shape is re-derived, and §6.1 and §6.3 with it,
  because the upstream declares its version and its delta per run.
- **The application offers tools to the agent: closed, and the prompt
  seam is the offer.** A command that needs something from the host
  asks a `Question` and the host answers in the next call
  (`crates/craftkit-sdk/src/resume.rs`), and every command is already a
  tool to an agent through the MCP door. The control channel's `ui.*`
  methods are a private way into a running window and not an advertised
  tool list; a second list is refused by the one-registry rule. What
  would reopen this is a host that needs a front end to execute a
  client-side tool call mid-run; then the prompt seam is the shape to
  extend rather than a list to add.
- **The subagent attribution: closed, and there is no run inside a run.**
  An opener is the pending command; a continuation is the next call
  carrying the answer, and a continuation that names another command is
  the `Superseded` cancellation, reported once and named (§1445). There
  is no second run to attribute and no nested opener to disagree with.
  What would reopen this is nested runs; then the opener's run id travels
  with the continuation and a disagreement is refused by name.
- **The wire numbers are append-only, and a retired shape names its
  replacement: closed, and the wire ids are names.** The control
  channel's methods are a closed set of exact names (`Method` in
  `crates/craftkit-control/src/lib.rs`), and an unknown name is refused
  by name. No numeric table is kept while nothing is retired; a retired
  name is never reused, and the retirement list — written at the first
  retirement in the same crate — names the replacement and when the shim
  expires. What would reopen this is the first retirement of a wire name
  or shape.
- **Multi-modal content and provider file handles: closed, and the kit
  carries no opaque handle.** The kit holds no model context and makes
  no model call; the bundle carries the bytes of the files a document
  needs (`crates/craftkit-sdk/src/bundle.rs`), and there is no opaque
  provider handle. A picture or a handle into an agent's context belongs
  to the host that talks to a model. What would reopen this is a door
  whose protocol requires carrying a provider file handle; then it is a
  bounded, never-fetched type in the bundle and not an SDK fetch.
- **The enforcement/strip stage: closed, and the tree refuses rather
  than strips.** `Params::deny_unknown` refuses an undeclared parameter
  by name and the bounds refuse (`MAX_JSON_NODES`, `MAX_JSON_DEPTH`,
  `MAX_TEXT_CHARACTERS` in `crates/craftkit-sdk/src/params.rs`). The
  upstream's strip belongs to a forgiving receiver this tree
  deliberately is not, because its peers are told what they may send.
  What would reopen this is a peer the tree cannot tell, which is not
  the tree's design.

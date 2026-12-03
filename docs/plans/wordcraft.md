# The wordcraft plan: what the upstream has and the prose battery does not

The upstream is a set of document libraries written in Rust, and this plan is
about the parts of it the `craftkit-plugin-prose` battery does not yet reach.
It is seventeen arcs, and it reserves README sections **§1199 to §1313** — one
section per arc, in the order the arcs are written here.

## 0. The rule

Every arc here adds a command to the prose battery, and every one of them is
written the way the tree writes a command: a named rule, a typed parameter,
and a test.

## 1. What the survey found

| capability | upstream path:line | craftkit's state | verdict |
|---|---|---|---|
| A switch that turns the recording of tracked changes on and off | `crates/engine/src/cmd/review.rs:48` | absent — the battery stores revisions but nothing turns recording on | PORT |
| Making a hyperlink on a range of text | `crates/engine/src/cmd/insert.rs:58` | absent — `prose.block.links` only reads the links of a block | PORT |
| Character formatting beyond bold/italic/underline/colour/size (strike, super/subscript, caps, small caps, highlight, hidden, character spacing and scale) | `crates/engine/src/cmd/format.rs:57`, `crates/engine/src/cmd/format.rs:92` | partial — `prose.run.format` takes only bold, italic, underline, colour and size | PORT |
| A table formula (`=SUM(ABOVE)`) in a cell | `crates/engine/src/cmd/table.rs:201` | absent | PORT |
| Sorting a table by a column | `crates/engine/src/cmd/table.rs:197` | absent | PORT |
| Paragraph tab stops with leaders | `crates/engine/src/cmd/para.rs:221` | absent | PORT |
| Paragraph borders and paragraph shading | `crates/engine/src/cmd/para.rs:202`, `crates/engine/src/cmd/para.rs:189` | absent — the paragraph facts the battery has are alignment, indents, spacing and line spacing | PORT |
| Page and column breaks | `crates/engine/src/cmd/page.rs:33` | absent | PORT |
| A drop cap on the first paragraph | `crates/engine/src/cmd/insert.rs:130` | absent | PORT |
| Line numbering down the page | `crates/engine/src/cmd/page.rs:35` | absent | PORT |
| Right-to-left text direction | `crates/engine/src/cmd/para.rs:58` | absent — no direction fact anywhere in the battery | LATER |
| Table styles, cell borders and cell shading | `crates/engine/src/cmd/table.rs:73`, `:94`, `:99` | absent — the battery's table model has rows, columns, cells, a header flag and alt text only | LATER |
| The mail-merge workflow: choose recipients, write rules, finish the merge | `crates/engine/src/cmd/mailings.rs:75`, `:136`, `:207` | partial — `prose.merge` fills merge fields and says the text of each row, and writes no document | LATER |
| Spelling and grammar proofing, and a thesaurus | `crates/engine/src/cmd/review.rs:82`, `:141` | absent | LATER |
| Reading and writing `.docx` (and `.odt`, `.rtf`, `.md`, `.tex`) | `crates/docx/src/`, `crates/formats/src/` | absent — the whole craftkit tree has no docx/odt/rtf reader or writer | LATER |

The survey's finding is that the prose battery has readers without setters in
two of the rows, and the two failures are of different kinds. It can **read**
the links of a block and the characters of a run, and it can **hold** tracked
revisions, but in each of those cases there is no command that changes what
was read or recorded: `prose.block.links` only reads, `prose.run.format` takes
only bold, italic, underline, colour and size, and nothing turns the recording
of revisions on. A reader with no setter is half a capability.

The rest of the ten port rows are **absent** rather than partial, and they
fall into three groups: the paragraph and the page — tab stops with leaders,
paragraph borders, paragraph shading, page and column breaks, a drop cap, and
line numbering; the table — a formula in a cell and sorting by a column; and
the two character-formatting arcs, which split the survey's one row into the
facts that mark a run and the facts that change a run's width.

The rows the survey marked **later** — right-to-left text direction, table
styles and cell borders and cell shading, the mail-merge workflow, spelling
and grammar proofing and a thesaurus, and reading and writing office document
formats — are the second wave of arcs in §2.

## 2. The arcs

An arc here is three edits and no more: a row in the port manifest
(`xtask/src/ports.rs`), a row in the README's claim table, and a section of
the README. The port manifest's rows take a document in this tree as their
`from`, so these arcs take **this plan** as their `from`: the plan is the
document the arcs come from, not the survey it follows.

| arc | rule | from | to | module | command | test | section |
|---|---|---|---|---|---|---|---|
| **A** | the recording of tracked changes can be switched on and off, and what the battery stores follows the switch | `docs/plans/wordcraft.md` | `craftkit-plugin-prose` | `src/revisions.rs` | `prose.revision.record` | `crates/craftkit-plugin-prose/tests/revisionrecord.rs` | §1199 |
| **B** | a range of text can carry a hyperlink, and the link is a thing the block can be read back for | `docs/plans/wordcraft.md` | `craftkit-plugin-prose` | `src/links.rs` | `prose.block.link.add` | `crates/craftkit-plugin-prose/tests/linkadd.rs` | §1200 |
| **C** | a run carries the character facts that mark it — strike, super/subscript, caps, small caps, highlight and hidden — and each one is read back as it was set | `docs/plans/wordcraft.md` | `craftkit-plugin-prose` | `src/characters.rs` | `prose.run.format`, `prose.block.runs.read` | `crates/craftkit-plugin-prose/tests/charextended.rs` | §1201 |
| **D** | a run carries the character facts that change its width — character spacing and scale — and the width the battery reports is the width the facts give | `docs/plans/wordcraft.md` | `craftkit-plugin-prose` | `src/characters.rs` | `prose.run.format`, `prose.block.runs.read` | `crates/craftkit-plugin-prose/tests/charspacing.rs` | §1202 |
| **E** | a cell can hold a table formula, and the formula is read back as the formula it is | `docs/plans/wordcraft.md` | `craftkit-plugin-prose` | `src/tables.rs` | `prose.table.formula`, `prose.table.formula.read` | `crates/craftkit-plugin-prose/tests/tableformula.rs` | §1203 |
| **F** | a table can be sorted by a column, and the rows come back in the order the sort names | `docs/plans/wordcraft.md` | `craftkit-plugin-prose` | `src/tables.rs` | `prose.table.sort` | `crates/craftkit-plugin-prose/tests/tablesort.rs` | §1204 |
| **G** | a paragraph's tab stops carry leaders, and a leader is drawn where the stop was asked for | `docs/plans/wordcraft.md` | `craftkit-plugin-prose` | `src/tabstops.rs` | `prose.block.tabs.set`, `prose.block.tabs.clear`, `prose.block.tabs.read` | `crates/craftkit-plugin-prose/tests/tabstops.rs` | §1205 |
| **H** | a paragraph can be given borders, and the borders are read back as they were written | `docs/plans/wordcraft.md` | `craftkit-plugin-prose` | `src/borders.rs` | `prose.block.paragraph.borders`, `prose.block.paragraph.borders.read` | `crates/craftkit-plugin-prose/tests/paragraphborder.rs` | §1206 |
| **I** | a paragraph can be shaded, and the shading is read back as it was written | `docs/plans/wordcraft.md` | `craftkit-plugin-prose` | `src/background.rs` | `prose.block.paragraph.shading`, `prose.block.paragraph.shading.read` | `crates/craftkit-plugin-prose/tests/paragraphshading.rs` | §1207 |
| **J** | a page break and a column break can be placed, and the break is where it was asked for | `docs/plans/wordcraft.md` | `craftkit-plugin-prose` | `src/page.rs` | `prose.page.break`, `prose.page.break.read` | `crates/craftkit-plugin-prose/tests/pagebreak.rs` | §1208 |
| **K** | the first paragraph of a page can carry a drop cap, and the cap is a fact of the paragraph | `docs/plans/wordcraft.md` | `craftkit-plugin-prose` | `src/dropcap.rs` | `prose.block.paragraph.dropcap`, `prose.block.paragraph.dropcap.read` | `crates/craftkit-plugin-prose/tests/dropcap.rs` | §1209 |
| **L** | a page can be numbered line by line, and the numbering starts and ends where it was asked to | `docs/plans/wordcraft.md` | `craftkit-plugin-prose` | `src/linenumbers.rs` | `prose.page.linenumber`, `prose.page.linenumber.read` | `crates/craftkit-plugin-prose/tests/linenumber.rs` | §1210 |

**Two survey rows become two arcs each, and that is why there are twelve.**
The survey's character-formatting row names two kinds of fact: the ones that
mark a run (strike, super/subscript, caps, small caps, highlight, hidden) and
the ones that change a run's width (character spacing and scale). Those are
two rules, and the second one is the rule that reaches the measurement of a
run's width — so it is an arc of its own, in the same module, with its own
test. The paragraph row is the same kind of split: borders and shading are two
facts, and they land in two modules, because the battery already keeps the
borders of a page and the background of a page in two places.

**Every other arc is one survey row, one module, one command, one test.**
Nothing here lands in two crates, so no arc needs two rows: the whole plan is
in the prose battery.

**The second wave: the whole upstream.**

| arc | rule | from | to | module | command | test | section |
|---|---|---|---|---|---|---|---|
| **M** | the direction of a paragraph is a fact of the paragraph — left to right or right to left — and it is read back as it was set | `docs/plans/wordcraft.md` | `craftkit-plugin-prose` | `src/direction.rs` | `prose.block.paragraph.direction`, `prose.block.paragraph.direction.read` | `crates/craftkit-plugin-prose/tests/direction.rs` | §1309 |
| **N** | a table carries a style, and a cell carries borders and a shading, and each of them is read back as it was written | `docs/plans/wordcraft.md` | `craftkit-plugin-prose` | `src/tables.rs` | `prose.table.style.read`, `prose.cell.border`, `prose.cell.border.read`, `prose.cell.shading`, `prose.cell.shading.read` | `crates/craftkit-plugin-prose/tests/tablestyle.rs` | §1310 |
| **O** | the mail-merge workflow is a workflow: the recipients are chosen, the rules are written, and the merge is finished into a written document | `docs/plans/wordcraft.md` | `craftkit-plugin-prose` | `src/merge.rs` | `prose.merge.recipients`, `prose.merge.recipients.read`, `prose.merge.rules`, `prose.merge.rules.read`, `prose.merge.run` | `crates/craftkit-plugin-prose/tests/merge.rs` | §1311 |
| **P** | the proofing rules say what is wrong with a word — spelling, grammar, and the thesaurus's answer for a word — and the dictionaries they need are a named dependency, not the battery's own words | `docs/plans/wordcraft.md` | `craftkit-plugin-prose` | `src/proofing.rs` | `prose.proof.check`, `prose.thesaurus.lookup` | `crates/craftkit-plugin-prose/tests/proofing.rs` | §1312 |
| **Q** | the office document formats are read and written through one door, and the readers and the writers themselves are the craft-libs plan's arcs (`docs/plans/craft-libs.md`) — the readers are a shared library, the commands are this battery's, and the same answer does not live in two places | `docs/plans/wordcraft.md` | `craftkit-plugin-prose` | `src/formats.rs` | `prose.document.read`, `prose.document.write` | `crates/craftkit-plugin-prose/tests/formats.rs` | §1313 |

**The second wave is the whole upstream.** Every capability the survey held
back is in it, and the survey's "later" verdicts were judgements about size,
not about scope: a row was called later because it changed the model rather
than a command, and a model change is an arc like any other. Nothing the
upstream's prose surface does is left out of this plan.

**Arc Q does not carry the readers and the writers.** Those are the
craft-libs plan's arcs (`docs/plans/craft-libs.md`); this arc is the battery's
own commands that use them — the readers are a shared library, the commands are
this battery's, and the same answer does not live in two places.

**Arc A has landed (§1199), and the plan's switch was on the wrong thing.**
The plan said the recording is "one fact on the **session**". Here it is
one fact on the **document**: the tree's facts live in the document, and
a switch that says how a document is edited belongs to that document and
not to the session that happens to be holding it. The command is
`prose.revision.record`, in `src/revisions.rs`, and it reads the recording
when nothing is said.

And the plan said the battery "already stores" revisions. It stores them
and it reads them and it resolves them — but **nothing wrote one**: the
revisions of a run came from `prose.block.runs`, which is the low-level
door. So the arc lands the recording too: with the recording on, the
change a paragraph's text makes is **recorded** — the words that were
there are marked deleted and the words that are there now are marked
inserted, and the paragraph says both until the change is resolved.

The **author** of a recorded change is the document's own author, because
the tree has no clock and no user of its own and a change is made by
somebody; a document with no author cannot record one, and the change is
refused rather than recorded by nobody. And a paragraph that already
holds a revision is **not touched**: the tree's own rule, and the reason
a change is recorded one at a time.

**Arc B has landed (§1200).** The plan's row was right: the module was
`src/links.rs`, the command `prose.block.link.add` and the test
`tests/linkadd.rs`.

The tree could already **read** the links of a block — the reader, the
rules about which targets may be opened and the reasons for the ones that
may not — and **nothing could make one**: the only way in was the
low-level door that sets the runs. So the arc adds the writer, and the
reader now has something to report.

The **range** is the tree's own: a start and a length, counted in
characters, inside the text of the block, and the runs are split so that
the range lies in whole runs. The range of a command and the tracked
change that is not formatted are now **written once**, and
`prose.run.format` and `prose.block.link.add` are two callers of them.

And the **target** is a target the tree may **open** — a web link, a mail
link, or a place in this document that the document has a bookmark for —
and a target that may not be opened is refused with the reason it may
not be opened.

**Arc C has landed (§1201), and the plan's command was a second command.**
The plan said `prose.run.format.extended`. The characters module says the
character of a range of text is "set in **one place**", and the six facts
that mark a run are the same kind of thing as the five that were there:
so the facts went on `prose.run.format`, and the plan's row is amended
forward.

And the plan's rule says the facts are "read back as it was set", and
the tree could **not** read them back: the setter of the runs was there
and no reader spoke of the character of a piece of text. So the arc lands
`prose.block.runs.read` as well, and the two commands are named in the
plan's row.

A fact that is not said is **not set**: the run does not carry it at all,
and "not set" is not the same as "set to false". A vertical alignment that
is not one of the tree's two is refused **by name**, and a highlight that
is not the kit's colour is refused like a colour that is not one.

**Arc D has landed (§1202), and the plan's command was a second command.**
The plan said `prose.run.spacing`. The facts that change a width are
character facts, and the character of a piece of text is set in **one
place**: so the spacing and the scale went on `prose.run.format`, and
the plan's row is amended forward.

And the plan said "the width **the battery reports**" — and the battery
reported **no** width: there was no measurement of text in the prose
battery at all. So the arc lands the measurement too, and the battery
now depends on the tree's own typeface, which is how the rest of the
tree measures text. The width of a run is **derived** from the words it
covers and the facts that give them their width, and the width of the
text of a block is the width of its **pieces**.

The tree's font measures the **cap height**, not the em — the em of the
tree's typeface is its cap height — and the upstream's size is the em of
a typeface. The tree says which one it is.

**Arc E has landed (§1203).** The plan's module was right — `src/tables.rs`
— and the plan's command was the writer of the formula; the **reader** is
a command of its own, `prose.table.formula.read`, and the plan's row is
amended forward to name the two.

The **value** of a cell that holds a formula is **derived**: the formula
is the only thing stored, and the value is worked out every time it is
asked for. The upstream stores the result in the cell and works it out
again when the fields are updated — here there is nothing to update.

The functions are the tree's own: `SUM`, `AVERAGE`, `COUNT`, `MIN`, `MAX`
and `PRODUCT`, over a range, a direction or a number. And every reading
is **bounded** — the formula is not long, the brackets are not deep, the
cells a formula reads are not many, and a formula that reads itself is
refused.

**Arc F has landed (§1204).** The plan's row was right: the module was
`src/tables.rs`, the command `prose.table.sort` and the test
`tests/tablesort.rs`.

The sort is **stable** — rows whose cells are equal keep the order they
had — and the **header row** is not sorted, because the table says it is
a header. And a cell that holds a **formula** is sorted by the value its
formula gives, because that value is derived and it is the value the
cell has.

**Arc G has landed (§1205).** The plan's **module** was wrong: `src/stops.rs`
is the **full stop** — the tree's AutoCorrect rule that turns two spaces
into a full stop — and it is not about tab stops at all. The tab stops
live in a module of their own, `src/tabstops.rs`, and the plan's row is
amended forward to name it.

The plan's **command** was wrong too: `prose.block.stops.set` would have
been a second door under the name the full stop already has. The tab
stops are `prose.block.tabs.set`, `prose.block.tabs.clear` and
`prose.block.tabs.read` — the writer, the taker-away and the reader —
and the plan's row is amended forward to name the three.

A **leader** is a **fact** here — the name of the line that is to be
drawn between the text and the stop — and the tree draws nothing. A
front end that draws the page draws the leader.

A stop stands at a position counted from the paragraph's own **left
indent**, and a stop **past the measure** of the paragraph is refused.
The measure is the page's text less the indents the paragraph has, and
it is derived: it is worked out every time it is asked for.

**Arc H has landed (§1206).** The plan's **module** was right — the
borders of a paragraph are borders, and `src/borders.rs` is the module
about them — but the module was not free: it already held the borders
of the **page**, and it holds them still. The paragraph's borders live
beside the page's, in the same module, because the rules of a border
are **written once**: the style of a border, the width of a border and
the colour of a border are the same rules for the page and for the
paragraph.

The plan's **command** was wrong: a paragraph has a border on each of
its four sides, as a page has, so the command is `prose.block.paragraph.borders`
and not `prose.block.paragraph.border` — and the borders are read back
by `prose.block.paragraph.borders.read`, as the page's are read back by
`prose.page.get`. The plan's row is amended forward to name the two.

**Arc I has landed (§1207).** The plan's **module** was right — the
shading of a paragraph is a background, and `src/background.rs` is the
module about them — and the module was not free: it already held the
**page's** colour and the page's watermark, and it holds them still.

The plan's **command** was right — `prose.block.paragraph.shading` — and
the **reader** is a command of its own, `prose.block.paragraph.shading.read`,
and the plan's row is amended forward to name the two.

The upstream's shading is a fact about **the text or the paragraph** —
it says which of the two is shaded — and here the shading is always the
paragraph's, because a run carries the facts of the text and the
paragraph carries the facts of the paragraph.

**Arc J has landed (§1208).** The plan's **module** was right —
`src/page.rs` is the module about the page, and a break is a page's
business — and its **command** was right too: `prose.page.break` places
a break. The **reader** is a command of its own, `prose.page.break.read`,
and the plan's row is amended forward to name the two.

The upstream's break is a **character in the text** — a page break and
a column break are two characters the writer inserts — and here the
break is a **fact of the block it stands before**: the document's text
is the words the writer wrote, and a break is not a word.

The upstream also has the **section break** — `nextPage`, `continuous`,
`evenPage`, `oddPage` — and a section is a thing this tree does not
have: a document here is one list of blocks with one page.

**Arc K has landed (§1209).** The plan's **module** was wrong:
`src/paragraph.rs` is the module about the paragraph **of a style**, and
the cap is a fact of a **block**. The cap has a module of its own,
`src/dropcap.rs`, and the plan's row is amended forward to name it.

The plan's **command** was right — `prose.block.paragraph.dropcap` — and
the **reader** is a command of its own,
`prose.block.paragraph.dropcap.read`, and the plan's row is amended
forward to name the two.

The upstream keeps the cap in the **paragraph's properties**, and the
properties are a style's; here the cap is a fact of the **block**, for
the reason the break is: a cap belongs to the paragraph it stands in.

The upstream's cap has a **lines** count that is **clamped** to one to
ten and a distance that is clamped as well. Here both are **refused**
outside their range, because the tree refuses and does not clamp.

**Arc L has landed (§1210).** The plan's **module** was wrong:
`src/pagenumbers.rs` is the module about the **numbers of the pages**,
and the numbering of the **lines** is another thing. The line numbering
has a module of its own, `src/linenumbers.rs`, and the plan's row is
amended forward to name it.

The plan's **command** was right — `prose.page.linenumber` — and the
**reader** is a command of its own, `prose.page.linenumber.read`, and
the plan's row is amended forward to name the two.

The upstream has three modes — `restartPage`, `restartSection` and
`continuous` — and the tree has **two**: `page` and `continuous`. The
upstream's "the count starts again at the section" is the same as the
count running on here, because a document in this tree is one section;
the tree says so rather than naming a thing it does not have.

And the upstream **clamps** its start, its count and its distance. Here
all three are **refused** outside their range.

**Arc M has landed (§1309).** The plan's **module** was right —
`src/direction.rs` was free — and its **command** was right too:
`prose.block.paragraph.direction` sets the direction. The **reader** is
a command of its own, `prose.block.paragraph.direction.read`, and the
plan's row is amended forward to name the two.

The upstream has **two commands** — `para.rtl` and `para.ltr` — and a
paragraph here has **one**: the direction that is named, `left_to_right`
or `right_to_left`. A name that is not one of the tree's is refused.

And the upstream **swaps** the alignment of a right-to-left paragraph
when it reads it on the page. Here that swap is **derived**: the reader
reports the alignment as it is seen on the page, and it is never
stored.

**Arc N has landed (§1310).** The plan's **commands** were wrong in the
first of them, and the plan's row is amended forward.

**A table's style was already there.** The style of a block is an
**edge** — `prose.styled_by` — and a table is a block, so
`prose.block.style` puts a style on a table already, and there is **no
second door** to it. What was missing was the **reader**:
`prose.table.style.read` says what style the table is in, and by its
name.

**A cell's borders and its shading are new**, and they are two commands
each: `prose.cell.border` and `prose.cell.border.read`, and
`prose.cell.shading` and `prose.cell.shading.read`. The borders land in
the module that already held the rules of a border (`src/borders.rs`)
and the shading in the module that already held the rule of a colour
(`src/background.rs`), because the style of a border, the width of a
border and the colour of a border are one rule and the rule is written
once.

And the **shape of a cell moves with the cell**: a row that goes in
pushes the shapes of the cells below it down, and a row that comes out
takes the shape of that row with it — the rule the **merges** already
follow, and the shape of a cell is as much a fact of the cell as the
value in it is.

**Arc O has landed (§1311).** The plan's **module** was right —
`src/merge.rs` was free, and it is the module about the merge, beside
the module about the **fields** of a merge (`src/mailmerge.rs`).

The plan's **commands** were right in their three steps, and each of
them has a **reader** beside it: `prose.merge.recipients` and
`prose.merge.recipients.read`, `prose.merge.rules` and
`prose.merge.rules.read`, and `prose.merge.run`. The plan's row is
amended forward to name the five.

The upstream's rules are **two** things: the rules that say which rows
merge and in what order, and the rules that are written **into the
text** — `IF`, `SKIPIF`, `NEXTIF`, `NEXT` and `MERGEREC`. Here the
rules are the first of the two: a rule is a **field**, an **operation**
and a **value**, and the operations are the tree's own. The rules that
live in the text are not here, and the tree says so rather than naming
a thing it does not have.

And the upstream's merge can write to a **file**. Here the merge is
finished into a **written document** — a new document of the tree —
because a document is a thing this tree has and a file is not.

**Arc P has landed (§1312).** The plan's **module** was right —
`src/proofing.rs` was free — and its **commands** were right too:
`prose.proof.check` and `prose.thesaurus.lookup`. The plan's row is
amended forward only to say where the **dictionary** comes from.

The plan says the dictionaries are "a named dependency, not the
battery's own words", and the tree cannot fetch them: so the
**caller gives the dictionary**. `prose.proof.check` takes the
dictionary — the words it holds as wrong, and the correction for each
of them — and a word the dictionary does not hold is **not** reported,
because a dictionary is not the whole of a language. The
**grammar** needs no dictionary at all: the tree's own rules — a word
twice in a row, a sentence that starts with a lower-case letter, a
space before the punctuation and no space after it — are always
checked.

And the **thesaurus** is the caller's too: `prose.thesaurus.lookup`
takes the corpus and answers with the words it holds, and a word it
does not hold is refused.

**Arc Q has landed (§1313).** The plan's **module**, **commands** and
**test** were all right: `src/formats.rs`, `prose.document.read` and
`prose.document.write`, and `tests/formats.rs`.

The **readers and the writers** are the craft-libs plan's arc: the
crate `craftkit-word` (§1354) is the shared library, and it holds the
package, the XML and the model. This battery is the **door** over it,
and it is the only one: the same answer does not live in two places.

The **formats** are three — `docx`, `markdown` and `text` — and the
rest of the upstream's are **refused by name**. The upstream reads and
writes far more of them, and the upstream's DOCX reader is a bridge
between two models; here there is one model and one door.

## 3. The order, and what each arc ships

| arc | ships | cost |
|---|---|---|
| A | the switch that turns the recording of revisions on and off | small — one fact on the document, and the revisions the battery already stores follow it |
| B | the hyperlink on a range of text | medium — a range of a run is addressed, and the target is a reference into the document |
| C | the character facts that mark a run | medium — six facts, each of them a flag the run carries |
| D | the character facts that change a run's width | medium — two facts, and the width the battery reports has to be computed from them |
| E | the table formula in a cell | medium — the formula is parsed and the result it gives is a value, not a string |
| F | the sorted table | medium — a comparison rule over the cells of a column, and the rows come back in a new order |
| G | the tab stops with leaders | small — the stop is already a fact of a paragraph; the leader is a second fact on it |
| H | the paragraph borders | small — the border is a fact on a paragraph, and the battery already draws page borders |
| I | the paragraph shading | small — a fill colour on a paragraph, and the battery already knows page backgrounds |
| J | the page and column breaks | medium — a break is a position in the flow, and the columns are a page fact the battery already holds |
| K | the drop cap | medium — a cap belongs to a paragraph and to the page it sits on, so the two have to agree |
| L | the line numbering down the page | medium — the count depends on the page's layout, and the battery does not lay a page out yet |
| M | the direction of a paragraph | large — a direction is a decision about every paragraph, table and run, so it is a new model |
| N | the table styles, the cell borders and the cell shading | large — a cell becomes a thing with a shape, so it is a new model |
| O | the mail-merge workflow | medium — the recipients and the rules are facts the battery can hold, and the merge is finished through the writer |
| P | the proofing and the thesaurus | medium — the rules are facts over the words of the document, and the dictionaries are a dependency the arc names |
| Q | the reading and the writing of the office document formats | large — five formats, and the readers and the writers are the craft-libs plan's arcs |

The order is the survey's order, and it is roughly the order of the surface:
the two reader-without-setter rows first, because they are the half-capabilities
the survey found; the character and table work next, because they are the
middle of the battery's existing surface; and the page and paragraph work
last, because they are the heaviest and the least often asked for.

The second wave follows the first, and it is ordered the same way: the arcs
that change the model come first — the direction of a paragraph, the shape of a
cell — and the arcs that are commands over facts that exist come last, the
proofing and the thesaurus. Arc Q is last of all, because it is the arc that
waits on the craft-libs plan's readers and writers.

**Nothing ships before Arc A.** Every arc from A on is a visible command and
each stands on its own, so unlike a plan whose early arcs are refactors, this
one has no invisible preparation: the first arc is already something an agent
can call. The plan is one batch, and the arcs are ordered for review, not for
dependency.

## 4. The tests

The house rule: **the crate's own rule has a test.** A rule with no test is a
habit. Each arc's test file is written in the same arc that adds the port row.

| arc | the test that must exist |
|---|---|
| A | with recording off, an edit stores no revision; with recording on, it stores the deletion and the insertion; the state that was set is the state that is read back |
| B | a link added to a range is listed by `prose.block.links`; a range that is not in the block is refused; a link with no target is refused |
| C | each of the six facts is read back as it was set; a fact that was not set is absent, not false; a fact set to a value the run does not take is refused |
| D | a run with spacing set reports the width that spacing gives; a run with scale set reports the width that scale gives; a run with neither reports the width it had before |
| E | a formula is read back as the formula it is; a cell whose formula names a column that is not there is refused, not clamped; a cell with no formula reports no value |
| F | the rows come back in the order the sort names; a column that is not in the table is refused; sorting by a column of equal cells keeps the rows the order they had |
| G | a stop with a leader reports the leader; a stop without one reports none; a stop past the margin is refused |
| H | the borders are read back as they were written; a border with an impossible weight is refused |
| I | the shading is read back as it was written; a shading with no colour is refused rather than read as no shading |
| J | a page break is where it was asked for; a column break is where it was asked for; a break past the end of the flow is refused |
| K | the drop cap is a fact of the paragraph it was set on; a drop cap on a paragraph that is not the first of its page is refused |
| L | the numbering counts the lines it counts; the count starts where it was asked to start and ends where it was asked to end |
| M | a paragraph set to right to left is read back as right to left; a paragraph set to left to right is read back as left to right; a direction that is not one of the two is refused |
| N | the style, the borders and the shading are read back as they were written; a border with an impossible weight is refused; a shading with no colour is refused rather than read as no shading |
| O | the recipients chosen are the recipients the merge used; the rules written are the rules the merge used; a merge with no recipients is refused; the merge writes a document, not a string |
| P | a misspelled word is reported as misspelled; a word the dictionary does not hold is not reported as wrong; a thesaurus answer names the words it holds, and a word it does not hold is refused |
| Q | a document written in a format is read back as the document it was; a file that is not in a format the battery knows is refused; a document the writer cannot write is refused, not written halfway |

The **refusals** are the tests that matter. A formula naming a column that is
not there, a stop past the margin, a drop cap on a paragraph that is not the
first of its page, and a break past the end of the flow are the places where
the house rule — *refuse, do not clamp* — and a comfortable port would
disagree.

## 5. What it does not do

**Nothing in the upstream's prose surface is refused.** Every row the survey
held back is an arc above: the direction of a paragraph, the table styles and
the cell borders and the cell shading, the mail-merge workflow, the spelling
and grammar proofing and the thesaurus, and the reading and the writing of the
office document formats. The survey's "later" verdicts were judgements about
size, not about scope, and this plan has turned them into arcs.

**The proofing dictionaries and the thesaurus corpus are not the battery's to
carry.** Arc P is the rule that says what is wrong with a word; the words
themselves are a dependency the arc names, and the tree does not fetch them
from the network. That is the shape of Arc P, and not a refusal.

## 6. The open questions

The survey wrote down what it could not read or decide, and those are the
questions this plan does not answer.

- **Whether a capability in a crate the survey never opened is already
  ported elsewhere.** The survey read the upstream's index documents and
  command lists, but not every upstream crate; a capability living in a crate
  it never opened may already be ported elsewhere in craftkit. What would
  settle it is a reading of the remaining upstream crates against the tree.
- **What craftkit's other batteries already hold.** The survey did not verify
  what the shapes, vector, text, film and pdf batteries hold, so a capability
  this plan calls absent may be covered by one of them. What would settle it
  is a survey of those batteries with the same written contract.
- **Whether craftkit's core offers anything of these already.** Whether the
  core — not only the battery — already offers anything about page breaks,
  drop caps, tab stops, line numbering, track-changes switching or character
  spacing is **unsure**: the survey grepped the battery crate only. What
  would settle it is a grep of the core and the SDK, and an arc that finds a
  core capability is a different arc than the one written here.
- **Whether a capability listed only in the upstream's parity documents is in
  either table.** The upstream's file-format and layout parity documents were
  not read, so a capability listed only there is in neither the port rows nor
  the later rows of this plan.

**The second wave leaves one shape open.** Three of its arcs change what the
battery's model holds: a paragraph gains a direction, a cell gains a shape, and
the merge gains a document it can finish into. The plan does not say what
those models look like — only that each of them is a fact the battery holds and
reads back, and that the direction and the cell's shape reach further than the
paragraph and the cell that hold them. The shape is settled when the arc is
written, and the arc's test is where the shape is held to.

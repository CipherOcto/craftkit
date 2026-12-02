# The pdfcraft plan: what the upstream has and the pdf battery does not

The upstream is a set of PDF libraries written in Rust, and this plan is about
the parts of it the `craftkit-plugin-pdf` battery does not yet reach. It is
twenty-five arcs, and it reserves README sections **§1185 to §1308** — one
section per arc, in the order the arcs are written here.

## 0. The rule

Every arc here adds a command to the battery that owns the capability —
most of them to the PDF battery, and the one that measures to the CAD
battery — and every one of them is written the way the tree writes a command:
a named rule, a typed parameter, and a test.

## 1. What the survey found

| capability | upstream path:line | craftkit's state | verdict |
|---|---|---|---|
| Find text across the document (matches per page) | `pdfcraft/crates/engine/src/find_replace.rs:264` | absent | PORT |
| Move pages (reorder, earlier/later) | `pdfcraft/crates/organize/src/lib.rs:529` | absent | PORT |
| Duplicate pages | `pdfcraft/crates/organize/src/lib.rs:565` | absent | PORT |
| Insert a blank page | `pdfcraft/crates/organize/src/lib.rs:609` | absent (the battery's `pdf.page.add` takes a raw object dictionary) | PORT |
| Reverse the page order | `pdfcraft/crates/organize/src/lib.rs:544` | absent | PORT |
| Insert pages taken from another file | `pdfcraft/crates/organize/src/import.rs:109` | absent | PORT |
| Link annotations (add, edit, list, delete) | `pdfcraft/crates/automation/src/links.rs` | absent (only `pdf.dests.read` exists) | PORT |
| Optional-content layers switched on and off | `pdfcraft/crates/engine/src/live_scripts.rs:163` | partial (`pdf.layers.read` reads the tree, nothing sets it) | PORT |
| Comment status, lock and replies | `pdfcraft/crates/automation/src/comments.rs` | partial (`pdf.comment.add`, `pdf.comment.read`, `pdf.comment.info`, `pdf.comment.flatten`; no status or lock) | PORT |
| Accessibility check of a document (PDF/UA style report) | `pdfcraft/crates/a11y/src/lib.rs:635` | absent (`pdf.structure.read` reads the tree only) | PORT |
| XFDF that carries comments, not only field values | `pdfcraft/crates/xfdf/src/xfdf.rs:701`, `:1094` | partial (`pdf.form.data.import`/`export` carry field values only, and say so) | PORT |
| Preflight checks for transparency, ICC output intent, spot colours | `pdfcraft/crates/preflight/src/transparency.rs`, `icc.rs`, `spot.rs` | partial (the battery's `pdf.preflight` checks declared parts, metadata, fonts, actions and annotations) | PORT |
| Page numbering / Bates stamping | `pdfcraft/crates/edit/src/marks.rs:379` | absent | PORT |
| Colour-space conversion of page content (gray, rgb, cmyk) | `pdfcraft/crates/edit/src/convert_colours.rs:417` | absent (`pdf.convert` is the PDF/A conversion, a different thing) | PORT |
| Export of the embedded images of a page | `pdfcraft/crates/engine/src/export.rs:86` | partial (`pdf.figure.read` describes figures, nothing exports them) | PORT |

The survey's finding is that the PDF battery is thin in two ways. It has
little **page management** — nothing reorders, duplicates, reverses or inserts
a page, and the one page-adding command takes a raw object dictionary rather
than a page a caller can think of. And it has readers without setters: the
battery can read destinations, layers, comments, the structure tree, figures
and form data, and in each of those cases there is no command that changes
what was read. A reader with no setter is half a capability.

Four of the fifteen rows are **partial** rather than absent, and each partial
says so in the battery's own terms — the layer tree can be read but not
switched, the comments can be read but not given a status, the XFDF carries
field values and says so, the preflight checks a declared set of parts and
nothing about colour. The partial rows are the strongest candidates for a
port, because the reading half is already in the tree and only the writing
half is missing.

The rows the survey marked **later** — extracting pages into new files, text
replace, running a document's scripts, signing, OCR, export to other
document formats, optimizing, print imposition, page enhancement, and
auto-tagging a structure tree — are the **second wave** of this plan's arcs
(§2): the survey's verdict there was a judgement about size, not about
scope, and the owner has said the family is fully ported.

The survey marked one row **skip**: measuring area, distance and perimeter on
a page, because craftkit measures in its vector and CAD batteries. It is an
arc too, and it lands in the CAD battery.

## 2. The arcs

An arc here is three edits and no more: a row in the port manifest
(`xtask/src/ports.rs`), a row in the README's claim table, and a section of
the README. The port manifest's rows take a document in this tree as their
`from`, so these arcs take **this plan** as their `from`: the plan is the
document the arcs come from, not the survey it follows.

| arc | rule | from | to | module | command | test | section |
|---|---|---|---|---|---|---|---|
| **A** | the document can be searched, and the search answers with the pages it matched on | `docs/plans/pdfcraft.md` | `craftkit-plugin-pdf` | `src/find.rs` | `pdf.find.text` | `crates/craftkit-plugin-pdf/tests/find.rs` | §1185 |
| **B** | a page can be moved, and the page order it lands in is the order that is written | `docs/plans/pdfcraft.md` | `craftkit-plugin-pdf` | `src/pageorder.rs` | `pdf.pages.move`, `pdf.pages.reverse` | `crates/craftkit-plugin-pdf/tests/pageorder.rs` | §1186 |
| **C** | a page can be duplicated, and the copy is a page of the document, not a reference to one | `docs/plans/pdfcraft.md` | `craftkit-plugin-pdf` | `src/pagecopy.rs` | `pdf.pages.duplicate` | `crates/craftkit-plugin-pdf/tests/pagecopy.rs` | §1187 |
| **D** | a blank page can be inserted, and it is inserted where it was asked for | `docs/plans/pdfcraft.md` | `craftkit-plugin-pdf` | `src/pageinsert.rs` | `pdf.page.blank.insert` | `crates/craftkit-plugin-pdf/tests/pageinsert.rs` | §1188 |
| **E** | pages of another document can be inserted, and they are inserted as pages of this one | `docs/plans/pdfcraft.md` | `craftkit-plugin-pdf` | `src/pageimport.rs` | `pdf.pages.import` | `crates/craftkit-plugin-pdf/tests/pageimport.rs` | §1189 |
| **F** | a link annotation is a thing the battery can add, read, change and remove | `docs/plans/pdfcraft.md` | `craftkit-plugin-pdf` | `src/links.rs` | `pdf.links.add`, `pdf.links.list`, `pdf.links.edit`, `pdf.links.delete` | `crates/craftkit-plugin-pdf/tests/links.rs` | §1190 |
| **G** | an optional-content layer can be switched on and off, and what the battery reads is what the document shows | `docs/plans/pdfcraft.md` | `craftkit-plugin-pdf` | `src/optional.rs` | `pdf.layers.set` | `crates/craftkit-plugin-pdf/tests/layers.rs` | §1191 |
| **H** | a comment can be given a status, locked, and answered | `docs/plans/pdfcraft.md` | `craftkit-plugin-pdf` | `src/commentstatus.rs` | `pdf.comment.status`, `pdf.comment.lock`, `pdf.comment.reply` | `crates/craftkit-plugin-pdf/tests/commentstatus.rs` | §1192 |
| **I** | a document can be checked for accessibility, and the check is a report | `docs/plans/pdfcraft.md` | `craftkit-plugin-pdf` | `src/a11y.rs` | `pdf.a11y.check` | `crates/craftkit-plugin-pdf/tests/a11y.rs` | §1193 |
| **J** | the XFDF the battery writes carries the comments as well as the field values | `docs/plans/pdfcraft.md` | `craftkit-plugin-pdf` | `src/formdata.rs` | `pdf.form.data.export`, `pdf.form.data.import` | `crates/craftkit-plugin-pdf/tests/xfdf.rs` | §1194 |
| **K** | the preflight report says what the colours of the document are | `docs/plans/pdfcraft.md` | `craftkit-plugin-pdf` | `src/preflight.rs` | `pdf.preflight.colour` | `crates/craftkit-plugin-pdf/tests/preflightcolour.rs` | §1195 |
| **L** | a page can be numbered, and the number is stamped on the page | `docs/plans/pdfcraft.md` | `craftkit-plugin-pdf` | `src/pagenumbers.rs` | `pdf.marks.number` | `crates/craftkit-plugin-pdf/tests/pagenumbers.rs` | §1196 |
| **M** | the colours of the page content can be converted, and the conversion is written into the document | `docs/plans/pdfcraft.md` | `craftkit-plugin-pdf` | `src/colourconvert.rs` | `pdf.colour.convert` | `crates/craftkit-plugin-pdf/tests/colourconvert.rs` | §1197 |
| **N** | the images a page carries can be exported, and what is exported is what the page holds | `docs/plans/pdfcraft.md` | `craftkit-plugin-pdf` | `src/imageexport.rs` | `pdf.images.export` | `crates/craftkit-plugin-pdf/tests/imageexport.rs` | §1198 |

**The second wave: the whole upstream.**

| arc | rule | from | to | module | command | test | section |
|---|---|---|---|---|---|---|---|
| **O** | the pages of a document can be extracted into files of their own, and each file holds the page it was made from | `docs/plans/pdfcraft.md` | `craftkit-plugin-pdf` | `src/extract.rs` | `pdf.pages.extract` | `crates/craftkit-plugin-pdf/tests/extract.rs` | §1298 |
| **P** | the text of a document can be replaced across its pages, and the replacement is written into the document | `docs/plans/pdfcraft.md` | `craftkit-plugin-pdf` | `src/replace.rs` | `pdf.text.replace` | `crates/craftkit-plugin-pdf/tests/replace.rs` | §1299 |
| **Q** | the scripts a document carries can be run, and what they write is the document's own | `docs/plans/pdfcraft.md` | `craftkit-plugin-pdf` | `src/scriptrun.rs` | `pdf.scripts.run` | `crates/craftkit-plugin-pdf/tests/scriptrun.rs` | §1300 |
| **R** | a document can be signed, and the signature is a thing the battery can read back | `docs/plans/pdfcraft.md` | `craftkit-plugin-pdf` | `src/sign.rs` | `pdf.sign` | `crates/craftkit-plugin-pdf/tests/sign.rs` | §1301 |
| **S** | the text of a page can be read as characters, and what is read is the characters on the page | `docs/plans/pdfcraft.md` | `craftkit-plugin-pdf` | `src/ocr.rs` | `pdf.text.ocr` | `crates/craftkit-plugin-pdf/tests/ocr.rs` | §1302 |
| **T** | a document can be exported to another document format, and what is exported holds the same content | `docs/plans/pdfcraft.md` | `craftkit-plugin-pdf` | `src/export.rs` | `pdf.export` | `crates/craftkit-plugin-pdf/tests/export.rs` | §1303 |
| **U** | a document can be optimized, and it is smaller afterwards without losing its content | `docs/plans/pdfcraft.md` | `craftkit-plugin-pdf` | `src/optimize.rs` | `pdf.optimize` | `crates/craftkit-plugin-pdf/tests/optimize.rs` | §1304 |
| **V** | pages can be placed on a sheet, several to a page, and the sheet is the page that is written | `docs/plans/pdfcraft.md` | `craftkit-plugin-pdf` | `src/impose.rs` | `pdf.impose` | `crates/craftkit-plugin-pdf/tests/impose.rs` | §1305 |
| **W** | a page can be enhanced — deskewed, denoised, binarized — and the enhanced page is what is written | `docs/plans/pdfcraft.md` | `craftkit-plugin-pdf` | `src/enhance.rs` | `pdf.page.enhance` | `crates/craftkit-plugin-pdf/tests/enhance.rs` | §1306 |
| **X** | a document can be auto-tagged, and the structure tree written is the tree the battery reads | `docs/plans/pdfcraft.md` | `craftkit-plugin-pdf` | `src/autotag.rs` | `pdf.autotag` | `crates/craftkit-plugin-pdf/tests/autotag.rs` | §1307 |
| **Y** | area, distance and perimeter on a path can be measured, and the answer is the same answer the tree gives elsewhere | `docs/plans/pdfcraft.md` | `craftkit-plugin-cad` | `src/measure.rs` | `cad.measure.path.distance`, `cad.measure.path.perimeter`, `cad.measure.path.area` | `crates/craftkit-plugin-cad/tests/measure.rs` | §1308 |

The second wave is the rest of the upstream: the eleven capabilities the survey
held back, with nothing held back any more. The survey's "later" verdicts were
judgements about **size**, not about scope — the family is to be fully ported,
and a rule that excluded one of these is changed so that it is not. One row the
survey marked skip is in this wave too, and it lands in another crate: arc Y
measures on a page, and the tree measures in its vector and CAD batteries, so
the measurement is an arc of the cad battery and this plan says so.

**Arc A has landed (§1185).** The search is one command, `pdf.find.text`, in
`src/find.rs`, and it answers with the pages it matched on. The upstream's
search is a whole subsystem — a cross-reference of every word, a search that
follows the links, a search that reads the words inside the pictures of a
page, and an answer that gives the places the words are at. This tree's
search is the **text of the pages**, and the answer is the pages; the page's
own text is read by `pdf.page.text`, so the search has no second rule for
what a page says. The words in the pictures, the links and the places are not
searched, and the section says so.

**Arc B has landed (§1186).** The page order is one rule and two commands:
`pdf.pages.move` and `pdf.pages.reverse`, in `src/pageorder.rs`. The order
of the pages is the order of the **tree of pages** — the catalog names the
root of it, and every node names the pages below it in its `/Kids` — and
not the order the document happens to hold its objects in. A move writes
the tree **flat**: the pages are under one root in the new order, a page
that was under a node keeps what it inherited from that node (the value
is written on the page, because the node is no longer above it), and the
**root keeps its own attributes** — which the upstream does not, because
the upstream copies them down and takes them off the root. The upstream
also moves several pages at once and lands them where the first of them
starts; here one page moves and lands **at** the number it takes
afterwards. A document with no tree of pages has no order to move a page
in, and the command says so by name.

**Arc M has landed (§1197).** The conversion is **written into the
document**: the content of the page is read, the colours in it are
changed, and the content is written again. The targets are the three
the tree names — `gray`, `rgb` and `cmyk` — and the luma is the luma of
the standard, with black staying black. The upstream converts the whole
page — the content, the pictures, the forms of the resources and the
appearances of the annotations — and it re-encodes the pictures
through the codec of the machine; here the **content** is converted,
and the pictures are not touched at all.

**Arc N has landed (§1198).** The export is one command, `pdf.images.export`,
in `src/imageexport.rs`, and it writes the images of a page as files of
their own: a **JPEG as it is**, byte for byte, and every other image
decoded and written as a **PNG** by the tree's own writer. The images of
a page are the image XObjects of its resources **and of the forms it
draws**, each exported once, the forms followed no deeper than twelve.
An image the kit cannot read is **not exported**, and the report says
which one it was and why — the tree does not write a picture it has not
read, and an image whose samples are an index into a palette or a
separation is not a picture the tree can paint, so it is not exported
either. The upstream skips the small images and re-encodes the rest
through the codec of the machine; here nothing is skipped for being
small, and the JPEG is kept as the page held it. The rule that says what
the XObjects of a page are was written in `src/redact.rs`; it is written
once, in `src/image.rs`, and the redaction reads it there.

**Arc O has landed (§1298).** The extraction is one command,
`pdf.pages.extract`, in `src/extract.rs`, and each page is written as a
**file of its own**: a new file with its own catalog, its own tree of
pages with the page under it, and the objects the page reaches — its
content, its resources, its annotations and what they draw with. The
values the page **inherited** from a node of the tree above it are
written on the page, because that node is not in the file any more. A
**range** of pages may be given, and a range past the end of the
document is refused rather than clamped. The upstream extracts the
pages by rendering them, and the file it writes is a picture of the
page; here the file is a PDF that holds the page, and a reader sees the
same page.

**Arc P has landed (§1299).** The replacement is one command,
`pdf.text.replace`, in `src/replace.rs`, and it is **written into the
document**: the content of the page is read, the strings the operators
show are changed, and the content is written again. A term that is
nowhere is reported as **no matches** — not a failure and not a silent
success — and a document the replacement would break is **refused
before a byte is written**: a content stream that cannot be read, or
one that is filtered, stops the command. The upstream replaces the text
of the whole document and re-encodes the pages it touched; here the
**content** is changed, and the pages that are not touched are not
written at all.

**Arc Q has landed (§1300), and the plan's module was wrong.** The tree
already has a `src/scripts.rs`, and it is the rule of the **scripts of a
field** — the `/AA` dictionary of a field and the calls of its
JavaScript; the runner is `src/scriptrun.rs`, and the plan's row says so
now. A script of a document is a **list of the tree's own commands**:
the text of the script is JSON, and every command in it runs through the
registry, on the session's document — so what a script writes is the
document's own. A parameter a command wants as a node may be written as
the **number** of the page, because the number of a page is derived and
is not written down. A script may not run the runner, and a script that
fails is a failure that **leaves the document as it was**: the run is
one step, and a command that fails puts the document back. The upstream
runs JavaScript in a script realm of the reader's own, where the script
asks for things and the reader answers; here a script writes to the
document and to nothing else.

**Arc R has landed (§1301).** The signature is one command, `pdf.sign`,
in `src/sign.rs`, and it is a **digest**: the tree has no key and no
certificate, and a signature that said it was made with a key the tree
does not have would be a lie. The file is written with a **placeholder**
where the digest goes, the bytes the placeholder covers are left out of
the digest, and the `/ByteRange` says which bytes they are; the file is
written again with the digest in it, and it is the same size, because
the digest is as long as the placeholder it replaces. The signature
carries the tree's own `/SubFilter` — `craftkit.digest.sha256` — and it
is read back by the rule of `src/signatures.rs`. The upstream signs with
a certificate and writes a PKCS#7 detached signature that a reader can
check; here there is nothing to check against, and the tree says so.

**Arc S has landed (§1302), and the plan's test row was wrong.** The
upstream reads the characters of a **picture** of the page with an
engine — a model of its own, or Tesseract — and the tree has neither,
so the row reads "a page with **no text** is reported as nothing to
read". What the tree reads is the characters the page **carries**: the
pieces its operators show, read with the tree's own text rule, each
with the place of it. A piece read with the font's own codes is
reported as **uncertain** and not as a fact, and the characters drawn
in a picture are not read at all — the answer says how many pictures
the page holds, and it does not guess.

**Arc T has landed (§1303).** The export is one command, `pdf.export`,
in `src/export.rs`, and it writes the two formats the tree can write in
code: **Markdown** and **HTML**. The **extension of the path** names the
format, and a format the tree does not name is refused by name — the
tree has no writer for a Word document and it does not fake one. What
is exported holds the same content: the text of every page, read with
the tree's own rule, and — in HTML — **where the pages put it**, every
piece placed with the box the page gave it. A page that cannot be read
**stops the export**, and nothing is written: an export with a page
missing is an export with the content dropped.

**Arc U has landed (§1304).** The optimization is one command,
`pdf.optimize`, in `src/optimize.rs`, and the optimized file holds what
the document needs: the objects the **catalog** reaches — the pages,
the outline, the metadata and what they hold — and the objects nothing
reaches are not written. The **free numbers** are not written either: a
free number is a number something had, and the optimized file has no
object that is gone. The upstream **compresses** — it writes the
objects in a compressed object stream and re-encodes the images; the
tree has an **inflate** and no deflater, and it does not fake one, so
the optimized file is the document without what it does not need.

**Arc V has landed (§1305).** The imposition is one command,
`pdf.impose`, in `src/impose.rs`, and the sheet is a **page of the
document**: each placed page becomes a **form** — its content, its
resources and the box it is drawn in — and the sheet draws the forms
where the grid says, each page scaled to fit its cell. A count that
does not fit the grid is **refused**, and not squeezed in. The upstream
imposes on a sheet of its own and writes a **new document** of sheets;
here the sheet is a page of the document, and the pages it holds are
still the pages of the document.

**Arc W has landed (§1306).** The enhancement is one command,
`pdf.page.enhance`, in `src/enhance.rs`, and what it enhances is the
**picture** the page holds: the tree has no renderer, and it does not
fake one. The picture is read, turned straight, cleaned or made two
tones, and **written back into the document**, so the page shows the
enhanced picture. The colours of a picture are gray before it is
enhanced, and the picture is written back as a gray one — without a
filter, because the tree has an inflate and no deflater. The upstream
renders the page and enhances the picture of the rendering.

**Arc X has landed (§1307).** The tagging is one command, `pdf.autotag`,
in `src/autotag.rs`, and the structure tree is **written into the
document**: the catalog names the root of the tree, every page is a
**part** that says which page it is, the words of a page are
**paragraphs** — one for each line the page shows — and the pictures of
a page are **figures**. The tree the battery reads is the tree that was
written. The upstream tags by **recognising the layout** — it finds the
headings, the lists and the tables of a page; here the tree writes the
elements it can find without a model.

**Arc Y has landed (§1308), and the plan's commands were wrong.** The tree
already had `cad.measure.area`: it is the area an **entity** of a
drawing encloses, and it has been there since §349. The measurement of a
**path** — a list of points the caller gives — is a different thing, and
it is three commands of its own: `cad.measure.path.distance`,
`cad.measure.path.perimeter` and `cad.measure.path.area`, in
`src/measure.rs`. A path **closes** when its last point is its first one
again, and a path that does not close has **no perimeter and no area**:
it is refused, and not answered with a zero. The vertices of a path are
different points and the boundary of an area does not cross itself, and
both are refused by name.

The upstream measures a **page of a PDF**, and it measures it in a
**scale** — a factor for x, a factor for y, a unit and a precision — so
that a reading may be in millimetres. The tree's drawing is already in
the world's units, so a path is measured in them and there is no scale to
carry. The upstream **closes an open polygon** for the area, without
saying so; here the caller says it. The upstream **writes the
measurement into the document** as an annotation and reads it back; here
a measurement is **derived** — worked out from the points every time it
is asked for, and never stored. And the answers are the tree's own: the
area of a path is the area of the closed polyline of those points, and
the perimeter of a path is the length of it.

**Arc L has landed (§1196).** The number of a page is **derived** — the
place the page has in the order of the pages — and it is **stamped** on
the page: it is drawn into the content of the page, in the tree's own
Helvetica, and the page's resources are given the font. The first number
may be chosen, and each page after it is one more; one page may be
named, and every page is numbered when it is not. The upstream numbers
the pages with a **template** — "A-1", "i" — and the template may hold
the count of the pages and the date; here the number is the number of
the page, and the templates of the tree's header and footer carry the
rest. The rule of a mark is written once: the header, the footer and
the number of a page are all written into a page by the same door.

**Arc K has landed (§1195), and the plan's module was wrong.** The rule
of the colours was already written, in `src/preflight.rs`, and the
preflight reads it; the rule is written once, so the command that says
the colours lands there too, and the plan's row is amended forward. The
command says the **device colours** the document paints in — said by a
dictionary that names a device colour space, and by a content stream
that sets a colour — the **colour spaces** the document names, and the
**output intent** it has, with the number of colour components of the
profile it names. The upstream follows the alternate spaces of the
separations and the indexed spaces and reads the data colour space out
of the header of the ICC profile; here the colours are the ones the
document says.

**Arc J has landed (§1194), and the plan's commands were wrong.** The
XFDF file of the tree is written by `pdf.form.data.export` and read by
`pdf.form.data.import` — one command for the data of a form, with the
format as a parameter — and a second pair of commands would be a second
path to the same file. The file now has an `<annots>` section with the
comments of the document: the page it is on (counted from zero, as
Adobe counts it), the area it covers, its name, its author, its subject
and what it says. The import reads them back and writes them into the
document as notes. The plan's row is amended forward.

**Arc I has landed (§1193).** The check is a **report**: it says what
the document has and what it lacks, and it does not change the document.
The rules are the tree's own three — the document is **tagged**, every
**figure** has alternate text, every **page** has text — and every rule
is reported, the rules that pass as well. The upstream checks
thirty-odd rules in four categories, and each of its findings carries a
wording with holes in it so that an interface may say it in its own
language; here a finding is one sentence of the tree's own, and the
rules of the upstream that are not here are not checked.

**Arc H has landed (§1192).** The status of a comment is the state of
its **latest** status reply — derived, and not written on the comment —
and the comment read answers with the status and the number of replies.
The **lock** refuses every change to the comment, and the lock itself
may be taken off. An **answer** is a hidden reply: it is put on the page
of the comment it answers, with the comment's own rectangle, and it is
not drawn. The upstream gives every reviewer a status of their own and
writes the name of the status in the text of the reply; here the status
is in the `/State` of the reply, and the latest status of the comment
is the status of the comment, whoever wrote it.

**Arc G has landed (§1191), and the plan's module was wrong.** The rule
of the optional content was already written, in `src/optional.rs`, and
the read command is there; the rule is written once, so the command that
writes a layer's state lands there too, and the plan's row is amended
forward. The state of a layer is the **default configuration** of the
document: the layer goes into the `/ON` list or the `/OFF` list, and
the battery reads the layer as shown or hidden after the change. A layer
that says **how it is to be shown** — its `/Usage` — is refused by
name: the document shows it that way, and it does not show it
otherwise.

**Arc F has landed (§1190).** A link is an annotation of the kind
`Link`: it has an area and it goes to one place — a page of this
document is its `/Dest`, and a web address is its `/A`, an action that
is an object of its own. The links are added, read by a query, changed
and taken away; a link that is taken away leaves the page's `/Annots`
and frees its number. The **rule of a link is written once**, in
`src/links.rs`, and `pdf.annot.add` reads it too. The upstream finds
the web addresses in the text of a page and makes a link for each, and
it gives every link an appearance of its own; here a link is made by a
command that names where it goes, and the reader draws it.

**Arc E has landed (§1189).** The pages of another file are **copied
into** this document: every object they need is copied, with an object
number of its own, and the bytes of the streams are copied with them —
so that the imported pages are pages of *this* document and not
references to a page of another one. The pages of the other file are
named by their number, counted from one; the imported pages land at the
number they are given, and the tree of pages is written flat afterwards.
The upstream brings the bookmarks of the other file along and renames
the fields it copies so that the two sets of them do not share a name;
here the bookmarks are not brought, and the widgets that come with the
pages are widgets of this document's pages and not of its form.

**Arc D has landed (§1188).** The blank page takes the **number** it was
asked for, counted from one — the same number the move and the
duplicate use — and its **size** is the size of the page next to it,
the page before it or the first page of the document. A size that is
asked for is the size the caller wanted; a size that is not a size is
refused by name. Where the upstream falls back on the size of a Letter
page when the document has no page to take the size from, here that is
a **refusal**: a blank page with no size of its own is not a page. The
tree of pages is now one rule with one door — `src/pageorder.rs` — and
the move, the reverse, the duplicate and the insert all read it.

**Arc C has landed (§1187).** The copy of a page is a page of the
document: it has an object number of its own, a dictionary of its own,
and it is in the tree of pages beside the page it came from. Its
**content** is copied with its bytes, so that what is written to the
copy is not written to the original; what the page **shows** — the
resources, the fonts, the images — is shared with the original. The
**annotations** are left behind, and the answer says how many: a widget
belongs to a field, a field belongs to the form, and a copy of a page
that is not in the form is not a page of the document. The upstream
copies the annotations, the widgets and the fields above them, and
renames the fields it copies; here the copy has no annotations of its
own. The number the copy has in the document is derived, and the rule
the page order is read by is written once, in `src/pageorder.rs`.

**Arc B carries two commands because reversing the page order is a reordering
of the page order.** The survey lists moving pages and reversing them as two
rows, and they are two rows; they are one arc because they are one rule — the
page order is a thing the battery can write — and because they land in one
module and one test. Every other arc of the first wave is one survey row, one
module, one command, one test.

In the first wave, nothing lands in two crates, so no arc needs two rows. The writer
(`craftkit-pdf-writer`) is not touched by the first wave: every arc of it is a command
the PDF battery runs over a document it already opens, and the bytes on disk
are the writer's business. **Arc E is the one that could need it** — a page
taken from another file is written by the writer — and if that turns out to
be so, Arc E grows a second row and a second section, and §1189 stops being
the last section of the plan's range. The second wave asks more of the writer
— arc O writes files of its own, and arc T writes another format — and each
of those arcs will say what it needs.

## 3. The order, and what each arc ships

| arc | ships | cost |
|---|---|---|
| A | the search: matches per page, with the page they were found on | medium — a text reader the battery does not have yet, and the matching rules are the work |
| B | the page order: move a page, and reverse the order | small — the page tree is already a tree, and both are permutations of it |
| C | the duplicated page | small — a copy of a page that already exists in the document |
| D | the blank page | small — a page with no content, placed where it was asked for |
| E | the inserted pages from another file | large — a second document open at once, and a copy across documents |
| F | the link annotations | medium — four commands over one annotation kind, and the link's target is a reference into the document |
| G | the switched optional-content layer | medium — a setter for a tree the battery can already read |
| H | the comment's status, lock and replies | medium — three commands, and a reply is a comment with a parent |
| I | the accessibility report | medium — the checks are many and each one is a rule of its own |
| J | the XFDF that carries comments | medium — two commands, and the format's comment half has to be read as well as written |
| K | the colour preflight | medium — three checks, and the output intent is a document-level fact |
| L | the page numbers and the Bates stamps | medium — a stamp is content, and the numbering has to be stated as a rule |
| M | the converted page content | large — the content stream is rewritten, and a wrong conversion is a wrong document |
| N | the exported images | medium — the images are decoded and written out, and a decoder is a thing the battery does not have |
| O | the extracted pages, each in a file of its own | large — a new file is a new document, and a page copied out of one is written by the writer |
| P | the replaced text | large — the content streams are rewritten, and a wrong replacement is a wrong document |
| Q | the scripts the document carries, run | large — a script engine is a new model, and what a script may write is a rule of its own |
| R | the signed document | large — a signature is a new model: the key, the digest and the field that carries them |
| S | the text of a page, read as characters | large — recognition is a new model, and what it reads is not the page's own text |
| T | the export to another document format | large — another format is another model, and the mapping between the two is the work |
| U | the optimized document | large — the document is rewritten, and the size that comes out is the size that was asked for |
| V | the imposed sheet | large — the sheet is a new model, and the placement of the pages on it is the rule |
| W | the enhanced page | large — deskew, denoise and binarize are three operations over a raster the battery does not have yet |
| X | the auto-tagged document | large — the structure tree is written, and the tags are a model the battery only reads today |
| Y | the measurement of a page | small — the facts are facts the tree already holds, and the answer is one the tree already gives |

The order is the survey's order, and it is roughly the order of the surface:
search and page management first, because they are what a caller asks for
most; the annotation and comment work next, because it is the middle of the
battery's existing surface; the reports and the conversions last, because
they are the heaviest and the least often wanted.

**Nothing ships before Arc A.** Arcs B through N are each a visible command
and each stands on its own, so unlike a plan whose early arcs are refactors,
this one has no invisible preparation: the first arc is already something an
agent can call. The plan is one batch, and the arcs are ordered for review,
not for dependency — with the exception of E, which waits on the open question
in §6 about holding two documents at once.

**The second wave follows the first, and it is the heavier half.** Arcs O
through X are the models the tree does not have yet, so they are the arcs
that carry the design; arc Y is the exception, because the measurement is the
tree's own measurement and only the battery that owns it changes.

## 4. The tests

The house rule: **the crate's own rule has a test.** A rule with no test is a
habit. Each arc's test file is written in the same arc that adds the port
row.

| arc | the test that must exist |
|---|---|
| A | a term that is on page two is found on page two and not on page one; a term that is nowhere is reported as no matches; a term with no text at all is refused rather than matched against an empty page |
| B | a page moved earlier is earlier in the page tree; a page moved later is later; the pages that were not moved keep their place; reversing twice is the order it started with |
| C | the duplicated page holds the same content as the page it was copied from; the copy is a new page and changing it does not change the original |
| D | the blank page is inserted at the position it was asked for; a position past the end of the document is refused, not clamped |
| E | a page of the other document comes into this one as a page of this one; a document that cannot be opened is an error, not an empty insertion |
| F | a link added is listed; an edit changes what the list reports; a deleted link is not listed; a link to a target that does not exist is refused |
| G | a layer switched off is not in what the battery reads as visible; a layer switched on is; the state that was written is the state that is read back |
| H | a comment's status is read back as it was set; a locked comment refuses an edit; a reply is a comment with the one it answers as its parent |
| I | a document with an untagged figure is reported; a document that passes the check is reported as passing; the report names what it checked and what it found |
| J | the XFDF written carries the comments; the XFDF read brings the comments back, with their status and their replies |
| K | a document with a transparency group is reported; a document with no output intent is reported; a spot colour is reported |
| L | the numbers stamped on the pages are the numbers that were asked for, and the stamp is content of the page |
| M | a page converted to gray no longer carries rgb content; a converted page still renders the same shapes; a conversion that cannot be done is refused |
| N | the images exported are the images the page holds, and the count matches; a page with no images exports nothing rather than failing |
| O | a page extracted is a file that holds that page; a page range past the end of the document is refused, not clamped; the file that is written holds the content of the page it was made from |
| P | the text replaced is the text that was found; a term that is nowhere is reported as no matches rather than a silent success; a document the replacement breaks is refused rather than written |
| Q | the scripts that ran are the scripts the document carried; a document with no scripts says so; a script that fails is reported as a failure and the document is left as it was |
| R | the signature is read back as it was written; a document that cannot be signed is refused rather than signed with nothing; the content that was signed is the content that is there afterwards |
| S | the characters read are the characters on the page; a page with no text is reported as nothing to read rather than as empty text; text that cannot be read is reported as uncertain rather than as fact |
| T | the exported document holds the content of the one it came from; a format that cannot hold the content is refused rather than written with the content dropped; the export is read back as a document |
| U | the optimized document is smaller than it was; it still holds the same pages and the same text; an optimization that cannot be done is refused rather than silently skipped |
| V | the pages are placed on the sheet in the order and the count that were asked for; a count that does not fit the sheet is refused; the sheet is read back as the placement that was written |
| W | a deskewed page is straight; a denoised page carries less noise; a binarized page carries two tones; a page that cannot be enhanced is refused rather than written unchanged without saying so |
| X | the structure tree written is the tree the battery reads; a tagged figure reads as tagged; a document that cannot be tagged is refused rather than left untagged |
| Y | the distance, the perimeter and the area of a path are the ones the path's points give; a path that does not close encloses nothing and is refused; the answer is the same answer the tree gives elsewhere |

The **refusals** are the tests that matter. A page number past the end of the
document, a link to a target that does not exist, and a colour conversion
that cannot be done are the three places where the house rule — *refuse, do
not clamp* — and a comfortable port would disagree.

## 5. What it does not do

**The upstream's rendering, viewer and application surfaces.** They are not
rules about a document; they are a front end's own business, and the tree's
front ends draw their own.

That is the whole of what is refused. Every other capability the upstream has is
in one of the two waves of §2 — the rows the survey held back are the second
wave, and the row it marked skip is arc Y, which lands in the cad battery.

## 6. The open questions

The survey wrote down what it could not read or decide, and those are the
questions this plan does not answer.

- **Whether the upstream's text editing could be ported at all.** The
  "later" verdict for text replace is a size judgement, not a design one, so
  it is not settled by this plan.
- **Whether inserting pages from another file is really a port.** It needs a
  second document open at once, and the survey did not check whether the
  battery's session model can hold two. Arc E waits on this: what would
  settle it is a reading of the session model, and a decision about whether
  the second document is a parameter or a second session.
- **Whether craftkit has a measure capability elsewhere.** The survey only
  grepped the PDF battery and the image crate, so the "skip" verdict on
  measurement is the weakest row it wrote. What would settle it is a grep of
  the whole tree for the measure capability, and if the vector and CAD
  batteries do not cover it after all, the row is a PORT and not a SKIP.
- **Whether the PDF writer supports an incremental save.** The survey found
  no command id announcing it, but did not read the writer's source. What
  would settle it is a reading of `craftkit-pdf-writer`; if it does, some of
  these arcs get cheaper, because a write that is incremental does not
  rewrite the whole document.
- **The upstream's rendering, viewer and application surfaces** were
  deliberately not surveyed: they are front-end concerns with no place in a
  battery.
- **The upstream's PDF/X and Arlington validation and its linearization** are
  gaps in the upstream's own docs, so they are not candidates.

**The second wave leaves the shape of its new models open.** The first wave
adds commands over facts the tree already holds; the second wave adds models
the tree does not have — the signed document, the recognised characters, the
other document format, the imposed sheet, the enhanced raster, the written
structure tree, the extracted file. What each of them is made of, what a
caller may put into it and what comes back out of it are the questions this
plan does not answer, and each arc will have to state its own model before it
writes its command. The one exception is arc Y: the measurement is the tree's
own measurement, so its shape is the cad battery's and not this plan's.

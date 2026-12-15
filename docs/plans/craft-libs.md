# The craft-libs plan: what the upstream has and this tree does not

The upstream is a large collection of format crates; this tree reads and writes a
small fraction of those formats today. This plan names the capabilities worth
porting, the arcs that would port them, and the order the arcs would come in.

The plan holds **twenty-one arcs** and reserves **§1254 to §1364** of the README:
nine arcs for the first wave and twelve for the second, and the second wave is
the whole upstream.

Nothing here is built. Every arc below is future work, and every capability
named as absent is absent as of this writing.

## 0. The rule

Every arc serves one rule: **a file format is read and written by one shared
library, and the batteries call it.**

## 1. What the survey found

| capability | upstream path:line | craftkit's state | verdict |
|---|---|---|---|
| TIFF / BigTIFF read and write (IFD chain, Exif/GPS pointers, strips and tiles) | `crates/tiff/Cargo.toml:3` | absent | PORT |
| WebP read and write (canvas, alpha, animation frames) | `crates/webp/Cargo.toml:3` | absent | PORT |
| 3-D mesh containers: STL, OBJ, glTF/GLB, 3MF, PLY, FBX behind one neutral model | `crates/mesh/Cargo.toml:3` | absent — craftkit has no mesh format at all | PORT — two arcs: the plain containers, and the ones that need a package or a markup |
| Spreadsheet workbook of the legacy binary kind (BIFF8) read | `crates/xls/Cargo.toml:3` | absent (only the OOXML workbook reader) | PORT |
| Windows metafiles (WMF, EMF, EMF+) read and write into a neutral vector picture | `crates/metafile/Cargo.toml:3` | absent | PORT |
| Machine output languages: Grbl G-code writer, HP-GL / DMPL / GP-GL plotter commands | `crates/gcode/Cargo.toml:3`, `crates/plotter/Cargo.toml:3` | absent | PORT |
| Settings that survive: app-owned TOML settings, atomic saves, damaged-file recovery | `crates/settings/Cargo.toml:3`, `crates/atomic/Cargo.toml:3` | absent | PORT |
| PostScript/EPS interpreter (paints EPS into PDF or a raster) | `crates/ps/Cargo.toml:3` | partial — craftkit exports EPS, nothing reads or interprets it | PORT |
| OpenDocument spreadsheets (.ods) read | `crates/ods/Cargo.toml:3` | absent | LATER |
| WordprocessingML document (.docx) read and write over a shared word model | `crates/docx/Cargo.toml:3`, `crates/wordmodel/Cargo.toml:3` | absent | LATER |
| Layered image format (.psd/.psb) lossless read and write | `crates/psd/Cargo.toml:3` | absent | LATER |
| Camera raw containers (CR2, NEF, ARW, RAF, DNG) to a neutral raw image | `crates/raw/Cargo.toml:3` | absent | LATER |
| Audio codecs beyond WAV (FLAC, MP3, AAC, ALAC, Opus, Vorbis, AC-3) | `crates/audio/Cargo.toml:4` | partial (only the WAV reader and writer) | LATER |
| ICC colour management: profile parse/write, transforms, intents, LUTs, gamut checks | `crates/cms/Cargo.toml:9` | absent | LATER |
| Readers for other tools' native design containers | `crates/fig/Cargo.toml:3`, `crates/sketch/Cargo.toml:3`, `crates/penpot/Cargo.toml:3`, `crates/xcf/Cargo.toml:3` | absent | LATER |
| Shared egui widget and design-system library | `crates/ui/Cargo.toml:4` | absent | LATER |
| Mail, cloud, presence/chat, e-sign and AI-provider abstractions | `crates/proto/Cargo.toml:3`, `crates/cloud/Cargo.toml:3`, `crates/review/Cargo.toml:3`, `crates/esign/Cargo.toml:3`, `crates/ai/Cargo.toml:3` | no home | SKIP |

Eight rows are PORT, and the settings row is two arcs — the settings file
itself, and the atomic replacement of a file — so the ports are nine arcs.

The LATER rows are named here, and each is an arc of the second wave in §2.
The OpenDocument workbook, the word-processing document format and its model,
the layered image format, camera raw, the other audio codecs, colour
management, the foreign design containers and the shared widget library are
each a project of its own rather than a command, and each is now planned as
an arc.

The SKIP row is out of scope for a reason that is not technical: mail, cloud,
presence, e-sign and the AI-provider abstractions are vendor services and
collaboration, and neither is this tree's business.

## 2. The arcs

| arc | rule | from | to | module | command | test | section |
|---|---|---|---|---|---|---|---|
| **A** | TIFF is read and written by one shared library | `docs/plans/craft-libs.md` | `craftkit-tiff` | `src/lib.rs` | `craftkit-tiff::Tiff::read` | `crates/craftkit-tiff/tests/tiff.rs` | §1254 |
| **B** | WebP is read and written by one shared library | `docs/plans/craft-libs.md` | `craftkit-webp` | `src/lib.rs` | `craftkit-webp::WebP::read` | `crates/craftkit-webp/tests/webp.rs` | §1255 |
| **C** | every mesh container that is a plain file is read into one neutral mesh model | `docs/plans/craft-libs.md` | `craftkit-mesh` | `src/lib.rs` | `craftkit-mesh::Mesh::read` | `crates/craftkit-mesh/tests/mesh.rs` | §1256 |
| **D** | the legacy binary workbook is read by the grid battery | `docs/plans/craft-libs.md` | `craftkit-plugin-grid` | `src/xls.rs` | `grid.workbook.import.xls` | `crates/craftkit-plugin-grid/tests/xls.rs` | §1257 |
| **E** | a metafile is read and written into one neutral vector picture | `docs/plans/craft-libs.md` | `craftkit-metafile` | `src/lib.rs` | `craftkit-metafile::Metafile::read` | `crates/craftkit-metafile/tests/metafile.rs` | §1258 |
| **F** | the machine-output languages are written by the vector battery | `docs/plans/craft-libs.md` | `craftkit-plugin-vector` | `src/machine_output.rs` | `vector.machine.output.export` | `crates/craftkit-plugin-vector/tests/machine_output.rs` | §1259 |
| **G** | the settings file is read and written by one shared library | `docs/plans/craft-libs.md` | `craftkit-settings` | `src/lib.rs` | `craftkit-settings::Settings::save` | `crates/craftkit-settings/tests/settings.rs` | §1260 |
| **H** | a file is replaced atomically, or not at all | `docs/plans/craft-libs.md` | `craftkit-atomic` | `src/lib.rs` | `craftkit-atomic::replace` | `crates/craftkit-atomic/tests/atomic.rs` | §1261 |
| **I** | an EPS file is interpreted, not only written | `docs/plans/craft-libs.md` | `craftkit-plugin-vector` | `src/eps.rs` | `vector.eps.import` | `crates/craftkit-plugin-vector/tests/eps.rs` | §1262 |

**The second wave: the whole upstream.**

| arc | rule | from | to | module | command | test | section |
|---|---|---|---|---|---|---|---|
| **J** | the OpenDocument workbook is read by one shared library | `docs/plans/craft-libs.md` | `craftkit-ods` | `src/lib.rs` | `craftkit-ods::read` | `crates/craftkit-ods/tests/ods.rs` | §1353 |
| **K** | the word-processing document and its model are one shared library, and the battery's own commands over it are the word plan's arc | `docs/plans/craft-libs.md` | `craftkit-word` | `src/lib.rs` | `craftkit-word::Word::read` | `crates/craftkit-word/tests/word.rs` | §1354 |
| **L** | the layered image format is read and written by one shared library | `docs/plans/craft-libs.md` | `craftkit-psd` | `src/lib.rs` | `craftkit-psd::read_psd` | `crates/craftkit-psd/tests/psd.rs` | §1355 |
| **M** | the camera raw containers are read into one neutral raw image | `docs/plans/craft-libs.md` | `craftkit-raw` | `src/lib.rs` | `craftkit-raw::read_raw` | `crates/craftkit-raw/tests/raw.rs` | §1356 |
| **N** | the audio codecs that are arithmetic over bytes are read and written by one shared library | `docs/plans/craft-libs.md` | `craftkit-codec` | `src/lib.rs` | `craftkit-codec::decode_qoa` | `crates/craftkit-codec/tests/codec.rs` | §1357 |
| **O** | every colour in the tree is a colour in a space, and this arc is what says which space | `docs/plans/craft-libs.md` | `craftkit-cms` | `src/lib.rs` | `craftkit-cms::read_profile` | `crates/craftkit-cms/tests/cms.rs` | §1358 |
| **P** | other tools' native design containers are read by one shared library | `docs/plans/craft-libs.md` | `craftkit-foreign` | `src/lib.rs` | `craftkit-foreign::read_container` | `crates/craftkit-foreign/tests/foreign.rs` | §1359 |
| **Q** | the widgets the tree's own front ends draw are drawn once and shared, in code, with no image and no font file anywhere | `docs/plans/craft-libs.md` | `craftkit-ui` | `src/lib.rs` | `craftkit-ui::button` | `crates/craftkit-ui/tests/ui.rs` | §1360 |
| **R** | the binary workbook is read by one shared library | `docs/plans/craft-libs.md` | `craftkit-xlsx` | `src/xlsb.rs` | `craftkit-xlsx::read_xlsb` | `crates/craftkit-xlsx/tests/xlsb.rs` | §1361 |
| **S** | the mesh containers that need a package or a markup are read into the same neutral mesh model | `docs/plans/craft-libs.md` | `craftkit-mesh` | `src/lib.rs` | `craftkit-mesh::Mesh::read` | `crates/craftkit-mesh/tests/mesh.rs` | §1362 |
| **T** | the FBX container is read into the same neutral mesh model | `docs/plans/craft-libs.md` | `craftkit-mesh` | `src/lib.rs` | `craftkit-mesh::Mesh::read` | `crates/craftkit-mesh/tests/mesh.rs` | §1363 |
| **U** | the Alembic container is read into the same neutral mesh model | `docs/plans/craft-libs.md` | `craftkit-mesh` | `src/lib.rs` | `craftkit-mesh::Mesh::read` | `crates/craftkit-mesh/tests/mesh.rs` | §1364 |

The second wave is the rest of the upstream, and it is **twelve arcs**, one for
each row the survey rated LATER. The survey's "later" verdicts were judgements
about **size** — how much work a row was — and not about **scope**: what was
in scope was never in question, and the owner has now decided that every
capability the upstream has is in scope. So a row that was held back is now
an arc, and nothing is held back.

**A shared library is a library, not a battery.** The crate is named, and the
batteries that use it get **their own commands** — the command ids in this
table name the capability the library owns, and a battery that exposes one of
them to a door exposes it in the battery's own terms. The **word-processing
model and its reader** are the library, and the **battery's commands** over it
are the prose plan's arc (`docs/plans/wordcraft.md`); the **other audio
codecs** are the library, and the **sound battery's commands** over them are
the sound plan's business. The same answer does not live in two places: the
library answers for the format, the battery answers for the work.

**Arc Q is a front-end crate**, and it changes nothing about the thin front
end: a front end still never writes the document, never calls the evaluator,
and never keeps a value the evaluator computes. What the crate shares is the
drawing of the widgets, and that is drawn once, in code.

**Six of the nine arcs land in new shared library crates** — `craftkit-tiff`,
`craftkit-webp`, `craftkit-mesh`, `craftkit-metafile`, `craftkit-settings` and
`craftkit-atomic` — a library named for the format or the job it does, at the
layer the file formats live in. **Three land in an existing battery crate**:
the legacy workbook in the grid battery, and the machine-output languages and
the EPS reader in the vector battery.

**Every arc of the second wave adds a crate** — seven shared libraries, at the
layer the file formats live in, and one front-end crate, where the front ends
live — and each of them carries the three extra edits below.

An arc that adds a crate carries **three extra edits** on top of its own three:
the workspace `Cargo.toml`, the row in the layer table, and the row in
`docs/architecture.md`. A crate that is not in the layer table is a finding, so
an arc that added a crate and forgot those edits would not build.

The arcs reserve **§1254–§1262** of the README, one section per arc, in
order, and the second wave reserves **§1353–§1364**, one section per arc, in
order.

The arcs are in the survey's order, and they are deliberately not one
capability per arc in the abstract: the TIFF, WebP and mesh libraries are the
formats themselves, the workbook and EPS arcs are where a document already
lives, and the two settings arcs are small enough to be done properly before
anything depends on them.

**Arc I has landed (§1262).** The plan's **crate**, **module** and
**command** were all right: an EPS file is interpreted, not only written,
and the command is `vector.eps.import`.

The **reader** is the tree's own: a small **PostScript** reader that
plays the part of the language that draws — the paths, the fills, the
strokes, the state and the place — and it plays it into the tree's own
model of a path. An operator it does not know is **counted**, and the
count is in the answer.

What the port found is that the upstream's reader is a **whole**
PostScript interpreter that paints into a raster or a PDF, and that the
tree's own **EPS writer** had a fault of its own: it put its
definitions in a dictionary and then closed the dictionary, so the names
were out of scope when the drawing used them. The writer is fixed, and
the round trip is exact.

The **text** of a file is not read, and neither are the images, the
shadings and the clip; the section says so.

**Arc H has landed (§1261).** The plan's **crate**, **module** and
**command** were right: a file is replaced atomically, or not at all, and
the entry point is the **symbol** — `craftkit-atomic::replace` — because
a library contributes no command to the registry.

The library is at **L0** and it depends on nothing at all: a stage file
beside the file, a flush, and a rename.

What the port found is that the **stage file is beside the file**, and
that is the whole trick: a stage file on another disk is a copy, and a
copy can be half done. The stage is **flushed before the rename**, a
stage file that is there already is not written through, and the
**permissions** of the file that is replaced are given to the stage
before it is renamed over it.

The **settings file** now saves that way, and the settings crate moved a
layer to be above the atomic one.

**Arc G has landed (§1260).** The plan's **crate**, **module** and
**command** were right: the settings file is read and written by one
shared library, and its entry point is the **symbol** —
`craftkit-settings::Settings::save` — because a library contributes no
command to the registry.

The library is at **L0**, beside the other readers of files that are
not packages, and it depends on nothing at all: the file is the **flat**
half of TOML, and the tree has no TOML of its own.

What the port found is that the upstream's settings file is **not one
file**: it is a store of the settings of the program, the profiles, the
presets and the paths they live at, and it is a whole TOML document
with sections, arrays and tables of tables. This crate is one file of
key and value, read strictly or recovered kindly, and it says so.

What it does not settle is said in the section: the file is not written
atomically and there is no backup of it and no lock over it — that is
the **atomic** library, and it is the next arc.

**Arc U has landed (§1364).** The plan's **crate**, **module**,
**command** and **test** were all right: the Alembic container is read
into the same neutral mesh model, and the entry point is the **symbol**
— `craftkit-mesh::Mesh::read` — because a library contributes no
command to the registry.

The **Ogawa** container is a tree of **groups** and **blocks of data**,
and every link in the tree is a number that says where the thing it
names lives in the file. The **highest bit** of that number says
whether it names a group or a block of data.

What the port found is that the file is a tree of **objects**, and that
each object says what it is in its **schema** — a transform, a mesh, a
face set — and that a mesh says where its points are, which points make
a face and how many corners each face has. And that the **scope** of a
parameter is said in words: per vertex, per face, per corner, or the
same for all of them.

And that the file **winds its polygons the other way round**, and that
the **transform** of an object has no place in this model, so it is a
warning, and the **hierarchy** of the objects is not kept either.

The **HDF5** container, the older one, is **refused by name**.

**Arc T has landed (§1363).** The plan's **crate**, **module**,
**command** and **test** were right, and the plan's **rule** said *the
binary mesh containers*, which is two of them: the arc reads the
**FBX** one, and the rule is amended forward to name it. The
**Alembic** container is the plan's **arc U** (§1364).

The **FBX** container is a **magic**, a **version**, and a tree of
**records**. Every record says where it ends, how many properties it
has and how long the list of them is; then come the properties, and
then the records under it.

What the port found is that **a property is a type and a value**, and
that the type may say the value is an **array** — a count, an
**encoding** and a payload, and the encoding may say the payload is a
**zlib** stream. And that **a polygon ends with a negative number**:
the indices of the vertices of a polygon are the numbers of the points,
and the last one is the complement of its number.

And that a **layer** says how its numbers are numbered: the **mapping**
says whether they are per vertex, per face, per face-corner or the
same for all of them, and the **reference** says whether they are the
numbers themselves or indices into them.

What the arc does not settle is said in the section: the **text** form
of FBX is refused by name, and the **transform** of a model is a
warning.

**Arc S has landed (§1362).** The plan's **crate**, **module**,
**command** and **test** were all right: the containers that need a
package or a markup are read into the same neutral mesh model, and the
entry point is the **symbol** — `craftkit-mesh::Mesh::read` — because a
library contributes no command to the registry.

The **3MF** container is a **package**: the model is a part of a ZIP
archive, and the part is XML. The **COLLADA** container is a
**markup**: the whole file is XML, with its geometries in a library and
its materials in another.

The crate **moved a layer**, from L1 to L2: a container of a shape may
be a package, and the package reader is one layer down.

What the port found is that the two containers are **not the same
shape**: the 3MF file says what its numbers mean in a **property
group** — a group of materials, or of colours, or of texture
coordinates — and the COLLADA file says it in an **input** with an
**offset**, and the numbers of a face are interleaved. And that the
**model of this tree is smaller than the upstream's**: it has no
nodes, no transforms and no cameras, so what the file says about the
place of an object is a **warning** and not a value.

The **FBX** and **Alembic** containers are a binary container of their
own, and they are the plan's **arc T** (§1363).

**Arc Q has landed (§1360).** The plan's **crate**, **module** and
**test** were right, and the plan's **command** named a thing that does
not exist: a library contributes no command to the registry, so the
arc's entry point is the **symbol** — `craftkit-ui::button` — and the
plan's row is amended forward.

The library is at **L3**, above the kit's own types: a widget is made of
the tree's own colours and the tree's own boxes, and it says nothing
about the document.

The **rule** of the arc is kept as the plan wrote it, and it is what the
crate holds: the **theme** (the colours and the sizes), the **states** a
widget is in, and the **marks** a widget is made of — the boxes, the
paths and the text.

The crate knows **no toolkit**. It does not draw on a screen and it
holds no window: it says what a widget looks like, and the front end
paints it with the toolkit the front end has. That is what lets the
window and the browser door share one set of widgets, and it is why the
**window** now draws its buttons and its headings with the shared
widgets.

What the port found is that the upstream's shared widgets are **three
hundred and fifty-seven thousand lines** over seven crates, and that
they carry **SVG icon sets** and **Inter fonts** as files — neither of
which this tree may hold. So the port is not the upstream's surface: it
is the **rule** the upstream's surface serves, and this crate holds the
widgets a front end of this tree actually draws.

What the arc does not settle is said in the section: the tree's own
typeface does not have every letter yet, so a label is measured with
what it has and the missing letters are reported; and the **browser
door** does not draw the shared widgets yet.

**Arc P has landed (§1359).** The plan's **crate**, **module** and
**test** were right, and the plan's **command** named a thing that does
not exist: a library contributes no command to the registry, so the
arc's entry point is the **symbol** — `craftkit-foreign::read_container`
— and the plan's row is amended forward.

The library is at **L2**, above the tree's own **package reader**: a
design container is a **package** — a ZIP archive of JSON parts — and
the package is a reader of its own. It is beside the workbook readers,
for the same reason.

The **model** is the point of the arc: a foreign design file is a set
of **pages**, and a tree of **nodes** under them, and both containers
are read into that one model — the **Sketch** file (`.sketch`) and the
**Penpot** export (`.penpot`).

The **rule of the version** is the one the plan asks for: a version
this reader does not know is **refused**, and not guessed at. A Sketch
file says which **format version** it is and which version of Sketch
saved it, and a file outside the range this reader was written for is
an error with the number in it.

The **rule of the missing file** is the other one: a container that
names a file the archive does not hold — an image in a Sketch layer, a
media record in a Penpot shape — is **refused**. A hole in the drawing
is reported, and not filled with nothing.

What the port found is that **the two containers are the same shape**:
both are a ZIP archive whose parts are JSON, and both keep the tree in
one place — the Sketch page's `layers`, and the Penpot shape's
`shapes`. And that **the version of a Sketch file is two numbers**:
the version of the app that saved it, and the version of the format
itself, and only the second one says what the file means.

What the arc does not settle is said in the section: the **`.fig`**
container of Figma needs a **zstd** decoder and a **binary schema**
codec, and the **`.xcf`** container of GIMP needs **gzip** — and the
tree has neither.

**Arc O has landed (§1358).** The plan's **crate**, **module** and
**test** were right, and the plan's **command** named a thing that does
not exist: a library contributes no command to the registry, so the
arc's entry point is the **symbol** — `craftkit-cms::read_profile` — and
the plan's row is amended forward.

The library is at **L0**: a colour space is arithmetic over numbers,
and an ICC profile is a file of numbers.

The **rule** of the arc is kept as the plan wrote it, and it is what
the crate holds: the **spaces** (the primaries, the white point and the
curve), the **conversions** between them, the **profiles** that say
which space a device is in, and the **gamut**.

The **rule of the gamut** is the one the plan asks for: a colour
outside the destination gamut is **reported**, not clamped. Clamping
would turn an impossible colour into a possible one that is not the
colour asked for.

What the port found is that **the ICC connection space is the D50 white
point** and that **a profile says its colour space in its header and
nowhere else**: the four-letter signature at bytes sixteen to twenty,
and the PCS beside it. The primaries are the three colourant tags, and
a profile that says its white point in other terms carries the matrix
(`chad`) that adapts it.

What the arc does not settle is said in the section: the **LUT** tags
are not evaluated, the **parametric** curves are refused by name, and
the **gamut mapping** of a profile is not read.

**Arc N has landed (§1357).** The plan's **rule**, **crate**,
**module** and **test** were amended forward, and the plan's **command**
named a thing that does not exist.

The plan's crate was `craftkit-audio`, but the tree's `craftkit-audio`
is **the mixer**: the samples of many tracks, summed into one. The
codecs are a different thing, and they are their own library —
`craftkit-codec` — at **L0**, beside the TIFF and the WebP: a codec is
arithmetic over the bytes of a stream, and it depends on nothing.

The plan's rule was amended from *the other audio codecs* to **the
audio codecs that are arithmetic over bytes**, because that is what
this arc is: the **QOA** codec (a whole file, read and written) and
three dialects of the **ADPCM** family (the IMA one and the Microsoft
one in their WAV blocks, and the Yamaha one as a raw stream). Every one
of them has a reader and a writer.

What the port found is that **the ADPCM family is one machine with
several front ends**: the predictor, the step size and the table of
steps are shared, and what changes is the block layout, the width of a
code and which channel a code belongs to.

What the arc does not settle is said in the section: the **Flash**
dialect needs a **bit reader** under it, and the tree has none yet, and
the compressed codecs — **MP3**, **AAC**, **ALAC**, **Opus**,
**Vorbis**, **FLAC**, **AC-3**, **SBC**, **G.722**, **G.726** and
**GSM** — are refused by name.

**Arc M has landed (§1356).** The plan's **crate**, **module** and
**test** were right, and the plan's **command** named a thing that does
not exist: a library contributes no command to the registry, so the
arc's entry point is the **symbol** — `craftkit-raw::read_raw` — and the
plan's row is amended forward.

The library is at **L1**, above the tree's own **TIFF reader**: a raw
container in the TIFF layout is a TIFF file, and the mosaic is one of
its directories. The one container that is not a TIFF at all — the
**MRW** — is read by the crate itself.

The **model** is the point of the arc: a raw image is the **mosaic**
(the samples and the **pattern** of the colours they are in), the
**levels** (the black, the white, the **active area**), the **shape**
(the crop, the orientation) and the **camera**. The samples come out
**as the file stores them**: black is not subtracted, nothing is scaled,
nothing is cropped and nothing is demosaiced.

What the port found is that **the layout is the same in almost all of
them** — a preview, and one directory that holds the mosaic — and that
the makers differ in where they put that directory and in how the
samples are packed inside it, and in nothing else that matters here.

What the arc does not settle is said in the section: the **codecs that
hide the samples** — the lossless JPEG, the maker's own Huffman
coding, the compressed RAW — are **refused by name**, and so are the
**maker notes**, whose colour matrices and white balance are not read.

**Arc L has landed (§1355).** The plan's **crate**, **module** and
**test** were right, and the plan's **command** named a thing that does
not exist: a library contributes no command to the registry, so the
arc's entry point is the **symbol** — `craftkit-psd::read_psd` — and
the plan's row is amended forward.

The library is at **L1**, above the **inflate**: the format's own zip
compression is the tree's own, and the file is read with nothing else.

The **file** is read in the two forms it has — the **PSD** and the large
**PSB** — and what is read is the **header**, the **colour mode data**,
the **image resources** (counted), the **layers** (their box, their
name, their opacity, their blend, and the pixels of each of their
channels) and the **flattened** picture.

What the port found is that the **PSB** differs in exactly **two
numbers** — the lengths of the layer section and of the mask section
are sixty-four bits wide instead of thirty-two — and that a **layer's
pixels live in the layer's own box**, not in the canvas.

The **writer writes a flat picture**: the layers of a document are not
written, the image resources are not written, and a mode that needs
colour mode data — the indexed one and the duotone one — is refused
rather than written without its palette or its ink.

**Arc F has landed (§1259).** The plan's **crate** and **module** were
right, and the plan's **command** was amended forward: the tree's own
name for it is `vector.machine.output.export`, beside
`vector.export.svg` and `vector.export.eps`.

The **languages** are four: the **Grbl** G-code of a laser or a mill,
the **HP-GL** of a plotter, the **DMPL** of a cutter and the **GP-GL**
of the older plotters. The upstream's own DMPL framing is experimental
and says so, and this crate writes what the language says.

What the port found is that the languages have **no curves**: every one
of them moves a head from point to point, and the upstream says that
flattening them is the caller's business. This tree flattens them
itself, with the tree's own geometry, and the unit of the drawing is a
point and the programs are in millimetres.

The **Silhouette** dialect and the plotter lineage of the upstream are
not written here, and the section says so.

**Arc E has landed (§1258).** The plan's **crate**, **module**,
**command** and **test** were all right: a metafile is read and written
by one shared library, and its entry point is the **symbol** —
`craftkit-metafile::Metafile::read` — because a library contributes no
command to the registry.

The library is at **L0**, beside the TIFF and the WebP: a metafile is
a list of records, and it is read with nothing but the standard
library.

The **picture** is the point of the arc: a canvas, and a list of items,
and an item is a **path** or **text**. The paths keep the segments the
file gave — a move, a line, a quadratic, a cubic and a close — and
nothing is flattened and nothing is guessed at.

The **two containers** are read into **one** canvas, because a
metafile is a program and a program has a state: the pen, the brush,
the colour of the text, and the stack of the states that were saved.
The **enhanced** one is read and the older one is read, and the picture
is **written** back out as an enhanced metafile.

What the arc does not settle is said in the section: the writer writes
paths and not text, the **EMF+** records and the **PICT** container are
not read, and a bitmap is counted rather than kept, because the tree
has no decoder for one.

**Arc C has landed (§1256).** The plan's **crate**, **module** and
**test** were right, and the plan's **command** named a thing that
does not exist: a library contributes no command to the registry, so
the arc's entry point is the **symbol** — `craftkit-mesh::Mesh::read` —
and the plan's row is amended forward.

The library is at **L0**, beside the TIFF and the WebP: a mesh file is
a file of numbers, and it is read with the standard library, the
tree's own **JSON** and the tree's own **payload reader** — the
reader of a JSON value within limits, which was extended by one
method so that the web container's tables of tables are read by it too.

The **model** is the point of the arc: a mesh holds the pools of its
positions, its normals, its texture coordinates and its colours, and a
list of parts; a part holds its faces; a face holds its corners; and a
corner names a position, a normal and a texture coordinate, any of
which may be nothing at all. The **triangles** of a face are derived
when somebody asks for them, and are never stored.

The **readers** are five: the printing container in its binary and its
text forms, the modelling container, the scan container in its text and
its binary forms, and the web container in its JSON and its **GLB**
forms.

The plan's **rule** was amended forward as well: it said *every* mesh
container, and the arc reads the ones that are plain files. The two
that are a package or a markup — 3MF and COLLADA — need the tree's
package and markup readers, which live above this crate, and they are
the plan's **arc S** (§1362), reading into this same model. The two
that are a binary container of their own — FBX and Alembic — are two
more arcs: the **FBX** one is the plan's **arc T** (§1363) and the
**Alembic** one is the plan's **arc U** (§1364), and both read into this
same model.

**Arc B has landed (§1255).** The plan's **crate**, **module** and
**test** were right, and the plan's **command** named a thing that
does not exist: a library contributes no command to the registry, so
the arc's entry point is the **symbol** — `craftkit-webp::WebP::read` —
and the plan's row is amended forward.

The library is at **L0**, beside the TIFF container: a WebP file is a
list of chunks, and it is read with nothing but the standard library.

The plan's own survey row says what the arc is: "canvas, alpha and
animation frames". Those three are what the crate reads — the size of
the picture, whether it has an alpha channel, and the frames of an
animation with their places, their times and their flags.

The **codec** is not here, and the upstream's is not in its crate
either: its pixels come from another library and its encoder from a
third. So the bytes of a frame are carried as they are, and the
section says so.


**Arc A has landed (§1254).** The plan's **crate**, **module** and
**test** were right, and the plan's **command** named a thing that
does not exist: a library contributes no command to the registry, so
the arc's entry point is the **symbol** — `craftkit-tiff::Tiff::read` —
and the plan's row is amended forward.

The library is at **L0**, beside the other readers of files that are
not packages: a TIFF file is a chain of directories, and it is read
with nothing but the standard library.

A TIFF file is a **directory tree**: the chain of directories, and
under each of them the sub-directories and the **Exif** and **GPS**
pointers. The upstream reads that tree and hands back the **pieces**
of the picture — the strips or the tiles and where they are — and its
only decoding is a separate path for YCbCr pictures.

The tree's reader reads the **pixels** as well: a picture that is read
is a picture and not a list of pieces, and the two compressions the
tree reads are the plain one and the packed one.

The upstream reads ten families of **maker note** and this tree reads
none: a maker note is a private thing of a camera maker.

And the **image battery** asks the library for the size of a picture
and for its pixels, so the same answer does not live in two places.


**Arc K has landed (§1354).** The plan's **crate** was right —
`craftkit-word` — and so was its **module** and its **test**. The plan's
**command** named a thing that does not exist: a library contributes no
command to the registry, so the arc's entry point is the **symbol** —
`craftkit-word::Word::read` — and the plan's row is amended forward.

The library is at **L2**, above the package reader and the XML reader, for
the same reason the workbook reader is: a document is a **package**, and the
package is a reader of its own.

The **formats** here are three — `docx`, `markdown` and plain `text` — and
the rest of the upstream's are **not**: a format the library does not hold is
refused by name, and the battery's door over it is the word plan's arc
(§1313).

**Arc D has landed (§1257).** The plan's **crate**, **module** and
**test** were right, and the **command** is `grid.import.xls` — the
tree's own name for it, beside `grid.import.xlsx`, and not
`grid.workbook.import.xls`.

The reader is the grid battery's own and it is **beside** the command
that uses it, so the same answer does not live in two places: a
legacy workbook is a compound file, and the records of it are read for
the **values** of the sheets. The formulas of the file are not read —
the tree's formula language is its own — and a formula cell keeps the
result the file saved.

The gridcraft plan's **arc G** is this arc: the same reader and the
same command, and the gridcraft plan names it so.

**Arc R has landed (§1361).** The plan's **crate** was right: a binary
workbook is a workbook, and the tree reads workbooks in one library —
`craftkit-xlsx`, beside the reader of the workbook of the usual form.

A binary workbook is a **package** whose parts are **records** rather
than XML, and the reader reads the records that hold the **values**:
the numbers, the texts, the booleans and the errors, and the results
the formulas of the file kept. The formulas themselves are not read —
the tree's formula language is its own — and the number formats are
not read either.

The reader reads a **rich text** of the shared table in whichever of
the two layouts the file wrote it in, and it says so when it cannot:
the text of a cell that names a text that is not there is not read,
and the count says how many were not.

The gridcraft plan's **arc H** is this arc: the same reader and the
battery's own command over it.

**Arc J has landed (§1353).** The plan's **crate** was right: the
office spreadsheet is a document, and the tree reads documents in one
library — `craftkit-ods`, beside the reader of the word-processing
document.

The plan's **command** is `craftkit-ods::read` and not
`ods.workbook.read`: a library is not a battery, and it holds no
command of its own.

The plan said the workbook is read **and written**. It is **read**,
and the writer is not there: what a file of the office formats holds
beside its values — the styles, the settings and the manifest — is a
model of its own, and the tree's model of it is the tree's business.
The section says so.

The reader reads the **values** of the cells: the numbers, the texts,
the booleans, the dates and the times. The formulas of the file are
not read — the tree's formula language is its own — and a formula cell
keeps the value the file saved for it.

The gridcraft plan's **arc I** is this arc: the same reader and the
battery's own command over it.

## 3. The order, and what each arc ships

| arc | ships | cost |
|---|---|---|
| A | the TIFF and BigTIFF reader and writer, with the IFD chain, the Exif and GPS pointers, strips and tiles | medium — a container with many tags, and a round trip |
| B | the WebP reader and writer, with the canvas, alpha and animation frames | medium — a compressed format and an animation model |
| C | the neutral mesh model and the five container readers that fill it | large — one model and five parsers |
| D | the legacy binary workbook read, inside the grid battery | medium — a second workbook dialect, in the battery that already has one |
| E | the metafile reader and writer, producing a neutral vector picture | medium — a record format with drawing records |
| F | the machine-output writers: Grbl G-code, and the plotter languages | medium — two command vocabularies and a path to a plotter |
| G | the app-owned TOML settings file, with recovery from a damaged file | small — a small file format and a policy |
| H | the atomic replacement of a file, with the write-to-temporary and rename | small — one system call sequence, carefully |
| I | the EPS interpreter, painting into a raster or a PDF | large — a whole language, with a stack |
| J | the OpenDocument workbook reader and writer, a third workbook dialect | large — an office format, and a workbook model beside the two that exist |
| K | the word document model, with the reader and writer over it | large — a document model of its own, and a format on top of it |
| L | the layered image reader and writer, with the layers and channels | large — a layered picture, kept losslessly |
| M | the camera raw readers, with the demosaicing and the tone curve they need | large — five containers and a colour reconstruction |
| N | the other audio codecs: the decoders and the encoders | large — several compressors and a set of channel layouts |
| O | the colour management library: profiles, intents, transforms and gamut checks | large — and it touches everything that has a colour |
| P | the readers for other tools' native design containers | large — several private formats and a neutral model for them |
| Q | the shared widget crate: the tree's own front ends' widgets, drawn once in code | medium — a front-end crate, and a drawing in code |

The order runs from the self-contained formats to the ones that reach the
document model. A, B and E are libraries with no battery in them and can land
in any order; C is the largest and wants the model settled first; D, F and I
touch batteries and so want the libraries they call to exist; G and H are small
and are worth doing early, because H is what makes G's save safe and G is what
every future front end will want.

The second wave follows the first, and it follows the same discipline: **O**
before the others that have a colour, because a colour in a space is what the
rest of the wave is drawn in; **K** and **N** before the batteries that call
them, because the batteries' own commands come after the library they call;
and **Q** last, because a shared widget is worth sharing once there is more
than one front end to share it with.

## 4. The tests

| arc | the test that must exist |
|---|---|
| A | a TIFF round-trips: the same image written and read back is the same image; a BigTIFF file is read; a file with an unknown tag is read, not refused; a truncated file is refused, not faked |
| B | a WebP round-trips, with the alpha and the frames; a lossy image is read to the same canvas; a file with a broken chunk is refused |
| C | every container fills the same neutral mesh: the same solid in STL, in OBJ and in glTF gives the same model; a mesh with no geometry is refused; a container naming a missing external file is refused |
| D | the legacy workbook is read into the grid battery's own workbook model, cell for cell; a file that is not a workbook is refused; the battery's existing workbook tests still pass |
| E | a metafile is read into the neutral vector picture and written back; the records that carry no geometry are skipped; a malformed record is refused |
| F | the G-code writer emits the moves of a path, and the plotter writers emit their own vocabularies; a path with a move and no draw is refused |
| G | settings are written, read back, and equal; a damaged settings file is recovered by rule and the recovery is reported; a settings file with an unknown key is read without failing |
| H | the replacement is atomic: a reader never sees a half-written file; a failure before the rename leaves the old file untouched; the temporary file is taken back |
| I | an EPS is interpreted into a picture; an unknown operator is refused; a malformed file is refused rather than half-painted |
| J | an OpenDocument workbook round-trips: the same workbook written and read back gives the same cells; a cell with a formula is read with its formula; a file that is not a workbook is refused |
| K | a word document round-trips through the shared model: the same paragraphs written and read back are the same paragraphs; a document that names a part that is not there is refused |
| L | a layered image round-trips, layer for layer and channel for channel, with the alpha unchanged; a file with an unknown layer type is read, not refused; a truncated file is refused |
| M | a raw container is read into the neutral raw image, and the same file read twice is the same image; a container that is not raw is refused; a damaged frame is refused rather than half-read |
| N | every codec round-trips: what is written is what is read back, sample for sample; a file with a broken frame header is refused; a channel layout that is not supported is refused |
| O | a colour in a space converts into another space and back; a malformed profile is refused; a colour outside the destination gamut is reported, not clamped |
| P | each foreign container is read into the neutral model; a container naming a missing external file is refused; an unknown version is refused, not guessed |
| Q | each widget draws something, and the drawing is not empty; no widget needs an image file or a font file; the widget crate writes no document |

## 5. What it does not do

Everything else the upstream has is an arc above. The **OpenDocument
workbook**, the **word-processing document format and its model**, the
**layered image format**, **camera raw**, the **other audio codecs**,
**colour management**, the **foreign design containers** and the **shared
widget library** are the second wave; the eight rows the survey rated PORT are
the first, and they are nine arcs. The plan refuses one thing.

**The mail, cloud, presence and chat, e-sign and AI-provider abstractions**
are refused, and the reason is this tree's own posture rather than a
judgement about the upstream: the kit makes no outbound call and holds no
credential, and the decision recorded for the model call belongs to the host
(`KNOWN-GAPS.md` §5). A client for a vendor's service would be a client for
nothing.

What is ported instead is named in one line: the **model** each of those
abstractions carries — a message, a chat, a signature, a model's request — is
a fact a battery can hold, and where a battery holds it, it is that battery's
arc.

## 6. The open questions

The second wave leaves open what the first wave did not have to answer: which
battery owns each format in practice, and whether a colour space travels with
the document or is fixed by the tree; what a raw file's tone curve does to the
colours of the document that holds it; and how a word document's fonts are
held in a tree that holds no font file. Those are answered by the arcs as they
land, and each of them belongs to the arc that carries the capability.

The upstream has no roadmap and no gap document, so its own priorities are
only in its README and its changelog, and this plan reads priorities out of
what the crates exist.

The survey did not read the upstream's 238 crate READMEs individually. A crate
whose description hides its user-visible surface may hide a capability that is
ranked too low here, or not at all.

The survey did not verify craftkit's absence exhaustively. Its greps were
format-name based, so a format craftkit supports under an unexpected name may
be misreported as absent.

The survey did not read the whole of the cad battery, so it cannot say whether
a three-dimensional notion hides there — which is the same question Arc C
touches, and Arc C's model may have to wait for that answer.

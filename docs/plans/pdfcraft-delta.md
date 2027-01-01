# The pdfcraft delta plan: what pdfcraft added since the last sync and the pdf battery does not do

This plan is about the **delta**: the capabilities that landed in pdfcraft
between the last sync (2026-11-25) and the sync of 2026-12-27, and that the
`craftkit-plugin-pdf` battery does not have. It **sits beside**
[`pdfcraft.md`](pdfcraft.md), which planned the upstream as it stood at the
first survey; that plan's twenty-five arcs have all landed. This one does not
replace it and does not repeat it.

Nothing in this file says that any of it exists today: every arc below is
future work. The plan holds **twelve arcs**, reserves README sections
**§1450 to §1461**, and comes from the delta survey in
[`../survey-sync-2026-12.md`](../survey-sync-2026-12.md) §2.2.

## 0. The rule

Every arc adds a rule over the page tree the battery already holds — a command
or a rule on a command, refused rather than clamped, with no stored derived
value and no panic. Two arcs touch a shared crate: the typed length parser
lands in `craftkit-numeric`, and the rest in `craftkit-plugin-pdf`.

## 1. What the delta survey found

| capability | upstream path:line | craftkit's state | verdict |
|---|---|---|---|
| Scale page contents to a new size, fit or fill | `crates/organize/src/scale.rs:626` | absent (`pdf.page.box` changes boxes only, never content) | PORT |
| List the separations and DeviceN inks a document names, and the pages drawing them | `crates/preflight/src/inks.rs:77` | absent (`pdf.preflight.colour` names device colour only) | PORT |
| Rename a spot ink across the document's colour spaces | `crates/edit/src/rename_ink.rs:112` | absent | PORT |
| Convert spot inks to process through their tint transforms | `crates/edit/src/spots_to_process/mod.rs:352` | absent (`pdf.colour.convert` handles device gray/rgb/cmyk only) | PORT |
| Set the opacity of an image or placed artwork | `crates/edit/src/image_opacity.rs:28` | absent (only annotation `/CA` opacity exists) | PORT |
| Report the page boxes a media-box change leaves outside the paper | `crates/organize/src/boxes_outside.rs:35` | absent (`pdf.page.box` clips silently) | PORT |
| Suggest an outline from headings and layout, without mutating | `crates/engine/src/suggest_outline.rs:100`, `crates/a11y/src/heading_levels.rs:23` | absent (`pdf.outline.add`/`read` only) | PORT |
| Mark running headers and footers as pagination artifacts | `crates/a11y/src/autotag_running.rs:63` | absent (`autotag.rs` tags lines/figures only) | PORT |
| Mark leftover untagged content on tagged pages as artifacts | `crates/a11y/src/untagged.rs:152` | absent (`pdf.a11y.check` is read-only) | PORT |
| PDF/A-2/-3 rendering-intent preflight | `crates/preflight/src/intents.rs:81` | absent (`pdf.preflight` handles output intent only) | PORT |
| Compress optimize output with Flate + PNG prediction | `crates/optimize/src/predict.rs:10,64` | `pdf.optimize` writes uncompressed; `craftkit-deflate` has `deflate` | PORT |
| Remove Bates numbers alone, leaving other header/footer text | edit marks/Bates module (`6cec74dde`) | `pdf.page.marks.remove` removes the whole mark | PORT |
| Parse a real-world length notation (`55 5/8"`, `4'-7 1/2"`, `1200mm`) | `crates/measure/src/length.rs:99` | absent in `craftkit-numeric` (units only, no notation parser) | PORT |

The survey's **later** rows — visual SSIM compare, measurement groups in
`/PieceInfo` (conflicts with "derived values are never stored"), overprint
preflight, OCR add-ons, signature trust lists, form-field copy, and compare
overlay rendering — are not in this plan: each needs a model or a decision the
battery does not have yet.

## 2. The arcs

An arc is three edits: a row in the port manifest (`xtask/src/ports.rs`), a
row in the README's claim table, and a README section. The manifest's `from`
is this plan for every arc below except the numeric one, which also names
this plan.

| arc | rule | from | to | module | command | test | section |
|---|---|---|---|---|---|---|---|
| **A** | a page's contents can be scaled to a new size, fit or fill, and its annotation geometry, destinations and measure factors move with it; a page that cannot be placed is refused | `docs/plans/pdfcraft-delta.md` | `craftkit-plugin-pdf` | `src/pagescale.rs` | `pdf.page.scale` | `crates/craftkit-plugin-pdf/tests/pagescale.rs` | §1450 |
| **B** | the preflight names every separation and DeviceN ink the document names, and the pages that draw from them | `docs/plans/pdfcraft-delta.md` | `craftkit-plugin-pdf` | `src/inks.rs` | `pdf.preflight.inks` | `crates/craftkit-plugin-pdf/tests/inks.rs` | §1451 |
| **C** | a spot ink can be renamed across the document's colour spaces, and the old name is gone from the document | `docs/plans/pdfcraft-delta.md` | `craftkit-plugin-pdf` | `src/inkrename.rs` | `pdf.ink.rename` | `crates/craftkit-plugin-pdf/tests/inkrename.rs` | §1452 |
| **D** | spot inks can be converted to process colour through their tint transforms, and the separation is replaced by the process values | `docs/plans/pdfcraft-delta.md` | `craftkit-plugin-pdf` | `src/spottoprocess.rs` | `pdf.ink.spots` | `crates/craftkit-plugin-pdf/tests/spottoprocess.rs` | §1453 |
| **E** | the opacity of an image or placed artwork can be set, and the value is written as an ExtGState | `docs/plans/pdfcraft-delta.md` | `craftkit-plugin-pdf` | `src/imageopacity.rs` | `pdf.image.opacity` | `crates/craftkit-plugin-pdf/tests/imageopacity.rs` | §1454 |
| **F** | a media-box change reports the page boxes it leaves outside the paper, and nothing is silently clipped without a report | `docs/plans/pdfcraft-delta.md` | `craftkit-plugin-pdf` | `src/boxes.rs` | `pdf.page.box` | `crates/craftkit-plugin-pdf/tests/boxes.rs` | §1455 |
| **G** | a proposed outline can be suggested from the headings and layout, and reading a suggestion changes nothing | `docs/plans/pdfcraft-delta.md` | `craftkit-plugin-pdf` | `src/outlinesuggest.rs` | `pdf.outline.suggest` | `crates/craftkit-plugin-pdf/tests/outlinesuggest.rs` | §1456 |
| **H** | running headers and footers and leftover untagged content can be marked as artifacts, and the answer says what was inferred | `docs/plans/pdfcraft-delta.md` | `craftkit-plugin-pdf` | `src/artifacts.rs` | `pdf.a11y.artifacts.running`, `pdf.a11y.artifacts.untagged` | `crates/craftkit-plugin-pdf/tests/artifacts.rs` | §1457 |
| **I** | the preflight checks the rendering intents PDF/A-2/-3 6.2.6 requires | `docs/plans/pdfcraft-delta.md` | `craftkit-plugin-pdf` | `src/intents.rs` | `pdf.preflight.intents` | `crates/craftkit-plugin-pdf/tests/intents.rs` | §1458 |
| **J** | optimize compresses image streams with Flate and PNG prediction, and the document still says what it said | `docs/plans/pdfcraft-delta.md` | `craftkit-plugin-pdf` | `src/optimize.rs` | `pdf.optimize` | `crates/craftkit-plugin-pdf/tests/optimize.rs` | §1459 |
| **K** | Bates numbers alone can be removed, leaving other header/footer text in place | `docs/plans/pdfcraft-delta.md` | `craftkit-plugin-pdf` | `src/marks.rs` | `pdf.page.marks.bates.remove` | `crates/craftkit-plugin-pdf/tests/bates.rs` | §1460 |
| **L** | a length typed as a drawing writes it (`55 5/8"`, `4'-7 1/2"`, `1200mm`) is parsed into a typed length, and an unknown notation is refused by name | `docs/plans/pdfcraft-delta.md` | `craftkit-numeric` | `src/parse.rs` | `craftkit-numeric::Length::parse` | `crates/craftkit-numeric/tests/length.rs` | §1461 |

**The order is the dependency order.** The page scale (A) and the ink family
(B, C, D) are independent of each other and come first because they are the
largest print-production gaps. Opacity (E) and the box report (F) are small
rules on existing commands. The outline suggestion (G), the artifact marking
(H) and the rendering-intent check (I) are read/inference rules over the page
tree. Optimize (J) is the one place the tree now has a deflater to write
through. Bates removal (K) and the length parser (L) are the two smallest and
can land in either order.

**What this plan does not settle.** The delta survey's `LATER` rows stay
outside it until a model or an owner decision exists; the survey lists them in
`../survey-sync-2026-12.md` §2.2. A later delta sync may add arcs here or in a
new plan; this one reserves only §1450–§1461.

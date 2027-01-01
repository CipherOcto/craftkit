# The cadcraft delta plan: what cadcraft added since the last sync and the cad battery does not do

This plan is about the **delta**: the capabilities that landed in cadcraft
between the last sync (2026-11-25) and the sync of 2026-12-27, and that the
`craftkit-plugin-cad` battery does not have. It **sits beside**
[`cadcraft.md`](cadcraft.md), which planned the upstream as it stood at the
first survey; that plan's fifteen arcs have all landed. This one does not
replace it and does not repeat it.

Nothing in this file says that any of it exists today: every arc below is
future work. The plan holds **six arcs**, reserves README sections
**§1462 to §1467**, and comes from the delta survey in
[`../survey-sync-2026-12.md`](../survey-sync-2026-12.md) §2.3.

## 0. The rule

Every arc adds a rule over the drawing the battery already holds — a command
or a rule on a command, refused rather than clamped, with no stored derived
value and no panic. Every arc lands in `craftkit-plugin-cad`.

## 1. What the delta survey found

| capability | upstream path:line | craftkit's state | verdict |
|---|---|---|---|
| SVG export options: true size in mm + transparent background | `crates/io/src/svg.rs:42`, `crates/engine/src/cmd/exchange.rs:49` | `svgexport.rs` has fixed 1600 width and a 2 % margin | PORT |
| Text case and numbering (TCASE/TCOUNT) | `crates/engine/src/cmd/text_contents/case.rs:13`, `count.rs:14` | text model exists, no content-edit command | PORT |
| Vertex editing (move selected vertices) | `crates/engine/src/cmd/vertexedit.rs:12` | only whole-geometry modify | PORT |
| Independent X/Y scale | `crates/engine/src/cmd/modify/scale_xy.rs:1`, `transform.rs:531` | `cad.entity.scale` takes one factor | PORT |
| Check parallel | `crates/engine/src/cmd/utility/parallel.rs:1` | only a `parallel` constraint fact | PORT |
| Analytical region MASSPROP (area, perimeter, bbox, centroid, moments, principal axes) | `crates/engine/src/cmd/inquiry/regions.rs:211` | `cad.measure.area` only | PORT |

The survey's **later** rows — exact line+arc region booleans, attribute
ATTOUT/ATTIN and ROOMTAG, MTEXT background mask, layout areas/templates,
table rows grow to fit — are not in this plan: each needs a model or a decision
the battery does not have yet.

## 2. The arcs

An arc is three edits: a row in the port manifest (`xtask/src/ports.rs`), a
row in the README's claim table, and a README section. The manifest's `from`
is this plan for every arc below.

| arc | rule | from | to | module | command | test | section |
|---|---|---|---|---|---|---|---|
| **A** | a drawing exported as SVG can be written at its true size in millimetres with a transparent background | `docs/plans/cadcraft-delta.md` | `craftkit-plugin-cad` | `src/svgexport.rs` | `cad.export.svg` | `crates/craftkit-plugin-cad/tests/svgexport.rs` | §1462 |
| **B** | the text of entities can be re-cased and numbered in a sequence | `docs/plans/cadcraft-delta.md` | `craftkit-plugin-cad` | `src/text.rs` | `cad.text.case`, `cad.text.number` | `crates/craftkit-plugin-cad/tests/text.rs` | §1463 |
| **C** | the vertices of lines and polylines can be moved, by a vector, a window or an explicit vertex list | `docs/plans/cadcraft-delta.md` | `craftkit-plugin-cad` | `src/vertex.rs` | `cad.entity.vertex.move` | `crates/craftkit-plugin-cad/tests/vertex.rs` | §1464 |
| **D** | an entity can be scaled by independent X and Y factors about a point | `docs/plans/cadcraft-delta.md` | `craftkit-plugin-cad` | `src/modify.rs` | `cad.entity.scale` | `crates/craftkit-plugin-cad/tests/modify.rs` | §1465 |
| **E** | two lines can be checked for parallelism, with the angle, offset and distance reported | `docs/plans/cadcraft-delta.md` | `craftkit-plugin-cad` | `src/parallel.rs` | `cad.measure.parallel` | `crates/craftkit-plugin-cad/tests/parallel.rs` | §1466 |
| **F** | the analytical mass properties of a region are reported: area, perimeter, bounding box, centroid, moments and principal axes | `docs/plans/cadcraft-delta.md` | `craftkit-plugin-cad` | `src/massprop.rs` | `cad.measure.massprop` | `crates/craftkit-plugin-cad/tests/massprop.rs` | §1467 |

**The order is the dependency order.** The SVG export options (A) are a small
rule on an existing command and come first. Text case and numbering (B) and
vertex editing (C) are content edits over the entity model. The independent
X/Y scale (D) is a rule on an existing command, the parallel check (E) is a
read-only inquiry, and the region mass properties (F) are derived values over
the regions the battery already holds.

**What this plan does not settle.** The survey's `LATER` rows stay outside it
until a model or an owner decision exists. A later delta sync may add arcs here
or in a new plan; this one reserves only §1462–§1467.

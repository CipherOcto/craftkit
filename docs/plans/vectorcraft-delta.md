# The vectorcraft delta plan: what vectorcraft added since the last sync and the vector battery does not do

This plan is about the **delta**: the capabilities that landed in vectorcraft
between the last sync (2026-11-25) and the sync of 2026-12-27, and that the
`craftkit-plugin-vector` battery does not have. It **sits beside**
[`vectorcraft.md`](vectorcraft.md), which planned the upstream as it stood at
the first survey; that plan's fifteen arcs have all landed. This one does not
replace it and does not repeat it.

Nothing in this file says that any of it exists today: every arc below is
future work. The plan holds **five arcs**, reserves README sections
**§1468 to §1472**, and comes from the delta survey in
[`../survey-sync-2026-12.md`](../survey-sync-2026-12.md) §2.10.

## 0. The rule

Every arc adds a rule over the vector the battery already holds — a command
or a rule on a command, refused rather than clamped, with no stored derived
value and no panic. Every arc lands in `craftkit-plugin-vector`.

## 1. What the delta survey found

| capability | upstream path:line | craftkit's state | verdict |
|---|---|---|---|
| Path length / scale to length | `crates/engine/src/cmd/object/length.rs:1` | internal length exists in `paths.rs`, no command | PORT |
| Push Together (slide objects until outlines touch) | `crates/engine/src/cmd/object/contact.rs:1` | silhouette geometry only; absent | PORT |
| Step and Repeat (fill sheet/grid arithmetic) | `crates/engine/src/cmd/stepandrepeat.rs:37` | copies + offset/grid/radial only | PORT |
| Connector (attached routed line between two objects, re-resolves on move) | `crates/engine/src/cmd/connector.rs:14,33` | additive relation model absent | PORT |
| Optical-center align | `crates/engine/src/cmd/object/optical_center.rs:11` | `vector.align.objects` has no centroid option | PORT |

The survey's **later** rows — Repeater (fill boundary/shape/clipping),
centerline trace (needs rasterisation), cutter output presets/marks (overlaps
`vector.machine.output.export`) — are not in this plan: each needs a model or
a decision the battery does not have yet.

## 2. The arcs

An arc is three edits: a row in the port manifest (`xtask/src/ports.rs`), a
row in the README's claim table, and a README section. The manifest's `from`
is this plan for every arc below.

| arc | rule | from | to | module | command | test | section |
|---|---|---|---|---|---|---|---|
| **A** | the outline length of a path is measured, and a path can be scaled to a length | `docs/plans/vectorcraft-delta.md` | `craftkit-plugin-vector` | `src/paths.rs` | `vector.path.length`, `vector.path.set.length` | `crates/craftkit-plugin-vector/tests/length.rs` | §1468 |
| **B** | two or more paths slide along an axis until their outlines touch | `docs/plans/vectorcraft-delta.md` | `craftkit-plugin-vector` | `src/contact.rs` | `vector.path.push.together` | `crates/craftkit-plugin-vector/tests/contact.rs` | §1469 |
| **C** | a path is repeated into a grid of copies, by rows and columns or to fill a sheet | `docs/plans/vectorcraft-delta.md` | `craftkit-plugin-vector` | `src/stepandrepeat.rs` | `vector.path.step.repeat` | `crates/craftkit-plugin-vector/tests/stepandrepeat.rs` | §1470 |
| **D** | a connector is routed between two points or two ports, and its route is read back | `docs/plans/vectorcraft-delta.md` | `craftkit-plugin-vector` | `src/connector.rs` | `vector.connector.create`, `vector.connector.get` | `crates/craftkit-plugin-vector/tests/connector.rs` | §1471 |
| **E** | an object can be aligned by the centre of its enclosed area | `docs/plans/vectorcraft-delta.md` | `craftkit-plugin-vector` | `src/align.rs` | `vector.align.objects` | `crates/craftkit-plugin-vector/tests/align.rs` | §1472 |

**The order is the dependency order.** The length of a path (A) is a read and a
scale over the path the battery already holds and comes first. Push Together
(B) and Step and Repeat (C) are movements and copies over the same outlines.
The connector (D) adds the first relation that re-resolves when an endpoint
moves, and the optical centre (E) is a rule on the existing align command.

**What this plan does not settle.** The survey's `LATER` rows stay outside it
until a model or an owner decision exists. A later delta sync may add arcs here
or in a new plan; this one reserves only §1468–§1472.

# The designcraft delta plan: what designcraft added since the last sync and the layout and prose batteries do not do

This plan is about the **delta**: the capabilities that landed in designcraft
between the last sync (2026-11-25) and the sync of 2026-12-27, and that the
`craftkit-plugin-layout` and `craftkit-plugin-prose` batteries do not have. It
**sits beside** [`designcraft.md`](designcraft.md), which planned the upstream
as it stood at the first survey; that plan's thirty-three arcs have all
landed. This one does not replace it and does not repeat it.

Nothing in this file says that any of it exists today: every arc below is
future work. The plan holds **eight arcs**, reserves README sections
**§1481 to §1488**, and comes from the delta survey in
[`../survey-sync-2026-12.md`](../survey-sync-2026-12.md) §2.5 and the owner's
list for the 2026-12-27 sync.

## 0. The rule

Every arc adds a rule over the document a battery already holds — a command
or a rule on a command, refused rather than clamped, with no stored derived
value and no panic. Each arc lands in `craftkit-plugin-layout` or
`craftkit-plugin-prose` as its row says, and any shared library it needs
lands in a crate the tree already has.

## 1. What the delta survey found

| capability | upstream path:line | craftkit's state | verdict |
|---|---|---|---|
| Buttons/form events and ordered actions | `crates/doc/src/item/button.rs:21`, `crates/engine/src/cmd/buttons.rs:23` | only a `button` form-field kind; no events or actions | PORT |
| Per-level transparency and effects (fill/stroke/text/graphic) | `crates/doc/src/item/transparency.rs:11`, `crates/engine/src/cmd/object.rs:745` | object-level opacity and effects only | PORT |
| Find/Change code language and replacement templates (`$0–$9`, case ops, classes, clipboard codes) | `crates/compose/src/grep/codes.rs:12`, `replace.rs:22` | `prose.find` only `*`/`?`; `prose.replace` literal | PORT |
| Table/cell style model and regions | `crates/doc/src/styles/table_attrs.rs:1`, `crates/engine/src/cmd/table/registry.rs:78` | name-based table and cell style only | PORT |
| Table layout geometry query and options | `crates/engine/src/cmd/table/layout.rs:1`, `options.rs:9` | a plain value grid; no layout read | PORT |
| Text-wrap custom outline and saved image paths | `crates/engine/src/cmd/wrap_path.rs:16`, `crates/images/src/paths.rs:1` | a boolean frame wrap only | PORT |
| Style groups and Save/Load Styles | `crates/engine/src/cmd/style/groups.rs:1` | flat paragraph and character styles | PORT |
| Page range parser (`SecA:2-SecA:4`, `+7`, `1-3`, `all`) | `crates/doc/src/page_range.rs:1` | ranges are first and last only | PORT |

The survey's **later** rows — image colour settings and ICC, page raster
export, preflight hyphenation and ink-limit rules, book table-of-contents
freshness, hidden-character marks and the WMF reader — stay outside this plan
until a model or an owner decision exists.

## 2. The arcs

An arc is three edits: a row in the port manifest (`xtask/src/ports.rs`), a
row in the README's claim table, and a README section. The manifest's `from`
is this plan for every arc below.

| arc | rule | from | to | module | command | test | section |
|---|---|---|---|---|---|---|---|
| **A** | a button form field holds events, each with an ordered list of actions | `docs/plans/designcraft-delta.md` | `craftkit-plugin-layout` | `src/buttons.rs` | `layout.button.action.add`, `layout.button.action.set`, `layout.button.action.remove`, `layout.button.action.move`, `layout.button.read`, `layout.button.action.kinds` | `crates/craftkit-plugin-layout/tests/buttons.rs` | §1481 |
| **B** | an item's fill, stroke, text and graphic levels each take their own opacity, blend mode and effects | `docs/plans/designcraft-delta.md` | `craftkit-plugin-layout` | `src/transparency.rs` | `layout.item.transparency.set`, `layout.item.transparency.read` | `crates/craftkit-plugin-layout/tests/transparency.rs` | §1482 |
| **C** | find and change read the code language and replacement templates | `docs/plans/designcraft-delta.md` | `craftkit-plugin-prose` | `src/findcodes.rs` | `prose.find.codes`, `prose.find.grep`, `prose.replace.grep` | `crates/craftkit-plugin-prose/tests/findcodes.rs` | §1483 |
| **D** | a table and a cell take a style that is a definition with regions | `docs/plans/designcraft-delta.md` | `craftkit-plugin-prose` | `src/tablestyles.rs` | `prose.table.style.define`, `prose.table.style.read`, `prose.table.region.set` | `crates/craftkit-plugin-prose/tests/tablestyles.rs` | §1484 |
| **E** | a table's layout is read as geometry and its options are set | `docs/plans/designcraft-delta.md` | `craftkit-plugin-prose` | `src/tablelayout.rs` | `prose.table.layout`, `prose.table.options.set`, `prose.table.caption.set` | `crates/craftkit-plugin-prose/tests/tablelayout.rs` | §1485 |
| **F** | a frame's text wrap is a custom outline and its paths are saved | `docs/plans/designcraft-delta.md` | `craftkit-plugin-layout` | `src/wrapoutline.rs` | `layout.frame.wrap.outline.set`, `layout.frame.wrap.outline.read` | `crates/craftkit-plugin-layout/tests/wrapoutline.rs` | §1486 |
| **G** | styles are kept in groups and saved and loaded together | `docs/plans/designcraft-delta.md` | `craftkit-plugin-prose` | `src/stylegroups.rs` | `prose.style.group.add`, `prose.style.groups`, `prose.styles.save`, `prose.styles.load` | `crates/craftkit-plugin-prose/tests/stylegroups.rs` | §1487 |
| **H** | a page range is parsed into the pages it names | `docs/plans/designcraft-delta.md` | `craftkit-plugin-layout` | `src/pageranges.rs` | `layout.pages.range` | `crates/craftkit-plugin-layout/tests/pageranges.rs` | §1488 |

**The order is the dependency order.** The button's events and actions (A)
are a small model over the form field the battery already holds. The
per-level transparency (B) extends the item's opacity to its four levels. The
Find/Change code language (C) reads the prose battery's search over the codes
the replacement templates use. The table's styles (D) and its layout (E) are
over the prose table the battery already holds. The wrap outline (F) is over
the frame's wrap boolean. The style groups (G) gather the styles the prose
battery holds. The page range parser (H) is a pure reading over the pages a
layout document holds.

**What this plan does not settle.** The survey's `LATER` rows stay outside it
until a model or an owner decision exists. A later delta sync may add arcs here
or in a new plan; this one reserves only §1481–§1488.

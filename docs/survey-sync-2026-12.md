# The delta survey: what the craft family did since the last sync

**The last sync was 2026-11-25.** On 2026-12-27 the twelve `*craft` repositories
under `/mnt/data/mmacedoeu/work/tools/` were fetched and fast-forwarded to
`origin/main`. This is the survey of what landed in them between those two
points, read against the plans in `docs/plans/` and the batteries in
`crates/`, and the honest answer to one question: **what can be ported to
craftkit now?**

**What this is.** A reading, not a plan and not an arc. It reserves no README
section and changes no code. The verdicts are `PORT` (missing in craftkit and
concrete), `LATER` (real but depends on a model or dependency craftkit does not
have), and `SKIP` (already there, out of scope, or contradicts a rule).

**Bounded method.** One read-only survey per upstream repository, against the
baseline commit of the last sync and `origin/main` at the sync. Each survey
compared the upstream delta's new crates, command registries, format readers and
model modules with craftkit's own plan and battery, and ignored CI, packaging,
localisation, release scripts, UI polish and bug-fix-only churn unless a fix
revealed a rule or format craftkit lacks. Every row cites a `path:line` at the
upstream HEAD or a craftkit file.

---

## 1. The baselines and the size of the delta

| upstream | last-sync baseline (2026-11-25) | HEAD at sync (2026-12-27) | commits since baseline |
|---|---|---|---:|
| `artcraft` | `ac0e369520` | `1f3977c6a8` | 19 |
| `cadcraft` | `29baf193f` | `dc8da1009` | 4 221 |
| `craft-libs` | `1f5cb94942` | `e8986a5329` | 22 304 |
| `designcraft` | `127315b40` | `2b6fe3352` | 4 754 |
| `effectcraft` | `5eccc055c` | `4d57c38aa` | 2 928 |
| `filmcraft` | `730312746` | `5c21a0b68` | 4 105 |
| `gridcraft` | `3a37c2e8` | `d9eafe11` | 2 141 |
| `pdfcraft` | `6e910675c` | `4829558ba` | 3 367 |
| `solidcraft` | `d4db194519` | `1551075095` | 55 234 |
| `soundcraft` | `97e38ba3c` | `b827a89d1` | 6 550 |
| `vectorcraft` | `016ead2572` | `417dc918c1` | 31 893 |
| `wordcraft` | `77a530b1` | `05afffff3` | 4 512 |

`craftkit` itself was already at `origin/main` (`36d21d4b`, §1449). The
`vectorcraft-v2-poc` directory is the withdrawn proof of concept on branch
`exp/craftkit-v2-poc` and was not synced; `craft-knowledge` is a plain notes
directory and is not a git repository. `soundcraft` and `vectorcraft` each had a
staged local `AGENTS.md` knowledge-base note; it was stashed, pulled and
restored, and `effectcraft`, `filmcraft`, `pdfcraft`, `solidcraft`,
`soundcraft` and `vectorcraft` keep their untracked `docs/knowledge-base/` (and
`filmcraft`'s `.opencode/`).

---

## 2. The strongest port candidates, grouped

### 2.1 Shared libraries (`craft-libs` — 61 new crates)

The largest source of new portable surface. The new crates that fit craftkit's
small-library rule:

| capability | upstream evidence | maps to |
|---|---|---|
| **Barcode generation** (Code 128 and QR, pure geometry) | `crates/barcode/src/code128.rs:75`, `qr.rs:92` | new small L0/L1 crate, consumed by `craftkit-plugin-vector` |
| **Embroidery stitch readers** (DST/EXP/JEF/PES, bounded) | `crates/embroidery/src/lib.rs:33,94` | new library beside `craftkit-plugin-vector`'s machine output |
| **Mesh operations** (normals, MikkTSpace tangents, weld, UV unwrap, BVH, primitives, extrude) | `crates/mesh-ops/src/lib.rs:61`, `mesh.rs:721`, `unwrap.rs:26`, `bvh.rs:35` | `craftkit-mesh` (or a new crate), staged |
| **Richer raster tracing** (colour quantise, gradients, mosaic, seam fills, presets) | `crates/trace/src/lib.rs:73`, `params.rs` | extend `craftkit-plugin-vector`'s `imagetrace.rs` |
| **Easing** (curves, keyed tracks, motion paths, springs) | `crates/ease/src/lib.rs:31` | fills the documented gap in `craftkit-lottie/src/lib.rs:44` |
| **Crop/straighten/homography geometry** | `crates/crop-geom/src/lib.rs:13` | `craftkit-plugin-image` |
| **Premultiplied partial-Fill blending** | `crates/fill-blend/src/lib.rs:14,110` | `craftkit-raster` `BlendMode` family |

Expanded existing upstream crates were mostly `LATER`: `metafile` CGM/PICT,
`cdr` writing, `exr` layer stack/write, `image-codecs` VP8L, `cms` proofing.
Out of scope: VM/disk/network stacks (`qcow2`, `vdi`, `rfb`, …), PBR/3-D
rasteriser, cross-app clipboard payload (`craft-objects`).

### 2.2 `pdfcraft` (3 367 commits) — strongest document-format delta

| capability | upstream evidence | craftkit gap |
|---|---|---|
| **Scale page contents** (fit/fill) | `crates/organize/src/scale.rs:626` | no `pdf.page.scale`; `boxes.rs` changes boxes only |
| **Prepress inks**: list separations/DeviceN, rename a spot ink, spots to process | `crates/preflight/src/inks.rs:77`, `crates/edit/src/rename_ink.rs:112`, `crates/edit/src/spots_to_process/mod.rs:352` | `preflight.rs` names device colour only; `colourconvert.rs` is device gray/rgb/cmyk only |
| **Image/artwork opacity** | `crates/edit/src/image_opacity.rs:28` | only annotation `/CA` exists |
| **Outline suggestion from headings** (review output) | `crates/engine/src/suggest_outline.rs:100`, `crates/a11y/src/heading_levels.rs:23` | `pdf.outline.add/read` only, no suggestion |
| **A11y artifacts**: running headers/footers and untagged content | `crates/a11y/src/autotag_running.rs:63`, `crates/a11y/src/untagged.rs:152` | `autotag.rs` tags lines/figures only; `a11y.rs` is read-only |
| **Box side-effects report** after a media-box change | `crates/organize/src/boxes_outside.rs:35` | `boxes.rs` clips silently |
| **Remove Bates numbers alone** | `crates/edit/src/marks` / Bates module | `marks.rs` removes the whole header/footer mark |
| **PDF/A rendering-intent preflight** | `crates/preflight/src/intents.rs:81` | absent |
| **Optimize with Flate + PNG prediction** | `crates/optimize/src/predict.rs:10,64` | `optimize.rs` writes uncompressed; `craftkit-deflate` now has `deflate` |
| **Typed length notation parser** (`55 5/8"`, `4'-7 1/2"`, `1200mm`) | `crates/measure/src/length.rs:99` | `craftkit-numeric` has units but no notation parser |

`LATER`: SSIM visual compare, measurement groups in `/PieceInfo` (conflicts with
"derived values are never stored"), overprint preflight, OCR add-ons, signature
trust/revocation, form-field copy, full compare overlay.

### 2.3 `cadcraft` (4 221 commits; 463 → 494 commands, 33 new ids)

| capability | upstream evidence | craftkit gap |
|---|---|---|
| **SVG export options**: true size in mm + transparent background | `crates/io/src/svg.rs:42`, `crates/engine/src/cmd/exchange.rs:49` | `svgexport.rs` has fixed 1600 width and a 2 % margin |
| **Text case and numbering** (TCASE/TCOUNT) | `crates/engine/src/cmd/text_contents/case.rs:13`, `count.rs:14` | text model exists, no content-edit command |
| **Vertex editing** (move selected vertices) | `crates/engine/src/cmd/vertexedit.rs:12` | only whole-geometry modify |
| **Independent X/Y scale** | `crates/engine/src/cmd/modify/scale_xy.rs:1`, `transform.rs:531` | `cad.entity.scale` takes one factor |
| **Check parallel** | `crates/engine/src/cmd/utility/parallel.rs:1` | only a `parallel` constraint fact |
| **Analytical region MASSPROP** (area, perimeter, bbox, centroid, moments, principal axes) | `crates/engine/src/cmd/inquiry/regions.rs:211` | `cad.measure.area` only |

`LATER`: exact line+arc region booleans, attribute ATTOUT/ATTIN and ROOMTAG
(inserts have no attributes), MTEXT background mask, layout areas/templates,
table rows grow to fit.

### 2.4 `soundcraft` (6 550 commits; ~95 new command ids)

| capability | upstream evidence | craftkit gap |
|---|---|---|
| **MIDI editing family**: copy/cut/paste/duplicate notes and tick ranges, delete/insert tick range, fix overlaps, batch note set | `crates/engine/src/cmd/midi_clipboard.rs:32`, `midi_range.rs:15,24`, `midi_overlaps.rs:12`, `midi_set.rs:12` | `midi.rs` has single-note add/edit/remove and a few transforms |
| **Room tone** (set/fill/clear/read) | `crates/engine/src/cmd/room_tone.rs:12-54` | absent |
| **Convolution reverb + impulse library** | `crates/engine/src/cmd/impulse.rs:16`, `impulse_library.rs:15` | closed insert catalogue; no convolution in `craftkit-audio` |
| **Routing moves**: track-to-track route, move/copy a send with its lanes | `crates/engine/src/cmd/mix/route_to_track.rs:15`, `mix/send_transfer.rs:15` | add/remove only; no move |
| **LTC (SMPTE 12M) codec + file reader** | `crates/ltc/src/lib.rs:41`, `cmd/file.rs:188` | no LTC crate |
| **Headphone mix**, **batch track rename** (one undo step) | `crates/engine/src/cmd/mix/headphone_mix.rs:10`, `track_rename.rs:9` | absent / single rename only |
| **MIDI step grid** (drum patterns), **folder block move/trim**, **tracks using a path** | `cmd/steps.rs:16,24`, `folder_block.rs:25,34`, `track_paths.rs:13` | linear step input / membership only |

`LATER`: plugin catalogue/presets/parameter listing (needs a live hosted-plugin
model), float32 audio file preservation, bounce sample-rate delivery.

### 2.5 `designcraft` (4 754 commits)

| capability | upstream evidence | craftkit gap |
|---|---|---|
| **Buttons/form events and ordered actions** | `crates/doc/src/item/button.rs:21`, `crates/engine/src/cmd/buttons.rs:23` | only a `button` form-field kind; no actions/preview/PDF actions |
| **Per-level transparency and effects** (fill/stroke/text/graphic) | `crates/doc/src/item/transparency.rs:11`, `cmd/object.rs:745` | object-level opacity/effects only |
| **Find/Change code language + replacement templates** (`$0–$9`, case ops, classes, clipboard codes) | `crates/compose/src/grep/codes.rs:12`, `replace.rs:22` | `prose.find` only `*`/`?`; `prose.replace` literal |
| **Table/cell style model + regions** | `crates/doc/src/styles/table_attrs.rs:1`, `cmd/table/registry.rs:78` | name-based table/cell style only |
| **Table layout geometry query** (`table.layout`) and options/captions/tracks | `crates/engine/src/cmd/table/layout.rs:1`, `options.rs:9` | plain value grid; no layout read |
| **Text-wrap custom outline** and saved image paths | `crates/engine/src/cmd/wrap_path.rs:16`, `crates/images/src/paths.rs:1` | boolean frame wrap only |
| **Style groups, Save/Load Styles** | `crates/engine/src/cmd/style/groups.rs:1` | flat paragraph/character styles |
| **Page range parser** (`SecA:2-SecA:4`, `+7`, `1-3`, `all`) | `crates/doc/src/page_range.rs:1` | ranges are first/last only |

`LATER`: image colour settings/ICC, page raster export, preflight hyphenation /
ink-limit rules, book TOC freshness, hidden-character marks, WMF reader.

### 2.6 `filmcraft` (4 105 commits)

| capability | upstream evidence | craftkit gap |
|---|---|---|
| **Project-wide marker search and go-to** | `crates/project/src/find/markers.rs:12,40`, `crates/engine/src/marker_find.rs:22` | markers are sequence-scoped, no cross-project query |
| **Camera raw Source Settings** (DNG/CinemaDNG: WB, exposure, highlights, demosaic, output colour, reduced decode) | `crates/engine/src/raw_settings.rs:27`, `crates/media/src/raw.rs:26` | `craftkit-raw` reads containers only, no develop options |
| **Lined-script item** (lines, slates, takes, marks, colours, import text) | `crates/project/src/script.rs:14`, `crates/engine/src/script_commands.rs:1087` | no script item kind |
| **Project import** (`.fcproj` merge) | `crates/engine/src/project_import.rs:12` | film importers are ALE/EDL/FCP7/FCPXML/OTIO only |
| **Transcript export** (`.txt`, `.docx`, **HWPX**) | `crates/engine/src/transcript_export/mod.rs:1,149`, `hwpx.rs:1` | no transcripts; `craftkit-word` has no HWPX |
| **Caption style presets** | `crates/engine/src/captions/stylePreset` | one track style only |
| **Content-addressed project folder + revisions/recovery** | `crates/format/src/project_folder/mod.rs:35`, `revisions.rs`, `recovery.rs` | flat autosave only |

`LATER`: AVIF stills, MKV export, Dolby Vision refusal, Warp Stabilizer, mosaic
transition params, `.prproj` import, speech/TTS model downloads.

### 2.7 `gridcraft` (2 141 commits)

| capability | upstream evidence | craftkit gap |
|---|---|---|
| **Data-model (OLAP) PivotTable reader** (and writer in XLSX) | `crates/xlsx/src/pivot_model.rs:1742`, `:355` | `craftkit-xlsx` refuses a pivot whose cache is not a worksheet range, so grid import drops OLAP pivots |
| **Pareto chart kind** (sorted bars + cumulative % line) | `crates/model/src/features.rs:579`, `crates/xlsx/src/chartex.rs:26` | `charts.rs` has 17 kinds, no `pareto`; `craftkit-xlsx` maps `paretoLine` to `histogram` and drops the line |
| **Quick Analysis**: add totals/percent/running totals and sparklines over a selection | `crates/engine/src/cmd/quick_analysis.rs:26,27` | statistical reports only; one sparkline at a time |
| **Regional number/date formats** (15 CLDR regions, entry/display, region DATEVALUE/TIMEVALUE) | `crates/core/src/region.rs:62`, `functions/src/date.rs` | fixed en-US grammar |
| **Protection passwords** (XLSX salted SHA-512, ODF SHA-256) | `crates/model/src/password.rs:23-35` | deliberately "there is no password" — needs a decision first |

`LATER`: the new `crates/dax` (DAX evaluator + model file + PivotTable
renderer) is the largest new surface but is not wired into upstream engine
commands; custom properties/chart sheets/table styles preservation; snap-to-zero
arithmetic.

### 2.8 `effectcraft` (2 928 commits; 701 → 709 command ids, zero new effects)

| capability | upstream evidence | craftkit gap |
|---|---|---|
| **Mask bounds + shape fit** (`keep`/`rect`/`ellipse`, `bounds [l,t,r,b]`) | `crates/engine/src/cmd/layer_menu.rs:1408,1399,683` | `fx.mask.*` has no bounds query or fit/resize; payload is vertices only |
| **Render preflight** (resolved outputs + problems, no side effects) | `crates/engine/src/cmd/render_queue.rs:1540,986` | `film.render` has no readiness query |

`LATER`: 16-bit PNG/TIFF stills, text-animator preset expansion (depends on
upstream JS expressions). Everything else in the delta is a fix or UI-only.

### 2.9 `solidcraft` (55 234 commits, 38 → 62 crates)

The delta is almost entirely B-rep/parametric-model work — 29 new crates such
as `kernel-solidcore`, `cadmpeg`, `feature-fabrication/frames/weld/forms/
shaft-spline/cam/cell-grid/contact`, `exchange`, `script`. Against craftkit's
CSG-primitive solid battery (`box`/`cylinder`/`faceted`) these are `LATER`.

Small ports:

| capability | upstream evidence | craftkit gap |
|---|---|---|
| **KiCad solder-mask coats + Gerber/Excellon board file-set import** | `crates/engine/src/cmd/board_import.rs:17,61`, `board_layers.rs:1` | `cad.board.import` reads KiCad only, no solder mask |
| **Image EXIF orientation reader** | `crates/image-orientation/src/lib.rs:38-75` | `craftkit-jpeg` leaves EXIF to the caller |

`SKIP`: the embedded TypeScript/Rhai script runtime (QuickJS) — craftkit's
command registry and plugin door already cover automation.

### 2.10 `vectorcraft` (31 893 commits; no new crates)

| capability | upstream evidence | craftkit gap |
|---|---|---|
| **Push Together** (slide objects until outlines touch) | `crates/engine/src/cmd/object/contact.rs:1` | silhouette geometry only; absent |
| **Path length / scale to length** | `crates/engine/src/cmd/object/length.rs:1` | internal length exists in `paths.rs`, no command |
| **Step and Repeat** (fill sheet/grid arithmetic) | `crates/engine/src/cmd/stepandrepeat.rs:37` | copies + offset/grid/radial only |
| **Connector** (attached routed line between two objects, re-resolves on move) | `crates/engine/src/cmd/connector.rs:14,33` | additive relation model absent |
| **Optical-center align** | `crates/engine/src/cmd/object/optical_center.rs:11` | `vector.align.objects` has no centroid option |

`LATER`: Repeater (fill boundary/shape/clipping), centerline trace (needs
rasterisation), cutter output presets/marks (overlaps existing
`vector.machine.output.export`). `SKIP`: AI enlarge, type-on-path, artboard
flood fill, linked symbol sets.

### 2.11 `wordcraft` (4 512 commits)

| capability | upstream evidence | craftkit gap |
|---|---|---|
| **Flat OPC XML** (`*.xml`, `pkg:package` parts) read + write | `crates/docx/src/flat.rs:1` | `craftkit-word` holds docx/markdown/text only |
| **Word 2003 WordprocessingML import** | `crates/docx/src/wordml2003.rs:1` | read-only rewrite to ECMA-376 namespaces |
| **Revision recording for non-text insertions** (hyperlink, equation, field, footnote) | `crates/engine/src/cmd/insert/links.rs` (`ade60ef14`, `d88f87f30`) | `prose.revision.record` records text edits only |

`LATER`: the new `crates/validate` OOXML structural validator (whole new crate
with calibration corpus), document defaults/Normal template, HTML export.
`SKIP`: OLE/embedded objects (no model), content-control bug fixes.

### 2.12 `artcraft` (19 commits)

**Nothing portable.** The only product commit is an Omni model-catalog expansion
(new model ids, provider adapters, per-model cost tables, listing metadata) in
the outbound-network layer craftkit deliberately does not carry; the rest are
macOS/Flatpak packaging, CI and FreeBSD audio fixes.

---

## 3. Suggested order for arcs

If these become arcs, the smallest self-contained ones come first:

1. **Pdfcraft's prepress and page operations**: `pdf.page.scale`,
   `pdf.preflight.inks`, `pdf.colour.ink.rename`,
   `pdf.colour.spots.convert`, `pdf.image.opacity`, `pdf.page.box` outside
   report, `pdf.optimize` Flate+predict, `pdf.outline.suggest`, the two a11y
   artifact commands, and the `craftkit-numeric` typed length parser.
2. **Cadcraft's small five**: SVG true-size/transparent export, text
   case/number, vertex edit, independent X/Y scale, check-parallel, plus
   analytical region mass properties.
3. **Vectorcraft's outline geometry**: Push Together, path length/setLength,
   Step and Repeat; then Connector.
4. **Soundcraft's MIDI editing family**; then room tone, route/send transfer,
   LTC codec.
5. **Designcraft's table/cell styles, Find/Change templates, per-level
   transparency, buttons/actions**; then the table layout query and text-wrap
   outline.
6. **Filmcraft's marker find, render preflight, caption presets, raw source
   settings, lined script**; project folder/revisions is the largest.
7. **Gridcraft's model-pivot reader, Pareto chart, Quick Analysis**; then
   regional formats (password protection needs an owner decision).
8. **Effectcraft's mask bounds/shape fit** and render preflight.
9. **Wordcraft's Flat OPC XML**, Word 2003 import, non-text revision recording.
10. **Craft-libs' new small crates**: barcode, embroidery, easing, crop
    geometry, Fill blending, mesh operations, trace enrichment.
11. **Solidcraft's two small pieces**: board layers/solder mask and EXIF
    orientation.

---

## 4. What this survey does not settle

- **It is a reading, not a promise.** Nothing here is built, no section is
  reserved, and a `PORT` verdict still needs an arc, a plan row where a plan
  exists, and tests.
- **The upstreams are large and noisy.** The deltas are counts of commits, not
  counts of capability: most commits are fixes, tests, UI polish and release
  churn. A capability that landed under a `fix:` subject would not have been
  seen.
- **The surveys looked at the registered surface.** New parameter values on an
  existing command, new effects in a catalogue, or a new default can hide
  behind an unchanged command list; effectcraft and vectorcraft were checked
  both by command ids and by added modules, the others mostly by added files
  and feature commits.
- **The craft-libs delta needs per-crate reads before porting.** The 61 new
  crates were triaged from crate names, headers and public API starts; each
  candidate needs its own read of bounds and rules before an arc.
- **Nothing was built or gated while surveying.** The upstream checks were
  git-only, read-only; the craftkit tree was unchanged by the survey.

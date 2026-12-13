# The effectcraft plan: what the upstream has and the fx battery does not

This plan is about the upstream — a motion-graphics engine whose commands are
the reference for this tree's **fx battery**. It names the gaps between what
that upstream offers and what `craftkit-plugin-fx` holds today, and it turns
the four gaps the survey called **PORT** into **six arcs**, and — in a **second
wave** — every capability the upstream holds back as **later** or **skipped**,
into **thirteen more arcs**. The plan holds **19 arcs**, and they reserve
**README sections §1211 to §1326**, one section each, in the order they are
written here.

## 0. The rule

A capability the upstream has and the fx battery does not is ported by
**adding a command to the registry**, and every part of it — the in and out
points, what is done to them, the mask's feather, the mask's expansion, the
mask's opacity, the keyframe's tangents, the expression's errors — is
reachable through the registry and through nothing else.

## 1. What the survey found

| capability | upstream path:line | craftkit's state | verdict |
|---|---|---|---|
| Layer timing: in and out points, time stretch, time reverse, freeze frame | `crates/engine/src/cmd/layer_time.rs:247`, `:265`, `:270`, `:272` | absent — `fx.time.*` is the composition's time only, and a layer carries no in or out point | PORT |
| Mask feather, mask expansion and mask opacity | `crates/project/src/build.rs:86`, `crates/script/src/matchnames.rs:55` | partial — the mask node keeps `feather`, `opacity` and `expansion` but no command sets them | PORT |
| Writing a keyframe's spatial tangents down | `crates/engine/src/cmd/anim_tools.rs:393`, `crates/engine/src/cmd/key_labels.rs` | partial — every spatial path has auto tangents and nothing writes them | PORT |
| The errors an expression has, as a report a user can read | `crates/engine/src/cmd/expr_tools.rs:400` | absent — `fx.prop.expression` sets an expression but nothing reports a bad one | PORT |
| A catalogue of hundreds of effects, each with its parameters, kinds and defaults | `crates/effects/src/catalog.rs` | partial — the battery's catalogue is six effects on purpose | LATER |
| Layer styles: drop shadow, glow, bevel and emboss, satin, stroke, overlays, with a global light | `crates/engine/src/cmd/styles.rs:237`, `:248` | absent — the battery has effects on a layer and a set of layer switches, but no style group | LATER |
| 3D layers, cameras and lights | `crates/engine/src/cmd/three_d.rs:721`, `:712`, `crates/engine/src/cmd/camera_cmds.rs:44` | absent — the battery has no 3D kind | LATER |
| Shape layers: paths, trim paths, repeaters, round corners, offset, gradient strokes | `crates/engine/src/cmd/paths.rs` | absent — the battery holds no shape layer | LATER |
| Text layers and text animators with range selectors | `crates/engine/src/cmd/text_anim.rs:455`, `:473` | absent — the battery has no text layer | LATER |
| A track matte: one layer used as the matte of another | `crates/engine/src/cmd/layer.rs` | absent — the battery has parenting and layer switches, but no matte relation | LATER |
| Expressions with a real script language (`wiggle`, `valueAtTime`, `thisComp`, `posterizeTime`) | `crates/expr/src/`, `crates/engine/src/cmd/anim_tools.rs:393` | partial — the battery's expression is a small arithmetic language of its own and refuses the upstream's names | LATER |
| Lottie import and export | `crates/engine/src/cmd/lottie.rs:58`, `crates/lottie/src/` | absent | LATER |
| Roto brush and segmentation, and object matte | `crates/engine/src/cmd/roto_cmds.rs:43`, `:314` | absent | LATER |
| Motion tracking and stabilisation | `crates/engine/src/cmd/track.rs:23` | absent | LATER |
| Footage, image sequences and audio in a composition | `crates/engine/src/cmd/file.rs`, `crates/media/src/` | absent — the battery holds layers as property trees with no media kind | SKIP |
| Render queue, render settings, output modules and the export encoders | `crates/engine/src/cmd/render_queue.rs:1061`, `:1072`, `:1081` | absent | SKIP |

The survey read the upstream's index documents and command registries and
compared them against the fx battery, and it read the battery's own code. Its
finding is that four capabilities are genuinely missing and worth porting, and
that the rest are either out of scope for this battery or are larger than a
single arc.

The four missing ones are the **layer's timing**, the **mask's own
parameters**, the **keyframe's spatial tangents** and the **expression's
errors**. Two of them are close to the tree already: the mask node keeps
`feather`, `opacity` and `expansion`, and every spatial path already has auto
tangents — but no command writes either, so what exists is a field nobody can
set. The other two are wholly absent.

The **LATER** rows — the wider effect catalogue, layer styles, 3D layers,
shape layers, text layers and animators, track mattes, a real script language,
Lottie import and export, roto and motion tracking — are the **second wave**
of this plan's arcs (§2): the survey's verdict there was a judgement about
size, not about scope. The **SKIP** rows — media, and the render queue — are
arcs too, and they land in the **film** battery, because that is the battery
that owns them.

## 2. The arcs

Each arc is three edits and no more: a row in the port manifest, a row in the
README's claim table, and a section in the README. The README sections this
plan reserves are **§1211, §1212, §1213, §1214, §1215 and §1216** — six
sections, one per arc, in the order below, with no gap and no repeat — and the
second wave's **§1314 to §1326**, thirteen more, one per arc, in the order
they are written below. The port manifest's rows take this document as their
`from`, because this plan is the document the arcs come from.

| arc | rule | from | to | module | command | test | section |
|---|---|---|---|---|---|---|---|
| **A** | a layer carries an in point and an out point | `docs/plans/effectcraft.md` | `craftkit-plugin-fx` | `src/layer_time.rs` | `fx.layer.inout`, `fx.layer.inout.get` | `crates/craftkit-plugin-fx/tests/layer_time.rs` | §1211 |
**Arc A has landed (§1211).** The plan's **module** and **test** were right,
and the plan's **command** was right too — `fx.layer.inout` — with a
**reader** beside it, `fx.layer.inout.get`, and the plan's row is amended
forward to name the two.

The upstream's points are **times** — ticks of its own clock — and here a
point is a **frame**, because a composition here is a number of frames long.
And the upstream's out point may be **after the end** of the composition;
here a point outside the composition is **refused**, because a layer is shown
inside the composition it is in.

| **B** | a layer's in and out points are stretched, reversed or frozen | `docs/plans/effectcraft.md` | `craftkit-plugin-fx` | `src/time_ops.rs` | `fx.layer.time.stretch`, `fx.layer.time.reverse`, `fx.layer.time.freeze`, `fx.layer.time.get` | `crates/craftkit-plugin-fx/tests/layer_time.rs` | §1212 |
| **C** | a mask's feather and its expansion are written down | `docs/plans/effectcraft.md` | `craftkit-plugin-fx` | `src/masks.rs` | `fx.mask.feather`, `fx.mask.expansion` | `crates/craftkit-plugin-fx/tests/masks.rs` | §1213 |
**Arc C has landed (§1213).** The plan's **module**, **commands** and **test**
were all right. The two measures are **optional**: a measure that is not named
keeps the field the mask had, and a mask that never had a measure has none,
so the field is absent and it is not read as a zero.

The upstream's feather is a **pair** — an inner and an outer feather, linked
by default — and here the feather is **one** number: the tree has one
softness and not two. The upstream's feather is **clamped** at zero and the
tree **refuses** a negative one.

| **D** | a mask's opacity is written down | `docs/plans/effectcraft.md` | `craftkit-plugin-fx` | `src/masks.rs` | `fx.mask.opacity` | `crates/craftkit-plugin-fx/tests/masks.rs` | §1214 |
**Arc D has landed (§1214).** The plan's **module**, **command** and **test**
were all right. The opacity is a **percentage**, and one outside the range is
**refused** — the tree refuses a value it cannot take and does not hold it
at the edge.

The opacity of a mask is the mask's **own**, and it is not the opacity of the
layer the mask is on: the two are separate facts.

| **E** | a keyframe's spatial tangents are written down | `docs/plans/effectcraft.md` | `craftkit-plugin-fx` | `src/spatial.rs` | `fx.keyframe.tangent` | `crates/craftkit-plugin-fx/tests/spatial.rs` | §1215 |
**Arc E has landed (§1215).** The plan's **module**, **command** and **test**
were all right. The plan's command is joined by two: a **reader**,
`fx.keyframe.tangent.get`, and `fx.keyframe.tangent.auto`, which takes the
written tangents away and gives the **auto** ones back.

A written tangent is a **point of two or three numbers**, and it is
**relative to the keyframe's own value** — the same kind of thing as the
auto tangent, which is a sixth of the way from the keyframe before to the
keyframe after. A written tangent wins on its own side only.

| **F** | an expression's errors are a report a user can read | `docs/plans/effectcraft.md` | `craftkit-plugin-fx` | `src/expressions.rs` | `fx.prop.expression.report` | `crates/craftkit-plugin-fx/tests/expressions.rs` | §1216 |
**Arc F has landed (§1216).** The plan's **module**, **command** and **test**
were all right.

The report works out the expression at every frame of a range and
**collects** the failures instead of refusing at the first bad frame — and
the tree's own `fx.prop.expression` still **refuses** an expression that
does not parse, so a broken expression arrives through the payload, the way
a file would carry it.


The survey's four **PORT** rows become six arcs because two of them are two
things. The layer-timing row is a row and a set of operations on that row:
**A** adds the in and out points themselves, and **B** adds what is done to
them — stretch, reverse, freeze. The mask row is the same shape: **C** adds
the feather and the expansion, and **D** adds the opacity. Splitting them
keeps each arc to one rule and one claim row, which is what the claim table
can be checked against. The other two rows — the tangents and the expression's
errors — are one rule each and stay one arc.

**The second wave: the whole upstream.**

| arc | rule | from | to | module | command | test | section |
|---|---|---|---|---|---|---|---|
| **G** | an effect is a catalogue entry with its parameters, kinds and defaults | `docs/plans/effectcraft.md` | `craftkit-plugin-fx` | `src/catalog.rs` | `fx.effect.catalog` | `crates/craftkit-plugin-fx/tests/catalog.rs` | §1314 |
**Arc G has landed (§1314).** The plan's **module**, **command** and **test**
were all right — and the plan's command is the tree's own `fx.effect.list`
**under the plan's name**: the tree has one door to the catalogue, so the
old reader was renamed rather than a second one added.

The catalogue moved out of `src/effects.rs` into the module the plan named,
and it is now the **gate** as well as the list: a parameter written into an
effect is checked against the row it belongs to, so a parameter the
catalogue does not have is refused, and so is a value that is not of the
parameter's kind. The table was **widened** from six effects to a dozen,
as the plan's cost note said, and the bounds now reach below zero as well
as above.
| **H** | a layer carries a style group — drop shadow, glow, bevel and emboss, satin, stroke, overlays — and the composition carries the global light | `docs/plans/effectcraft.md` | `craftkit-plugin-fx` | `src/styles.rs` | `fx.layer.style`, `fx.style.light` | `crates/craftkit-plugin-fx/tests/styles.rs` | §1315 |
**Arc H has landed (§1315).** The plan's **module**, **test** and **first
command** were right, and the arc shipped **four** commands: the plan names
the first of them, and the other three are the reader and the two doors
the rule needs — `fx.layer.style.remove` takes a style away, and
`fx.layer.style.get` reads them.

The **light** is **derived** and not copied: the upstream writes the
composition's global light into every layer's blending options, and here
the light a layer uses is the layer's own light if it has one and the
composition's if it has not. An altitude outside 0..90 is **refused**, and
the upstream **clamps** it. The styles carry **no colours and no
gradients**: a style's parameters are numbers, yes-or-nos and popups, and
the tree draws nothing.
| **I** | a layer may be three-dimensional, and the composition may carry cameras and lights | `docs/plans/effectcraft.md` | `craftkit-plugin-fx` | `src/three_d.rs` | `fx.layer.three_d`, `fx.camera.create`, `fx.light.create` | `crates/craftkit-plugin-fx/tests/three_d.rs` | §1316 |
**Arc I has landed (§1316).** The plan's **module** and **test** were right,
and the plan's **command** was amended forward: an id in this tree is
dotted and lower case with **no underscores**, so `fx.layer.three_d` is
`fx.layer.depth` — and the command is named for the fact it writes, which
is the layer's **depth**. The other two commands were as the plan named
them.

A camera and a light are **nodes of their own kinds** under the
composition, and not layers: the stack of a composition is the stack of
its layers. Each is **named**, and a name that is not there is refused.
The upstream's cameras and lights are layers, and their settings are
bundles — a type, a preset, a depth of field, a colour; here a camera
carries a zoom, a position and a point of interest, and a light carries
its kind, an intensity, a position and a point of interest.
| **J** | the paths of a shape are read and written in the vector battery | `docs/plans/effectcraft.md` | `craftkit-plugin-vector` | `src/paths.rs` | `vector.path.trim`, `vector.path.repeat`, `vector.path.round`, `vector.path.offset`, `vector.stroke.gradient` | `crates/craftkit-plugin-vector/tests/paths.rs` | §1317 |
| **J** | a shape layer is a layer whose content is a path | `docs/plans/effectcraft.md` | `craftkit-plugin-fx` | `src/shapes.rs` | `fx.layer.shape` | `crates/craftkit-plugin-fx/tests/shapes.rs` | §1317 |
**Arc J has landed, the shape layer half (§1317).** The plan's **module**,
**command** and **test** were all right. The content of a shape layer is
**one path** — the upstream's shapes are contents of a layer, each its own
group, and here the shape is the layer's own path and nothing else.

**Arc J's other half — the paths of a shape in the vector battery — has
landed too (§1317).** The plan's **module** and **test** were right, and the
plan's **commands** were amended forward: the tree's own `vector.path.trim`
is the **boolean** trim (the path behind loses the part the path in front was
covering) and the upstream's "Trim Paths" is another thing, so the modifiers
are `vector.modifier.trim`, `vector.modifier.repeat` and
`vector.modifier.round`. The plan's `vector.path.offset` — pushing a path out
— is **already in the tree**. The plan's `vector.stroke.gradient` is **not
here**: the kit's line carries one colour, and a line painted with a gradient
would be a change to the kit's own painting.

The modifiers are **held on the path**, and the path that is drawn is derived
from them: the path the node holds is the path that was drawn, and it is not
rewritten.
| **K** | a range selector is a range of a text run | `docs/plans/effectcraft.md` | `craftkit-plugin-text` | `src/selector.rs` | `text.range.selector` | `crates/craftkit-plugin-text/tests/selector.rs` | §1318 |
| **K** | a text layer is a layer whose content is text, and it carries text animators | `docs/plans/effectcraft.md` | `craftkit-plugin-fx` | `src/text.rs` | `fx.layer.text`, `fx.layer.text.animator` | `crates/craftkit-plugin-fx/tests/text.rs` | §1318 |
**Arc K has landed (§1318), on both halves.** The plan's **module**,
**command** and **test** were right on both, and the commands are the
plan's own names.

The plan's test row said that the animators **read** the selector, and
that is **amended forward**: an animator **carries** its selector — the
range of characters it applies to — and the range is a range of the
layer's **own** text. The reason is the tree's own rule: a plugin may
not depend on another plugin, so the fx battery cannot ask the text
battery for the range of a paragraph. The range of a paragraph and the
range of a layer's text are ranges of two different things.

The upstream's range selector lives **inside** an animator and is
addressed by its **position** in the animator's own list of selectors;
here a range selector is a **named node** of the text battery, and an
animator carries one range. The upstream **clamps** a range that is not
there; the tree **refuses** it.
| **L** | one layer may be the matte of another | `docs/plans/effectcraft.md` | `craftkit-plugin-fx` | `src/matte.rs` | `fx.layer.matte` | `crates/craftkit-plugin-fx/tests/matte.rs` | §1319 |
**Arc L has landed (§1319).** The plan's **module**, **command** and
**test** were right.

The command is joined by two: a **reader**, `fx.layer.matte.get`, which
names the matte **both ways** — the layer that uses it and the layer
that is it — and `fx.layer.matte.delete`, which takes the matte away.

The upstream keeps the matte in the layer's own settings and **falls
back on `Alpha`** when the mode is not one it knows; the tree
**refuses** a mode it does not know, and names the modes there are. The
upstream has no circle to refuse, because a matte is used as its
content and never as a composited layer; here the matte is a chain and
a circle in it is **refused**, before anything is changed.
| **M** | an expression is written in a script language, not in the battery's arithmetic | `docs/plans/effectcraft.md` | `craftkit-plugin-fx` | `src/script.rs` | `fx.prop.expression.script` | `crates/craftkit-plugin-fx/tests/script.rs` | §1320 |
**Arc M has landed (§1320).** The plan's **module**, **command** and
**test** were right.

The command is joined by one: a **reader**, `fx.prop.expression.get`,
which says which language a property's expression is written in.

The upstream's expression language is **JavaScript itself**, run on an
embedded engine, and there is no grammar to port: the tree has no
engine and takes no new dependency, so the script is a language of the
tree's own — with variables, statements, an `if` and a bounded `while`
— and the tree's arithmetic stays beside it, as the plan says. The
value of a script is the value of the **last statement that had one**,
which is the upstream's own rule.
| **N** | the reader and the writer of the format are a shared library, and the battery's commands use it | `docs/plans/effectcraft.md` | `craftkit-lottie` | `src/lib.rs` | `craftkit-lottie::Animation::read`, `craftkit-lottie::Animation::write` | `crates/craftkit-lottie/tests/lottie.rs` | §1321 |
| **N** | a composition may be read from and written to the format | `docs/plans/effectcraft.md` | `craftkit-plugin-fx` | `src/lottie.rs` | `fx.lottie.import`, `fx.lottie.export` | `crates/craftkit-plugin-fx/tests/lottie.rs` | §1321 |
**Arc N has landed (§1321).** The plan's **crate**, **module** and
**test** were right; the plan's **commands** were not, and are amended
forward: a library crate adds **no command** to the registry, so the
row names the **symbols** of the crate — `Animation::read` and
`Animation::write` — and the port manifest says so.

The upstream's format library is **not its own**: it is a crate of
another tree, a private dependency, and the upstream's own crate is the
mapping onto its application. Here the format is a library of the
tree's own and the mapping is the battery's — the same split, and the
same two halves.

The **ease** is where the two halves meet: the format writes two
handles and the tree writes a speed and an influence, and the handles
are worked out in **frames** — the tree's unit — and not in seconds.

And the format's **shapes** and **text** are not the tree's shapes and
not the tree's text, so they are neither read nor written, and what was
left out is **said**.
| **O** | a region may be brushed, segmented, and used as an object matte | `docs/plans/effectcraft.md` | `craftkit-plugin-fx` | `src/roto.rs` | `fx.roto.brush`, `fx.roto.segment`, `fx.matte.object`, `fx.matte.object.delete` | `crates/craftkit-plugin-fx/tests/roto.rs` | §1322 |
**Arc O has landed (§1322).** The plan's **crate**, **module**,
**commands** and **test** were right; a fourth command is added, a
**reader**'s opposite — `fx.matte.object.delete` — because the tree
takes a matte away by a command of its own.

The upstream's region is a **picture of pixels**, cut out of the frame
by a graph cut. The tree has no picture to cut, so the region is
**derived** from the strokes: the smallest **convex** shape that holds
every disc the strokes sweep. And because a convex region cannot be
cut, the tree knows the **foreground** stroke and **refuses** the other
three kinds by name — where the upstream keeps them and lets them cut.

The upstream **clamps** the radius and the object number; the tree
**refuses** them.

And the upstream's object matte asks for a **point** and makes its own
strokes; here the strokes are painted, and the matte names the region of
them.
| **P** | a composition may be tracked and stabilised | `docs/plans/effectcraft.md` | `craftkit-plugin-fx` | `src/track.rs` | `fx.track.add`, `fx.track.analysis`, `fx.track.stabilise`, `fx.track.get` | `crates/craftkit-plugin-fx/tests/track.rs` | §1323 |
**Arc P has landed (§1323).** The plan's **crate**, **module** and
**test** were right; the plan's **commands** are amended forward, and
two are added: a track is **put on a layer** before it is measured, and
the tracks of a layer are **read** afterwards.

The upstream follows a point in the **picture** and finds it again with
a matcher. The tree has no picture to match in, so a point is a
**centre** and a **confidence**, and they are **given** — the
measurement is a fact and the **motion** is derived from it.

The upstream's tracker has a **kind**, and the kind says how many points
it has. The tree knows the two kinds it can fit — a **translation** and
a **similarity** — and the others are **refused by name**.

And the upstream's **confidence** has four actions and the default is
adapt: here the same four and the same default, and the tree says what
each of them does to a frame it does not trust.
| **Q** | a composition may hold footage, image sequences and audio | `docs/plans/effectcraft.md` | `craftkit-plugin-film` | `src/media.rs` | `film.media.footage`, `film.media.sequence`, `film.media.audio`, `film.media.get` | `crates/craftkit-plugin-film/tests/media.rs` | §1324 |
**Arc Q has landed (§1324).** The plan's **crate**, **module** and
**test** were right; a **reader** is added, `film.media.get`, because
the tree reads what it writes.

The upstream reads the size, the duration and the rate out of the
**file**. The tree decodes no video and no audio, so the facts of a
media file are **given** — and the tree does not pretend to have looked
inside it.

The upstream **clamps** the bounds; the tree **refuses** them.

And the sequence's rules are the upstream's own: the frame count is the
**span of the numbering** and not the number of the files, and the
frames that are not there are **gaps** — and here they are said.
| **R** | a render may be queued, and its settings, output modules and encoders are named by the tree's own rasteriser | `docs/plans/effectcraft.md` | `craftkit-plugin-film` | `src/render.rs` | `film.render.queue`, `film.render.settings`, `film.render.output`, `film.render.get`, `film.render.remove`, `film.render.formats` | `crates/craftkit-plugin-film/tests/render.rs` | §1325 |
**Arc R has landed (§1325).** The plan's **crate**, **module** and
**test** were right; the plan's **commands** are amended forward, and
three are added: a **reader** (`film.render.get`), a **remover**
(`film.render.remove`) and the **formats** the tree writes
(`film.render.formats`).

The upstream's queue is a **thing of the project** — a list beside the
compositions, with its own templates and its own preferences. Here the
queue is **the tree**: a render is a node of the kind `film.render`,
under the composition it renders, and the order of the queue is the
order of the nodes.

And the upstream's **composition carries a width and a height**; the
tree's does not, so the size of a render is **given** when it is
queued, and the frames, the size of the pictures and the files are
**derived**.

The upstream **clamps** the resolution, the crop, the resize, the
quality, the bitrate and the sample rate; the tree **refuses** the
bounds it has, and has no field for the ones it has not — the bitrate,
the codec, the ProRes profile and the OpenEXR compression are fields of
a **movie**, and the tree writes no movie. The tree's one format is
**`png`**, the one its own rasteriser writes, and the other thirteen
are **refused by name**.

| **S** | a plug-in's own state is kept in the composition | `docs/plans/effectcraft.md` | `craftkit-plugin-fx` | `src/plugin_state.rs` | `fx.plugin.state`, `fx.plugin.state.get`, `fx.plugin.state.clear` | `crates/craftkit-plugin-fx/tests/plugin_state.rs` | §1326 |

**Arc S has landed (§1326).** The plan's **crate**, **module** and
**test** were right; the plan's **commands** are amended forward, and
two are added: a **reader** (`fx.plugin.state.get`) and a **remover**
(`fx.plugin.state.clear`).

The upstream has **no store of plug-in state** at all: what a plug-in
keeps is the **properties of its own effect instance** on a layer. Here
the state is a group of the plug-in's own facts, keyed by the plug-in,
and it is kept in the composition.

And the upstream **keeps** the state of a plug-in that is not loaded,
and skips it at render; the tree **refuses** it at the door. And the
upstream's plug-in is named by a reverse-domain id, and the tree's is
named by **the layer it contributes** — the only name the tree has for
a plug-in.

The second wave is the whole upstream: every row the survey held back — the
**later** rows and the **skipped** rows alike — is an arc above, and nothing in
the upstream's compositing surface is left behind. The survey's **later**
verdicts were judgements about **size**, not about **scope**: they said the work
was bigger than a single arc, and a bigger arc is still an arc, so each of them
is split or taken whole here.

A row that belongs to another battery is not dropped for belonging to it: it is
an arc **in** that battery. **J**'s paths land in the vector battery and the
shape layer itself in the fx battery; **K**'s text lands in the text battery and
the text layer and its animators in the fx battery; **N**'s format becomes a
shared library crate and the battery's commands that use it stay in the fx
battery; **Q** and **R** land in the film battery, media and render being
theirs. The encoders of **R** are **the tree's own rasteriser's dependency**,
named by the arc — the film battery asks the rasteriser to encode, and does
not bring an encoder of its own.

**§5 named no row outside this list**, so the thirteenth arc is the one this
list gave: the **plug-in state kept in the composition**.

## 3. The order, and what each arc ships

| arc | ships | cost |
|---|---|---|
| **A** | the layer's in point and out point, and the commands that set and read them | small — two fields on the layer, and the composition's own time is already there to bound them |
| **B** | stretch, reverse and freeze on those points | medium — three operations over the layer's time, and each one changes what the layer evaluates to |
| **C** | the mask's feather and its expansion | small — the mask node already keeps both fields, and only the commands were missing |
| **D** | the mask's opacity | small — the third field the mask node already keeps, and the same shape as C |
| **E** | a keyframe's spatial tangents, written down | medium — the auto tangents have to become a default that a command may override |
| **F** | the report of an expression's errors | medium — the errors have to be collected and read, not only refused |
| **G** | the catalogue of effects, each with its parameters, kinds and defaults | medium — the six the battery has are widened into a table the battery reads from |
| **H** | a layer's style group and the composition's global light | medium — a style group is a new thing on a layer, and every style needs the light |
| **I** | three-dimensional layers, cameras and lights | large — a new layer kind, and a camera and a light are new things in a composition |
| **J** | the shape's paths in the vector battery, and the shape layer in the fx battery | medium — the paths are new to the vector battery, the shape layer is a new kind |
| **K** | the range selector in the text battery, and the text layer and its animators in the fx battery | medium — a selector is a text-battery thing, and the animator carries it |
| **L** | one layer as the matte of another | medium — a third relation between layers, and a rendering decision with it |
| **M** | an expression written in a script language | large — a second language, and the battery's own arithmetic stays beside it |
| **N** | the format as a shared library crate, and the battery's commands that use it | large — a new crate, its layer row, and its architecture row |
| **O** | the brush, the segmentation, and the object matte | medium — a painted region is a new thing to carry |
| **P** | tracking and stabilisation | large — an analysis that runs before any command runs |
| **Q** | footage, image sequences and audio, in the film battery | large — a media kind, and the film battery's own |
| **R** | the render queue, the settings, the output and the encoders, in the film battery | large — the rasteriser's dependency is named, and the queue outlives a command |
| **S** | the plug-in's own state in the composition | medium — the state is the plug-in's shape, and the document carries it |

**A comes first because B has nothing to stand on**: stretch, reverse and
freeze are operations on an in point and an out point, and those arrive in
**A**. **C** and **D** follow together, because they are the same rule written
twice — the mask's own fields — and the fields are already there. **E** and
**F** are last: they change what the evaluator computes rather than what a
layer carries, and they are the two arcs whose rules the rest of the battery
depends on.

## 4. The tests

The house rule: the crate's own rule has a test.

| arc | the test that must exist |
|---|---|
| **A** | a layer's in point and out point round-trip through the commands; an out point before the in point is refused; a point outside the composition's time is refused |
| **B** | a stretch of less than or equal to zero is refused; a reversed layer reads back reversed; a frozen layer holds its frame; a layer with no in and out points is refused by the operations that need them |
| **C** | a mask's feather and expansion round-trip; a negative feather is refused; a mask with no feather keeps the field it had |
| **D** | a mask's opacity round-trips; an opacity outside the range is refused; a mask's opacity is independent of the layer's own opacity |
| **E** | a keyframe's written tangents are read back, and are used in place of the auto tangents; a tangent that does not describe a curve is refused |
| **F** | a bad expression yields a report naming the error and where it is; a good expression yields an empty report; the report is a value and never a panic |
| **G** | every entry of the catalogue carries its parameters, its kinds and its defaults, and a parameter the reader does not know is refused |
| **H** | a style group round-trips on its layer; the global light is the composition's and one light answers for every layer that has no light of its own |
| **I** | a three-dimensional layer keeps its own transform and its own depth; a camera and a light are named and read back, and an unknown one is refused |
| **J** | the paths round-trip through the vector battery; a trim, a repeat, a round corner, an offset and a gradient stroke each change what the path is; the shape layer holds the path it was given |
| **K** | a range selector names a range of a text run and refuses a range that is not there; the text layer holds its text, and its animator carries its selector |
| **L** | a matte relation round-trips; the layer that is the matte and the layer that uses it are named both ways; a matte that would make a cycle is refused |
| **M** | a script expression is evaluated and yields the value the script language gives; an unknown name in the script is an error and not a panic |
| **N** | the shared library reads the format and writes it, and the two agree; the battery's import command puts what the reader read into a composition, and the export command writes what the composition holds |
| **O** | a brushed region is stored and read back; a segmentation is a region the analysis named; an object matte uses the region as the matte of a layer |
| **P** | a tracking run yields a track the composition keeps; a stabilisation applies the track; a track that cannot be found is refused |
| **Q** | footage, an image sequence and an audio clip are held by the composition; a file that is not there is refused, and a sequence with a gap is refused |
| **R** | a render is queued and the queue reads back in order; the settings and the output modules round-trip; the encoders named are the rasteriser's own dependency and no other |
| **S** | a plug-in's state round-trips through the composition; state belonging to a plug-in that is not linked in is refused |

## 5. What it does not do

**Nothing in the upstream's compositing surface is refused.** Every row the
survey held back is an arc above, and the rows that belonged to another battery
are arcs **in** that battery: the shape's **paths** in the vector battery, the
**text** in the text battery, the **media** and the **render** in the film
battery. A second battery's work is not a second copy of it — the vector
battery's paths are read once, and the fx battery's shape layer holds them.

## 6. The open questions

The survey says what it could not read, and these are its own words, condensed.

The survey read the upstream's index documents and command registries, but not
every upstream crate; a capability living in a crate it never opened may
already be ported elsewhere in craftkit. The survey did not read craftkit's
other batteries — shapes, vector, text, film, pdf — so the skip verdicts that
name them are reasoned from their names, not from their code. Whether craftkit's
core, and not only the battery, already offers anything about page breaks, tab
stops, line numbering, track-changes switching, mask feather or layer timing
is **unsure**: the survey grepped the battery crate only. The upstream's
file-format and layout parity documents were not read, so a capability listed
only there is in neither table.

**What would settle them:** reading the upstream crates the survey did not
open, and reading the other batteries and the core, would turn each of these
into a fact — and would say whether an arc above duplicates something the tree
already has. Until then, the arcs above are planned on the survey's findings
as it states them, and an arc that turns out to exist already is dropped
rather than ported twice.

**The second wave leaves one thing open, and it is the same one.** The survey
never read the vector, text and film batteries, so where the shape's paths,
the text, the media and the render land is planned from the batteries' names
and not from their code; whether one of them already offers what an arc above
would add is **unsure**. The second wave also assumes the tree's rasteriser
already names its own encoder dependency, which no survey read.

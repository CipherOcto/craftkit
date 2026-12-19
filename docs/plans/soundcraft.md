# The soundcraft plan: what the upstream has and the sound battery does not

This plan is a survey of one upstream tree against the sound battery, written
before any of it is built. It names thirty-eight arcs of future work, in order,
and says plainly what the upstream has that the battery does not. The arcs
reserve **§1273 through §1400** of the README, one section each, in order.

## 0. The rule

Every arc serves one rule: **a capability the upstream has is a command in
the battery that owns it, and a capability the upstream does not have is
not.**

## 1. What the survey found

The survey read the upstream's command registry and compared it with
`craftkit-plugin-sound` as it stands. The battery has 144 commands. The
upstream's commands that the battery already has are parity, not gaps, and
they are noted below rather than given an arc. Twenty-four rows are gaps:
either the command is absent, or it exists only as a field inside another
command's payload.

| capability | upstream path:line | craftkit's state | verdict |
|---|---|---|---|
| Invert the phase of a track | `crates/engine/src/cmd/mix.rs:66` | partial: `sound.track.set` carries `phase`, but no command of its own | PORT |
| Trim a track's input | `crates/engine/src/cmd/mix.rs:77` | partial: `sound.track.set` carries `trim_db` | PORT |
| Bypass a plugin | `crates/engine/src/cmd/mix.rs:100` | partial: `sound.insert.set` carries `bypass` | PORT |
| Surround-pan a send | `crates/engine/src/cmd/surround.rs:19` | absent | PORT |
| Copy automation to a send | `crates/engine/src/cmd/mix.rs:176` | absent | PORT |
| Track comments | `crates/engine/src/cmd/track.rs:65` | absent | PORT |
| Track colour | `crates/engine/src/cmd/track.rs:66` | absent | PORT |
| Track folders | `crates/engine/src/cmd/track.rs:43` | partial: the battery groups tracks but has no folder | PORT |
| Track playlists: select and promote | `crates/engine/src/cmd/track.rs:123` | partial: the battery has playlists, but no per-track select or promote | PORT |
| Extract the MIDI of a track | `crates/engine/src/cmd/track_more.rs:52` | partial: `sound.track.midi.import` imports; there is no extract | PORT |
| Clear the material of a range | `crates/engine/src/cmd/edit.rs:22` | absent | PORT |
| Insert silence | `crates/engine/src/cmd/edit.rs:95` | absent (there is `sound.time.insert`, which inserts time on the timeline) | PORT |
| Shift a range later or earlier | `crates/engine/src/cmd/edit.rs:94` | absent | PORT |
| Nudge a range | `crates/engine/src/cmd/edit.rs:140` | absent | PORT |
| Paste special | `crates/engine/src/cmd/edit_more.rs:103` | absent | PORT |
| Copy a selection to another playlist | `crates/engine/src/cmd/edit_more.rs:179` | absent | PORT |
| Set a clip's colour | `crates/engine/src/cmd/clip.rs:117` | absent | PORT |
| Capture a range as a clip | `crates/engine/src/cmd/clip.rs:177` | absent | PORT |
| Regroup clips | `crates/engine/src/cmd/clip_more.rs:13` | absent | PORT |
| Split a note into two | `crates/engine/src/cmd/event_more.rs:81` | absent | PORT |
| Extract the chords of a clip | `crates/engine/src/cmd/event_more.rs:120` | absent | PORT |
| Import audio | `crates/engine/src/cmd/file.rs:62` | partial: `sound.source.add` makes a source of a file; there is no import that reads and registers one | PORT |
| Export the session as text | `crates/engine/src/cmd/file.rs:121` | absent | PORT |
| Session audio health check | `crates/engine/src/cmd/health.rs:11` | absent | PORT |
| Inspect the session, a track or a clip | `crates/engine/src/cmd/query.rs:9` | partial: the battery's kinds are readable, but there is no one inspect command | PORT |
| Place an audio file on a track | `crates/engine/src/cmd/clip.rs:141` | partial: the parts exist, but there is no one command that places a source at a place | PORT |

The twenty-four rows above are the gaps. The twelve arcs of §2 cover twenty of
them; the four rows the survey held back are arcs 13 to 16 of the second wave
in §2: copying automation to a send, the folder of tracks, promoting a playlist
onto a track, and writing a track's MIDI out to a file.

The rest of the upstream's surface is parity: the battery already has a
command for it, and a command the tree has is not an arc. Those rows carry the
same PORT mark in the survey, because the survey's verdict column marks every
capability the upstream has, and it is the state column that says whether the
command is already there.

The survey's five sentences are the shape of the whole comparison. The upstream
has a transport and this battery has none. The upstream has a runtime layer —
automation modes, metering, a playing mixer — and this battery has the
document half and none of the runtime half. The upstream has clip- and
track-level colour, comments, height, hidden state, pin and folders, and this
battery has none of them. The upstream has a family of commands that move a
value between two owners, and this battery has the owners but not the moves.
The upstream has an interchange and an export surface this battery does not
reach.

The runtime half and the export surface are arcs of the second wave in §2. The
rest of the comparison — the facts, the moves, the edits — is what the
twelve arcs are.

## 2. The arcs

Each arc is three edits: a row in the port manifest, a row in the README's claim
table, and a section in the README. The sections reserved for this plan are
**§1273 through §1400**, one per arc, in the order below.

| arc | rule | from | to | module | command | test | section |
|---|---|---|---|---|---|---|---|
| **1** | a track's own facts are facts on the track: the phase, the input trim, the comment and the colour | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/track.rs` | `sound.track.phase`, `sound.track.trim`, `sound.track.comment`, `sound.track.color` | `crates/craftkit-plugin-sound/tests/track.rs` | §1273 |
| **2** | bypassing is a flag on the insert, and not a removal of it | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/mixer.rs` | `sound.insert.bypass` | `crates/craftkit-plugin-sound/tests/insert.rs` | §1274 |
| **3** | a send carries a surround pan the same way a track does | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/surround.rs` | `sound.send.surround` | `crates/craftkit-plugin-sound/tests/surround.rs` | §1275 |
| **4** | a range has its own operations: clearing it, shifting it, nudging it | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/ranges.rs` | `sound.range.clear`, `sound.range.shift`, `sound.range.nudge` | `crates/craftkit-plugin-sound/tests/ranges.rs` | §1276 |
| **5** | silence is a range with no material in it | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/time.rs` | `sound.time.insert.silence` | `crates/craftkit-plugin-sound/tests/silence.rs` | §1277 |
| **6** | the material in the clipboard may be moved to another place in special ways | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/clipboard.rs` | `sound.clipboard.paste.merge`, `sound.playlist.copy.to` | `crates/craftkit-plugin-sound/tests/clipboard.rs` | §1278 |
| **7** | a clip's own facts are facts on the clip: the colour, the capture, the group | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/clip.rs` | `sound.clip.color`, `sound.clip.capture`, `sound.clip.regroup` | `crates/craftkit-plugin-sound/tests/clip.rs` | §1279 |
| **8** | the notes of a clip are rules over the notes | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/midi.rs` | `sound.clip.midi.note.split`, `sound.clip.midi.chords` | `crates/craftkit-plugin-sound/tests/midinotes.rs` | §1280 |
| **9** | the session is read from outside: a file is imported, the session is written out, the media is checked, the document is inspected | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/session.rs` | `sound.source.import`, `sound.session.text`, `sound.health.read`, `sound.session.inspect` | `crates/craftkit-plugin-sound/tests/session.rs` | §1281 |
| **10** | placing is a source, a track and a place, and the three parts are already commands | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/clip.rs` | `sound.clip.place` | `crates/craftkit-plugin-sound/tests/place.rs` | §1282 |
| **11** | what the ruler and the counter show is a fact of the session, and the session says it | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/view.rs` | `sound.ruler.set`, `sound.counter.set` | `crates/craftkit-plugin-sound/tests/view.rs` | §1283 |
| **12** | the saved views and the window's own state are facts of the session: the column views, the clip display options, the scrolling mode, the solo mode and the keyboard focus | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/session.rs` | `sound.view.save`, `sound.view.list`, `sound.session.options.set` | `crates/craftkit-plugin-sound/tests/views.rs` | §1284 |

These arcs are twelve because the survey's twenty-four gaps fall into ten
groups by owner, and the owner's decision about the view and the options adds
two more. The track's own facts are one arc, because the phase, the trim, the
comment and the colour are all facts about one track and each of them is a
field the battery's track command already carries in one form. The insert's
bypass is one arc on its own, because it is a flag on an insert and the
insert is a different owner. The send's surround pan is one arc, because a
send is a third owner and the battery's surround commands are about tracks.

The range's operations are one arc — clear, shift, nudge — because all three
are edits over the same range and they share one notion of what a range is.
Silence is an arc of its own, because it is an insertion and not an edit of
what is already there, and because the battery already has an insertion of
time that it must not be confused with. The material moved to another place is
one arc, because a special paste and a copy into another playlist are the same
move with different rules over the same clipboard.

The clip's own facts are one arc: the colour, the capture and the regroup are
all about a clip, and a group is already a name over a set of clips in the
battery. The notes of a clip are one arc, because a split and a chord
extraction are both rules over the notes of one MIDI clip.

The session read from outside is one arc of four commands, because all four
read or register the session rather than edit it: importing a file, writing the
session out as text, checking that the media is still there, and inspecting
what the document holds. The placement of a source is an arc of its own,
because placing composes three existing commands into one and is therefore
the only arc here that is a composition rather than a new fact.

The four rows the survey held back are not held back now: they are arcs 13 to 16
of the second wave below. Copying automation to a send
(`crates/engine/src/cmd/mix.rs:176`), the folder of tracks
(`crates/engine/src/cmd/track.rs:43`), promoting a playlist onto a track
(`crates/engine/src/cmd/track.rs:123`), and writing a track's MIDI out
(`crates/engine/src/cmd/track_more.rs:52`). Each of them needs a model the
battery does not yet have — a lane that can be copied onto a send, a folder
beside a group, a per-track playlist selection, and a file written out of a
document that holds notes — and each arc builds that model first and writes the
command second.

**Arcs 11 and 12 came from the owner's word and not from the survey.** The
survey read the ruler, the counter, the column views, the clip display
options and the scrolling, solo and focus modes as a front end's business and
held them back. The owner has said the saved view and option state belongs in
the session, so they are arcs now: the ruler and the counter are one arc,
because both are ways of showing a number of the timeline, and the saved views
with the window's own state are one arc, because a saved view and the mode the
window is in are both the session saying how it is to be looked at.

**The second wave: the whole upstream.**

| arc | rule | from | to | module | command | test | section |
|---|---|---|---|---|---|---|---|
| **13** | a lane of automation may be copied from one owner to another, and the copy is a lane of its own on the second owner | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/automation.rs` | `sound.send.automation.copy` | `crates/craftkit-plugin-sound/tests/automation.rs` | §1375 |
| **14** | a folder is a group of tracks that the session names, and the name is the fact | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/folder.rs` | `sound.track.folder` | `crates/craftkit-plugin-sound/tests/folders.rs` | §1376 |
| **15** | a track may name one of the session's playlists as its own, and promoting it makes that playlist the track's | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/playlist.rs` | `sound.track.playlist.select`, `sound.track.playlist.promote` | `crates/craftkit-plugin-sound/tests/playlist.rs` | §1377 |
| **16** | a track's notes may be written out to a file, and the file is a MIDI file | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/midi.rs` | `sound.track.midi.extract` | `crates/craftkit-plugin-sound/tests/midextract.rs` | §1378 |
| **17** | the modes of the automation lanes are facts of the session, and the session says which mode a lane is in | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/automationmodes.rs` | `sound.automation.mode.set` | `crates/craftkit-plugin-sound/tests/automationmodes.rs` | §1379 |
| **18** | the state of a plug-in is kept in the session, and the session says what it is | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/plugin.rs` | `sound.plugin.state.set` | `crates/craftkit-plugin-sound/tests/pluginstate.rs` | §1380 |
| **19** | an instrument on a track is a fact of the track, and the track says which instrument it carries | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/instrument.rs` | `sound.track.instrument.set` | `crates/craftkit-plugin-sound/tests/instrument.rs` | §1381 |
| **20** | a sampler is a source that plays a sample, and the sample it plays is named by the source | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/sampler.rs` | `sound.sampler.load` | `crates/craftkit-plugin-sound/tests/sampler.rs` | §1382 |
| **21** | pre-roll is a length of time the session plays before the playhead, and the session says what it is | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/preroll.rs` | `sound.preroll.set` | `crates/craftkit-plugin-sound/tests/preroll.rs` | §1383 |
| **22** | the volume automation of a clip may be turned into the clip's gain, and the lanes it replaces are gone | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/clipgain.rs` | `sound.automation.to_clip_gain` | `crates/craftkit-plugin-sound/tests/clipgain.rs` | §1384 |
| **23** | a track's timebase is a fact of the track, and the track says what beats it counts in | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/timebase.rs` | `sound.track.timebase.set` | `crates/craftkit-plugin-sound/tests/timebase.rs` | §1385 |
| **24** | a track preset is a named set of the track's facts, and applying one writes those facts | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/preset.rs` | `sound.track.preset.apply` | `crates/craftkit-plugin-sound/tests/preset.rs` | §1386 |
| **25** | the gain of a clip may be rendered into the clip's audio, and the render is the audio that is played | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/gain.rs` | `sound.clip.gain.render` | `crates/craftkit-plugin-sound/tests/gain.rs` | §1387 |
| **26** | a warp may be removed from a clip, and the clip holds no warped material afterwards | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/warp.rs` | `sound.clip.warp.remove` | `crates/craftkit-plugin-sound/tests/warp.rs` | §1388 |
| **27** | a pitch shift may be removed from a clip, and the clip holds no shifted material afterwards | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/pitch.rs` | `sound.clip.pitch.remove` | `crates/craftkit-plugin-sound/tests/pitch.rs` | §1389 |
| **28** | an edit mode is a fact of the session, and the session says which mode the edits are made in | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/editmode.rs` | `sound.edit.mode.set` | `crates/craftkit-plugin-sound/tests/editmode.rs` | §1390 |
| **29** | a tempo curve is a fact of the session, and the session says where the tempo changes | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/tempo.rs` | `sound.tempo.curve.set` | `crates/craftkit-plugin-sound/tests/tempo.rs` | §1391 |
| **30** | step input writes notes on a grid, and the grid is the session's | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/step.rs` | `sound.step.input` | `crates/craftkit-plugin-sound/tests/step.rs` | §1392 |
| **31** | a performance may be restored, and restoring it puts the session back as it was when it was taken | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/performance.rs` | `sound.performance.restore` | `crates/craftkit-plugin-sound/tests/performance.rs` | §1393 |
| **32** | audio may be read as MIDI, and the notes it gives are the notes the session holds | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/audiomidi.rs` | `sound.audio.to.midi` | `crates/craftkit-plugin-sound/tests/audiomidi.rs` | §1394 |
| **33** | an interchange file is read and analysed, and the analysis says what the file holds | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/interchange.rs` | `sound.interchange.analyze` | `crates/craftkit-plugin-sound/tests/interchange.rs` | §1395 |
| **34** | the setup of the session and the devices it uses are facts of the session, and the session says what they are | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/setup.rs` | `sound.setup.set`, `sound.device.list` | `crates/craftkit-plugin-sound/tests/setup.rs` | §1396 |
| **35** | the metering of the session is read through a command, and the command answers with the levels it read | `docs/plans/soundcraft.md` | `craftkit-plugin-sound` | `src/meter.rs` | `sound.meter.read` | `crates/craftkit-plugin-sound/tests/meter.rs` | §1397 |
| **36** | the transport plays and stops the session, and the transport is a fact about where the playhead is | `docs/plans/soundcraft.md` | `craftkit-plugin-film` | `src/transport.rs` | `film.transport.play`, `film.transport.stop` | `crates/craftkit-plugin-film/tests/transport.rs` | §1398 |
| **37** | a shortcut names a command, and a shortcut that names a command the tree does not have is refused by that name | `docs/plans/soundcraft.md` | `craftkit-sdk` | `src/shortcut.rs` | `sdk.shortcut.bind` | `crates/craftkit-sdk/tests/shortcut.rs` | §1399 |
| **38** | the zoom of the view is the camera's, and the camera fits the whole and fits a selection | `docs/plans/soundcraft.md` | `craftkit-sdk` | `src/camera.rs` | `sdk.camera.fit`, `sdk.camera.fit_selection` | `crates/craftkit-sdk/tests/camera.rs` | §1400 |

The second wave is the rest of the upstream. Every capability the upstream has
that the sound battery does not, is an arc above, and the plan is **thirty-eight
arcs** in all: twelve in the first wave and twenty-six in the second.

The survey's "later" verdicts were judgements about **size**, not about scope.
A row was marked later because the model it needs was larger than a field — a
lane that can be copied onto a send, a device, a running mixer — and not
because the capability was outside the plan. The owner has said the family is
fully ported, so every one of those rows is an arc, and the size of a model is
a cost in §3 and not a reason to refuse.

A row that belongs to another battery is an arc **in** that battery, and it
keeps that battery's crate. The transport (arc 36) is the film battery's,
because the playhead is the film battery's and the transport is a fact about
where the playhead is. The keyboard shortcuts (arc 37) and the zoom (arc 38)
are the SDK's, because the camera is the tree's one view type with its own
caps, and because the mapping from a key to a command is a fact about the
session and the registry rather than about sound.

**Arc 1 has landed (§1273).** The plan's **crate**, **module**, **commands**,
**test** and **section** were right: `crates/craftkit-plugin-sound/src/track.rs`
carries `sound.track.phase`, `sound.track.trim`, `sound.track.comment` and
`sound.track.color`, and `crates/craftkit-plugin-sound/tests/track.rs` proves
them. The phase is taken as a sign — `1` ordinary and `-1` inverted — and a
number that is not a sign is refused; the trim is refused outside its range
and not clamped; the comment is a new option field of the track's payload, so
an empty comment removes it; and the colour is written into the track node's
kit appearance as `#rrggbb`. `sound.track.set` still carries the trim and the
phase as before.

**Arc 2 has landed (§1274).** The plan's **crate**, **module**, **command**,
**test** and **section** were right:
`crates/craftkit-plugin-sound/src/mixer.rs` carries `sound.insert.bypass`,
which sets or toggles the insert's flag without removing the insert from the
chain or losing its parameters, and `crates/craftkit-plugin-sound/tests/insert.rs`
proves it. The renderer already skipped a bypassed insert; the arc adds the
command of its own.

**Arc 3 has landed (§1275).** The plan's **crate**, **module**, **command**,
**test** and **section** were right:
`crates/craftkit-plugin-sound/src/surround.rs` carries `sound.send.surround`,
with the same fields, bounds and derived gains as the track's command, and
the send payload gains an optional surround pan that commit and duplicate
carry with the send's other settings. The new cases live in
`crates/craftkit-plugin-sound/tests/surround.rs`.

**Arc 4 has landed (§1276).** The plan's **crate**, **module**, **commands**,
**test** and **section** were right:
`crates/craftkit-plugin-sound/src/ranges.rs` carries `sound.range.clear`,
`sound.range.shift` and `sound.range.nudge` on the range helpers it already
had, and `crates/craftkit-plugin-sound/tests/ranges.rs` is new. The nudge's
unit is the session's grid step at the range's head, and a shift moves the
clips that overlap the range as whole clips, refusing a locked clip's move
and any shift before the start of the timeline.

**Arc 5 has landed (§1277).** The plan's **crate**, **module**, **command**,
**test** and **section** were right:
`crates/craftkit-plugin-sound/src/time.rs` carries
`sound.time.insert.silence`, and `crates/craftkit-plugin-sound/tests/silence.rs`
is new. The silence is a range with no material in it: every track's clips
inside the range are thrown away, the clips that cross its edge keep the part
outside it, the lanes' breakpoints inside the range go, and the material
around the range stays where it was — the timeline does not move, unlike
`sound.time.insert`.

**Arc 6 has landed (§1278).** The plan's **crate**, **module**, **commands**,
**test** and **section** were right:
`crates/craftkit-plugin-sound/src/clipboard.rs` carries
`sound.clipboard.paste.merge` and `sound.playlist.copy.to`, proved in
`crates/craftkit-plugin-sound/tests/clipboard.rs`. The merged paste lays the
clipboard's clips beside the clips that are there and adds its breakpoints
beside the lane's own curve without replacing the breakpoint at the same
place; the copy to another playlist makes new clips under the destination and
leaves the source as it was.

**Arc 7 has landed (§1279).** The plan's **crate**, **module**, **commands**,
**test** and **section** were right: the new
`crates/craftkit-plugin-sound/src/clip.rs` carries `sound.clip.color`,
`sound.clip.capture` and `sound.clip.regroup`, and the new
`crates/craftkit-plugin-sound/tests/clip.rs` proves them. The colour is the
clip node's kit appearance; the capture makes new clips of the range's
material and leaves the range as it was; and the regroup moves the clips into
a named group (or the one most of them are in) and prunes the emptied group.

**Arc 8 has landed (§1280).** The plan's **crate**, **module**, **commands**,
**test** and **section** were right: `crates/craftkit-plugin-sound/src/midi.rs`
carries `sound.clip.midi.note.split` and `sound.clip.midi.chords`, and the new
`crates/craftkit-plugin-sound/tests/midinotes.rs` proves them. The split takes
a note's index and a tick strictly inside it and makes two notes that meet at
that place; the chords are the notes of the clip grouped by the tick they
start on, each group of two or more reported with its pitches in ascending
order.

**Arc 9 has landed (§1281).** The plan's **crate**, **module**, **commands**,
**test** and **section** were right: the new
`crates/craftkit-plugin-sound/src/session.rs` carries `sound.source.import`,
`sound.session.text`, `sound.health.read` and `sound.session.inspect`, and the
new `crates/craftkit-plugin-sound/tests/session.rs` proves them. The import
reads the file and registers its shape as a source; the text writes the
session's facts as text and to a file when a path is given; the health check
reports every source whose file is not on the disk without changing the
document; and the inspect answers with the counts (or the full lists) without
writing anything.

**Arc 10 has landed (§1282).** The plan's **crate**, **module**, **command**,
**test** and **section** were right: `crates/craftkit-plugin-sound/src/clip.rs`
carries `sound.clip.place`, and the new
`crates/craftkit-plugin-sound/tests/place.rs` proves it. The placement
composes the source, the track and the place through the battery's own clip
path: the clip takes the source's frames as its length, starts at the place
asked for, and refuses a missing source or track, a master or bus-reading
track, a source with no frames and a place before the timeline or past its
end.

**Arc 11 has landed (§1283).** The plan's **crate**, **module**, **commands**,
**test** and **section** were right: the new
`crates/craftkit-plugin-sound/src/view.rs` carries `sound.ruler.set` and
`sound.counter.set`, and the new `crates/craftkit-plugin-sound/tests/view.rs`
proves them. The ruler's scale and the counter's format are two fields of the
session's settings in the document; a scale or a format the battery does not
know is refused by name and the session keeps what it had.

**Arc 12 has landed (§1284).** The plan's **crate**, **module**, **commands**,
**test** and **section** were right: `crates/craftkit-plugin-sound/src/session.rs`
gains `sound.session.options.set`, `sound.view.save` and `sound.view.list`, and
the new `crates/craftkit-plugin-sound/tests/views.rs` proves them. The window's
five facts — the scrolling mode, the solo mode, the keyboard focus, the column
views and the clip display options — are settings of the session beside the
ruler and the counter, and a saved view is those facts kept under a name in the
session's settings.

**Arc 13 has landed (§1375).** The plan's **crate**, **module**, **command**,
**test** and **section** were right: the new
`crates/craftkit-plugin-sound/src/automation.rs` carries
`sound.send.automation.copy`, and the new
`crates/craftkit-plugin-sound/tests/automation.rs` proves it. The copy is a
`sound.lane` node under the send with the same parameter and breakpoints; the
track's lane is unchanged, and a track with no lane of the parameter is
refused.

**Arc 14 has landed (§1376).** The plan's **crate**, **module**, **command**,
**test** and **section** were right: the new
`crates/craftkit-plugin-sound/src/folder.rs` carries `sound.track.folder` and
the new `sound.folder` kind (and the `sound.foldered` edge), and the new
`crates/craftkit-plugin-sound/tests/folders.rs` proves it. A folder holds the
tracks put into it, a track is in one folder, and a folder with no name or a
track that is not there is refused.

**Arc 15 has landed (§1377).** The plan's **crate**, **module**, **commands**,
**test** and **section** were right: the new
`crates/craftkit-plugin-sound/src/playlist.rs` carries
`sound.track.playlist.select` and `sound.track.playlist.promote`, and the new
`crates/craftkit-plugin-sound/tests/playlist.rs` proves them. A track's
selected playlist is the one it plays, a promotion copies the named playlist's
range into the active playlist and leaves it as it was, and a playlist the
track does not have is refused.

**Arc 16 has landed (§1378).** The plan's **crate**, **module**, **command**,
**test** and **section** were right: `crates/craftkit-plugin-sound/src/midi.rs`
gains `sound.track.midi.extract`, and the new
`crates/craftkit-plugin-sound/tests/midextract.rs` proves it. The file written
is a Standard MIDI File holding the notes of the track's active playlist at the
places their clips are, with the document's music, and a track that is not
there or holds no notes is refused.

**Arc 17 has landed (§1379).** The plan's **crate**, **module**, **command**,
**test** and **section** were right: the new
`crates/craftkit-plugin-sound/src/automationmodes.rs` carries
`sound.automation.mode.set`, and the new
`crates/craftkit-plugin-sound/tests/automationmodes.rs` proves it. A lane's
payload carries its mode beside its parameter and its breakpoints, the lane's
evaluation says it, and a mode the battery does not know is refused by name.

**Arc 18 has landed (§1380).** The plan's **crate**, **module**, **command**,
**test** and **section** were right: the new
`crates/craftkit-plugin-sound/src/plugin.rs` carries
`sound.plugin.state.set`, and the new
`crates/craftkit-plugin-sound/tests/pluginstate.rs` proves it. The insert's
payload carries its plug-in state as base64 text, the insert's evaluation
says how many bytes it holds, and the state is bounded by a named cap.

**Arc 19 has landed (§1381).** The plan's **crate**, **module**, **command**,
**test** and **section** were right: the new
`crates/craftkit-plugin-sound/src/instrument.rs` carries
`sound.track.instrument.set`, and the new
`crates/craftkit-plugin-sound/tests/instrument.rs` proves it. A track's
payload carries the instrument it has, the track's evaluation says it, and
an instrument the tree does not have is refused by name.

**Arc 20 has landed (§1382).** The plan's **crate**, **module**, **command**,
**test** and **section** were right: the new
`crates/craftkit-plugin-sound/src/sampler.rs` carries `sound.sampler.load`,
and the new `crates/craftkit-plugin-sound/tests/sampler.rs` proves it. A
sampler is a source that names the sample it plays, and a sample that is not
there is refused by name.

**Arc 21 has landed (§1383).** The plan's **crate**, **module**, **command**,
**test** and **section** were right: the new
`crates/craftkit-plugin-sound/src/preroll.rs` carries `sound.preroll.set`,
and the new `crates/craftkit-plugin-sound/tests/preroll.rs` proves it. The
pre-roll is a length in the session's own settings, the session reports it,
and a length that is not a length is refused.

**Arc 22 has landed (§1384).** The plan's **crate**, **module**, **test** and
**section** were right: the new
`crates/craftkit-plugin-sound/tests/clipgain.rs` proves it. The plan's
command name, `sound.automation.to_clip_gain`, has an underscore and the
kit's ids are dotted lowercase, so the command lands as
`sound.automation.to.clip.gain` in the new
`crates/craftkit-plugin-sound/src/clipgain.rs`. A constant volume lane under
a clip becomes the clip's gain and is removed; a curve is refused.

**Arc 23 has landed (§1385).** The plan's **crate**, **module**, **command**,
**test** and **section** were right: the new
`crates/craftkit-plugin-sound/src/timebase.rs` carries
`sound.track.timebase.set`, and the new
`crates/craftkit-plugin-sound/tests/timebase.rs` proves it. A track's
payload carries the timebase it counts in, the track's evaluation says it,
and a timebase the battery does not know is refused by name.

**Arc 24 has landed (§1386).** The plan's **crate**, **module**, **command**,
**test** and **section** were right: the new
`crates/craftkit-plugin-sound/src/preset.rs` carries
`sound.track.preset.apply`, and the new
`crates/craftkit-plugin-sound/tests/preset.rs` proves it. A preset is a
named file of the track's facts; applying one writes the facts it holds, and
a preset that is not there is refused by name.

**Arc 25 has landed (§1387).** The plan's **crate**, **module**, **command**,
**test** and **section** were right: the existing
`crates/craftkit-plugin-sound/src/gain.rs` carries
`sound.clip.gain.render`, and the existing
`crates/craftkit-plugin-sound/tests/gain.rs` grows by the tests that prove
it. The clip is rendered as it is played into a new source, its gain, curve,
stretch, pitch and processes are reset so nothing is applied twice, and the
clip plays the same sound at unity.

**Arc 26 has landed (§1388).** The plan's **crate**, **module**, **command**,
**test** and **section** were right: the new
`crates/craftkit-plugin-sound/src/warp.rs` carries
`sound.clip.warp.remove`, and the new
`crates/craftkit-plugin-sound/tests/warp.rs` proves it. A clip's warp is its
stretch, so removing the warp sets the stretch back to one and leaves every
other fact of the clip as it was; a clip that is not warped is refused.

**Arc 27 has landed (§1389).** The plan's **crate**, **module**, **command**,
**test** and **section** were right: the existing
`crates/craftkit-plugin-sound/src/pitch.rs` carries
`sound.clip.pitch.remove`, and the existing
`crates/craftkit-plugin-sound/tests/pitch.rs` grows by the tests that prove
it. The clip's pitch shift is set back to zero and every other fact of the
clip is left as it was; a clip that is not shifted is refused.

**Arc 28 has landed (§1390).** The plan's **crate**, **module**, **command**,
**test** and **section** were right: the new
`crates/craftkit-plugin-sound/src/editmode.rs` carries
`sound.edit.mode.set`, and the new
`crates/craftkit-plugin-sound/tests/editmode.rs` proves it. The edit mode is
a name in the session's own settings, reported by `sound.session.set`, the
five modes are shuffle, slip, spot, grid and relative_grid, and a mode the
battery does not know is refused by name.

**Arc 29 has landed (§1391).** The plan's **crate**, **module**, **command**,
**test** and **section** were right: the new
`crates/craftkit-plugin-sound/src/tempo.rs` carries
`sound.tempo.curve.set`, and the new
`crates/craftkit-plugin-sound/tests/tempo.rs` proves it. The curve writes a
tempo event at every step of its resolution across a range, in the shape
`linear`, `parabolic` or `s_curve`; the inside changes are taken away, the
tempo after the range is kept, and a point not on the timeline is refused.

**Arc 30 has landed (§1392).** The plan's **crate**, **module**, **command**,
**test** and **section** were right: the new
`crates/craftkit-plugin-sound/src/step.rs` carries `sound.step.input`, and
the new `crates/craftkit-plugin-sound/tests/step.rs` proves it. The step
input writes a note on the session's grid, one grid step long, into the
track's MIDI clip or a new one, and refuses a tick where no grid line is.

**Arc 31 has landed (§1393).** The plan's **crate**, **module**, **command**,
**test** and **section** were right: the new
`crates/craftkit-plugin-sound/src/performance.rs` carries
`sound.performance.restore`, and the new
`crates/craftkit-plugin-sound/tests/performance.rs` proves it. The clip's
original performance is taken when the MIDI file comes in, and the restore
puts its notes and its length back.

**Arc 32 has landed (§1394).** The plan's **crate**, **module**, **command**,
**test** and **section** were right: the new
`crates/craftkit-plugin-sound/src/audiomidi.rs` carries
`sound.audio.to.midi`, and the new
`crates/craftkit-plugin-sound/tests/audiomidi.rs` proves it. The plan named
the command `sound.audio.to_midi`; the kit's ids have no underscores, so it
is `sound.audio.to.midi`. The audio of a clip is pitch-tracked and the notes
it gives become a MIDI clip on the track named.

**Arc 33 has landed (§1395).** The plan's **crate**, **module**, **command**,
**test** and **section** were right: the new
`crates/craftkit-plugin-sound/src/interchange.rs` carries
`sound.interchange.analyze`, and the new
`crates/craftkit-plugin-sound/tests/interchange.rs` proves it. An AAF file
is read through its compound-file layers and the analysis answers with the
tracks, the edits and the sources it holds, writing nothing.

**Arc 34 has landed (§1396).** The plan's **crate**, **module**, **test** and
**section** were right: the new `crates/craftkit-plugin-sound/src/setup.rs`
carries `sound.setup.set` and `sound.device.list`, and the new
`crates/craftkit-plugin-sound/tests/setup.rs` proves them. The session gains
its frame rate, its bit depth, its output device and its buffer size beside
its name, and the devices the session uses — the output device and each
track's instrument — are listed and read back by name; a device that is not
there is refused.

**Arc 35 has landed (§1397).** The plan's **crate**, **module**, **command**,
**test** and **section** were right: the new
`crates/craftkit-plugin-sound/src/meter.rs` carries `sound.meter.read`, and
the new `crates/craftkit-plugin-sound/tests/meter.rs` proves it. The levels
of the main mix and of a track's own strip — peak and root mean square per
channel, linear and in decibels — are derived from the mix, and a track
that is not there is refused.

**Arc 36 has landed (§1398).** The plan's **crate**, **module**, **commands**,
**test** and **section** were right: the new
`crates/craftkit-plugin-film/src/transport.rs` carries
`film.transport.play` and `film.transport.stop`, and the new
`crates/craftkit-plugin-film/tests/transport.rs` proves them. The transport
is a fact of the sequence beside its playhead: play sets it playing from the
playhead where it is or from the frame asked for, stop leaves the playhead
where it was left, and a refused play or stop writes nothing.

**Arc 37 has landed (§1399).** The plan's **crate**, **module**, **command**,
**test** and **section** were right: the new
`crates/craftkit-sdk/src/shortcut.rs` carries `sdk.shortcut.bind`, and the new
`crates/craftkit-sdk/tests/shortcut.rs` proves it. A key, trimmed and at most
`MAX_SHORTCUT_CHARS` characters and holding no control characters, is bound
to a command the registry has, and the table is kept in the document's payload
under `craftkit/shortcuts`. A command the tree does not have is refused by
that name, a key bound twice is refused naming the command that holds it, and
nothing is written before every check.

**Arc 38 has landed (§1400).** The plan's **crate**, **module**, **test** and
**section** were right: `crates/craftkit-sdk/src/camera.rs` carries the two
fits and the new `crates/craftkit-sdk/tests/camera.rs` proves them. The plan's
second command name, `sdk.camera.fit_selection`, has an underscore and the
kit's ids are dotted lowercase, so it lands as `sdk.camera.fit.selection`; the
fit frames the whole document's bounds and the fit to a selection frames the
union of the selected nodes' places, both through `Camera::framing`, and an
empty selection, a document with nothing to fit and a screen with no size are
refused.

## 3. The order, and what each arc ships

| arc | ships | cost |
|---|---|---|
| 1 | a track's own facts, each as a command of its own | small — four fields the track command already carries |
| 2 | the insert's bypass flag | small — a flag and a reader |
| 3 | a send's surround pan | small — the same pan a track has |
| 4 | the range's own operations | medium — three edits that each move or remove material |
| 5 | silence in a range | medium — an insertion that leaves a hole and a length |
| 6 | the special pastes and the copy into another playlist | medium — a clipboard that is read by rule, not pasted whole |
| 7 | the clip's own facts | medium — a colour, a capture and a move between groups |
| 8 | the notes of a clip | medium — a split and a read of the chords |
| 9 | the session read from outside | medium — a file reader, a text writer, a check and an inspect |
| 10 | the placement of a source | small — a composition of three commands that already exist |
| 11 | the ruler and the counter the session shows | small — two names for how a number is written |
| 12 | the saved views and the window's own state | medium — a saved view is a set of facts that can be named, and the modes are fields of the session |
| 13 | a lane of automation copied from one owner onto another | medium — a lane that is read on one owner and written on another |
| 14 | the folder of tracks | medium — a group beside a group, and a name on it |
| 15 | a track's playlist selected and promoted | medium — a second set of clips per track |
| 16 | a track's MIDI written out to a file | medium — a writer of a file out of a document of notes |
| 17 | the modes of the automation lanes | medium — a state machine over the lanes |
| 18 | the plug-in state kept in the session | medium — a state per plug-in, and a place to keep it |
| 19 | an instrument on a track | medium — a device named by the track |
| 20 | a sampler | medium–large — a source that plays a sample |
| 21 | pre-roll | small — a length the session plays before the playhead |
| 22 | volume automation turned into clip gain | medium — a conversion that removes the lanes it replaces |
| 23 | a track's timebase | medium — the beats a track counts in |
| 24 | a track preset | medium — a named set of the track's facts |
| 25 | a clip's gain rendered into the audio | large — a render of the audio as it is played |
| 26 | a warp removed | small — the removal of what the warp made |
| 27 | a pitch shift removed | small — the removal of what the shift made |
| 28 | an edit mode | small — a mode the edits are made in |
| 29 | tempo curves | medium — a curve of the tempo over the timeline |
| 30 | step input | medium–large — a grid and the notes written on it |
| 31 | a performance restored | medium — a taken state put back |
| 32 | audio read as MIDI | medium–large — a reading of audio into notes |
| 33 | an interchange file analysed | large — a reader of somebody else's file format |
| 34 | the setup and the devices | medium — the settings and the devices the session uses |
| 35 | metering | medium–large — a running mixer read through a command |
| 36 | the transport | medium — the play and the stop of a session |
| 37 | the keyboard shortcuts | small — a mapping from a key to a command |
| 38 | the zoom, fitted and fitted to a selection | small — two fits on the tree's one camera |

The order follows the owners, from the top of the session downwards. The
track's facts come first, because a track is what the other owners hang from,
and because two of the four commands of arc 1 are the fields the battery's
existing track command already carries. The insert's flag and the send's pan
follow, because they are the two other owners that carry a setting of their
own.

The range's operations come next, because they need a range to be a range, and
the silence follows them, because it is the same range with nothing in it. The
clipboard arc comes after the ranges, because a special paste is a rule over
material that has already been copied out of one. The clip's own facts come
after that, because a capture is a range turned into a clip and a regroup is a
move between groups the battery already has. The notes of a clip come after the
clip, because a note lives in a MIDI clip.

The session read from outside comes near the end, because it is a read of the
whole document and it is worth reading once the document holds everything the
arcs above put in it. The placement of a source comes after it, because it is
a composition of commands that already exist and nothing else depends on it.

**The two view arcs come last of all**, because they are about how the
document is *looked at* and not about what it holds. They are also the two
arcs the owner asked for by name, so they are written down and priced.

**The second wave follows the same order.** Arcs 13 to 16 are the four rows the
survey held back, and they come first because each of them is a model before
it is a command. Arcs 17 to 35 are the runtime half and the export surface,
and they come in the order of the owner they belong to: the automation lanes,
the plug-ins, the devices, the session's own settings, and last the reads that
look at the whole document. Arcs 36 to 38 are the three rows that belong to
another crate — the transport to the film battery, the shortcuts and the zoom
to the SDK — and they come last because the other crates' arcs are what they
read.

## 4. The tests

One test file per arc, named in the arc's row above, and each one lands with
the arc it belongs to.

- **1** — a track's phase, trim, comment and colour are what was set; a phase that is not a sign is refused; a track that is not there is refused.
- **2** — a bypassed insert says so and stays on the chain; un-bypassing it says so otherwise; bypassing an insert that is not there is refused.
- **3** — a send's surround pan is what was set; a send that is not there is refused.
- **4** — a cleared range holds no material; a shifted range's material moved and the rest did not; a nudged range moved by one step of the current unit; a range that is not there is refused.
- **5** — the silence is the length asked for and holds no material; the material around it stays where it was.
- **6** — a merged paste keeps what was on the timeline and adds what was copied; a copy into another playlist puts the material in that playlist and not in the one it came from.
- **7** — a clip's colour is what was set; a capture makes a clip of the range's material and leaves the range as it was; a regroup moves the clips from one group into another and empties the first.
- **8** — a split note makes two notes that meet at the split point; the chords of a clip are the notes that fall together; a note that is not there is refused.
- **9** — an imported file becomes a source that is registered; the text written out holds the session's facts; a health check reports a missing file and changes nothing; an inspect answers with what the document holds and writes nothing.
- **10** — a placed source sits at the place asked for, on the track asked for; a place that is not a place is refused.
- **11** — the ruler and the counter are what was set; a format the battery does not know is refused by name.
- **12** — a saved view is what was saved and is read back the same; a saved view that is not there is refused; the session's modes are what was set.
- **13** — the copied lane is on the send and reads as the lane it came from; the lane it came from is unchanged.
- **14** — a folder holds the tracks put into it; a track that is not there is refused; a folder with no name is refused.
- **15** — the playlist a track selects is the one that was selected; promoting it makes it the track's; a playlist that is not there is refused.
- **16** — the file written holds the notes of the track; a track that is not there is refused.
- **17** — the mode of a lane is the one that was set; a mode the battery does not know is refused by name.
- **18** — the plug-in's state is what was set and reads back the same; a plug-in that is not there is refused.
- **19** — the instrument on the track is the one that was set; an instrument the tree does not have is refused by name.
- **20** — the sampler plays the sample it was loaded with; a sample that is not there is refused.
- **21** — the pre-roll is the length that was set; a length that is not a length is refused.
- **22** — the clip's gain carries what the volume automation said, and the lanes the conversion replaced are gone.
- **23** — the track's timebase is the one that was set; a timebase the battery does not know is refused by name.
- **24** — applying a preset writes the facts it holds; a preset that is not there is refused.
- **25** — the rendered audio is what the clip plays with its gain, and the clip's gain is still the gain it was.
- **26** — the clip holds no warped material afterwards, and the rest of the clip is as it was.
- **27** — the clip holds no shifted material afterwards, and the rest of the clip is as it was.
- **28** — the edit mode is the one that was set; a mode the battery does not know is refused by name.
- **29** — the tempo curve says where the tempo changes; a point that is not on the timeline is refused.
- **30** — the notes step input writes are on the grid; a grid that is not there is refused.
- **31** — the session after a restore is the session as it was when the performance was taken.
- **32** — the notes the reading gives are the notes the session holds; audio that is not there is refused.
- **33** — the analysis says what the file holds; a file the battery cannot read is refused by name.
- **34** — the setup is what was set; the devices listed are the devices the session uses; a device that is not there is refused.
- **35** — the metering reads the levels it says; a track that is not there is refused.
- **36** — the transport plays and stops, and the playhead is where it was left; a failure restores the session as it was.
- **37** — a shortcut that names a command the tree has is bound; a shortcut that names a command the tree does not have is refused by that name; a key bound twice is refused.
- **38** — the fit shows the whole, and the fit to a selection shows the selection; a selection that is empty is refused.

## 5. What it does not do

The plan refuses one thing, and it names the parity rows.

- **The score printing** is refused: a print surface is not a rule about a document, and the tree's answer to printing is the PDF battery's write.
- **Parity, named in one line**: undo, redo and selection (the core owns them); plug-in discovery (the plug-in batteries own it); pictures and video (the film battery owns them, and the effectcraft plan's second wave ports the media rows there); saving and opening the session (the kit owns it).

Everything else the upstream has is an arc in §2: the first wave's twelve and the
second wave's twenty-six. No row is left out of the plan, and no row is held
back for size.

## 6. The open questions

The survey read the upstream's command registry and not its handler bodies, so
for every upstream row it knows what the command asks for and not the
arithmetic behind it. The rules in §2 are therefore the rules the survey read,
and the arithmetic behind them is still to be read.

A few upstream ids are cited at the line where the macro opens, which is one
line above the id literal. The row names the command; the line is one off.

The survey could not decide whether some upstream capabilities duplicate this
tree's other batteries, because it read only their ids and not their rules. The
batteries it compared with are the film battery and the plugin batteries, and
whether a row is a gap or somebody else's command is still open.

The view and options families were classified out of scope on the tree's own
rules. **The owner has since said the saved view and option state belongs in
the session**, so that question is closed: the ruler, the counter, the saved
views, the clip display options and the scrolling, solo and focus modes are
arcs 11 and 12. What is still open is the **shape**: a saved view is a set of
facts under a name, and whether the battery stores one as a node of its own
kind or as a map of fields is a design choice this plan does not settle.

The edit-mode family was judged later rather than out of scope, and the
survey is not certain of that judgement; it is arc 28 of the second wave.

The survey did not check whether one command is the intended home for a
track's trim and phase, or whether each should be a command of its own. Arc 1
takes them as commands of their own, on the reading that a command is what an
agent calls.

**The view and the options are in scope, by the owner's word.** The survey
held the upstream's `view` and `options` families out of scope, on the tree's
own rule that a front end reads the kit's state and never writes the
document. The owner has said that the saved view and option state belongs in
the session, and it is therefore **two more arcs** — the ruler and the counter
(arc 11) and the saved views with the window's own state (arc 12). The house
rule is not broken by this: the **fact** lives in the document and the battery
owns it, and the front end still reads it and applies it. A front end that
writes the fact is still refused by the gate.

The second wave leaves open the **shape** of the runtime models it names: the
automation modes are a state machine over the lanes, the instrument and the
sampler are devices, the metering is a running mixer, and the interchange
analysis is a reader of somebody else's file format. The plan gives each of
them an arc and a place to land and does not settle how each is written. It
leaves open too the boundary between the batteries: a row that belongs to
another battery is an arc **in** that battery, and the second wave's three such
rows — the transport, the shortcuts and the zoom — name the crate that owns
them.

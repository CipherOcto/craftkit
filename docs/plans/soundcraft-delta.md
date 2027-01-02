# The soundcraft delta plan: what soundcraft added since the last sync and the sound battery does not do

This plan is about the **delta**: the capabilities that landed in soundcraft
between the last sync (2026-11-25) and the sync of 2026-12-27, and that the
`craftkit-plugin-sound` battery does not have. It **sits beside**
[`soundcraft.md`](soundcraft.md), which planned the upstream as it stood at
the first survey; that plan's thirty-eight arcs have all landed. This one does
not replace it and does not repeat it.

Nothing in this file says that any of it exists today: every arc below is
future work. The plan holds **eight arcs**, reserves README sections
**§1473 to §1480**, and comes from the delta survey in
[`../survey-sync-2026-12.md`](../survey-sync-2026-12.md) §2.4 and the owner's
list for the 2026-12-27 sync.

## 0. The rule

Every arc adds a rule over the sound document the battery already holds — a
command or a rule on a command, refused rather than clamped, with no stored
derived value and no panic. Every arc lands in `craftkit-plugin-sound`, and
any shared library it needs lands in a crate the tree already has.

## 1. What the delta survey found

| capability | upstream path:line | craftkit's state | verdict |
|---|---|---|---|
| MIDI note clipboard and tick range editing | `crates/engine/src/cmd/midi_clipboard.rs:32`, `midi_range.rs:15,24` | single-note add/edit/remove and transforms only | PORT |
| MIDI overlaps and batch note set | `crates/engine/src/cmd/midi_overlaps.rs:12`, `midi_set.rs:12` | absent | PORT |
| Room tone (set, fill, clear, read) | `crates/engine/src/cmd/room_tone.rs:12-54` | absent | PORT |
| Routing moves: a track's output or a send into another track, and a send to another slot | `crates/engine/src/cmd/mix/route_to_track.rs:15`, `mix/send_transfer.rs:15` | add and remove only; no move | PORT |
| LTC (SMPTE 12M) codec | `crates/ltc/src/lib.rs:41` | absent | PORT |
| MIDI step grid (drum patterns) | `crates/engine/src/cmd/steps.rs:16,24` | linear step input only | PORT |
| Batch track rename (one undo step) | `crates/engine/src/cmd/track_rename.rs:9` | single rename only | PORT |
| Convolution reverb and impulse-response library | `crates/engine/src/cmd/impulse.rs:16`, `impulse_library.rs:15` | closed insert catalogue; no convolution | PORT |

The survey's **later** rows — hosted-plugin catalogue and presets, float32
audio file preservation, bounce sample-rate delivery — stay outside this plan
until a model or an owner decision exists.

## 2. The arcs

An arc is three edits: a row in the port manifest (`xtask/src/ports.rs`), a
row in the README's claim table, and a README section. The manifest's `from`
is this plan for every arc below.

| arc | rule | from | to | module | command | test | section |
|---|---|---|---|---|---|---|---|
| **A** | notes and a tick range can be copied, cut, pasted, duplicated, deleted and inserted in a MIDI clip | `docs/plans/soundcraft-delta.md` | `craftkit-plugin-sound` | `src/midi_edit.rs` | `sound.clip.midi.notes.copy`, `sound.clip.midi.notes.cut`, `sound.clip.midi.notes.paste`, `sound.clip.midi.notes.duplicate`, `sound.clip.midi.range.copy`, `sound.clip.midi.range.cut`, `sound.clip.midi.range.delete`, `sound.clip.midi.range.insert` | `crates/craftkit-plugin-sound/tests/midi_edit.rs` | §1473 |
| **B** | overlapping notes of a pitch and channel are trimmed apart, and exact properties are set on several notes at once | `docs/plans/soundcraft-delta.md` | `craftkit-plugin-sound` | `src/midi_set.rs` | `sound.clip.midi.notes.overlaps.fix`, `sound.clip.midi.notes.set` | `crates/craftkit-plugin-sound/tests/midi_set.rs` | §1474 |
| **C** | a clip is set as the session's room tone, read back, cleared, and used to fill the gaps of a range | `docs/plans/soundcraft-delta.md` | `craftkit-plugin-sound` | `src/roomtone.rs` | `sound.room.tone.set`, `sound.room.tone.fill`, `sound.room.tone.clear`, `sound.room.tone.read` | `crates/craftkit-plugin-sound/tests/roomtone.rs` | §1475 |
| **D** | a track's output or a send is routed into another track, and a send is moved or copied to another slot with its lanes | `docs/plans/soundcraft-delta.md` | `craftkit-plugin-sound` | `src/route_move.rs` | `sound.route.move`, `sound.send.move` | `crates/craftkit-plugin-sound/tests/route_move.rs` | §1476 |
| **E** | linear timecode is encoded to samples and decoded back, and a timecode says the frame it is | `docs/plans/soundcraft-delta.md` | `craftkit-plugin-sound` | `src/ltc.rs` | `sound.ltc.encode`, `sound.ltc.decode` | `crates/craftkit-plugin-sound/tests/ltc.rs` | §1477 |
| **F** | a step of one pitch of a MIDI clip is turned on or off and the grid is read back | `docs/plans/soundcraft-delta.md` | `craftkit-plugin-sound` | `src/stepgrid.rs` | `sound.clip.midi.step.set`, `sound.clip.midi.step.grid` | `crates/craftkit-plugin-sound/tests/stepgrid.rs` | §1478 |
| **G** | several tracks are renamed in one step, with a preview that plans the same names | `docs/plans/soundcraft-delta.md` | `craftkit-plugin-sound` | `src/batchrename.rs` | `sound.track.rename.batch`, `sound.track.rename.preview` | `crates/craftkit-plugin-sound/tests/batchrename.rs` | §1479 |
| **H** | an audio source is loaded as the impulse response of an insert, cleared, listed and stepped through a folder, and convolved with a sound | `docs/plans/soundcraft-delta.md` | `craftkit-plugin-sound` | `src/impulse.rs` | `sound.insert.impulse.load`, `sound.insert.impulse.clear`, `sound.insert.impulse.list`, `sound.insert.impulse.step`, `sound.impulse.convolve` | `crates/craftkit-plugin-sound/tests/impulse.rs` | §1480 |

**The order is the dependency order.** The MIDI editing family (A and B) is
over the sequence the battery already holds and comes first. The room tone (C)
and the routing moves (D) are facts and moves over the session the battery
already has. The LTC codec (E) adds a small encoding over time and samples, and
the step grid (F) reads notes as a grid. The batch rename (G) plans names over
the tracks. The impulse responses and convolution (H) come last because they
need a convolution over the samples the mixer already produces.

**What this plan does not settle.** The survey's `LATER` rows stay outside it
until a model or an owner decision exists. A later delta sync may add arcs here
or in a new plan; this one reserves only §1473–§1480.

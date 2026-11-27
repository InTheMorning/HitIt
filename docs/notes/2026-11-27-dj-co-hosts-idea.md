# Idea: DJ co-hosts

Status: idea only. This note is advisory. It is not a decision record and not a task.
No HitIt decision record owns these rules.

Source: the operator, on 2026-11-27, through the orchestrator session.

## The idea

The operator uses the words "main broadcaster" and "main queue".
This note uses "primary broadcaster" and "primary queue" for them, as the research section does.

- DJ co-hosts make one show together with the primary broadcaster.
- Each co-host gets a mix-minus. A mix-minus is the show mix without the co-host's own voice.
  "Mix-minus" is an established broadcast term.
- A co-host can add songs to the primary queue.
- An optional control lets a co-host hide the song facts of an added song from the UI of the primary broadcaster.
  This gives a surprise song.

## Open questions for a later decision record

This note records these questions. It does not give a decision for them.

- Which facts the control hides: the title, the artist, the artwork, the length or the value split.
- If the primary broadcaster sees that the queue has a hidden song, and its position in the queue.
- When the primary broadcaster can see the facts, for example when the song starts.
- If the primary broadcaster can remove or move a hidden song.
- Inference: the live metadata and the value split must continue to use the correct facts.
  If they do not, listeners see incorrect data and the artist gets no payment.

## Research sources

These files are in `~/build/musicindex-research`.

- `research_notes/broadcast-audio/v4vmm-integration-map.md`, section
  "Operator goal of 2026-11-27: DJ co-hosts", commit `31c0bb9`.
- `research_notes/broadcast-audio/remote-audio/guestlink.md`.
  guestlink is a working Go example of one remote guest with a mix-minus over Pion WebRTC.
  It has no shared queue.

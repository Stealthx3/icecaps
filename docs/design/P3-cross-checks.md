# P3 design: the cross-checks

The IceCaps plan's P3: *same device, audio-video sync, audio follows the picture, whole setups,
`icecaps_can_play`.* Gate: *against icesuite-lab's standard scenarios (living room, Deck, desk) each
cross-check gives the expected answer, and unknown where a profile lacks the data.*

Rules from the coordinator (25 Dec, the owner's veto open): every rule lives in IceCaps and reads
only the libraries' C ABI outputs; no new fields are asked of the libraries during P3 (wishes go to
`docs/REFINEMENTS.md`); if refinement pass R1 changes a library's output, the rules follow then.

## 1. Where the rules live and what they read

- A new crate, `icecaps-rules`: pure functions from the three parts' JSON (what `ac_snapshot_json`,
  `dc_snapshot_json` and `inc_snapshot_json` return, parsed) to a list of links. No I/O, no
  library calls, so every rule is unit-tested with small hand-made JSON documents.
- `icecaps-ffi` runs the rules once per `icecaps_probe`, over the parts it already holds, and puts
  the result in the snapshot's `links` (and `icecaps_links_json`). The P2 envelope is kept: a link
  has `kind`, `confidence` (`matched`, `likely`, `unknown`), plus the fields below.
- Each rule reads a library value only when its state is `known`; any other state, or a missing
  field, makes the answer `unknown` and the evidence says which value was missing. Rules never
  guess past what the libraries report (the libraries' fifth principle: unknown with a reason).
- The field paths each rule reads are listed in one table in the crate (`paths.rs`), so R1's
  renames are one edit.

## 2. The link envelope (fills the P2 schema's `links` items)

```json
{
  "kind": "same_device",
  "confidence": "matched",
  "members": [ { "part": "display", "id": "card1-DP-2" }, { "part": "audio", "id": "alsa:card1/pcm3p" } ],
  "evidence": [ "display and audio report the same sink key SAM-711a" ],
  "result": { }
}
```

- `members`: endpoint or device ids in the parts (`audio` and `display` endpoints, `input`
  devices or CEC entries as `cec:<physical address>`).
- `evidence`: one plain sentence per fact used, naming the values.
- `result`: the kind's answer, for the kinds that answer a question (below); absent otherwise.
- `confidence`, for every kind: how sure the connection between the members is. `matched`: the
  same identity read in two libraries; `likely`: inferred from the path; `unknown`: the data to tell
  is missing (the link is still listed, so "we could not tell" shows instead of silence).

The schema's `links` item gains `members`, `evidence` and `result` as optional properties (the P2
envelope required only `kind` and `confidence`), so `icecaps-snapshot-v1` stays version 1.

## 3. The cross-checks

### 3.1 Same device (`same_device`)

Groups a display endpoint, an HDMI/DP audio endpoint and a CEC device that are one box.

| Evidence | Confidence |
| --- | --- |
| Display and audio endpoints report the same known sink key (both libraries derive it from the same EDID; the parity vectors keep the derivations equal) | `matched` |
| They share a `drm_connector` correlation id but their sink keys disagree, or one key is unknown | `likely`, with the disagreement in the evidence |
| A connected display with CTA audio support, or an HDMI/DP audio endpoint with a sink, and no partner by key or connector | `unknown` (one member) |
| The audio endpoint's key fits several connected displays (no serial, the same filler serial, or one display on two connectors), or has no serial and fits a unit that states one | `likely` by connector when the endpoint has one; otherwise `unknown`: nothing joins, and the evidence says "can't tell", lists the displays and passes on AudioCaps' reason (refinement C-05) |

CEC (InputCaps' `remotes.cec`): the adapter's physical address equals the endpoint's HDMI physical
address (AudioCaps' sink `link.physical_address`; for a display, the CEC adapter on its connector)
→ the adapter is on that connector; the CEC device at the parent address (the address with its
last non-zero nibble cleared, e.g. 2.0.0.0 → 0.0.0.0) is the box the display shows on, added as a
member. `matched` when exactly one endpoint has that address, `likely` when several do, nothing
when CEC wasn't probed (InputCaps reports it only on request). Since InputCaps 1.1.0 all three
libraries give the address as a number.

Bluetooth (added with DisplayCaps and InputCaps 1.1.0, refinement C-17): AudioCaps endpoints with
a `bluez_device` correlation id and InputCaps devices with a `bluetooth` one, whose addresses are
equal, are one device (a headset's audio and its media buttons): one `matched` link per address,
with every such endpoint and device as members. Both libraries bring the address to upper case
before hashing, so equal hashes, or equal clear values, are the same device; a redaction policy
that differs between the two (one hashed, one in the clear) or the `redacted` mask matches
nothing. The evidence names the hash, never a clear address.

**Captures don't join by address.** The libraries' `capture` commands replace each hardware address by
`00:00:5E:00:53:xx`, numbered from 00 in every capture, so two captures can't be linked. The first device of
an AudioCaps capture then has the address of the first device of an InputCaps capture. IceCaps
recognises that range in any spelling, in the clear and hashed, and joins nothing by it: each such device
gets an `unknown` link of its own whose evidence says that captures number addresses each on their own.
So a combined capture shows no Bluetooth join even where the machine had one; only a live probe does.
Devices are joined by the correlation id, never by the device's own id, which can carry such a hash too.

### 3.2 Audio-video sync (`av_sync`)

For each HDMI/DP audio endpoint with a sink. `result`: `{"state": "known"|"estimated"|"unknown",
"audio_delay_ms": N|null}`, the delay to start from for the audio so it meets the picture
(positive: delay the audio).

| Data (all from AudioCaps' sink record) | Result |
| --- | --- |
| The ELD's audio sync delay (`sync_delay_ms`) is known | `known`, that value (the sink states it) |
| The EDID's video and audio latency (`link.video_latency_ms`, `link.audio_latency_ms`) are both known, and AudioCaps reports nothing downstream | `known`, video − audio |
| The same, but a device downstream is known or downstream is unknown (a receiver may add its own) | `estimated`, video − audio |
| Either latency missing or "not supported" | `unknown`, null |

Members: the audio endpoint, plus the display when `same_device` linked them; `confidence` is that
pairing's (or `unknown` alone). Applying the delay stays the app's job (plan: *not in 1.0*).

### 3.3 Audio follows the picture (`audio_follows_picture`)

One link per probe. The picture: DisplayCaps' connected endpoints. The sound: the default sink of
the first sound server AudioCaps reports as read (`servers[].default_sink`), else unknown.

| Case | `result.state` |
| --- | --- |
| The default sink is an HDMI/DP endpoint `same_device`-linked to a connected display | `to_display` |
| The default sink is an HDMI/DP endpoint whose key fits several connected displays, and nothing says which | `unknown`, naming the displays (no warning) |
| The default sink is an HDMI/DP endpoint whose sink is not a connected display (a receiver, a display that's off) | `other_device`, with a warning in the evidence |
| The default sink is analog, USB or Bluetooth hardware | `elsewhere` (headphones, speakers: often intended; no warning) |
| No server read, no default sink, or a virtual node whose target AudioCaps doesn't report | `unknown` |

### 3.4 Whole setups (`setup`)

Fixed rules over the three parts, written as a table (rule, evidence it needs, setup), in the style
of AudioCaps' rules. `result: {"name": …}`; `confidence` `matched` when every piece of evidence is
there, `likely` when the core pieces are (marked in the table), otherwise no setup link but one
`setup` link with `unknown`.

| Setup | Evidence (core in bold) |
| --- | --- |
| `deck_handheld` | **an internal panel (eDP) connected at 1280×800**, **a gamepad** (Steam's virtual pad or the Deck's own controls), built-in analog speakers |
| `deck_docked` | **an internal panel at 1280×800 that is not the only connected display**, **a gamepad** |
| `desk` | **an external display**, **a keyboard and a mouse**, **no gamepad**, no remote (IR receiver or CEC) |
| `living_room` | **an HDMI display** (an HDMI connector, or a TMDS limit where the connector type doesn't say), **a gamepad or a remote** (IR or CEC), a remote, HDMI audio linked to a display |

The first matching setup in table order wins; each names its evidence. Desk comes before living room since the scenario captures (25 Dec): an IR receiver alone, which a machine may have without a remote in use, must not turn a desk into a living room. Apps treat it as a default
the user can change (plan, risks).

### 3.5 Picture and sound together (`icecaps_can_play`)

```c
/* ICECAPS_YES 1, ICECAPS_NO 0, ICECAPS_UNKNOWN -1, ICECAPS_ERROR -2 (as AudioCaps' answers) */
int icecaps_can_play(const icecaps_snapshot *snap,
                     const char *audio_id,      /* AudioCaps endpoint */
                     const char *display_id,    /* DisplayCaps endpoint; NULL: the one same_device links to audio_id */
                     const char *audio_path,    /* as ac_can_play */
                     const char *audio_format_json,
                     const char *display_path,  /* as dc_snapshot_can_show; NULL: preferred */
                     const char *content_json,  /* as dc_snapshot_can_show */
                     char **reasons_json);      /* owned: {"audio": …, "display": …} */
```

It calls `ac_can_play` and `dc_snapshot_can_show` on the parts and combines: `no` if either says
no, `yes` if both say yes, else `unknown`; `error` on bad arguments (a part left out, an unknown id).
No linked display for NULL, or a display without a usable path, makes the picture's answer `unknown` (1 Jan 2027, before
1.0.0: it was an error, which an app couldn't tell from a wrong call). `reasons_json` carries each library's own answer and reason. Thin: the
two libraries decide, IceCaps only joins them.

## 4. Fixtures and the gate

- **Unit cases** (`icecaps-rules`): per check, hand-made JSON for every row of its table, each check
  with at least one `unknown` case (plan, Testing).
- **Real hardware** (`tests/scenarios/htpc`, `workstation`): AudioCaps' committed `htpc` capture
  (a TV on HDMI with its audio sink) is read by both AudioCaps and DisplayCaps, since both read the
  same sysfs DRM tree: one machine at one moment, giving a real `matched` same-device link.
  AudioCaps' and DisplayCaps' committed `workstation` captures are the same machine too, but its
  HDMI/DP audio shows no sink, so it gives no pair; it is kept as the real `elsewhere` case
  (an analog default sink). Corrected 25 Dec: the first edition expected matched DP monitors on the
  workstation. Both come from the pinned checkouts, not copied.
- **The scenarios** (the gate): `living-room`, `deck` and `desk` from icesuite-lab, each captured
  with the three libraries' own `capture` commands (pinned versions, redacted) **in one guest at one
  moment**, so connector names and identities agree, while the scenario's devices are present.
  Expected links per scenario in `tests/scenarios/<name>.expected.json`. What the kit's profiles
  lack is expected as `unknown`: the kit's HDMI sinks carry a generic ELD identity (not the display
  EDID's), and its EDIDs have no latency fields, so `same_device` between the TV and its HDMI audio
  and `av_sync` are `unknown` in the living room by design; the parity set's latency vectors and the
  unit cases cover the known paths.
- **Open: where the scenarios are captured.** The scenarios' audio devices (the eARC receiver, the
  Deck's speakers, the USB headset) exist only on icesuite-lab's shared guest
  `lab-icesuite-lab-av` (the IceSuite QEMU); displays, pads and the IR remote can be attached to any
  guest from the `hw` base. Options: (a) icesuite-lab's session plays each scenario on the av guest
  and runs the three capture commands there, then hands over the captures; (b) IceCaps uses the av
  guest itself under labkit's device lock; (c) IceCaps captures in its own `hw`-based guest, without
  the scenarios' audio. Recommended: (a), or (b) if the icesuite-lab session agrees; (c) only as a
  fallback, because without the audio half the Deck and living-room setups can't be told.

## 5. What stays out

No new probing, no applying delays, no new library fields. Wishes for the libraries (for R1) go to
`docs/REFINEMENTS.md`: a virtual node's target endpoint (AudioCaps), the libraries' run-time
versions, the soname scoping from P2, and a shared CEC physical-address field name.

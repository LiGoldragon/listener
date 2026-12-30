# Listener 5.2.1 — continuity prototype

Listener records a microphone to its own Ogg Opus job file, tries the configured speech services in order, then hands the verbatim transcript to the desktop. The Nexus owns capture, durable job state and scheduling, and says typed what happened. What it wants done in the world is an emission: the Translator hears a sound, pastes, copies and notifies for it, and gives back the outcome. The Translator owns text, credentials, HTTP and desktop calls, and every word a person reads. What it keeps itself is which program it calls for each; every other setting is the Nexus's and reaches the Translator inside the emission that needs it. A client says one datom to the Translator, which carries it as Signal to the Nexus and answers with a datom. The audio stays on disk.

## Run it in a place of its own

Build `packages.x86_64-linux.default`. Its `bin` holds the two programs that run, `listener-nexus` and `listener-translator`; `listener-create`, which makes the store before the first start; and `listener`, which says one datom to a socket. The two programs are of one build: nothing checks it.

Both take no argument and read no environment for themselves. They run in one directory, the place, and find there by its name everything they need:

| Name | What it is |
| --- | --- |
| `listener.matrix` | the store of the Nexus; `listener-create` makes it of `configuration.datom`, and does not replace one |
| `programs.signal` | the programs the Translator calls, as they were last set on `tuning` |
| `words.datom` | every word a notice shows |
| `nexus`, `nexus-meta` | the sockets of the Nexus: Signal |
| `translator`, `translator-meta` | the sockets of the Translator: a datom from a client. An emission of the Nexus comes as Signal to `translator` |
| `tuning` | the socket on which the Translator's programs are set |

The directory of the recordings, `AudioDirectory`, is made by hand too, and must be there before a recording begins: a `Begin` that cannot write there is `Refused.Unwritable`.

**The directory is of mode 0700.** Nothing else keeps another user out: a call carries no caller.

```sh
mkdir -m 0700 /example/place /example/place/audio && cd /example/place
cp /example/configuration.datom /example/words.datom .
listener-create
listener-translator &
until test -S translator; do sleep 0.05; done
listener tuning "$(cat /example/programs.datom)"
listener-nexus &
listener translator Begin
```

A socket that is there already is an error, whoever left it, so what starts a program removes that program's own sockets first. The Nexus is started when the Translator listens: it takes up its unfinished jobs at once, and an emission that finds no Translator is `Unsubmitted`, which fails the job. Each can be stopped and started without the other: a recording goes on while the Translator is away. A live hearing the Translator had begun is lost with it, and the next backend of the `Order` hears the recording whole.

As units (not tried):

```ini
# listener-translator.service
[Service]
StateDirectory=listener
StateDirectoryMode=0700
WorkingDirectory=%S/listener
ExecStartPre=/usr/bin/rm -f translator translator-meta tuning
ExecStart=/example/bin/listener-translator
ExecStartPost=/bin/sh -c 'until test -S translator; do sleep 0.05; done; /example/bin/listener tuning "$(cat /example/programs.datom)"'
Restart=always

# listener-nexus.service
[Unit]
Wants=listener-translator.service
After=listener-translator.service
[Service]
StateDirectory=listener
StateDirectoryMode=0700
WorkingDirectory=%S/listener
ExecStartPre=/usr/bin/rm -f nexus nexus-meta
ExecStart=/example/bin/listener-nexus
Restart=always
```

A program that cannot start says why on standard error. For a truncated Matrix, the Nexus names the store, leaves it untouched, sends a desktop notice through the already-tuned Translator, and exits 78 so the supervisor can wait for a restored backup.

## What is said to it

`listener <socket> <datom>` writes one datom to a socket of the place and prints the answer; it is `say` of the translator's repository, and any program that writes to a socket does the same. A stream, `Subscribe` or `Levels`, is answered with a datom on a line each. It is let go when its client goes. It exits 1 when no answer came. What the Translator cannot read is answered with why; what the Nexus did not take, `Unsubmitted`; what it took and did not answer, `Unanswered`. The meta contract is on `translator-meta`: `listener translator-meta Configuration`. For a key of the desktop, a wrapper names the place:

```sh
#!/bin/sh
exec /example/bin/listener /example/place/translator "$1"
```

The Signal contracts are defined in `signal-listener` and `meta-signal-listener`. Another Nexus says its input to `nexus` in Signal, and needs no Translator.

- `Begin` begins a recording when none is recording, and answers `Begun.JobId.<job>`; while a job records it answers `Begun.Unchanged` and shows a notice without changing the recording.
- `End` ends the recording at once and answers `Ended.JobId.<job>`, or `Ended.Unchanged` when nothing records.
- `Levels` is a stream of the microphone's level: `Level.Opened.<n>` is the newest (0 before any recording), `Level.Changed.<n>` follows every level interval while a recording runs, and `Level.Lagged.<n>` stands for those a reader fell behind on. A level is the loudest sample of one interval in thousandths of full scale, 0 to 1000, linear. The interval is `LevelInterval`, the last field of the recording settings, in milliseconds.
- `Subscribe` is a stream of the jobs that are kept and not delivered: `Subscribed.Opened` is all of them, `Subscribed.Changed` is what changed, and `Subscribed.Lagged` is all of them again when a reader fell behind by more than 256 changes. On `translator-meta` it is the same for the settings.

- `JobViews` returns `JobsViewed`, one row per retained job, newest first: id and state, start time (Unix seconds), optional duration (milliseconds), optional text, whether a retry can be requested, optional retry progress, dated current failures, undated legacy failures, and current transcript warnings. An unknown duration is omitted, not reported as zero. Progress for Realtime carries the active backend, phase, audio sent in milliseconds and pieces completed. File hearing reports that it is waiting; it does not count upload bytes.

A streaming backend hears the recording while it is made; a file backend waits for it to end.

### Long recordings

On `translator-meta`, `ReadContinuity` reads the three settings and `SetContinuity.{ None Some.1200 Some.3300 }` is one example that sets them (seconds, in the order shown). New stores and migrated stores have `None` for all three. Settings are taken by the next recording or retry; present values must be positive.

| Setting | Effect |
| --- | --- |
| Piece limit | `None` leaves Realtime audio uncut inside each session. `Some.600` commits at most ten minutes of audio at a time, in sequence. It does not change shorter takes that fit one session, or edit the Opus file. It can reduce a model's long-context errors, but loses context across seams and can split a word. The file backend still sends one whole file. |
| Long notice | `Some` shows one notice if that many seconds elapse while capture is running. It does not stop it. |
| Session length | `Some` opens and waits for a successor before committing and releasing the old connection, then resumes at the next sample. It applies to session age and sent audio duration. Set it below the service's ceiling, with time left for the handshake and final answer. Rotation itself requires a commit even with no optional piece limit; the returned texts are joined in order. |

An unsuccessful Realtime attempt hands no partial text to the desktop. The remaining configured backends can still hear the kept recording in order.

### Suspect text

A matched empty Realtime piece containing nonzero PCM produces an `EmptyPiece` notice. A run of repeated adjacent phrases produces `RepeatedPhrase`. The original words still go to the chosen destination; the job remains Failed and retryable instead of counting as Delivered. If there are no words, there is nothing to paste or copy. A successful clean retry clears the current warning; it does not clear the history of backend failures.

`SetRepeatLimit.Some.{ 6 12 }` on `translator-meta` is an example override: at least six consecutive copies of a phrase of at most twelve words, compared without case or punctuation. These are two settings, not a speech-quality guarantee. `ReadRepeatLimit` reads the override. `SetRepeatLimit.None` restores the policy in the last field of `words.datom`, read on the next hearing. The default is in that file, not in the detection code.

The store is a Matrix (matrix-engine, kernel schema 2): one record, `Record`, under the key `state`, in format 9 (schema `listener-state-v9`). Formats 5 (1.6.0), 6 (1.9.0), 7 and 8 upgrade directly on open. An unreadable store is refused, not initialized. [Upgrades](UPGRADES.md) describes what carries over. Kept audio is `<AudioDirectory>/<JobId>.opus`. Audio and text age out independently.

## The programs

Which program the Translator calls is no setting of the Nexus and is in no emission. The programs are the Translator's own. They are set whole on the socket `tuning` while it runs, `listener tuning "$(cat programs.datom)"`, and it keeps them in `programs.signal`. There are four, each with the words it always takes, and each `None` when there is none: Paste, Copy, Notify and Key.

```datom
{ Some.{ /example/listener-paste [ --chord ctrl+v --settle 200 ] }
  Some.{ /example/wl-copy [] }
  Some.{ /example/notify-send [ -a Listener -- ] }
  Some.{ /example/gopass [ show -o ] } }
```

A program that needs a variable is `{ /usr/bin/env [ NAME=value program ] }`. The tuning socket answers with what is now held. They are read at each call, so a change is taken by the next one; until they are set, each call ends as `Untuned`.

## Positional configuration

The initial configuration is the `Configuration` from `listener-library` at the runtime's Cargo pin. The immutable ordinary and meta Signal declarations come from the pinned `signal-listener` and `meta-signal-listener` crates. This example uses a private Pulse fixture, one loopback HTTP fixture; set paths and the source to your fixture's values.

```datom
{
  [ { fixture OpenAiTranscription http://127.0.0.1:8123 fixture-model fixture-key en «Transcribe all words exactly as heard.» 20 } ]
  [ fixture ]
  Pasted Copied AsRecorded Forever Forever [ Listener ] 32 SourceName.fixture.monitor 50
  /example/place/audio
  5 2 5
  { AudioServerAddress.unix:/example/runtime/pulse.sock Listener 48000 Mono
    3840 15360 8 TwentyMilliseconds Voice Variable 5 Voice Automatic
    Disabled Disabled 0 2 SyncEachPage Interrupt 50 }
}
```

The recording settings above, in order, are Pulse server and application name, sample rate and channels, capture fragment and buffer bytes, pending PCM frames, Opus frame duration, application, bitrate control, complexity, signal, bandwidth, discontinuous transmission, forward error correction, expected loss percentage, packets per page, durability, and gap handling, and the level interval in milliseconds. A level interval that is not positive is refused as an invalid value. The three numbers before them are, in seconds, the `Stall` (how long a recording may stand still before a streaming backend gives it up), the `StartDeadline` (in which the microphone begins) and the `DesktopDeadline`. A relative `AudioDirectory` is taken from the place.

## The words

Every word a notification shows is in one datom file, `words.datom` in the place; the Nexus knows nothing of it. `crates/listener-emission/words.datom` is that file, and `crates/listener-emission/logos/words.logos` its type. It holds for each thing that can happen a title and a whole sentence: a backend that gave no text, a paste and a copy that failed and a recording that was interrupted each have one sentence for each cause. What happened is a row of names, as `KeyUnsupplied.FailedTool`, and is told by the first of them that has a sentence. `{backend}` stands for the backend's name, and `{detail}` for what the backend, the program or the system said. The file is read again for each notification, so a change to it is said by the next one. A Translator that cannot read it does not start.

Set backends and their order separately with `Configure.Backend.{ ... }` and `Configure.Order.[ ... ]` on `translator-meta`. Terms use `Configure.Term.<term>` and `Configure.RemoveTerm.<term>` with the term in the payload. `Configure.Delivery.Pasted`, `Copied` and `Kept` select delivery. `Configure.Source.SourceName.fixture.monitor` selects a named Pulse source. Configure the companion `RecordingSettings.PulseServer` for the fixture's own daemon.

A setting is read when it is used: a change is taken by the recording that begins next, by the hearing
that begins next, and by the next text that is handed. A job keeps two of its own, the delivery and the
sequence it was begun with: `AsRecorded` waits for the earlier unfinished jobs; `AsReady` is handed as soon
as it is ready and nothing else is being handed. The `Order` is taken as it is given; a `Begin` is
`Refused.UnknownBackend.<name>` while it names a backend that is not there.

## External boundaries

Each program is called with its own words first. The key program is then given the backend's secret entry, and prints the key. The notify program is given the title and the sentence as they are; a desktop that reads markup reads it in them. One that fails is a line on the Translator's standard error. The paste and the copy programs are given nothing more; they read the exact text from standard input.

How a call ended is answered by its name: `Untuned`, `Unstarted.NotFound`, `Stopped.TimedOut`, `TextNotTakenWhole` when it ended well and had not read the whole text, `ProcessSignal.Kill`, or its exit, `FailedTool.{ <exit code> <standard error> }`. `Recall`, `RecallJob` and `Retranscribe` answer with it, as in `Recalled.{ «the text» NotPasted.PasteCallEnd.PasteExit.FailedTool.{ 5 «the focus moved» } }`.

OpenAI transcription posts multipart audio, model, language, prompt and `response_format=json` to `/v1/audio/transcriptions`, with bearer authentication. The configured service address is the base, and the instruction is the prompt; the terms go to the live service alone. HTTPS is required outside literal loopback. Redirects are not followed.

### OpenAI Realtime

```datom
Configure.Backend.{ realtime OpenAiRealtimeTranscription.{ 24000 100 } wss://api.openai.com/v1/realtime?intent=transcription gpt-live-transcribe openai/api-key en «Write what I say, including every hesitation and restart.» 30 }
Configure.Order.[ realtime fixture ]
```

The two protocol values are the service's sample rate in Hz and the length of a chunk in milliseconds. A recording that is shorter than the service takes is refused by it, and the next backend hears it. The rate is one that Opus decodes to: 8000, 12000, 16000, 24000 or 48000.

The translator reads the kept Opus file while the recorder writes it, decodes it at the service's rate and sends it over one connection, as one piece: one commit when the recording has ended, and one text. A recording is not cut, no connection is opened again, and no partial text is shown. A backend that fails, fails for the whole recording: the next backend of the `Order` hears it whole.

A recording that has not ended and does not grow for the `Stall` fails its try with `StreamStalled`. A service that has not given the text within the backend's timeout, counted from the end of the recording, fails it with `DeadlineReached`.

`Cancel` ends the recording and keeps it; what a streaming service still answers is not used. `Retranscribe.<job>` hears a settled job again from its kept audio, by the `Order` as it is now, and hands the text by the configured `RetranscriptionDelivery`, not by the delivery it was recorded with. It answers when the job settles: `Retranscribed.Handed.{ text Copied }`, or `Retranscribed.Untranscribed.[ { backend Failure.… } ]` with each backend's failure, `Failure.NothingHeard` when a backend answered with no words.

A desktop call ends by its deadline. `DesktopDeadline` is carried in each paste, copy and notification the Nexus sends, and the Translator bounds the call by it: a program that has not ended is killed, with everything it started (it runs in a process group of its own), `Stopped.TimedOut`; so is one that writes more than 7 MiB, `Stopped.OutputTooLarge`. A text that was not pasted is said and kept; it is not copied in its place, and not pasted again: `Recall` does either. What a program leaves running when it ends, as `wl-copy` does, is left running.

For the service's expected session and event fields see the [OpenAI Realtime transcription guide](https://developers.openai.com/api/docs/guides/realtime-transcription).

## Recovery

At its start the Nexus hears the retained Recording and Transcribing jobs again. An interrupted recording is heard as it was left: its file has no end page, and what the last page of it had not taken is not there. Unfinished attempts may recur. A persisted outstanding delivery claim is settled as Kept then: the desktop effect may already have happened. It is never replayed automatically; Recall is explicit. No job left unfinished at a stop is pasted at a start: its text is handed by the configured `RetranscriptionDelivery`. A store that cannot be written ends the Nexus with the storage's own error. When several jobs are already Waiting behind an occupied claim, they drain in recording order even under AsReady; AsReady can claim an idle handoff without waiting for an earlier transcription.

## Desktop paste under Niri

`listener-paste` is a paste program for Niri (Wayland). Listener runs it with the words it is tuned with and the
transcript on standard input. It copies the transcript to the clipboard byte for byte (`wl-copy`), waits, and sends
the paste chord to the focused window with `dotool`. Exit 0 means the chord was sent, 2 is a refused argument, 3
that no window is focused, 4 that Niri did not answer, and 5 that the focus moved before the chord; on 3, 4 and 5
the text is on the clipboard.

`dotool` sends key positions through a `/dev/uinput` device, read with the seat's own keymap. It needs write access
to `/dev/uinput` (the `uinput` group), and its keys are positions of its own layout unless `DOTOOL_XKB_LAYOUT` names
the seat's.

Every choice is an argument; nothing has a default:

- `--chord CHORD` — the paste chord, modifiers and a key joined by `+`, e.g. `ctrl+v`.
- `--chord-for APP_ID=CHORD` (repeatable) — the chord for one application, e.g.
  `foot=ctrl+shift+v` (terminals paste with ctrl+shift+v).
- `--settle MILLISECONDS` — wait between the clipboard and the chord, in which the compositor takes
  dotool's new device; may be 0. The chord is chosen for the window focused when the text arrives; after
  the settle the focus is asked again, and if another window has it nothing is sent (exit 5). This narrows
  the race and does not close it: the chord is not bound to a window.

Tuned as the paste program, with the seat's keyboard layout for `dotool`:

```datom
Some.{ /usr/bin/env [ DOTOOL_XKB_LAYOUT=us /example/listener-paste
  --chord ctrl+v --chord-for foot=ctrl+shift+v --settle 200 ] }
```

The chord goes to whatever window is focused when the transcript arrives, which
can differ from the window that was focused when the recording began (transcription
takes seconds). This is focus-following injection, chosen for Niri as text into the focused
application (IDEAS.md): it is a configured choice, never the default. The
clipboard is always set first. It needs the
environment of the translator service to carry WAYLAND_DISPLAY, XDG_RUNTIME_DIR and
NIRI_SOCKET.

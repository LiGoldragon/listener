# Listener 3.0.0

Listener records a microphone to its own Ogg Opus job file, tries the configured speech services in order, then hands the verbatim transcript to the desktop. The Nexus owns capture, durable job state and scheduling, and says typed what happened. What it wants done in the world is an emission: the Translator hears a sound, pastes, copies and notifies for it, and gives back the outcome. The Translator owns text, credentials, HTTP and desktop calls, and every word a person reads. What it keeps itself is which program it calls for each; every other setting is the Nexus's and reaches the Translator inside the emission that needs it. The clients speak text to the Translator. It carries each call, with its caller, as typed Signal to the Nexus. The audio stays on disk.

## Run an isolated place

Build `packages.x86_64-linux.default`. Its `bin` directory contains `listener-pair`, `listener-nexus`, `listener-nexus-engine`, `listener-translator`, `listener-compile`, `listener` and `listener-meta`. The Nexus, Translator, CLIs and outside wire clients are one release cohort: do not mix peers of different releases. UPGRADES.md says what each release changed.

The Nexus and the Translator are started together by `listener-pair`, the shared pair launcher:

```sh
listener-pair '<Place>' <nexus-executable> <translator-executable> \
  <frame-deadline-ms> <frame-capacity-bytes> <retry-delay-ms> <text-node-limit> <text-depth-limit>
```

The launcher makes the place's directories, starts both executables with no argument, and writes each its bootstrap on standard input. It stops both when either ends, and when it is told to end by SIGTERM or SIGINT.

- `Place` is `{ name absoluteRuntime absoluteState }`. It is the place of the Nexus and of the Translator. For the clients to reach it, use `$XDG_RUNTIME_DIR/nexus/name` as its runtime directory.
- The frame deadline, the frame capacity and the retry delay are the admission both processes serve within.
- The text node limit and the text depth limit bound the text the Translator reads: every ordinary and meta datom a client sends. The d827 Nexuses use `70000 8388608 25 1048576 64` for the five integers.
- `<nexus-executable>` takes no argument, so it is a wrapper that runs `listener-nexus` with its startup datom. Name `listener-nexus` by its path: it starts `listener-nexus-engine` from the directory it is in, and the engine reads the bootstrap from the standard input the wrapper leaves alone. `listener-nexus` replaces itself with the engine, so a wrapper that `exec`s it makes the launched PID the engine's.
- `<translator-executable>` takes no argument, so it is a wrapper that `exec`s `listener-translator` with the file of its words.

The startup datom of `listener-nexus` is one of:

- `Create.{ <publication-capacity> <configuration> }` creates a fresh store and starts serving. It refuses to replace an existing store.
- `Open.<publication-capacity>` serves an existing store with its persisted configuration.

A launch that cannot start prints what stopped it on standard error and exits 1.

The publication capacity is a positive in-memory backlog setting, independent of the store. The place is the pair's place; the startup datom names none. A wrapper that is started again after a stop uses `Open`.

```sh
#!/bin/sh
# /example/listener-nexus-open
exec /example/listener/bin/listener-nexus 'Open.256'
```

```sh
#!/bin/sh
# /example/listener-translator-words
exec /example/listener/bin/listener-translator /example/words.datom
```

The pair is started in its state directory, where the programs are:

```sh
cd /home/user/.local/state/nexus/main
rm -f tuning
listener-pair '{ main /run/user/1000/nexus/main /home/user/.local/state/nexus/main }' \
  /example/listener-nexus-open /example/listener-translator-words \
  70000 8388608 25 1048576 64
```

Four sockets are made in the runtime directory: `listener.sock` and `listener-meta.sock` are the Nexus's; `listener-translator.sock` and `listener-meta-translator.sock` are the Translator's. The Nexus sends its emissions to `listener-translator.sock`, where the clients' ordinary text is also served. There is no emission socket of its own.

## The programs

Which program the Translator calls is no setting of the Nexus and is in no emission. The programs are the Translator's own, in the directory it runs in: `programs.signal`, made once from `programs.datom` before the first start by `listener-compile`, and set whole on the socket `tuning` while it runs. There are four, each with the words it always takes, and each `None` when there is none: Paste, Copy, Notify and Key.

```datom
{ Some.{ /example/listener-paste [ --mode paste --injector dotool --chord ctrl+v --settle 200 ] }
  Some.{ /example/wl-copy [] }
  Some.{ /example/notify-send [ -a Listener -- ] }
  Some.{ /example/gopass [ show -o ] } }
```

A program that needs a variable is `{ /usr/bin/env [ NAME=value program ] }`. The tuning socket answers with what is now held. They are read at each call, so a change is taken by the next one. The Translator does not start without `programs.signal`, nor beside a `tuning` socket another one left: what starts the pair removes it first.

The clients `listener` and `listener-meta` take exactly one datom and send it to the Translator's ordinary or meta socket. They print each answer on a line of its own. They find the place in `${XDG_CONFIG_HOME:-$HOME/.config}/nexus/listener.datom`, which holds `{ name }`, and read `XDG_CONFIG_HOME`, `XDG_RUNTIME_DIR`, `XDG_STATE_HOME` and `HOME` to resolve it. Given no datom or more than one, a client prints a usage line and exits 2; it does not print a schema. A missing, unreadable or invalid configuration file is printed as a datom naming the file, and the exit is 2. A failure the Translator answers, or a broken connection, exits 1. A call the Nexus refuses before its contract is answered as a typed refusal, `ForeignCaller.<user id>` or `Ownerless`, which the Translator hands on as its datom. The Signal contracts are the Ethos sources of `signal-listener`, `meta-signal-listener` and `listener-wire`.

A call carries its caller, the user the Translator saw on its socket. The Nexus answers a call only when its caller is the user the Nexus runs as.

- `listener 'Begin'` begins a recording when none is recording, and answers `Begun.JobId.<job>`; while a job records it answers `Begun.Unchanged` and changes nothing. `listener 'End'` releases the recording job immediately and answers `Ended.JobId.<job>`, the job being heard as before, or answers `Ended.Unchanged` when nothing is recording. `BeginCustom.Options` begins like `Begin`, with the delivery and the backends it names for this job, and answers `CustomBegun`. A streaming backend hears the recording while it is made; a file backend waits for it to end. `listener 'Levels'` opens a stream of the microphone's level: `Level.Opened.<n>` carries the newest level (0 before any recording), `Level.Changed.<n>` follows every level interval while a capture runs, and `Level.Lagged.<n>` replaces the view after a reader fell behind. A level is the loudest sample of one interval in thousandths of full scale, 0 to 1000, linear. The interval is `LevelInterval`, the last field of the recording settings, in milliseconds. `listener 'Subscribe'` opens on the retained non-Delivered jobs. `Subscribed.Changed` updates that view; `Subscribed.Lagged` replaces it with a full snapshot. The meta subscription follows the same framing for settings. The one public socket carries both streams.

Memory is the Matrix `<State>/listener.matrix` (matrix-engine, kernel schema 2): one record, `Record`, under the key `state`, in format 7 (schema `listener-state-v7`). A record of format 6, which Listener 1.8 and 1.9 wrote, is upgraded on open; UPGRADES.md says what of it goes. An older store is opened once by Listener 1.9 first. Kept audio is `<AudioDirectory>/<JobId>.opus`. Audio and text age out independently. Existing stores from the legacy Listener are outside this format.

## Positional configuration

The initial configuration is the `Configuration` from `listener-library` at the runtime's Cargo pin. The immutable ordinary and meta Signal declarations come from the pinned `signal-listener` and `meta-signal-listener` crates. This example uses a private Pulse fixture, one loopback HTTP fixture; set paths and the source to your fixture's values.

```datom
{
  [ { fixture OpenAiTranscription http://127.0.0.1:8123 fixture-model fixture-key en «Transcribe all words exactly as heard.» 20 } ]
  [ fixture ]
  Pasted Copied AsRecorded Forever Forever [ Listener ] 32 SourceName.fixture.monitor 50
  /example/state/audio
  5 2 5
  { AudioServerAddress.unix:/example/runtime/pulse.sock Listener 48000 Mono
    3840 15360 8 TwentyMilliseconds Voice Variable 5 Voice Automatic
    Disabled Disabled 0 2 SyncEachPage Interrupt 50 }
}
```

The recording settings above, in order, are Pulse server and application name, sample rate and channels, capture fragment and buffer bytes, pending PCM frames, Opus frame duration, application, bitrate control, complexity, signal, bandwidth, discontinuous transmission, forward error correction, expected loss percentage, packets per page, durability, and gap handling, and the level interval in milliseconds. A level interval that is not positive is refused as an invalid value. The three numbers before them are, in seconds, the `Stall` (how long a recording may stand still before a streaming backend gives it up), the `StartDeadline` (in which the microphone begins) and the `DesktopDeadline`.

## The words

Every word a notification shows is in one datom file, which the Translator is started with; the Nexus knows nothing of it. `crates/listener-emission/words.datom` is that file, and `crates/listener-emission/ethos/words.ethos` its type. It holds for each thing that can happen a title and a whole sentence: a backend that gave no text, a paste and a copy that failed and a recording that was interrupted each have one sentence for each cause. What happened is a row of names, as `KeyUnsupplied.FailedTool`, and is told by the first of them that has a sentence. `{backend}` stands for the backend's name, and `{detail}` for what the backend, the program or the system said. The file is read again for each notification, so a change to it is said by the next one. A Translator that cannot read it does not start.

Set backends and their order separately using `listener-meta 'Configure.Backend.{ ... }'` and `listener-meta 'Configure.Order.[ ... ]'`. Terms use `Configure.Term.<term>` and `Configure.RemoveTerm.<term>` with the term in the payload. `Configure.Delivery.Pasted`, `Copied` and `Kept` select delivery. `Configure.Source.SourceName.fixture.monitor` selects a named Pulse source. Configure the companion `RecordingSettings.PulseServer` for the fixture's own daemon.

A setting is read when it is used: a change is taken by the recording that begins next, by the hearing
that begins next, and by the next text that is handed. A job keeps two of its own, the delivery and the
sequence it was begun with: `AsRecorded` waits for the earlier unfinished jobs; `AsReady` is handed as soon
as it is ready and nothing else is being handed. A backend that the `Order` names cannot be removed.

## External boundaries

Each program is called with its own words first. The key program is then given the backend's secret entry, and prints the key. The notify program is given the title and the sentence, the sentence escaped for a desktop that reads markup. The paste and the copy programs are given nothing more; they read the exact text from standard input.

How a call ended is answered by its name: `Untuned`, `Unstarted.NotFound`, `Stopped.TimedOut`, `TextNotTakenWhole` when it ended well and had not read the whole text, `ProcessSignal.Kill`, or its exit: `PasteExit.NoFocusedWindow`, or `FailedTool.{ <exit code> <standard error> }`. `Recall`, `RecallJob` and `Retranscribe` answer with it, as in `Recalled.{ «the text» NotPasted.PasteCallEnd.PasteExit.FocusMoved }`.

OpenAI transcription posts multipart audio, model, language, prompt and `response_format=json` to `/v1/audio/transcriptions`, with bearer authentication. The configured service address is the base, and language, instruction and terms shape the request. HTTPS is required outside literal loopback. Redirects are not followed.

### OpenAI Realtime

```datom
Configure.Backend.{ realtime OpenAiRealtimeTranscription.{ 24000 100 100 } wss://api.openai.com/v1/realtime?intent=transcription gpt-live-transcribe openai/api-key en «Write what I say, including every hesitation and restart.» 30 }
Configure.Order.[ realtime fixture ]
```

The three protocol values are the service's sample rate in Hz, the length of a chunk in milliseconds, and the shortest sound the service takes, in milliseconds (0 for none): a shorter recording is filled up with silence. The rate is one that Opus decodes to: 8000, 12000, 16000, 24000 or 48000.

The translator reads the kept Opus file while the recorder writes it, decodes it at the service's rate and sends it over one connection, as one piece: one commit when the recording has ended, and one text. A recording is not cut, no connection is opened again, and no partial text is shown. A backend that fails, fails for the whole recording: the next backend of the `Order` hears it whole.

A recording that has not ended and does not grow for the `Stall` fails its try with `StreamStalled`. A service that has not given the text within the backend's timeout, counted from the end of the recording, fails it with `DeadlineReached`.

`Cancel` ends the recording and keeps it; what a streaming service still answers is not used. `Retranscribe.<job>` hears a settled job again from its kept audio, by the `Order` as it is now, and hands the text by the configured `RetranscriptionDelivery`, not by the delivery it was recorded with. It answers when the job settles: `Retranscribed.Handed.{ text Copied }`, or `Retranscribed.Untranscribed.[ { backend Failure.… } ]` with each backend's failure, `Failure.NothingHeard` when a backend answered with no words.

A desktop call ends by its deadline. `DesktopDeadline` is carried in each paste, copy and notification the Nexus sends, and the Translator bounds the call by it: a program that has not ended is killed, with everything it started (it runs in a process group of its own), `Stopped.TimedOut`; so is one that writes more than 8 MiB, `Stopped.OutputTooLarge`. A text that was not pasted is said and kept; it is not copied in its place, and not pasted again: `Recall` does either. What a program leaves running when it ends, as `wl-copy` does, is left running.

For the service's expected session and event fields see the [OpenAI Realtime transcription guide](https://developers.openai.com/api/docs/guides/realtime-transcription).

## Recovery

Open repairs the tail of an interrupted Ogg recording through the last complete sound page and re-hears retained Recording and Transcribing jobs. Unfinished attempts may recur. A persisted outstanding delivery claim is atomically settled as Kept on open: the desktop effect may already have happened. It is never replayed automatically; Recall is explicit. No job left unfinished at a stop is pasted at a start: its text is handed by the configured `RetranscriptionDelivery`. A store that cannot be written ends the Nexus with the storage's own error. When several jobs are already Waiting behind an occupied claim, they drain in recording order even under AsReady; AsReady can claim an idle handoff without waiting for an earlier transcription.

## Desktop paste under Niri

`listener-paste` is a paste program for Niri (Wayland). Listener runs it with the
words it is tuned with and the transcript on standard input. It copies the transcript to the clipboard byte for byte (`wl-copy`),
then asks Niri for the focused window's app id and sends a paste chord with the
configured injector. Exit 0 means the chord was sent; exit 3 means no
window is focused, exit 4 that Niri's answer, as jq reads it, was not one value,
`null` or a window whose id jq spells in decimal digits alone (at most twenty)
and whose app id is a string with no control character, and exit 5 that the
focus moved before the chord (the text is on the clipboard already); exit 2
is a refused argument, checked before the clipboard is touched. The check of
Niri's answer is of jq's reading: jq takes a few spellings JSON forbids (a
leading plus, a leading zero, a bare trailing point) for the plain number, so an
id so spelled passes as that number.

Every choice is an argument; nothing has a default:

- `--mode paste|type` — `paste`: clipboard then chord. `type`: `wtype -` types
  the text into the focused window, the clipboard is untouched; a newline is
  typed as Return, which submits many single-line fields and chat boxes, and
  typing takes time in proportion to the length (about 4 ms a character was
  measured), so mind the `DesktopDeadline`.
- `--injector wtype|dotool` — how the keys are sent. `wtype` uses Wayland's
  virtual keyboard with a keymap of its own; it was proven in a real Niri 26.04
  (nested, headless), but in one run a window focused after an earlier wtype run
  decoded the chord with the wrong keymap (Escape instead of `v`). `dotool` sends
  key positions through a `/dev/uinput` device, read with the seat's own keymap,
  the way Wispr Flow's helper pastes; it needs write access to `/dev/uinput`
  (the `uinput` group), keys are positions of dotool's layout unless
  `DOTOOL_XKB_LAYOUT` names the seat's, and it cannot type text (`--mode type`
  needs `wtype`). `--settle` then also covers the moment the compositor takes
  dotool's new device.
- `--chord CHORD` (paste mode) — the default paste chord, modifiers and a key
  joined by `+`, e.g. `ctrl+v`.
- `--chord-for APP_ID=CHORD` (repeatable) — the chord for one application, e.g.
  `foot=ctrl+shift+v` (terminals paste with ctrl+shift+v).
- `--settle MILLISECONDS` (paste mode) — wait between the clipboard and the chord; may be 0,
  read as decimal digits (`008` is eight milliseconds). The chord is chosen for
  the window focused when the text arrives; after the settle the focus is asked
  again, just before the chord, and if another window has it nothing is sent
  (exit 5). This narrows the race and does not close it: the chord is not bound
  to a window.

Tuned as the paste program, with the seat's keyboard layout for `dotool`:

```datom
Some.{ /usr/bin/env [ DOTOOL_XKB_LAYOUT=us /example/listener-paste --mode paste --injector dotool
  --chord ctrl+v --chord-for foot=ctrl+shift+v --settle 200 ] }
```

The chord goes to whatever window is focused when the transcript arrives, which
can differ from the window that was focused when the recording began (transcription
takes seconds). This is focus-following injection, chosen for Niri as text into the focused
application (IDEAS.md): it is a configured choice, never the default. The
clipboard is always set first. It needs the
environment of the translator service to carry WAYLAND_DISPLAY, XDG_RUNTIME_DIR and
NIRI_SOCKET.

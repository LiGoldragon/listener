# Listener 1.4.0

Listener records a microphone to its own Ogg Opus job file, tries the configured speech services in order, then hands the verbatim transcript to the desktop. The Nexus owns capture, durable job state and scheduling. The Translator owns text, credentials, HTTP and desktop calls, and keeps no settings: every setting is the Nexus's and reaches the Translator inside the emission that needs it. The clients speak text to the Translator. It carries each call, with its caller, as typed Signal to the Nexus. The audio stays on disk.

## Run an isolated place

Build `packages.x86_64-linux.default`. Its `bin` directory contains `listener-pair`, `listener-nexus`, `listener-nexus-engine`, `listener-translator`, `listener` and `listener-meta`. The Nexus, Translator, CLIs and outside wire clients are one release cohort: the emission, the call answers and the stored format changed in 1.3.0, the public and meta greetings changed in 1.2.5 and again in 1.3.1 (they now compose the typed Failure and Wording), and the emission changed again in 1.3.2 (the desktop deadline); do not mix peers of different releases. The 1.4.0 revision is the Listener proposal 2.2.0 in code: the ordinary contract begins and ends a recording by `Begin`, `BeginCustom` and `End` instead of `Toggle` and `ToggleCustom`, and `Levels` streams the microphone's level; the stored format changed again (format 3), and the public and meta greetings change with the new digests. See UPGRADES.md, 1.4.0. The deployment hold of 1.2.0 was kept through 1.3.5 by its audits and is lifted by 1.3.6, whose withdrawal audit yaxr passed. A paste past its desktop deadline is killed (1.3.2). A Cancel ends the live session wherever it stands, the opening among them, as soon as the kernel reports the stream erased: within about a tenth of a second in the rig, whatever the chunk (1.3.4). See UPGRADES.md, 1.3.2 to 1.3.7. A direct client of the emission makes a job's live stream before it sends the Listen, as the Nexus does: since 1.3.3 a Listen whose stream is missing has been withdrawn and answers `LiveAudioUnreadable`, and since 1.3.5 so has one whose stream's directory is missing; since 1.3.6 such a Listen makes no credential call and no connection.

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
- `<translator-executable>` is `listener-translator`. It takes no argument.

The startup datom of `listener-nexus` is one of:

- `Create.{ <publication-capacity> <configuration> }` creates a fresh store and starts serving. It refuses to replace an existing store, a Listener 1.1.0 store included.
- `Open.<publication-capacity>` serves an existing store with its persisted configuration.

A launch that cannot start prints what stopped it on standard error as a `StartFailure` datom (`listener-place`'s `startup.ethos`: an unreadable or invalid startup, an unreadable bootstrap, an invalid admission, a runtime directory another user owns, a store refused with its error as detail, an unobservable translator, a runtime directory lost while waiting for it, or another I/O failure with the system's words) and exits 1.

The publication capacity is a positive in-memory backlog setting, independent of the store. The place is the pair's place; the startup datom names none. A wrapper that is started again after a stop uses `Open`.

```sh
#!/bin/sh
# /example/listener-nexus-open
exec /example/listener/bin/listener-nexus 'Open.256'
```

```sh
listener-pair '{ main /run/user/1000/nexus/main /home/user/.local/state/nexus/main }' \
  /example/listener-nexus-open /example/listener/bin/listener-translator \
  70000 8388608 25 1048576 64
```

Four sockets are made in the runtime directory: `listener.sock` and `listener-meta.sock` are the Nexus's; `listener-translator.sock` and `listener-meta-translator.sock` are the Translator's. The Nexus sends its emissions to `listener-translator.sock`, where the clients' ordinary text is also served. There is no emission socket of its own.

The clients `listener` and `listener-meta` take exactly one datom and send it to the Translator's ordinary or meta socket. They print each answer on a line of its own. They find the place in `${XDG_CONFIG_HOME:-$HOME/.config}/nexus/listener.datom`, which holds `{ name }`, and read `XDG_CONFIG_HOME`, `XDG_RUNTIME_DIR`, `XDG_STATE_HOME` and `HOME` to resolve it. Given no datom or more than one, a client prints a usage line and exits 2; it does not print a schema. A missing, unreadable or invalid configuration file is printed as a datom naming the file, and the exit is 2. A failure the Translator answers, or a broken connection, exits 1. A call the Nexus refuses before its contract is answered as a typed refusal, `ForeignCaller.<user id>` or `Ownerless`, which the Translator hands on as its datom. The Signal contracts are the Ethos sources of `signal-listener`, `meta-signal-listener` and `listener-wire`.

A call carries its caller, the user the Translator saw on its socket. The Nexus answers a call only when its caller is the user the Nexus runs as.

- `listener 'Begin'` begins a recording when none is recording, and answers `Begun.Began.<job>`; while a job records it answers `Begun.Unchanged` and changes nothing. `listener 'End'` releases the recording job immediately and answers `Ended.Ended.<job>`, the job being heard as before, or answers `Ended.Unchanged` when nothing is recording. `BeginCustom.Options` begins like `Begin`, with the delivery and the backends it names for this job, and answers `CustomBegun`. A stream-capable job starts hearing as soon as its microphone is taken; a file-only job waits for its Opus file to close. `listener 'Levels'` opens a stream of the microphone's level: `Level.Opened.<n>` carries the newest level (0 before any recording), `Level.Changed.<n>` follows every level interval while a capture runs, and `Level.Lagged.<n>` replaces the view after a reader fell behind. A level is the loudest sample of one interval in thousandths of full scale, 0 to 1000, linear. The interval is `LevelInterval`, the last field of the recording settings, in milliseconds. `listener 'Subscribe'` opens on the retained non-Delivered jobs. `Subscribed.Changed` updates that view; `Subscribed.Lagged` replaces it with a full snapshot. The meta subscription follows the same framing for settings. The one public socket carries both streams.

Memory is the Matrix `<State>/listener.matrix` (matrix-engine, kernel schema 2): one record, `Record`, under the key `state`, in format 5 (schema `listener-state-v5`). A record written by Listener 1.5.x (format 4, schema `listener-state-v4`) is upgraded on open, with the frozen 1.5 types in `crates/listener-memory/ethos/previous-1-5.ethos`. A record written by Listener 1.4.x (format 3, schema `listener-state-v3`) is upgraded on open: it is read with the frozen 1.4 types, declared in `crates/listener-memory/ethos/previous-1-4.ethos`, every job and setting kept, the stored `Delivery` among them, and the configuration given the retranscription delivery from `crates/listener-memory/upgrade/retranscription-1.5.datom` (`Copied`) and the words for nothing heard from `crates/listener-memory/upgrade/nothing-heard-1.5.datom`. The older records below reach format 5 through the 1.4 types, taking the same two values. A record written by Listener 1.3.x (format 2, schema `listener-state-v2`) is upgraded on open: it is read with the frozen 1.3 types, declared in `crates/listener-memory/ethos/previous-1-3.ethos`, and every job and setting is kept, each `RecordingSettings`, the configuration's and each job's, taking the level interval from `crates/listener-memory/upgrade/level-1.4.datom`, which holds 50 (milliseconds). A record written by Listener 1.2.x (format 1, schema `listener-state-v1`) is upgraded on open by its own edge, not through the 1.3 types: it is read with the frozen 1.2 types, every job and setting kept, each failure kept as prose becoming `Described`, the configuration given the words 1.2.0 showed, frozen in `crates/listener-memory/upgrade/wording-1.2.datom`, and the same level interval. The open reads the stored schema hash to pick the edge. A file that cannot be read refuses the upgrade as `LevelUnreadable`, and the store stands as it was. A store written by Listener 1.1.0, `<State>/listener.memory`, is upgraded when the Matrix is first opened: the engine copies the file, the row `state` of its table `listener` is read with the 1.1.0 types, carried through the 1.2 types the same way, with the same level interval, and asserted once as the record, and from then on the record is the truth. The 1.1.0 file is left as it was. A store of schema 1 (1.0.x) must be opened by 1.1.0 first. Kept audio is `<AudioDirectory>/<JobId>.opus`. Audio and text age out independently. Existing stores from the legacy Listener are outside this format.

## Positional configuration

The initial configuration is the `Configuration` from `listener-library` at the runtime's Cargo pin. The immutable ordinary and meta Signal declarations come from the pinned `signal-listener` and `meta-signal-listener` crates. This example uses a private Pulse fixture, one loopback HTTP fixture and dummy credential and desktop programs; set paths and the source to your fixture's values.

```datom
{
  [ { fixture OpenAiTranscription http://127.0.0.1:8123 fixture-model fixture-key en «Transcribe all words exactly as heard.» 20 } ]
  [ fixture ]
  Pasted Copied AsRecorded Forever Forever [ Listener ] 32 Named.fixture.monitor 50
  /example/paste /example/copy /example/read-key /example/state/audio
  /example/state/live { -50 600 30 « » } 5 3 2 5
  { 65536 32 }
  { Named.«unix:/example/runtime/pulse.sock» Listener 48000 Mono
    3840 15360 8 TwentyMilliseconds Voice Variable 5 Voice Automatic
    Disabled Disabled 0 2 SyncEachPage Interrupt 50 }
  <Wording>
}
```

`{ 65536 32 }` is the `TextBudget`, `{ NodeLimit DepthLimit }`. The Nexus keeps it, answers it and refuses a limit that is not positive; it bounds nothing. The Translator reads text within the limits of its bootstrap, the last two integers of the `listener-pair` line.

`<Wording>` stands for a whole `Wording`, the configuration's last field; the words 1.2.0 showed are `crates/listener-memory/upgrade/wording-1.2.datom`, which can be copied there with the phrase in `crates/listener-memory/upgrade/nothing-heard-1.5.datom` added at the end of its failure wording.

The recording settings above, in order, are Pulse server and application name, sample rate and channels, capture fragment and buffer bytes, pending PCM frames, Opus frame duration, application, bitrate control, complexity, signal, bandwidth, discontinuous transmission, forward error correction, expected loss percentage, packets per page, durability, and gap handling, and the level interval in milliseconds. A level interval that is not positive is refused as an invalid value.

## The words

Every word a notification shows is the Nexus's `Wording`:

```datom
{ «Listener»
  { { [ Said.«Transcription attempt failed» ] [ BackendSlot Said.«: » FailureSlot ] }
    … }
  { [ Said.«Could not start the desktop program: » DetailSlot ] … [ Said.«No speech was heard in the audio.» ] }
  { [ Said.«The translator could not be reached.» ] … }
  { [ Said.«The audio source disconnected.» ] … } }
```

It is the application name, then a `{ title body }` for each notice (a try that failed, no transcription returned, text copied, a paste, copy or delivery that failed, a recording interrupted), a phrase for each typed failure, one for each way the Translator went unobserved, and one for each interruption cause. A phrase is a list of parts: `Said.«…»` words, and the slots the Nexus fills when it renders. `JobSlot` is the job, `BackendSlot` the backend of a try, `FailureSlot` the failure said by its own phrase (an interruption's cause for an interruption), `DetailSlot` the failure's words from the world, `StatusSlot` an HTTP status. A notice's title and body may hold the slots their notice has: a try its backend and failure, a job notice its job, a failed delivery or an interruption its job and failure. A failure's phrase may hold its detail or its status where it has one; the other phrases hold no slot. A Wording with any other slot is refused as `InvalidValue`. `listener-meta 'Configure.Wording.{ … }'` replaces it whole, and the next notification is said in it.

Set backends and their order separately using `listener-meta 'Configure.Backend.{ ... }'` and `listener-meta 'Configure.Order.[ ... ]'`. Terms use `Configure.AddTerm.Term` and `Configure.RemoveTerm.Term` with the term in the payload. `Configure.Delivery.Pasted`, `Copied` and `Kept` select delivery. `Configure.Source.Named.fixture.monitor` selects a named Pulse source. Configure the companion `RecordingSettings.PulseServer` for the fixture's own daemon.

Valid settings changes are accepted while a job is running. A dictation takes its
capture, hearing, delivery and notification settings when it is admitted, even
if the microphone has not opened yet. This includes the full ordered backend
definitions, not just their names. An already admitted job keeps its own
sequence: `AsRecorded` waits for earlier unfinished jobs; a job admitted under
`AsReady` can deliver as soon as it is ready and no delivery is claimed. An
explicit `Retranscribe` takes a new snapshot when requeued; an explicit `Recall`
uses the desktop settings of that call. Retention still applies on prune, and
`HistoryLength` when History is read. The stored `Budget` does not reconfigure
the parser; the translator still initializes its text limits at bootstrap.

## External boundaries

The secret program is called with the configured secret-entry name as its sole argument and supplies the key on standard output. Paste and copy programs take no arguments; they read the exact UTF-8 transcript from standard input. Their exit status is the observed outcome. Notifications use the desktop session's `org.freedesktop.Notifications.Notify`, with the application name, title and body the Nexus rendered from its Wording; a successful method reply carries the notification ID.

OpenAI transcription posts multipart audio, model, language, prompt and `response_format=json` to `/v1/audio/transcriptions`, with bearer authentication. Gemini posts one user content with prompt and base64 inline `audio/ogg` to `/v1beta/models/<model>:generateContent`, with `x-goog-api-key`. The configured service address is the base, and language, instruction and terms shape the request. HTTPS is required outside literal loopback. Redirects are not followed.

### OpenAI Realtime

Start with an ordered set of backends. This example uses realtime first, then the configured file backend. The model, service address, secret entry, language, instruction and timeout are backend settings, not defaults.

```datom
Configure.Backend.{ realtime OpenAiRealtimeTranscription.{ 24000 100 100 } «wss://api.openai.com/v1/realtime?intent=transcription» gpt-live-transcribe «openai/api-key» en «Write what I say, including every hesitation and restart.» 30 }
Configure.Order.[ realtime fixture ]
Configure.LiveDirectory.«/example/state/live»
Configure.Segmenting.{ -50 600 30 « » }
Configure.Stall.5
Configure.Reopenings.3
Configure.StartDeadline.2
Configure.DesktopDeadline.5
```

The three protocol values are the service's sample rate in Hz, chunk length in milliseconds, and provider minimum final span in milliseconds. The example sets OpenAI at 100 ms, based on the [provider error reporting a 100 ms minimum](https://community.openai.com/t/realtime-gpt-socket-closes-with-code-1005-after-greeting-despite-valid-input-audio-commits/1365511); replace it by measurement. Zero remains valid for providers without a duration minimum; adapters pad only when configured. Segmenting specifies the quiet threshold in dBFS, pause in milliseconds, longest segment in seconds, and the exact text between segments. The remaining deadlines and stall are in seconds. Choose a dedicated private live directory.

When a selected backend can stream, the recorder writes interleaved f32le samples to `<LiveDirectory>/<JobId>.pcm` as it writes the retained Opus file. The translator follows the PCM without holding the recorder. It commits at pauses and joins the service's completed items in stream order. There is one final transcript and one desktop handoff, not partial text in the focused application. The empty `.end` file marks the final sample; both live artifacts are removed when no longer needed.

If a live connection fails before hearing any spans, the next live backend can start from the beginning. A batch backend waits for the recording to finish. If the provider rejects an individual span, the walk keeps completed text in place and sends only the missing spans to the next backend. Each adapter receives original audio, not the first adapter’s padding. A streaming adapter adds its own silence only to finish a short final commit; a batch adapter receives the unpadded span as a PCM WAV. If a live session stops after some spans were heard, a later live backend can follow the unheard suffix before you stop. A file backend reads that suffix from the finalized Opus recording, even if the raw stream stalled. A final tail that was quiet throughout is not uploaded. Mixed results are joined in stream order; the transcript names the backend that finished the walk, with no single provider item ID.

A desktop call ends by its deadline. `Configure.DesktopDeadline` is carried in each paste, copy and notification the Nexus sends, and the Translator bounds the call by it: a paste or copy program that has not ended is killed, with everything it started (it runs in a process group of its own), and a notification call that has not been answered is dropped; the emission then answers `DeadlineReached`. A paste ended so is not known to have reached the desktop, so it is never replayed or copied in its place; a copy ended so is a failed copy. A program left running when the Translator or the Nexus is killed is not killed, and completes. Cancel erases the job's live stream. The Translator watches the stream's directory from the start of the Listen, through the kernel's notifications (inotify), and drops the Listen when it is told the stream is gone, whether it is still fetching its key, still opening the service, or streaming. Its connection closes, no more sound is sent, and it is not opened again. The rig measures about a tenth of a second from the Cancel reply to the service seeing the connection end. The watch is set and the stream looked for before any of the Listen's work begins, so a stream already gone, its directory with it, is a withdrawal before the credential call and the connection; when the kernel's queue of events overflows, the stream is looked for again. A watch that cannot be set or read is printed on the Translator's standard error as a `WatchLoss` datom, and the stream is then looked for about once a chunk (`Streaming.chunk`, and the time a look takes), as before 1.3.4.

`Retranscribe.<job>` hears a settled job again from its kept audio and hands the text by the configured `RetranscriptionDelivery` (`Copied`: the clipboard only), not by the delivery it was recorded with. It answers when the job settles: `Retranscribed.Transcribed.{ «text» Copied }`, or `Retranscribed.Untranscribed.[ { backend Failure.… } ]` with each backend's failure, `Failure.NothingHeard` when a backend answered with no words. `Retranscribe` and crash recovery use kept Opus, not an abandoned live stream. Neither fallback, a hung desktop call, nor a previous recording's finalization prevents the next press from starting a job. The translator decodes Opus in-process; no Python helper or FFmpeg executable is needed.

For the service's expected session and event fields see the [OpenAI Realtime transcription guide](https://developers.openai.com/api/docs/guides/realtime-transcription).

## Recovery

Open repairs the tail of an interrupted Ogg recording through the last complete sound page and re-hears retained Recording and Transcribing jobs. Unfinished attempts may recur; a completed hearing commits its transcript and preceding failures together. A persisted outstanding delivery claim is atomically settled as Kept on open: the desktop effect may already have happened. It is never replayed automatically; Recall is explicit. When several jobs are already Waiting behind an occupied claim, they drain in recording order even under AsReady; AsReady can claim an idle handoff without waiting for an earlier transcription.

## Desktop paste under Niri

`listener-paste` is a PasteProgram for Niri (Wayland). Listener runs it with no
arguments and the transcript on standard input; so a wrapper fixes the choices
(below). It copies the transcript to the clipboard byte for byte (`wl-copy`),
then asks Niri for the focused window's app id and sends a paste chord with the
configured injector. Exit 0 means the chord was sent; exit 3 means no
window is focused, exit 4 that Niri's answer, as jq reads it, was not one value,
`null` or a window whose id jq spells in decimal digits alone (at most twenty)
and whose app id is a string with no control character, and exit 5 that the
focus moved before the chord, so
Listener runs its CopyProgram (the text is on the clipboard already); exit 2
is a refused argument, checked before the clipboard is touched. The check of
Niri's answer is of jq's reading: jq takes a few spellings JSON forbids (a
leading plus, a leading zero, a bare trailing point) for the plain number, so an
id so spelled passes as that number.

Every choice is an argument; nothing has a default:

- `--mode paste|type` — `paste`: clipboard then chord. `type`: `wtype -` types
  the text into the focused window, the clipboard is untouched; a newline is
  typed as Return, which submits many single-line fields and chat boxes, and
  typing takes time in proportion to the length (about 4 ms a character was
  measured), so mind DesktopDeadline.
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

The wrapper a Home module points PasteProgram at (one path, no arguments):

```nix
pasteProgram = pkgs.writeShellScript "listener-paste-niri" ''
  exec ${pkgs.callPackage ./listener-paste.nix { }}/bin/listener-paste \
    --mode paste --injector dotool --chord ctrl+v \
    --chord-for foot=ctrl+shift+v --chord-for kitty=ctrl+shift+v \
    --chord-for Alacritty=ctrl+shift+v --settle 200
'';
```

The chord goes to whatever window is focused when the transcript arrives, which
can differ from the window that was focused when the recording began (transcription
takes seconds). This is focus-following injection, chosen for Niri as text into the focused
application (IDEAS.md): it is a configured choice, never the default. The
clipboard is always set first, and CopyProgram is the fallback. It needs the
environment of the translator service to carry WAYLAND_DISPLAY, XDG_RUNTIME_DIR and
NIRI_SOCKET.

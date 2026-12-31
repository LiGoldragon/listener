# Upgrades

## 5.3.5 — 5.3.4 on public pins

`Cargo.toml` and the lock files name signal-listener 6.1.3 and meta-signal-listener 6.2.0 on GitHub, at the same commits. Before the number was changed, Nix gave this tree the same store path as 5.3.4.

No code, words, contract, setting or stored format changes.

## 5.3.4 — He is told on a full disk too

- **The end of the Nexus waits for its notices.** When its store can take no write it ends, as before; now it first waits until the notices on their way are shown, for the `DesktopDeadline` at most. Until now what starts the two could end the Translator before it had shown that no recording began, or that one was interrupted.
- **Words.** Two sentences say more: `ListenerStopped` begins with what he must know, and `NotBegun`'s `Unwritable` says that the disk may be full. Their type is as in 5.3.3.

No contract, setting or stored format changes.

## 5.3.3 — He is told that a recording was cut, and that none began

- **Words.** `words.datom` has a new title with a sentence for each cause, `NotBegun`, after `AlreadyRecording`; and `RecordingInterrupted` has a new cause, `ListenerStopped`: use the new file. A Translator with an old one does not start.
- **The Nexus stopped while it was recording.** At its next start a notice says so. Until now nothing was said, and he could speak on into nothing.
- **A `Begin` that is refused** shows a notice of why: no microphone, not begun within the `StartDeadline`, no room on the disk, or no backend to hear it. The answer is as it was.

No contract, setting or stored format changes.

## 5.3.2 — 5.3.1 on Translator library 0.1.5

Joins 5.2.4, as written below. Nothing else changes.

## 5.3.1 — 5.3.0 on the classic Translator library

Joins 5.3.0 and 5.2.3, each as written below. Nothing else changes.

## 5.3.0 — Long sound in parts, a slow disk, a broken answer; prototype only

- **Store.** Format 10. A format-9 store of 5.2 opens directly, and so does every format that 5.2 opens. Keep a copy before: older software cannot open the new format. A limit of `SetContinuity` that was `None` becomes that of a new store, a part of 300 seconds and a session of 1500; one that was set is kept.
- **Contract and words.** meta-signal-listener 6.2.0 has the two new settings, `HearingRules` and `WaitingSound`. `words.datom` has a new title and sentence, `SoundWaiting`, after `RecordingInterrupted`, which has a new cause, `DiskSlow`; and its last limit is a phrase of a thousand words, no longer of twelve: use the new file. A Translator with an old one does not start.
- **A recording is heard in parts** by a live service and by a file service, cut between two words. Until now a file service was sent the whole file, held twice in memory, and a live one was cut at a sample.
- **What waits for the disk is bounded, and is told.** Until now it had no limit and nothing was said.
- **A broken answer goes on to the next backend.** Until now an empty or repeating answer of a live service ended the walk. A file service is judged alike: an empty answer to sound with something in it is `EmptyPiece`, where it was `NothingHeard`.
- **A live hearing the disk held up** for longer than the `Stall` is begun again with the whole recording. Until now it failed.
- [Long recordings](README.md#long-recordings) and what follows it describe the settings.

## 5.2.4 — distinguish refusal, and count readers rather than work

The classic transport takes a typed bootstrap snapshot; the Nexus reads no
limits Datom and no limits environment variable. A whole incoming request
releases the admission slot before the work begins. There is no wire or
Matrix-format change.

When the Nexus ends during a subscription, the translator finishes the
stream with the Datom `Unanswered` before EOF. Previously the stream only
ended. A client that closes its own subscription still ends without a notice.

## 5.2.3 — align the classic Translator limits

Use `{ { 120000 8388608 } { 8388608 64 } 128 None }` as the stock settings record. The first pair is FrameDeadlineMilliseconds and FrameCapacityBytes; the second pair is TextLimits (NodeLimit and DepthLimit). WorkerCeiling and the optional FirstAnswerDeadlineMilliseconds follow. The wire is unchanged.

## 5.2.2 — classic Translator socket limits

The Signal and Datom wire formats and kept state are unchanged. Set `CLASSIC_TRANSLATOR_LIMITS` to a file to override transfer milliseconds, worker ceiling, text bytes and the caller’s optional first-answer milliseconds. The defaults are `{ 120000 128 8388608 None }`; long work still has no default first-answer deadline. New connections read the current file.

## 5.2.1 — A store cut short

The Nexus refuses a truncated Matrix before opening it and leaves it intact. It identifies the affected store and asks for a complete backup; with a tuned Translator it also shows this at the desktop. Update the pair and words together. There is no Matrix-format change. Unresolved names in an old backend order, including names that were already dangling, do not carry over.


## 5.2.0 — Audit repair, prototype only

- **Store and audio.** Format 9 opens a format-5 store from 1.6.0 or a format-6 store from 1.9.0 directly, without first starting the old program. Formats 7 and 8 also open directly. Keep a copy before upgrading: older software cannot open the new format. Existing jobs, kept text and Opus references carry over; legacy backend attempts keep their backend and typed cause, without invented timestamps. An unreadable or missing store is not replaced on start. A retry flushes all decoded audio from whole Opus pages before an unfinished tail without rewriting the file.
- **Settings.** OpenAI file and Realtime backends and their positions in the order are retained. The migration removes unsupported Gemini backend entries and their order entries, preserving the relative order of everything retained. The old shortest-piece field, obsolete segmentation/reopen settings, raw live-file references and old program/notification settings do not become current settings. Old recording files are not moved or removed by migration.
- **His Home.** The [Home initial Listener setup](https://github.com/LiGoldragon/CriomOS-home/blob/ff6d4276/modules/home/profiles/min/listener-initial.datom) declares order `[ realtime-gpt-transcribe ]`: OpenAI Realtime with model `gpt-transcribe`. The other declarations, `realtime` and `openai-file`, are not in that order. None is a Gemini backend. This is the authored Home configuration, not an inspection of a live store.
- **Words and contract.** Use the new `words.datom` and matching 6.1.3 contracts. Empty audible pieces and repeated phrases are marked suspect without rewriting what came back. [Suspect text](README.md#suspect-text) describes the notice, the retry, and the configurable phrase limit.

## 5.1.1 — Explicit continuity contract feature

Enable the meta contract datom feature where the emission crate speaks datoms, including its isolated Nix build. No runtime or stored-format change.
## 5.1.0 — Continuity prototype, not deployed

- Matrix format 8 upgrades formats 6 and 7 on first open. Preserve a copy for rollback. It keeps duration when known and failed backend attempts, including attempts before a successful retry. It cannot recover an old failure that was not stored.
- Use the matching ordinary and meta Signal contracts (6.1.2 in the prototype) and updated `words.datom`, which adds two notices. There is no new positional field in the initial `configuration.datom`; the continuity settings are set separately with `SetContinuity`.
- `JobViews` adds one query for state, time, duration, text, retryable audio and current retry progress. [Long recordings](README.md#long-recordings) describes the defaults and the ten-minute option.

## listener-emission 5.0.4, listener-memory 5.0.4, listener-nexus 5.0.4, listener-recording 5.0.4, listener-translator 5.0.4 — Nexus of the Logos release

Nexus moves from 0.21.0 (`ee666a1`) to 0.21.1 (`268ca5f`), which is generated by
Logos Zero 55.0.0, and what stands on it with it: Ethos Zero is no longer fetched,
compiled or run in a build. No Rust name, generated Rust, archive, greeting or
digest changes. Repin together with it whatever shares a Nexus with this.

## 5.0.3 — Listener declarations on Logos

The build uses Logos Zero 55.0.0 and Listener’s declaration files use `.logos`.
The matched set is listener-library 0.13.1 with signal-listener and meta-signal-listener 6.1.0.
No Listener public Rust names, contract wire formats, settings or stored format change from 5.0.2.

- **For 5.0.3, before upgrading a store older than format 6:** Listener 1.9.0 had to open it once first. For 5.2.0 see above.
  Stop 1.9.0 and keep a copy of that store before 5.x upgrades it; the copy is needed to go back.
- **Quiet recordings are uploaded to the live service.** The `Quiet` threshold was removed with
  `Segmenting` in 2.0.0. With the former setting of −50 dBFS, 1.9.0 did not upload a recording that
  never exceeded that level. 5.x sends the recorded sound even when it stays below that level.
  This is separate from sending one uncut recording and no longer adding silence to short recordings.
  In the audit, the stand-in service returned text even for empty audio; the real service's response was not tested.
- **Publication capacity:** `PublicationCapacity` stays removed. The hardcoded capacity of 256 remains open for design.
- **Translator pin:** Listener uses translator revision `1bfe083` from branch `night/translator-chosen`.
  That branch must not be removed.

## 5.0.2 — A stream is let go with its client

- **A stream whose client has gone is let go at once,** by the event of its closing. Until now both programs held
  it until there was a next change to write, two threads and three sockets for each: a bar drawn anew while nothing was
  dictated left its two behind, and with some 500 left behind the Listener answered nobody.
- **A client that has gone is not a line on standard error,** `Broken pipe` or `Connection reset by peer`.

No contract, setting, stored format or word changes. To upgrade: stop the two programs, and start the new ones.

## 5.0.1 — A page cut in two

- **A recording whose last page is cut in two is heard to that page** by the live service: after a full disk, a kill or
  a power cut. It was `AudioUnreadable`. A file service is sent the file as it is, as before.

No contract, setting, stored format or word changes.

**Listener 5.0.1 cannot open a store of 1.6.0 directly:** `FamilyIdentityMismatch`. Listener 1.9.0 opens it once first, which
makes it format 6; 5.x then upgrades that at its first open. The same holds for a store of 1.7.

## 5.0.0 — Less behind the scenes

The mends of an audit of 4.0.0, on listener-library 0.13.0, signal-listener 6.0.0 and meta-signal-listener 6.0.0.
Each one takes something out.

- **A start that fails does not lose a text.** The Nexus makes its sockets before it takes up what a stop left.
- **A notice is of what happened, once.** `Exhausted` is gone, title and sentence: each backend that failed is
  told, and nothing after them. A notice that could not be shown is a line on the Translator's standard error.
- **A service's refusal is told by its own message alone.** An answer that is not the service's is told by its
  status, and no page of it is stored or shown.
- **The exit of the paste program is told as it is,** `FailedTool.{ <exit code> <standard error> }`. The sentences
  for exits 2 to 5 of `listener-paste` are gone; it says them itself.
- **A recording that was interrupted is heard as it was left.** Its file is not written to at a start.
- **A short recording is not filled up with silence,** and the terms are no longer put into the prompt of a file
  service: the instruction is sent as it is written.
- **The directory of the recordings is not made.** Make it by hand, of mode 0700. A `Begin` that cannot write there
  is `Refused.Unwritable`.
- **Old recordings go at a `Retranscribe` too,** as at a `Begin` and at a start.
- **`BeginCustom`, `PublicationCapacity` and `Shortest` are gone.** A reader of a stream may fall 256 changes behind.
- **The `Order` is taken as it is given,** and a backend it names can be removed. A `Begin` is then
  `Refused.UnknownBackend.<name>`.
- **`listener-paste` has one way:** `--mode`, `--injector` and `wtype` are gone, and it reads Niri's answer plainly.
- **The store has no lock of its own.** The database lets one program open it.
- Since 1.8.0, and not said there: a path or a name in the settings is not refused for its form.

To upgrade: stop the two programs; make the directory of the recordings; take the new words file; take
`--mode paste --injector dotool` out of what `tuning` is given; start them. The store stays in format 7, which no
Listener that ran for him has written; one that was made to try 2.0.0 to 4.0.0 is made again. A store of 1.6 or
1.7 is opened once by 1.9.0 before. An initial configuration loses two values:

```text
Configuration.{ ... Stall StartDeadline DesktopDeadline RecordingSettings }
OpenAiRealtimeTranscription.{ 24000 100 }
```

## 4.0.0 — Two programs in one place, and nothing between them

The sockets of the chosen translator, at its mended revision (`1bfe083`): its `serve`, `say`, `hear`, `ask`, `emit`
and `tune` in place of the old serving, exchange, client and pair. On listener-library 0.12.1, signal-listener
5.0.1 and meta-signal-listener 5.0.1.

- **No pair.** `listener-nexus` and `listener-translator` are each started by itself, with no argument, in one
  directory of mode 0700. Gone: `listener-pair` and its five integers, `listener-meta`, `listener-nexus-engine`,
  `listener-compile`, the bootstrap, the startup datom, `$XDG_CONFIG_HOME/nexus/listener.datom`, and the crates
  `listener-wire` and `listener-place`.
- **Either can stop without the other.** A recording goes on while the Translator is away. An emission that finds
  none is `Unsubmitted`, and nothing is waited for: start the Translator first.
- **The sockets are `nexus`, `nexus-meta`, `translator`, `translator-meta` and `tuning`,** in that directory. One
  that is there already is an error: remove a program's own before its start.
- **No greeting, no caller.** `ForeignCaller` and `Ownerless` are gone: the mode of the directory keeps others out.
  Nothing checks that the two are of one build.
- **`listener <socket> <datom>`** is the one client. An answer that is not a stream has no newline of the
  Translator's after it; the client prints one. It exits 1 only when no answer came.
- **The words are `words.datom` in that directory.** The programs are set on `tuning`, at each start if they are
  kept elsewhere: `listener tuning "$(cat programs.datom)"`.
- **`PublicationCapacity` is a setting,** in the `Configuration` before the `RecordingSettings`, taken at the next
  start. A store of format 6 gets 256, what `Open.256` gave. `listener-create` makes a new store of
  `configuration.datom`.
- **A relative `AudioDirectory` is taken from the place.**

To upgrade: stop the pair; put `words.datom` beside `listener.matrix` in the state directory, and make it of mode
0700; start the two programs there, as in README.md. What presses the keys says
`listener <place>/translator Begin`. What starts them in his system has to follow; the units of README.md were not
tried.

## 3.0.0 — Which program is called is the Translator's

On listener-library 0.11.0, signal-listener 4.0.0, meta-signal-listener 4.0.0 and the chosen translator
(`night/translator-chosen` of the translator repository), whose call of a program this takes up. The sockets
stay as they were.

- **No path is in an emission, and none is a setting of the Nexus.** The Translator holds its four programs,
  Paste, Copy, Notify and Key, in `programs.signal` of the directory it runs in, and reads them at each call.
  They are made from `programs.datom` by `listener-compile`, once, and set on its socket `tuning` while it runs.
- **How a call ended is a type, by its name,** in the answers and in the words file: `NoFocusedWindow`,
  `Unstarted.NotFound`, `Stopped.TimedOut`, `TextNotTakenWhole`. Before, the paste said `ProgramEnded` or
  `Unanswered`.
- **A notice is a call of the notify program,** given a title and a sentence. The Listener speaks no D-Bus, and
  the application's name is one of the words that program is tuned with.
- **The words file changes:** no application name, `NotPasted` and `NotCopied` with a sentence for each end of a
  call, and one for each way a key was not supplied. See `words.datom`.

To upgrade: stop the pair; take the new words file; write `programs.datom` in the state directory and run
`listener-compile` there; start the pair in that directory with `Open`, after `rm -f tuning`. The store stays in
format 7, which no Listener that ran has written: from format 6 the three programs go with the rest. An initial
configuration loses them:

```text
Configuration.{ ... HistoryLength AudioDirectory Stall StartDeadline DesktopDeadline RecordingSettings }
```

What starts the pair in his system has to follow: the directory it runs in, `programs.datom` with the words of
the four programs, `rm -f tuning` before a start, and the words file.

## 2.0.0 — One recording, one file, one text; Matrix format 7

What nothing of his uses is taken out, and with it most of what could break in a live hearing. On
listener-library 0.10.0, signal-listener 3.0.0 and meta-signal-listener 3.0.0.

- **The recorder writes one file.** The second, raw file of a live hearing is gone, with `LiveDirectory`: the
  translator reads the Opus file as it grows.
- **A recording is not cut.** `Segmenting` and `Reopenings` are gone. A streaming backend hears the whole
  recording over one connection and gives one text. What it fails, the next backend hears whole.
- **Gemini is gone.**
- **A setting is read when it is used.** A job keeps its delivery and its sequence, and copies no other setting.
  `Retranscribe` asks the backends of the `Order` as it is now.
- **A failed paste is not copied.** It is said and kept; `Recall` hands it again. `Recall`, `RecallJob` and
  `Retranscribe` answer how the text was handed, with `Failing` and why when it was not.
- **`Refused` says more:** `StartDeadline.<seconds>` for a microphone that did not begin in time, `Unwritable`
  for a setting the store did not take, and `UnknownBackend` for the removal of a backend that is not there or
  that the `Order` names.
- **Fewer causes in the words file**, each of them one that can happen: see `words.datom`. `KeyUnsupplied` and
  `ServiceClosed` have a `{detail}`; `Service` carries the status and what the service said.
- **A tone above the service's band no longer folds into the speech:** the sound is decoded at the rate the
  service takes, 8000, 12000, 16000, 24000 or 48000.

To upgrade: stop the pair, take the new words file, and start with `Open`. A store of format 6 is upgraded on
open: every job, text and setting is kept but `LiveDirectory`, `Segmenting`, `Reopenings` and the Gemini
backends, which leave the `Order` too. A store of an older format is opened once by 1.9 first. An initial
configuration loses the live directory, the segmenting and the reopenings:

```text
Configuration.{ ... AudioDirectory Stall StartDeadline DesktopDeadline RecordingSettings }
```

## 1.9.1 — What broke, mended

No contract, stored format, configuration or word changes. The old binaries
open the same store.

- **A start pastes nothing.** A job a stop left unfinished, still to be heard
  or waiting to be handed, takes the `RetranscriptionDelivery` when the store
  is opened. Before, its text was pasted into whatever window was focused.
- **A retranscription holds no new dictation back, and is held by none.** It is
  handed as soon as it is ready, whatever the `Sequence`.
- **A job that has a text stays Delivered** when asking again hears nothing.
  Before, it became Failed, and was heard once more at every start.
- **Nothing waits for a notice.** A desktop that does not answer one holds back
  neither the next backend nor the next text.
- **A store that cannot be written ends the Nexus,** and the pair says the
  storage's error. Before, it went on, and kept nothing it was told.
- **`listener-paste` says why it sent nothing:** `no window is focused`, `the
  focus moved`, on its standard error, so the notice carries it.
- **The level goes back to 0** when a recording ends.
- **A piece with no words adds no joiner** to the text of a live hearing.

## 1.9.0 — Listener on the new Ethos

Deploy the Nexus, Translator, clients and words file together. The paired
greetings change with listener-library 0.9.0 and the ordinary and meta
contracts at 2.0.0. Update wrappers that read `Begun.Began` or `Ended.Ended`
to read `Begun.JobId` or `Ended.JobId`; `Ended.Unchanged` stays. Use
`Configure.Term` and the new Pulse source and server heads. Write bare
strings where the new Codec requires them, including the pair place and
any initial configuration.

The internal renamed variants keep their positions and payload layouts.
Matrix format 6 is unchanged. A deployment still on 1.6 or 1.7 goes through
the existing format-5 upgrade on open; keep a sealed predecessor for
rollback, and start the new translator with its words file.

## 1.8.0: the words leave the Nexus; Matrix format 6

Every word a notification shows is in one datom file, which the translator is
started with (`crates/listener-emission/words.datom`), a whole sentence for
each thing that can happen. The Nexus says only what happened, typed.

- **`Wording` and `Budget` are gone** from the configuration, from `Set` and
  from the Matrix. An initial configuration loses `{ NodeLimit DepthLimit }`
  before its recording settings, and the words at its end.
- **Four emissions**: `Hear`, for every backend, live or from the kept
  recording, and `Paste`, `Copy` and `Notify`. The two programs and the secret
  program are run by the translator library's process call. A program stopped
  at its deadline goes `Unanswered`, and one that cannot be started is
  `Unadmitted`; `DeadlineReached` and `ProgramUnstarted` were said before.
- **The Nexus times no emission.** The translator bounds each; the Nexus waits
  for the outcome or for the connection's end.
- **A start that fails** prints the system's own error, not a `StartFailure`
  datom.
- **A path or a name in the settings** is no longer refused for its form.
- **The store is format 6, schema `listener-state-v6`.** A store of format 5,
  which 1.6 and 1.7 wrote, is upgraded on open, with every job and setting. The
  upgrades from the formats before it are gone: a 1.1 to 1.5 store is opened
  once by 1.6.1 first.
- **Pins** move to listener-library 0.8.0, signal-listener 1.4.0 and
  meta-signal-listener 1.6.0. The public and meta greetings change.

To upgrade: give the translator a wrapper that `exec`s it with the words file,
and take the budget and the words out of the initial configuration. Keep a
sealed copy of the store before 1.8.0 first opens it: 1.7 cannot open format 6.
Move the Nexus, Translator, CLIs and outside clients together.

## 1.6.1: the development shell compiles the workspace

A revision. The development shell now gets the native inputs that the base's
crate overrides give the crates it compiles: for listener-recording these are
pkg-config, libpulse, opus and ogg. It reads them from the same overrides the
Nix crate build applies, so the list is kept in one place, and
`nix develop -c cargo build` compiles the workspace. The code, the Matrix
format, the Signal contracts and the emissions do not change. Each package is
the same as 1.6.0's except for its version number.

## 1.6.0 — Jobs keep their settings; Matrix format 5

Admit now persists the resolved backend order and definitions, terms,
segmenting, stall, reopenings, secret program, sequence, desktop programs and
deadline, and notification wording for the job. Capture keeps the settings
given at Admit. Configure does not reschedule existing deliveries or change
the settings used as they complete. Retranscribe takes a new snapshot at
Requeue. After settlement the snapshot is no longer needed and is discarded.
Retention is unchanged.

On Open, Matrix format 4 (`listener-state-v4`) upgrades to format 5
(`listener-state-v5`). The configuration, history and delivery claim are
kept. A previously admitted unfinished job has no historical settings
snapshot, so its missing settings are taken once from the persisted
configuration at migration, using its saved backend preferences (or the
persisted Order if none remains). Older formats also upgrade to format 5.
The public/meta Signal contracts and Translator emissions are unchanged.

Before the first 1.6.0 Open, allow running jobs to settle, stop the pair and
seal the old Matrix. Upgrade the Nexus, Translator and clients together.
Keep the sealed copy: 1.5.0 cannot open format 5, so rollback requires a stopped
pair and restoration of the pre-upgrade Matrix, not just the old binaries.
The bootstrap parser still uses the launch arguments; the stored `Budget`
does not take live effect in this release.

## 1.5.0 — Retranscribe by its own delivery, answering its outcome; the stored format is 4

A new subversion, because the stored format changes. His word: "the
retranscribe should only put it in the clipboard"; and, of the old answer,
"that's not very good feedback".

- **The retranscription delivery is configured.** The configuration gains
  `RetranscriptionDelivery.Delivery`, right after `Delivery`. `Requeue` gives
  the requeued job that delivery, so a retranscription is handed by it
  (`Copied`: the clipboard only, with the "Text copied" notice) while fresh
  dictations keep `Delivery` (`Pasted`). Meta's `Set.RetranscriptionDelivery`
  changes it while the Listener runs.
- **`Retranscribe` answers when its job settles.** The owner keeps each
  Retranscribe by its job and answers it from the job's outcome:
  `Retranscribed.Transcribed.{ «text» Copied }`, the transcript and how it was
  handed (`Copied`, `Pasted`, or `Kept` when the hand failed, whose notice
  says why), or `Retranscribed.Untranscribed.[ { backend Failure.… } ]`, each
  backend's failure. It replaces `Retranscribing.<job>`. The refusals
  (`NoSuchJob`, `NoAudio`, `InProgress`) are as before.
- **Nothing heard is a failure.** A backend that answers with no words, as
  for audio with no speech in it, is a failed try, `Failure.NothingHeard`,
  said with the new last phrase of the failure wording. The next backend is
  tried; with none left the job is Failed, as for any failure. Before, an
  empty transcript was delivered as nothing.
- **The store is format 4, schema `listener-state-v4`.** A 1.4.x store
  (format 3, frozen as `ethos/previous-1-4.ethos`) is upgraded on open by its
  own direct edge, beside the 1.3, 1.2 and 1.1.0 upgrades, which now reach
  format 4. Every upgraded configuration takes the retranscription delivery
  from `crates/listener-memory/upgrade/retranscription-1.5.datom` (`Copied`)
  and the phrase from `crates/listener-memory/upgrade/nothing-heard-1.5.datom`
  (`[ Said.«No speech was heard in the audio.» ]`); the stored `Delivery` is
  kept. A file that cannot be read refuses the upgrade, and the store stands
  as it was.
- **Pins** move to listener-library 0.6.0 (`f9e0d521`), signal-listener 1.2.0
  (`3619efbe`) and meta-signal-listener 1.4.0 (`3a500e35`). The public and meta
  greetings change with the new digests.

To upgrade: the Home's initial configuration gains `Copied` right after its
delivery and the phrase at the end of its failure wording. Keep a sealed copy
of the format 3 store before 1.5.0 first opens it. Move the Nexus,
Translator, CLIs and outside clients together.

## 1.4.0 — Begin, End and Levels; the stored format is 3

A new subversion, because the stored format changes. This is the Listener
proposal 2.2.0 in code: the ordinary contract and the Matrix operations
change, and a configuration carries the level interval.

- **`Begin`, `BeginCustom.Options` and `End` replace `Toggle` and
  `ToggleCustom`.** `Begin` begins a job when none is recording, else answers
  `Begun.Unchanged` and changes nothing; `End` ends the recording job
  (`Ended.Ended.<job>`, the job heard as before) or answers `Ended.Unchanged`.
  `Levels` is new.
- **Matrix operations.** `Admit.Options` (answers `Fresh`, `Running` when a
  job already records, `NoBackend`, `UnknownBackend`) and `Seal`
  (`Running.JobId`, the recording job now Transcribing, or `Idle`) replace
  `Turn`.
- **The level.** The native recorder measures each interval's loudest sample
  in its `append` and sends each level as one datagram (a little-endian 32-bit
  integer) on its own socketpair, never blocking the Pulse loop; a reader that
  falls behind loses levels. Rust reads them while the capture runs, and the
  owner publishes each to a third publisher, beside jobs and settings, which
  serves `Levels`. The one public socket carries both of the contract's
  streams: the Dispatcher's stream State and Change are sum types,
  `StreamState` and `StreamChange`, whose frames keep which stream they belong
  to.
- **Validation** refuses a level interval that is not positive.
- **The store is format 3, schema `listener-state-v3`.** A 1.3.x store (format
  2, `listener-state-v2`, frozen as `ethos/previous-1-3.ethos`, which
  redeclares `RecordingSettings`, `Configuration`, `Audio`, `ImportedText`,
  `Job`, `DeliveryClaim` and `Record` and imports the rest from
  listener-library) and a 1.2.x store (format 1) are upgraded on open, each by
  its own direct edge (the open reads the stored schema hash to pick the
  edge), and a 1.1.0 row as before. Every upgraded `RecordingSettings`, the
  configuration's and each job's, takes the level interval from
  `crates/listener-memory/upgrade/level-1.4.datom`, which holds 50
  (milliseconds). A file that cannot be read refuses the upgrade as
  `LevelUnreadable`, and the store stands as it was.
- **The configuration's recording settings end with the interval**, for
  example `... Disabled Disabled 0 2 SyncEachPage Interrupt 50 }`.
- **Pins** move to listener-library 0.5.0 (`4d3697fa`), signal-listener 1.1.0
  (`28a96aca`) and meta-signal-listener 1.3.0 (`9a6c1fa3`). The public and meta
  greetings change with the new digests.

To upgrade: the Home must bind the four keys, Mod+C `Begin`, Mod+V `End`,
Mod+Ctrl+C `Cancel` and Mod+Alt+V `Recall`; add the interval to its initial
configuration; and may draw `Levels` as bars. Move the Nexus, Translator, CLIs
and outside clients together.

## 1.3.7 — the paste check said as it is

Every crate is 1.3.7; only words changed: the stored format, the contracts
and the code are those of 1.3.6. Audit yaxr, Assistance Sol's part six,
passed 1.3.6's withdrawal, so the deployment hold of 1.2.0 is lifted by 1.3.6,
and the README now says so.

- **Low, from yaxr: listener-paste's stated check was broader than its
  check.** The id is judged by jq's spelling of the number it read, and jq
  takes a few spellings JSON forbids, a leading plus, a leading zero or a bare
  trailing point, for the plain number; such an id passes as that number. The
  script's comment and the README now say this, in place of "spelled in decimal
  digits alone" of the bytes. Niri writes its answer with serde_json, which
  writes none of these spellings.
- The focus race is unchanged: narrowed, not removed, and the helper is
  opt-in.

## 1.3.6 — an absent stream begins no work

Every crate is 1.3.6, and the stored format and the contracts are unchanged.
These are the findings of audit c5bl, Assistance Sol's part five. The 1.3.5
entry below answers u00z; the audit kept the hold for the first finding here.

- **Medium: "already missing means no connection" was a race, not an
  order.** 1.3.5 raced the Listen's work against the withdrawal's first look,
  so a slow look let the credential call and the connection begin; with the
  look delayed 450 ms, the audit saw the provider connected and sent the
  session update, though never audio, before the Listen answered
  `LiveAudioUnreadable`.
  - `Withdrawal::guarding` now arms the watch and looks for the stream before
    it polls the work. A stream already gone, its directory with it, answers
    `LiveAudioUnreadable` with no credential call and no connection. The
    watch then guards the work as before. Nothing is promised for a stream
    that goes after that first look, beyond its being seen.
  - New test: a job whose stream, or whose stream's directory, is gone begins
    no work.
- **Low: listener-paste judged the window id by its value.** jq read
  `Infinity` and rounded a tiny fraction, so both passed as whole numbers, and
  Bash dropped a NUL inside an app id. Now the id must be spelled in decimal
  digits alone, at most twenty (`tojson`, which keeps jq 1.8's literal), and it
  is that spelling which forms the comparison key; the app id must hold no
  control character (below U+0020, or U+007F).
- **The degraded look** is about once a chunk: the chunk and the time a look
  takes. The README says so.

## 1.3.5 — a withdrawal seen however the watch fares

Every crate is 1.3.5, and the stored format and the contracts are unchanged.
These are the findings of audit u00z, Assistance Sol's part four. The 1.3.4
entry below says the deployment hold is lifted; the audit kept it, for the
first finding here.

- **Medium, regression in 1.3.4: a stream whose directory was gone before the
  watch was mistaken for an unwatchable one.** The watch could not be set on a
  missing directory, the withdrawal waited forever, and the Listen opened the
  service and ran to its stall (3 s in the audit's probe); 1.3.3 answered
  `LiveAudioUnreadable` at once.
  - The stream is now looked for whether or not the watch is set. A stream
    known to be gone, its name or a directory on its path missing (`NotFound`,
    `NotADirectory`), is a withdrawal at once; a look that is refused or fails
    otherwise knows nothing.
  - New tests: a stream whose directory is gone before the watch, and a
    stream whose directory is moved after it.
- **Medium: a watch that could not be set or read lost the withdrawal
  silently, and an overflow of the kernel's queue was not recognised.**
  - After `IN_Q_OVERFLOW` the stream is looked for again, so an erasure lost
    in the overflow is seen. New test: more erasures than the kernel queues,
    then the stream's own.
  - A watch that cannot be set or read is printed on the Translator's standard
    error as a `WatchLoss` datom, `WatchUnarmed.{ JobId Detail }` or
    `WatchUnread.{ JobId Detail }`, a new type of `emission.ethos` that no
    emission carries. The stream is then looked for once a chunk
    (`Streaming.chunk`), the cadence 1.3.3 used, so a withdrawal is seen within
    one chunk. New test: a stream that cannot be watched is seen gone by the
    look.
  - `listener-emission`'s `emitting` feature now takes its `datom` feature,
    which takes `protos`, to print the datom.
- **Low: listener-paste read Niri's answer through jq's rendering.** A string
  id or a boolean app id passed as text. Now the answer must be exactly one
  JSON value: `null`, or an object whose id is a whole number and whose app id
  is a string without tab or newline, or null. Anything else is a failed query
  (exit 4), and nothing is sent.
- **Low: the README's missing-stream line** now says that a missing directory
  is a withdrawal too (since this version), and no longer says the hold was
  lifted by 1.3.4.

## 1.3.4 — withdrawal seen when it happens

Every crate is 1.3.4, and the stored format and the contracts are unchanged.
These are the findings of audit kv2o, Assistance Sol's part three. With
them, the deployment hold of 1.2.0 is lifted by this version.

- **High, residual from 489d: withdrawal was seen only once a chunk.** 1.3.3
  looked for the stream at the stream's cadence (`Streaming.chunk`). A valid
  10-second chunk therefore left a cancelled connection open for 9.7 s.
  - The watch is now the kernel's word. `Withdrawal` watches the stream's
    directory with inotify (`DELETE`, `MOVED_FROM`, and the directory's own
    end), read through tokio's `AsyncFd`, and looks for the stream once after
    the watch is armed. A withdrawal is therefore seen when it happens,
    whatever the chunk, and nothing polls.
  - A watch that cannot be made or read sees no withdrawal, and the Listen then
    runs to its own end or its stall.
  - The `Cadence` trait stays, for the reader alone.
  - New tests:
    - the opening test again, with 10-second chunks;
    - a stream already erased before the watch is armed;
    - a stream whose directory is removed.
- **Low: listener-paste failed open on an unexpected focus answer.** If Niri
  answered with success and an empty or malformed reply, the default chord was
  sent. Now each answer must be `null` or a window with a numeric id on one
  line. Anything else is a failed query (exit 4), and nothing is sent.
- **Low: the README's first section said 1.3.2 lifted the hold.** It now names
  1.3.4 and gives the measured timing, about a tenth of a second from the
  Cancel reply to the end of the connection, in place of "at once". It also says
  what 1.3.3 changed for direct emission clients, which this entry restates:
  the Translator takes a Listen whose stream is missing for withdrawn, and
  answers `LiveAudioUnreadable` at once, where 1.3.2 waited for the stream. A
  direct client makes the stream before it sends the Listen, as the Nexus does.

## 1.3.3 — a Cancel ends a Listen wherever it stands

Every crate is 1.3.3. The stored format and the contracts are unchanged.
These are the findings of audit 489d, Assistance Sol's part two. The 1.3.2
entry below says the deployment hold is lifted. The audit kept it, because a
Cancel during the opening still left a connection open, and so the hold lifts
with this version.

- **High: a Listen withdrawn while the service was still opening stayed connected.**
  In 1.3.2 the reader noticed an erased stream only once it had opened it, and
  only between reads. The Listen first waited out the provider's handshake, its
  writes and its reconnections. So a Cancel that came while the service was
  still opening left the connection open until the handshake ended: about five
  seconds against a service that held back its acknowledgement.
  - Withdrawal is now its own watch, `Withdrawal`, in
    `listener-emission/src/live/source.rs`. The job's stream is made before the
    Listen is sent and is erased only when the job is heard or cancelled, so a
    stream that is gone while the Listen runs means the job was withdrawn.
  - The Listen is guarded by that watch from its first moment, at the stream's
    cadence (`Streaming.chunk`). A withdrawal drops the Listen wherever it
    stands, whether that is the credential call (its program is killed), the
    handshake, a write or a reconnection. It answers `LiveAudioUnreadable`.
  - The connection closes when the Listen is dropped, with no close frame and
    no wait. That replaces 1.3.2's one-second close frame and its fixed bound.
  - The reader no longer looks for erasure.
  - New tests in `live/tests.rs`, each against a loopback service that reports
    what it receives:
    - withdrawn while streaming;
    - withdrawn while the service holds back its acknowledgement for five
      seconds: the connection closes within a second, and no sound and no
      second connection follow, though two reopenings were allowed;
    - withdrawn during a credential call that would take thirty seconds: it
      ends at once and connects nowhere.
- **Medium: listener-paste could send one window's chord to another.** It chose
  the chord for the focused window and then waited out the settle. Now it asks
  the focus again after the settle, just before the chord. If another window has
  the focus, it sends nothing and exits 5, so Listener runs its CopyProgram;
  the text is already on the clipboard. This narrows the race and does not
  close it, because the chord is not bound to a window.
- **Low: listener-paste read a settle with a leading zero as octal** (`008`
  failed after the clipboard was written, and `010` was eight). The seconds for
  `sleep` are now written from the decimal digits themselves, with no
  arithmetic, during argument checking and before the clipboard is touched.

## 1.3.2 — readiness, the deployment hold closed, and a Niri paste program

One version of three works, with a few audit fixes. Every crate is 1.3.2; the
stored format is unchanged. The Nexus, the Translator, the packaged CLIs and
every direct wire client move together: the emission contract changed.

**Readiness (against audit logb).** 1.2.3 held each emission until the
translator listened, but recovery ran before that: it claimed the next waiting
delivery at once, so a pair stopped during the wait settled that delivery as
kept on the next start, though it was never tried. A watcher that failed let
the held emissions go. And any process listening at the translator's path
counted, a translator of an earlier pair among them. Now the wait is in
`start()`, after the Nexus binds its own sockets and before its recovery and
its serving, and it is tied to the paired translator's process: a socket
listening at the translator's path counts only when it is held by the process
the launcher named in the bootstrap, whose open files the Nexus reads in
`/proc`. The emissions no longer wait on their own. A watch that cannot be made
or read fails the start as `TranslatorUnobservable`, and a runtime directory
removed, moved or unmounted during the wait fails it as `RuntimeUnwatched`, a
new arm of `StartFailure` (`listener-place`'s `startup.ethos`). A translator
socket at a path holding a newline is not found, since the kernel's table gives
one line to each socket (the newline limit). The wait assumes the translator
execs and does not fork.

**The deployment hold closed.** The two bypasses that held 1.2.0 and everything
after it from deployment (the hang-up ruling, 1.2.0 below) both came of an
emission being one blocking round trip, the Nexus able to stop waiting but
never to stop the work. The deployment hold of 1.2.0 is lifted by this version.
The listener-tests rig scenarios that failed for them, `desktop_deadline` and
`cancel_disconnects_live`, are the ones it answers (`desktop_deadline` passes
6 of 6 and failed on 1.3.0; `cancel_disconnects_live` passes).

- **The deadline travels in the emission.** `Paste`, `Copy` and `Notify` carry
  the `DesktopDeadline`: `Paste.{ Program Text DesktopDeadline }`,
  `Copy.{ Program Text DesktopDeadline }`, `Notify.{ ApplicationName
  NoticeTitle NoticeBody DesktopDeadline }`.
- **The translator kills at the deadline.** A paste or copy program is spawned
  in a process group of its own. Its input is written and its end awaited
  within the deadline; when the deadline passes the whole group is killed
  (SIGKILL), the program is reaped and the emission answers `DeadlineReached`.
  A notification's bus call is bounded by the same deadline. Only the deadline
  kills: a program left running when the translator or the Nexus is killed
  completes, as the rig's `uncertain_paste_*` and `restart_settles_paste_*`
  scenarios require.
- **The Nexus awaits the answer.** Paste, Copy and Notify are no longer wrapped
  in the Nexus's own timeout, which dropped the call and left the program
  running; the desktop lock is held until the translator answers, so no second
  paste starts while the first program lives. A paste that ends
  `DeadlineReached` is uncertain, exactly as one unanswered: the job is Kept
  and not copied. A copy that ends so is a failed copy, Kept.
- **A Listen ends when Cancel withdraws its audio.** Cancel erases the live
  files. The reader of a growing stream, once it has opened it, checks at each
  read that the file is still there and ends at once, as `LiveAudioUnreadable`,
  where it waited out the stall. The session closes the provider session with a
  close frame (bounded to one second) and sends no more sound.
- **The credential call of a Listen is bounded** by the backend's timeout, as
  in Transcribe: a secret program that hangs no longer holds the Listen.
- `Rendering::rendered` takes the deadline the notification is shown within.

Known limit: the lane has no idle bound on the first answer byte, so for a
desktop emission the translator's deadline is the only bound. A translator that
hangs alive, not killed, would hold the desktop mutex.

**Audit fixes.**
- A startup argument that is not UTF-8 is read as `StartupInvalid` and printed
  as a `StartFailure`, where it panicked (the argument is read with
  `args_os`).
- The "Typed refusals" note of 1.3.0 below is corrected: the refusals are of a
  call already admitted, and a meta peer of another user is closed at
  admission, not answered.

**A Niri paste program.** `paste/listener-paste.bash`, packaged by
`paste/listener-paste.nix` as `packages.<system>.listener-paste` and built as a
flake check: a PasteProgram that copies the transcript to the clipboard, then
sends a paste chord to the focused window under Niri (or types it), and exits 3
when no window is focused so the CopyProgram runs. It is a configured choice,
never the default; README.md, "Desktop paste under Niri", describes its
arguments and IDEAS.md records the ruling (Direction System whv7).

**Known limit (audit jwbw, finding 1).** Across a change of the meta contract's
shape a mixed pair still fails closed, but the meta lane reports an archive
fault or `ContractMismatch(0)` rather than the typed mismatch. The cause is in
the shared transport, filed as bead primary-eaey. Move the Nexus, the
translator and the clients together.

## 1.3.1 — the j820 and m83j lines meet

This merges the j820 line (1.3.0, `be9d604`: the Wording, typed Failure, typed
refusals and start failures, Matrix format 2 with its upgrade chain, the 1.2.3
readiness gate, the removed root `src/` and `tests/`) with the m83j line
(1.2.5, `9ac31b4`: the composed socket greetings on the cohort below). The
j820 snapshot 1.3.0 was never gated: its pins could not build (see 1.3.0), so
it was never a release and nothing was deployed from it. Every crate is 1.3.1,
one `[workspace.package]` version. The root `src/` and `tests/` stay removed,
and the 1.1.0 writer stays in listener-tests.

**Cohort pins.** Signal 16.0.0 (f8483cd), nexus 0.17.0 and its exchange,
querying and serving crates (7708f8f), shared-translator 0.13.0 (ec49803),
translator-contract 0.4.0, translator-serving 0.12.0 and translator-client
0.9.0 from one revision (2d7f0e5), datom-codec f95ddde, protos e1d7e966, and
Ethos Zero 41.0.0 (ab7a180) alone. The contracts are the merged lines:
listener-library 0.4.2 (6abf835), signal-listener 1.0.8 (1796f19),
meta-signal-listener 1.2.3 (1664c8b), which carry both lines' changes (the
library's typed Failure and Wording beside m83j's composed `DIGEST`).

**The greetings move again.** The typed Failure, the Wording and the meta
`Set.Wording` arm are imported declarations, so the library's digest and both
payloads' digests changed, and with them the two socket greetings. The values
of 1.2.5 are void:

| Nexus socket | 1.2.5 | 1.3.1 (composed `DIGEST` of the outer Input) |
| --- | ---: | ---: |
| public (`public_call::Input`) | -3355462473732241356 | -8825309290544124026 |
| meta (`meta_call::Input`) | -8532141056540860922 | 7374499263739556963 |

The inner payloads' composed digests are signal-listener -8848538009228306974
and meta-signal-listener 2569532915521211254 (the library 4584414928507636790).
The Nexus, the translator, the packaged CLIs and every direct wire client move
together: a mixed pair is refused at the greeting before dispatch. The
stored format is 1.3.0's (see 1.3.0).

**Omitted digest edges.** None, in any generated module: the two socket
Inputs, the payloads, emission, startup, recording and the four store modules
(`state`, `previous`, `previous-1-2`, `operations`). `previous.ethos`, the
frozen 1.1.0 types, imports nothing now, so the three edges 1.2.5 reported
from it (`:crate:state:Audio`, `ImportedText`, `DeliveryClaim`) are gone;
`previous-1-2.ethos` imports only `previous`, a sibling, and reports none.

## 1.3.0 — the words are data: the Wording, typed failures and typed refusals

This snapshot (be9d604) was never gated, and its pins could not build: it
pinned listener-library 0.4.0 (25e2d2b), signal-listener 1.0.4 (3ae9093) and
meta-signal-listener 1.2.0 (a947283), where 0.4.0's `NoticeWording.Copied`
turned `Delivery.Copied` and `Handing.Copied` into payload arms. The fix is
listener-library 0.4.1 (885c77c, `TextCopied`), with signal-listener 1.0.6
(0e9cfdd) and meta-signal-listener 1.2.2 (fa23db3) repinned to it. Its green
gate ran only on a patched mirror; no release was built from the snapshot,
and 1.3.1 below is the first build of the merged pins. Every
other pin of the snapshot was 1.2's. Every crate
of the workspace is 1.3.0, `listener-recording` among them though its source
did not change: the version is now written once, in the workspace's
`[workspace.package]`, and every crate takes it, so every binary built from
the source carries the release's number. 1.2.2 and 1.2.3 renumbered only the
crate whose source changed, and the engine of 1.2.2, rebuilt on the changed
memory crate, was still numbered 1.2.0 (audit sgav). The notes of 1.2.1 and
1.2.2 below are corrected after the same audit.

No sentence a person reads is written in the code any more.

- **The Wording.** The Nexus keeps the words of every notification in its
  `Configuration`, whose last field is now a `Wording`: the application name,
  a title and a body for each notice, a phrase for each failure, for each way
  the translator went unobserved, and for each interruption. A phrase is a
  list of parts, fixed `Said.«…»` words and the slots `JobSlot`,
  `BackendSlot`, `FailureSlot`, `DetailSlot` and `StatusSlot`, which the
  Nexus fills when it renders. It is set while the Nexus runs with
  `listener-meta 'Configure.Wording.{ … }'`, kept in the Matrix, and the next
  notification is said in it. A phrase holding a slot its context cannot fill
  (a job where there is no job, a status where there is no status, any slot in
  an Unobserved or interruption phrase) is refused as `InvalidValue` when it
  is set, and a `Create` that brings one in is refused.
- **Typed failures.** A body returns the typed `Failure` arm where it wrote a
  sentence; words from the world (an OS error, a provider's message, an exit
  status) are its `Detail`. The Nexus stores the typed failure in the job's
  tries and renders it with the failure's phrase when it notifies. A
  provider's own rejection message is `Service.«…»`; a rejection without one
  is `SessionRejected`. A service that closes while opening the session or
  before its segments end is retried as a broken connection was.
- **Notify carries the finished words.** `Notify.{ ApplicationName
  NoticeTitle NoticeBody }`: the Nexus renders the `Notice` with its Wording
  and the translator shows what it is given. The translator still escapes the
  body's markup characters.
- **Typed refusals.** `listener-wire`'s two call answers are
  `Answered` or `Refused.[ ForeignCaller.UserId Ownerless ]`, where they were
  `Answered` or `Failed.String`. These refuse a call already admitted: the
  meta answer is `ForeignCaller.<user id>` when the caller it carries is
  another user, and `Ownerless` when the Nexus cannot hand it its owner. A
  meta peer of another user is not answered at all: the socket closes it at
  admission, before dispatch. The public envelope declares the same two arms,
  but its dispatcher sends neither: a peer it does not admit is closed, and an
  ownerless public call is answered inside, `Refused.Unwritable`. The
  translator answers the client with an outer refusal's datom as its failure,
  and the client exits 1.
- **Typed start failures.** `listener-nexus` and `listener-nexus-engine` print
  what stops them on standard error as a `StartFailure` datom, such as
  `RuntimeForeign`, or `StoreRefused` with the store's error as its detail,
  and exit 1; the engine prints a meta peer it cannot identify the same way,
  `PeerCredentialsUnreadable`, and goes on. The arms are in
  `listener-place`'s `startup.ethos`.

The Matrix format changed: the record is format 2 (schema
`listener-state-v2`), in the same table. A store written by 1.2.x is upgraded
when it is opened: its record is read with the frozen 1.2 types, every job and
setting kept, each failure it kept as prose becoming `Described.«…»`, and its
configuration given the words 1.2.0 showed, frozen in
`crates/listener-memory/upgrade/wording-1.2.datom`. A 1.1.0 store is read
through the 1.2 types the same way. 1.2.x cannot read a store 1.3.0 has
opened.

For an operator:

- A `Create.{ <capacity> <configuration> }` startup datom gives the
  configuration's `Wording` as its last field. To keep the words 1.2.0
  showed, copy `crates/listener-memory/upgrade/wording-1.2.datom` there.
- An existing store needs nothing: `Open` upgrades it and takes the 1.2.0
  words. Change them afterwards with `Configure.Wording`.
- Deploy the Nexus, the translator and the clients together: the emission,
  the call answers and the stored format changed.

## 1.2.5 — the public and meta greetings include their imports

The archived payloads and the Matrix format do not change. The two greetings
**do**: the old wire Inputs hashed only the authored text of the wrapper.
Ethos Zero 41.0.0 now generates `Contracted` for each Input. Its `DIGEST`
composes the wrapper's own declaration with the caller namespace and its
ordinary or meta contract, in that order. The inner contract includes
listener-library, which includes nexus. Regenerating listener-library alone
did not move either greeting.

| Nexus socket | 1.2.0 (source only) | 1.2.5 (composed) |
| --- | ---: | ---: |
| ordinary | -260514252220520317 | -3355462473732241356 |
| meta | 2062735310682770123 | -8532141056540860922 |

Move the whole pair, translator and both CLIs together. Rebuild any direct
wire client against the same public/meta call contracts. Old/new Signal peers
on either Nexus socket refuse the mixed greeting before dispatch. The
client-to-translator text lane and emission payloads are not new protocols.
This is a release instruction, not a deployment or Home pin change.

The cohort is Signal 16.0.0 (f8483cd), nexus 0.17.0 (7708f8f),
shared-translator 0.13.0 (ec49803), translator-contract/serving/client from
one revision (2d7f0e5), datom-codec f95ddde and protos e1d7e966. The
Listener projections are regenerated with ethos-zero 41.0.0 (ab7a180).
The 1.2.4 review build had the same two greetings but a second generator
revision. It was never deployed; 1.2.5 uses the cohort’s single generator.
All seven Listener workspace members have the same release number. The pair
launcher inherits translator-serving’s clean SIGTERM/SIGINT exit (status 0);
a child ending first still fails the pair.

**Omitted digest edges.** No edge is omitted from either greeting. In the
store's historical reader, the generator reports three imports from
`previous.ethos`: `:crate:state:Audio`, `:crate:state:ImportedText` and
`:crate:state:DeliveryClaim`. Their Rust definitions come from
`state.ethos`, a Matrix, not a digest-exporting Signal or Library. The
names remain in the historical declaration; there is no fabricated digest
for that module and no claim that its Rust layout is attested. No other
omissions were reported.

(1.3.1 supersedes this entry's greeting values and omission list: the numbers
here are those of the m83j line alone.)

## 1.2.3 — no emission before the translator listens

The pair launcher starts the Nexus and the translator together and tells
neither when the other is up, so recovery could send its first emissions
before the translator had bound: each was refused as "the translator could not
be reached", a recovered job was marked failed after trying every backend, and
a recovered delivery was kept unpasted. The Nexus now watches its runtime
directory with inotify and reads the kernel's table of Unix sockets
(`/proc/net/unix`) at its start and after each entry made there, until the
translator's public socket listens. Every emission, recovery's and a live
request's alike, waits for that before its deadline starts. A watch that cannot
be made or read fails the start. Nothing connects to the translator to probe it.
Only `listener-nexus-engine` changes, to 1.2.3; the stored format is unchanged.

## 1.2.2 — the 1.1.0 types are frozen; the 1.1.0 fixture lives in listener-tests

The upgrade reads a 1.1.0 row with Listener 1.1.0's own types, declared in
`previous.ethos` and importing nothing, and converts them field by field into
the current types: every struct field is named and no match over a frozen
enum has a wildcard arm, so a field or an arm removed or renamed in a current
type, or a field added to a current struct, breaks the upgrade at compile time
instead of misreading the old row. An arm added to a current enum does not,
since no old row holds it. (This guarantee is stated as corrected in 1.3.0,
after audit sgav.) The stored format is
unchanged. The 1.1.0 store fixture, its writer and the tests that read it
moved to listener-tests. Only `listener-memory` changes, to 1.2.2; the other
crates stay at 1.2.0.

## 1.2.1 — the single crate from before version 1 is removed

The root `src/` and `tests/` held the single crate Listener was before its
workspace. Nothing built from them: the root `Cargo.toml` is a virtual workspace,
and no crate's source is under them. They are removed. No crate changes, so
every crate stays at 1.2.0 and every package builds byte for byte as before;
the checks that copy the whole tree (the Cargo.nix regeneration check and the
aggregate check) are rebuilt. (Corrected in 1.3.0, after audit sgav.)

## 1.2.0 — d827 and the train: the pair launcher, calls that carry their caller, the store in a Matrix

On Signal 13 (5864ab8), datom-codec 0.40 (740e59ca), protos 0.37
(e1d7e966), Ethos Zero 36 (e6081fcc), Nexus 0.15 with nexus-serving 0.10.1
(aaf1949), translator 834a40c with client 0.7.2, serving 0.9.6 and contract
0.2.0 at 86999b7, and matrix-engine
0.20.1 (5cae50a). The contracts are listener-library 0.3.0, signal-listener
1.0.2 and meta-signal-listener 1.1.0. Every crate of the workspace is 1.2.0.

The Nexus and the translator are started together by the shared pair
launcher, `listener-pair`:

```sh
listener-pair '<Place>' <nexus-executable> <translator-executable> \
  <frame-deadline-ms> <frame-capacity-bytes> <retry-delay-ms> <text-node-limit> <text-depth-limit>
```

It writes each its bootstrap on standard input and stops both when either
ends. The d827 Nexuses use `70000 8388608 25 1048576 64` for the five
integers. The Nexus executable takes no argument: it is a one-line wrapper
that runs `listener-nexus '<Startup>'`, and `listener-nexus` still starts
`listener-nexus-engine`. `Startup` is `Create.{ <publication-capacity>
<configuration> }` or `Open.<publication-capacity>`; the Place is no longer
in it, for the pair's Place is the place. `listener-translator` takes no
argument and keeps no settings.

The sockets are `listener.sock` and `listener-meta.sock` (the Nexus) and
`listener-translator.sock` and `listener-meta-translator.sock` (the
translator). Emissions go to `listener-translator.sock`; there is no
emission socket of its own. A pair stopped by TERM, or a process killed,
starts again in the same place with no file removed: the serving replaces a
socket left behind and refuses one that still answers. The Nexus's lease file
`listener-nexus.lock` is gone; a second Nexus is refused by the store's lock.

Calls carry their caller. The new crate `listener-wire` holds the call
envelopes, `public_call` and `meta_call`, each the ordinary or meta input
with the `Caller` the translator saw on its socket. The Nexus answers a call
only when that caller is its own user.

The bodies of the emissions moved from `listener-entry` to
`listener-emission`, under its `emitting` feature, and the Nexus links the
vocabulary alone. Each emission runs on a runtime of its own, on the
translator's connection thread. Listen is one emission, and its outcome is
the whole result.

For a user:

- The clients find the place in
  `${XDG_CONFIG_HOME:-$HOME/.config}/nexus/listener.datom`, holding
  `{ name }`. It was `listener-nexus.datom`; rename the file.
- A client takes exactly one datom. With none it prints a usage line and
  exits 2; it no longer prints its Signal schema.
- `Configure.Budget` takes a `TextBudget`, `{ NodeLimit DepthLimit }`, the
  two integers `DatomReadingBudget` held, in the same order. The Nexus keeps
  and answers the budget and it bounds nothing: the translator reads text
  within the limits of its bootstrap, the last two integers of the
  `listener-pair` line.

For an operator, replace the two launches, `listener-nexus` and
`listener-translator` with the place as an argument, by one `listener-pair`
line and a wrapper such as:

```sh
#!/bin/sh
exec /example/listener/bin/listener-nexus 'Open.256'
```

Deploy the Nexus, the translator and the clients together: the wire forms
changed, and an old and a new process do not understand one another.

**Not to be deployed until the hang-up ruling is built.** Nothing is pinned
to 1.2.0 before then. On the shared adapter an emission runs to its end on
the translator, which does not learn that its caller has gone, and the Nexus
cannot take back a call it has made. Two behaviours of 1.1.0 rested on that,
and 1.2.0 loses them:

- A paste past its desktop deadline is not killed. The job is retired at its
  `DesktopDeadline`, but the paste program goes on running: `Paste` carries
  no deadline, and nothing ends the emission when the Nexus stops waiting.
- Cancel closes the live session late. Cancel is answered at once, but the
  Listen emission goes on until its own end or stall, so the audio of a
  cancelled recording can go on reaching the speech service; its text is
  discarded.

Until the ruling, Stall, Listen's own Timeout and the long emission wait are
kept as they were. 1.3.2 builds the ruling.

The store changed from a `memory` file to a Matrix, `<State>/listener.matrix`
(matrix-engine, kernel schema 2). A 1.1.0 store, `<State>/listener.memory`,
is upgraded when the Matrix is first opened: the engine copies the file, the
row `state` of its table `listener` is read with the 1.1.0 types and asserted
once as the record, every job and setting kept. The 1.1.0 file is left as it
was, and from then on the record in the Matrix is the truth: going back to
1.1.0 reads the file as it was before the upgrade, with nothing done since.
If the upgrade is refused, the copy is removed and the next open reads the
1.1.0 file afresh. `Create` refuses a place that holds either file. A store of
schema 1 (1.0.x) must be opened by 1.1.0 first; 1.2.0 upgrades 1.1.0 stores
only.

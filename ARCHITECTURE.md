# Listener 1.3: one recording, two readers

A press asks the Nexus owner to begin a recording, when none is recording, or to end the recording job. The
owner serializes Matrix transitions, not microphone I/O, network requests,
or desktop calls. Each recording has its own start/stop task and completion
signal. A stop releases that job's recording slot immediately; the next
press need not wait for its audio to finish syncing or for text to arrive.

| Part | Responsibility |
| --- | --- |
| `listener-library`, `signal-listener`, `meta-signal-listener` | Shared values, ordinary operations, and runtime settings, the Wording among them; the typed `Failure`. |
| `listener-place` | The startup datom (`Create`, `Open`), the typed `StartFailure` a launch prints as a datom, the store's file name, the audio and live-file paths, and the runtime directory kept private to its user. |
| `listener-wire` | The Nexus's two call contracts: `public_call` and `meta_call`, each a call that carries its `Caller` with the ordinary or meta input, and the answer or a typed refusal (`ForeignCaller`, `Ownerless`). The Nexus's name, `listener`, which its sockets are named after. |
| `listener-memory` | Durable job state in a Matrix, backend selection, delivery order, retention, the validation of the Wording, the Matrix operations `Admit` and `Seal`, and the upgrade of a 1.3 record, a 1.2 record or a 1.1.0 store. |
| `listener-recording` | Capture from the configured Pulse server and source. Write Ogg Opus and, if selected, the same pre-encode samples as private interleaved f32le. A failed raw write does not terminate the Opus recording. The native recorder measures the loudest sample of each level interval in its `append` and sends each level as one datagram, a little-endian 32-bit integer, on its own socketpair, never blocking the Pulse loop; a reader that falls behind loses levels. |
| `listener-nexus-engine` | Serve the two Nexus sockets. Dispatch recording tasks, independent backend walks and ordered desktop delivery. Recover unfinished work and remove temporary streams. Read the levels while a capture runs and publish each to a third publisher, beside the jobs and the settings, which serves `Levels`; the one public socket carries both streams, the Dispatcher's stream state and change being sum types, `StreamState` and `StreamChange`, whose frames keep the stream they belong to. The Nexus links the emission vocabulary alone. |
| `listener-emission` | The emissions Listen, Transcribe, TranscribeSpan, Paste, Copy and Notify, and their outcomes; the rendering of a `Notice` with the Wording into the finished words Notify carries, and the list of the slots each phrase may hold. Its `emitting` feature holds how each is carried out: the service protocols, Opus decoding, live sessions and desktop programs. The Nexus uses the vocabulary alone and does not link these; credentials, protocol conversion and desktop programs stay in the translator. Each emission runs on a runtime of its own, on the translator's connection thread. |
| `listener-entry` | The shared translator's Listener, with the `emitting` bodies; the clients `listener` and `listener-meta`; the launchers `listener-nexus`, which starts the engine, `listener-translator` and `listener-pair`. |
| `listener-tests` (separate repository) | Exercise Matrix, the wire contracts and the running binaries using a private audio graph and loopback services. |

## The pair

`listener-pair` starts the Nexus and the translator together, hands each its bootstrap and stops both when either ends. A client sends one datom as text to the translator, which reads it within the bootstrap's text limits and carries it, with the caller it saw on its socket, to the Nexus. The Nexus answers a call only when that caller is its own user. The Nexus keeps every setting, the text budget included, and the translator keeps none: each emission carries what its body needs. The Nexus sends emissions to the translator's public socket, `listener-translator.sock`, and reads each outcome back. It begins nothing, neither its recovery nor its serving, before the translator it is paired with listens there: at its start it watches its runtime directory and reads the kernel's table of Unix sockets until a socket listening at that path is held by the translator's process, so the jobs it recovers are neither claimed nor refused for a translator still starting. A desktop emission (Paste, Copy, Notify) carries the `DesktopDeadline` and the Nexus does not time it: it awaits the translator's answer, with the desktop lock held, so no second paste starts while the first program lives. The translator runs a paste or copy program in a process group of its own, writes its input and awaits its end within the deadline, and at the deadline kills the whole group, reaps it and answers `DeadlineReached`; a notification's bus call is bounded by the same deadline. Only the deadline kills: a program left running by a dead peer completes. A paste answered `DeadlineReached` is uncertain, like one unanswered: Kept, not copied, not replayed. The Nexus tells its owner a reply is made as the answer is made, before the serving writes it to the client, so an action that follows a reply (BeginHearing, a prune) can begin before the client has its answer; 1.1.0 began it after the write. A second Nexus in the same place is refused by the store's lock, which the Nexus takes before it binds either socket. The sockets a stopped pair left behind are replaced when it starts again, by the serving both processes share (nexus-serving 0.12.0, through translator-serving 0.12.0); a socket that still answers is never replaced. Deploy the two together.

## Hearing

The walk starts at Began. A streaming backend reads the growing job stream
from its beginning. A file backend waits for the Opus file to close. Failure
advances to the next entry in the job's order. Recovery and Retranscribe
feed the kept Opus file to the chosen backend; stale raw files are not input.

A backend that answers with no words heard nothing, `Failure.NothingHeard`,
and the walk advances as for any failure.

Retranscribe requeues a settled job whose audio is kept, giving it the
configured `RetranscriptionDelivery` (the clipboard, `Copied`, on Ouranos)
in place of the delivery it was recorded with. The owner holds the caller's
answer by the job and makes it when the job settles: from Heard, when the
job is Exhausted (`Untranscribed`, each backend's failure), or from Handed,
when its text has been handed (`Transcribed`, the text and how it was
handed).

Each output file has its own ordered writer. A delayed Opus page sync does
not stop the microphone callback or the live writer. Each page can request a
sync; several requests may become durable together, and buffered audio can
grow while storage is slow. Began waits for capture and durable Opus headers,
not for the hearing walk. If the Nexus cannot prepare that walk, it keeps
recording and marks the job Failed once its audio is whole.

The live translator resamples and downmixes the audio, cuts it into spans at
configured pauses or the length limit, and sends chunks over one connection.
Commit acknowledgements give spans their provider item IDs. Text can arrive in
any order; it is joined in recording order. On reconnect, the ledger resends
unheard spans and the uncommitted tail. The handshake is time-bounded; an open
session may last the whole recording. The end mark starts the final wait. A Cancel erases the live files, the stream and its end mark. The stream is made before the Listen is sent and erased only when the job is heard or cancelled, so while a Listen runs, a stream gone means the job was withdrawn. The Listen watches the stream's directory through inotify from its first moment, so a withdrawal is seen when the kernel reports it, whatever the stream's cadence. Before any of the Listen's work, the watch is set and the stream looked for, so a Listen whose stream is already gone makes no credential call and no connection. The stream is looked for again after the kernel's queue of events overflowed; a stream known to be gone, its name or its directory missing, is a withdrawal, and a look that is refused or fails otherwise knows nothing. A watch that cannot be set or read is printed on the Translator's standard error as a `WatchLoss` datom (`emission.ethos`), and the stream is then looked for once a chunk. It drops the Listen wherever it stands: in its credential call, in the service's handshake, in a write or a reconnection. It answers `LiveAudioUnreadable` without waiting out the stall; its connection closes, no sound is sent after, and it is not opened again. The credential program that starts a Listen is bounded by the backend's timeout, as in Transcribe.
Listen is one emission, and its outcome is the whole result. The Nexus starts
its response timer, the backend's timeout, at the end of the recording.

A span’s address is its first sample, count and rate on the unpadded mono
timeline. A final tail with no voiced samples is not committed. Only the
provider adapter adds silence to a short voiced final commit.
A rejected span is returned as an address, alongside the other spans’ completed
text. The walk sends TranscribeSpan for missing addresses only. Its source is
the same live PCM or kept Opus that supplied those samples; no audio crosses
the emission socket. Each fallback keeps the positions it heard. The walk
joins them once all positions have text. If the live session breaks mid-recording,
it also returns the first sample beyond those spans. The next live backend
can follow that suffix while capture continues; a file backend reads it from
the finalized Opus, even if the raw writer failed.

The two readers share file locations, not audio messages. Ordinary Signal
carries job operations; meta Signal changes configuration; neither carries PCM.
See [the run and configuration examples](README.md).

## The words

No sentence a person reads is written in the code. The Nexus keeps the words
in its configuration, the `Wording`, set through meta and stored in the Matrix.
A body that fails returns a typed `Failure`, its words from the world (an OS
error, a provider's message, an exit status) as a `Detail`; the Nexus stores
the failure typed in the job's tries. When it notifies, the Nexus renders the
`Notice` with the Wording it keeps at that moment: each phrase is its parts
joined, `Said` words as they are and each slot filled from the notice (the
job, the backend, the failure said by its own phrase, the failure's detail,
an HTTP status). Nothing parses text. Notify carries the finished application
name, title and body, and the translator shows them, escaping the body's
markup characters. One list beside the rendering names the slots each phrase
may hold, and the store refuses a Wording with any other, whether it is set or
brought in by a Create. The calls refused before their contract and the
failures to start are typed too, printed as their datoms.

## What is checked at the greeting

`listener-wire` owns two generated Signal Inputs. Each greets with its
`Greeting::GREETING`, the digest of the `Input` composed with that of the
`Output`, each composing the digests of the types it names, not a hash of the
outer file alone.
The translator and any direct query client must agree with the Nexus on the
wrapper, Caller and inner contract; a changed listener-library thus reaches
both greetings. Ordinary and meta still have separate roots. See UPGRADES.md
for the old and new values and the joint deployment boundary.

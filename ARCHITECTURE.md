# Listener: one recording, two readers

A press asks the Nexus owner to begin a recording, when none is recording, or to end the recording job. The
owner serializes Matrix transitions, not microphone I/O, network requests,
or desktop calls. Each recording has its own start/stop task and completion
signal. A stop releases that job's recording slot immediately; the next
press need not wait for its audio to finish syncing or for text to arrive.

| Part | Responsibility |
| --- | --- |
| `listener-library`, `signal-listener`, `meta-signal-listener` | Shared values, ordinary operations, and runtime settings; the typed `Failure`. |
| `listener-place` | The startup datom (`Create`, `Open`), the store's file name, the audio and live-file paths, and the runtime directory kept private to its user. |
| `listener-wire` | The Nexus's two call contracts: `public_call` and `meta_call`, each a call that carries its `Caller` with the ordinary or meta input, and the answer or a typed refusal (`ForeignCaller`, `Ownerless`). The Nexus's name, `listener`, which its sockets are named after. |
| `listener-memory` | Durable job state in a Matrix, backend selection, delivery order, retention, the Matrix operations `Admit` and `Seal`, and the upgrade of a record of the format before this one. |
| `listener-recording` | Capture from the configured Pulse server and source. Write Ogg Opus and, if selected, the same pre-encode samples as private interleaved f32le. A failed raw write does not terminate the Opus recording. The native recorder measures the loudest sample of each level interval in its `append` and sends each level as one datagram, a little-endian 32-bit integer, on its own socketpair, never blocking the Pulse loop; a reader that falls behind loses levels. |
| `listener-nexus-engine` | Serve the two Nexus sockets. Dispatch recording tasks, independent backend walks and ordered desktop delivery. Recover unfinished work and remove temporary streams. Read the levels while a capture runs and publish each to a third publisher, beside the jobs and the settings, which serves `Levels`; the one public socket carries both streams, the Dispatcher's stream state and change being sum types, `StreamState` and `StreamChange`, whose frames keep the stream they belong to. The Nexus links the emission vocabulary alone, reads no datom and holds no word a person reads. |
| `listener-emission` | The emissions Hear, Paste, Copy and Notify, and their outcomes. Its `emitting` feature holds how each is carried out, which the translator alone links: the service protocols, Opus decoding, live sessions, the programs run through the translator library's process call, and the words of a notice, read from the file the translator is started with. |
| `listener-entry` | The shared translator's Listener, with the `emitting` bodies; the clients `listener` and `listener-meta`; the launchers `listener-nexus`, which starts the engine, `listener-translator` and `listener-pair`. |
| `listener-tests` (separate repository) | Exercise Matrix, the wire contracts and the running binaries using a private audio graph and loopback services. |

## The pair

`listener-pair` starts the Nexus and the translator together, hands each its bootstrap and stops both when either ends. A client sends one datom as text to the translator, which reads it within the bootstrap's text limits and carries it, with the caller it saw on its socket, to the Nexus. The Nexus answers a call only when that caller is its own user. The Nexus keeps every setting and the translator keeps none: each emission carries what its body needs. The Nexus sends emissions to the translator's public socket, `listener-translator.sock`, and reads each outcome back. It begins nothing, neither its recovery nor its serving, before the translator it is paired with listens there: at its start it connects to that socket until the kernel names the paired process as the one behind it, so the jobs it recovers are neither claimed nor refused for a translator still starting. The Nexus times no emission: it awaits the outcome, or the end of the translator's connection. It holds the desktop lock over a paste and a copy, so no second paste starts while the first program lives. The translator runs a paste or copy program in a process group of its own, gives it the text and awaits its end within the `DesktopDeadline`; at the deadline it kills the whole group and the emission goes `Unanswered`. A notification's bus call is bounded by the same deadline. A paste that went unanswered is uncertain: Kept, not copied, not replayed. The Nexus tells its owner a reply is made as the answer is made, before the serving writes it to the client, so an action that follows a reply (BeginHearing, a prune) can begin before the client has its answer. A second Nexus in the same place is refused by the store's lock, which the Nexus takes before it binds either socket. The sockets a stopped pair left behind are replaced when it starts again, by the serving both processes share; a socket that still answers is never replaced. Deploy the two together.

## Hearing

The walk starts at Begun. A streaming backend reads the growing job stream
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
grow while storage is slow. Begun waits for capture and durable Opus headers,
not for the hearing walk. If the Nexus cannot prepare that walk, it keeps
recording and marks the job Failed once its audio is whole.

The live translator resamples and downmixes the audio, cuts it into spans at
configured pauses or the length limit, and sends chunks over one connection.
Commit acknowledgements give spans their provider item IDs. Text can arrive in
any order; it is joined in recording order. On reconnect, the ledger resends
unheard spans and the uncommitted tail. The handshake is time-bounded; an open
session may last the whole recording. The end mark starts the final wait. A Cancel erases the live files, the stream and its end mark. The stream is made before the live Hear is sent and erased only when the job is heard or cancelled, so while it runs, a stream gone means the job was withdrawn. The translator watches the stream's directory through inotify from its first moment, so a withdrawal is seen when the kernel reports it, whatever the stream's cadence. Before any of the work, the watch is set and the stream looked for, so a Hear whose stream is already gone makes no credential call and no connection. The stream is looked for again after the kernel's queue of events overflowed; a stream known to be gone, its name or its directory missing, is a withdrawal, and a look that is refused or fails otherwise knows nothing. A watch that cannot be set or read is printed on the Translator's standard error as a `WatchLoss` datom (`emission.ethos`), and the stream is then looked for once a chunk. The work is dropped wherever it stands: in its credential call, in the service's handshake, in a write or a reconnection. It answers `LiveAudioUnreadable` without waiting out the stall; its connection closes, no sound is sent after, and it is not opened again. The credential program is bounded by the backend's timeout.
Hear is one emission for each backend, and its outcome is the whole result.

A span’s address is its first sample, count and rate on the unpadded mono
timeline. A final tail with no voiced samples is not committed. Only the
provider adapter adds silence to a short voiced final commit.
A rejected span is returned as an address, alongside the other spans’ completed
text. The next Hear carries them, and the translator asks its backend for the
missing addresses only. Its source is the same live PCM or kept Opus that
supplied those samples; no audio crosses the emission socket. Each fallback
keeps the positions it heard, and they are joined once all have text. If the live session breaks mid-recording,
it also returns the first sample beyond those spans. The next live backend
can follow that suffix while capture continues; a file backend reads it from
the finalized Opus, even if the raw writer failed.

The two readers share file locations, not audio messages. Ordinary Signal
carries job operations; meta Signal changes configuration; neither carries PCM.
See [the run and configuration examples](README.md).

## The words

No sentence a person reads is written in the code, and none is in the Nexus. A
body that fails returns a typed `Failure`, its words from the world (an OS
error, a provider's message, an exit status) as a `Detail`; the Nexus stores
the failure typed in the job's tries. When it notifies, it sends the typed
`Notice`: what happened, with the try, the failing or the cause. The
translator finds the title and the whole sentence for it in the words file it
was started with, fills in the backend's name and the detail, and shows them,
escaping the body's markup characters. The calls refused before their contract
are typed too, printed as their datoms.

## What is checked at the greeting

`listener-wire` owns two generated Signal Inputs. Each greets with its
composed public- or meta-call digest, not a hash of the outer file alone.
The translator and any direct query client must agree with the Nexus on the
wrapper, Caller and inner contract; a changed listener-library thus reaches
both greetings. Ordinary and meta still have separate roots. See UPGRADES.md
for the old and new values and the joint deployment boundary.

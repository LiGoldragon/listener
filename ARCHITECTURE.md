# Listener

A press asks the Nexus owner to begin a recording, when none is recording, or to end the recording job. The
owner serializes Matrix transitions, not microphone I/O, network requests,
or desktop calls. Each recording has its own start/stop task and completion
signal. A stop releases that job's recording slot immediately; the next
press need not wait for its audio to finish syncing or for text to arrive.

| Part | Responsibility |
| --- | --- |
| `listener-library`, `signal-listener`, `meta-signal-listener` | Shared values, ordinary operations, and runtime settings; the typed `Failure`. |
| `listener-place` | The startup datom (`Create`, `Open`), the store's file name, the audio path, and the runtime directory kept private to its user. |
| `listener-wire` | The Nexus's two call contracts: `public_call` and `meta_call`, each a call that carries its `Caller` with the ordinary or meta input, and the answer or a typed refusal (`ForeignCaller`, `Ownerless`). The Nexus's name, `listener`, which its sockets are named after. |
| `listener-memory` | Durable job state in a Matrix, backend selection, delivery order, retention, the Matrix operations `Admit` and `Seal`, and the upgrade of a record of the format before this one. |
| `listener-recording` | Capture from the configured Pulse server and source. Write Ogg Opus. The native recorder measures the loudest sample of each level interval in its `append` and sends each level as one datagram, a little-endian 32-bit integer, on its own socketpair, never blocking the Pulse loop; a reader that falls behind loses levels. |
| `listener-nexus-engine` | Serve the two Nexus sockets. Dispatch recording tasks, independent backend walks and ordered desktop delivery. Recover unfinished work. Read the levels while a capture runs and publish each to a third publisher, beside the jobs and the settings, which serves `Levels`; the one public socket carries both streams, the Dispatcher's stream state and change being sum types, `StreamState` and `StreamChange`, whose frames keep the stream they belong to. The Nexus links the emission vocabulary alone, reads no datom and holds no word a person reads. |
| `listener-emission` | The emissions Hear, Paste, Copy and Notify, and their outcomes. Its `emitting` feature holds how each is carried out, which the translator alone links: the service protocols, Opus decoding, live sessions, the programs and the call of each, and the words of a notice, read from the file the translator is started with. |
| `listener-entry` | The shared translator's Listener, with the `emitting` bodies; the clients `listener` and `listener-meta`; the launchers `listener-nexus`, which starts the engine, `listener-translator` and `listener-pair`; `listener-compile`, which makes the programs from their datom before the first start. |
| `listener-tests` (separate repository) | Exercise Matrix, the wire contracts and the running binaries using a private audio graph and loopback services. |

## The pair

`listener-pair` starts the Nexus and the translator together, hands each its bootstrap and stops both when either ends. A client sends one datom as text to the translator, which reads it within the bootstrap's text limits and carries it, with the caller it saw on its socket, to the Nexus. The Nexus answers a call only when that caller is its own user. The Nexus keeps every setting but one: which programs are called is the translator's own, set on its `tuning` socket and read at each call. No path of a program is in an emission. The Nexus sends emissions to the translator's public socket, `listener-translator.sock`, and reads each outcome back. It begins nothing, neither its recovery nor its serving, before the translator it is paired with listens there: at its start it connects to that socket until the kernel names the paired process as the one behind it, so the jobs it recovers are neither claimed nor refused for a translator still starting. The Nexus times no emission: it awaits the outcome, or the end of the translator's connection. It holds the desktop lock over a paste and a copy, so no second paste starts while the first program lives. The translator runs a paste or copy program in a process group of its own, gives it the text and awaits its end within the `DesktopDeadline`; at the deadline it kills the whole group. Every way a call can end has a name, and the Nexus answers and tells it by that name. A text that was not pasted is kept, with why: it is not copied, and not pasted again. The Nexus tells its owner a reply is made as the answer is made, before the serving writes it to the client, so an action that follows a reply (BeginHearing, a prune) can begin before the client has its answer. A second Nexus in the same place is refused by the store's lock, which the Nexus takes before it binds either socket. The sockets a stopped pair left behind are replaced when it starts again, by the serving both processes share; a socket that still answers is never replaced. Deploy the two together.

## Hearing

`Hear` is one emission for each backend: the kept Opus file, whether it is `Whole` or `Growing`, and the
backend. Its outcome is the text or the failure. The Nexus asks the backends of the `Order` one after the other
until one gives a text; a backend that answers with no words has failed, `Failure.NothingHeard`.

The walk starts at Begun. A streaming backend follows the file while the recorder writes it, a file backend is
asked when the recording has ended; both hear the same file, and so does Recovery and Retranscribe. The end mark
of the Opus stream says that the recording has ended. A file that has none and has not grown for the `Stall` fails
the try, `StreamStalled`.

The sound is decoded by Opus at the rate of the service and sent over one connection, with one commit at its end.
Opening, each message and the wait for the text after the commit are each bounded by the backend's timeout.

Each page of the Opus file can request a sync, which does not stop the microphone callback; several requests may
become durable together. Begun waits for capture and durable Opus headers, not for the hearing.

Retranscribe requeues a settled job whose audio is kept, giving it the configured `RetranscriptionDelivery` in
place of the delivery it was recorded with. The owner holds the caller's answer by the job and makes it when the
job settles: `Untranscribed`, with each backend's failure, or `Handed`, with the text and how it was handed.

The sound is in a file and never in a message: ordinary Signal carries job operations, meta Signal changes
configuration. See [the run and configuration examples](README.md).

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

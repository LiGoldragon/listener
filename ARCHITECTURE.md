# Listener

A press asks the Nexus owner to begin a recording, when none is recording, or to end the recording job. The
owner serializes Matrix transitions, not microphone I/O, network requests,
or desktop calls. Each recording has its own start/stop task and completion
signal. A stop releases that job's recording slot immediately; the next
press need not wait for its audio to finish syncing or for text to arrive.

| Part | Responsibility |
| --- | --- |
| `listener-library`, `signal-listener`, `meta-signal-listener` | Shared values, ordinary operations, and runtime settings; the typed `Failure`. |
| `listener-memory` | Durable job state in a Matrix, backend selection, delivery order, retention, the Matrix operations `Admit` and `Seal`, and the upgrade of a record of the format before this one. |
| `listener-recording` | Capture from the configured Pulse server and source. Write Ogg Opus. The native recorder measures the loudest sample of each level interval in its `append` and sends each level as one datagram, a little-endian 32-bit integer, on its own socketpair, never blocking the Pulse loop; a reader that falls behind loses levels. |
| `listener-nexus` | Serve the two sockets of the Nexus, in Signal. Dispatch recording tasks, independent backend walks and ordered desktop delivery. Recover unfinished work. Read the levels while a capture runs and publish each to a third journal, beside the jobs and the settings, which serves `Levels`. The Nexus links the emission vocabulary alone, reads no datom and holds no word a person reads. |
| `listener-emission` | The emissions Hear, Paste, Copy and Notify, and their outcomes. Its `emitting` feature holds how each is carried out, which the translator alone links: the service protocols, Opus decoding, live sessions, the programs and the call of each, and the words of a notice, read from `words.datom`. |
| `listener-translator` | The translator: it serves datoms to clients and emissions to the Nexus, with the `emitting` bodies, and its `tuning`. Beside it, `listener-create`, which makes the store, and `listener`, which says one datom to a socket. |
| `listener-tests` (separate repository) | Exercise Matrix and the running binaries using a private audio graph and loopback services. |

## Two programs in one place

The Nexus and the translator are two programs that run in one directory, find each other's sockets there by name, and are each started by itself. What they say to each other is Signal, a length and then the value, on a connection for each question: an input to `nexus` and `nexus-meta`, an emission to `translator`. The translator's first bytes tell it a Signal from a datom. Nothing is said before the value, and no caller is in it: the directory's mode keeps other users out.

The Nexus starts by opening the store, which the database lets one program hold; it then makes its sockets, and last takes up what a stop left unfinished, so that nothing can fail after it has claimed a text. It waits for no translator: whoever starts them has the translator listening first. It keeps every setting but one: which programs are called is the translator's own, set on its `tuning` socket and read at each call, and no path of a program is in an emission.

An emission is asked on a connection of its own, and its outcome read back. One that nobody took is `Unsubmitted`; one whose translator ended is `Unanswered`. The Nexus times no emission. It holds the desktop lock over a paste and a copy, so no second paste starts while the first program lives. The translator runs a paste or copy program in a process group of its own, gives it the text and awaits its end within the `DesktopDeadline`; at the deadline it kills the whole group. Every way a call can end has a name, and the Nexus answers and tells it by that name. A text that was not pasted is kept, with why: it is not copied, and not pasted again.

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
translator finds the title and the whole sentence for it in `words.datom`, fills in the backend's name and the detail, and shows them.

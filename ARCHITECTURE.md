# Listener 1.1: one recording, two readers

A press asks the Nexus owner to turn the current recording on or off. The
owner serializes Matrix transitions, not microphone I/O, network requests,
or desktop calls. Each recording has its own start/stop task and completion
signal. A stop releases that job's recording slot immediately; the next
press need not wait for its audio to finish syncing or for text to arrive.

| Part | Responsibility |
| --- | --- |
| `listener-library`, `signal-listener`, `meta-signal-listener` | Shared values, ordinary operations, and runtime settings. The clients describe the contracts they actually use. |
| `listener-memory` | Durable job state, backend selection, delivery order, retention and schema upgrade. |
| `listener-recording` | Capture from the configured Pulse server and source. Write Ogg Opus and, if selected, the same pre-encode samples as private interleaved f32le. A failed raw write does not terminate the Opus recording. |
| `listener-nexus-engine` | Dispatch recording tasks, independent backend walks and ordered desktop delivery. Recover unfinished work and remove temporary streams. |
| `listener-emission`, `listener-entry` | Define and serve Listen, Transcribe, TranscribeSpan, Paste, Copy and Notify. Credentials, protocol conversion and desktop programs stay in the translator. |
| `listener-tests` (separate repository) | Exercise Matrix, the wire contracts and the running binaries using a private audio graph and loopback services. |

## Hearing

The walk starts at Began. A streaming backend reads the growing job stream
from its beginning. A file backend waits for the Opus file to close. Failure
advances to the next entry in the job's order. Recovery and Retranscribe
feed the kept Opus file to the chosen backend; stale raw files are not input.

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
session may last the whole recording. The end mark starts the final wait.
Dropping the emission disconnects the translator session.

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

# Listener 1.1.0

Listener records a microphone to its own Ogg Opus job file, tries the configured speech services in order, then hands the verbatim transcript to the desktop. The Nexus owns capture, durable job state and scheduling. The Translator owns text, credentials, HTTP and desktop calls. Their connections carry typed Signal; the audio stays on disk.

## Run an isolated place

Build `packages.x86_64-linux.default`. Its `bin` directory contains `listener-nexus`, `listener-translator`, `listener` and `listener-meta`. The Nexus launcher replaces itself with the typed engine; the launch PID is the engine PID.

The two services each take one startup datom. `Place` is `{ name absoluteRuntime absoluteState }`. For the clients to reach it, put `{ name }` in `${XDG_CONFIG_HOME:-$HOME/.config}/nexus/listener-nexus.datom` and use `$XDG_RUNTIME_DIR/nexus/name` as its runtime directory. The clients read only those three environment variables for routing. They take one datom, or no arguments to display their Signal schema.

- `listener-nexus 'Create.{ <place> <publication-capacity> <configuration> }'` creates a fresh store and starts serving. It refuses to replace an existing store.
- `listener-nexus 'Open.{ <place> <publication-capacity> }'` serves an existing store with its persisted configuration. The publication capacity is a positive in-memory backlog setting, independent of the store.
- `listener-translator '<place>'` serves the ordinary, meta and emission sockets. Start it before opening existing work that should resume external effects immediately.
- `listener 'Toggle'` starts a recording, or releases the current recording immediately. A stream-capable job starts hearing as soon as its microphone is taken; a file-only job waits for its Opus file to close. `listener 'Subscribe'` opens on the retained non-Delivered jobs. `Subscribed.Changed` updates that view; `Subscribed.Lagged` replaces it with a full snapshot. The meta subscription follows the same framing for settings.

Memory is `<State>/listener.memory`, with the table `listener` and record key `state` in schema 2. Opening a schema-1 store upgrades it by atomic replacement, preserving its jobs and settings. New streaming settings come from the packaged migration profile; they can be changed through the meta client. Kept audio is `<AudioDirectory>/<JobId>.opus`. Audio and text age out independently. Existing stores from the legacy Listener are outside this format.

## Positional configuration

The initial configuration is the `Configuration` from `listener-library` at the runtime's Cargo pin. The immutable ordinary and meta Signal declarations, also printed by the clients, come from the pinned `signal-listener` and `meta-signal-listener` crates. This example uses a private Pulse fixture, one loopback HTTP fixture and dummy credential and desktop programs; set paths and the source to your fixture's values.

```datom
{
  [ { fixture OpenAiTranscription http://127.0.0.1:8123 fixture-model fixture-key en «Transcribe all words exactly as heard.» 20 } ]
  [ fixture ]
  Pasted AsRecorded Forever Forever [ Listener ] 32 Named.fixture.monitor 50
  /example/paste /example/copy /example/read-key /example/state/audio
  /example/state/live { -50 600 30 « » } 5 3 2 5
  { 65536 32 }
  { Named.«unix:/example/runtime/pulse.sock» Listener 48000 Mono
    3840 15360 8 TwentyMilliseconds Voice Variable 5 Voice Automatic
    Disabled Disabled 0 2 SyncEachPage Interrupt }
}
```

The recording settings above, in order, are Pulse server and application name, sample rate and channels, capture fragment and buffer bytes, pending PCM frames, Opus frame duration, application, bitrate control, complexity, signal, bandwidth, discontinuous transmission, forward error correction, expected loss percentage, packets per page, durability, and gap handling.

Set backends and their order separately using `listener-meta 'Configure.Backend.{ ... }'` and `listener-meta 'Configure.Order.[ ... ]'`. Terms use `Configure.AddTerm.Term` and `Configure.RemoveTerm.Term` with the term in the payload. `Configure.Delivery.Pasted`, `Copied` and `Kept` select delivery. `Configure.Source.Named.fixture.monitor` selects a named Pulse source. Configure the companion `RecordingSettings.PulseServer` for the fixture's own daemon.

## External boundaries

The secret program is called with the configured secret-entry name as its sole argument and supplies the key on standard output. Paste and copy programs take no arguments; they read the exact UTF-8 transcript from standard input. Their exit status is the observed outcome. Typed notifications use the desktop session's `org.freedesktop.Notifications.Notify`; a successful method reply carries the notification ID.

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

The three protocol values are the service's sample rate in Hz, chunk length in milliseconds, and provider minimum final span in milliseconds. The migration profile seeds OpenAI at 100 ms, based on the [provider error reporting a 100 ms minimum](https://community.openai.com/t/realtime-gpt-socket-closes-with-code-1005-after-greeting-despite-valid-input-audio-commits/1365511); that seed is replaceable by measurement. Zero remains valid for providers without a duration minimum; adapters pad only when configured. Segmenting specifies the quiet threshold in dBFS, pause in milliseconds, longest segment in seconds, and the exact text between segments. The remaining deadlines and stall are in seconds. Choose a dedicated private live directory.

When a selected backend can stream, the recorder writes interleaved f32le samples to `<LiveDirectory>/<JobId>.pcm` as it writes the retained Opus file. The translator follows the PCM without holding the recorder. It commits at pauses and joins the service's completed items in stream order. There is one final transcript and one desktop handoff, not partial text in the focused application. The empty `.end` file marks the final sample; both live artifacts are removed when no longer needed.

If a live connection fails before hearing any spans, the next live backend can start from the beginning. A batch backend waits for the recording to finish. If the provider rejects an individual span, the walk keeps completed text in place and sends only the missing spans to the next backend. Each adapter receives original audio, not the first adapter’s padding. A streaming adapter adds its own silence only to finish a short final commit; a batch adapter receives the unpadded span as a PCM WAV. If a live session stops after some spans were heard, a later live backend can follow the unheard suffix before you stop. A file backend reads that suffix from the finalized Opus recording, even if the raw stream stalled. A final tail that was quiet throughout is not uploaded. Mixed results are joined in stream order; the transcript names the backend that finished the walk, with no single provider item ID.

`Retranscribe` and crash recovery use kept Opus, not an abandoned live stream. Neither fallback, a hung desktop call, nor a previous recording's finalization prevents the next press from starting a job. The translator decodes Opus in-process; no Python helper or FFmpeg executable is needed.

For the service's expected session and event fields see the [OpenAI Realtime transcription guide](https://developers.openai.com/api/docs/guides/realtime-transcription).

## Recovery

Open repairs the tail of an interrupted Ogg recording through the last complete sound page and re-hears retained Recording and Transcribing jobs. Unfinished attempts may recur; a completed hearing commits its transcript and preceding failures together. A persisted outstanding delivery claim is atomically settled as Kept on open: the desktop effect may already have happened. It is never replayed automatically; Recall is explicit. When several jobs are already Waiting behind an occupied claim, they drain in recording order even under AsReady; AsReady can claim an idle handoff without waiting for an earlier transcription.

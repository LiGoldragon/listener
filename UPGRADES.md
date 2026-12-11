# Upgrades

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
kept as they were.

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

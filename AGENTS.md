# Agent Instructions - Listener

Listener version 1 is a speech-to-text runtime: the Nexus (`listener-nexus`) owns recording, job state and scheduling; the Translator (`listener-translator`) owns text, credentials, network and desktop calls; `listener` and `listener-meta` are thin clients. `README.md` shows how to run it, `ARCHITECTURE.md` how it is built.

## Rules

- Use Jujutsu for version control and Nix for build and test entry points.
- Contracts are in `listener-library`, `signal-listener` and `meta-signal-listener`; keep none of them here.
- Edit `ethos/*.ethos`, not generated Rust. `build.rs` checks that the committed generation matches.
- Tests go in `listener-tests`, which runs against a private PipeWire graph reached through its private Pulse-compatible socket and never a real microphone.
- Write no configuration value in code: a rate, chunk, deadline, address, model or name is a field of `Configuration`.
- Keep the clients thin: they send one datom and print the reply.
- Run heavy builds and tests on Prometheus: `ssh prometheus.goldragon.criome '...'`.

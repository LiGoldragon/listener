# skills - listener

Before editing this repository, read the component-architecture, contract-repository, Rust, Nix and testing discipline named by the primary workspace.

- Typed contracts live in their own repositories: `listener-library`, `signal-listener`, `meta-signal-listener`. Change a contract there, then move the pin here.
- Ethos-declared crates keep source in `ethos/`; `build.rs` regenerates the Rust and fails when `src/generated.rs` differs. Never edit generated code.
- Tests live in `listener-tests`. A test never opens a real microphone: recording scenarios prove a private PipeWire graph and explicit Pulse-compatible socket before Toggle.
- Configuration values (rates, chunks, deadlines, addresses, names) are datom fields of the configuration, never literals in code.
- The owner never awaits a recording, hearing or delivery inline.
- Heavy builds and tests run on Prometheus.

Read `ARCHITECTURE.md` for the crates and the life of a job.

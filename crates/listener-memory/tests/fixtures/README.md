# Fixtures

`listener-1.1.0/listener.memory` is a store written by Listener 1.1.0: the
kernel file `<state>/listener.memory`, one table `listener`, one row `state`,
kernel schema 2.

It was made by `writer-1.1.0`, a crate on 1.1.0's own graph (listener 44d56b9,
listener-library 4b267c0, translator 20de302, nexus 681a99b), outside the
workspace because that graph cannot share a lock with the train. The writer
calls 1.1.0's own `MemoryDefinition::create` and `execute`. To make the file
again:

```sh
cargo update -p redb --precise 4.3.0    # 1.1.0's lock; any redb 4 reads it
cargo run -- /some/empty/directory/listener.memory
```

then copy the file here. The store tests copy it to a scratch directory and
open `listener.matrix` beside it.

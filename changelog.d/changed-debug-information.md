- Debug builds keep the line tables of the workspace's crates only, not the rest of their debug
  information: building the tests from nothing takes about a fifth less time, and the target
  directory loses more than a third. `cargo build --profile debugging` gives a debugger all of it
  ([ADR-0385](../docs/adr/0385-debug-builds-with-line-tables-only-a-profile-for-the-debugger.md)).

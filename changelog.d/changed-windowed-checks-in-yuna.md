- The windowed checks and the game's runs of `scripts/check.sh` run in a headless Yuna rather than
  a headless Weston, its seat taking virtual keys and pointer: uwui-desktop's `rest` test clicks
  the `application` example's *Add* and types into its field as a person. Yuna is in the
  development shell, pinned in `flake.lock`; Weston stays, for the series of compositors
  ([ADR-0321](docs/adr/0321-m6d9a3a2-cut-in-five-agents-attach-through-sockets-and-pipes-asked-each-time-or-granted-marked-and-named-the-windowed-checks-in-yuna.md)).

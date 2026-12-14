- The development channel is uwui's, `uwui-channel`, under MIT OR Apache-2.0: a game listens at a
  Unix socket in `$XDG_RUNTIME_DIR/uwui-agents`, or at a named pipe on Windows, the user's alone,
  rather than on `127.0.0.1`; a connection of another user's process is closed before its hello. Its
  token is given in `UWUI_AGENT_TOKEN`, no longer `SLIME_DEV_TOKEN`, and the game announces
  `uwui-agent-channel <address>`. A game on Linux without `XDG_RUNTIME_DIR` does not listen, and
  none listens on macOS yet
  ([ADR-0321](docs/adr/0321-m6d9a3a2-cut-in-five-agents-attach-through-sockets-and-pipes-asked-each-time-or-granted-marked-and-named-the-windowed-checks-in-yuna.md)).

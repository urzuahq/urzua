# The edit entry agent-harness-kit prints

Unedited output of `agent-harness-kit settings claude-code`, run in an empty folder, so with the default
timeout. Built with `cargo build --locked` from urzuahq/agent-harness-kit at:

- `0.2.0.json`: commit 5f4a5bcc, version 0.2.0.
- `with-watcher.json`: commit fdcf554e, a later form that also stops a kit that hangs and adds an entry
  of its own for the start of a session.

Both hold urzua's edit hook command. When that command changes, print them again with a kit that carries
the changed one.

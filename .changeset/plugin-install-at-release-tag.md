---
default: patch
closes: [MILE-379]
---

The adoption guide installs the agent plugin at the release tag of the installed `urzua` (`claude plugin marketplace add urzuahq/urzua@v<version>`), so the plugin's hooks match the binary instead of coming from the default branch. A plugin added without a tag can call `urzua harness hook` with an event or argument the installed release lacks, and a failing hook refuses edits where a guardrail sets `on_unjudged: deny`. To move an existing install, remove the marketplace (which uninstalls the plugin), add it again at your binary's tag, then install the plugin again.

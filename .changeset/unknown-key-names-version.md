---
default: patch
closes: [MILE-346]
---

An unknown key in `.urzua/config.yaml` now says that a newer urzua may understand it, names the running version, and says how to see the installed version and where releases are listed. A repository whose config is a release ahead of one person's or one CI job's binary can now tell that from a misspelt key; the key's line and the expected-fields list are still shown.

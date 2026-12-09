---
default: patch
closes: [BUG-259]
---

The `x86_64-unknown-linux-gnu` release binary is built against glibc 2.31, so it runs on Ubuntu 20.04, Debian 11, RHEL 9 and later. Earlier releases needed glibc 2.39 and failed to start on older distributions. The archive name is unchanged.

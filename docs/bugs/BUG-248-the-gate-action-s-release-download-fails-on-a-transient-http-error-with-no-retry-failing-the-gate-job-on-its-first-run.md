---
Stable-Id: 01M8RF0AHGC31X0N9B12BZTA9P
Status: Open
Found-in: "urzua-gate action pinned at v0.4.7, this repository's gate (pinned release) job on 2026-12-01 (run 46610233041): curl exited 22 with HTTP 618 downloading the release archive; the same failure was reported on first runs of the gate pinned at v0.4.15, each passing on a re-run"
Realized-by:
---
# 248 — The gate action's release download fails on a transient HTTP error with no retry, failing the gate job on its first run

## What was wrong

`.github/actions/urzua-gate/install.sh` downloads the pinned release archive with a single `curl -fsSL -o "$archive" "$url" || fail "could not download $url"` (line 44). A transient HTTP error from the release download fails that one request, and with it the install step. The gate job then fails, and the later steps (`run urzua check`, `report findings`, `verdict`) are skipped. The pull request shows a failed gate that says nothing about its records.

This repository's gate (pinned release) job failed this way on 2026-12-01 in run 46610233041, with "curl: (22) The requested URL returned error: 618". The same failure was reported on the first runs of other pull requests with the gate pinned at v0.4.15, and each passed on a re-run. The release download in the action's `install.sh` is a single `curl -fsSL` with no retry, where `scripts/install.sh` already passes `--retry 2`.

## Why nothing caught it

The action's tests (`test.sh`) give the install a local archive or a stub, never a server that fails some requests and then succeeds. A transient failure was never exercised, so a single attempt looked enough.

## Fix (planned, after 0.4.19)

Retry the download with backoff: a few attempts with growing waits, retrying a 5xx, a non-standard status such as 618, or a connection error, and failing at once on a 404, since a missing release is not transient. Verification of the archive (sha256, provenance) is unchanged and still runs on the downloaded file. Add a test to `test.sh` that serves a failure and then the archive, and expects the install to succeed. The change is to a protected path, so it ships as a guarded pull request.

## References

- `.github/actions/urzua-gate/install.sh`, line 44.
- `.github/actions/urzua-gate/test.sh`.

> **Revision log**
>
> | Date | Change | Class |
> |---|---|---|
> | 2026-12-01 | Initial record, `Status: Open`. **Why:** seen in this repository's gate job and reported through the org orchestrator for first runs elsewhere; the fix is planned after 0.4.19. | **structural** |

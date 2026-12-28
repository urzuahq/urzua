#!/usr/bin/env bash
# Recorded-fixture tests for the urzua-gate action's scripts: rendering,
# update-in-place commenting, the history precondition and the installer's
# refusals. No network: the installer reads a file:// release tree and a fake
# `gh` stands in for the GitHub API and attestation verifier.
set -uo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fails=0
pass() { echo "ok   $1"; }
flunk() { echo "FAIL $1" >&2; fails=$((fails + 1)); }
expect() { # name, condition exit status
  if [ "$2" -eq 0 ]; then pass "$1"; else flunk "$1"; fi
}

# A fake gh: logs every call; `api` answers from FAKE_COMMENTS and can fail;
# `attestation verify` fails when FAKE_ATTEST=fail.
mkdir -p "$tmp/fakebin"
cat >"$tmp/fakebin/gh" <<'GH'
#!/usr/bin/env bash
echo "$*" >>"$FAKE_GH_LOG"
case "$1" in
  attestation) [ "${FAKE_ATTEST:-ok}" = "ok" ]; exit $? ;;
  api)
    [ "${FAKE_API:-ok}" = "fail" ] && { echo "HTTP 403" >&2; exit 1; }
    case "$*" in
      *"/pulls/"*"/reviews"*) cat "$FAKE_REVIEWS"; exit 0 ;;
      *"/pulls/"*) cat "$FAKE_PULL"; exit 0 ;;
      *"-X PATCH"* | *"-X POST"*) cat "$(echo "$*" | sed -n 's/.*body=@\([^ ]*\).*/\1/p')" >>"$FAKE_GH_LOG"; exit 0 ;;
      *) printf '%s' "${FAKE_COMMENT_ID:-}"; [ -n "${FAKE_COMMENT_ID:-}" ] && echo; exit 0 ;;
    esac ;;
esac
GH
chmod +x "$tmp/fakebin/gh"
export PATH="$tmp/fakebin:$PATH"
export FAKE_GH_LOG="$tmp/gh.log"

# ---- render ----
"$here/render.sh" "$tmp/c.md" check "$here/fixtures/whole-findings.json" 1 \
  base "$here/fixtures/base-findings.json" 1 >"$tmp/ann.txt"
diff -u "$here/fixtures/expected-annotations.txt" "$tmp/ann.txt"
expect "render: annotations match the recorded fixture (deduped, encoded)" $?
diff -u "$here/fixtures/expected-comment.md" "$tmp/c.md"
expect "render: summary comment matches the recorded fixture" $?

"$here/render.sh" "$tmp/c.md" check "$here/fixtures/clean.json" 0 >"$tmp/ann.txt"
{ [ ! -s "$tmp/ann.txt" ] && grep -q '^Clean: no findings\.' "$tmp/c.md"; }
expect "render: a clean report renders clean with no annotations" $?

"$here/render.sh" "$tmp/c.md" check "$here/fixtures/not-run.json" 2 >"$tmp/ann.txt"
{ grep -q 'NOT RUN' "$tmp/c.md" && grep -q 'config.yaml' "$tmp/c.md" && ! grep -q '^Clean' "$tmp/c.md"; }
expect "render: a run that did not run is NOT RUN with its reason, never clean" $?

"$here/render.sh" "$tmp/c.md" check "$tmp/missing.json" 1 >"$tmp/ann.txt"
grep -q 'NOT RUN' "$tmp/c.md"
expect "render: a missing report is NOT RUN, not clean" $?

# A report over the 128 KB single-argument limit: generated here, mostly waived
# findings (which a report lists in full), plus two live ones.
jq -c '.findings = ([range(0; 700) | {rule: "example.rule", severity: "warning", file: "docs/example/\(.).md", line: 1, message: ("a waived finding with a long message " + ("x" * 150)), waived: "docs/waiver/W-1.md"}] + [.findings[0:2][]])' \
  "$here/fixtures/whole-findings.json" >"$tmp/large.json"
[ "$(wc -c <"$tmp/large.json")" -gt 200000 ]
expect "render: the large-report fixture is over 200 KB" $?
"$here/render.sh" "$tmp/c.md" check "$tmp/large.json" 1 >"$tmp/ann.txt"
{ ! grep -q 'NOT RUN' "$tmp/c.md" && grep -q '701 waived' "$tmp/c.md" && grep -q '^::' "$tmp/ann.txt"; }
expect "render: a report over 200 KB renders its findings, not NOT RUN" $?

# ---- post-comment ----
export REPO=o/r PR_NUMBER=7 GH_TOKEN=x
"$here/render.sh" "$tmp/findings.md" check "$here/fixtures/whole-findings.json" 1 >/dev/null
"$here/render.sh" "$tmp/clean.md" check "$here/fixtures/clean.json" 0 >/dev/null

: >"$FAKE_GH_LOG"; FAKE_COMMENT_ID= "$here/post-comment.sh" "$tmp/findings.md" >/dev/null
grep -q -- '-X POST repos/o/r/issues/7/comments' "$FAKE_GH_LOG"
expect "comment: first run posts a new comment" $?

: >"$FAKE_GH_LOG"; FAKE_COMMENT_ID=4242 "$here/post-comment.sh" "$tmp/findings.md" >/dev/null
{ grep -q -- '-X PATCH repos/o/r/issues/comments/4242' "$FAKE_GH_LOG" && ! grep -q -- '-X POST' "$FAKE_GH_LOG"; }
expect "comment: a later run updates the existing comment in place, not stacking" $?

: >"$FAKE_GH_LOG"; FAKE_COMMENT_ID=4242 "$here/post-comment.sh" "$tmp/clean.md" >/dev/null
grep -q 'Clean: no findings' "$FAKE_GH_LOG" && grep -q -- '-X PATCH' "$FAKE_GH_LOG"
expect "comment: a result that became clean overwrites the stale findings" $?

: >"$FAKE_GH_LOG"; FAKE_COMMENT_ID= "$here/post-comment.sh" "$tmp/clean.md" >/dev/null
! grep -q -- '-X ' "$FAKE_GH_LOG"
expect "comment: clean with nothing to update posts nothing" $?

FAKE_API=fail "$here/post-comment.sh" "$tmp/findings.md" >"$tmp/out.txt"
rc=$?
{ [ "$rc" -eq 0 ] && grep -q '::warning' "$tmp/out.txt"; }
expect "comment: a failed post warns and exits 0 (never changes the verdict)" $?

: >"$FAKE_GH_LOG"; FAKE_COMMENT_ID=4242 "$here/post-comment.sh" "$tmp/findings.md" >/dev/null
grep -q 'select(.user.type == "Bot" and' "$FAKE_GH_LOG"
expect "comment: only a comment authored by a bot account is taken for the gate's own" $?

# The filter itself, on a comment list with a marker planted by a person.
printf '%s' '[{"id":1,"user":{"type":"User"},"body":"x <!-- urzua-gate --> y"},{"id":2,"user":{"type":"Bot"},"body":"<!-- urzua-gate -->"}]' >"$tmp/comments.json"
[ "$(jq -r ".[] | select(.user.type == \"Bot\" and (.body | contains(\"<!-- urzua-gate -->\"))) | .id" "$tmp/comments.json")" = "2" ]
expect "comment: the filter skips a person's comment that carries the marker" $?

# ---- actors ----
actors() { # pull fixture, reviews fixture -> the file's JSON on stdout
  FAKE_PULL="$here/fixtures/$1" FAKE_REVIEWS="$here/fixtures/$2" \
    REPO=o/r PR_NUMBER=7 "$here/actors.sh" "$tmp/actors.json" && cat "$tmp/actors.json"
}

actors pull.json reviews-approved.json >"$tmp/a.json"
{ [ "$(jq -c . "$tmp/a.json")" = '{"schema":1,"pr_author":"alice","head_sha":"bbbb222","approvers":["bob"]}' ]; }
expect "actors: an approved pull request lists its author and the approver on the head commit" $?

actors pull.json reviews-none.json >"$tmp/a.json"
{ [ "$(jq -c '.approvers' "$tmp/a.json")" = '[]' ] && [ "$(jq -r '.pr_author' "$tmp/a.json")" = alice ]; }
expect "actors: an unapproved, self-authored pull request lists its author and no approver" $?

actors pull-agent-authored.json reviews-none.json >"$tmp/a.json"
{ [ "$(jq -r '.pr_author' "$tmp/a.json")" = mallory ] && [ "$(jq -c '.approvers' "$tmp/a.json")" = '[]' ]; }
expect "actors: a pull request authored by someone outside the group is just that author, with no approver" $?

actors pull.json reviews-stale.json >"$tmp/a.json"
{ [ "$(jq -c '.approvers' "$tmp/a.json")" = '[]' ]; }
expect "actors: an approval given before a later push, and one later withdrawn, are not current" $?

FAKE_API=fail actors pull.json reviews-approved.json >"$tmp/out.txt" 2>&1; rc=$?
{ [ "$rc" -ne 0 ] && grep -q 'could not read pull request' "$tmp/out.txt"; }
expect "actors: an API failure fails with a stated reason and writes no pass" $?

REPO= PR_NUMBER= "$here/actors.sh" "$tmp/x.json" >"$tmp/out.txt" 2>&1; rc=$?
{ [ "$rc" -ne 0 ] && grep -q 'REPO and PR_NUMBER are required' "$tmp/out.txt"; }
expect "actors: a missing repository or pull request number fails" $?

# ---- history ----
git init -q "$tmp/origin" && (
  cd "$tmp/origin" && git config user.email a@b && git config user.name a
  echo 1 >f && git add f && git commit -qm one && git branch -M main
  echo 2 >f && git commit -qam two
)
git clone -q --depth 1 "file://$tmp/origin" "$tmp/shallow" 2>/dev/null
(cd "$tmp/shallow" && "$here/check-history.sh") >"$tmp/out.txt" 2>&1
rc=$?
{ [ "$rc" -ne 0 ] && grep -q 'shallow' "$tmp/out.txt"; }
expect "history: a shallow checkout fails with a stated reason" $?

git clone -q "file://$tmp/origin" "$tmp/full" 2>/dev/null
(cd "$tmp/full" && BASE_REF=main "$here/check-history.sh") >"$tmp/out.txt" 2>&1
expect "history: a full checkout with the base branch passes" $?

(cd "$tmp/full" && BASE_REF=nope "$here/check-history.sh") >"$tmp/out.txt" 2>&1
rc=$?
{ [ "$rc" -ne 0 ] && grep -q "base branch 'nope'" "$tmp/out.txt"; }
expect "history: a base branch that cannot be fetched fails with a stated reason" $?

# ---- install ----
mk_release() { # version reported
  local tree="$tmp/rel/o/r/releases/download/v1.2.3/pkg"
  mkdir -p "$tree/urzua-x86_64-unknown-linux-gnu"
  printf '#!/bin/sh\necho "urzua %s"\n' "$1" >"$tree/urzua-x86_64-unknown-linux-gnu/urzua"
  chmod +x "$tree/urzua-x86_64-unknown-linux-gnu/urzua"
  tar -czf "$tmp/rel/o/r/releases/download/v1.2.3/urzua-x86_64-unknown-linux-gnu.tar.gz" -C "$tree" urzua-x86_64-unknown-linux-gnu
}
mk_release 1.2.3
archive="$tmp/rel/o/r/releases/download/v1.2.3/urzua-x86_64-unknown-linux-gnu.tar.gz"
sum="$(sha256sum "$archive" | cut -d' ' -f1)"
mkdir -p "$tmp/inst-tmp"
inst() { # extra env assignments via "$@"
  env VERSION=v1.2.3 REPO=o/r RELEASE_BASE_URL="file://$tmp/rel" DEST="$tmp/dest" TARGET_OS=Linux TARGET_ARCH=X64 TMPDIR="$tmp/inst-tmp" "$@" \
    "$here/install.sh"
}

bin="$(inst SHA256="$sum" 2>"$tmp/err.txt")"
{ [ "$bin" = "$tmp/dest/urzua" ] && [ -x "$bin" ]; }
expect "install: a pinned release with a matching checksum and attestation installs" $?

inst SHA256=deadbeef >/dev/null 2>"$tmp/err.txt"; rc=$?
{ [ "$rc" -ne 0 ] && grep -q 'checksum mismatch' "$tmp/err.txt"; }
expect "install: a checksum mismatch fails" $?

grep -q -- "--signer-workflow o/r/.github/workflows/publish-release.yml" "$tmp/gh.log"
expect "install: the attestation is pinned to the release workflow" $?

FAKE_ATTEST=fail inst >/dev/null 2>"$tmp/err.txt"; rc=$?
{ [ "$rc" -ne 0 ] && grep -q 'attestation failed' "$tmp/err.txt"; }
expect "install: a failed attestation fails" $?

inst VERSION=latest >/dev/null 2>"$tmp/err.txt"; rc=$?
{ [ "$rc" -ne 0 ] && grep -q 'not an exact release tag' "$tmp/err.txt"; }
expect "install: an unpinned version fails" $?

inst TARGET_ARCH=ARM64 >/dev/null 2>"$tmp/err.txt"; rc=$?
{ [ "$rc" -ne 0 ] && grep -q 'no published urzua build for Linux/ARM64' "$tmp/err.txt"; }
expect "install: a platform with no published build fails with that reason" $?

mk_release 9.9.9
inst >/dev/null 2>"$tmp/err.txt"; rc=$?
{ [ "$rc" -ne 0 ] && grep -q 'not the pinned' "$tmp/err.txt"; }
expect "install: a binary that reports another version fails" $?

# A reported version that merely contains the pinned one as a substring is another version.
mk_release 11.2.35
inst >/dev/null 2>"$tmp/err.txt"; rc=$?
{ [ "$rc" -ne 0 ] && grep -q 'not the pinned' "$tmp/err.txt"; }
expect "install: a reported version that only contains the pinned one fails" $?

# Every install above, successful or refused, downloaded into a work directory
# under TMPDIR; none may be left behind on the runner.
[ -z "$(ls -A "$tmp/inst-tmp")" ]
expect "install: no work directory is left behind, on success or on a refusal" $?

# ---- run step ----
# GitHub runs a `shell: bash` step as `bash -e -o pipefail`; the step must
# still record a blocking exit so the report and verdict steps see it.
run_step() { # urzua's exit code, base ref -> GITHUB_OUTPUT path on stdout
  local d="$tmp/run-$1-$2"
  mkdir -p "$d/ws" "$d/runner"
  printf '#!/usr/bin/env bash\ncat %q\nexit %s\n' "$here/fixtures/whole-findings.json" "$1" >"$d/urzua"
  chmod +x "$d/urzua"
  : >"$d/out"
  GITHUB_WORKSPACE="$d/ws" RUNNER_TEMP="$d/runner" GITHUB_OUTPUT="$d/out" GITHUB_ACTION_PATH="$here" \
    BIN="$d/urzua" WORKDIR=. BASE_REF="$2" ACTORS=false PR_NUMBER="" REPO=o/r GH_TOKEN="" \
    bash -e -o pipefail "$here/run-check.sh" >/dev/null 2>&1
  echo "$d/out"
}
o="$(run_step 1 main)"
{ grep -qx 'check_code=1' "$o" && grep -qx 'base_code=1' "$o" && grep -q '^dir=' "$o"; }
expect "run: a blocking exit under bash -e still writes check_code, base_code and dir" $?
dir="$(sed -n 's/^dir=//p' "$o")"
"$here/render.sh" "$tmp/c.md" check "$dir/check.json" "$(sed -n 's/^check_code=//p' "$o")" >/dev/null
{ [ -n "$dir" ] && ! grep -q '^Clean' "$tmp/c.md" && ! grep -q 'NOT RUN' "$tmp/c.md" && grep -qi 'blocking\|fail' "$tmp/c.md"; }
expect "run: a blocking finding renders a failing comment, not a stale pass" $?
o="$(run_step 0 "")"
{ grep -qx 'check_code=0' "$o" && ! grep -q '^base_code=' "$o" && grep -q '^dir=' "$o"; }
expect "run: a clean run with no base writes check_code=0 and dir, no base_code" $?

d="$tmp/run-missing"; mkdir -p "$d/ws" "$d/runner"; : >"$d/out"; : >"$d/urzua"
GITHUB_WORKSPACE="$d/ws" RUNNER_TEMP="$d/runner" GITHUB_OUTPUT="$d/out" GITHUB_ACTION_PATH="$here" \
  BIN="$d/urzua" WORKDIR=no-such-dir BASE_REF=main ACTORS=false PR_NUMBER="" REPO=o/r GH_TOKEN="" \
  bash -e -o pipefail "$here/run-check.sh" >/dev/null 2>&1
code=$?
"$here/render.sh" "$tmp/c.md" check "$(sed -n 's/^dir=//p' "$d/out")/check.json" "$(sed -n 's/^check_code=//p' "$d/out")" >/dev/null
{ [ "$code" -eq 0 ] && grep -qx 'check_code=2' "$d/out" && grep -q '^dir=' "$d/out" && grep -q 'NOT RUN' "$tmp/c.md"; }
expect "run: a working directory that cannot be entered is recorded as exit 2 and reported NOT RUN" $?

# ---- the run step: --actors-expected ----
# A fake urzua logs each invocation, so these cases see the arguments that reach
# `check --base`. A pull-request run passes `--actors-expected` whatever `actors`
# says and whether or not the actors file was written, so `require_evidence:
# expected` fails closed on it; a merge-queue run, with no pull
# request number, passes nothing.
cat >"$tmp/fakebin/urzua-fake" <<'BIN'
#!/usr/bin/env bash
echo "$*" >>"$FAKE_URZUA_LOG"
echo '{}'
exit "${FAKE_URZUA_CODE:-0}"
BIN
chmod +x "$tmp/fakebin/urzua-fake"
pr_step() { # ACTORS, PR_NUMBER, FAKE_API [, action dir] -> base.txt, output.txt, step.txt
  local action="${4:-$here}"
  rm -rf "$tmp/runner" && mkdir -p "$tmp/runner/ws"
  : >"$tmp/base.txt" && : >"$tmp/output.txt"
  ACTORS="$1" PR_NUMBER="$2" FAKE_API="$3" FAKE_PULL="$here/fixtures/pull.json" \
    FAKE_REVIEWS="$here/fixtures/reviews-approved.json" REPO=o/r BASE_REF=main WORKDIR=. \
    BIN="$tmp/fakebin/urzua-fake" FAKE_URZUA_LOG="$tmp/urzua.log" \
    GITHUB_WORKSPACE="$tmp/runner/ws" RUNNER_TEMP="$tmp/runner" GITHUB_OUTPUT="$tmp/output.txt" \
    GITHUB_ACTION_PATH="$action" \
    bash -e -o pipefail -c '"$GITHUB_ACTION_PATH/run-check.sh"' >"$tmp/step.txt" 2>&1
  local rc=$?
  grep '^check --base' "$tmp/urzua.log" >"$tmp/base.txt" 2>/dev/null
  rm -f "$tmp/urzua.log"
  return "$rc"
}
gate_out="$tmp/runner/urzua-gate"

pr_step true 7 ok
{ [ "$(cat "$tmp/base.txt")" = "check --base refs/remotes/origin/main --actors-expected --actors $gate_out/actors.json" ] \
  && grep -qx 'base_code=0' "$tmp/output.txt"; }
expect "run step: a pull-request run with the actors file passes --actors-expected and --actors" $?

pr_step true 7 fail
{ [ "$(cat "$tmp/base.txt")" = "check --base refs/remotes/origin/main --actors-expected" ] \
  && grep -q 'could not be written' "$tmp/step.txt"; }
expect "run step: a pull-request run whose actors file could not be written still passes --actors-expected" $?

pr_step false 7 ok
[ "$(cat "$tmp/base.txt")" = "check --base refs/remotes/origin/main --actors-expected" ]
expect "run step: a pull-request run with actors off passes --actors-expected" $?

pr_step true "" ok
{ [ "$(cat "$tmp/base.txt")" = "check --base refs/remotes/origin/main" ] && grep -q 'no pull request number' "$tmp/step.txt"; }
expect "run step: a merge-queue run, with no pull request number, passes nothing" $?

FAKE_URZUA_CODE=1 pr_step false "" ok
grep -qx 'base_code=1' "$tmp/output.txt"
expect "run step: check --base's exit code is the step's base_code" $?

# A helper the step runs that cannot run (a lost exec bit) either still lets
# --actors-expected reach `check --base` or fails the step; it never runs the
# check unmarked and passes.
cp -a "$here" "$tmp/action"
helper_ok=0
for helper in "$tmp/action"/*.sh; do
  case "$(basename "$helper")" in run-check.sh | test.sh) continue ;; esac
  chmod -x "$helper"
  pr_step true 7 ok "$tmp/action"; rc=$?
  chmod +x "$helper"
  if ! grep -q -- '--actors-expected' "$tmp/base.txt" && [ "$rc" -eq 0 ]; then
    echo "     $(basename "$helper") not executable: $(cat "$tmp/base.txt"), step exit $rc" >&2
    helper_ok=1
  fi
done
expect "run step: a helper that cannot run never leaves a pull-request run unmarked" "$helper_ok"

# ---- the run step: skip-rules ----
# The --base run is narrowed to every rule the whole-tree run enabled except
# the skipped ones; a skip that names no rule of the run fails as not run.
cat >"$tmp/fakebin/urzua-rules" <<'BIN'
#!/usr/bin/env bash
echo "$*" >>"$FAKE_URZUA_LOG"
echo '{"rules_executed":[{"rule":"a.one","status":"ran"},{"rule":"diff.decider-required","status":"not-applicable"},{"rule":"b.off","status":"not-enabled"},{"rule":"c.two","status":"not-applicable"}]}'
BIN
chmod +x "$tmp/fakebin/urzua-rules"
skip_step() { # SKIP_RULES -> base.txt, output.txt
  rm -rf "$tmp/runner" && mkdir -p "$tmp/runner/ws"
  : >"$tmp/output.txt" && : >"$tmp/urzua.log"
  SKIP_RULES="$1" ACTORS=false PR_NUMBER=7 REPO=o/r BASE_REF=main WORKDIR=. \
    BIN="$tmp/fakebin/urzua-rules" FAKE_URZUA_LOG="$tmp/urzua.log" \
    GITHUB_WORKSPACE="$tmp/runner/ws" RUNNER_TEMP="$tmp/runner" GITHUB_OUTPUT="$tmp/output.txt" \
    GITHUB_ACTION_PATH="$here" \
    bash -e -o pipefail -c '"$GITHUB_ACTION_PATH/run-check.sh"' >"$tmp/step.txt" 2>&1
  grep '^check --base' "$tmp/urzua.log" >"$tmp/base.txt"
}

skip_step diff.decider-required
{ [ "$(cat "$tmp/base.txt")" = "check --base refs/remotes/origin/main --actors-expected --rules a.one,c.two" ] \
  && grep -qx 'base_code=0' "$tmp/output.txt"; }
expect "skip-rules: check --base runs every enabled rule but the skipped one" $?

skip_step ""
[ "$(cat "$tmp/base.txt")" = "check --base refs/remotes/origin/main --actors-expected" ]
expect "skip-rules: unset, check --base runs unrestricted" $?

skip_step diff.decider-requird
{ [ ! -s "$tmp/base.txt" ] && grep -qx 'base_code=2' "$tmp/output.txt" && grep -q 'not a rule of this run' "$tmp/step.txt"; }
expect "skip-rules: a name that is no rule of the run is recorded as not run" $?

skip_step "a.one,diff.decider-required,c.two"
{ [ ! -s "$tmp/base.txt" ] && grep -qx 'base_code=2' "$tmp/output.txt"; }
expect "skip-rules: skipping every enabled rule is recorded as not run" $?

# ---- the run step: as-of ----
# Both runs are judged at the date given. Unset, the commands are exactly the
# ones without the input. A date that is not one, or lies ahead, is recorded as
# not run and urzua is never started.
as_of_step() { # AS_OF, or "unset" -> calls.txt, output.txt, step.txt
  rm -rf "$tmp/runner" && mkdir -p "$tmp/runner/ws"
  : >"$tmp/output.txt" && : >"$tmp/calls.txt"
  local as_of=(AS_OF="$1")
  [ "$1" = unset ] && as_of=(-u AS_OF)
  env "${as_of[@]}" ACTORS=false PR_NUMBER=7 REPO=o/r BASE_REF=main WORKDIR=. \
    BIN="$tmp/fakebin/urzua-fake" FAKE_URZUA_LOG="$tmp/calls.txt" \
    GITHUB_WORKSPACE="$tmp/runner/ws" RUNNER_TEMP="$tmp/runner" GITHUB_OUTPUT="$tmp/output.txt" \
    GITHUB_ACTION_PATH="$here" \
    bash -e -o pipefail -c '"$GITHUB_ACTION_PATH/run-check.sh"' >"$tmp/step.txt" 2>&1
}

as_of_step 2026-11-20
{ [ "$(cat "$tmp/calls.txt")" = "--as-of 2026-11-20 check
--as-of 2026-11-20 check --base refs/remotes/origin/main --actors-expected" ] \
  && grep -qx 'check_code=0' "$tmp/output.txt" && grep -qx 'base_code=0' "$tmp/output.txt"; }
expect "as-of: both runs are judged at the date given" $?
grep -q '^::notice::.*2026-11-20' "$tmp/step.txt"
expect "as-of: a notice names the date the runs are judged at" $?

for unset in unset ""; do
  as_of_step "$unset"
  { [ "$(cat "$tmp/calls.txt")" = "check
check --base refs/remotes/origin/main --actors-expected" ] && [ ! -s "$tmp/step.txt" ]; }
  expect "as-of: ${unset:-empty}, the commands are the ones without the input and nothing is printed" $?
done

as_of_step "$(date -u +%Y-%m-%d)"
{ [ "$(wc -l <"$tmp/calls.txt")" -eq 2 ] && grep -qx 'check_code=0' "$tmp/output.txt"; }
expect "as-of: today is not in the future" $?

for bad in 2026-02-30 2026-13-01 2026-1-2 20261120 "2026-11-20 " " " bogus 2026-11-20T00:00:00Z --help; do
  as_of_step "$bad"
  { [ ! -s "$tmp/calls.txt" ] && grep -qx 'check_code=2' "$tmp/output.txt" && grep -q '::error::.*as-of' "$tmp/step.txt"; }
  expect "as-of: '$bad' is no date, so the gate is recorded as not run" $?
done

as_of_step "$(($(date -u +%Y) + 1))-01-01"
{ [ ! -s "$tmp/calls.txt" ] && grep -qx 'check_code=2' "$tmp/output.txt" && grep -q '::error::.*future' "$tmp/step.txt"; }
expect "as-of: a date in the future is recorded as not run" $?

grep -q 'AS_OF: \${{ inputs.as-of }}' "$here/action.yml"
expect "as-of: the action hands the input to the run step" $?

# ---- base resolution ----
base() { # event, input, queue base
  EVENT_NAME="$1" BASE_REF="$2" QUEUE_BASE="$3" "$here/resolve-base.sh"
}
[ "$(base merge_group "" refs/heads/main)" = "main" ]
expect "base: an empty input on a merge_group event resolves to the queue's base, trimmed" $?
[ "$(base merge_group "" refs/heads/release/1.x)" = "release/1.x" ]
expect "base: a queue base with slashes keeps them after the trim" $?
[ "$(base merge_group develop refs/heads/main)" = "develop" ]
expect "base: an explicit input is kept on a merge_group event" $?
[ -z "$(base pull_request "" "")" ]
expect "base: an empty input on a pull_request stays empty" $?
[ -z "$(base push "" refs/heads/main)" ]
expect "base: an empty input on a push stays empty" $?
[ "$(base pull_request main "")" = "main" ]
expect "base: an input on a pull_request is kept" $?
[ "$(grep -c 'inputs.base-ref' "$here/action.yml")" -eq 1 ]
expect "base: only the resolving step reads the base-ref input" $?

[ "$fails" -eq 0 ] && echo "urzua-gate: all tests passed" || { echo "urzua-gate: $fails test(s) failed" >&2; exit 1; }

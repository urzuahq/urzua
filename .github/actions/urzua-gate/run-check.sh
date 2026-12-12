#!/usr/bin/env bash
# The gate's `run urzua check` step. Writes check_code, base_code and dir to
# GITHUB_OUTPUT whatever urzua exits with, so the report and verdict steps run.
# GitHub starts the step with -e; urzua's exit 1 must not end it.
set +e
set -uo pipefail
out="$RUNNER_TEMP/urzua-gate"
mkdir -p "$out" || exit 2
echo "dir=$out" >> "$GITHUB_OUTPUT"
# A run that cannot start is recorded as exit 2, so it is reported NOT RUN and
# the verdict fails it, instead of the step dying with nothing shown.
not_run() {
  echo "::error::urzua-gate: $1"
  echo "check_code=2" >> "$GITHUB_OUTPUT"
  exit 0
}
# Relative paths are relative to the workspace, whatever job-level
# defaults.run.working-directory a caller set.
cd "$GITHUB_WORKSPACE" || not_run "the workspace $GITHUB_WORKSPACE could not be entered"
BIN="$(realpath "$BIN")" || not_run "the urzua binary $BIN was not found"
cd "$WORKDIR" || not_run "the working directory $WORKDIR could not be entered"
# Exit codes: 0 pass, 1 blocking findings, 2 could not run. Every run
# is kept and reported before the verdict is given.
"$BIN" check >"$out/check.json"
echo "check_code=$?" >> "$GITHUB_OUTPUT"
if [ -n "$BASE_REF" ]; then
  # Who made the change, for `diff.decider-required`.
  # Written by the API, passed as data: urzua fetches nothing.
  # A pull-request run expects the actors file whatever `actors` says, so under
  # `require_evidence: expected` its absence fails closed (MILE-375). Decided
  # here, before any helper runs, so a helper that fails cannot unmark it.
  actors_args=()
  if [ -n "$PR_NUMBER" ]; then
    actors_args+=(--actors-expected)
  fi
  if [ "$ACTORS" = "true" ]; then
    if [ -z "$PR_NUMBER" ]; then
      echo "::warning::urzua-gate: actors is true but there is no pull request number, so no actors file was written"
    elif "$GITHUB_ACTION_PATH/actors.sh" "$out/actors.json"; then
      actors_args+=(--actors "$out/actors.json")
    else
      echo "::warning::urzua-gate: the actors file could not be written, so gated changes are judged without it"
    fi
  fi
  "$BIN" check --base "origin/$BASE_REF" ${actors_args[@]+"${actors_args[@]}"} >"$out/base.json"
  echo "base_code=$?" >> "$GITHUB_OUTPUT"
fi

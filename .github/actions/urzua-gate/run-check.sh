#!/usr/bin/env bash
# The gate's `run urzua check` step. Writes check_code, base_code and dir to
# GITHUB_OUTPUT whatever urzua exits with, so the report and verdict steps run.
# GitHub starts the step with -e; urzua's exit 1 must not end it.
set +e
set -uo pipefail
SKIP_RULES="${SKIP_RULES:-}"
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
  # `require_evidence: expected` its absence fails closed. Decided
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
  # `skip-rules` narrows the --base run to every rule the whole-tree run
  # enabled except those named, so a rule another required check judges cannot
  # fail this one. A name that is not a rule of this run is a mistake in the
  # caller, so the --base run is recorded as not run rather than as a pass.
  rules_args=()
  if [ -n "$SKIP_RULES" ]; then
    skip_base_not_run() {
      echo "::error::urzua-gate: skip-rules: $1"
      echo "base_code=2" >> "$GITHUB_OUTPUT"
      exit 0
    }
    selected="$(jq -er --arg skip "$SKIP_RULES" '
      ($skip | split(",") | map(gsub("^\\s+|\\s+$"; "")) | map(select(. != ""))) as $s
      | [.rules_executed[]?.rule] as $all
      | [$s[] | select(IN($all[]) | not)] as $unknown
      | if ($s | length) == 0 then error("no rule id given")
        elif ($unknown | length) > 0 then error("not a rule of this run: \($unknown | join(", "))")
        else [.rules_executed[] | select(.status != "not-enabled") | .rule | select(IN($s[]) | not)]
          | if length == 0 then error("no rule would be left to run") else join(",") end
        end' "$out/check.json" 2>&1)" || skip_base_not_run "${selected:-the whole-tree report could not be read}"
    echo "::notice::urzua-gate: check --base skips $SKIP_RULES; another check judges it"
    rules_args=(--rules "$selected")
  fi
  "$BIN" check --base "refs/remotes/origin/$BASE_REF" ${actors_args[@]+"${actors_args[@]}"} ${rules_args[@]+"${rules_args[@]}"} >"$out/base.json"
  echo "base_code=$?" >> "$GITHUB_OUTPUT"
fi

#!/usr/bin/env bash
# Judges diff.decider-required with an urzua built from the base branch and that
# branch's own configuration, so a pull request that changes the rule's code,
# its settings or the authority table cannot pass its own authority gate.
#
#   base-authority-gate.sh BIN BASE_CONFIG BASE_REF REPORT [ACTORS]
#
# Run from the head checkout. BASE_CONFIG is the base revision's
# .urzua/config.yaml, copied outside the checkout: the head's config is never
# loaded, so one the base build cannot parse is still judged, and changing it
# is itself a protected-path change. Exit 0: every selected rule ran and none
# reported anything blocking; 1: one did; 2: it could not judge, which is never
# a pass.
#
# The rule reads a record's status only if the record can be read. A changed
# record the base build refuses (a symlink), cannot find a header in (a fence
# removed, a key duplicated), reads no Status from, or whose status or identity
# is ambiguous is never examined by it, so the rules that report those are
# judged here too, on the changed paths only: a pull request whose own build
# drops them would otherwise pass. Their waivers are not honoured, since the
# pull request can add one. Other rules' findings are the head build's gate's
# to judge.
set -uo pipefail

bin="${1:?usage: base-authority-gate.sh BIN BASE_CONFIG BASE_REF REPORT [ACTORS]}"
config="${2:?}" base="${3:?}" report="${4:?}" actors="${5:-}"
rule=diff.decider-required
read_rules=identity.record-symlink-escapes,identity.collision,header.required-fields,header.case-variant-key,header.field-case-mismatch,status.undeclared-value,filename.identity-pattern
fail() { echo "::error::base authority gate: $1"; exit 2; }

[ -x "$bin" ] || fail "no base build at $bin"
[ -s "$config" ] || fail "no base configuration at $config"
git rev-parse --verify --quiet "origin/$base^{commit}" >/dev/null \
  || fail "origin/$base is not in the head checkout (fetch-depth: 0 is required)"
changed="$(git diff --no-renames --name-only -z "origin/$base...HEAD" | jq -Rsc 'split("\u0000") | map(select(. != ""))')" \
  || fail "could not list the paths changed against origin/$base"

args=(--config "$config" check --base "origin/$base" --rules "$rule,$read_rules")
[ -n "$actors" ] && args+=(--actors "$actors")
"$bin" "${args[@]}" >"$report"
code=$?
case "$code" in
  0 | 1) ;;
  *) fail "urzua check could not run (exit $code): $(jq -r '[.notices[]?.message] | join("; ")' "$report" 2>/dev/null)" ;;
esac
jq -e 'type == "object"' "$report" >/dev/null 2>&1 || fail "the report is not JSON"

for r in $rule ${read_rules//,/ }; do
  status="$(jq -r --arg r "$r" '[.rules_executed[]? | select(.rule == $r)]
    | if length == 1 then .[0].status else "missing" end' "$report")"
  [ "$status" = "ran" ] || fail "$r did not run (status: $status), so nothing was judged"
done

jq -r --arg r "$rule" '.notices[]? | select(.subject == $r) | "notice: \(.message)"' "$report"
echo "(the configuration loaded is the base revision's, so a notice's \"head table\" is the base table)"
jq -r --arg r "$rule" '.rules_executed[] | select(.rule == $r) | .population
  | "examined \(.examined) gated of \(.eligible) changed path(s)"' "$report"

# A read rule's finding with no file cannot be placed outside the change, so it blocks.
# shellcheck disable=SC2016 # a jq program, expanded by jq
blocking='($reads | split(",")) as $reads
  | [.findings[]? | select(.severity != "info")
     | select((.rule == $r and (.waived // null) == null)
       or ((.rule | IN($reads[])) and ((.file // "") as $f | $f == "" or ($changed | index([$f])))))]'
jq -r --arg r "$rule" --arg reads "$read_rules" --argjson changed "$changed" "$blocking"'[]
  | "::error file=\(.file // "")::\(.rule): \(.message | gsub("\n"; " "))"' "$report"
count="$(jq --arg r "$rule" --arg reads "$read_rules" --argjson changed "$changed" "$blocking | length" "$report")"
if [ "$count" -gt 0 ]; then
  echo "base authority gate: $count blocking finding(s), judged by the base branch's build"
  exit 1
fi
echo "base authority gate: no blocking finding, judged by the base branch's build"

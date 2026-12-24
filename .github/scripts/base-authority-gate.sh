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
# The full name: git reads a short one as a tag or a branch of that name first.
base_ref="refs/remotes/origin/$base"
git rev-parse --verify --quiet "$base_ref^{commit}" >/dev/null \
  || fail "origin/$base is not in the head checkout (fetch-depth: 0 is required)"
# Read and compared by the shell, byte for byte: jq takes a list of any length
# neither as an argument nor as raw text without a limit or a change to it.
export LC_ALL=C
tmp="$(mktemp -d)" || fail "no temporary directory"
trap 'rm -rf "$tmp"' EXIT
git diff --no-renames --name-only -z "$base_ref...HEAD" >"$tmp/changed" \
  || fail "could not list the paths changed against origin/$base"
declare -A changed=()
while IFS= read -r -d '' path; do changed["$path"]=1; done <"$tmp/changed"

args=(--config "$config" check --base "$base_ref" --rules "$rule,$read_rules")
[ -n "$actors" ] && args+=(--actors "$actors")
"$bin" "${args[@]}" >"$report"
code=$?
case "$code" in
  0 | 1) ;;
  *) fail "urzua check could not run (exit $code): $(jq -r '[.notices[]?.message] | join("; ")' "$report" 2>/dev/null)" ;;
esac
jq -e 'type == "object" and (.findings | type) == "array" and all(.findings[]; type == "object" and (.rule | type) == "string")' \
  "$report" >/dev/null 2>&1 || fail "the report is not JSON with a list of findings"

for r in $rule ${read_rules//,/ }; do
  status="$(jq -r --arg r "$r" '[.rules_executed[]? | select(.rule == $r)]
    | if length == 1 then .[0].status else "missing" end' "$report")"
  [ "$status" = "ran" ] || fail "$r did not run (status: $status), so nothing was judged"
done

jq -r --arg r "$rule" '.notices[]? | select(.subject == $r) | "notice: \(.message)"' "$report"
echo "(the configuration loaded is the base revision's, so a notice's \"head table\" is the base table)"
jq -r --arg r "$rule" '.rules_executed[] | select(.rule == $r) | .population
  | "examined \(.examined) gated of \(.eligible) changed path(s)"' "$report"

# Each finding that blocks, or does when its file is one the change touches:
# its file, then its annotation, each ended by a NUL. A read rule's finding with
# no file cannot be placed outside the change, so it blocks.
# shellcheck disable=SC2016 # a jq program, expanded by jq
jq -j --arg r "$rule" --arg reads "$read_rules" '
  def data: gsub("\u0000"; "") | gsub("%"; "%25") | gsub("\r"; "%0D") | gsub("\n"; "%0A");
  def property: data | gsub(":"; "%3A") | gsub(","; "%2C");
  ($reads | split(",")) as $reads
  | .findings[] | select(.severity != "info")
  | (.rule == $r and (.waived // null) == null) as $gate
  | select($gate or (.rule | IN($reads[])))
  | (if $gate then "" else (.file // "" | gsub("\u0000"; "")) end), "\u0000",
    "::error file=\(.file // "" | property)::\(.rule): \(.message // "" | data)", "\u0000"' \
  "$report" >"$tmp/findings" || fail "the findings could not be read"
count=0
while IFS= read -r -d '' path; do
  IFS= read -r -d '' annotation || fail "the findings could not be read"
  [ -z "$path" ] || [ -n "${changed["$path"]+x}" ] || continue
  printf '%s\n' "$annotation"
  count=$((count + 1))
done <"$tmp/findings"
if [ "$count" -gt 0 ]; then
  echo "base authority gate: $count blocking finding(s), judged by the base branch's build"
  exit 1
fi
echo "base authority gate: no blocking finding, judged by the base branch's build"

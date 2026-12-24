#!/usr/bin/env bash
# Planted-report cases for base-authority-gate.sh: a stub urzua prints a
# recorded report and exit code, so the verdict logic is tested without a build.
set -uo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
gate="$here/base-authority-gate.sh"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fails=0

git init -q "$tmp/head"
git -C "$tmp/head" -c user.name=t -c user.email=t@t commit -q --allow-empty -m base
git -C "$tmp/head" update-ref refs/remotes/origin/main HEAD
mkdir -p "$tmp/head/docs/adr"
echo changed >"$tmp/head/docs/adr/ADR-1-a.md"
git -C "$tmp/head" add -A
git -C "$tmp/head" -c user.name=t -c user.email=t@t commit -q -m head
printf 'authority: {}\n' >"$tmp/config.yaml"
cat >"$tmp/urzua" <<'STUB'
#!/usr/bin/env bash
echo "$*" >"$STUB_ARGS"
cat "$STUB_REPORT"
exit "$STUB_CODE"
STUB
chmod +x "$tmp/urzua"
export STUB_ARGS="$tmp/args"

reads=identity.record-symlink-escapes,identity.collision,header.required-fields,header.case-variant-key,header.field-case-mismatch,status.undeclared-value,filename.identity-pattern
report() { # status of diff.decider-required, findings JSON array, [a read rule, its status]
  jq -nc --arg s "$1" --argjson f "$2" --arg reads "$reads" --arg rr "${3:-}" --arg rs "${4:-}" '
    {status: "x", notices: [], findings: $f,
     rules_executed: ([{rule: "diff.decider-required", status: $s, population: {eligible: 2, examined: 1}}]
       + ($reads | split(",") | map({rule: ., status: (if . == $rr then $rs else "ran" end), population: {}})))}'
}
finding() { # rule, file, [extra JSON members]
  printf '{"rule":"%s","severity":"error","file":"%s","message":"m"%s}' "$1" "$2" "${3:-}"
}
case_() { # name, expected exit, stub exit, report text, [base ref], [actors]
  local name="$1" want="$2"
  printf '%s' "$4" >"$tmp/report.in"
  (cd "$tmp/head" && STUB_CODE="$3" STUB_REPORT="$tmp/report.in" \
    "$gate" "$tmp/urzua" "$tmp/config.yaml" "${5:-main}" "$tmp/out.json" ${6:+"$6"}) >"$tmp/log" 2>&1
  local got=$?
  if [ "$got" -eq "$want" ]; then echo "ok   $name"; else
    echo "FAIL $name: exit $got, want $want" >&2; cat "$tmp/log" >&2; fails=$((fails + 1))
  fi
}

err='{"rule":"diff.decider-required","severity":"error","file":".github/workflows/ci.yml","message":"a protected path changed"}'
case_ "a blocking finding fails" 1 1 "$(report ran "[$err]")"
case_ "a clean run passes" 0 0 "$(report ran '[]')"
case_ "an info finding passes" 0 0 "$(report ran '[{"rule":"diff.decider-required","severity":"info","file":"a.md","message":"m"}]')"
case_ "a waived finding passes" 0 0 "$(report ran '[{"rule":"diff.decider-required","severity":"error","waived":"W-1","file":"a.md","message":"m"}]')"
case_ "a symlinked changed record fails" 1 1 "$(report ran "[$(finding identity.record-symlink-escapes docs/adr/ADR-1-a.md)]")"
case_ "a changed record with no readable header fails" 1 1 "$(report ran "[$(finding header.required-fields docs/adr/ADR-1-a.md)]")"
case_ "a read rule's finding with no file fails" 1 1 "$(report ran '[{"rule":"identity.collision","severity":"error","message":"m"}]')"
case_ "a read rule's error on an unchanged path passes" 0 1 "$(report ran "[$(finding header.required-fields docs/adr/ADR-2-b.md)]")"
case_ "a read rule's waived error on a changed path still fails" 1 1 "$(report ran "[$(finding header.required-fields docs/adr/ADR-1-a.md ',"waived":"W-1"')]")"
case_ "another rule's error on a changed path does not fail this gate" 0 1 "$(report ran "[$(finding field.quality docs/adr/ADR-1-a.md)]")"
case_ "a read rule that did not run fails" 2 0 "$(report ran '[]' header.required-fields not-enabled)"
case_ "a read rule missing from the report fails" 2 0 '{"status":"ok","rules_executed":[{"rule":"diff.decider-required","status":"ran","population":{}}],"findings":[],"notices":[]}'
case_ "a run that could not run fails" 2 2 '{"status":"not-run","rules_executed":[],"findings":[],"notices":[{"message":"config does not load"}]}'
case_ "a rule that did not run fails" 2 0 "$(report not-applicable '[]')"
case_ "a report without the rule fails" 2 0 '{"status":"ok","rules_executed":[],"findings":[],"notices":[]}'
case_ "output that is not JSON fails" 2 0 'not json'
case_ "a base ref missing from the checkout fails" 2 0 "$(report ran '[]')" no-such-branch

case_ "the actors file and the base config are passed" 0 0 "$(report ran '[]')" main "$tmp/actors.json"
if grep -qx -- "--config $tmp/config.yaml check --base refs/remotes/origin/main --rules diff.decider-required,$reads --actors $tmp/actors.json" "$tmp/args"; then
  echo "ok   the command line"
else
  echo "FAIL the command line: $(cat "$tmp/args")" >&2; fails=$((fails + 1))
fi

# Paths are compared as bytes, whatever they hold and however many there are.
commit() { git -C "$tmp/head" add -A && git -C "$tmp/head" -c user.name=t -c user.email=t@t commit -q -m "$1"; }
accents="docs/adr/ADR-3-$(printf '\303\251%.0s' {1..60}).md"
odd="docs/adr/ADR-4-"$'q"u\\o]t\ne[$(x)`x`*'".md"
echo x >"$tmp/head/$accents"
echo x >"$tmp/head/$odd"
echo x >"$tmp/head/docs/adr/null"
commit odd
file_report() { jq -nc --argjson r "$(report ran '[]')" --arg f "$1" '$r | .findings = [{rule: "header.required-fields", severity: "error", file: $f, message: "m"}]'; }
case_ "a read rule's error on a path of quotes, brackets and a newline fails" 1 1 "$(file_report "$odd")"
if grep -q '^::error file=docs/adr/ADR-4-q"u\\o\]t%0Ae' "$tmp/log"; then echo "ok   a newline in a path stays in its annotation"; else
  echo "FAIL the annotation: $(cat "$tmp/log")" >&2; fails=$((fails + 1))
fi
case_ "a read rule's error on a path named null fails" 1 1 "$(file_report docs/adr/null)"
case_ "a read rule's error on a path like a changed one passes" 0 1 "$(file_report 'docs/adr/ADR-*-a.md')"
# jq reads raw text in blocks of 4095 bytes. Names before the accented one, of
# 4000 and then 4001 bytes in all, end the first block inside it at an odd and
# at an even byte, one of which is the middle of a character.
for total in 4000 4001; do
  rm -rf "$tmp/head/.pad"
  mkdir "$tmp/head/.pad"
  for i in $(seq 10 28); do : >"$tmp/head/.pad/$i$(printf 'a%.0s' $(seq 193))"; done
  : >"$tmp/head/.pad/29$(printf 'a%.0s' $(seq $((total - 3827))))"
  commit "pad $total"
  case_ "a read rule's error on an accented path after $total bytes fails" 1 1 "$(file_report "$accents")"
done
# More than one program argument can hold (128 KiB on Linux).
mkdir "$tmp/head/many"
long="$(printf 'a%.0s' {1..200})"
for i in $(seq 800); do : >"$tmp/head/many/$long$i"; done
commit many
case_ "a blocking finding in a change of many paths fails" 1 1 "$(report ran "[$err]")"
case_ "a read rule's error on an accented path among many fails" 1 1 "$(file_report "$accents")"
case_ "a clean change of many paths passes" 0 0 "$(report ran '[]')"
nul="$(jq -nc --argjson r "$(report ran '[]')" --arg f "$accents" '$r | .findings =
  [{rule: "header.required-fields", severity: "error", file: "docs/adr/other.md", message: "a\u0000b\u0000"},
   {rule: "header.required-fields", severity: "error", file: $f, message: "m"}]')"
case_ "a NUL in one message does not hide the next finding" 1 1 "$nul"
case_ "findings that are not a list fail" 2 1 "$(report ran '3')"
case_ "no findings member fails" 2 0 "$(jq -c 'del(.findings)' <<<"$(report ran '[]')")"
case_ "a finding that names no rule fails" 2 1 "$(report ran '[{"severity":"error","file":"a.md","message":"m"}]')"
case_ "a finding of an unreadable shape fails" 2 1 "$(report ran '[3]')"

[ "$fails" -eq 0 ] || { echo "$fails case(s) failed" >&2; exit 1; }

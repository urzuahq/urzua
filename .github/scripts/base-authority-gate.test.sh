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
if grep -qx -- "--config $tmp/config.yaml check --base origin/main --rules diff.decider-required,$reads --actors $tmp/actors.json" "$tmp/args"; then
  echo "ok   the command line"
else
  echo "FAIL the command line: $(cat "$tmp/args")" >&2; fails=$((fails + 1))
fi

[ "$fails" -eq 0 ] || { echo "$fails case(s) failed" >&2; exit 1; }

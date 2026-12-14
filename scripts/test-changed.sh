#!/usr/bin/env bash
# Runs the tests a push can have broken, and no others: the Rust tests of the
# workspace crates whose files changed against the base plus the crates that depend
# on them, and the repo-wide guard checks when the paths they read changed. A push
# that changes only records or docs runs nothing. CI runs the full suite.
#
#   scripts/test-changed.sh              run the selection
#   scripts/test-changed.sh --dry-run    print the selection, run nothing
#
#   URZUA_TEST_BASE            the base ref (default origin/main); the diff is taken
#                              from its merge-base with HEAD
#   URZUA_TEST_CHANGED_FILES   a newline-separated file list used instead of git
#   URZUA_PREPUSH_TESTS=skip   run nothing and say so
set -uo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root" || exit 2
dry=0
[ "${1:-}" = "--dry-run" ] && dry=1

if [ "${URZUA_PREPUSH_TESTS:-}" = "skip" ]; then
  echo "test-changed: URZUA_PREPUSH_TESTS=skip, so NO tests ran; CI runs them."
  exit 0
fi

if [ -n "${URZUA_TEST_CHANGED_FILES+x}" ]; then
  changed="$URZUA_TEST_CHANGED_FILES"
else
  base="$(git merge-base "${URZUA_TEST_BASE:-origin/main}" HEAD 2>/dev/null)" || {
    echo "test-changed: cannot find a merge-base with ${URZUA_TEST_BASE:-origin/main}; no tests ran (fetch it, or set URZUA_TEST_BASE)." >&2
    exit 0
  }
  changed="$(git diff --name-only "$base" HEAD)"
fi

if [ -z "$changed" ]; then
  echo "test-changed: nothing changed against the base; no tests ran."
  exit 0
fi

# Prints "<package>\t<manifest dir relative to the root>\t<dependencies>\t<cargo target flags>".
# The flags name the crate's unit-test targets (lib and bins); integration tests are chosen below.
packages="$(cd rust && cargo metadata --no-deps --offline --format-version 1 2>/dev/null | python3 -I -c '
import json, os, sys
meta = json.load(sys.stdin)
names = {p["name"] for p in meta["packages"]}
root = os.path.dirname(meta["workspace_root"].rstrip("/"))
for p in meta["packages"]:
    d = os.path.relpath(os.path.dirname(p["manifest_path"]), root)
    deps = " ".join(sorted(x["name"] for x in p["dependencies"] if x["name"] in names))
    flags = []
    for t in p["targets"]:
        k = t["kind"]
        if "lib" in k or "rlib" in k:
            flags.append("--lib")
        elif "bin" in k:
            flags += ["--bin", t["name"]]
    print(p["name"], d, deps, " ".join(flags), sep="\t")
')" || packages=""
if [ -z "$packages" ]; then
  echo "test-changed: cargo metadata gave no workspace packages; no tests ran (CI runs them)." >&2
  exit 0
fi

selected="$(printf '%s\n' "$changed" | python3 -I -c '
import re, sys
pk = {}
for line in sys.argv[1].splitlines():
    n, d, deps, flags = (line.split("\t") + ["", ""])[:4]
    pk[n] = (d, deps.split(), flags)
changed = [l for l in sys.stdin.read().splitlines() if l]

def owner(f):
    best = None
    for n, (d, _, _) in pk.items():
        if f.startswith(d + "/") and (best is None or len(d) > len(pk[best][0])):
            best = n
    return best

hit, tests, notes = set(), {}, []
for f in changed:
    o = owner(f)
    if not o:
        continue
    hit.add(o)
    rel = f[len(pk[o][0]) + 1:]
    m = re.fullmatch(r"tests/([^/]+)\.rs", rel)
    if m and m.group(1) != "acceptance":
        tests.setdefault(o, set()).add(m.group(1))
    elif rel.startswith("tests/common/"):
        notes.append("a shared test helper changed (" + f + "); CI runs the tests that use it")
grew = True
while grew:
    grew = False
    for n, (_, deps, _) in pk.items():
        if n not in hit and any(x in hit for x in deps):
            hit.add(n)
            grew = True
guard = any(f.startswith("rust/") and f.endswith(".rs") for f in changed) and "urzua-cli" in pk
if guard:
    tests.setdefault("urzua-cli", set()).add("fn_length_ratchet")
for n in sorted(set(hit) | set(tests)):
    cmd = "cargo test -p " + n
    if n in hit:
        cmd += " " + pk[n][2]
    for t in sorted(tests.get(n, ())):
        cmd += " --test " + t
    print("PLAN\t" + cmd + " --no-fail-fast")
for note in notes:
    print("NOTE\t" + note)
' "$packages")"

has() { printf '%s\n' "$changed" | grep -Eq "$1"; }

plan=()
while IFS=$'\t' read -r kind text; do
  case "$kind" in
    PLAN) plan+=("$text") ;;
    NOTE) echo "test-changed: $text." ;;
  esac
done <<<"$selected"
if has '^(\.changeset/|rust/Cargo\.toml$|\.github/scripts/release-)'; then
  plan+=(".github/scripts/release-invariants.test.sh")
  plan+=(".github/scripts/release-invariants.sh .changeset rust/Cargo.toml \"\$(git tag --sort=-v:refname | head -1)\"")
fi
if has '^rust/(Cargo\.(toml|lock)|rust-toolchain|\.cargo/)'; then
  echo "test-changed: a workspace-wide file changed (Cargo manifest, lock or toolchain); only CI runs every crate."
fi

if [ "${#plan[@]}" -gt 0 ]; then
  echo "test-changed: unit tests of the changed crates and their dependents, the guards, and the integration tests this push changed; every other test stays in CI."
fi
if [ "${#plan[@]}" -eq 0 ]; then
  echo "test-changed: no Rust or release path changed; no tests ran."
  exit 0
fi

fails=0
for cmd in "${plan[@]}"; do
  echo "test-changed: ${cmd:0:110}$([ "${#cmd}" -gt 110 ] && echo ' ...')"
  [ "$dry" -eq 1 ] && continue
  case "$cmd" in
    cargo*) (cd rust && CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}" eval "$cmd --locked") || fails=$((fails + 1)) ;;
    *) eval "$cmd" || fails=$((fails + 1)) ;;
  esac
done
[ "$fails" -eq 0 ] || { echo "test-changed: $fails command(s) failed." >&2; exit 1; }
echo "test-changed: ok"

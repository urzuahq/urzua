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
# The flags name every test target but `acceptance`, the corpus runner: one process of several
# minutes that CI shards, which would be most of the push.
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
        elif "test" in k and t["name"] != "acceptance":
            flags += ["--test", t["name"]]
    print(p["name"], d, deps, " ".join(flags), sep="\t")
')" || packages=""
if [ -z "$packages" ]; then
  echo "test-changed: cargo metadata gave no workspace packages; no tests ran (CI runs them)." >&2
  exit 0
fi

selected="$(printf '%s\n' "$changed" | python3 -I -c '
import sys
pk = {}
for line in sys.argv[1].splitlines():
    n, d, deps = (line.split("\t") + ["", ""])[:3]
    pk[n] = (d, deps.split())
changed = [l for l in sys.stdin.read().splitlines() if l]
hit = set()
for f in changed:
    best = None
    for n, (d, _) in pk.items():
        if f.startswith(d + "/") and (best is None or len(d) > len(pk[best][0])):
            best = n
    if best:
        hit.add(best)
grew = True
while grew:
    grew = False
    for n, (_, deps) in pk.items():
        if n not in hit and any(x in hit for x in deps):
            hit.add(n)
            grew = True
print(" ".join(sorted(hit)))
' "$packages")"

has() { printf '%s\n' "$changed" | grep -Eq "$1"; }

plan=()
for p in $selected; do
  flags="$(printf '%s\n' "$packages" | awk -F'\t' -v p="$p" '$1 == p { print $4 }')"
  plan+=("cargo test -p $p $flags --no-fail-fast")
done
if printf '%s\n' "$packages" | grep -q '^urzua-cli	' && { [ -n "$selected" ] || has '^rust/.*\.rs$'; }; then
  case " $selected " in
    *" urzua-cli "*) ;;
    *) plan+=("cargo test -p urzua-cli --test fn_length_ratchet --no-fail-fast") ;;
  esac
fi
if has '^(\.changeset/|rust/Cargo\.toml$|\.github/scripts/release-)'; then
  plan+=(".github/scripts/release-invariants.test.sh")
  plan+=(".github/scripts/release-invariants.sh .changeset rust/Cargo.toml \"\$(git tag --sort=-v:refname | head -1)\"")
fi
if has '^rust/(Cargo\.(toml|lock)|rust-toolchain|\.cargo/)'; then
  echo "test-changed: a workspace-wide file changed (Cargo manifest, lock or toolchain); only CI runs every crate."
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

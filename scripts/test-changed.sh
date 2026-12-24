#!/usr/bin/env bash
# Runs the tests a push can have broken, and no others: the unit tests of the
# workspace crates whose files changed and of the crates that depend on them, the
# integration test files the push itself changed, and the repo-wide guards when the
# paths they read changed. A push that changes only records or docs runs nothing.
# Every other test stays in CI. When the selection itself cannot be made, it runs
# the unit tests of every crate and the guards instead, and says why.
#
#   scripts/test-changed.sh              run the selection
#   scripts/test-changed.sh --dry-run    print the selection, run nothing (a pushed commit that
#                                        is not HEAD is selected from the checked-out tree's crates)
#   scripts/test-changed.sh --push-refs  test each commit a pre-push hook's stdin says is
#                                        being pushed (once each; a delete-only push runs
#                                        nothing), not HEAD
#   scripts/test-changed.sh --tip <sha>  test one commit. A commit that is not HEAD is run
#                                        in a temporary detached worktree sharing this
#                                        tree's cargo target directory; HEAD runs in place
#
#   URZUA_TEST_BASE            the base ref (default refs/remotes/origin/main); the diff is taken
#                              from its merge-base with the tip
#   URZUA_TEST_CHANGED_FILES   a newline-separated file list used instead of git
#   URZUA_TEST_DELETED_FILES   with the list above, the ones it holds that were deleted
#   URZUA_PREPUSH_TESTS=skip   run nothing and say so
set -uo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root" || exit 2
dry=0
push_refs=0
tip=""
while [ $# -gt 0 ]; do
  case "$1" in
    --dry-run) dry=1 ;;
    --push-refs) push_refs=1 ;;
    --tip) tip="${2:-}"; shift ;;
  esac
  shift
done

if [ "${URZUA_PREPUSH_TESTS:-}" = "skip" ]; then
  echo "test-changed: URZUA_PREPUSH_TESTS=skip, so NO tests ran; CI runs them."
  exit 0
fi

if [ "$push_refs" -eq 1 ] && [ -z "$tip" ] && [ ! -t 0 ]; then
  seen=" " tips=() lines=0
  while read -r _lref lsha _rref _rsha; do
    [ -n "$lsha" ] || continue
    lines=$((lines + 1))
    case "$lsha" in 0000000000000000000000000000000000000000) continue ;; esac
    git cat-file -e "$lsha^{commit}" 2>/dev/null || continue
    case "$seen" in *" $lsha "*) continue ;; esac
    seen="$seen$lsha "
    tips+=("$lsha")
  done
  if [ "${#tips[@]}" -eq 0 ] && [ "$lines" -gt 0 ]; then
    echo "test-changed: this push deletes refs and sends no commit; no tests ran."
    exit 0
  fi
  if [ "${#tips[@]}" -gt 0 ]; then
    rc=0
    for t in "${tips[@]}"; do
      echo "test-changed: testing pushed commit ${t:0:12}"
      "$root/scripts/test-changed.sh" --tip "$t" $([ "$dry" -eq 1 ] && echo --dry-run) || rc=1
    done
    exit "$rc"
  fi
fi

fallback=""
work="$root"
changed="" live=""
if [ -n "${URZUA_TEST_CHANGED_FILES+x}" ]; then
  changed="$URZUA_TEST_CHANGED_FILES"
  live="$changed"
  if [ -n "${URZUA_TEST_DELETED_FILES:-}" ]; then
    live="$(printf '%s\n' "$changed" | grep -vxF -f <(printf '%s\n' "$URZUA_TEST_DELETED_FILES"))"
  fi
else
  [ -n "$tip" ] || tip=HEAD
  if base="$(git merge-base "${URZUA_TEST_BASE:-refs/remotes/origin/main}" "$tip" 2>/dev/null)"; then
    changed="$(git diff --no-renames --name-only "$base" "$tip")"
    live="$(git diff --no-renames --diff-filter=d --name-only "$base" "$tip")"
    if [ -z "$changed" ]; then
      echo "test-changed: nothing changed against the base; no tests ran."
      exit 0
    fi
  else
    fallback="cannot find a merge-base of ${URZUA_TEST_BASE:-refs/remotes/origin/main} and $tip (a shallow clone, or the base was not fetched)"
  fi
fi

if [ -z "$fallback" ] && [ -z "$changed" ]; then
  echo "test-changed: nothing changed against the base; no tests ran."
  exit 0
fi

wt=""
cleanup() { [ -z "$wt" ] || git worktree remove --force "$wt" >/dev/null 2>&1; }
trap cleanup EXIT
if [ "$dry" -eq 0 ] && [ -z "${URZUA_TEST_CHANGED_FILES+x}" ] && [ -n "$changed$fallback" ]; then
  if [ "$(git rev-parse "$tip^{commit}" 2>/dev/null)" != "$(git rev-parse HEAD 2>/dev/null)" ]; then
    wt="$(mktemp -d)"
    if git worktree add -q --detach "$wt" "$tip" 2>/dev/null; then
      work="$wt"
      export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$root/rust/target}"
      echo "test-changed: running $tip in a temporary worktree, not this working tree."
    else
      rm -rf "$wt"; wt=""
      echo "test-changed: could not make a worktree for $tip; running in this working tree." >&2
    fi
  elif [ -n "$(git status --porcelain 2>/dev/null)" ]; then
    echo "test-changed: this working tree has uncommitted changes, and they are included in the run."
  fi
fi

plan=()
guards_only_plan() {
  plan+=("cargo test -p urzua-cli --test fn_length_ratchet --no-fail-fast")
  plan+=(".github/scripts/release-invariants.test.sh")
  plan+=(".github/scripts/release-invariants.sh .changeset rust/Cargo.toml \"\$(git tag --sort=-v:refname | head -1)\"")
}
all_units_plan() {
  plan+=("cargo test --workspace --lib --bins --no-fail-fast")
  guards_only_plan
}

if [ -z "$fallback" ]; then
  # "<package>\t<manifest dir relative to the root>\t<dependencies>\t<unit-test flags>"
  packages="$(cd "$work/rust" && cargo metadata --no-deps --offline --format-version 1 2>/dev/null | python3 -I -c '
import json, os, sys
meta = json.load(sys.stdin)
names = {p["name"] for p in meta["packages"]}
root = os.path.dirname(meta["workspace_root"].rstrip("/"))
for p in meta["packages"]:
    d = os.path.relpath(os.path.dirname(p["manifest_path"]), root)
    deps = " ".join(sorted(x["name"] for x in p["dependencies"] if x["name"] in names))
    kinds = [k for t in p["targets"] for k in t["kind"]]
    flags = []
    if "lib" in kinds or "rlib" in kinds:
        flags.append("--lib")
    if "bin" in kinds:
        flags.append("--bins")
    print(p["name"], d, deps, " ".join(flags), sep="\t")
')"
  [ -n "$packages" ] || fallback="cargo metadata gave no workspace packages"
fi

selected=""
if [ -z "$fallback" ]; then
  selected="$(printf '%s\n' "$changed" | LIVE="$live" python3 -I -c '
import os, re, sys
pk = {}
for line in sys.argv[1].splitlines():
    n, d, deps, flags = (line.split("\t") + ["", ""])[:4]
    pk[n] = (d, deps.split(), flags)
changed = [l for l in sys.stdin.read().splitlines() if l]
live = set(l for l in os.environ.get("LIVE", "").splitlines() if l)

def owner(f):
    best = None
    for n, (d, _, _) in pk.items():
        if f.startswith(d + "/") and (best is None or len(d) > len(pk[best][0])):
            best = n
    return best

hit, tests, notes = set(), {}, []
wide = [f for f in changed if re.fullmatch(r"rust/(Cargo\.(toml|lock)|rust-toolchain(\.toml)?)|rust/\.cargo/.*", f)]
if wide:
    hit |= set(pk)
    notes.append("a workspace-wide file changed (" + wide[0] + "); running the unit tests of every crate, and its integration tests stay in CI")
for f in changed:
    o = owner(f)
    if not o:
        continue
    hit.add(o)
    rel = f[len(pk[o][0]) + 1:]
    m = re.fullmatch(r"tests/([^/]+)\.rs", rel)
    if m and m.group(1) != "acceptance" and f in live:
        tests.setdefault(o, set()).add(m.group(1))
    elif rel.startswith("tests/acceptance/") and f in live:
        tests.setdefault(o, set()).add("acceptance_bug_gate")
    elif rel.startswith("tests/common/"):
        notes.append("a shared test helper changed (" + f + "); CI runs the tests that use it")
grew = True
while grew:
    grew = False
    for n, (_, deps, _) in pk.items():
        if n not in hit and any(x in hit for x in deps):
            hit.add(n)
            grew = True
guard = "urzua-cli" in pk and any(
    (f.startswith("rust/") and f.endswith(".rs")) or f == "rust/fn-length-ceilings.tsv" for f in changed)
if guard:
    tests.setdefault("urzua-cli", set()).add("fn_length_ratchet")
for n in sorted(set(hit) | set(tests)):
    cmd = "cargo test -p " + n
    if n in hit and pk[n][2]:
        cmd += " " + pk[n][2]
    for t in sorted(tests.get(n, ())):
        cmd += " --test " + t
    print("PLAN\t" + cmd + " --no-fail-fast")
for note in notes:
    print("NOTE\t" + note)
print("END")
' "$packages")" || fallback="the selection step failed"
  case "$selected" in *END) ;; *) [ -n "$fallback" ] || fallback="the selection step gave no result" ;; esac
fi

has() { printf '%s\n' "$changed" | grep -Eq "$1"; }

if [ -n "$fallback" ]; then
  echo "test-changed: $fallback; running the unit tests of every crate and the guards instead."
  all_units_plan
else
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
  if [ "${#plan[@]}" -gt 0 ]; then
    echo "test-changed: unit tests of the changed crates and their dependents, the guards, and the integration tests this push changed; every other test stays in CI."
  else
    echo "test-changed: no Rust or release path changed; no tests ran."
    exit 0
  fi
fi

fails=0
for cmd in "${plan[@]}"; do
  echo "test-changed: $cmd"
  [ "$dry" -eq 1 ] && continue
  case "$cmd" in
    cargo*)
      # A pre-push hook in a linked worktree has GIT_DIR and friends set; a test that
      # builds a fixture repository would otherwise commit to the branch being pushed.
      (
        unset $(git rev-parse --local-env-vars)
        cd "$work/rust" && CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}" eval "$cmd --locked"
      ) || fails=$((fails + 1)) ;;
    *) (cd "$work" && eval "$cmd") || fails=$((fails + 1)) ;;
  esac
done
if [ "$dry" -eq 1 ]; then
  echo "test-changed: dry run, nothing ran."
  exit 0
fi
[ "$fails" -eq 0 ] || { echo "test-changed: $fails command(s) failed." >&2; exit 1; }
echo "test-changed: ok"

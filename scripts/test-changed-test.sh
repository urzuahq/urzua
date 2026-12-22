#!/bin/bash
# Tests for scripts/test-changed.sh. Each scenario builds a tiny workspace (crates
# a, b and d, where b depends on a, plus a urzua-cli) in a temp directory with a copy
# of the script. `cargo test` is a stub that records its arguments and environment and
# fails on demand; `cargo metadata` is the real one.
set -u

here="$(cd "$(dirname "$0")" && pwd)"
script="${TEST_CHANGED_SCRIPT:-$here/test-changed.sh}"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fails=0
pass() { echo "ok   $1"; }
flunk() { echo "FAIL $1" >&2; fails=$((fails + 1)); }

repo="$tmp/repo"
mkdir -p "$repo/scripts" "$repo/.github/scripts" "$tmp/bin"
cp "$script" "$repo/scripts/test-changed.sh"
(
  cd "$repo" || exit 1
  mkdir -p rust/crates/a/src rust/crates/b/src rust/crates/d/src rust/crates/urzua-cli/src rust/crates/a/tests rust/crates/urzua-cli/tests
  printf '[workspace]\nresolver = "2"\nmembers = ["crates/*"]\n' >rust/Cargo.toml
  for c in a b d urzua-cli; do
    dep=""
    [ "$c" = b ] && dep='a = { path = "../a" }'
    printf '[package]\nname = "%s"\nversion = "0.1.0"\nedition = "2021"\n[dependencies]\n%s\n' "$c" "$dep" >"rust/crates/$c/Cargo.toml"
    : >"rust/crates/$c/src/lib.rs"
  done
)

real_cargo="$(command -v cargo)"
real_python="$(command -v python3)"
cat >"$tmp/bin/cargo" <<STUB
#!/bin/sh
if [ "\$1" = metadata ]; then
  [ -n "\${STUB_METADATA_FAIL:-}" ] && exit 1
  exec "$real_cargo" "\$@"
fi
{ echo "ARGV \$*"; echo "PWD=\$PWD"; echo "TARGET=\${CARGO_TARGET_DIR-unset}"; echo "GIT_DIR=\${GIT_DIR-unset}"; echo "GIT_INDEX_FILE=\${GIT_INDEX_FILE-unset}"; } >>"\$STUB_LOG"
[ -n "\${STUB_CARGO_FAIL:-}" ] && exit 3
exit 0
STUB
cat >"$tmp/bin/python3" <<STUB
#!/bin/sh
if [ -n "\${STUB_PY_FAIL_SECOND:-}" ] && [ "\$#" -ge 4 ]; then exit 1; fi
exec "$real_python" "\$@"
STUB
chmod +x "$tmp/bin/cargo" "$tmp/bin/python3"
export STUB_LOG="$tmp/cargo.log"

plan() { # file list -> dry-run output
  URZUA_TEST_CHANGED_FILES="$1" "$repo/scripts/test-changed.sh" --dry-run 2>&1
}
run() { # file list, then env assignments -> real run output (stdout and stderr); sets code
  local files="$1"
  shift
  : >"$STUB_LOG"
  out="$(env PATH="$tmp/bin:$PATH" URZUA_TEST_CHANGED_FILES="$files" "$@" "$repo/scripts/test-changed.sh" 2>&1)"
  code=$?
}
expect_has() { case "$2" in *"$3"*) pass "$1" ;; *) flunk "$1: missing '$3' in: $2" ;; esac; }
expect_lacks() { case "$2" in *"$3"*) flunk "$1: unexpected '$3' in: $2" ;; *) pass "$1" ;; esac; }
expect_code() { [ "$2" -eq "$3" ] && pass "$1" || flunk "$1 (exit $2, wanted $3): $out"; }

out="$(plan 'docs/adr/ADR-1-x.md
docs/milestones/MILE-1-y.md')"
expect_has "a records and docs push runs no tests" "$out" "no tests ran"
expect_lacks "a records and docs push names no cargo command" "$out" "cargo test"

out="$(plan 'rust/crates/a/src/lib.rs')"
expect_has "a change in a crate runs that crate's unit tests" "$out" "cargo test -p a --lib"
expect_has "a change in a crate runs the crates that depend on it" "$out" "cargo test -p b --lib"
expect_lacks "a change in a crate leaves an unrelated crate alone" "$out" "cargo test -p d"
expect_has "a Rust change runs the length guard" "$out" "--test fn_length_ratchet"
expect_has "the run says what stays in CI" "$out" "every other test stays in CI"
expect_lacks "a dry run does not say ok" "$out" "test-changed: ok"
expect_has "a dry run says nothing ran" "$out" "dry run, nothing ran"

out="$(plan 'rust/crates/b/src/lib.rs')"
expect_has "a change in a dependent crate runs it" "$out" "cargo test -p b --lib"
expect_lacks "a change in a dependent does not run what it depends on" "$out" "cargo test -p a "

out="$(plan 'rust/crates/urzua-cli/tests/as_of_integration.rs')"
expect_has "a changed integration file is run by name" "$out" "--test as_of_integration"
expect_lacks "an integration file change does not run other files" "$out" "--test other_integration"
out="$(plan 'rust/crates/urzua-cli/tests/acceptance.rs')"
expect_lacks "the corpus runner is never run before a push" "$out" "--test acceptance "
out="$(plan 'rust/crates/urzua-cli/tests/acceptance/bug-ledger.yaml')"
expect_has "a change under tests/acceptance runs the gate over its lists" "$out" "--test acceptance_bug_gate"
out="$(plan 'rust/crates/urzua-cli/tests/common/mod.rs')"
expect_has "a changed shared test helper is left to CI, and says so" "$out" "CI runs the tests that use it"

# A deleted integration test must not become --test <name>; its crate still gets its unit tests.
out="$(URZUA_TEST_CHANGED_FILES='rust/crates/a/tests/gone.rs' URZUA_TEST_DELETED_FILES='rust/crates/a/tests/gone.rs' "$repo/scripts/test-changed.sh" --dry-run 2>&1)"
expect_lacks "a deleted integration file is not run by name" "$out" "--test gone"
expect_has "a deleted integration file still selects its crate's unit tests" "$out" "cargo test -p a --lib"

out="$(plan 'rust/fn-length-ceilings.tsv')"
expect_has "a change to the ceilings file runs the length guard" "$out" "--test fn_length_ratchet"

for f in rust/Cargo.lock rust/.cargo/config.toml rust/rust-toolchain.toml; do
  out="$(plan "$f")"
  expect_has "$f runs every crate's unit tests" "$out" "cargo test -p d --lib"
  expect_has "$f says the unit tests of every crate run" "$out" "running the unit tests of every crate"
  expect_lacks "$f does not say only CI runs them" "$out" "only CI runs every crate"
done

out="$(plan '.changeset/x.md')"
expect_has "a changeset runs the release invariants' own tests" "$out" "release-invariants.test.sh"
expect_has "a changeset runs the invariants on the ref" "$out" "release-invariants.sh .changeset"
expect_lacks "a changeset runs no cargo test" "$out" "cargo test"
out="$(plan 'rust/Cargo.toml')"
expect_has "the manifest runs the release invariants" "$out" "release-invariants.test.sh"
out="$(plan '.github/scripts/release-guard.sh')"
expect_has "a release script runs the release invariants" "$out" "release-invariants.test.sh"
expect_lacks "a release script runs no cargo test" "$out" "cargo test"

out="$(URZUA_PREPUSH_TESTS=skip URZUA_TEST_CHANGED_FILES='rust/crates/a/src/lib.rs' "$repo/scripts/test-changed.sh" 2>&1)"
code=$?
expect_has "the skip variable says it skipped" "$out" "NO tests ran"
expect_lacks "the skip variable runs nothing" "$out" "cargo test"
expect_code "the skip variable exits 0" "$code" 0

# Real runs against the cargo stub.
run 'rust/crates/a/src/lib.rs'
expect_code "a passing selection exits 0" "$code" 0
log="$(cat "$STUB_LOG")"
expect_has "cargo gets --locked" "$log" "--locked"
expect_has "cargo gets --no-fail-fast" "$log" "--no-fail-fast"
run 'rust/crates/a/src/lib.rs' STUB_CARGO_FAIL=1
expect_code "a failing cargo run fails the script" "$code" 1
: >"$STUB_LOG"
env PATH="$tmp/bin:$PATH" URZUA_TEST_CHANGED_FILES='rust/crates/a/src/lib.rs' "$repo/scripts/test-changed.sh" --dry-run >/dev/null 2>&1
[ ! -s "$STUB_LOG" ] && pass "a dry run leaves the cargo log empty" || flunk "a dry run ran cargo: $(cat "$STUB_LOG")"

# Release scripts are stubs, so a failure and a pass are both observable.
stub() { printf '#!/bin/sh\nexit %s\n' "$1" >"$repo/.github/scripts/release-invariants.test.sh"; chmod +x "$repo/.github/scripts/release-invariants.test.sh"; }
printf '#!/bin/sh\nexit 0\n' >"$repo/.github/scripts/release-invariants.sh"
chmod +x "$repo/.github/scripts/release-invariants.sh"
stub 1
run '.changeset/x.md'
expect_code "a failing release script fails the run" "$code" 1
stub 0
run '.changeset/x.md'
expect_code "passing release scripts pass the run" "$code" 0

# Git environment: a hook in a linked worktree has GIT_DIR set; cargo must not see it.
scratch="$tmp/scratch"
git init -q "$scratch" && git -C "$scratch" -c user.email=t@t -c user.name=t commit -q --allow-empty -m root
before="$(git -C "$scratch" rev-parse HEAD)"
run 'rust/crates/a/src/lib.rs' GIT_DIR="$scratch/.git" GIT_INDEX_FILE="$scratch/.git/index"
log="$(cat "$STUB_LOG")"
expect_has "cargo sees no GIT_DIR" "$log" "GIT_DIR=unset"
expect_has "cargo sees no GIT_INDEX_FILE" "$log" "GIT_INDEX_FILE=unset"
[ "$(git -C "$scratch" rev-parse HEAD)" = "$before" ] && pass "the hook's repository gained no commit" || flunk "the hook's repository changed"

# A selection that cannot be made fails toward running.
run 'rust/crates/a/src/lib.rs' STUB_METADATA_FAIL=1
log="$(cat "$STUB_LOG")"
expect_has "a failing cargo metadata says why" "$out" "cargo metadata gave no workspace packages"
expect_has "a failing cargo metadata runs every crate's unit tests" "$log" "test --workspace --lib --bins"
expect_has "a failing cargo metadata still runs the guard" "$log" "fn_length_ratchet"
expect_has "the fallback command keeps --no-fail-fast" "$log" "--workspace --lib --bins --no-fail-fast"
run 'rust/crates/a/src/lib.rs' STUB_PY_FAIL_SECOND=1
log="$(cat "$STUB_LOG")"
expect_has "a failing selection step says so" "$out" "the selection step failed"
expect_lacks "a failing selection step does not claim nothing changed" "$out" "no Rust or release path changed"
expect_has "a failing selection step runs every crate's unit tests" "$log" "test --workspace --lib --bins"

# Git mode: the diff is taken against the base's merge-base to the tip, not the working tree.
(
  cd "$repo" || exit 1
  git init -q -b main . && git config user.email t@t && git config user.name t
  git add -A && git commit -qm base
  git checkout -qb topic
  echo y >rust/crates/d/src/lib.rs && git add -A && git commit -qm code
  mkdir -p docs && echo x >docs/a.md && git add -A && git commit -qm docs
) >/dev/null 2>&1
out="$(cd "$repo" && URZUA_TEST_BASE=main ./scripts/test-changed.sh --dry-run 2>&1)"
expect_has "a branch's earlier code commit is still selected (merge-base, not HEAD~1)" "$out" "cargo test -p d"
out="$(cd "$repo" && URZUA_TEST_BASE=nosuchref ./scripts/test-changed.sh --dry-run 2>&1)"
expect_has "an unknown base says why" "$out" "cannot find a merge-base"
expect_has "an unknown base runs every crate's unit tests" "$out" "cargo test --workspace --lib --bins"
expect_lacks "an unknown base is not a skip" "$out" "no tests ran"
# --push-refs: the pushed sha, not HEAD.
main_sha="$(git -C "$repo" rev-parse main)"
out="$(cd "$repo" && printf 'refs/heads/topic %s refs/heads/topic %s\n' "$main_sha" "$main_sha" | URZUA_TEST_BASE=main ./scripts/test-changed.sh --dry-run --push-refs 2>&1)"
expect_has "the pushed sha is tested, not HEAD" "$out" "nothing changed against the base"
(cd "$repo" && git tag before-move && echo z >rust/crates/d/src/extra.rs && git add -A && git commit -qm extra && git tag with-extra && git mv rust/crates/d/src/extra.rs rust/crates/a/src/moved.rs && git commit -qm move) >/dev/null 2>&1
out="$(cd "$repo" && URZUA_TEST_BASE=with-extra ./scripts/test-changed.sh --dry-run 2>&1)"
expect_has "a file moved out of a crate still selects that crate" "$out" "cargo test -p d"

# Pushed refs: the pushed commit is tested where it is, not the checked-out tree.
git_in() { (cd "$repo" && git "$@") >/dev/null 2>&1; }
git_in checkout -q main
git_in checkout -qb broken
(cd "$repo" && echo b >rust/crates/b/src/lib.rs) && git_in add -A && git_in commit -qm broken
git_in checkout -q topic
broken_sha="$(git -C "$repo" rev-parse broken)"
topic_sha="$(git -C "$repo" rev-parse topic)"
zero=0000000000000000000000000000000000000000
push() { # stdin lines -> output of a real run in the repo, with the stub cargo
  : >"$STUB_LOG"
  out="$(cd "$repo" && env PATH="$tmp/bin:$PATH" URZUA_TEST_BASE=main ./scripts/test-changed.sh --push-refs 2>&1)"
  code=$?
}
push <<<"refs/heads/broken $broken_sha refs/heads/broken $zero"
log="$(cat "$STUB_LOG")"
expect_code "pushing another branch's commit passes with the stub" "$code" 0
expect_has "a pushed commit that is not HEAD is selected from its own diff" "$log" "test -p b"
expect_lacks "a pushed commit that is not HEAD does not select HEAD's crate" "$log" "test -p d"
case "$log" in *"PWD=$repo/rust"*) flunk "a pushed commit that is not HEAD ran in the checked-out tree" ;; *) pass "a pushed commit that is not HEAD ran outside the checked-out tree" ;; esac
expect_has "the temporary worktree shares this tree's target directory" "$log" "TARGET=$repo/rust/target"
expect_has "the run says it used a temporary worktree" "$out" "temporary worktree"
[ "$(git -C "$repo" worktree list | wc -l)" -eq 1 ] && pass "the temporary worktree is removed afterwards" || flunk "a worktree was left behind"

out="$(cd "$repo" && env PATH="$tmp/bin:$PATH" URZUA_TEST_BASE=main ./scripts/test-changed.sh --push-refs --dry-run 2>&1 <<<"refs/heads/broken $broken_sha refs/heads/broken $zero")"
expect_lacks "a dry run makes no temporary worktree" "$out" "temporary worktree"
expect_has "a dry run still prints the pushed commit's selection" "$out" "cargo test -p b"

push <<<"refs/heads/topic $topic_sha refs/heads/topic $zero"
log="$(cat "$STUB_LOG")"
expect_has "a pushed HEAD runs in place" "$log" "PWD=$repo/rust"
expect_lacks "a pushed HEAD does not make a worktree" "$out" "temporary worktree"
expect_lacks "a clean pushed HEAD does not warn about uncommitted changes" "$out" "uncommitted"
echo dirty >"$repo/untracked.txt"
push <<<"refs/heads/topic $topic_sha refs/heads/topic $zero"
expect_has "a dirty tree at the pushed HEAD says its changes are included" "$out" "uncommitted changes, and they are included"
rm -f "$repo/untracked.txt"

push <<EOS
refs/heads/broken $broken_sha refs/heads/broken $zero
refs/heads/topic $topic_sha refs/heads/topic $zero
refs/heads/again $broken_sha refs/heads/again $zero
EOS
log="$(cat "$STUB_LOG")"
expect_has "every pushed ref is tested: the first" "$log" "test -p b"
expect_has "every pushed ref is tested: the second" "$log" "test -p d"
[ "$(printf '%s\n' "$out" | grep -c "testing pushed commit ${broken_sha:0:12}")" -eq 1 ] && pass "a ref equal to an earlier one is not run again" || flunk "the repeated sha ran twice: $out"

push <<<"(delete) $zero refs/heads/gone abc"
expect_has "a delete-only push says it ran nothing" "$out" "deletes refs"
[ ! -s "$STUB_LOG" ] && pass "a delete-only push starts no cargo" || flunk "a delete-only push ran cargo: $(cat "$STUB_LOG")"

[ "$fails" -eq 0 ] || { echo "$fails scenario(s) failed" >&2; exit 1; }
echo "all scenarios passed"

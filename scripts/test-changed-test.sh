#!/bin/bash
# Tests for scripts/test-changed.sh. Each scenario builds a tiny workspace (crates
# a, b and d, where b depends on a) in a temp directory with a copy of the
# script; nothing is compiled or run except stubs.
set -u

here="$(cd "$(dirname "$0")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fails=0
pass() { echo "ok   $1"; }
flunk() { echo "FAIL $1" >&2; fails=$((fails + 1)); }

repo="$tmp/repo"
mkdir -p "$repo/scripts" "$repo/.github/scripts"
cp "$here/test-changed.sh" "$repo/scripts/"
(
  cd "$repo" || exit 1
  mkdir -p rust/crates/a/tests rust/crates/urzua-cli/tests rust/crates/a/src rust/crates/b/src rust/crates/d/src rust/crates/urzua-cli/src
  printf '[workspace]\nresolver = "2"\nmembers = ["crates/*"]\n' >rust/Cargo.toml
  for c in a b d urzua-cli; do
    dep=""
    [ "$c" = b ] && dep='a = { path = "../a" }'
    printf '[package]\nname = "%s"\nversion = "0.1.0"\nedition = "2021"\n[dependencies]\n%s\n' "$c" "$dep" >"rust/crates/$c/Cargo.toml"
    : >"rust/crates/$c/src/lib.rs"
  done
)

plan() { # files... -> the plan lines on stdout
  URZUA_TEST_CHANGED_FILES="$1" "$repo/scripts/test-changed.sh" --dry-run 2>&1
}
expect_has() { # name, output, needle
  case "$2" in *"$3"*) pass "$1" ;; *) flunk "$1: missing '$3' in: $2" ;; esac
}
expect_lacks() {
  case "$2" in *"$3"*) flunk "$1: unexpected '$3' in: $2" ;; *) pass "$1" ;; esac
}

out="$(plan 'docs/adr/ADR-1-x.md
docs/milestones/MILE-1-y.md')"
expect_has "a records and docs push runs no tests" "$out" "no tests ran"
expect_lacks "a records and docs push names no cargo command" "$out" "cargo test"
expect_lacks "a records and docs push runs no guard" "$out" "fn_length_ratchet"

out="$(plan 'rust/crates/a/src/lib.rs')"
expect_has "a change in a crate runs that crate" "$out" "cargo test -p a"
expect_has "a change in a crate runs the crates that depend on it" "$out" "cargo test -p b "
expect_lacks "a change in a crate leaves an unrelated crate alone" "$out" "cargo test -p d"
expect_has "a Rust change runs the length guard" "$out" "cargo test -p urzua-cli --test fn_length_ratchet"

out="$(plan 'rust/crates/b/src/lib.rs')"
expect_has "a change in a dependent crate runs it" "$out" "cargo test -p b "
expect_lacks "a change in a dependent crate does not run what it depends on" "$out" "cargo test -p a"

out="$(plan 'rust/crates/urzua-cli/src/lib.rs')"
expect_has "a cli source change runs the cli unit tests" "$out" "cargo test -p urzua-cli --lib"
expect_has "the guard rides in the same cargo call" "$out" "--lib --test fn_length_ratchet"
expect_lacks "a source change runs no integration test but the guard" "$out" "--test as_of"

out="$(plan 'rust/crates/urzua-cli/tests/as_of_integration.rs')"
expect_has "a changed integration file is run by name" "$out" "--test as_of_integration"
expect_has "a changed integration file also runs the crate's unit tests" "$out" "cargo test -p urzua-cli --lib"
expect_lacks "an integration file change does not run other integration files" "$out" "--test other_integration"

out="$(plan 'rust/crates/urzua-cli/tests/acceptance.rs')"
expect_lacks "the corpus runner is never run before a push" "$out" "--test acceptance"

out="$(plan 'rust/crates/urzua-cli/tests/common/mod.rs')"
expect_has "a changed shared test helper is left to CI, and says so" "$out" "CI runs the tests that use it"
expect_lacks "a changed shared test helper does not run every integration test" "$out" "--test as_of"

out="$(plan 'rust/crates/a/src/lib.rs')"
expect_has "the run says what stays in CI" "$out" "every other test stays in CI"

out="$(plan '.changeset/x.md')"
expect_has "a changeset runs the release invariants' own tests" "$out" "release-invariants.test.sh"
expect_has "a changeset runs the invariants on the ref" "$out" "release-invariants.sh .changeset"
expect_lacks "a changeset runs no cargo test" "$out" "cargo test"

out="$(plan 'rust/Cargo.lock')"
expect_has "a workspace-wide file is said to be CI's" "$out" "only CI runs every crate"

out="$(URZUA_PREPUSH_TESTS=skip URZUA_TEST_CHANGED_FILES='rust/crates/a/src/lib.rs' "$repo/scripts/test-changed.sh" 2>&1)"
code=$?
expect_has "the skip variable says it skipped" "$out" "NO tests ran"
expect_lacks "the skip variable runs nothing" "$out" "cargo test"
[ "$code" -eq 0 ] && pass "the skip variable exits 0" || flunk "the skip variable exits 0 (got $code)"

# A real run: the release scripts are stubs, so a failure and a pass are both observable.
stub() { printf '#!/bin/sh\nexit %s\n' "$1" >"$repo/.github/scripts/release-invariants.test.sh"; chmod +x "$repo/.github/scripts/release-invariants.test.sh"; }
printf '#!/bin/sh\nexit 0\n' >"$repo/.github/scripts/release-invariants.sh"
chmod +x "$repo/.github/scripts/release-invariants.sh"
stub 1
out="$(URZUA_TEST_CHANGED_FILES='.changeset/x.md' "$repo/scripts/test-changed.sh" 2>&1)"
code=$?
[ "$code" -eq 1 ] && pass "a failing selected command fails the run" || flunk "a failing selected command fails the run (got $code: $out)"
stub 0
out="$(URZUA_TEST_CHANGED_FILES='.changeset/x.md' "$repo/scripts/test-changed.sh" 2>&1)"
code=$?
[ "$code" -eq 0 ] && pass "passing selected commands pass the run" || flunk "passing selected commands pass the run (got $code: $out)"

# Git mode: the diff is taken against the base's merge-base, not the working tree.
(
  cd "$repo" || exit 1
  git init -q -b main . && git config user.email t@t && git config user.name t
  git add -A && git commit -qm base
  git checkout -qb topic
  mkdir -p docs && echo x >docs/a.md && git add -A && git commit -qm docs
) >/dev/null 2>&1
out="$(cd "$repo" && URZUA_TEST_BASE=main ./scripts/test-changed.sh --dry-run 2>&1)"
expect_has "a docs-only branch against its base runs no tests" "$out" "no Rust or release path changed"
(cd "$repo" && echo y >rust/crates/d/src/lib.rs && git add -A && git commit -qm code) >/dev/null 2>&1
out="$(cd "$repo" && URZUA_TEST_BASE=main ./scripts/test-changed.sh --dry-run 2>&1)"
expect_has "a code commit on the branch selects its crate" "$out" "cargo test -p d"
out="$(cd "$repo" && URZUA_TEST_BASE=nosuchref ./scripts/test-changed.sh --dry-run 2>&1)"
expect_has "an unknown base says no tests ran" "$out" "no tests ran"

[ "$fails" -eq 0 ] || { echo "$fails scenario(s) failed" >&2; exit 1; }
echo "all scenarios passed"

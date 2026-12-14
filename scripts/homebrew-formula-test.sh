#!/bin/sh
# Tests for scripts/homebrew-formula.sh with no network: the "release" is a
# directory of archives and published digests built here. Every scenario runs
# once under each of bash and dash that exists.
set -u

here="$(cd "$(dirname "$0")" && pwd)"
renderer="$here/homebrew-formula.sh"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fails=0
pass() { echo "ok   $1"; }
flunk() { echo "FAIL $1" >&2; fails=$((fails + 1)); }
has() { grep -q -- "$2" "$1"; }

nl='
'
mac=aarch64-apple-darwin
linux=x86_64-unknown-linux-gnu

# A fresh release directory: both archives, each with its true digest.
release() {
  rel="$tmp/rel"
  rm -rf "$rel"
  mkdir -p "$rel"
  for target in "$mac" "$linux"; do
    printf 'archive for %s\n' "$target" | gzip -n >"$rel/urzua-$target.tar.gz"
    sha256sum "$rel/urzua-$target.tar.gz" | cut -d' ' -f1 >"$rel/urzua-$target.tar.gz.sha256"
  done
}

# name, tag, expected stderr fragment: the render must fail, print nothing on
# stdout, and say why.
refuses() {
  $shell "$renderer" "$2" "$rel" >"$tmp/out" 2>"$tmp/err"
  status=$?
  if [ "$status" -ne 0 ] && [ ! -s "$tmp/out" ] && has "$tmp/err" "$3"; then
    pass "$shell: refuses $1"
  else
    flunk "$shell: refuses $1 (exit $status)"
    cat "$tmp/out" "$tmp/err" >&2
  fi
}

suite() {
  release
  if $shell "$renderer" v1.2.3 "$rel" >"$tmp/formula.rb" 2>"$tmp/err" \
    && has "$tmp/formula.rb" '^class Urzua < Formula$' \
    && has "$tmp/formula.rb" '^  version "1.2.3"$' \
    && has "$tmp/formula.rb" "download/v1.2.3/urzua-$mac.tar.gz\"$" \
    && has "$tmp/formula.rb" "sha256 \"$(cat "$rel/urzua-$mac.tar.gz.sha256")\"" \
    && has "$tmp/formula.rb" "download/v1.2.3/urzua-$linux.tar.gz\"$" \
    && has "$tmp/formula.rb" "sha256 \"$(cat "$rel/urzua-$linux.tar.gz.sha256")\"" \
    && has "$tmp/formula.rb" 'depends_on arch: :arm64' \
    && has "$tmp/formula.rb" 'depends_on arch: :x86_64' \
    && has "$tmp/formula.rb" 'bin.install "urzua"' \
    && has "$tmp/formula.rb" 'shell_output("#{bin}/urzua --version")'; then
    pass "$shell: renders a formula for both archives"
  else
    flunk "$shell: renders a formula for both archives"
    cat "$tmp/formula.rb" "$tmp/err" >&2
  fi
  if command -v ruby >/dev/null 2>&1; then
    if ruby -c "$tmp/formula.rb" >/dev/null; then pass "$shell: formula is valid Ruby"; else flunk "$shell: formula is valid Ruby"; fi
  else
    echo "SKIPPED: ruby -c (no ruby)"
  fi

  release; rm "$rel/urzua-$mac.tar.gz"
  refuses "a missing archive" v1.2.3 "has no archive urzua-$mac.tar.gz"

  release; rm "$rel/urzua-$linux.tar.gz.sha256"
  refuses "a missing digest" v1.2.3 "publishes no sha256 for urzua-$linux.tar.gz"

  release; printf 'abc123\n' >"$rel/urzua-$linux.tar.gz.sha256"
  refuses "a short digest" v1.2.3 "is not 64 hex digits"

  release; tr 'a-f' 'A-F' <"$rel/urzua-$mac.tar.gz.sha256" >"$tmp/upper"; cp "$tmp/upper" "$rel/urzua-$mac.tar.gz.sha256"
  refuses "an uppercase digest" v1.2.3 "is not 64 hex digits"

  release; good="$(cat "$rel/urzua-$mac.tar.gz.sha256")"; printf '%s\n%s\n' "$good" "$good" >"$rel/urzua-$mac.tar.gz.sha256"
  refuses "a digest with a newline in it" v1.2.3 "is not 64 hex digits"

  release; printf '%064d\n' 0 >"$rel/urzua-$linux.tar.gz.sha256"
  refuses "a mismatched digest" v1.2.3 "hashes to"

  release
  for tag in 1.2.3 v1.2 v1.2.3.4 v01.2.3 v1.2.3-rc1 V1.2.3 v1..3 ''; do
    refuses "the non-exact tag '$tag'" "$tag" "is not an exact vX.Y.Z"
  done
  refuses "a tag with a newline in it" "v1.2.3${nl}v1.2.3" "is not an exact vX.Y.Z"
  refuses "a tag ending in a newline" "v1.2.3${nl}" "is not an exact vX.Y.Z"
}

ran=0
for shell in bash dash; do
  command -v "$shell" >/dev/null 2>&1 || continue
  ran=$((ran + 1))
  suite
done
[ "$ran" -gt 0 ] || flunk "no bash or dash to run the renderer under"

if [ "$fails" -ne 0 ]; then
  echo "homebrew-formula.sh: $fails test(s) failed" >&2
  exit 1
fi
echo "homebrew-formula.sh: all tests passed"

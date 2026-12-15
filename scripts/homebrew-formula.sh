#!/bin/sh
# Renders Formula/urzua.rb for a release tag to stdout.
#
# usage: homebrew-formula.sh vX.Y.Z ASSET_DIR
#
# ASSET_DIR holds the release's archives and, beside each, <archive>.sha256
# with the digest the release publishes for it. Each archive must match its
# published digest; a missing archive, digest or mismatch refuses the render.
set -eu

fail() { printf 'homebrew-formula: error: %s\n' "$1" >&2; exit 1; }

[ $# -eq 2 ] || fail "usage: homebrew-formula.sh vX.Y.Z ASSET_DIR"
tag=$1
dir=$2
# Whole-string matches: a line-based grep would pass a tag with a newline in it.
exact_tag() {
  case $1 in v*) ;; *) return 1 ;; esac
  rest=${1#v}
  case $rest in '' | *[!0-9.]* | *..* | .* | *.) return 1 ;; esac
  case .$rest. in *.0[0-9]*) return 1 ;; esac
  [ "$(printf '%s' "$rest" | tr -cd . | wc -c)" -eq 2 ]
}
exact_tag "$tag" || fail "tag '$tag' is not an exact vX.Y.Z"
version=${tag#v}

sha256_of() {
  if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | cut -d' ' -f1
  else shasum -a 256 "$1" | cut -d' ' -f1; fi
}

# Prints the verified sha256 of one target's archive.
verified_sha() {
  archive="$dir/urzua-$1.tar.gz"
  [ -s "$archive" ] || fail "$tag has no archive urzua-$1.tar.gz; refusing to render a formula without it"
  [ -s "$archive.sha256" ] || fail "$tag publishes no sha256 for urzua-$1.tar.gz; refusing to render"
  published=$(cat "$archive.sha256")
  case $published in *[!0-9a-f]*) published_ok=0 ;; *) published_ok=1 ;; esac
  [ "$published_ok" -eq 1 ] && [ "${#published}" -eq 64 ] || fail "published sha256 of urzua-$1.tar.gz is not 64 hex digits: '$published'"
  actual=$(sha256_of "$archive")
  [ "$actual" = "$published" ] || fail "urzua-$1.tar.gz hashes to $actual, but $tag publishes $published"
  printf '%s\n' "$actual"
}

mac_arm=$(verified_sha aarch64-apple-darwin)
linux_intel=$(verified_sha x86_64-unknown-linux-gnu)
base="https://github.com/urzuahq/urzua/releases/download/$tag"

cat <<RUBY
class Urzua < Formula
  desc "Governance engine for decision records: ADRs, RFCs, specs and milestones as data"
  homepage "https://github.com/urzuahq/urzua"
  # The Linux archive is the default so every OS and CPU resolves a url, which
  # Homebrew requires; depends_on then refuses the CPUs with no build.
  url "$base/urzua-x86_64-unknown-linux-gnu.tar.gz"
  version "$version"
  sha256 "$linux_intel"
  license "MIT"

  on_macos do
    depends_on arch: :arm64

    on_arm do
      url "$base/urzua-aarch64-apple-darwin.tar.gz"
      sha256 "$mac_arm"
    end
  end

  on_linux do
    depends_on arch: :x86_64
  end

  def install
    bin.install "urzua"
  end

  test do
    assert_equal "urzua #{version}", shell_output("#{bin}/urzua --version").strip
  end
end
RUBY

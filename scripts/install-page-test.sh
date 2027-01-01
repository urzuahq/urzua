#!/bin/sh
# Runs an install command exactly as docs/reference/install.md gives it, against
# the latest published release, and checks the version the result reports.
# Needs the network, so it runs nightly and by hand, never on a pull request.
# usage: install-page-test.sh gh|cargo|brew
set -eu

page="$(cd "$(dirname "$0")/.." && pwd)/docs/reference/install.md"
# shellcheck disable=SC2016
case "${1:-}" in
  gh) heading='### On a machine with `gh`' ;;
  cargo) heading='### With cargo' ;;
  brew) heading='### With Homebrew' ;;
  *) echo "usage: install-page-test.sh gh|cargo|brew" >&2; exit 2 ;;
esac

tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
awk -v heading="$heading" '
  $0 == heading { under = 1; next }
  under && /^#/ { exit }
  under && $0 == "```sh" { code = 1; next }
  code && $0 == "```" { exit }
  code { print }
' "$page" > "$tmp/command.sh"
if [ ! -s "$tmp/command.sh" ]; then
  echo "install-page-test: no sh block under '$heading' in $page" >&2
  exit 1
fi

latest="$(curl -fsSLI --proto '=https' --tlsv1.2 -o /dev/null -w '%{url_effective}' https://github.com/urzuahq/urzua/releases/latest)"
want="urzua ${latest##*/v}"

mkdir "$tmp/home"
cd "$tmp"
case "$1" in
  gh) HOME="$tmp/home" sh -eu command.sh; bin="$tmp/home/.local/bin/urzua" ;;
  cargo) CARGO_INSTALL_ROOT="$tmp/home" sh -eu command.sh; bin="$tmp/home/bin/urzua" ;;
  brew) sh -eu command.sh; bin="$(brew --prefix)/bin/urzua" ;;
esac

got="$("$bin" --version)"
if [ "$got" != "$want" ]; then
  echo "install-page-test: '$1' installed '$got', the latest release is '$want'" >&2
  exit 1
fi
echo "ok $1: $got"

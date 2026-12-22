#!/usr/bin/env bash
# End-to-end cases for the decider gate: actors.sh (with a fake GitHub API)
# feeding base-authority-gate.sh, judged by a real urzua build against a clone
# of this repository and its own configuration. An agent-authored change to a
# protected path fails with no approval, passes with a decider's approval on the
# head commit, and fails again after a later push makes that approval stale.
#
#   decider-gate.test.sh BIN [REPO]
#
# BIN is an urzua build; REPO (default: this checkout) supplies the base commit
# and its .urzua/config.yaml.
set -uo pipefail

bin="$(realpath "${1:?usage: decider-gate.test.sh BIN [REPO]}")"
here="$(cd "$(dirname "$0")" && pwd)"
repo="$(cd "${2:-$here/../..}" && pwd)"
gate="$here/base-authority-gate.sh"
actors_sh="$repo/.github/actions/urzua-gate/actors.sh"
decider="$(sed -n 's/^ *maintainers: {logins: \[\([^],]*\).*/\1/p' "$repo/.urzua/config.yaml" | head -1)"
[ -n "$decider" ] || { echo "no decider login in $repo/.urzua/config.yaml" >&2; exit 2; }
agent='urzuahq-agents[bot]'
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fails=0

git clone -q --shared --no-checkout "$repo" "$tmp/head"
base_sha="$(git -C "$repo" rev-parse HEAD)"
git -C "$tmp/head" update-ref refs/remotes/origin/main "$base_sha"
git -C "$tmp/head" checkout -q -b pr "$base_sha"
git -C "$tmp/head" show "$base_sha:.urzua/config.yaml" >"$tmp/base-config.yaml"
commit() { # message: a planted change to a protected path, committed
  echo "# $1" >>"$tmp/head/.github/workflows/publish-release.yml"
  git -C "$tmp/head" -c user.name=agent -c user.email=agent@example.com commit -q -am "$1"
}

mkdir -p "$tmp/bin"
cat >"$tmp/bin/gh" <<'GH'
#!/usr/bin/env bash
case "$*" in
  *"/pulls/"*"/reviews"*) cat "$FAKE_REVIEWS" ;;
  *"/pulls/"*) cat "$FAKE_PULL" ;;
  *) exit 1 ;;
esac
GH
chmod +x "$tmp/bin/gh"

reviews() { # login, commit, state... -> the reviews file
  local out="[" sep="" n=0
  while [ "$#" -gt 0 ]; do
    out+="$sep{\"user\":{\"login\":\"$1\"},\"state\":\"$3\",\"commit_id\":\"$2\",\"submitted_at\":\"2026-12-16T10:0$n:00Z\"}"
    sep=, n=$((n + 1)) && shift 3
  done
  echo "$out]" >"$tmp/reviews.json"
}

judge() { # name, expected exit
  local head
  head="$(git -C "$tmp/head" rev-parse HEAD)"
  printf '{"number":1,"user":{"login":"%s"},"head":{"sha":"%s"}}' "$agent" "$head" >"$tmp/pull.json"
  PATH="$tmp/bin:$PATH" FAKE_PULL="$tmp/pull.json" FAKE_REVIEWS="$tmp/reviews.json" REPO=o/r PR_NUMBER=1 \
    "$actors_sh" "$tmp/actors.json" || { echo "FAIL $1: actors.sh failed" >&2; fails=$((fails + 1)); return; }
  (cd "$tmp/head" && "$gate" "$bin" "$tmp/base-config.yaml" main "$tmp/report.json" "$tmp/actors.json") >"$tmp/log" 2>&1
  local got=$?
  if [ "$got" -eq "$2" ]; then echo "ok   $1"; else
    echo "FAIL $1: exit $got, want $2" >&2; cat "$tmp/log" >&2; fails=$((fails + 1))
  fi
}

commit "planted: an agent edits a workflow"
first="$(git -C "$tmp/head" rev-parse HEAD)"
reviews
judge "an agent's protected-path change with no approval fails" 1
reviews "$agent" "$first" APPROVED
judge "an approval from someone outside the decider group fails" 1
reviews "$decider" "$first" APPROVED
judge "the decider's approval on the head commit passes" 0
reviews "$decider" "$first" APPROVED "$decider" "$first" DISMISSED
judge "the decider's dismissed approval fails" 1
reviews "$decider" "$first" APPROVED
commit "planted: a later push"
judge "the decider's approval of an earlier head fails after a new push" 1
reviews "$decider" "$first" APPROVED "$decider" "$(git -C "$tmp/head" rev-parse HEAD)" APPROVED
judge "the decider's approval of the new head passes again" 0

[ "$fails" -eq 0 ] || { echo "$fails case(s) failed" >&2; exit 1; }
